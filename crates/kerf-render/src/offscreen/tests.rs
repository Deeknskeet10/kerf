// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests that draw a picture and look at its pixels.
//!
//! They run on whatever adapter the machine has: a GPU, Mesa's software
//! Vulkan driver in the Nix sandbox, a software Direct3D adapter on a Windows
//! runner, Metal on macOS. So no test here compares against a stored picture.
//! Each one works out from the geometry and the light rule what a place in
//! the picture must show, and looks there.
//!
//! A face is one flat shade, because the light is a direction and not a
//! place. So the three faces of a box that the eye sees have three colours,
//! and `it_is_lit` works them out by hand for the home view's angles.

use std::io::Write as _;
use std::time::Instant;

use glam::DVec3;
use kerf_geom::Mesh;

use super::*;
use crate::camera::Sight;
use crate::light::Shading;
use crate::renderer::Averaging;
use crate::test_shapes::{box_mesh, together};
use crate::{Backend, DeviceType};

/// The size the milestone 0 plan fixes for the offscreen picture.
const SIZE: ImageSize = ImageSize {
    width: 1280,
    height: 720,
};

/// What a pixel shows where there is no solid.
const BACKGROUND: [u8; 4] = Shading::PLAN.background_pixel();

/// The colour of a face that points up, +Z, seen from the home view's angles
/// (yaw 60, pitch 30). Worked out by hand in `it_is_lit`.
const TOP: [u8; 4] = [217, 194, 151, 255];
/// The same for the Front face, +Y.
const FRONT: [u8; 4] = [193, 171, 133, 255];
/// The same for the Right face, +X.
const RIGHT: [u8; 4] = [157, 139, 108, 255];

// ---------------------------------------------------------------------------
// The view, and where things land in it
// ---------------------------------------------------------------------------

/// A camera and the size of its picture: enough to say where a point of the
/// world lands.
///
/// The arithmetic is the camera's own, which `camera.rs` tests against hand
/// numbers. Here it is used, not tested again.
struct View {
    camera: Camera,
    size: ImageSize,
    sight: Sight,
}

impl View {
    fn new(camera: Camera, size: ImageSize) -> Self {
        let sight = camera.sight(size.width, size.height, None).unwrap();
        Self {
            camera,
            size,
            sight,
        }
    }

    /// The home view of a box, in a picture of the plan's size.
    fn home(lowest: [f64; 3], highest: [f64; 3]) -> Self {
        Self::new(Camera::home(lowest, highest), SIZE)
    }

    /// Where a point of the world lands in the picture: pixels from the left
    /// edge and pixels down from the top edge.
    fn place(&self, world: [f64; 3]) -> (f64, f64) {
        self.sight.place(world, self.size.width, self.size.height)
    }

    /// The pixel a point of the world lands in.
    fn pixel_at(&self, image: &Image, world: [f64; 3]) -> [u8; 4] {
        let (x, y) = self.place(world);
        assert!(
            x >= 0.0 && y >= 0.0,
            "{world:?} lands outside the picture, at ({x}, {y})"
        );
        image
            .pixel(x as u32, y as u32)
            .unwrap_or_else(|| panic!("{world:?} lands outside the picture, at ({x}, {y})"))
    }
}

/// True if two colours are the same to within 2 in every channel.
fn close(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2)
}

/// How bright a pixel is: the mean of its red, green and blue as a screen
/// holds them, from 0 to 255.
fn brightness(pixel: [u8; 4]) -> f64 {
    let [red, green, blue, _] = pixel.map(f64::from);
    (red + green + blue) / 3.0
}

/// The lowest and highest corner of the box most pictures here show: 300 x
/// 200 x 100 mm, centred on the origin. Not a lumber size on purpose.
const BOX: ([f64; 3], [f64; 3]) = ([-150.0, -100.0, -50.0], [150.0, 100.0, 50.0]);

fn the_box() -> Mesh {
    box_mesh(BOX.0, BOX.1)
}

/// The six faces of [`the_box`]: the way each points and its middle.
const FACES: [([f64; 3], [f64; 3]); 6] = [
    ([1.0, 0.0, 0.0], [150.0, 0.0, 0.0]),
    ([-1.0, 0.0, 0.0], [-150.0, 0.0, 0.0]),
    ([0.0, 1.0, 0.0], [0.0, 100.0, 0.0]),
    ([0.0, -1.0, 0.0], [0.0, -100.0, 0.0]),
    ([0.0, 0.0, 1.0], [0.0, 0.0, 50.0]),
    ([0.0, 0.0, -1.0], [0.0, 0.0, -50.0]),
];

/// A tall thin box, 40 x 90 x 600 mm, standing on the ground. Round numbers
/// on purpose: the real section of a 2x4 comes from the catalogue, in
/// `kerf-cli`, and is written nowhere here.
const TALL: ([f64; 3], [f64; 3]) = ([0.0, 0.0, 0.0], [40.0, 90.0, 600.0]);

// ---------------------------------------------------------------------------
// Reporting
// ---------------------------------------------------------------------------

/// Prints a line that shows even when the test passes.
///
/// The test harness holds back what a passing test prints with `println!`.
/// It does not reach a direct write to the error stream, so this line lands
/// in the log of `cargo test` and of the Nix check, which is where one looks
/// to see which driver drew the pictures.
fn report(line: &str) {
    let mut stream = std::io::stderr().lock();
    let _ = writeln!(stream, "{line}");
}

/// A 64-bit FNV-1a hash of the picture's bytes. Two runs that print the same
/// hash drew the same bytes.
fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Saves the picture as `<KERF_TEST_IMAGE_DIR>/<name>.png`, if that variable
/// is set, so that a person can look at what a test drew. Without it, which
/// is the normal case, nothing is written.
fn save_for_a_look(image: &Image, name: &str) {
    let Some(folder) = std::env::var_os("KERF_TEST_IMAGE_DIR") else {
        return;
    };
    let path = std::path::Path::new(&folder).join(format!("{name}.png"));
    let file = std::fs::File::create(&path).unwrap();
    let mut encoder = png::Encoder::new(
        std::io::BufWriter::new(file),
        image.size.width,
        image.size.height,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&image.rgba).unwrap();
    writer.finish().unwrap();
}

/// True if this run named Mesa's software Vulkan driver as the only Vulkan
/// driver: `VK_DRIVER_FILES` is the path in `KERF_LAVAPIPE_ICD`.
///
/// Kerf's checks set that, and `WGPU_BACKEND=vulkan` with it, so that their
/// pictures are drawn by that driver and no other. In the dev shell the same
/// run is `VK_DRIVER_FILES="$KERF_LAVAPIPE_ICD" WGPU_BACKEND=vulkan cargo
/// test`. The tests only read these variables: setting one from Rust is
/// unsafe code.
fn software_vulkan_was_asked_for() -> bool {
    match (
        std::env::var_os("VK_DRIVER_FILES"),
        std::env::var_os("KERF_LAVAPIPE_ICD"),
    ) {
        (Some(driver), Some(lavapipe)) => !driver.is_empty() && driver == lavapipe,
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// The adapter
// ---------------------------------------------------------------------------

/// Says which adapters the machine offered and which of them draws the
/// pictures in this run.
///
/// Where the run named Mesa's software Vulkan driver, any other adapter
/// fails the test: a picture that quietly came from a GPU must not pass for
/// a software Vulkan one. Naming the driver in `VK_DRIVER_FILES` is not
/// enough for that on a machine whose GPU has an `OpenGL` driver, because a
/// GPU comes before a software driver. The message says what else to set.
///
/// The graphics library does the picking, and the app relies on how it
/// picks: a GPU before a software driver, so that a GPU with only an
/// `OpenGL` driver is used ahead of a software Vulkan driver, and between
/// two adapters of one kind Vulkan, Metal or Direct3D 12 before `OpenGL`.
/// Both are checked here against what was offered, so that a release of the
/// library that picks another way is noticed.
#[test]
fn the_adapter_that_draws_is_reported() {
    let instance = Headless::instance();
    let offered: Vec<AdapterReport> =
        pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()))
            .iter()
            .map(|adapter| AdapterReport::from(&adapter.get_info()))
            .collect();
    for (place, adapter) in offered.iter().enumerate() {
        report(&format!(
            "kerf-render offered {} of {}: {adapter}",
            place + 1,
            offered.len()
        ));
    }

    let gpu = Headless::new().unwrap();
    let picked = &gpu.adapter;
    report(&format!("kerf-render adapter: {picked}"));

    assert!(!picked.name.is_empty());
    assert!(
        offered.contains(picked),
        "the adapter that draws was not among those offered: {picked}"
    );
    if software_vulkan_was_asked_for() {
        assert!(
            picked.is_software_vulkan(),
            "VK_DRIVER_FILES names Mesa's software Vulkan driver, but the adapter that draws \
             is: {picked}. A GPU's OpenGL driver comes before a software Vulkan driver. \
             Set WGPU_BACKEND=vulkan as well, so that only Vulkan adapters are offered."
        );
    }

    // With `WGPU_POWER_PREF=none` the library takes the adapters as they
    // come, and neither rule below is promised.
    if wgpu::PowerPreference::from_env() == Some(wgpu::PowerPreference::None) {
        return;
    }
    let is_a_gpu = |adapter: &AdapterReport| {
        matches!(
            adapter.device_type,
            DeviceType::IntegratedGpu | DeviceType::DiscreteGpu
        )
    };
    if offered.iter().any(is_a_gpu) {
        assert!(
            is_a_gpu(picked),
            "a GPU was offered, but the adapter that draws is: {picked}"
        );
    }
    if picked.backend == Backend::Gl {
        let same_kind_without_opengl = offered.iter().find(|adapter| {
            adapter.backend != Backend::Gl && adapter.device_type == picked.device_type
        });
        assert_eq!(
            same_kind_without_opengl, None,
            "an adapter of the same kind was offered without OpenGL, \
             but the adapter that draws is: {picked}"
        );
    }
}

