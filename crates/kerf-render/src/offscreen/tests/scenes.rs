// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests that draw a scene of many items and look at its pixels.
//!
//! The rule is the one of the tests above: no stored picture. A place in the
//! picture is worked out from the geometry, and what it must show from the
//! light rule and the numbers in `style.rs`, by hand. Two pictures are
//! compared only when both were drawn in the same run.
//!
//! # The numbers used here
//!
//! Colours are written as a screen holds them. A byte `b` is the light
//! `((b / 255 + 0.055) / 1.055) ^ 2.4`, and light `l` is the byte
//! `255 x (1.055 x l ^ (1 / 2.4) - 0.055)`:
//!
//! | colour | bytes | light |
//! | --- | --- | --- |
//! | pale | (230, 205, 160) | (0.791298, 0.610496, 0.351533) |
//! | dark | (92, 64, 51) | (0.107023, 0.051269, 0.033105) |
//! | red | (150, 85, 60) | (0.304987, 0.090842, 0.045186) |
//! | background | (32, 36, 40) | (0.014444, 0.017642, 0.021219) |
//! | edge | (12, 10, 9) | (0.003677, 0.003035, 0.002732) |
//! | accent | (80, 190, 255) | (0.080220, 0.514918, 1) |
//!
//! Seen from the home view's angles a face gives off this share of its
//! colour's light (`it_is_lit`, above, works them out): 0.880541 if it
//! points up, 0.670840 if it points Front, +Y, and 0.424295 if it points
//! Right, +X. So, share times light, and back to bytes:
//!
//! | face | light | bytes |
//! | --- | --- | --- |
//! | pale top | (0.696770, 0.537566, 0.309539) | (217.40, 193.69, 151.02) |
//! | pale front | (0.530834, 0.409545, 0.235822) | (192.60, 171.44, 133.33) |
//! | pale right | (0.335744, 0.259030, 0.149154) | (156.70, 139.21, 107.73) |
//! | dark top | (0.094238, 0.045145, 0.029150) | (86.53, 59.97, 47.64) |
//! | dark front | (0.071795, 0.034394, 0.022208) | (75.75, 52.04, 41.04) |
//! | dark right | (0.045409, 0.021753, 0.014046) | (60.15, 40.56, 31.47) |
//!
//! # Tolerances, fixed before the first run
//!
//! A face is good to 2 in each channel, as above: a byte's rounding and the
//! adapter's own way of turning light into bytes. A place where something
//! was mixed over something else is good to 3: the picture's samples are
//! stored as bytes, so each mixing rounds once more.
//!
//! # The middle pixel
//!
//! Many pictures here are 641 by 361 pixels, odd both ways, so that pixel
//! (320, 180) is the middle one and its middle is the middle of the picture,
//! which is where the camera's target is seen. A line through the target
//! runs through the middle of that pixel. Its four samples lie 0.395 of a
//! pixel from its middle, in pairs opposite each other: a line at least a
//! pixel wide covers all four, and a line through the middle has two on
//! either side.

use std::sync::Arc;

use kerf_geom::RigidMm;

use super::*;
use crate::scene::{Ground, Item, Look, Mark, Scene};
use crate::test_shapes::{item, pocketed_box, quarter_turn_about_z, shifted};

/// A pale wood, the plan's part colour.
const PALE: [u8; 3] = crate::test_shapes::PALE;
/// A dark wood. Not a species: a colour dark enough that a dark line on it
/// is hard to see.
const DARK: [u8; 3] = [92, 64, 51];
/// A wood between the two.
const MID: [u8; 3] = [185, 140, 90];
/// A red-brown wood.
const RED: [u8; 3] = [150, 85, 60];

/// The faces of the table at the top of this file, as bytes.
const PALE_TOP: [f64; 3] = [217.40, 193.69, 151.02];
const PALE_FRONT: [f64; 3] = [192.60, 171.44, 133.33];
const PALE_RIGHT: [f64; 3] = [156.70, 139.21, 107.73];
const DARK_TOP: [f64; 3] = [86.53, 59.97, 47.64];
const DARK_FRONT: [f64; 3] = [75.75, 52.04, 41.04];
const DARK_RIGHT: [f64; 3] = [60.15, 40.56, 31.47];

/// The background as bytes.
const BACKGROUND_BYTES: [f64; 3] = [32.0, 36.0, 40.0];

/// The accent that marks are drawn in, as bytes.
const ACCENT: [f64; 3] = [80.0, 190.0, 255.0];

/// The size of the small pictures: see "The middle pixel" above.
const SMALL: ImageSize = ImageSize {
    width: 641,
    height: 361,
};

/// The middle pixel of a [`SMALL`] picture: its column and its row.
const MIDDLE: (u32, u32) = (320, 180);

// ---------------------------------------------------------------------------
// Building scenes
// ---------------------------------------------------------------------------

fn coloured(mut item: Item, colour: [u8; 3]) -> Item {
    item.colour = colour;
    item
}

fn ghost(mut item: Item) -> Item {
    item.look = Look::Ghost;
    item
}

fn marked(mut item: Item, mark: Mark) -> Item {
    item.mark = mark;
    item
}

/// A box from the origin, of this size.
fn a_box(size: [f64; 3]) -> Arc<Mesh> {
    Arc::new(box_mesh([0.0; 3], size))
}

/// A cube of 100 mm from the origin, alone.
fn one_cube(colour: [u8; 3], mark: Mark) -> Scene {
    let cube = a_box([100.0; 3]);
    Scene {
        items: vec![marked(
            coloured(item(1, &cube, RigidMm::IDENTITY), colour),
            mark,
        )],
        ground: None,
    }
}

/// The home view of everything in a scene.
fn home_of(scene: &Scene) -> Camera {
    let (lowest, highest) = scene.bounds_mm().unwrap();
    Camera::home(lowest, highest)
}

/// A camera at the home view's angles, 600 mm from `target` and looking at
/// it. In a [`SMALL`] picture the target is seen at the middle of the middle
/// pixel, and a millimetre there is 361 / (2 x 600 x tan 17.5) = 0.954
/// pixels.
fn looking_at(target: [f64; 3]) -> Camera {
    Camera {
        target_mm: target,
        distance_mm: 600.0,
        ..Camera::home([0.0; 3], [100.0; 3])
    }
}

/// A camera 1500 mm out along +Y that looks level along -Y at `target`: a
/// face that points Front, +Y, faces it squarely. The world's +X is on its
/// left.
fn level_at(target: [f64; 3]) -> Camera {
    Camera {
        target_mm: target,
        distance_mm: 1500.0,
        yaw_degrees: 90.0,
        pitch_degrees: 0.0,
        field_of_view_degrees: 35.0,
    }
}

// ---------------------------------------------------------------------------
// Drawing, and reading a picture
// ---------------------------------------------------------------------------

/// A device and a renderer on it, for tests that draw several pictures.
fn a_renderer() -> (Headless, SceneRenderer) {
    let gpu = Headless::new().unwrap();
    let renderer = SceneRenderer::new(&gpu.device, &gpu.queue).unwrap();
    (gpu, renderer)
}

/// Sets a scene and draws it.
fn draw(renderer: &mut SceneRenderer, scene: &Scene, camera: &Camera, size: ImageSize) -> Image {
    renderer.set_scene(scene).unwrap();
    picture(renderer, camera, size).unwrap()
}

/// The pixel a point of the world is seen at, by [`Camera::project`].
fn seen_at(image: &Image, camera: &Camera, point: [f64; 3]) -> [u8; 4] {
    let size = [f64::from(image.size.width), f64::from(image.size.height)];
    let [x, y] = camera.project(point, size).unwrap();
    assert!(x >= 0.0 && y >= 0.0, "{point:?} is seen at ({x}, {y})");
    image
        .pixel(x as u32, y as u32)
        .unwrap_or_else(|| panic!("{point:?} is seen at ({x}, {y}), outside the picture"))
}

/// The pixel `across` columns right of the middle one and `down` rows below.
fn from_the_middle(image: &Image, across: i32, down: i32) -> [u8; 4] {
    image
        .pixel(
            MIDDLE.0.checked_add_signed(across).unwrap(),
            MIDDLE.1.checked_add_signed(down).unwrap(),
        )
        .unwrap()
}

/// True if a pixel is within `within` of the bytes worked out by hand, in
/// every channel.
fn is(found: [u8; 4], by_hand: [f64; 3], within: f64) -> bool {
    by_hand
        .iter()
        .zip(found)
        .all(|(by_hand, found)| (f64::from(found) - by_hand).abs() <= within)
}

/// The most two pixels differ by in any one channel.
fn apart(a: [u8; 4], b: [u8; 4]) -> u8 {
    a.iter()
        .zip(b)
        .map(|(a, b)| a.abs_diff(b))
        .max()
        .unwrap_or(0)
}

/// A part of a picture with every pixel drawn as a square of `times` by
/// `times`, for looking at lines a pixel or two wide. `from` is the part's
/// left and top, `size` its width and height.
fn magnified(image: &Image, from: [u32; 2], size: [u32; 2], times: u32) -> Image {
    let mut rgba = Vec::new();
    for row in 0..size[1] * times {
        for column in 0..size[0] * times {
            let pixel = image
                .pixel(from[0] + column / times, from[1] + row / times)
                .unwrap_or([255, 0, 255, 255]);
            rgba.extend_from_slice(&pixel);
        }
    }
    Image {
        size: ImageSize {
            width: size[0] * times,
            height: size[1] * times,
        },
        rgba,
    }
}

/// Several pictures of one height side by side, for looking at.
fn side_by_side(parts: &[Image]) -> Image {
    let height = parts[0].size.height;
    let width: u32 = parts.iter().map(|part| part.size.width).sum();
    let mut rgba = Vec::new();
    for row in 0..height as usize {
        for part in parts {
            let across = part.size.width as usize * 4;
            rgba.extend_from_slice(&part.rgba[row * across..(row + 1) * across]);
        }
    }
    Image {
        size: ImageSize { width, height },
        rgba,
    }
}

// ---------------------------------------------------------------------------
// Each item in its colour, where it stands
// ---------------------------------------------------------------------------

/// Two items of different colours are both drawn, each in the shades of its
/// own colour, where it stands.
///
/// Two cubes of 100 mm: a pale one from the origin and a dark one 200 mm
/// along +Y. The middle of each face the eye sees is at a place the cube's
/// size gives, and [`Camera::project`] gives the pixel. The six colours are
/// the table at the top of this file.
///
/// The dark cube stands between the eye and the pale one, but hides none of
/// these three places. The line of sight to the middle of the pale cube's
/// Front face, (50, 100, 50), climbs about 0.6 mm for every millimetre
/// along +Y, so over the dark cube's near side, 100 mm on, it is at a height
/// of 110 mm, above the cube.
///
/// Why this fails if colour or place is broken: with one colour for every
/// item the dark cube shows the pale shades, and with an item's shift left
/// out both cubes stand at the origin and the dark cube's places show the
/// background.
#[test]
fn two_items_are_drawn_in_their_own_colours_where_they_stand() {
    let cube = a_box([100.0; 3]);
    let scene = Scene {
        items: vec![
            coloured(item(1, &cube, RigidMm::IDENTITY), PALE),
            coloured(item(2, &cube, shifted([0.0, 200.0, 0.0])), DARK),
        ],
        ground: None,
    };
    let camera = home_of(&scene);
    assert_eq!((camera.yaw_degrees, camera.pitch_degrees), (60.0, 30.0));
    let (_gpu, mut renderer) = a_renderer();
    let image = draw(&mut renderer, &scene, &camera, SIZE);
    save_for_a_look(&image, "scene-two-colours");

    for (name, place, by_hand) in [
        ("the pale top", [50.0, 50.0, 100.0], PALE_TOP),
        ("the pale front", [50.0, 100.0, 50.0], PALE_FRONT),
        ("the pale right", [100.0, 50.0, 50.0], PALE_RIGHT),
        ("the dark top", [50.0, 250.0, 100.0], DARK_TOP),
        ("the dark front", [50.0, 300.0, 50.0], DARK_FRONT),
        ("the dark right", [100.0, 250.0, 50.0], DARK_RIGHT),
    ] {
        let found = seen_at(&image, &camera, place);
        assert!(
            is(found, by_hand, 2.0),
            "{name} shows {found:?}, by hand {by_hand:?}"
        );
    }
}

