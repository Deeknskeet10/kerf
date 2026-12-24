// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests that draw a picture and look at its pixels.
//!
//! They run on whatever adapter the machine has: a GPU, Mesa's software
//! Vulkan driver in the Nix sandbox, a software Direct3D adapter on a Windows
//! runner, Metal on macOS. So no test here compares against a stored picture.
//! Each one works out from the geometry where a thing must be, and looks
//! there.
//!
//! The shader colours a face by the direction it points in, so every face of
//! a box has a colour of its own and the test knows it in advance.

use std::io::Write as _;
use std::time::Instant;

use glam::{DMat4, DVec3};
use kerf_geom::Mesh;

use super::*;
use crate::renderer::BACKGROUND;
use crate::test_shapes::{box_mesh, together};

/// The size the milestone 0 plan fixes for the offscreen picture.
const SIZE: ImageSize = ImageSize {
    width: 1280,
    height: 720,
};

// ---------------------------------------------------------------------------
// The view, and where things land in it
// ---------------------------------------------------------------------------

/// The eye, in millimetres. It is in front of the box (low Y), to its right
/// (high X) and above it (high Z), so of any box it sees the +X, -Y and +Z
/// faces. No two of its coordinates are equal, so no edge of a box comes out
/// level or upright in the picture.
const EYE: DVec3 = DVec3::new(600.0, -700.0, 500.0);

/// The view every picture here is drawn from: from [`EYE`] towards the
/// origin, Z up, 35 degrees from the top of the picture to the bottom.
struct View {
    clip_from_world: DMat4,
}

impl View {
    fn new() -> Self {
        let camera_from_world = DMat4::look_at_rh(EYE, DVec3::ZERO, DVec3::Z);
        // Depth 0 to 1, as the renderer expects. The eye is 1,049 mm from
        // the origin, so everything drawn here lies between 100 and 3,000.
        let clip_from_camera = DMat4::perspective_rh(
            35f64.to_radians(),
            f64::from(SIZE.width) / f64::from(SIZE.height),
            100.0,
            3000.0,
        );
        Self {
            clip_from_world: clip_from_camera * camera_from_world,
        }
    }

    fn scene<'a>(&self, mesh: &'a Mesh) -> Scene<'a> {
        Scene {
            mesh,
            clip_from_world: self.clip_from_world.as_mat4().to_cols_array_2d(),
        }
    }

    /// Where a point of the world lands in the picture: pixels from the left
    /// edge and pixels down from the top edge. The pixel in column `i` and
    /// row `j` covers `i..i + 1` by `j..j + 1`.
    fn place(&self, world: [f64; 3]) -> (f64, f64) {
        let clip = self
            .clip_from_world
            .project_point3(DVec3::from_array(world));
        (
            (clip.x + 1.0) / 2.0 * f64::from(SIZE.width),
            (1.0 - clip.y) / 2.0 * f64::from(SIZE.height),
        )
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

/// The colour of a face that points along `normal`: the shader's
/// `normal * 0.5 + 0.5`, so 1 gives 255, -1 gives 0, and 0 gives 127.5, which
/// an adapter may store as 127 or as 128.
fn facing(normal: [i8; 3]) -> [u8; 4] {
    let channel = |component: i8| match component {
        1 => 255,
        -1 => 0,
        _ => 128,
    };
    [
        channel(normal[0]),
        channel(normal[1]),
        channel(normal[2]),
        255,
    ]
}

/// True if two colours are the same to within 2 in every channel.
fn close(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2)
}

/// The box most pictures here show: 300 x 200 x 100 mm, centred on the
/// origin. Not a lumber size on purpose.
fn the_box() -> Mesh {
    box_mesh([-150.0, -100.0, -50.0], [150.0, 100.0, 50.0])
}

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

/// True if this run was told to draw with Mesa's software Vulkan driver and
/// nothing else. The flake's `test` check does that, and so does
/// `VK_DRIVER_FILES="$KERF_LAVAPIPE_ICD" cargo test` in the dev shell. The
/// tests only read these variables: setting one from Rust is unsafe code.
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

/// Says which driver draws the pictures in this run.
///
/// Where the run asked for the software Vulkan driver, anything else fails:
/// a picture that quietly came from a GPU, or from an `OpenGL` fallback after
/// the Vulkan driver failed to load, must not pass for a software Vulkan one.
#[test]
fn the_adapter_that_draws_is_reported() {
    let gpu = Headless::new().unwrap();
    report(&format!("kerf-render adapter: {}", gpu.adapter));

    assert!(!gpu.adapter.name.is_empty());
    if software_vulkan_was_asked_for() {
        assert!(
            gpu.adapter.is_software_vulkan(),
            "VK_DRIVER_FILES names Mesa's software Vulkan driver, but the adapter is: {}",
            gpu.adapter
        );
    }
}