// ---------------------------------------------------------------------------
// The box is there, and it is lit
// ---------------------------------------------------------------------------

/// The picture has the size that was asked for and shows the box where the
/// camera puts it.
///
/// Why this fails if drawing is broken: a picture with nothing in it is one
/// flat colour, and then the three places below, which are the middles of
/// the three faces the eye sees, are background and not three different face
/// colours. A picture that is upside down or mirrored has other faces at
/// those places, or none. A box drawn inside out shows the three faces the
/// eye cannot see.
#[test]
fn the_box_is_in_the_picture() {
    let view = View::home(BOX.0, BOX.1);
    let mesh = the_box();

    let started = Instant::now();
    let rendered = render_offscreen(&mesh, &view.camera, SIZE).unwrap();
    let took = started.elapsed();
    let image = &rendered.image;
    report(&format!(
        "kerf-render box: {} x {}, fnv1a64 {:016x}, {} ms with adapter start-up, on {}",
        image.size.width,
        image.size.height,
        fnv1a64(&image.rgba),
        took.as_millis(),
        rendered.adapter
    ));
    save_for_a_look(image, "box");

    assert_eq!(image.size, SIZE);
    assert_eq!(image.rgba.len(), 1280 * 720 * 4);

    // The box is well inside the picture, so its corners are background.
    for (x, y) in [(0, 0), (1279, 0), (0, 719), (1279, 719)] {
        let found = image.pixel(x, y).unwrap();
        assert!(close(found, BACKGROUND), "corner ({x}, {y}) is {found:?}");
    }
    assert_eq!(image.pixel(1280, 0), None);
    assert_eq!(image.pixel(0, 720), None);

    // The middle of each face the eye sees shows that face's colour. The
    // Right face, +X, is on the left of the picture and the Front face, +Y,
    // on the right, as for a viewer who stands in front of the part.
    let (right_x, _) = view.place([150.0, 0.0, 0.0]);
    let (front_x, _) = view.place([0.0, 100.0, 0.0]);
    assert!(
        right_x < 640.0 && front_x > 640.0,
        "{right_x} and {front_x}"
    );
    for (name, centre, colour) in [
        ("Right", [150.0, 0.0, 0.0], RIGHT),
        ("Front", [0.0, 100.0, 0.0], FRONT),
        ("Top", [0.0, 0.0, 50.0], TOP),
    ] {
        let found = view.pixel_at(image, centre);
        assert!(
            close(found, colour),
            "the {name} face shows {found:?}, not {colour:?}"
        );
    }
}

/// The plan's "it is lit" rule, on whatever adapter this machine has: in the
/// home view of a box, the brightness at the middle of each of the three
/// visible faces follows the order of the light's angle to that face, each
/// pair differs by at least 8/255, and all three lie between 16/255 and
/// 250/255.
///
/// The three brightnesses, by hand from the light rule. Nothing here comes
/// from running the renderer.
///
/// The light. It points (1, 4, 8) / 9 in the camera's frame: right, up,
/// back. In the home view (yaw 60, pitch 30) that is (0.177564, 0.529772,
/// 0.829345) in the world; `camera.rs` works this out. A box's Right, Front
/// and Top faces point along +X, +Y and +Z, so those three numbers are the
/// cosines of the light's angle to each: 79.8, 58.0 and 34.0 degrees.
///
/// The share of its colour each face gives off is 0.3 + 0.7 x cosine:
///
/// - Top: 0.3 + 0.7 x 0.829345 = 0.880541
/// - Front: 0.3 + 0.7 x 0.529772 = 0.670840
/// - Right: 0.3 + 0.7 x 0.177564 = 0.424295
///
/// The part colour is (230, 205, 160) as a screen holds it. In linear light,
/// by ((byte / 255 + 0.055) / 1.055) ^ 2.4, that is (0.791298, 0.610496,
/// 0.351533). Times the share, and back by 1.055 x light ^ (1 / 2.4) - 0.055,
/// times 255:
///
/// - Top: (0.696770, 0.537567, 0.309539) is (217.40, 193.69, 151.02), so
///   the pixel is (217, 194, 151) and its brightness (217.40 + 193.69 +
///   151.02) / 3 = 187.37.
/// - Front: (0.530835, 0.409545, 0.235822) is (192.61, 171.44, 133.33), so
///   (193, 171, 133) and 165.79.
/// - Right: (0.335744, 0.259030, 0.149153) is (156.70, 139.21, 107.73), so
///   (157, 139, 108) and 134.55.
///
/// The tolerance, fixed before the first run: 2 in each channel and so 2 in
/// the brightness. That covers a byte's rounding on any adapter and the
/// adapter's own way of turning light into bytes.
///
/// Why this fails if the light is broken. With no light every face has the
/// part colour, 198.3, and the pairs differ by nothing. With the light fixed
/// to the world and not to the camera, or pointing another way, the cosines
/// are others and the three numbers are off. With the samples or the light
/// worked in bytes and not in linear light the middle values come out
/// darker: 0.670840 of byte 230 is 154, not 193.
#[test]
fn it_is_lit() {
    let view = View::home(BOX.0, BOX.1);
    let rendered = render_offscreen(&the_box(), &view.camera, SIZE).unwrap();
    let image = &rendered.image;

    let face = |centre| view.pixel_at(image, centre);
    let (top, front, right) = (
        face([0.0, 0.0, 50.0]),
        face([0.0, 100.0, 0.0]),
        face([150.0, 0.0, 0.0]),
    );
    report(&format!(
        "kerf-render lit: top {top:?} {:.1}, front {front:?} {:.1}, right {right:?} {:.1}; \
         by hand 187.4, 165.8, 134.5",
        brightness(top),
        brightness(front),
        brightness(right)
    ));

    for (name, found, by_hand_pixel, by_hand) in [
        ("Top", top, TOP, 187.37),
        ("Front", front, FRONT, 165.79),
        ("Right", right, RIGHT, 134.55),
    ] {
        assert!(
            close(found, by_hand_pixel),
            "{name}: {found:?}, by hand {by_hand_pixel:?}"
        );
        assert!(
            (brightness(found) - by_hand).abs() <= 2.0,
            "{name}: brightness {}, by hand {by_hand}",
            brightness(found)
        );
        // Between 16/255 and 250/255.
        assert!(
            (16.0..=250.0).contains(&brightness(found)),
            "{name}: {}",
            brightness(found)
        );
    }

    // The order of the light's angle to each face: 34.0 degrees to the Top,
    // 58.0 to the Front, 79.8 to the Right. The smaller the angle, the
    // brighter, and each step is at least 8/255.
    let light = view.sight.toward_light;
    assert!(light.z > light.y && light.y > light.x && light.x > 0.0);
    assert!(
        brightness(top) - brightness(front) >= 8.0,
        "{top:?} and {front:?}"
    );
    assert!(
        brightness(front) - brightness(right) >= 8.0,
        "{front:?} and {right:?}"
    );
    assert!(
        brightness(top) - brightness(right) >= 8.0,
        "{top:?} and {right:?}"
    );
}

/// From eight sides, every face of the box that the eye can see gets direct
/// light: the light is fixed to the camera, so turning the view round the
/// part at the home view's pitch never shows a face lit by the ambient share
/// alone. From steeply above it does, and
/// `a_face_turned_away_from_the_light_keeps_the_ambient_share` looks at one.
///
/// The level of the ambient share alone, by hand: 0.3 of the part colour
/// (0.791298, 0.610496, 0.351533) is (0.237389, 0.183149, 0.105460), which a
/// screen holds as (133.74, 118.60, 91.35): brightness 114.56. A face counts
/// as brighter if it is so by at least 8/255, fixed before the first run.
///
/// The eight views start at the home view and go round by 45 degrees. In
/// each one the eye sees the top and two upright faces. The dimmest such
/// face is the one turned 60 degrees from the eye away from the light, as
/// the Right face is in the home view itself: 134.55 by hand, 20 above the
/// ambient level.
///
/// Why this fails if the light is fixed to the world: from the far side the
/// faces towards the eye would be turned away from the light, and show
/// 114.56.
#[test]
fn every_face_in_view_is_lit_from_eight_sides() {
    let mesh = the_box();
    let gpu = Headless::new().unwrap();
    let mut renderer = SceneRenderer::new(&gpu.device, &gpu.queue).unwrap();
    renderer.set_mesh(&mesh).unwrap();

    let home = Camera::home(BOX.0, BOX.1);
    for turn in 0..8 {
        let camera = Camera {
            yaw_degrees: home.yaw_degrees + 45.0 * f64::from(turn),
            ..home
        };
        let view = View::new(camera, SIZE);
        let image = picture(&mut renderer, &camera, SIZE).unwrap();

        let eye = DVec3::from_array(camera.eye_mm());
        let mut in_view = 0;
        for (normal, centre) in FACES {
            // A face is seen if the eye is on the side it points to.
            let towards_eye = eye - DVec3::from_array(centre);
            if DVec3::from_array(normal).dot(towards_eye) <= 0.0 {
                continue;
            }
            in_view += 1;
            let found = view.pixel_at(&image, centre);
            assert!(
                brightness(found) >= 114.56 + 8.0,
                "yaw {}: the face pointing {normal:?} shows {found:?}, brightness {}",
                camera.yaw_degrees,
                brightness(found)
            );
        }
        assert_eq!(in_view, 3, "yaw {}", camera.yaw_degrees);
    }
}