/// An item that its placement turns is drawn where it stands, and each of
/// its faces is lit as it faces there.
///
/// The mesh is a box of 300 x 100 x 100 mm from the origin. A quarter turn
/// about Z takes (x, y) to (-y, x), so the item stands from (-100, 0, 0) to
/// (0, 300, 100). Its long faces, which point along the mesh's Y, now point
/// along the world's X, and its end at the mesh's x = 300 points Front:
///
/// - the world's Front face is at y = 300, its middle at (-50, 300, 50);
/// - the world's Right face is at x = 0, its middle at (0, 150, 50);
/// - the top's middle is at (-50, 150, 100).
///
/// Why this fails if the turn is broken: with the corners turned and the
/// faces' directions not, the end that points Front is lit as the Right
/// face it was in the mesh, and shows the Right face's shade.
#[test]
fn an_item_turned_by_its_placement_is_lit_as_it_stands() {
    let long = a_box([300.0, 100.0, 100.0]);
    let scene = Scene {
        items: vec![item(1, &long, quarter_turn_about_z())],
        ground: None,
    };
    assert_eq!(
        scene.bounds_mm(),
        Some(([-100.0, 0.0, 0.0], [0.0, 300.0, 100.0]))
    );
    let camera = home_of(&scene);
    let (_gpu, mut renderer) = a_renderer();
    let image = draw(&mut renderer, &scene, &camera, SIZE);
    save_for_a_look(&image, "scene-turned");

    for (name, place, by_hand) in [
        ("the top", [-50.0, 150.0, 100.0], PALE_TOP),
        (
            "the end that points Front",
            [-50.0, 300.0, 50.0],
            PALE_FRONT,
        ),
        ("the side that points Right", [0.0, 150.0, 50.0], PALE_RIGHT),
    ] {
        let found = seen_at(&image, &camera, place);
        assert!(
            is(found, by_hand, 2.0),
            "{name} shows {found:?}, by hand {by_hand:?}"
        );
    }
}

/// An item that is not in the scene is not drawn: the picture of a scene
/// with one item taken out is, byte for byte, the picture of that scene
/// built without it on a renderer that never saw the item.
///
/// Three cubes in a row along Y, pale, red and dark, on a grid. The middle
/// of the red cube's top is at (50, 250, 100). By hand it shows red's top
/// shade: 0.880541 x (0.304987, 0.090842, 0.045186) = (0.268554, 0.079990,
/// 0.039788), which is (141.53, 79.89, 56.18).
///
/// Why this fails if setting a scene leaves something behind: the first
/// renderer still holds the red cube's mesh and its draws, and if either
/// were kept the two pictures would differ where the cube stood.
#[test]
fn an_item_taken_out_of_the_scene_is_not_drawn() {
    let cube = a_box([100.0; 3]);
    let ground = Some(Ground {
        spacing_mm: 50.0,
        major_every: 2,
    });
    let pale = coloured(item(1, &cube, RigidMm::IDENTITY), PALE);
    let red = coloured(item(2, &cube, shifted([0.0, 200.0, 0.0])), RED);
    let dark = coloured(item(3, &cube, shifted([0.0, 400.0, 0.0])), DARK);
    let all = Scene {
        items: vec![pale.clone(), red, dark.clone()],
        ground,
    };
    let without = Scene {
        items: vec![pale, dark],
        ground,
    };
    let camera = home_of(&all);
    let red_top = [50.0, 250.0, 100.0];

    let (_gpu, mut renderer) = a_renderer();
    let with_it = draw(&mut renderer, &all, &camera, SIZE);
    let found = seen_at(&with_it, &camera, red_top);
    assert!(is(found, [141.53, 79.89, 56.18], 2.0), "{found:?}");

    let mut taken_out = all.clone();
    taken_out.items.remove(1);
    let taken_out = draw(&mut renderer, &taken_out, &camera, SIZE);

    let (_other_gpu, mut fresh) = a_renderer();
    let never_there = draw(&mut fresh, &without, &camera, SIZE);

    assert!(taken_out == never_there, "the two pictures differ");
    assert!(with_it != taken_out, "taking the item out changed nothing");
    // Where the red cube's top was there is now the ground, which is dark.
    let found = seen_at(&taken_out, &camera, red_top);
    assert!(brightness(found) < 80.0, "{found:?}");
}

// ---------------------------------------------------------------------------
// Ghosts
// ---------------------------------------------------------------------------

/// A ghost in front of a solid is mixed with it, and a ghost alone is
/// fainter than the same item drawn solid.
///
/// The camera looks level along -Y from (0, 1500, 0). A pale slab stands
/// behind, from x = -200 to 200 with its face at y = 0, and a red bar in
/// front of it, from x = 0 to 400 with its face at y = 120. Both faces look
/// straight at the camera, so each gives off 0.3 + 0.7 x 8/9 = 0.922222 of
/// its colour's light:
///
/// - the slab: 0.922222 x pale = (0.729753, 0.563013, 0.324191), which is
///   (221.90, 197.73, 154.23);
/// - the bar, solid: 0.922222 x red = (0.281266, 0.083776, 0.041672), which
///   is (144.56, 81.71, 57.54).
///
/// A ghost's face covers 0.18 of what is behind it (`GHOST_COVER`):
///
/// - the bar over the slab: 0.18 x bar + 0.82 x slab = (0.649025, 0.476750,
///   0.273338), which is (210.66, 183.56, 142.68);
/// - the bar over the background: 0.18 x bar + 0.82 x (0.014444, 0.017642,
///   0.021219) = (0.062472, 0.029546, 0.024900), which is (70.70, 47.99,
///   43.72).
///
/// Three places on the faces, all at z = 0: (100, 120, 0) on the bar, where
/// the line of sight goes on to meet the slab at x = 100 x 1500 / 1380 =
/// 108.7; (300, 120, 0) on the bar, where it goes on past the slab's end to
/// x = 326; and (-100, 0, 0) on the slab alone.
///
/// The ghost is drawn after the solid whichever comes first in the scene:
/// both orders give the same bytes.
///
/// Why this fails if ghosts are broken: a ghost drawn as a solid shows the
/// bar's own colour at both places, one that is not drawn at all shows the
/// slab and the background, and a ghost drawn before the slab is covered by
/// it or covers it.
#[test]
fn a_ghost_is_mixed_with_what_is_behind_it() {
    let slab = a_box([400.0, 20.0, 300.0]);
    let bar = a_box([400.0, 20.0, 100.0]);
    let slab = coloured(item(1, &slab, shifted([-200.0, -20.0, -150.0])), PALE);
    let bar = coloured(item(2, &bar, shifted([0.0, 100.0, -50.0])), RED);
    let camera = level_at([0.0; 3]);
    let (over_the_slab, over_nothing, slab_alone) =
        ([100.0, 120.0, 0.0], [300.0, 120.0, 0.0], [-100.0, 0.0, 0.0]);
    let bar_solid = [144.56, 81.71, 57.54];
    let slab_solid = [221.90, 197.73, 154.23];

    let (_gpu, mut renderer) = a_renderer();
    let scene = Scene {
        items: vec![slab.clone(), ghost(bar.clone())],
        ground: None,
    };
    let image = draw(&mut renderer, &scene, &camera, SIZE);
    save_for_a_look(&image, "scene-ghost-over-solid");

    let mixed = seen_at(&image, &camera, over_the_slab);
    assert!(is(mixed, [210.66, 183.56, 142.68], 3.0), "{mixed:?}");
    // Neither colour alone.
    assert!(!is(mixed, bar_solid, 6.0), "{mixed:?}");
    assert!(!is(mixed, slab_solid, 6.0), "{mixed:?}");
    let faint = seen_at(&image, &camera, over_nothing);
    assert!(is(faint, [70.70, 47.99, 43.72], 3.0), "{faint:?}");
    let behind = seen_at(&image, &camera, slab_alone);
    assert!(is(behind, slab_solid, 2.0), "{behind:?}");

    // The ghost first in the scene: the same picture.
    let ghost_first = Scene {
        items: vec![ghost(bar.clone()), slab],
        ground: None,
    };
    assert!(
        draw(&mut renderer, &ghost_first, &camera, SIZE) == image,
        "the order of the items changed the picture"
    );

    // The bar alone, as a ghost and then solid.
    let alone = |look| Scene {
        items: vec![Item {
            look,
            ..bar.clone()
        }],
        ground: None,
    };
    let as_ghost = draw(&mut renderer, &alone(Look::Ghost), &camera, SIZE);
    let as_solid = draw(&mut renderer, &alone(Look::Solid), &camera, SIZE);
    let ghostly = seen_at(&as_ghost, &camera, over_nothing);
    let solid = seen_at(&as_solid, &camera, over_nothing);
    assert!(is(ghostly, [70.70, 47.99, 43.72], 3.0), "{ghostly:?}");
    assert!(is(solid, bar_solid, 2.0), "{solid:?}");
    // By hand the ghost stands 54.1 - 36 = 18 above the background's
    // brightness and the solid 94.6 - 36 = 59: less than half as far.
    let above = |pixel| brightness(pixel) - 36.0;
    assert!(
        above(ghostly) > 8.0 && above(ghostly) < above(solid) / 2.0,
        "{ghostly:?} and {solid:?}"
    );
}

// ---------------------------------------------------------------------------
// Edge lines
// ---------------------------------------------------------------------------

/// How far a pixel is from the middle one: columns across, and rows down.
type Offset = (i32, i32);

/// The three edges of a cube of 100 mm that the home view sees between two
/// faces: the middle of each, and the offsets from the middle pixel, across
/// and down, at which the face on either side of it is seen clear of the
/// line.
///
/// The upright edge runs straight up the picture, with the Right face on
/// its left and the Front face on its right. The other two slant, with the
/// top above them: six rows up or down is 5.8 and 4.5 pixels from them,
/// where a line reaches 0.6.
const EDGES: [([f64; 3], Offset, Offset); 3] = [
    // Between Right and Front.
    ([100.0, 100.0, 50.0], (-8, 0), (8, 0)),
    // Between the top and Front.
    ([50.0, 100.0, 100.0], (0, -6), (0, 6)),
    // Between the top and Right.
    ([100.0, 50.0, 100.0], (0, -6), (0, 6)),
];

/// From the home view's angles the three faces of a box that the eye sees
/// are told apart by a dark line along each edge between them, on a pale
/// wood and on a dark one. The plain picture of one part has no such line.
///
/// Each edge is looked at with the camera's target at its middle, so the
/// edge runs through the middle of the middle pixel. The line is 1.25
/// pixels wide and covers all four of that pixel's samples, two of which
/// lie on either face. It covers 0.85 of them (`EDGE`), so the pixel is
/// 0.85 x edge + 0.15 x the mean of the two faces. With no line it is the
/// mean of the two faces.
///
/// | edge | pale, with the line | pale, plain | dark, with the line |
/// | --- | --- | --- | --- |
/// | Right and Front | (73.81, 64.91, 49.41) | (175.84, 156.39, 121.38) | (28.45, 19.58, 15.66) |
/// | top and Front | (86.95, 76.69, 58.64) | (205.49, 183.00, 142.52) | (33.47, 22.96, 18.27) |
/// | top and Right | (80.17, 70.61, 53.87) | (190.22, 169.30, 131.63) | (30.86, 21.19, 16.90) |
///
/// For the first, pale: the mean of (0.335744, 0.259030, 0.149154) and
/// (0.530834, 0.409545, 0.235822) is (0.433289, 0.334288, 0.192488), which
/// is the plain (175.84, 156.39, 121.38); 0.15 of it and 0.85 of the edge's
/// (0.003677, 0.003035, 0.002732) is (0.068118, 0.052723, 0.031195), which
/// is (73.81, 64.91, 49.41). The others go the same way.
///
/// Why this fails if edges are broken: with no line, or a line that the
/// part's own faces hide, the pixel is the mean of the faces, 100 brighter.
#[test]
fn an_edge_is_a_dark_line_between_two_faces() {
    let by_hand = [
        (
            PALE,
            [PALE_RIGHT, PALE_TOP, PALE_TOP],
            [PALE_FRONT, PALE_FRONT, PALE_RIGHT],
            [
                [73.81, 64.91, 49.41],
                [86.95, 76.69, 58.64],
                [80.17, 70.61, 53.87],
            ],
        ),
        (
            DARK,
            [DARK_RIGHT, DARK_TOP, DARK_TOP],
            [DARK_FRONT, DARK_FRONT, DARK_RIGHT],
            [
                [28.45, 19.58, 15.66],
                [33.47, 22.96, 18.27],
                [30.86, 21.19, 16.90],
            ],
        ),
    ];
    let plain = [
        [175.84, 156.39, 121.38],
        [205.49, 183.00, 142.52],
        [190.22, 169.30, 131.63],
    ];
    let (_gpu, mut renderer) = a_renderer();

    for (colour, first_faces, second_faces, lines) in by_hand {
        renderer.set_scene(&one_cube(colour, Mark::None)).unwrap();
        for (edge, (middle, first, second)) in EDGES.into_iter().enumerate() {
            let camera = looking_at(middle);
            // The target is seen at the middle of the middle pixel.
            let at = camera.project(middle, [641.0, 361.0]).unwrap();
            assert!((at[0] - 320.5).abs() < 1e-9 && (at[1] - 180.5).abs() < 1e-9);

            let image = picture(&mut renderer, &camera, SMALL).unwrap();
            let on_the_line = from_the_middle(&image, 0, 0);
            let one_face = from_the_middle(&image, first.0, first.1);
            let other_face = from_the_middle(&image, second.0, second.1);
            assert!(
                is(one_face, first_faces[edge], 2.0) && is(other_face, second_faces[edge], 2.0),
                "edge {edge} of {colour:?}: the faces show {one_face:?} and {other_face:?}"
            );
            assert!(
                is(on_the_line, lines[edge], 3.0),
                "edge {edge} of {colour:?} shows {on_the_line:?}, by hand {:?}",
                lines[edge]
            );
            // Darker than both faces beside it, by a margin a person sees.
            let darker_face = brightness(one_face).min(brightness(other_face));
            assert!(
                brightness(on_the_line) < darker_face - 20.0,
                "edge {edge} of {colour:?}: {on_the_line:?} between {one_face:?} and \
                 {other_face:?}"
            );
        }
    }

    // The plain picture of the same cube: no line.
    renderer.set_mesh(&box_mesh([0.0; 3], [100.0; 3])).unwrap();
    for (edge, (middle, first, second)) in EDGES.into_iter().enumerate() {
        let image = picture(&mut renderer, &looking_at(middle), SMALL).unwrap();
        let between = from_the_middle(&image, 0, 0);
        assert!(
            is(between, plain[edge], 3.0),
            "edge {edge}, plain, shows {between:?}, by hand {:?}",
            plain[edge]
        );
        let darker_face = brightness(from_the_middle(&image, first.0, first.1))
            .min(brightness(from_the_middle(&image, second.0, second.1)));
        assert!(brightness(between) >= darker_face - 2.0, "{between:?}");
    }
}