// ---------------------------------------------------------------------------
// The box is there
// ---------------------------------------------------------------------------

/// The picture has the size that was asked for and shows the box where the
/// geometry says it is.
///
/// Why this fails if drawing is broken: a picture with nothing in it is one
/// flat colour, and then the three places below, which are the centres of
/// the three faces the eye sees, are background and not three different face
/// colours. A picture that is upside down or mirrored has other faces at
/// those places. A box drawn inside out shows the three faces the eye cannot
/// see, which have the opposite colours.
#[test]
fn the_box_is_in_the_picture() {
    let view = View::new();
    let mesh = the_box();

    let started = Instant::now();
    let rendered = render_offscreen(&view.scene(&mesh), SIZE).unwrap();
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

    // The eye looks at the origin, the middle of the box, so that point is
    // the middle of the picture. This checks the test's own arithmetic.
    let (x, y) = view.place([0.0, 0.0, 0.0]);
    assert!((x - 640.0).abs() < 1e-9 && (y - 360.0).abs() < 1e-9);

    // The box is well inside the picture, so its corners are background.
    for (x, y) in [(0, 0), (1279, 0), (0, 719), (1279, 719)] {
        let found = image.pixel(x, y).unwrap();
        assert!(close(found, BACKGROUND), "corner ({x}, {y}) is {found:?}");
    }
    assert_eq!(image.pixel(1280, 0), None);
    assert_eq!(image.pixel(0, 720), None);

    // The centre of each face the eye sees shows that face's colour.
    for (centre, normal) in [
        ([150.0, 0.0, 0.0], [1, 0, 0]),
        ([0.0, -100.0, 0.0], [0, -1, 0]),
        ([0.0, 0.0, 50.0], [0, 0, 1]),
    ] {
        let found = view.pixel_at(image, centre);
        assert!(
            close(found, facing(normal)),
            "the face pointing {normal:?} shows {found:?}, not {:?}",
            facing(normal)
        );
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
    let rendered = render_offscreen(&View::new().scene(&Mesh::default()), size).unwrap();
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

// ---------------------------------------------------------------------------
// The depth buffer
// ---------------------------------------------------------------------------

/// A low box in front of a tall one, both in one mesh, and the same mesh
/// again with its triangles listed in the opposite order.
///
/// One box alone cannot test the depth buffer: the renderer skips the faces
/// that point away from the eye, and the faces of one box that point towards
/// it never overlap. Here they do. The low box is [`the_box`]; the tall one
/// stands 100 mm behind it.
fn a_low_box_in_front_of_a_tall_one() -> (Mesh, Mesh) {
    let tall = box_mesh([-350.0, 200.0, -250.0], [100.0, 300.0, 150.0]);
    let low_first = together(the_box(), &tall);
    let mut tall_first = low_first.clone();
    tall_first.triangles.reverse();
    (low_first, tall_first)
}

/// True if the low box hides the tall one at the two places where it must.
///
/// Both places are on the line from the eye, E = (600, -700, 500), through
/// the centre of a face of the low box, P. The line is E + s (P - E), and it
/// meets the plane of the tall box's front face, y = 200, where
/// -700 + 700 s = 200, so s = 9/7.
///
/// - P = (0, 0, 50), the top face. At s = 9/7: x = 600 - 600 * 9/7 = -171.4
///   and z = 500 - 450 * 9/7 = -78.6.
/// - P = (150, 0, 0), the +X face. At s = 9/7: x = 600 - 450 * 9/7 = 21.4
///   and z = 500 - 500 * 9/7 = -142.9.
///
/// The tall box's front face spans x from -350 to 100 and z from -250 to
/// 150, so both lines hit it, behind the low box. The pixel at P is covered
/// by a face of each box, and the low box's is the nearer one.
fn the_low_box_hides_the_tall_one(image: &Image, view: &View) -> bool {
    close(view.pixel_at(image, [0.0, 0.0, 50.0]), facing([0, 0, 1]))
        && close(view.pixel_at(image, [150.0, 0.0, 0.0]), facing([1, 0, 0]))
}

/// The tall box is in the picture at all: a place on its front face that the
/// low box does not cover shows that face's colour.
///
/// The place is (-125, 200, 120). On the line from the eye to it,
/// E + s (-725, 900, -380), the low box's span of y from -100 to 100 is s
/// from 2/3 to 8/9, where z falls from 246.7 to 162.2: well above the low
/// box's top at z = 50.
fn the_tall_box_shows_above_the_low_one(image: &Image, view: &View) -> bool {
    close(
        view.pixel_at(image, [-125.0, 200.0, 120.0]),
        facing([0, -1, 0]),
    )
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
    let view = View::new();
    let (low_first, tall_first) = a_low_box_in_front_of_a_tall_one();

    let pictures = [(&low_first, "low-first"), (&tall_first, "tall-first")].map(|(mesh, name)| {
        let rendered = render_offscreen(&view.scene(mesh), SIZE).unwrap();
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
    let view = View::new();
    let (low_first, tall_first) = a_low_box_in_front_of_a_tall_one();
    let no_depth = PassSetup {
        depth: false,
        ..PassSetup::PLAN
    };

    let drawn = render_with(no_depth, &view.scene(&low_first), SIZE).unwrap();
    save_for_a_look(&drawn.image, "two-boxes-low-first-no-depth");
    assert!(the_tall_box_shows_above_the_low_one(&drawn.image, &view));
    assert!(
        !the_low_box_hides_the_tall_one(&drawn.image, &view),
        "with no depth buffer and the tall box drawn last, it must show through"
    );

    let drawn = render_with(no_depth, &view.scene(&tall_first), SIZE).unwrap();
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
/// The edge runs from (-150, 100, 50) to (150, 100, 50). The eye is above
/// the box, so in the picture the background is above this edge and the top
/// face, the one that points along +Z, is below it. A straight edge stays
/// straight in the picture, so its height in each pixel column follows from
/// where its two ends land.
///
/// In every column this also checks that two pixels above the edge is
/// background and two pixels below is the face. That holds with any number
/// of samples, and it pins the edge to where the geometry puts it.
fn along_the_far_edge_of_the_top(image: &Image, view: &View) -> EdgeColumns {
    let (left_x, left_y) = view.place([-150.0, 100.0, 50.0]);
    let (right_x, right_y) = view.place([150.0, 100.0, 50.0]);
    let slope = (right_y - left_y) / (right_x - left_x);
    // The edge must cross the pixel rows at a slant. Then it cuts each
    // column's pixel at a different height, and covers one, two or three of
    // a pixel's four samples in most columns. A level edge could cover all
    // or none of them along its whole length.
    assert!(
        left_x < right_x && (0.2..0.8).contains(&slope.abs()),
        "the edge runs from ({left_x}, {left_y}) to ({right_x}, {right_y})"
    );

    let face = facing([0, 0, 1]);
    let pixel = |x: u32, y: u32| image.pixel(x, y).unwrap();
    let mixed = |found: [u8; 4]| {
        !close(found, BACKGROUND)
            && !close(found, face)
            && (0..4).all(|channel| {
                let low = BACKGROUND[channel].min(face[channel]).saturating_sub(2);
                let high = BACKGROUND[channel].max(face[channel]).saturating_add(2);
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
        assert!(close(pixel(x, row + 2), face), "below the edge at x = {x}");

        let on_the_edge = [pixel(x, row - 1), pixel(x, row), pixel(x, row + 1)];
        for found in on_the_edge {
            assert!(
                close(found, BACKGROUND) || close(found, face) || mixed(found),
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
    let view = View::new();
    let rendered = render_offscreen(&view.scene(&the_box()), SIZE).unwrap();

    let found = along_the_far_edge_of_the_top(&rendered.image, &view);
    report(&format!(
        "kerf-render edge: {} of {} pixel columns hold a blend",
        found.blended, found.looked_at
    ));
    // The edge is 250 pixels wide in this view, less ten at each end.
    assert!(found.looked_at >= 200, "{found:?}");
    // With four samples the edge pixel is a mix unless the edge happens to
    // pass between that column's samples. With the usual sample positions
    // two columns in three hold a mix: 152 of 230 on both drivers this was
    // written with. A quarter is asked for, so that an adapter that places
    // its samples differently still passes, and one sample per pixel, which
    // gives none, cannot.
    assert!(found.blended * 4 >= found.looked_at, "{found:?}");
}

/// The planted fault for the test above: the same picture with one sample
/// per pixel. The edge is in the same place, and no pixel on it is a mix.
#[test]
fn with_one_sample_the_check_above_fails() {
    let view = View::new();
    let one_sample = PassSetup {
        samples: 1,
        ..PassSetup::PLAN
    };
    let drawn = render_with(one_sample, &view.scene(&the_box()), SIZE).unwrap();
    save_for_a_look(&drawn.image, "box-one-sample");

    let found = along_the_far_edge_of_the_top(&drawn.image, &view);
    assert!(found.looked_at >= 200, "{found:?}");
    assert_eq!(found.blended, 0, "{found:?}");
}

// ---------------------------------------------------------------------------
// Failures are errors, not panics
// ---------------------------------------------------------------------------

#[test]
fn a_picture_with_no_pixels_or_too_many_is_an_error() {
    let view = View::new();
    let mesh = the_box();
    for (width, height) in [(0, 720), (1280, 0), (8193, 720), (1280, 8193)] {
        assert_eq!(
            render_offscreen(&view.scene(&mesh), ImageSize { width, height }),
            Err(RenderError::BadSize {
                width,
                height,
                largest: 8192
            })
        );
    }
}

#[test]
fn a_mesh_that_cannot_be_drawn_is_an_error() {
    let mut mesh = the_box();
    mesh.triangles[0][0] = 99;
    let error = render_offscreen(&View::new().scene(&mesh), SIZE).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the solid cannot be drawn: a triangle uses corner 99, but the mesh has only 8 corners"
    );
}

/// An error that the device raises comes back as a value. Without the error
/// scopes in `guarded` the graphics library would panic here.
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

/// One renderer draws into textures of different sizes, one after another,
/// as the app's does when its panel is resized. The box is in the middle of
/// each picture and the corner of each is background.
#[test]
fn one_renderer_draws_into_textures_of_different_sizes() {
    let gpu = Headless::new().unwrap();
    let view = View::new();
    let mesh = the_box();
    let mut renderer = SceneRenderer::new(&gpu.device).unwrap();

    for (width, height) in [(320, 180), (200, 120), (320, 180)] {
        let texture = target(&gpu, width, height, TARGET_FORMAT);
        renderer
            .draw(&gpu.device, &gpu.queue, &view.scene(&mesh), &texture)
            .unwrap();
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

/// The same scene gives the same bytes: drawn twice by one renderer, and
/// drawn through [`render_offscreen`], which starts a device of its own. The
/// app's way in and the command line's way in are one piece of code, and
/// this is what that buys.
///
/// It also reports how long the adapter takes to start, how long the first
/// full-size picture takes with the pipeline still to be built, and how long
/// the next one takes. Run this test alone for times that mean something;
/// beside the other tests it shares the processor with them.
#[test]
fn the_same_scene_gives_the_same_bytes_every_time() {
    let view = View::new();
    let mesh = the_box();

    let started = Instant::now();
    let gpu = Headless::new().unwrap();
    let start_up = started.elapsed();
    let texture = target(&gpu, SIZE.width, SIZE.height, TARGET_FORMAT);

    let started = Instant::now();
    let mut renderer = SceneRenderer::new(&gpu.device).unwrap();
    renderer
        .draw(&gpu.device, &gpu.queue, &view.scene(&mesh), &texture)
        .unwrap();
    let first = read_back(&gpu.device, &gpu.queue, &texture).unwrap();
    let first_took = started.elapsed();

    let started = Instant::now();
    renderer
        .draw(&gpu.device, &gpu.queue, &view.scene(&mesh), &texture)
        .unwrap();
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

    let offscreen = render_offscreen(&view.scene(&mesh), SIZE).unwrap();
    assert_eq!(offscreen.adapter, gpu.adapter);
    assert!(
        offscreen.image.rgba == first,
        "the offscreen picture differs from the one drawn into a texture"
    );
}

#[test]
fn a_texture_of_the_wrong_format_is_an_error() {
    let gpu = Headless::new().unwrap();
    let mesh = the_box();
    let texture = target(&gpu, 64, 48, wgpu::TextureFormat::Bgra8Unorm);
    let mut renderer = SceneRenderer::new(&gpu.device).unwrap();
    let error = renderer
        .draw(&gpu.device, &gpu.queue, &View::new().scene(&mesh), &texture)
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "the texture to draw into cannot be used: \
         its format is Bgra8Unorm, and it must be Rgba8Unorm"
    );
}

/// A device that is lost, as when a driver restarts, makes drawing and
/// reading back fail with an error. `destroy` loses the device on purpose.
///
/// Before the map request in `read_back` was put inside an error scope, this
/// test panicked inside the graphics library.
#[test]
fn a_lost_device_is_an_error_and_does_not_panic() {
    let gpu = Headless::new().unwrap();
    let view = View::new();
    let mesh = the_box();
    let texture = target(&gpu, 64, 48, TARGET_FORMAT);
    let mut renderer = SceneRenderer::new(&gpu.device).unwrap();
    gpu.device.destroy();

    let drawn = renderer.draw(&gpu.device, &gpu.queue, &view.scene(&mesh), &texture);
    assert!(
        matches!(
            drawn,
            Err(RenderError::Gpu {
                doing: "drawing the scene",
                ..
            })
        ),
        "{drawn:?}"
    );
    let read = read_back(&gpu.device, &gpu.queue, &texture);
    assert!(matches!(read, Err(RenderError::ReadBack(_))), "{read:?}");
}