/// A solid with everything cut away is a value, not an error: its picture is
/// all background.
#[test]
fn an_empty_mesh_draws_only_the_background() {
    let size = ImageSize {
        width: 64,
        height: 48,
    };
    let camera = Camera::home(BOX.0, BOX.1);
    let rendered = render_offscreen(&Mesh::default(), &camera, size).unwrap();
    assert_eq!(rendered.image.size, size);
    assert_eq!(rendered.image.rgba.len(), 64 * 48 * 4);
    let first = rendered.image.pixel(0, 0).unwrap();
    assert!(close(first, BACKGROUND), "{first:?}");
    let (pixels, rest) = rendered.image.rgba.as_chunks::<4>();
    assert!(rest.is_empty());
    assert!(
        pixels.iter().all(|pixel| *pixel == first),
        "an empty picture is one flat colour"
    );
}

/// The home view of a tall thin box frames it, and so does the same view
/// turned round the box: the box is in the middle and nothing of it comes
/// near the picture's border.
///
/// The four views are an eighth of a turn apart, over half a turn. A box
/// looks the same from opposite sides, because the light turns with the
/// camera, so the other half turn would draw the same four pictures again.
///
/// By hand (`camera.rs`): the ball round the box takes up 0.9013 of the way
/// from the middle of the picture to its top and bottom edges, so at 720
/// pixels the box stays 360 x (1 - 0.9013) = 35 pixels clear of them, from
/// any side. The outermost 30 pixels all round are looked at.
#[test]
fn a_tall_thin_box_is_framed_from_four_angles() {
    let mesh = box_mesh(TALL.0, TALL.1);
    let gpu = Headless::new().unwrap();
    let mut renderer = SceneRenderer::new(&gpu.device, &gpu.queue).unwrap();
    renderer.set_mesh(&mesh).unwrap();

    let home = Camera::home(TALL.0, TALL.1);
    for (turn, name) in [(0.0, "home"), (45.0, "105"), (90.0, "150"), (135.0, "195")] {
        let camera = Camera {
            yaw_degrees: home.yaw_degrees + turn,
            ..home
        };
        let view = View::new(camera, SIZE);
        let image = picture(&mut renderer, &camera, SIZE).unwrap();
        save_for_a_look(&image, &format!("tall-box-yaw-{name}"));

        // The target is the middle of the box, and inside it.
        let middle = view.pixel_at(&image, camera.target_mm);
        assert!(!close(middle, BACKGROUND), "yaw {name}: {middle:?}");
        for y in 0..SIZE.height {
            for x in 0..SIZE.width {
                let in_the_border =
                    x < 30 || y < 30 || x >= SIZE.width - 30 || y >= SIZE.height - 30;
                if in_the_border {
                    let found = image.pixel(x, y).unwrap();
                    assert!(
                        close(found, BACKGROUND),
                        "yaw {name}: ({x}, {y}) is {found:?}"
                    );
                }
            }
        }
        // The box fills most of the height: its top and bottom ends are
        // more than half the picture apart.
        let (_, top) = view.place([20.0, 45.0, 600.0]);
        let (_, bottom) = view.place([20.0, 45.0, 0.0]);
        assert!(bottom - top > 360.0, "yaw {name}: from {top} to {bottom}");
    }
}

/// A face that is turned away from the light gives off the ambient share of
/// its colour, and no less.
///
/// The view looks down on the tall thin box from steeply above its Front
/// face: the home view with yaw 90 and pitch 80. By hand, with sin 80 =
/// 0.9848078 and cos 80 = 0.1736482:
///
/// - The camera's right is (-1, 0, 0), its up (0, -sin 80, cos 80) and its
///   back (0, cos 80, sin 80). The light's direction is (right + 4 up + 8
///   back) / 9. Its Y is (8 x 0.1736482 - 4 x 0.9848078) / 9, which is
///   (1.3891856 - 3.9392312) / 9 = -0.283338. Its Z is (4 x 0.1736482 + 8 x
///   0.9848078) / 9 = (0.6945928 + 7.8784624) / 9 = 0.952562.
/// - The Front face points along +Y, so the cosine of the light's angle to
///   it is -0.283338: it is turned 106.5 degrees from the light. It gives
///   off the ambient share alone, 0.3 of the part colour, which is
///   (0.237389, 0.183149, 0.105460) and which a screen holds as (133.74,
///   118.60, 91.35).
/// - The Top face points along +Z: 0.3 + 0.7 x 0.952562 = 0.966793 of the
///   part colour, (0.765021, 0.590223, 0.339859), which a screen holds as
///   (226.59, 201.94, 157.57).
///
/// The eye does see the Front face: it is 1,112.1045 x cos 80 = 193.11 mm
/// in front of the target, at y = 238.11, and the face is at y = 90.
///
/// Why this fails without the floor, the `max(..., 0.0)` in `solids.wgsl`:
/// the Front face would then give off 0.3 - 0.7 x 0.283338 = 0.101663 of
/// its colour, which a screen holds as (80.11, 70.47, 53.11), and nearer to
/// straight down it would be black. The app's view can be turned that far.
#[test]
fn a_face_turned_away_from_the_light_keeps_the_ambient_share() {
    let camera = Camera {
        yaw_degrees: 90.0,
        pitch_degrees: 80.0,
        ..Camera::home(TALL.0, TALL.1)
    };
    let view = View::new(camera, SIZE);
    let light = view.sight.toward_light;
    assert!(
        (light.y + 0.283_338).abs() < 1e-6 && (light.z - 0.952_562).abs() < 1e-6,
        "{light:?}"
    );

    let image = render_offscreen(&box_mesh(TALL.0, TALL.1), &camera, SIZE)
        .unwrap()
        .image;
    save_for_a_look(&image, "tall-box-from-steeply-above");
    let front = view.pixel_at(&image, [20.0, 90.0, 300.0]);
    let top = view.pixel_at(&image, [20.0, 45.0, 600.0]);
    assert!(
        close(front, [134, 119, 91, 255]),
        "the Front face is turned away from the light and shows {front:?}, \
         not the ambient share (134, 119, 91)"
    );
    assert!(
        close(top, [227, 202, 158, 255]),
        "the Top face shows {top:?}, not (227, 202, 158)"
    );
}

// ---------------------------------------------------------------------------
// Pictures worked out pixel by pixel
// ---------------------------------------------------------------------------

/// The colour of a face that points straight back at the eye, from any side.
///
/// The light points (1, 4, 8) / 9 in the camera's frame: right, up, back.
/// Such a face points along the camera's back, so the cosine of the light's
/// angle to it is 8 / 9 = 0.888889, and it gives off 0.3 + 0.7 x 0.888889 =
/// 0.922222 of its colour. The part colour in linear light is (0.791298,
/// 0.610496, 0.351533); times that share it is (0.729752, 0.563012,
/// 0.324191), which a screen holds as (221.90, 197.73, 154.23).
const FACING: [u8; 4] = [222, 198, 154, 255];

/// A camera at (0, `eye_y`, 0) that looks level along -Y at a target
/// `distance_mm` in front of it. The world's +X is on its left and +Z is up.
fn level_along_y(eye_y: f64, distance_mm: f64, field_of_view_degrees: f64) -> Camera {
    Camera {
        target_mm: [0.0, eye_y - distance_mm, 0.0],
        distance_mm,
        yaw_degrees: 90.0,
        pitch_degrees: 0.0,
        field_of_view_degrees,
    }
}

/// A flat rectangle at `y` that faces Front, +Y: two triangles,
/// counter-clockwise seen from the +Y side, and nothing behind them. A box
/// off to one side shows a second face; this shows one or none.
fn a_sheet_facing_front(x: [f64; 2], y: f64, z: [f64; 2]) -> Mesh {
    Mesh {
        positions: vec![
            [x[0], y, z[0]],
            [x[1], y, z[0]],
            [x[1], y, z[1]],
            [x[0], y, z[1]],
        ],
        triangles: vec![[0, 2, 1], [0, 3, 2]],
    }
}

/// Checks every pixel of a picture that must show one upright rectangle of
/// one colour on the background: `columns` by `rows`, counted from the top
/// left. Says what is wrong, if anything is.
fn only_this_rectangle_shows(
    image: &Image,
    columns: std::ops::Range<u32>,
    rows: std::ops::Range<u32>,
    colour: [u8; 4],
) -> Result<(), String> {
    let mut wrong = 0_usize;
    let mut first = None;
    let mut off_the_background = 0_usize;
    for y in 0..image.size.height {
        for x in 0..image.size.width {
            let found = image.pixel(x, y).unwrap();
            if !close(found, BACKGROUND) {
                off_the_background += 1;
            }
            let expected = if columns.contains(&x) && rows.contains(&y) {
                colour
            } else {
                BACKGROUND
            };
            if !close(found, expected) {
                wrong += 1;
                first.get_or_insert((x, y, found, expected));
            }
        }
    }
    match first {
        None => Ok(()),
        Some((x, y, found, expected)) => Err(format!(
            "{wrong} pixels are not as worked by hand, the first at ({x}, {y}): {found:?}, not \
             {expected:?}. {off_the_background} pixels are off the background, and {} must be",
            columns.len() * rows.len()
        )),
    }
}