/// An edge that the part itself hides is not drawn, marked or not.
///
/// A cube of 100 mm from the origin, seen from the home view's angles with
/// the camera 600 mm from its middle: the eye is at (50, 50, 50) + 600 x
/// (0.433, 0.75, 0.5) = (309.8, 500, 350). The cube's far upright edge is
/// at x = 0, y = 0, and its middle (0, 0, 50) is behind the cube: the way
/// from it to the eye, (309.8, 500, 300), climbs to the top at z = 100 a
/// sixth of the way along, at (51.6, 83.3, 100), well inside the top face.
/// So that pixel shows the top, in the top's own colour.
///
/// A selected item's outline is drawn through what stands in front of it,
/// but not through the item's own faces, or it would look like a box made
/// of glass. The selected cube's top, by hand: its colour moved 0.08 of the
/// way to the accent as a screen holds it, (218, 203.8, 167.6), which is
/// light (0.701096, 0.602495, 0.389509), times 0.880541: (0.617349,
/// 0.530525, 0.342980), which is (206.02, 192.55, 158.22).
///
/// Why this fails if hidden edges are drawn: the pixel holds a dark line,
/// or a line in the accent.
#[test]
fn an_edge_the_part_itself_hides_is_not_drawn() {
    let camera = looking_at([50.0, 50.0, 50.0]);
    let hidden = [0.0, 0.0, 50.0];
    let (_gpu, mut renderer) = a_renderer();
    for (mark, by_hand) in [
        (Mark::None, PALE_TOP),
        (Mark::Hovered, [218.59, 196.06, 155.52]),
        (Mark::Selected, [206.02, 192.55, 158.22]),
    ] {
        let image = draw(&mut renderer, &one_cube(PALE, mark), &camera, SMALL);
        let found = seen_at(&image, &camera, hidden);
        assert!(
            is(found, by_hand, 2.0),
            "{mark:?}: {found:?}, by hand {by_hand:?}"
        );
    }
}

/// An edge that lies on a face of another part is drawn whole, not half
/// hidden by that face.
///
/// A dark cube of 100 mm stands on a pale slab whose top is at z = 20. The
/// cube's lower Front edge, from (0, 100, 20) to (100, 100, 20), lies on
/// the slab's top. The camera looks at its middle, so the line runs through
/// the middle pixel: two of that pixel's samples are on the cube's Front
/// face above the line and two on the slab's top below it.
///
/// The line is drawn as a ribbon that faces the eye, at the edge's own
/// depth. Below the edge the slab's top comes towards the eye, so there the
/// slab is nearer than the ribbon, and would hide the lower half of the
/// line. So a line is drawn two pixels nearer than it lies (`EDGE`). Looking
/// down at 30 degrees, the ground comes 1.73 pixels' worth nearer for each
/// pixel down the picture, and the lowest sample is 0.375 of a pixel down:
/// 0.65, less than two.
///
/// Whole: the mean of dark's Front (0.071795, 0.034394, 0.022208) and
/// pale's top (0.696770, 0.537566, 0.309539) is (0.384283, 0.285980,
/// 0.165873); 0.15 of it and 0.85 of the edge is (0.060767, 0.045477,
/// 0.027203), which is (69.73, 60.20, 45.89).
///
/// Why this fails without the nudge: the two lower samples show the slab,
/// and the pixel is (160.78, 142.52, 110.55), 90 brighter.
#[test]
fn an_edge_that_lies_on_another_part_is_drawn_whole() {
    let slab = a_box([300.0, 300.0, 20.0]);
    let cube = a_box([100.0; 3]);
    let scene = Scene {
        items: vec![
            coloured(item(1, &slab, shifted([-100.0, -100.0, 0.0])), PALE),
            coloured(item(2, &cube, shifted([0.0, 0.0, 20.0])), DARK),
        ],
        ground: None,
    };
    let camera = looking_at([50.0, 100.0, 20.0]);
    let (_gpu, mut renderer) = a_renderer();
    let image = draw(&mut renderer, &scene, &camera, SMALL);
    save_for_a_look(&image, "scene-edge-on-a-face");

    let on_the_line = from_the_middle(&image, 0, 0);
    assert!(
        is(on_the_line, [69.73, 60.20, 45.89], 3.0),
        "{on_the_line:?}"
    );
    // Six rows up is the cube's Front face, six rows down the slab's top.
    let above = from_the_middle(&image, 0, -6);
    let below = from_the_middle(&image, 0, 6);
    assert!(is(above, DARK_FRONT, 2.0), "{above:?}");
    assert!(is(below, PALE_TOP, 2.0), "{below:?}");
}

// ---------------------------------------------------------------------------
// Marks
// ---------------------------------------------------------------------------

/// How many pixels wide an item's outline is where it crosses the middle
/// row of a picture taken by `looking_at` the middle of the cube's upright
/// edge: the pixels, within 12 of the middle one, that differ by more than
/// 25 in some channel from the face on their own side. The middle pixel has
/// a face on each side and must differ from both.
fn outline_width(image: &Image) -> usize {
    let (right_face, front_face) = (
        from_the_middle(image, -16, 0),
        from_the_middle(image, 16, 0),
    );
    (-12..=12)
        .filter(|&across| {
            let pixel = from_the_middle(image, across, 0);
            let from_right = apart(pixel, right_face) > 25;
            let from_front = apart(pixel, front_face) > 25;
            match across {
                0 => from_right && from_front,
                ..0 => from_right,
                _ => from_front,
            }
        })
        .count()
}

/// Unmarked, hovered and selected are told apart by how heavy the outline
/// is, and not by colour alone, on a pale wood and on a dark one.
///
/// A cube of 100 mm, looked at with the camera's target at the middle of
/// its upright edge between Right and Front. The edge runs up the picture
/// through the middle of the middle pixel, column 320, with the Right face
/// on its left and the Front face on its right. A line of width w, centred
/// on the edge, reaches w / 2 either side of the middle of that pixel. The
/// samples of the pixels of that row lie at 0.125, 0.375, 0.625, 0.875 and
/// so on from the edge, four to a pixel.
///
/// **Unmarked.** One dark line 1.25 wide (`EDGE`): it covers the middle
/// pixel, and at most one sample of the pixel either side. The outline is 1
/// pixel wide.
///
/// **Hovered.** A dark rim 3.5 wide that covers 0.65, and over it a white
/// line 1.5 wide that covers 0.9 (`HOVER_RIM`, `HOVER_EDGE`). The white
/// line covers the middle pixel: 0.9 + 0.1 x 0.35 x what an unmarked edge
/// shows there, which is less than 0.07, so (243.7, 243.7, 243.6) on the
/// pale wood and (243.5, 243.5, 243.5) on the dark. Either side, the rim
/// covers the whole pixel and the white line one sample of it, which
/// changes that pixel by 30 or more; the pixel after has one sample of rim,
/// which changes it by 14. The outline is 3 pixels wide.
///
/// **Selected.** A black rim 5.5 wide that covers 0.9, and over it a line
/// in the accent 2.5 wide that covers everything (`SELECTED_RIM`,
/// `SELECTED_LINE`). The middle pixel is the accent itself, (80, 190, 255).
/// The pixel either side has three samples of the accent. The pixel two
/// from the middle, from 1.5 to 2.5 out, is all rim: a tenth of the face's
/// light. The pixel three out has one sample of rim, which changes it by
/// 18. The outline is 5 pixels wide.
///
/// The faces change too, a little. A hovered item's colour is moved 0.05 of
/// the way to white as a screen holds it, and a selected item's 0.08 of the
/// way to the accent (`HOVER_LIGHTENS`, `SELECTION_TINTS`):
///
/// | | Right face | Front face | rim on Right | rim on Front |
/// | --- | --- | --- | --- | --- |
/// | pale, hovered | (157.57, 140.96, 111.05) | (193.66, 173.55, 137.35) | | |
/// | pale, selected | (148.30, 138.37, 113.04) | (182.44, 170.42, 139.77) | (48.17, 44.36, 34.66) | (61.25, 56.64, 44.90) |
/// | dark, hovered | (65.85, 47.24, 38.60) | (82.65, 60.13, 49.67) | | |
/// | dark, selected | (59.48, 47.61, 42.89) | (74.94, 60.58, 54.85) | (14.14, 9.59, 7.92) | (20.06, 14.56, 12.36) |
///
/// For pale, selected, Front: (230, 205, 160) moved 0.08 of the way to (80,
/// 190, 255) is (218, 203.8, 167.6), light (0.701096, 0.602495, 0.389509);
/// times 0.670840 is (0.470327, 0.404180, 0.261299), which is (182.44,
/// 170.42, 139.77); a tenth of that light is (61.25, 56.64, 44.90).
///
/// Why this fails if marks are broken: with no mark drawn all three
/// outlines are 1 wide and the middle pixel is dark in all three; with the
/// mark in colour alone the widths are equal.
#[test]
fn marks_are_told_apart_by_weight_and_not_by_colour_alone() {
    // For each wood: the unmarked, hovered and selected Right and Front
    // faces, the unmarked edge, the hovered edge, and the selected rim on
    // the Right face and on the Front face.
    let by_hand = [
        (
            "pale",
            PALE,
            [
                PALE_RIGHT,
                [157.57, 140.96, 111.05],
                [148.30, 138.37, 113.04],
            ],
            [
                PALE_FRONT,
                [193.66, 173.55, 137.35],
                [182.44, 170.42, 139.77],
            ],
            [73.81, 64.91, 49.41],
            [243.73, 243.67, 243.58],
            ([48.17, 44.36, 34.66], [61.25, 56.64, 44.90]),
        ),
        (
            "dark",
            DARK,
            [DARK_RIGHT, [65.85, 47.24, 38.60], [59.48, 47.61, 42.89]],
            [DARK_FRONT, [82.65, 60.13, 49.67], [74.94, 60.58, 54.85]],
            [28.45, 19.58, 15.66],
            [243.50, 243.48, 243.47],
            ([14.14, 9.59, 7.92], [20.06, 14.56, 12.36]),
        ),
    ];
    let camera = looking_at([100.0, 100.0, 50.0]);
    let (_gpu, mut renderer) = a_renderer();

    for (name, colour, right_faces, front_faces, edge, hovered_edge, rims) in by_hand {
        let [unmarked, hovered, selected] = [Mark::None, Mark::Hovered, Mark::Selected]
            .map(|mark| draw(&mut renderer, &one_cube(colour, mark), &camera, SMALL));
        save_for_a_look(
            &side_by_side(&[
                magnified(&unmarked, [290, 150], [60, 60], 6),
                magnified(&hovered, [290, 150], [60, 60], 6),
                magnified(&selected, [290, 150], [60, 60], 6),
            ]),
            &format!("scene-marks-{name}-edge"),
        );

        // The faces, clear of every line.
        for (which, image) in [&unmarked, &hovered, &selected].into_iter().enumerate() {
            let (right, front) = (
                from_the_middle(image, -16, 0),
                from_the_middle(image, 16, 0),
            );
            assert!(
                is(right, right_faces[which], 2.0) && is(front, front_faces[which], 2.0),
                "{name}, mark {which}: the faces show {right:?} and {front:?}"
            );
        }

        // The middle pixel: dark, nearly white, the accent.
        let on_the_edge =
            [&unmarked, &hovered, &selected].map(|image| from_the_middle(image, 0, 0));
        assert!(
            is(on_the_edge[0], edge, 3.0),
            "{name}: {:?}",
            on_the_edge[0]
        );
        assert!(
            is(on_the_edge[1], hovered_edge, 3.0),
            "{name}: {:?}",
            on_the_edge[1]
        );
        assert!(
            is(on_the_edge[2], ACCENT, 2.0),
            "{name}: {:?}",
            on_the_edge[2]
        );

        // The selected outline's dark rim, two pixels either side.
        let (on_right, on_front) = (
            from_the_middle(&selected, -2, 0),
            from_the_middle(&selected, 2, 0),
        );
        assert!(
            is(on_right, rims.0, 3.0) && is(on_front, rims.1, 3.0),
            "{name}: the rim shows {on_right:?} and {on_front:?}"
        );

        // The weight of each outline, in pixels.
        let widths = [&unmarked, &hovered, &selected].map(outline_width);
        report(&format!(
            "kerf-render marks on {name}: outline {widths:?} pixels wide, by hand [1, 3, 5]"
        ));
        assert_eq!(widths, [1, 3, 5], "{name}");
    }
}

/// A selected item's outline shows through whatever stands in front of it,
/// so that a part behind another can be found.
///
/// A pale cube of 100 mm from the origin, and a dark block of 120 mm
/// between it and the eye: the camera looks at the middle of the cube's
/// upright edge, (100, 100, 50), from the home view's angles, and the block
/// is centred 200 mm along the line of sight towards the eye, at (186.6,
/// 250, 150). From the block's middle towards the eye, along (0.433, 0.75,
/// 0.5), the way out is through the face that points Front, 60 / 0.75 = 80
/// mm on, at (221.2, 310, 190), 20 mm inside that face's nearest edge. So
/// the middle pixel shows the block's Front face: dark's Front shade.
///
/// With the cube selected, its outline is drawn there too, faint: a line in
/// the accent 2 pixels wide that covers 0.4 (`SELECTED_BEHIND`). The edge
/// runs up the picture through the middle pixel, and the line covers the
/// whole pixel: 0.4 x (0.080220, 0.514918, 1) + 0.6 x (0.071795, 0.034394,
/// 0.022208) = (0.075165, 0.226603, 0.413325), which is (77.48, 130.90,
/// 172.15). The heavy outline and its rim are hidden by the block, as the
/// cube is.
///
/// Why this fails if the outline is hidden like everything else: the middle
/// pixel shows the block alone, selected or not.
#[test]
fn a_selected_item_shows_through_what_stands_in_front_of_it() {
    let cube = a_box([100.0; 3]);
    let block = a_box([120.0; 3]);
    let scene = |mark| Scene {
        items: vec![
            marked(coloured(item(1, &cube, RigidMm::IDENTITY), PALE), mark),
            coloured(item(2, &block, shifted([126.6, 190.0, 90.0])), DARK),
        ],
        ground: None,
    };
    let camera = looking_at([100.0, 100.0, 50.0]);
    let (_gpu, mut renderer) = a_renderer();

    let unmarked = draw(&mut renderer, &scene(Mark::None), &camera, SMALL);
    let found = from_the_middle(&unmarked, 0, 0);
    assert!(is(found, DARK_FRONT, 2.0), "{found:?}");
    // A hovered item's lines are hidden by what is in front, like its faces.
    let hovered = draw(&mut renderer, &scene(Mark::Hovered), &camera, SMALL);
    let found = from_the_middle(&hovered, 0, 0);
    assert!(is(found, DARK_FRONT, 2.0), "{found:?}");

    let selected = draw(&mut renderer, &scene(Mark::Selected), &camera, SMALL);
    save_for_a_look(&selected, "scene-selected-behind");
    let found = from_the_middle(&selected, 0, 0);
    assert!(is(found, [77.48, 130.90, 172.15], 3.0), "{found:?}");
    // Eight pixels to either side the block is as it was.
    for across in [-8, 8] {
        let found = from_the_middle(&selected, across, 0);
        assert!(is(found, DARK_FRONT, 2.0), "{across}: {found:?}");
    }
}

/// Lines are as many pixels wide as the line scale says, so that an
/// outline's weight is the same to the eye on a screen with two pixels to
/// the point.
///
/// The pale cube's upright edge through the middle pixel again. At a scale
/// of 2 the edge line is 2.5 pixels wide and reaches 1.25 either side of
/// the middle. The pixel to the right of the middle one has its samples at
/// 0.625, 0.875, 1.125 and 1.375: three of the four are under the line. It
/// shows 1 - 0.85 x 0.75 = 0.3625 of the Front face's light and 0.6375 of
/// the edge's: (0.194771, 0.150395, 0.087227), which is (122.04, 108.15,
/// 83.34).
///
/// At the usual scale the line reaches 0.625, and at most one sample of
/// that pixel is under it: it shows the Front face, (192.60, 171.44,
/// 133.33), or with one sample (173.17, 154.00, 119.54), or between.
///
/// A scale that is not a number counts as 1.
#[test]
fn the_line_scale_widens_every_line() {
    let camera = looking_at([100.0, 100.0, 50.0]);
    let (_gpu, mut renderer) = a_renderer();
    let usual = draw(&mut renderer, &one_cube(PALE, Mark::None), &camera, SMALL);
    let beside = from_the_middle(&usual, 1, 0);
    for (found, low, high) in [(beside[0], 173.17, 192.60), (beside[1], 154.0, 171.44)] {
        assert!(
            f64::from(found) >= low - 3.0 && f64::from(found) <= high + 2.0,
            "{beside:?}"
        );
    }

    renderer.set_line_scale(2.0);
    let doubled = picture(&mut renderer, &camera, SMALL).unwrap();
    let beside = from_the_middle(&doubled, 1, 0);
    assert!(is(beside, [122.04, 108.15, 83.34], 3.0), "{beside:?}");
    // The middle pixel is under the line at either scale.
    for image in [&usual, &doubled] {
        let found = from_the_middle(image, 0, 0);
        assert!(is(found, [73.81, 64.91, 49.41], 3.0), "{found:?}");
    }

    renderer.set_line_scale(f64::NAN);
    assert!(
        picture(&mut renderer, &camera, SMALL).unwrap() == usual,
        "a scale that is not a number must count as 1"
    );
}

// ---------------------------------------------------------------------------
// The ground
// ---------------------------------------------------------------------------

/// The grid is thin faint lines on the ground, every so-manyth one
/// stronger, with no brighter dot where two cross; a part that stands on it
/// hides it; and with no ground asked for there is none.
///
/// A dark cube of 100 mm from the origin on a grid of 50 mm with a strong
/// line every second one. The margin is one strong spacing, 100 mm, so the
/// grid runs from -100 to 200 both ways (`ground.rs`): strong lines at -100,
/// 0, 100 and 200, fine ones at -50, 50 and 150.
///
/// Each place is looked at with the camera's target on it, so a line
/// through it runs through the middle of the middle pixel. A grid line is
/// one pixel wide and covers all four of that pixel's samples. A strong
/// line covers 0.11 of what is behind it and a fine one 0.03 (`style.rs`),
/// and behind them is the background, (0.014444, 0.017642, 0.021219):
///
/// - strong: background + 0.11 x (1 - background) = (0.122855, 0.125701,
///   0.128885), which is (98.27, 99.35, 100.54);
/// - fine: background + 0.03 x (1 - background) = (0.044011, 0.047113,
///   0.050582), which is (59.19, 61.30, 63.56).
///
/// The places, all on the side of the cube that is towards the eye, so that
/// the cube hides none of them:
///
/// - (125, 100, 0): on the strong line along X at y = 100, between the
///   lines at x = 100 and x = 150.
/// - (150, 125, 0): on the fine line along Y at x = 150.
/// - (125, 125, 0): in the middle of a square, 25 mm, which is 24 pixels,
///   from every line: the background.
/// - (150, 100, 0): where that fine line crosses that strong one. The
///   strong one shows, and no more: drawn one over the other they would be
///   0.03 further towards white, (108.0, 109.0, 110.1).
/// - (150, 150, 0): where two fine lines cross: one fine line, and not the
///   (75.7, 77.5, 79.4) of two.
///
/// And the grid behind the cube, from the camera 600 mm from the cube's
/// middle, with the eye at (309.8, 500, 350):
///
/// - (0, 50, 0) is on the strong line at x = 0. The way from it to the eye,
///   (309.8, 450, 350), leaves the cube through its Front face at y = 100,
///   a ninth of the way along, at (34.4, 100, 38.9). The pixel shows dark's
///   Front shade. With the grid showing through it would be 0.11 further
///   towards white: (115.8, 104.8, 100.9).
/// - (0, -100, 0) is where two strong lines cross. The way from it to the
///   eye, (309.8, 600, 350), enters the cube's back at a height of 58 mm
///   and leaves through its top at (88.5, 71.4, 100). The pixel shows
///   dark's top shade.
///
/// Why this fails if the grid is broken: with no grid every place shows the
/// background; with lines drawn over one another the crossings are
/// brighter; with the grid drawn over parts the two places behind the cube
/// are 40 brighter.
#[test]
fn the_grid_lies_on_the_ground_under_the_parts() {
    let cube = a_box([100.0; 3]);
    let mut scene = Scene {
        items: vec![coloured(item(1, &cube, RigidMm::IDENTITY), DARK)],
        ground: Some(Ground {
            spacing_mm: 50.0,
            major_every: 2,
        }),
    };
    let (_gpu, mut renderer) = a_renderer();
    renderer.set_scene(&scene).unwrap();
    let strong = [98.27, 99.35, 100.54];
    let fine = [59.19, 61.30, 63.56];

    let look = |renderer: &mut SceneRenderer, target| {
        from_the_middle(
            &picture(renderer, &looking_at(target), SMALL).unwrap(),
            0,
            0,
        )
    };
    for (name, target, by_hand, within) in [
        ("a strong line", [125.0, 100.0, 0.0], strong, 3.0),
        ("a fine line", [150.0, 125.0, 0.0], fine, 3.0),
        (
            "the middle of a square",
            [125.0, 125.0, 0.0],
            BACKGROUND_BYTES,
            2.0,
        ),
        (
            "a fine line across a strong one",
            [150.0, 100.0, 0.0],
            strong,
            3.0,
        ),
        ("two fine lines crossing", [150.0, 150.0, 0.0], fine, 3.0),
    ] {
        let found = look(&mut renderer, target);
        assert!(
            is(found, by_hand, within),
            "{name} shows {found:?}, by hand {by_hand:?}"
        );
    }
    // A strong line is plain against the background, and a fine one fainter.
    let on_strong = look(&mut renderer, [125.0, 100.0, 0.0]);
    let on_fine = look(&mut renderer, [150.0, 125.0, 0.0]);
    assert!(brightness(on_strong) - 36.0 > 40.0, "{on_strong:?}");
    assert!(
        brightness(on_fine) - 36.0 > 15.0 && brightness(on_fine) < brightness(on_strong) - 20.0,
        "{on_fine:?}"
    );

    // The grid does not show through the cube that stands on it.
    let camera = looking_at([50.0, 50.0, 50.0]);
    let image = picture(&mut renderer, &camera, SMALL).unwrap();
    save_for_a_look(&image, "scene-cube-on-the-grid");
    for (name, behind, by_hand) in [
        ("the Front face", [0.0, 50.0, 0.0], DARK_FRONT),
        ("the top", [0.0, -100.0, 0.0], DARK_TOP),
    ] {
        let found = seen_at(&image, &camera, behind);
        assert!(
            is(found, by_hand, 2.0),
            "{name}, in front of the grid, shows {found:?}, by hand {by_hand:?}"
        );
    }

    // No ground, no grid.
    scene.ground = None;
    renderer.set_scene(&scene).unwrap();
    let found = look(&mut renderer, [125.0, 100.0, 0.0]);
    assert!(is(found, BACKGROUND_BYTES, 2.0), "{found:?}");
}