/// The part is drawn wherever the camera's target is along the line of
/// sight: the depths that are drawn follow the mesh, not the target.
///
/// The eye is at (0, 600, 0) and looks level along -Y at [`the_box`], taking
/// in 90 degrees. Only the box's Front face shows; the others point away
/// from the eye. It is at y = 100, 500 mm in front of the eye. At 90 degrees
/// the picture reaches as far to each side as the depth: 500 mm over the 50
/// pixels from the middle of a picture of 100 x 100, so 10 mm to the pixel.
/// The face is 300 mm wide and 100 mm tall: 30 x 10 pixels about the middle,
/// columns 35 to 64 and rows 45 to 54, in the colour [`FACING`]. Its edges
/// run between pixels, so no pixel is a blend.
///
/// The three cameras stand at that eye and look the same way. Only the
/// target differs: 1 mm in front of the eye, at the middle of the box, and
/// 100 m away. All three give that picture.
///
/// Why this fails if the depths do not follow the mesh: a span worked from
/// the target's distance alone, a tenth of it to a hundred times it, is 0.1
/// to 100 mm for the first camera and 10 m to 10 km for the last. The box,
/// 500 to 700 mm from the eye, is in neither.
#[test]
fn the_part_is_drawn_wherever_the_target_is_along_the_line_of_sight() {
    let size = ImageSize {
        width: 100,
        height: 100,
    };
    let gpu = Headless::new().unwrap();
    let mut renderer = SceneRenderer::new(&gpu.device, &gpu.queue).unwrap();
    renderer.set_mesh(&the_box()).unwrap();

    for (name, distance_mm) in [
        ("1 mm in front of the eye", 1.0),
        ("at the middle of the box", 600.0),
        ("100 m from the eye", 100_000.0),
    ] {
        let camera = level_along_y(600.0, distance_mm, 90.0);
        let image = picture(&mut renderer, &camera, size).unwrap();
        assert_eq!(
            only_this_rectangle_shows(&image, 35..65, 45..55, FACING),
            Ok(()),
            "with the target {name}"
        );
    }
}

/// A part far to one side of a wide view is drawn: what counts for the
/// depths is how far in front of the eye the part is, not how far away.
///
/// The eye is at (0, 1000, 0) and looks level along -Y, taking in 120
/// degrees across the shorter side of a picture of 640 x 320. The box is
/// [`the_box`] moved 2 m along -X, which is to the eye's right. By hand, for
/// the place (-2000, 100, 20) on its Front face:
///
/// - It is 900 mm in front of the eye, 2,000 mm to the right and 20 mm up.
/// - tan 60 degrees = 1.7320508. Up and down the picture reaches 900 x
///   1.7320508 = 1,558.8457 mm at that depth, and across twice that,
///   3,117.6914 mm.
/// - Across: 2,000 / 3,117.6914 = 0.641500 of the way from the middle to the
///   right edge, so 320 x 1.641500 = 525.28 pixels from the left.
/// - Down: 20 / 1,558.8457 = 0.012830 of the way up, so 160 x (1 - 0.012830)
///   = 157.95 pixels from the top.
///
/// The face points straight back along the camera's line of sight, so it
/// has the colour [`FACING`].
///
/// Why this fails if the depths are worked from the straight line to the
/// part: the middle of the box is the root of 2,000^2 + 1,000^2 = 2,236 mm
/// from the eye, and the ball round it has a radius of 187. The nearest
/// depth drawn would be (2,236 - 187) x 0.99 = 2,028 mm, and the whole box,
/// 900 to 1,100 mm in front of the eye, would be cut away.
#[test]
fn a_part_far_to_one_side_of_a_wide_view_is_drawn() {
    let size = ImageSize {
        width: 640,
        height: 320,
    };
    let camera = level_along_y(1000.0, 1000.0, 120.0);
    let view = View::new(camera, size);
    let place = [-2000.0, 100.0, 20.0];
    let (x, y) = view.place(place);
    assert!(
        (x - 525.28).abs() < 0.01 && (y - 157.95).abs() < 0.01,
        "({x}, {y})"
    );

    let mesh = box_mesh([-2150.0, -100.0, -50.0], [-1850.0, 100.0, 50.0]);
    let image = render_offscreen(&mesh, &camera, size).unwrap().image;
    let found = view.pixel_at(&image, place);
    assert!(
        close(found, FACING),
        "the Front face of a box 2 m to one side shows {found:?}, not {FACING:?}"
    );
    // The box is off to the side: the middle of the picture is empty.
    let middle = image.pixel(320, 160).unwrap();
    assert!(close(middle, BACKGROUND), "{middle:?}");
}

/// A new mesh that is far from the one before it is drawn: the depths follow
/// the mesh that is set now.
///
/// The eye is at (0, 1000, 0) and looks level along -Y through a lens that
/// takes in a tenth of the depth to each side, 2 x atan 0.1 = 11.42 degrees,
/// into a picture of 100 x 100. First [`the_box`] is set and drawn; it is
/// 900 mm away and fills the middle of the picture. Then a box of the same
/// size is set 4.1 m farther along -Y. Its Front face is at y = -4000, 5,000
/// mm in front of the eye, where the picture reaches 500 mm to each side
/// over 50 pixels: 10 mm to the pixel. So the face, 300 x 100 mm, is 30 x 10
/// pixels about the middle, columns 35 to 64 and rows 45 to 54, in the
/// colour [`FACING`].
///
/// Why this fails if the first mesh's ball is kept: its depths end at
/// (1,000 + 187) x 1.01 = 1,199 mm, and the new box is beyond them.
#[test]
fn a_new_mesh_far_from_the_one_before_is_drawn() {
    let size = ImageSize {
        width: 100,
        height: 100,
    };
    let lens = 2.0 * 0.1_f64.atan().to_degrees();
    let camera = level_along_y(1000.0, 5100.0, lens);
    let gpu = Headless::new().unwrap();
    let mut renderer = SceneRenderer::new(&gpu.device, &gpu.queue).unwrap();

    renderer.set_mesh(&the_box()).unwrap();
    let first = picture(&mut renderer, &camera, size).unwrap();
    let middle = first.pixel(50, 50).unwrap();
    assert!(close(middle, FACING), "the first box shows {middle:?}");

    renderer
        .set_mesh(&box_mesh([-150.0, -4200.0, -50.0], [150.0, -4000.0, 50.0]))
        .unwrap();
    let second = picture(&mut renderer, &camera, size).unwrap();
    assert_eq!(
        only_this_rectangle_shows(&second, 35..65, 45..55, FACING),
        Ok(()),
        "the box that was set second, 4.1 m beyond the first"
    );
}

/// A face seen from behind is not drawn.
///
/// The renderer skips the faces of a solid that point away from the eye. A
/// closed solid hides them anyway, behind its nearer faces; skipping them
/// keeps a far face from winning where the two meet along the outline. A
/// single sheet shows the rule plainly: from the front it is there, and from
/// behind the picture is empty.
///
/// The sheet is the Front face of [`the_box`] alone, at y = 100. From (0,
/// 600, 0) it is the picture worked out above: 30 x 10 pixels about the
/// middle of 100 x 100. From (0, -400, 0), 500 mm behind it and looking
/// along +Y, it would cover the same pixels if it were drawn.
#[test]
fn a_face_seen_from_behind_is_not_drawn() {
    let size = ImageSize {
        width: 100,
        height: 100,
    };
    let sheet = a_sheet_facing_front([-150.0, 150.0], 100.0, [-50.0, 50.0]);
    let from_the_front = level_along_y(600.0, 500.0, 90.0);
    let from_behind = Camera {
        yaw_degrees: 270.0,
        ..from_the_front
    };
    assert_eq!(from_behind.eye_mm().map(f64::round), [0.0, -400.0, 0.0]);

    let seen = render_offscreen(&sheet, &from_the_front, size)
        .unwrap()
        .image;
    assert_eq!(
        only_this_rectangle_shows(&seen, 35..65, 45..55, FACING),
        Ok(()),
        "the sheet seen from the front"
    );
    let hidden = render_offscreen(&sheet, &from_behind, size).unwrap().image;
    assert_eq!(
        only_this_rectangle_shows(&hidden, 0..0, 0..0, FACING),
        Ok(()),
        "back faces are not drawn, but the sheet seen from behind is in the picture"
    );
}

/// A picture whose rows need padding comes back with every pixel in its
/// place.
///
/// The adapter copies a picture out in rows padded to a multiple of 256
/// bytes, which is 64 pixels. A row of 200 pixels is 800 bytes and is padded
/// to 1,024; a row of 100 is 400 bytes, padded to 512. The pictures most
/// tests here draw are 1,280 or 64 wide and need none.
///
/// The picture, by hand. A sheet faces Front at y = 100, from x = -700 to
/// -200 and from z = 100 to 400. The eye is at (0, 700, 0) and looks level
/// along -Y, taking in 90 degrees, so the sheet is 600 mm in front of it and
/// the picture reaches 600 mm up and down from its middle.
///
/// - At 200 x 120 that is 60 pixels: 10 mm to the pixel. The world's +X is
///   on the left, so the sheet is 200 to 700 mm right of the middle, columns
///   120 to 169, and 100 to 400 mm above it, rows 20 to 49.
/// - At 100 x 60 it is 20 mm to the pixel: columns 60 to 84, rows 10 to 24.
///
/// The sheet is off the middle both ways, so a picture that comes back
/// sheared, shifted or mirrored shows it.
///
/// Why this fails if the padding is not skipped: each row then starts where
/// the bytes of the one before it ended, 224 bytes short of its own start
/// at 200 pixels, and the sheet comes back as a slanted smear.
#[test]
fn a_picture_whose_rows_need_padding_comes_back_with_every_pixel_in_place() {
    let sheet = a_sheet_facing_front([-700.0, -200.0], 100.0, [100.0, 400.0]);
    let camera = level_along_y(700.0, 700.0, 90.0);
    for (width, height, columns, rows) in [(200, 120, 120..170, 20..50), (100, 60, 60..85, 10..25)]
    {
        let size = ImageSize { width, height };
        let image = render_offscreen(&sheet, &camera, size).unwrap().image;
        assert_eq!(
            only_this_rectangle_shows(&image, columns, rows, FACING),
            Ok(()),
            "a picture of {width} x {height} read back from the adapter"
        );
    }
}