/// An empty scene is not an error: it draws the background, and the grid if
/// one is asked for.
///
/// The grid of an empty scene reaches a metre each way from the origin
/// (`ground.rs`), and the line along X at y = 0 is a strong one. Looked at
/// 75 mm along it, between the lines at x = 50 and x = 100, the middle
/// pixel is the strong line of the test above, (98.27, 99.35, 100.54).
#[test]
fn an_empty_scene_draws_the_background_and_the_grid() {
    let camera = looking_at([75.0, 0.0, 0.0]);
    let nothing = render_scene_offscreen(&Scene::default(), &camera, SMALL).unwrap();
    assert_eq!(nothing.image.size, SMALL);
    let (pixels, _) = nothing.image.rgba.as_chunks::<4>();
    for pixel in pixels {
        assert!(close(*pixel, BACKGROUND), "{pixel:?}");
    }

    let grid_alone = Scene {
        items: Vec::new(),
        ground: Some(Ground {
            spacing_mm: 50.0,
            major_every: 2,
        }),
    };
    assert_eq!(grid_alone.bounds_mm(), None);
    let rendered = render_scene_offscreen(&grid_alone, &camera, SMALL).unwrap();
    let found = from_the_middle(&rendered.image, 0, 0);
    assert!(is(found, [98.27, 99.35, 100.54], 3.0), "{found:?}");
    // Every pixel is opaque, lines and all.
    let (pixels, _) = rendered.image.rgba.as_chunks::<4>();
    assert!(pixels.iter().all(|pixel| pixel[3] == 255));
}

// ---------------------------------------------------------------------------
// Setting scenes
// ---------------------------------------------------------------------------

/// A mesh is sent to the adapter once: setting the same scene again, or the
/// same meshes at new places in new colours with other marks, sends none.
///
/// Three items show two meshes, so the first scene sends two. A fourth item
/// with a mesh of its own sends one more. A mesh that a scene no longer
/// shows is let go, and sent again if a later scene shows it.
///
/// Why this fails if meshes are sent again: the count goes up at the
/// second scene.
#[test]
fn setting_a_scene_again_sends_no_mesh() {
    let cube = a_box([100.0; 3]);
    let board = a_box([400.0, 90.0, 20.0]);
    let scene = Scene {
        items: vec![
            coloured(item(1, &cube, RigidMm::IDENTITY), PALE),
            coloured(item(2, &cube, shifted([200.0, 0.0, 0.0])), DARK),
            coloured(item(3, &board, shifted([0.0, 300.0, 0.0])), RED),
        ],
        ground: Some(Ground {
            spacing_mm: 50.0,
            major_every: 4,
        }),
    };
    let camera = home_of(&scene);
    let (_gpu, mut renderer) = a_renderer();
    assert_eq!(renderer.meshes_sent(), 0);

    renderer.set_scene(&scene).unwrap();
    assert_eq!(renderer.meshes_sent(), 2);
    let first = picture(&mut renderer, &camera, SMALL).unwrap();

    // The same scene again: nothing is sent, and the picture is the same.
    renderer.set_scene(&scene).unwrap();
    assert_eq!(renderer.meshes_sent(), 2);
    assert!(picture(&mut renderer, &camera, SMALL).unwrap() == first);

    // Every item moved, turned, recoloured, marked or made a ghost, as a
    // drag does: still nothing is sent, and the picture changes.
    let mut dragged = scene.clone();
    dragged.items[0].placement = shifted([30.0, -40.0, 0.0]);
    dragged.items[0].mark = Mark::Selected;
    dragged.items[1].placement = quarter_turn_about_z();
    dragged.items[1].look = Look::Ghost;
    dragged.items[2].colour = MID;
    dragged.items[2].mark = Mark::Hovered;
    renderer.set_scene(&dragged).unwrap();
    assert_eq!(renderer.meshes_sent(), 2);
    assert!(picture(&mut renderer, &camera, SMALL).unwrap() != first);

    // A clone of an `Arc` is the same mesh. A new `Arc` is a new one, even
    // with the same corners in it.
    let mut more = scene.clone();
    more.items
        .push(item(4, &Arc::clone(&cube), shifted([0.0, 0.0, 200.0])));
    renderer.set_scene(&more).unwrap();
    assert_eq!(renderer.meshes_sent(), 2);
    more.items
        .push(item(5, &a_box([100.0; 3]), shifted([0.0, 0.0, 400.0])));
    renderer.set_scene(&more).unwrap();
    assert_eq!(renderer.meshes_sent(), 3);

    // The board goes and comes back: it was let go, so it is sent again.
    let mut fewer = scene.clone();
    fewer.items.pop();
    renderer.set_scene(&fewer).unwrap();
    assert_eq!(renderer.meshes_sent(), 3);
    renderer.set_scene(&scene).unwrap();
    assert_eq!(renderer.meshes_sent(), 4);
    assert!(picture(&mut renderer, &camera, SMALL).unwrap() == first);
}

/// Two hundred parts, which is what the app is built for: four meshes are
/// sent, moving every part sends none, and the picture shows parts.
///
/// The parts stand in rows of twenty, 150 mm apart, each a box of one of
/// four sizes in one of four colours, with a few ghosts and marks among
/// them. The times are printed for a person to read. They are not checked:
/// a software driver on a busy machine is no measure.
///
/// The place that is looked at is the top of the part nearest the eye. A
/// part in the middle of the crowd will not do: an edge line of a neighbour
/// that stands in front passes within a pixel or two of almost any place on
/// it.
#[test]
fn two_hundred_parts_share_four_meshes() {
    let meshes = [
        a_box([100.0, 100.0, 100.0]),
        a_box([120.0, 60.0, 40.0]),
        a_box([40.0, 90.0, 130.0]),
        a_box([90.0, 90.0, 20.0]),
    ];
    let colours = [PALE, DARK, MID, RED];
    let parts = |nudge: f64| Scene {
        items: (0..200_u32)
            .map(|index| {
                let at = [
                    f64::from(index % 20) * 150.0 + nudge,
                    f64::from(index / 20) * 150.0,
                    0.0,
                ];
                let mut part = coloured(
                    item(u64::from(index), &meshes[index as usize % 4], shifted(at)),
                    colours[(index as usize / 4) % 4],
                );
                match index % 37 {
                    0 => part.mark = Mark::Selected,
                    1 => part.mark = Mark::Hovered,
                    2 => part.look = Look::Ghost,
                    _ => {}
                }
                part
            })
            .collect(),
        ground: Some(Ground {
            spacing_mm: 50.0,
            major_every: 4,
        }),
    };
    let scene = parts(0.0);
    let camera = home_of(&scene);
    let (_gpu, mut renderer) = a_renderer();

    let started = Instant::now();
    renderer.set_scene(&scene).unwrap();
    let first_set = started.elapsed();
    assert_eq!(renderer.meshes_sent(), 4);
    let started = Instant::now();
    let image = picture(&mut renderer, &camera, SIZE).unwrap();
    let first_drawn = started.elapsed();
    save_for_a_look(&image, "scene-two-hundred-parts");

    let started = Instant::now();
    renderer.set_scene(&parts(10.0)).unwrap();
    let set_again = started.elapsed();
    assert_eq!(renderer.meshes_sent(), 4);
    let started = Instant::now();
    let moved = picture(&mut renderer, &camera, SIZE).unwrap();
    let drawn_again = started.elapsed();
    assert!(moved != image, "moving every part changed nothing");

    report(&format!(
        "kerf-render 200 parts at 1280 x 720: first scene set in {} us and drawn in {} ms, \
         moved scene set in {} us and drawn in {} ms",
        first_set.as_micros(),
        first_drawn.as_millis(),
        set_again.as_micros(),
        drawn_again.as_millis(),
    ));

    // The last part, 199, is the nearest to the eye. It stands at x = 19 x
    // 150 = 2850 and y = 9 x 150 = 1350, is the flat box of 90 x 90 x 20
    // (199 = 4 x 49 + 3) and is dark (49 = 4 x 12 + 1), with no mark (199 =
    // 37 x 5 + 14). The middle of its top is at (2895, 1395, 20).
    //
    // The parts reach from the origin to (2940, 1450, 130): the last column
    // ends at 2850 + 90, the cubes of the last row at 1350 + 100, and the
    // tallest box is 130 high. So the camera looks at (1470, 725, 65) and
    // the eye is further along +X, +Y and +Z than any part. Every other
    // part ends at a smaller x than this one starts at, 2740 at most, or
    // stands in its column and ends at a smaller y, 1290 at most. So the
    // way from its top to the eye, which only goes on along +X and +Y,
    // meets none of them. Its own edges are 45 mm from the middle, 5 pixels
    // or more at this distance.
    let top_of_the_last = [2895.0, 1395.0, 20.0];
    assert_eq!(scene.bounds_mm(), Some(([0.0; 3], [2940.0, 1450.0, 130.0])));
    let found = seen_at(&image, &camera, top_of_the_last);
    assert!(is(found, DARK_TOP, 2.0), "{found:?}");
    // What is seen there is what a click there picks.
    let size = [1280.0, 720.0];
    let at = camera.project(top_of_the_last, size).unwrap();
    let hit = scene.pick(&camera.ray(at, size).unwrap()).unwrap();
    assert_eq!((hit.id, hit.normal), (199, [0.0, 0.0, 1.0]));
}

/// A scene that cannot be drawn is refused before anything is changed: the
/// picture afterwards is the picture before. The plain picture of one mesh
/// and a scene replace one another cleanly too.
///
/// Why this matters: the app sets a scene for every frame of a drag, and a
/// part whose numbers have gone wrong must not blank the view.
#[test]
fn a_scene_that_is_refused_leaves_the_last_one_showing() {
    let cube = a_box([100.0; 3]);
    let good = Scene {
        items: vec![
            coloured(item(1, &cube, RigidMm::IDENTITY), PALE),
            coloured(item(2, &cube, shifted([0.0, 200.0, 0.0])), DARK),
        ],
        ground: Some(Ground {
            spacing_mm: 50.0,
            major_every: 2,
        }),
    };
    let camera = home_of(&good);
    let (_gpu, mut renderer) = a_renderer();
    let before = draw(&mut renderer, &good, &camera, SMALL);
    let sent = renderer.meshes_sent();

    // An item that stands nowhere.
    let mut nowhere = good.clone();
    nowhere.items[1].placement = shifted([0.0, f64::NAN, 0.0]);
    let error = renderer.set_scene(&nowhere).unwrap_err();
    assert!(matches!(error, RenderError::BadScene(_)), "{error}");
    assert!(error.to_string().contains("item 2"), "{error}");

    // A mesh that names a corner it lacks.
    let mut broken = box_mesh([0.0; 3], [10.0; 3]);
    broken.triangles[0][0] = 99;
    let mut with_broken = good.clone();
    with_broken
        .items
        .push(item(9, &Arc::new(broken), RigidMm::IDENTITY));
    let error = renderer.set_scene(&with_broken).unwrap_err();
    assert!(matches!(error, RenderError::BadMesh(_)), "{error}");
    assert!(error.to_string().contains("item 9"), "{error}");

    // A grid with no spacing.
    let mut no_spacing = good.clone();
    no_spacing.ground = Some(Ground {
        spacing_mm: 0.0,
        major_every: 2,
    });
    let error = renderer.set_scene(&no_spacing).unwrap_err();
    assert!(matches!(error, RenderError::BadScene(_)), "{error}");

    assert_eq!(renderer.meshes_sent(), sent);
    assert!(
        picture(&mut renderer, &camera, SMALL).unwrap() == before,
        "a refused scene changed the picture"
    );

    // The same refusals come from the offscreen call, before it looks for
    // an adapter.
    let error = render_scene_offscreen(&nowhere, &camera, SMALL).unwrap_err();
    assert!(matches!(error, RenderError::BadScene(_)), "{error}");
    let error = render_scene_offscreen(&with_broken, &camera, SMALL).unwrap_err();
    assert!(matches!(error, RenderError::BadMesh(_)), "{error}");
    // And it draws what the renderer draws.
    let offscreen = render_scene_offscreen(&good, &camera, SMALL).unwrap();
    assert!(offscreen.image == before, "the offscreen picture differs");

    // The plain picture of one mesh in place of the scene, and the scene in
    // place of that: each is what a fresh renderer draws.
    let mesh = box_mesh([0.0; 3], [100.0; 3]);
    let (_other_gpu, mut fresh) = a_renderer();
    fresh.set_mesh(&mesh).unwrap();
    let plain = picture(&mut fresh, &camera, SMALL).unwrap();
    renderer.set_mesh(&mesh).unwrap();
    assert!(
        picture(&mut renderer, &camera, SMALL).unwrap() == plain,
        "the plain picture after a scene differs from the plain picture alone"
    );
    assert!(
        draw(&mut renderer, &good, &camera, SMALL) == before,
        "the scene after a plain picture differs from the scene alone"
    );
}

// ---------------------------------------------------------------------------
// Pictures for a person
// ---------------------------------------------------------------------------

/// A small table with things on and beside it: seven boxes in four colours.
/// The sizes are round numbers, not lumber sizes.
///
/// Items 1 to 4 are the legs, which share one mesh. Item 5 is the top, item
/// 6 a block that stands on the top and item 7 a board on the ground.
fn a_table() -> Scene {
    let leg = a_box([50.0, 50.0, 370.0]);
    let top = a_box([900.0, 400.0, 30.0]);
    let block = a_box([120.0, 80.0, 60.0]);
    let board = a_box([600.0, 90.0, 20.0]);
    let mut items = Vec::new();
    for (id, at) in [
        (1, [0.0, 0.0, 0.0]),
        (2, [850.0, 0.0, 0.0]),
        (3, [0.0, 350.0, 0.0]),
        (4, [850.0, 350.0, 0.0]),
    ] {
        items.push(coloured(item(id, &leg, shifted(at)), DARK));
    }
    items.push(coloured(item(5, &top, shifted([0.0, 0.0, 370.0])), PALE));
    items.push(coloured(
        item(6, &block, shifted([600.0, 200.0, 400.0])),
        MID,
    ));
    items.push(coloured(item(7, &board, shifted([150.0, 520.0, 0.0])), RED));
    Scene {
        items,
        ground: Some(Ground {
            spacing_mm: 50.0,
            major_every: 4,
        }),
    }
}

/// Six cubes in two rows: a pale row and a dark row, each unmarked, hovered
/// and selected from left to right as the home view shows them.
fn the_marks() -> Scene {
    let cube = a_box([100.0; 3]);
    let mut items = Vec::new();
    let mut id = 0;
    for (colour, y) in [(PALE, 0.0), (DARK, 260.0)] {
        for (mark, x) in [
            (Mark::None, 400.0),
            (Mark::Hovered, 200.0),
            (Mark::Selected, 0.0),
        ] {
            id += 1;
            items.push(marked(
                coloured(item(id, &cube, shifted([x, y, 0.0])), colour),
                mark,
            ));
        }
    }
    Scene {
        items,
        ground: Some(Ground {
            spacing_mm: 50.0,
            major_every: 4,
        }),
    }
}

/// Draws the pictures a person looks at before saying the scene is drawn
/// well, and saves them where `KERF_TEST_IMAGE_DIR` says. Without that
/// variable it only checks that each of them can be drawn, and that drawing
/// one twice gives the same bytes.
///
/// - `scene-table`: several boxes of different colours on the grid, from
///   the home view. `scene-table-crossing` and `scene-table-foot` are parts
///   of it six times larger: where grid lines cross, and where a leg stands
///   on the grid.
/// - `scene-table-ghost-and-selected`: the same with the top a ghost, the
///   far leg selected behind it, and the board hovered.
///   `scene-table-selected-leg` is that leg four times larger.
/// - `scene-marks`: unmarked, hovered and selected on a pale wood and on a
///   dark one. `scene-marks-pale` and `scene-marks-dark` are each row close
///   up, and `-corners` the nearest corner of each cube six times larger.
#[test]
fn the_pictures_to_look_at_can_be_drawn() {
    let (_gpu, mut renderer) = a_renderer();

    let table = a_table();
    let camera = home_of(&table);
    let image = draw(&mut renderer, &table, &camera, SIZE);
    assert!(
        picture(&mut renderer, &camera, SIZE).unwrap() == image,
        "the same scene drawn twice gave two pictures"
    );
    save_for_a_look(&image, "scene-table");
    let view = View::new(camera, SIZE);
    for (name, world) in [
        ("crossing", [1000.0, 600.0, 0.0]),
        ("foot", [900.0, 400.0, 0.0]),
    ] {
        let (column, row) = view.place(world);
        let part = magnified(&image, [column as u32 - 60, row as u32 - 40], [120, 80], 6);
        save_for_a_look(&part, &format!("scene-table-{name}"));
    }

    let mut changed = a_table();
    changed.items[4].look = Look::Ghost;
    changed.items[0].mark = Mark::Selected;
    changed.items[6].mark = Mark::Hovered;
    let image = draw(&mut renderer, &changed, &camera, SIZE);
    save_for_a_look(&image, "scene-table-ghost-and-selected");
    // The selected leg, from the origin to (50, 50, 370): its middle.
    let (column, row) = view.place([25.0, 25.0, 185.0]);
    let part = magnified(&image, [column as u32 - 40, row as u32 - 100], [80, 200], 4);
    save_for_a_look(&part, "scene-table-selected-leg");

    let marks = the_marks();
    let camera = home_of(&marks);
    let image = draw(&mut renderer, &marks, &camera, SIZE);
    save_for_a_look(&image, "scene-marks");

    for (name, y) in [("pale", 0.0), ("dark", 260.0)] {
        let camera = Camera::home([0.0, y, 0.0], [500.0, y + 100.0, 100.0]);
        let image = picture(&mut renderer, &camera, SIZE).unwrap();
        save_for_a_look(&image, &format!("scene-marks-{name}"));
        let view = View::new(camera, SIZE);
        let corners: Vec<Image> = [400.0, 200.0, 0.0]
            .into_iter()
            .map(|x| {
                let (column, row) = view.place([x + 100.0, y + 100.0, 100.0]);
                magnified(&image, [column as u32 - 30, row as u32 - 30], [60, 60], 6)
            })
            .collect();
        save_for_a_look(
            &side_by_side(&corners),
            &format!("scene-marks-{name}-corners"),
        );
    }
}

// ---------------------------------------------------------------------------
// The trouble mark
// ---------------------------------------------------------------------------

fn troubled(mut item: Item) -> Item {
    item.troubled = true;
    item
}

/// The yellow the trouble mark is drawn in, as bytes (`CAUTION` in
/// `style.rs`). As light it is (1, 0.610496, 0).
const CAUTION: [f64; 3] = [255.0, 205.0, 0.0];

/// A cube of 100 mm from the origin, alone, with no ground.
fn a_cube(colour: [u8; 3], change: impl Fn(Item) -> Item) -> Scene {
    let mut scene = one_cube(colour, Mark::None);
    scene.items = scene.items.into_iter().map(change).collect();
    scene
}

/// The darkest and the lightest of the 41 pixels of the middle row from 21
/// left of the middle pixel to 19 right of it, by [`brightness`]. That is
/// two whole steps of the trouble mark's stripes, from the middle of one
/// stripe to the middle of the next but one.
fn darkest_and_lightest(image: &Image) -> (f64, f64) {
    (-21..=19)
        .map(|across| brightness(from_the_middle(image, across, 0)))
        .fold((f64::INFINITY, 0.0), |(darkest, lightest), found| {
            (darkest.min(found), lightest.max(found))
        })
}

/// A troubled item wears the trouble mark: stripes that slant across its
/// faces, each a dark band with a yellow stripe down its middle, with the
/// wood untouched between them. The mark is more than a colour: on a pale
/// wood the band is much darker than the wood, on a dark wood the stripe is
/// much lighter, and on either the face is light and dark by turns where an
/// untroubled one is flat.
///
/// A cube of 100 mm is looked at with the camera's target at the middle of
/// its Front face, (50, 100, 50), which is seen at the middle of the middle
/// pixel, (320, 180). A millimetre there is 0.954 pixels. The face is 100 mm
/// wide at 30 degrees to the picture, so it reaches 100 x cos 30 x 0.954 / 2
/// = 41 pixels to either side of the middle, and no less up and down the 21
/// columns either side that are used here. Every pixel below is on the
/// Front face, 15 pixels or more from its edges.
///
/// **Where the stripes are** (`stripes.wgsl`). They slant up to the right,
/// 20 pixels from one to the next along a row (`TROUBLE_EVERY_PX`). The
/// middle of a stripe is where a pixel's column and row and one more (its
/// middle is half a pixel in, both ways) add up to a multiple of 20. In row
/// 180 that is column 319, where 319 + 180 + 1 = 500, and columns 299 and
/// 339: 1 left of the middle pixel, 21 left and 19 right. A pixel `k`
/// columns from there is 0.7071 k from the stripe's middle, measured across
/// the stripe.
///
/// **What each pixel shows.** The yellow stripe is 3 pixels wide and covers
/// everything (`TROUBLE_STRIPE`); the dark band is 7 wide and covers 0.7
/// (`TROUBLE_BAND`). An edge is a ramp one pixel wide, so a line of width w
/// covers 0.5 + w / 2 - 0.7071 k of a pixel, held between 0 and 1:
///
/// | k | stripe covers | band covers | the pixel shows |
/// | --- | --- | --- | --- |
/// | 0, 1 | 1 | 1 | the yellow itself, (255, 205, 0) |
/// | 2 | 0.586 | 1 | yellow going over to the band |
/// | 3, 4 | 0 | 1 | 0.3 of the face's light |
/// | 5 | 0 | 0.464 | the band going over to the face |
/// | 6 to 10 | 0 | 0 | the face, untouched |
///
/// 0.3 of the pale Front face, (0.530834, 0.409545, 0.235822), is (0.159250,
/// 0.122864, 0.070747), which is (111.09, 98.28, 75.20). Of the dark one,
/// (0.071795, 0.034394, 0.022208), it is (0.021539, 0.010318, 0.006662),
/// which is (40.34, 25.98, 19.32).
///
/// **More than a colour.** [`brightness`] is the mean of the three bytes.
/// The pale face is 165.8, its band 94.9 and the yellow 153.3: the band is
/// 71 darker than the wood. The dark face is 56.3, its band 28.5: the yellow
/// is 97 lighter than the wood. So from the darkest pixel of two steps of
/// the stripes to the lightest is 71 on the pale wood and 125 on the dark
/// one, where an untroubled face is the same throughout.
///
/// **Slanting.** From the middle of a stripe, 5 columns right and 5 rows up
/// is on the same stripe: the sum has not changed. 5 right and 5 down is 10
/// along, half way to the next stripe, where the face shows.
///
/// **The line scale.** At a scale of 2 the stripes are twice as wide and 40
/// pixels apart: columns 299 and 339 are still the middles of stripes (480
/// and 520 are multiples of 40) and column 319 is now half way between two
/// (500 is not), 20 columns from either, where the face shows.
///
/// Why this fails if the mark is not drawn: every one of these pixels shows
/// the face, and the troubled picture is the untroubled one.
#[test]
fn a_troubled_item_wears_stripes_that_are_more_than_a_colour() {
    let camera = looking_at([50.0, 100.0, 50.0]);
    let (_gpu, mut renderer) = a_renderer();
    for (name, colour, face, band) in [
        ("pale", PALE, PALE_FRONT, [111.09, 98.28, 75.20]),
        ("dark", DARK, DARK_FRONT, [40.34, 25.98, 19.32]),
    ] {
        let plain = draw(&mut renderer, &a_cube(colour, |item| item), &camera, SMALL);
        let striped = draw(&mut renderer, &a_cube(colour, troubled), &camera, SMALL);

        // Untroubled, the face is one flat colour from end to end.
        for across in -21..=19 {
            let found = from_the_middle(&plain, across, 0);
            assert!(is(found, face, 2.0), "{name}, plain, {across}: {found:?}");
        }
        let (darkest, lightest) = darkest_and_lightest(&plain);
        assert!(lightest - darkest <= 2.0, "{name}: {darkest} to {lightest}");

        // The middles of three stripes, and the pixel either side of one.
        for across in [-21, -2, -1, 0, 19] {
            let found = from_the_middle(&striped, across, 0);
            assert!(is(found, CAUTION, 2.0), "{name}, {across}: {found:?}");
        }
        // The dark band, clear of the yellow, on both sides of a stripe.
        for across in [-5, -4, 2, 3] {
            let found = from_the_middle(&striped, across, 0);
            assert!(
                is(found, band, 3.0),
                "{name}, {across}: {found:?}, by hand {band:?}"
            );
        }
        // Between two stripes the face is left as it was, to the byte.
        for across in 5..=13 {
            let found = from_the_middle(&striped, across, 0);
            assert!(is(found, face, 2.0), "{name}, {across}: {found:?}");
            assert_eq!(
                found,
                from_the_middle(&plain, across, 0),
                "{name}, {across}"
            );
        }

        // Down a column the stripes come every 20 rows too.
        for down in [-20, 0, 20] {
            let found = from_the_middle(&striped, -1, down);
            assert!(is(found, CAUTION, 2.0), "{name}, down {down}: {found:?}");
        }
        for down in [-10, 10] {
            let found = from_the_middle(&striped, -1, down);
            assert!(is(found, face, 2.0), "{name}, down {down}: {found:?}");
        }
        // Up to the right is along the stripe; down to the right leaves it.
        let along = from_the_middle(&striped, 4, -5);
        let off = from_the_middle(&striped, 4, 5);
        assert!(is(along, CAUTION, 2.0), "{name}: {along:?}");
        assert!(is(off, face, 2.0), "{name}: {off:?}");

        // More than a colour: light and dark by turns.
        let (darkest, lightest) = darkest_and_lightest(&striped);
        report(&format!(
            "kerf-render trouble mark on {name}: {darkest:.1} to {lightest:.1} across two \
             stripes, where the face is {:.1}",
            brightness(from_the_middle(&plain, 0, 0))
        ));
        assert!(
            lightest - darkest >= 60.0,
            "{name}: {darkest} to {lightest}"
        );
    }

    // On the pale wood it is the band that stands out, and on the dark wood
    // the stripe: each 60 or more from the wood's own brightness.
    let pale = draw(&mut renderer, &a_cube(PALE, troubled), &camera, SMALL);
    let wood = brightness(from_the_middle(&pale, 9, 0));
    let band = brightness(from_the_middle(&pale, 2, 0));
    assert!(band < wood - 60.0, "the band is {band} on a wood of {wood}");

    // The line scale: twice as far apart on the pale cube.
    renderer.set_line_scale(2.0);
    let doubled = picture(&mut renderer, &camera, SMALL).unwrap();
    for across in [-21, 19] {
        let found = from_the_middle(&doubled, across, 0);
        assert!(is(found, CAUTION, 2.0), "doubled, {across}: {found:?}");
    }
    let found = from_the_middle(&doubled, -1, 0);
    assert!(is(found, PALE_FRONT, 2.0), "doubled: {found:?}");
    renderer.set_line_scale(1.0);

    let dark = draw(&mut renderer, &a_cube(DARK, troubled), &camera, SMALL);
    let wood = brightness(from_the_middle(&dark, 9, 0));
    let stripe = brightness(from_the_middle(&dark, -1, 0));
    assert!(
        stripe > wood + 60.0,
        "the stripe is {stripe} on a wood of {wood}"
    );
}