// ---------------------------------------------------------------------------
// The depth buffer
// ---------------------------------------------------------------------------

/// The camera for the two boxes: the home view's angles, from 1,400 mm, so
/// the faces have the colours [`TOP`], [`FRONT`] and [`RIGHT`].
///
/// Its eye is at 1,400 x (cos 30 cos 60, cos 30 sin 60, sin 30) = 1,400 x
/// (0.4330127, 0.75, 0.5) = (606.2178, 1050, 700).
fn the_two_box_view() -> View {
    View::new(
        Camera {
            target_mm: [0.0, 0.0, 0.0],
            distance_mm: 1400.0,
            yaw_degrees: 60.0,
            pitch_degrees: 30.0,
            field_of_view_degrees: 35.0,
        },
        SIZE,
    )
}

/// A low box in front of a tall one, both in one mesh, and the same mesh
/// again with its triangles listed in the opposite order.
///
/// One box alone cannot test the depth buffer: the renderer skips the faces
/// that point away from the eye, and the faces of one box that point towards
/// it never overlap. Here they do. The low box is [`the_box`]; the tall one
/// stands 100 mm behind it as the eye sees it, on the -Y side.
fn a_low_box_in_front_of_a_tall_one() -> (Mesh, Mesh) {
    let tall = box_mesh([-350.0, -300.0, -250.0], [100.0, -200.0, 150.0]);
    let low_first = together(the_box(), &tall);
    let mut tall_first = low_first.clone();
    tall_first.triangles.reverse();
    (low_first, tall_first)
}

/// True if the low box hides the tall one at the two places where it must.
///
/// Both places are on the line from the eye, E = (606.2178, 1050, 700),
/// through the middle of a face of the low box, P. The line is E + s (P -
/// E), and it meets the plane of the tall box's front face, y = -200, where
/// 1050 - 1050 s = -200, so s = 1250 / 1050 = 1.190476.
///
/// - P = (0, 0, 50), the Top face. At that s: x = 606.2178 - 606.2178 x
///   1.190476 = -115.5 and z = 700 - 650 x 1.190476 = -73.8.
/// - P = (150, 0, 0), the Right face. At that s: x = 606.2178 - 456.2178 x
///   1.190476 = 63.1 and z = 700 - 700 x 1.190476 = -133.3.
///
/// The tall box's front face spans x from -350 to 100 and z from -250 to
/// 150, so both lines hit it, behind the low box. The pixel at P is covered
/// by a face of each box, and the low box's is the nearer one. The tall
/// box's face there is a Front face, which has another colour than the low
/// box's Top and Right.
fn the_low_box_hides_the_tall_one(image: &Image, view: &View) -> bool {
    close(view.pixel_at(image, [0.0, 0.0, 50.0]), TOP)
        && close(view.pixel_at(image, [150.0, 0.0, 0.0]), RIGHT)
}

/// The tall box is in the picture at all: a place on its front face that the
/// low box does not cover shows that face's colour.
///
/// The place is (-125, -200, 120). On the line from the eye to it, E + s
/// (-731.2, -1250, -580), the low box's span of y from 100 down to -100 is
/// s from 0.76 to 0.92, where z falls from 259.2 to 166.4: well above the
/// low box's top at z = 50.
fn the_tall_box_shows_above_the_low_one(image: &Image, view: &View) -> bool {
    close(view.pixel_at(image, [-125.0, -200.0, 120.0]), FRONT)
}

/// A nearer face hides a farther one whichever is drawn first.
///
/// Why this fails without a depth buffer: then a pixel keeps whatever was
/// drawn into it last. With the low box listed first the tall box's front
/// face is drawn over it, and the two places show the tall box's colour.
/// Listing the tall box first would hide the fault, which is why both orders
/// are drawn and both must pass. `without_a_depth_buffer_...` below draws
/// exactly that and sees this check fail.
///
/// With a depth buffer the order decides nothing at all, so the two pictures
/// are also the same in every byte. They are two renders by one adapter in
/// one process, which is the only kind of comparison that holds on every
/// system.
#[test]
fn a_nearer_face_hides_a_farther_one_in_either_drawing_order() {
    let view = the_two_box_view();
    let (low_first, tall_first) = a_low_box_in_front_of_a_tall_one();

    let pictures = [(&low_first, "low-first"), (&tall_first, "tall-first")].map(|(mesh, name)| {
        let rendered = render_offscreen(mesh, &view.camera, SIZE).unwrap();
        save_for_a_look(&rendered.image, &format!("two-boxes-{name}"));
        assert!(
            the_tall_box_shows_above_the_low_one(&rendered.image, &view),
            "{name}: the tall box is missing"
        );
        assert!(
            the_low_box_hides_the_tall_one(&rendered.image, &view),
            "{name}: the tall box shows through the low one"
        );
        rendered.image
    });

    report(&format!(
        "kerf-render two boxes: fnv1a64 {:016x}",
        fnv1a64(&pictures[0].rgba)
    ));
    let (low_first, _) = pictures[0].rgba.as_chunks::<4>();
    let (tall_first, _) = pictures[1].rgba.as_chunks::<4>();
    let different = low_first
        .iter()
        .zip(tall_first)
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(
        different, 0,
        "pixels that depend on the order the triangles are listed in"
    );
}

/// The planted fault for the test above: the same two pictures drawn with no
/// depth buffer. The check must fail for the order that draws the tall box
/// last, and it passes by luck for the other. A depth check that looked at
/// one order only could be fooled.
#[test]
fn without_a_depth_buffer_the_check_above_fails() {
    let view = the_two_box_view();
    let (low_first, tall_first) = a_low_box_in_front_of_a_tall_one();
    let no_depth = PassSetup {
        depth: false,
        ..PassSetup::PLAN
    };

    let drawn = render_with(no_depth, &low_first, &view.camera, SIZE).unwrap();
    save_for_a_look(&drawn.image, "two-boxes-low-first-no-depth");
    assert!(the_tall_box_shows_above_the_low_one(&drawn.image, &view));
    assert!(
        !the_low_box_hides_the_tall_one(&drawn.image, &view),
        "with no depth buffer and the tall box drawn last, it must show through"
    );

    let drawn = render_with(no_depth, &tall_first, &view.camera, SIZE).unwrap();
    assert!(the_tall_box_shows_above_the_low_one(&drawn.image, &view));
    assert!(
        the_low_box_hides_the_tall_one(&drawn.image, &view),
        "with the low box drawn last it covers the tall one even with no depth buffer"
    );
}

// ---------------------------------------------------------------------------
// Four samples per pixel
// ---------------------------------------------------------------------------

/// What [`along_the_far_edge_of_the_top`] found.
#[derive(Debug, PartialEq, Eq)]
struct EdgeColumns {
    /// Pixel columns that were looked at.
    looked_at: usize,
    /// Those in which a pixel on the edge is a mix of the two colours that
    /// meet there.
    blended: usize,
}

/// Walks along the far edge of [`the_box`]'s top face and counts the pixel
/// columns in which the edge pixel is a mix of background and face.
///
/// The edge runs from (-150, -100, 50) to (150, -100, 50): the eye is on the
/// +Y side, so this is the edge of the top that is farthest from it. The eye
/// is above the box, so in the picture the background is above this edge and
/// the top face is below it. A straight edge stays straight in the picture,
/// so its height in each pixel column follows from where its two ends land.
///
/// In every column this also checks that two pixels above the edge is
/// background and two pixels below is the face. That holds with any number
/// of samples, and it pins the edge to where the camera puts it.
fn along_the_far_edge_of_the_top(image: &Image, view: &View) -> EdgeColumns {
    let ends = [
        view.place([-150.0, -100.0, 50.0]),
        view.place([150.0, -100.0, 50.0]),
    ];
    // The Right face, +X, is on the left of the picture.
    let ((left_x, left_y), (right_x, right_y)) = (ends[1], ends[0]);
    let slope = (right_y - left_y) / (right_x - left_x);
    // The edge must cross the pixel rows at a slant. Then it cuts each
    // column's pixel at a different height, and covers one, two or three of
    // a pixel's four samples in most columns. A level edge could cover all
    // or none of them along its whole length.
    assert!(
        left_x < right_x && (0.2..0.8).contains(&slope.abs()),
        "the edge runs from ({left_x}, {left_y}) to ({right_x}, {right_y})"
    );

    let pixel = |x: u32, y: u32| image.pixel(x, y).unwrap();
    let mixed = |found: [u8; 4]| {
        !close(found, BACKGROUND)
            && !close(found, TOP)
            && (0..4).all(|channel| {
                let low = BACKGROUND[channel].min(TOP[channel]).saturating_sub(2);
                let high = BACKGROUND[channel].max(TOP[channel]).saturating_add(2);
                (low..=high).contains(&found[channel])
            })
    };

    // Ten pixels in from each end, clear of the box's corners.
    let columns = (left_x.ceil() as u32 + 10)..(right_x.floor() as u32 - 10);
    let mut found = EdgeColumns {
        looked_at: 0,
        blended: 0,
    };
    for x in columns {
        let edge_y = left_y + (f64::from(x) + 0.5 - left_x) * slope;
        let row = edge_y.floor() as u32;
        assert!(
            close(pixel(x, row - 2), BACKGROUND),
            "above the edge at x = {x}"
        );
        assert!(close(pixel(x, row + 2), TOP), "below the edge at x = {x}");

        let on_the_edge = [pixel(x, row - 1), pixel(x, row), pixel(x, row + 1)];
        for found in on_the_edge {
            assert!(
                close(found, BACKGROUND) || close(found, TOP) || mixed(found),
                "{found:?} at the edge at x = {x} is not background, face or a mix of them"
            );
        }
        found.looked_at += 1;
        if on_the_edge.into_iter().any(mixed) {
            found.blended += 1;
        }
    }
    found
}

/// Edges are smoothed: where an edge cuts through a pixel, the pixel is a
/// mix of the colours on either side.
///
/// Why this fails with one sample per pixel: then a pixel is wholly inside a
/// triangle or wholly outside it, so it is exactly the face's colour or
/// exactly the background and never between them. The count would be zero.
/// `with_one_sample_...` below draws exactly that and counts zero.
#[test]
fn an_edge_pixel_is_a_blend_of_the_colours_on_either_side() {
    let view = View::home(BOX.0, BOX.1);
    let rendered = render_offscreen(&the_box(), &view.camera, SIZE).unwrap();

    let found = along_the_far_edge_of_the_top(&rendered.image, &view);
    report(&format!(
        "kerf-render edge: {} of {} pixel columns hold a blend",
        found.blended, found.looked_at
    ));
    // The edge is 421 pixels wide in this view, less ten at each end.
    assert!(found.looked_at >= 200, "{found:?}");
    // With four samples the edge pixel is a mix unless the edge happens to
    // pass between that column's samples. A quarter is asked for, so that an
    // adapter that places its samples differently still passes, and one
    // sample per pixel, which gives none, cannot.
    assert!(found.blended * 4 >= found.looked_at, "{found:?}");
}

/// The planted fault for the test above: the same picture with one sample
/// per pixel. The edge is in the same place, and no pixel on it is a mix.
#[test]
fn with_one_sample_the_check_above_fails() {
    let view = View::home(BOX.0, BOX.1);
    let one_sample = PassSetup {
        samples: 1,
        ..PassSetup::PLAN
    };
    let drawn = render_with(one_sample, &the_box(), &view.camera, SIZE).unwrap();
    save_for_a_look(&drawn.image, "box-one-sample");

    let found = along_the_far_edge_of_the_top(&drawn.image, &view);
    assert!(found.looked_at >= 200, "{found:?}");
    assert_eq!(found.blended, 0, "{found:?}");
}

// ---------------------------------------------------------------------------
// Samples are averaged as light, not as bytes
// ---------------------------------------------------------------------------

/// A white square on black, 64 x 64 pixels, with its four edges running
/// through the middles of pixels, drawn as `setup` says. Returns the pixels
/// that are half covered by the square.
///
/// The set-up, by hand. The eye is out along +Y, level (yaw 90, pitch 0),
/// 340 mm from the origin, and takes in 90 degrees. The solid is a box from
/// (-75, -20, -75) to (75, 20, 75), so the eye sees only its Front face: a
/// square 150 mm on a side, at y = 20, 320 mm in front of the eye. The other
/// faces point away from the eye or are hidden behind that one.
///
/// At 90 degrees the picture reaches as far to each side as the depth: 320
/// mm at the square, over 32 pixels, so 10 mm to the pixel. The square's
/// edges are 75 mm from the middle: 7.5 pixels, at 24.5 and 39.5 across and
/// down. So they run through the middles of columns 24 and 39 and of rows 24
/// and 39.
///
/// A pixel's four samples sit two on each side of any level or upright line
/// through its middle, at an eighth and three eighths of a pixel from it, in
/// the pattern that Vulkan, Direct3D 12 and Metal all use. So the pixels of
/// those rows and columns are exactly half covered. The two pixels nearest
/// each corner of the square are left out: there two edges meet.
///
/// The look is white on black with all of the light ambient, so the square
/// is byte 255 whichever way it faces and the background is byte 0.
fn the_half_covered_pixels(setup: PassSetup) -> Vec<[u8; 4]> {
    let white_on_black = PassSetup {
        shading: Shading {
            background: [0, 0, 0],
            part: [255, 255, 255],
            ambient: 1.0,
            direct: 0.0,
        },
        ..setup
    };
    let camera = Camera {
        target_mm: [0.0, 0.0, 0.0],
        distance_mm: 340.0,
        yaw_degrees: 90.0,
        pitch_degrees: 0.0,
        field_of_view_degrees: 90.0,
    };
    let size = ImageSize {
        width: 64,
        height: 64,
    };
    let mesh = box_mesh([-75.0, -20.0, -75.0], [75.0, 20.0, 75.0]);
    let image = render_with(white_on_black, &mesh, &camera, size)
        .unwrap()
        .image;
    save_for_a_look(
        &image,
        match setup.averaging {
            Averaging::InLinearLight => "white-square-linear-light",
            Averaging::OfShownBytes => "white-square-bytes",
        },
    );

    // This checks the set-up's own arithmetic against the camera's.
    let view = View::new(camera, size);
    let (x, y) = view.place([-75.0, 20.0, 75.0]);
    assert!(
        (x - 39.5).abs() < 1e-6 && (y - 24.5).abs() < 1e-6,
        "({x}, {y})"
    );

    let pixel = |x: u32, y: u32| image.pixel(x, y).unwrap();
    let (white, black) = ([255, 255, 255, 255], [0, 0, 0, 255]);
    // Well inside the square, and well outside it.
    assert!(close(pixel(32, 32), white), "{:?}", pixel(32, 32));
    assert!(close(pixel(2, 2), black), "{:?}", pixel(2, 2));

    let mut half_covered = Vec::new();
    for along in 27..=36 {
        for edge in [24, 39] {
            // One pixel out from each edge is all black, one pixel in is
            // all white, with any number of samples.
            let (outside, inside) = if edge == 24 { (23, 25) } else { (40, 38) };
            for (found, colour) in [
                (pixel(along, outside), black),
                (pixel(outside, along), black),
                (pixel(along, inside), white),
                (pixel(inside, along), white),
            ] {
                assert!(close(found, colour), "{found:?} beside the edge at {edge}");
            }
            half_covered.push(pixel(along, edge));
            half_covered.push(pixel(edge, along));
        }
    }
    half_covered
}

/// A pixel half covered by white on black holds half the light, which a
/// screen holds as byte 188, not half the byte, 128.
///
/// By hand: half the light is 0.5. As a screen holds it that is 1.055 x 0.5
/// ^ (1 / 2.4) - 0.055 = 1.055 x 0.749154 - 0.055 = 0.735357, times 255 =
/// 187.5. The tolerance, fixed before the first run, is 2: an adapter may
/// store 187 or 188, and none stores 128.
///
/// Why this fails if samples are averaged as bytes: two samples of 255 and
/// two of 0 average to 127.5. `averaging_bytes_...` below draws exactly that
/// and finds 128.
#[test]
fn a_half_covered_pixel_holds_half_the_light() {
    let found = the_half_covered_pixels(PassSetup::PLAN);
    assert_eq!(found.len(), 40);
    report(&format!(
        "kerf-render half-covered white on black: {:?} (half the light is 188, half the byte is 128)",
        found[0]
    ));
    for pixel in found {
        assert!(close(pixel, [188, 188, 188, 255]), "{pixel:?}");
    }
}

/// The planted fault for the test above: the same picture with each sample
/// stored as a byte and the bytes averaged. The same pixels hold 128, and
/// the check above would fail on every one of them.
#[test]
fn averaging_bytes_fails_the_check_above() {
    let bytes = PassSetup {
        averaging: Averaging::OfShownBytes,
        ..PassSetup::PLAN
    };
    let found = the_half_covered_pixels(bytes);
    assert_eq!(found.len(), 40);
    for pixel in found {
        assert!(close(pixel, [128, 128, 128, 255]), "{pixel:?}");
        assert!(!close(pixel, [188, 188, 188, 255]), "{pixel:?}");
    }
}

/// Averaging as light changes edge pixels and nothing else: a pixel that is
/// wholly one colour is the same either way.
///
/// The picture is the home view of the tall thin box, drawn both ways. A
/// pixel differs between the two only where an edge cuts it. Those are few,
/// and there are some: the box's outline is about 1,300 pixels long.
#[test]
fn averaging_as_light_changes_only_the_edges() {
    let mesh = box_mesh(TALL.0, TALL.1);
    let camera = Camera::home(TALL.0, TALL.1);
    let bytes = PassSetup {
        averaging: Averaging::OfShownBytes,
        ..PassSetup::PLAN
    };
    let as_light = render_offscreen(&mesh, &camera, SIZE).unwrap().image;
    let as_bytes = render_with(bytes, &mesh, &camera, SIZE).unwrap().image;
    save_for_a_look(&as_light, "tall-box-home-linear-light");
    save_for_a_look(&as_bytes, "tall-box-home-bytes");

    let (light, _) = as_light.rgba.as_chunks::<4>();
    let (bytes, _) = as_bytes.rgba.as_chunks::<4>();
    let mut differing = 0;
    for (light, bytes) in light.iter().zip(bytes) {
        if !close(*light, *bytes) {
            differing += 1;
            // Light averaged as light is never darker than the same light
            // averaged as bytes: the curve from light to bytes bulges up.
            assert!(
                brightness(*light) > brightness(*bytes),
                "{light:?} and {bytes:?}"
            );
        }
    }
    report(&format!(
        "kerf-render linear light: {differing} of {} pixels differ from byte averaging",
        light.len()
    ));
    assert!(
        (200..5000).contains(&differing),
        "{differing} pixels differ"
    );
}