/// A troubled ghost has the stripes too, fainter, and plain to see against
/// the little of its faces that a ghost shows.
///
/// The same cube and camera as the test above, with the cube a ghost. Its
/// Front face covers 0.18 of the background behind it (`GHOST_COVER`), and
/// nothing else of the cube is seen through it: its far faces are not drawn
/// and its far edges are hidden by the near faces. The background is
/// (0.014444, 0.017642, 0.021219).
///
/// On a ghost the band covers 0.3 and the stripe 0.6 (`GHOST_TROUBLE_BAND`,
/// `GHOST_TROUBLE_STRIPE`). With yellow (1, 0.610496, 0):
///
/// | | pale | dark |
/// | --- | --- | --- |
/// | the face: 0.18 x face + 0.82 x background | (0.107394, 0.088184, 0.059848) | (0.024767, 0.020657, 0.021397) |
/// | as bytes | (92.15, 83.78, 69.20) | (43.60, 39.40, 40.19) |
/// | under the band: 0.7 of that | (0.075176, 0.061729, 0.041893) | (0.017337, 0.014460, 0.014978) |
/// | as bytes | (77.49, 70.28, 57.70) | (35.64, 32.02, 32.70) |
/// | the stripe: 0.6 x yellow + 0.4 x the line above | (0.630070, 0.390989, 0.016757) | (0.606935, 0.372082, 0.005991) |
/// | as bytes | (207.90, 167.89, 34.94) | (204.47, 164.17, 17.87) |
///
/// The stripe's middle is 1 column left of the middle pixel, the band alone
/// 3 and 4 columns from there, and the face alone 6 to 14 (the table in the
/// test above). The stripe is 55 brighter than the pale ghost's face and 88
/// brighter than the dark one's: a ghost that is troubled is not missed.
/// It is not the full yellow either, which is a solid item's.
#[test]
fn a_troubled_ghost_has_fainter_stripes() {
    let camera = looking_at([50.0, 100.0, 50.0]);
    let (_gpu, mut renderer) = a_renderer();
    for (name, colour, face, band, stripe) in [
        (
            "pale",
            PALE,
            [92.15, 83.78, 69.20],
            [77.49, 70.28, 57.70],
            [207.90, 167.89, 34.94],
        ),
        (
            "dark",
            DARK,
            [43.60, 39.40, 40.19],
            [35.64, 32.02, 32.70],
            [204.47, 164.17, 17.87],
        ),
    ] {
        let plain = draw(&mut renderer, &a_cube(colour, ghost), &camera, SMALL);
        let striped = draw(
            &mut renderer,
            &a_cube(colour, |item| troubled(ghost(item))),
            &camera,
            SMALL,
        );

        let on_the_stripe = from_the_middle(&striped, -1, 0);
        assert!(
            is(on_the_stripe, stripe, 3.0),
            "{name}: {on_the_stripe:?}, by hand {stripe:?}"
        );
        assert!(
            !is(on_the_stripe, CAUTION, 20.0),
            "{name}: {on_the_stripe:?}"
        );
        for across in [2, 3] {
            let found = from_the_middle(&striped, across, 0);
            assert!(
                is(found, band, 3.0),
                "{name}, {across}: {found:?}, by hand {band:?}"
            );
        }
        for across in 5..=13 {
            let found = from_the_middle(&striped, across, 0);
            assert!(
                is(found, face, 3.0),
                "{name}, {across}: {found:?}, by hand {face:?}"
            );
            assert_eq!(
                found,
                from_the_middle(&plain, across, 0),
                "{name}, {across}"
            );
        }
        let between = from_the_middle(&striped, 9, 0);
        assert!(
            brightness(on_the_stripe) > brightness(between) + 40.0,
            "{name}: {on_the_stripe:?} beside {between:?}"
        );
    }
}

/// A troubled item that is hovered or selected shows both: the mark's
/// outline on its edges, and the stripes on its faces. With no mark its
/// edges are drawn in the mark's own yellow.
///
/// The cube of the marks' test, looked at with the camera's target at the
/// middle of its upright edge between Right and Front, (100, 100, 50), so
/// the edge runs up the picture through the middle of the middle pixel. The
/// Right face is on its left, 48 pixels wide (100 mm at 60 degrees to the
/// picture), and the Front face on its right, 83 wide.
///
/// **The edge.** Each outline's line is 1.5 pixels wide or more and covers
/// the middle pixel's four samples:
///
/// - no mark: the yellow, which covers everything (`TROUBLE_EDGE`);
/// - hovered: the white line that covers 0.9, over a rim and an edge that
///   let through less than a hundredth of what is under them, so (243.7,
///   243.7, 243.6) as on an untroubled cube, give or take one;
/// - selected: the accent, which covers everything.
///
/// **The faces.** In row 180 the stripes' middles are at columns 299 and
/// 339 (the test above): 21 left of the edge, on the Right face, and 19
/// right of it, on the Front face. Both show the yellow whatever the mark.
/// Column 329, 9 right of the edge, is half way between two stripes and
/// shows the Front face in the mark's own tint, which the marks' test works
/// out: (192.60, 171.44, 133.33) unmarked, (193.66, 173.55, 137.35) hovered
/// and (182.44, 170.42, 139.77) selected. It is clear of every outline: the
/// widest, the selected one's rim, reaches 2.75 pixels.
///
/// Why this fails if one mark hides the other: without the stripes the two
/// stripe pixels show the faces, and without the mark's outline the middle
/// pixel is yellow in all three.
#[test]
fn a_troubled_item_keeps_its_stripes_under_a_mark() {
    let camera = looking_at([100.0, 100.0, 50.0]);
    let (_gpu, mut renderer) = a_renderer();
    for (mark, edge, within, face) in [
        (Mark::None, CAUTION, 2.0, PALE_FRONT),
        (
            Mark::Hovered,
            [243.73, 243.67, 243.58],
            3.0,
            [193.66, 173.55, 137.35],
        ),
        (Mark::Selected, ACCENT, 2.0, [182.44, 170.42, 139.77]),
    ] {
        let scene = a_cube(PALE, |item| troubled(marked(item, mark)));
        let image = draw(&mut renderer, &scene, &camera, SMALL);

        let on_the_edge = from_the_middle(&image, 0, 0);
        assert!(
            is(on_the_edge, edge, within),
            "{mark:?}: the edge shows {on_the_edge:?}, by hand {edge:?}"
        );
        for across in [-21, 19] {
            let found = from_the_middle(&image, across, 0);
            assert!(is(found, CAUTION, 2.0), "{mark:?}, {across}: {found:?}");
        }
        let between = from_the_middle(&image, 9, 0);
        assert!(
            is(between, face, 2.0),
            "{mark:?}: between two stripes {between:?}, by hand {face:?}"
        );
    }

    // Untroubled and unmarked, the same edge is the thin dark line.
    let plain = draw(&mut renderer, &one_cube(PALE, Mark::None), &camera, SMALL);
    let found = from_the_middle(&plain, 0, 0);
    assert!(is(found, [73.81, 64.91, 49.41], 3.0), "{found:?}");
}

/// The stripes are on the troubled item and nowhere else, and what stands
/// in front of the item hides them as it hides the item.
///
/// A pale cube of 100 mm on a grid, looked at with the camera's target at
/// the middle of its Front face, (50, 100, 50), as in the tests above. A
/// dark plate of 60 x 20 x 60 mm stands between, facing Front, with the
/// middle of its Front face on the line of sight, 150 mm towards the eye:
/// at (50, 100, 50) + 150 x (0.433, 0.75, 0.5) = (114.95, 212.5, 125). So
/// the plate reaches from (84.95, 192.5, 95) to (144.95, 212.5, 155). It is
/// 450 mm from the eye, where a millimetre is 0.954 x 600 / 450 = 1.272
/// pixels, and its Front face, 60 mm each way at 30 degrees to the picture,
/// is 60 x cos 30 x 1.272 = 66 pixels wide and high: 33 either side of the
/// middle pixel. The cube's Front face reaches 41 either side, so the plate
/// hides its middle and leaves a frame of it showing.
///
/// In row 180 the middles of the cube's stripes are at columns 299, 319 and
/// 339, all behind the plate. With the cube troubled, the pixels from 21
/// left of the middle to 21 right, 8 rows up and down, are what they were
/// to the byte, and show the plate's Front face: the stripes behind the
/// plate are not drawn on it. Stripes drawn whatever stood in front would
/// put the yellow there.
///
/// Every pixel that the trouble mark changes is within 3 pixels of the box
/// round where the cube's eight corners are seen: the stripes are on the
/// cube's own faces, and its outline reaches 1.75 pixels out from its
/// edges. It changes a great many pixels there. By hand the cube's Right
/// face is 48 pixels by 83, about 4,000, its top about 4,500 and what shows
/// of its Front face 83 x 83 - 66 x 66 = 2,500, and the bands and stripes
/// cover half of that: 5,000 or so.
#[test]
fn the_stripes_stay_on_their_item_and_behind_what_hides_it() {
    let cube = a_box([100.0; 3]);
    let plate = a_box([60.0, 20.0, 60.0]);
    let scene = |trouble: bool| Scene {
        items: vec![
            Item {
                troubled: trouble,
                ..coloured(item(1, &cube, RigidMm::IDENTITY), PALE)
            },
            coloured(item(2, &plate, shifted([84.95, 192.5, 95.0])), DARK),
        ],
        ground: Some(Ground {
            spacing_mm: 50.0,
            major_every: 2,
        }),
    };
    let camera = looking_at([50.0, 100.0, 50.0]);
    let (_gpu, mut renderer) = a_renderer();
    let plain = draw(&mut renderer, &scene(false), &camera, SMALL);
    let striped = draw(&mut renderer, &scene(true), &camera, SMALL);
    save_for_a_look(&striped, "trouble-mark-behind");

    for down in -8..=8 {
        for across in -21..=21 {
            let found = from_the_middle(&striped, across, down);
            assert!(is(found, DARK_FRONT, 2.0), "({across}, {down}): {found:?}");
            assert_eq!(found, from_the_middle(&plain, across, down));
        }
    }

    // The box round the cube as it is seen, and 3 pixels more.
    let size = [f64::from(SMALL.width), f64::from(SMALL.height)];
    let (mut lowest, mut highest) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for corner in 0..8 {
        let world = [0, 1, 2].map(|axis| {
            if (corner >> axis) & 1 == 0 {
                0.0
            } else {
                100.0
            }
        });
        let seen = camera.project(world, size).unwrap();
        for way in 0..2 {
            lowest[way] = lowest[way].min(seen[way] - 3.0);
            highest[way] = highest[way].max(seen[way] + 3.0);
        }
    }
    let mut changed = 0;
    for row in 0..SMALL.height {
        for column in 0..SMALL.width {
            if striped.pixel(column, row) == plain.pixel(column, row) {
                continue;
            }
            changed += 1;
            let middle = [f64::from(column) + 0.5, f64::from(row) + 0.5];
            assert!(
                (0..2).all(|way| middle[way] >= lowest[way] && middle[way] <= highest[way]),
                "the mark changed pixel ({column}, {row}), outside {lowest:?} to {highest:?}"
            );
        }
    }
    assert!(changed > 2000, "the mark changed {changed} pixels");
}