// ---------------------------------------------------------------------------
// Failures are errors, not panics
// ---------------------------------------------------------------------------

#[test]
fn a_picture_with_no_pixels_or_too_many_is_an_error() {
    let camera = Camera::home(BOX.0, BOX.1);
    let mesh = the_box();
    for (width, height) in [(0, 720), (1280, 0), (8193, 720), (1280, 8193)] {
        assert_eq!(
            render_offscreen(&mesh, &camera, ImageSize { width, height }),
            Err(RenderError::BadSize {
                width,
                height,
                largest: 8192
            })
        );
    }
}

/// A picture may be exactly as long as the longest side that is allowed:
/// 8,192 pixels is drawn, across and down.
///
/// The field of view is that of the shorter side, 2 pixels, so the box is
/// about 2 pixels across in the middle of the long side and the ends of the
/// picture are empty.
#[test]
fn a_picture_of_exactly_the_longest_side_is_drawn() {
    let largest = ImageSize {
        width: 8192,
        height: 8192,
    };
    assert_eq!(check_size(largest, 8192), Ok(()));

    let camera = Camera::home(BOX.0, BOX.1);
    for (width, height) in [(8192, 2), (2, 8192)] {
        let drawn = render_offscreen(&the_box(), &camera, ImageSize { width, height });
        let image = match drawn {
            Ok(rendered) => rendered.image,
            Err(error) => panic!("a picture of {width} x {height} must be drawn: {error}"),
        };
        assert_eq!(image.rgba.len(), 8192 * 2 * 4);
        let end = image.pixel(0, 0).unwrap();
        let middle = image.pixel(width / 2, height / 2).unwrap();
        assert!(close(end, BACKGROUND), "{width} x {height}: {end:?}");
        assert!(!close(middle, BACKGROUND), "{width} x {height}: {middle:?}");
    }
}

#[test]
fn a_mesh_that_cannot_be_drawn_is_an_error() {
    let mut mesh = the_box();
    mesh.triangles[0][0] = 99;
    let error = render_offscreen(&mesh, &Camera::home(BOX.0, BOX.1), SIZE).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the solid cannot be drawn: a triangle uses corner 99, but the mesh has only 8 corners"
    );
}

#[test]
fn a_camera_that_cannot_be_used_is_an_error() {
    let camera = Camera {
        distance_mm: -1.0,
        ..Camera::home(BOX.0, BOX.1)
    };
    let error = render_offscreen(&the_box(), &camera, SIZE).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the camera cannot be used: its distance is -1 mm, and it must be more than 0"
    );

    // The same through the app's way in, and the renderer still draws
    // afterwards.
    let gpu = Headless::new().unwrap();
    let texture = target(&gpu, 64, 48, TARGET_FORMAT);
    let mut renderer = SceneRenderer::new(&gpu.device, &gpu.queue).unwrap();
    renderer.set_mesh(&the_box()).unwrap();
    assert!(matches!(
        renderer.draw(&camera, &texture),
        Err(RenderError::BadCamera(_))
    ));
    renderer
        .draw(&Camera::home(BOX.0, BOX.1), &texture)
        .unwrap();
}