/// Several pictures of one width one above another, for looking at.
fn one_above_another(parts: &[Image]) -> Image {
    let width = parts[0].size.width;
    let height: u32 = parts.iter().map(|part| part.size.height).sum();
    let rgba = parts
        .iter()
        .flat_map(|part| part.rgba.iter().copied())
        .collect();
    Image {
        size: ImageSize { width, height },
        rgba,
    }
}

/// A row of short legs of one wood, 150 mm apart, from left to right as
/// the home view shows them: a mortised leg as it will be cut; the blank of
/// a leg whose mortise could not be worked out, troubled; the same two
/// selected; a troubled blank under the pointer; a troubled ghost; and an
/// untroubled ghost.
///
/// A leg is 60 x 60 x 300 mm. The mortise is in the face that points
/// Front: 30 mm across, 80 mm up and 30 mm deep.
fn a_row_of_legs(colour: [u8; 3]) -> Scene {
    let size = [60.0, 60.0, 300.0];
    let mortised = Arc::new(pocketed_box(
        [0.0; 3],
        size,
        [15.0, 45.0],
        [180.0, 260.0],
        30.0,
    ));
    let blank = a_box(size);
    let leg = |place: u32, mesh: &Arc<Mesh>| {
        let x = f64::from(6 - place) * 150.0;
        coloured(item(u64::from(place), mesh, shifted([x, 0.0, 0.0])), colour)
    };
    Scene {
        items: vec![
            leg(0, &mortised),
            troubled(leg(1, &blank)),
            marked(leg(2, &mortised), Mark::Selected),
            troubled(marked(leg(3, &blank), Mark::Selected)),
            troubled(marked(leg(4, &blank), Mark::Hovered)),
            troubled(ghost(leg(5, &blank))),
            ghost(leg(6, &mortised)),
        ],
        ground: Some(Ground {
            spacing_mm: 50.0,
            major_every: 4,
        }),
    }
}

/// Draws the pictures a person looks at before saying the trouble mark
/// reads, and saves them where `KERF_TEST_IMAGE_DIR` says. Without that
/// variable it only checks that they can be drawn.
///
/// - `trouble-mark`: [`a_row_of_legs`] on a pale wood, and under it the
///   same on a dark one.
/// - `trouble-mark-close`: the same two rows from nearer, with the view
///   fitted to the four legs on the left: untroubled, troubled, and each of
///   them selected. The other three are behind them, smaller.
/// - `trouble-mark-pale-stripes` and `trouble-mark-dark-stripes`: where the
///   troubled leg's stripes cross its upright edge, six times larger.
/// - `trouble-mark-table`: the table, with its top and one leg troubled.
///
/// `the_stripes_stay_on_their_item_and_behind_what_hides_it` saves
/// `trouble-mark-behind` too.
#[test]
fn the_trouble_mark_can_be_looked_at() {
    let (_gpu, mut renderer) = a_renderer();
    let strip = ImageSize {
        width: 1280,
        height: 480,
    };
    let mut rows = Vec::new();
    let mut close = Vec::new();
    for (name, colour) in [("pale", PALE), ("dark", DARK)] {
        let scene = a_row_of_legs(colour);
        let camera = home_of(&scene);
        let image = draw(&mut renderer, &scene, &camera, strip);
        assert!(
            picture(&mut renderer, &camera, strip).unwrap() == image,
            "the same scene drawn twice gave two pictures"
        );
        rows.push(image);

        // The four legs on the left, from x = 450 to 960.
        let camera = Camera::home([450.0, 0.0, 0.0], [960.0, 60.0, 300.0]);
        let image = picture(&mut renderer, &camera, strip).unwrap();
        // The troubled leg's upright edge between Right and Front.
        let view = View::new(camera, strip);
        let (column, row) = view.place([810.0, 60.0, 150.0]);
        save_for_a_look(
            &magnified(&image, [column as u32 - 50, row as u32 - 40], [100, 80], 6),
            &format!("trouble-mark-{name}-stripes"),
        );
        close.push(image);
    }
    save_for_a_look(&one_above_another(&rows), "trouble-mark");
    save_for_a_look(&one_above_another(&close), "trouble-mark-close");

    // The table, with its top and one leg troubled: a large part and a
    // small one among parts that are as they will be cut.
    let mut table = a_table();
    table.items[4].troubled = true;
    table.items[1].troubled = true;
    let camera = home_of(&table);
    let image = draw(&mut renderer, &table, &camera, SIZE);
    save_for_a_look(&image, "trouble-mark-table");
}

// ---------------------------------------------------------------------------
// The X-ray look
// ---------------------------------------------------------------------------

/// In the X-ray look a block hidden behind another shows its edges through
/// it; drawn solid, it does not.
///
/// The camera looks level along -Y from (0, 1500, 0). A pale slab stands in
/// front, from x = -200 to 200 and z = -150 to 150, its face at y = 0. A red
/// block stands behind it, from x = -50 to 50, y = -120 to -60 and z = -50
/// to 50: wholly behind the slab, so solid wood hides it. Its upright edge
/// at x = 50 on its front face, at y = -60, is seen at a column of its own,
/// nearer the middle than the slab's ends.
///
/// - Drawn solid, every pixel a few columns either side of that edge is the
///   slab's face, (221.90, 197.73, 154.23) by the table in
///   `a_ghost_is_mixed_with_what_is_behind_it`, to 2.
/// - In X-ray, a line nearly white and drawn over everything
///   (`XRAY_EDGE`) lies along the edge. The slab's clear face covers it by
///   0.3 (`XRAY_COVER`), so by hand that pixel holds at least 0.7 x 0.7 =
///   0.49 white light on top of what the faces give, where twelve columns
///   inward, over the block's face and away from any edge, there is no
///   line: the edge's column is brighter by far more than the 30 asked.
///
/// The two pictures are drawn in one run on one device (the image rule).
#[test]
fn in_x_ray_a_block_behind_another_shows_its_edges() {
    let slab = a_box([400.0, 20.0, 300.0]);
    let block = a_box([100.0, 60.0, 100.0]);
    let slab = coloured(item(1, &slab, shifted([-200.0, -20.0, -150.0])), PALE);
    let block = coloured(item(2, &block, shifted([-50.0, -120.0, -50.0])), RED);
    let camera = level_at([0.0; 3]);
    let with_look = |look| Scene {
        items: vec![
            Item {
                look,
                ..slab.clone()
            },
            Item {
                look,
                ..block.clone()
            },
        ],
        ground: None,
    };
    let (_gpu, mut renderer) = a_renderer();
    let solid = draw(&mut renderer, &with_look(Look::Solid), &camera, SMALL);
    let xray = draw(&mut renderer, &with_look(Look::XRay), &camera, SMALL);
    save_for_a_look(&solid, "scene-x-ray-off");
    save_for_a_look(&xray, "scene-x-ray-on");

    let size = [f64::from(SMALL.width), f64::from(SMALL.height)];
    let [x, y] = camera.project([50.0, -60.0, 0.0], size).unwrap();
    let (column, row) = (x.floor() as i64, y.floor() as i64);
    let pixel = |image: &Image, column: i64| {
        image
            .pixel(u32::try_from(column).unwrap(), u32::try_from(row).unwrap())
            .unwrap()
    };
    let near: Vec<i64> = (column - 3..=column + 3).collect();
    let slab_solid = [221.90, 197.73, 154.23];
    for at in &near {
        let found = pixel(&solid, *at);
        assert!(is(found, slab_solid, 2.0), "column {at}: {found:?}");
    }
    let brightest = near
        .iter()
        .map(|at| brightness(pixel(&xray, *at)))
        .fold(0.0, f64::max);
    // Inward is towards the middle of the picture, where the block is.
    let inward = if column > i64::from(MIDDLE.0) {
        column - 12
    } else {
        column + 12
    };
    let plain = brightness(pixel(&xray, inward));
    assert!(brightest > plain + 30.0, "{brightest} against {plain}");
    // The edge is not there for want of the block: the block's face shows
    // through the slab in X-ray, and differs from the slab drawn solid.
    assert!(!is(pixel(&xray, inward), slab_solid, 6.0));
}

// ---------------------------------------------------------------------------
// What a joint brings with it
// ---------------------------------------------------------------------------

/// A board 300 x 40 x 100 mm from the origin with a square hole 40 mm
/// across and 30 mm deep in its Front face, x from 130 to 170 and z from
/// 30 to 70, and a peg that fills the hole with its end flush in the face:
/// the way a dowel's or a peg's end is seen in a board. The board is item
/// 1 in `wood`; the peg is item 1 too, as the scene builder gives it, in
/// [`crate::accessory_colour`] of that wood.
fn a_pegged_board(wood: [u8; 3]) -> Scene {
    let board = Arc::new(pocketed_box(
        [0.0, 0.0, 0.0],
        [300.0, 40.0, 100.0],
        [130.0, 170.0],
        [30.0, 70.0],
        30.0,
    ));
    let peg = Arc::new(crate::test_shapes::box_mesh(
        [130.0, 10.0, 30.0],
        [170.0, 40.0, 70.0],
    ));
    Scene {
        items: vec![
            coloured(item(1, &board, RigidMm::IDENTITY), wood),
            coloured(
                item(1, &peg, RigidMm::IDENTITY),
                crate::accessory_colour(wood),
            ),
        ],
        ground: None,
    }
}

/// A peg's end flush in a board's face is seen as another piece of wood:
/// darker in a pale board, paler in a dark one, with a dark line round it.
///
/// - The middle of the board's face left of the hole, (60, 40, 50), is the
///   wood's Front shade from the table at the top of this file, to 2.
/// - The middle of the peg's end, (150, 40, 50), is more than 30 darker
///   (pale) or lighter (dark) than that, by [`brightness`]: the colours of
///   `accessory_colour` differ by at least 30 in lightness, and the face's
///   light is the same share of either. Not worked to the byte: what is
///   asked is that it is told apart.
/// - On the line round its end, at the hole's left edge, (130, 40, 50), the
///   darkest pixel within two of it is darker than both, by the edge's
///   dark line.
///
/// Saved as `scene-accessory`, pale above dark, and
/// `scene-accessory-close`, the peg's ends four times larger.
#[test]
fn an_accessory_is_seen_as_another_piece_in_its_part() {
    let (_gpu, mut renderer) = a_renderer();
    let mut whole = Vec::new();
    let mut close = Vec::new();
    let mut rims = Vec::new();
    for (wood, front) in [(PALE, PALE_FRONT), (DARK, DARK_FRONT)] {
        let scene = a_pegged_board(wood);
        let camera = Camera {
            distance_mm: 600.0,
            ..home_of(&scene)
        };
        let image = draw(&mut renderer, &scene, &camera, SMALL);
        let board = seen_at(&image, &camera, [60.0, 40.0, 50.0]);
        let peg = seen_at(&image, &camera, [150.0, 40.0, 50.0]);
        assert!(is(board, front, 2.0), "{wood:?}: the board shows {board:?}");
        let (board_light, peg_light) = (brightness(board), brightness(peg));
        if wood == PALE {
            assert!(peg_light < board_light - 30.0, "{peg:?} against {board:?}");
        } else {
            assert!(peg_light > board_light + 30.0, "{peg:?} against {board:?}");
        }
        // The line is a pixel wide and the place may fall beside it, so
        // the darkest pixel within two of it is taken.
        let size = [f64::from(SMALL.width), f64::from(SMALL.height)];
        let [x, y] = camera.project([130.0, 40.0, 50.0], size).unwrap();
        let rim = (-2..=2)
            .flat_map(|across: i32| (-2..=2).map(move |down: i32| (across, down)))
            .filter_map(|(across, down)| {
                image.pixel(
                    (x as i32 + across).try_into().ok()?,
                    (y as i32 + down).try_into().ok()?,
                )
            })
            .map(brightness)
            .fold(f64::MAX, f64::min);
        rims.push((wood, rim, board_light.min(peg_light)));

        let size = [f64::from(SMALL.width), f64::from(SMALL.height)];
        let [x, y] = camera.project([150.0, 40.0, 50.0], size).unwrap();
        close.push(magnified(
            &image,
            [x as u32 - 50, y as u32 - 40],
            [100, 80],
            4,
        ));
        whole.push(image);
    }
    save_for_a_look(&one_above_another(&whole), "scene-accessory");
    save_for_a_look(&side_by_side(&close), "scene-accessory-close");
    for (wood, rim, darkest) in rims {
        assert!(
            rim < darkest,
            "{wood:?}: {rim} on the rim, against {darkest}"
        );
    }
}