/// An error that the device raises comes back as a value, and its message
/// is one line. Without the error scopes in `guarded` the graphics library
/// would panic here, and its own message for this error has seven lines.
#[test]
fn an_error_from_the_device_is_returned_and_does_not_panic() {
    let gpu = Headless::new().unwrap();
    let result = guarded(&gpu.device, "making a texture that is too large", || {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("too large"),
            size: wgpu::Extent3d {
                width: 100_000,
                height: 100_000,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TARGET_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
    });
    let error = result.map(|_| ()).unwrap_err();
    assert!(
        matches!(
            &error,
            RenderError::Gpu { doing: "making a texture that is too large", message }
                if !message.is_empty()
        ),
        "{error:?}"
    );
    let shown = error.to_string();
    assert!(
        !shown.contains('\n') && !shown.contains("  "),
        "the message is not one line: {shown:?}"
    );
}

// ---------------------------------------------------------------------------
// The app's way in: a texture on a device the caller owns
// ---------------------------------------------------------------------------

fn target(gpu: &Headless, width: u32, height: u32, format: wgpu::TextureFormat) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("test target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

/// One renderer draws into textures of different sizes and shapes, one after
/// another, as the app's does when its panel is resized. The box is in the
/// middle of each picture and the corner of each is background.
#[test]
fn one_renderer_draws_into_textures_of_different_sizes() {
    let gpu = Headless::new().unwrap();
    let camera = Camera::home(BOX.0, BOX.1);
    let mut renderer = SceneRenderer::new(&gpu.device, &gpu.queue).unwrap();
    renderer.set_mesh(&the_box()).unwrap();

    for (width, height) in [(320, 180), (200, 120), (120, 200), (320, 180)] {
        let texture = target(&gpu, width, height, TARGET_FORMAT);
        renderer.draw(&camera, &texture).unwrap();
        let image = Image {
            size: ImageSize { width, height },
            rgba: read_back(&gpu.device, &gpu.queue, &texture).unwrap(),
        };
        let corner = image.pixel(0, 0).unwrap();
        let middle = image.pixel(width / 2, height / 2).unwrap();
        assert!(close(corner, BACKGROUND), "{width} x {height}: {corner:?}");
        assert!(!close(middle, BACKGROUND), "{width} x {height}: {middle:?}");
    }
}

/// The mesh is handed over once and drawn from any camera after that, which
/// is what turning the view in the app does.
///
/// A renderer with no mesh draws the background. With a mesh, a quarter turn
/// shows another picture, and turning back shows the first one again, byte
/// for byte. A new mesh takes the old one's place, and an empty one leaves
/// the background.
#[test]
fn a_mesh_is_set_once_and_drawn_from_any_camera() {
    let gpu = Headless::new().unwrap();
    let size = ImageSize {
        width: 320,
        height: 180,
    };
    let home = Camera::home(BOX.0, BOX.1);
    let turned = Camera {
        yaw_degrees: home.yaw_degrees + 90.0,
        ..home
    };
    let mut renderer = SceneRenderer::new(&gpu.device, &gpu.queue).unwrap();

    let nothing = picture(&mut renderer, &home, size).unwrap();
    assert!(close(nothing.pixel(160, 90).unwrap(), BACKGROUND));

    renderer.set_mesh(&the_box()).unwrap();
    let first = picture(&mut renderer, &home, size).unwrap();
    let quarter_turn = picture(&mut renderer, &turned, size).unwrap();
    let back_again = picture(&mut renderer, &home, size).unwrap();
    assert!(!close(first.pixel(160, 90).unwrap(), BACKGROUND));
    assert!(first != quarter_turn, "a quarter turn changed nothing");
    assert!(first == back_again, "turning back gave another picture");

    // A mesh that cannot be drawn is refused, and the one before it stays.
    let mut broken = the_box();
    broken.triangles[0][0] = 99;
    assert!(matches!(
        renderer.set_mesh(&broken),
        Err(RenderError::BadMesh(_))
    ));
    assert!(picture(&mut renderer, &home, size).unwrap() == first);

    // A smaller box in the same view leaves the place where the first
    // one's Right face was to the background.
    renderer
        .set_mesh(&box_mesh([-15.0, -10.0, -5.0], [15.0, 10.0, 5.0]))
        .unwrap();
    let smaller = picture(&mut renderer, &home, size).unwrap();
    let view = View::new(home, size);
    assert!(close(view.pixel_at(&first, [150.0, 0.0, 0.0]), RIGHT));
    assert!(close(
        view.pixel_at(&smaller, [150.0, 0.0, 0.0]),
        BACKGROUND
    ));
    assert!(!close(smaller.pixel(160, 90).unwrap(), BACKGROUND));

    renderer.set_mesh(&Mesh::default()).unwrap();
    assert!(picture(&mut renderer, &home, size).unwrap() == nothing);
}

/// The same scene gives the same bytes: drawn twice by one renderer, and
/// drawn through [`render_offscreen`], which starts a device of its own. The
/// app's way in and the command line's way in are one piece of code, and
/// this is what that buys.
///
/// It also reports how long the adapter takes to start, how long the first
/// full-size picture takes with the pipelines still to be built and the mesh
/// to be sent, and how long the next one takes. Run this test alone for
/// times that mean something; beside the other tests it shares the processor
/// with them.
#[test]
fn the_same_scene_gives_the_same_bytes_every_time() {
    let camera = Camera::home(BOX.0, BOX.1);
    let mesh = the_box();

    let started = Instant::now();
    let gpu = Headless::new().unwrap();
    let start_up = started.elapsed();
    let texture = target(&gpu, SIZE.width, SIZE.height, TARGET_FORMAT);

    let started = Instant::now();
    let mut renderer = SceneRenderer::new(&gpu.device, &gpu.queue).unwrap();
    renderer.set_mesh(&mesh).unwrap();
    renderer.draw(&camera, &texture).unwrap();
    let first = read_back(&gpu.device, &gpu.queue, &texture).unwrap();
    let first_took = started.elapsed();

    let started = Instant::now();
    renderer.draw(&camera, &texture).unwrap();
    let second = read_back(&gpu.device, &gpu.queue, &texture).unwrap();
    let second_took = started.elapsed();

    report(&format!(
        "kerf-render timing: adapter start-up {} ms, first 1280 x 720 picture {} ms, \
         next picture {} ms, on {}",
        start_up.as_millis(),
        first_took.as_millis(),
        second_took.as_millis(),
        gpu.adapter.name
    ));
    assert!(
        first == second,
        "two pictures of one scene on one device differ"
    );

    let offscreen = render_offscreen(&mesh, &camera, SIZE).unwrap();
    assert_eq!(offscreen.adapter, gpu.adapter);
    assert!(
        offscreen.image.rgba == first,
        "the offscreen picture differs from the one drawn into a texture"
    );
}

/// The finishing pass changes no byte.
///
/// The picture is averaged in a texture of an sRGB format, which the adapter
/// keeps as the bytes a screen holds. The texture that was asked for must
/// hold those same bytes, and gets them through a pass that reads light and
/// turns it back into bytes itself. Here both textures are copied out and
/// compared: every byte of the box, its edges and the background is the
/// same.
///
/// Why this would fail: a curve in the finishing pass that is not the exact
/// opposite of the adapter's, a picture shifted by a pixel, or one that is
/// upside down.
#[test]
fn the_finishing_pass_changes_no_byte() {
    let gpu = Headless::new().unwrap();
    let texture = target(&gpu, SIZE.width, SIZE.height, TARGET_FORMAT);
    let mut renderer = SceneRenderer::new(&gpu.device, &gpu.queue).unwrap();
    renderer.set_mesh(&the_box()).unwrap();
    renderer
        .draw(&Camera::home(BOX.0, BOX.1), &texture)
        .unwrap();

    let asked_for = read_back(&gpu.device, &gpu.queue, &texture).unwrap();
    let averaged = read_back(
        &gpu.device,
        &gpu.queue,
        renderer.averaged_texture().unwrap(),
    )
    .unwrap();
    let (asked_for, _) = asked_for.as_chunks::<4>();
    let (averaged, _) = averaged.as_chunks::<4>();
    assert_eq!(asked_for.len(), 1280 * 720);
    // More than a handful of colours: the edges are in the comparison.
    let colours: std::collections::HashSet<_> = asked_for.iter().collect();
    assert!(colours.len() > 20, "{} colours", colours.len());
    let different = asked_for
        .iter()
        .zip(averaged)
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(different, 0, "pixels the finishing pass changed");
}

#[test]
fn a_texture_of_the_wrong_format_is_an_error() {
    let gpu = Headless::new().unwrap();
    let texture = target(&gpu, 64, 48, wgpu::TextureFormat::Bgra8Unorm);
    let mut renderer = SceneRenderer::new(&gpu.device, &gpu.queue).unwrap();
    let error = renderer
        .draw(&Camera::home(BOX.0, BOX.1), &texture)
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "the texture to draw into cannot be used: \
         its format is Bgra8Unorm, and it must be Rgba8Unorm"
    );
}

/// A texture of the wrong kind is refused in this crate's words, before the
/// device has to refuse it in its own: one of three dimensions, one with two
/// layers, one with two mip levels, one with four samples per pixel, and one
/// that was not made to be drawn into. The renderer still draws afterwards.
#[test]
fn a_texture_of_the_wrong_kind_is_refused_in_our_words() {
    let gpu = Headless::new().unwrap();
    let camera = Camera::home(BOX.0, BOX.1);
    let mut renderer = SceneRenderer::new(&gpu.device, &gpu.queue).unwrap();
    renderer.set_mesh(&the_box()).unwrap();

    let drawn_into = wgpu::TextureUsages::RENDER_ATTACHMENT;
    let texture = |dimension, layers, mip_level_count, sample_count, usage| {
        guarded(&gpu.device, "making a texture for a test", || {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("test target of the wrong kind"),
                size: wgpu::Extent3d {
                    width: 64,
                    height: 48,
                    depth_or_array_layers: layers,
                },
                mip_level_count,
                sample_count,
                dimension,
                format: TARGET_FORMAT,
                usage,
                view_formats: &[],
            })
        })
        .unwrap()
    };
    let (flat, solid) = (wgpu::TextureDimension::D2, wgpu::TextureDimension::D3);
    let cases = [
        (
            texture(solid, 2, 1, 1, drawn_into),
            "it is 3-dimensional, and it must be 2-dimensional",
        ),
        (
            texture(flat, 2, 1, 1, drawn_into),
            "it has 2 layers, and it must have one",
        ),
        (
            texture(flat, 1, 2, 1, drawn_into),
            "it has 2 mip levels, and it must have one",
        ),
        (
            texture(flat, 1, 1, 4, drawn_into),
            "it has 4 samples per pixel, and it must have one: \
             the samples are kept inside the renderer",
        ),
        (
            texture(flat, 1, 1, 1, wgpu::TextureUsages::COPY_SRC),
            "it was not made as a render attachment",
        ),
    ];
    let mut wrong = Vec::new();
    for (texture, problem) in &cases {
        let found = renderer.draw(&camera, texture);
        if found != Err(RenderError::BadTarget((*problem).to_owned())) {
            wrong.push(format!("wanted \"{problem}\", found {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));

    renderer
        .draw(&camera, &target(&gpu, 64, 48, TARGET_FORMAT))
        .unwrap();
}

/// A mesh with more triangles than fit in one buffer on the device is
/// refused by its number of triangles.
///
/// A corner is sent as six numbers of four bytes, 24 bytes, and a triangle
/// as three corners, 72 bytes. The device here is asked to allow buffers of
/// 4,096 bytes at most, in place of the 256 MiB every adapter allows, so
/// that a small mesh meets the limit: 4,096 / 72 = 56.9, so 56 triangles
/// fit. Four boxes are 48 triangles, 3,456 bytes, and are drawn. Five boxes
/// are 60 triangles, 4,320 bytes, and are refused. The same sum for 256 MiB,
/// 268,435,456 / 72, gives 3,728,270 triangles.
///
/// The picture is 16 x 16 so that reading it back, 16 rows padded to 256
/// bytes, fits in a buffer of 4,096 bytes too.
#[test]
fn a_mesh_too_large_for_one_buffer_is_refused_by_its_triangle_count() {
    let gpu = Headless::with_limits(|limits| wgpu::Limits {
        max_buffer_size: 4096,
        ..limits
    })
    .unwrap();
    let boxes = |count: usize| (1..count).fold(the_box(), |all, _| together(all, &the_box()));
    let camera = Camera::home(BOX.0, BOX.1);
    let size = ImageSize {
        width: 16,
        height: 16,
    };
    let mut renderer = SceneRenderer::new(&gpu.device, &gpu.queue).unwrap();

    renderer.set_mesh(&boxes(4)).unwrap();
    let before = picture(&mut renderer, &camera, size).unwrap();
    assert!(!close(before.pixel(8, 8).unwrap(), BACKGROUND));

    assert_eq!(
        renderer.set_mesh(&boxes(5)),
        Err(RenderError::BadMesh(
            "it has 60 triangles, and this graphics adapter draws at most 56 at once".to_owned()
        ))
    );
    // The mesh that was set before stays.
    assert!(picture(&mut renderer, &camera, size).unwrap() == before);
}

/// A device that is already lost when it is used, as after a driver has
/// restarted, makes nothing here panic and never yields a picture. `destroy`
/// loses the device on purpose.
///
/// Drawing on a lost device may report nothing: the graphics library tells
/// the device's owner about the loss through the device's lost callback, and
/// lets later calls pass without doing anything. What must hold is that
/// nothing panics, that an error is a typed one, and that reading back, and
/// so the offscreen way in, which draws and reads back, fails with an error.
///
/// Before the map request in `read_back` was put inside an error scope, this
/// test panicked inside the graphics library.
///
/// This is a loss before the wait in `read_back`. A device that is lost
/// during that wait is another matter: wgpu 30 panics inside `Device::poll`,
/// as the comment at the wait shows, and no test can produce that.
#[test]
fn a_device_lost_before_the_wait_is_an_error_and_never_a_picture() {
    let gpu = Headless::new().unwrap();
    let camera = Camera::home(BOX.0, BOX.1);
    let texture = target(&gpu, 64, 48, TARGET_FORMAT);
    let mut renderer = SceneRenderer::new(&gpu.device, &gpu.queue).unwrap();
    renderer.set_mesh(&the_box()).unwrap();
    gpu.device.destroy();

    let drawn = renderer.draw(&camera, &texture);
    assert!(
        matches!(drawn, Ok(()) | Err(RenderError::Gpu { .. })),
        "{drawn:?}"
    );
    let read = read_back(&gpu.device, &gpu.queue, &texture);
    assert!(matches!(read, Err(RenderError::ReadBack(_))), "{read:?}");
    let size = ImageSize {
        width: 64,
        height: 48,
    };
    let offscreen = picture(&mut renderer, &camera, size);
    assert!(
        matches!(
            offscreen,
            Err(RenderError::Gpu { .. } | RenderError::ReadBack(_))
        ),
        "{offscreen:?}"
    );
    let sent = renderer.set_mesh(&the_box());
    assert!(
        matches!(sent, Ok(()) | Err(RenderError::Gpu { .. })),
        "{sent:?}"
    );
    report(&format!(
        "kerf-render lost device: draw {drawn:?}; read back {read:?}; \
         draw and read back {offscreen:?}; set mesh {sent:?}"
    ));
}

mod scenes;
