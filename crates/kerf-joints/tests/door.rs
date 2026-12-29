// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A door of five parts, its panel in a groove in each member, worked by
//! hand: the panel goes into its frame, and it is cut as the cut list
//! says.
//!
//! 1/64 in is 396,875 nm, so 1/8 in is 3,175,000 nm, 1/4 in 6,350,000,
//! 3/8 in 9,525,000, 1 1/4 in 31,750,000 and 1 in 25,400,000. One cubic
//! inch is 25,400,000^3 nm3.
//!
//! # The door
//!
//! The sizes of `framed_panel` in `kerf-app`'s test kinds:
//!
//! - Two stiles, 2 1/2 x 3/4 in and 30 in tall, standing from x = 0 and
//!   from x = 12 1/2 in, y from 0 to 3/4 in.
//! - Two rails of the same stock, 10 in long, on edge along X between the
//!   stiles, from z = 0 and from z = 27 1/2 in.
//! - The panel, of stock 12 in wide and 1/4 in thick, drawn 10 in wide and
//!   25 in tall, the size of the opening, its grain upright, from y = 1/4
//!   in: x from 2 1/2 to 12 1/2 in, z from 2 1/2 to 27 1/2 in.
//!
//! Four grooves, each joining the panel to one member, nothing set. The
//! corners of the frame are not joined here.
//!
//! # By hand
//!
//! Every groove is cut in an edge 3/4 in thick, so it is half that deep,
//! 3/8 in.
//!
//! - The panel's long edges are solid wood moving across the grain: the
//!   room at each is 1/8 in for each foot of its 10 in width, 0.83 of
//!   1/8 in, rounded up to 1/16 in and never less than 1/8 in: 1/8 in. So
//!   it grows 3/8 - 1/8 = 1/4 in into each stile. Its ends are end grain,
//!   left no room: it grows the whole 3/8 in into each rail.
//! - So its blank is 10 + 2 x 1/4 = 10 1/2 in wide and 25 + 2 x 3/8 =
//!   25 3/4 in long, and 1/4 in thick: 67.59375 in3. Its finished solid is
//!   that one block, corners and all: in the world x from 2 1/4 to
//!   12 3/4 in, z from 2 1/8 to 27 7/8 in.
//! - Each stile's groove runs past the panel as drawn by its own depth at
//!   each end, as the groove's default stop has it: the panel stops 2 1/2
//!   in short of each end of the stile, so each stop is 2 1/2 - 3/8 =
//!   2 1/8 in, and the groove runs from z = 2 1/8 in to 27 7/8 in, 25 3/4
//!   in, 3/8 in deep and 1/4 in wide: the stile loses 3/8 x 1/4 x 25 3/4 =
//!   2.4140625 in3.
//! - Each rail is as long as the panel is wide, so its groove runs out
//!   through both its ends: 3/8 x 1/4 x 10 = 0.9375 in3.
//! - The panel's corner, x from 2 1/4 to 2 1/2 in and z from 2 1/8 to
//!   2 1/2 in at the left stile and the bottom rail, lies in the stile's
//!   groove (x from 2 1/8 to 2 1/2 in, z from 2 1/8 to 27 7/8 in) and
//!   beside the rail's end (x = 2 1/2 in), where the rail hides it.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Document, Face, JointId, PartId, Point3};
use kerf_geom::{Extent, Solid, Stance, box_volume, part_blank};
use kerf_joints::made_up::{self, STANDING, inches_64, lying, part, part_at, plus, put_at, stock};
use kerf_joints::{Groove, JointState, Registry, clashes, derive, detect, new_joint};

const PANEL: PartId = PartId::new(1);
const LEFT_STILE: PartId = PartId::new(2);
const RIGHT_STILE: PartId = PartId::new(3);
const BOTTOM_RAIL: PartId = PartId::new(4);
const TOP_RAIL: PartId = PartId::new(5);
const CUBIC_INCH: i128 = 25_400_000 * 25_400_000 * 25_400_000;
const REACH: i64 = 396_875;

fn door() -> Document {
    let frame = stock("stile", inches_64(160), inches_64(48));
    let board = stock("panel", inches_64(768), inches_64(16));
    let at = |x, y, z| Point3::new(inches_64(x), inches_64(y), inches_64(z));
    let mut panel = part(
        1,
        "Panel",
        &board,
        inches_64(1600),
        STANDING,
        Point3::default(),
    );
    panel.width = kerf_core::Sizing::Own(inches_64(640));
    let on_edge = lying(plus(Axis::Z), plus(Axis::X)).unwrap();
    let parts = vec![
        put_at(panel, &board, at(160, 16, 160)),
        part_at(
            2,
            "Left stile",
            &frame,
            inches_64(1920),
            STANDING,
            at(0, 0, 0),
        ),
        part_at(
            3,
            "Right stile",
            &frame,
            inches_64(1920),
            STANDING,
            at(800, 0, 0),
        ),
        part_at(
            4,
            "Bottom rail",
            &frame,
            inches_64(640),
            on_edge,
            at(160, 0, 0),
        ),
        part_at(
            5,
            "Top rail",
            &frame,
            inches_64(640),
            on_edge,
            at(160, 0, 1760),
        ),
    ];
    let loose = made_up::document(vec![frame, board], parts, Vec::new()).unwrap();
    let mut contents = loose.contents().clone();
    for (number, member) in [LEFT_STILE, RIGHT_STILE, BOTTOM_RAIL, TOP_RAIL]
        .into_iter()
        .enumerate()
    {
        let meeting = detect(&loose, PANEL, member).unwrap();
        let mut joint = new_joint(&loose, &Groove, meeting);
        joint.id = JointId::new(u64::try_from(number).unwrap() + 1);
        contents.joints.push(joint);
    }
    Document::new(contents).unwrap()
}

fn cuboid(min: [i64; 3], max: [i64; 3]) -> Solid {
    kerf_geom::Cuboid::new(
        Point3::from_nm(min[0], min[1], min[2]),
        Point3::from_nm(max[0], max[1], max[2]),
    )
    .unwrap()
    .into()
}

/// The blank's volume less the finished part's, exactly.
fn removed(derived: &kerf_joints::Derived, part: PartId) -> i128 {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    box_volume(&blank).unwrap() - box_volume(&shaped.solid).unwrap()
}

/// `solid`, of the part `id`, as a box in the world.
fn in_world(document: &Document, id: PartId, solid: &Solid) -> Extent {
    let stance = Stance::of(&document.part(id).unwrap().placement).unwrap();
    stance.extent(solid.bounds().unwrap()).unwrap()
}

fn inches(sixty_fourths: [i64; 3]) -> Point3 {
    Point3::new(
        inches_64(sixty_fourths[0]),
        inches_64(sixty_fourths[1]),
        inches_64(sixty_fourths[2]),
    )
}

#[test]
fn a_doors_panel_goes_into_its_frame() {
    let document = door();
    let derived = derive(&document, &Registry::builtin());
    for joint in document.joints() {
        let worked = &derived.joints[&joint.id];
        assert_eq!(worked.state, JointState::Fits, "{:?}", joint.id);
        assert!(worked.findings.is_empty(), "{:?}", worked.findings);
    }

    // The panel: one block, as the cut list gives it.
    let panel = &derived.parts[&PANEL];
    assert_eq!(panel.blank.width, inches_64(672));
    assert_eq!(panel.blank.length, inches_64(1648));
    assert_eq!(panel.blank.thickness, inches_64(16));
    assert_eq!(
        panel.growth,
        [
            (Face::Right, inches_64(16)),
            (Face::Left, inches_64(16)),
            (Face::Top, inches_64(24)),
            (Face::Bottom, inches_64(24)),
        ]
    );
    assert_eq!(
        box_volume(&panel.solid).unwrap() * 100_000,
        6_759_375 * CUBIC_INCH
    );
    assert_eq!(removed(&derived, PANEL), 0);
    assert_eq!(
        in_world(&document, PANEL, &panel.solid),
        Extent {
            min: inches([144, 16, 136]),
            max: inches([816, 32, 1784]),
        }
    );
    // Ripped from its 12 in stock to the 10 1/2 in of its blank: true.
    assert_eq!(
        panel.notes,
        [kerf_core::SizeNote::Ripped {
            from: inches_64(768),
            to: inches_64(672)
        }]
    );

    // Each stile's groove runs past the panel as drawn by its depth.
    for stile in [LEFT_STILE, RIGHT_STILE] {
        let joint = document
            .joints()
            .iter()
            .find(|joint| joint.meeting.parts() == [PANEL, stile])
            .unwrap();
        let values = derived.joints[&joint.id].values.as_ref().unwrap();
        assert_eq!(values.length("stop-low"), Some(inches_64(136)));
        assert_eq!(values.length("stop-high"), Some(inches_64(136)));
        assert_eq!(
            removed(&derived, stile) * 10_000_000,
            24_140_625 * CUBIC_INCH
        );
    }
    let groove = &derived.parts[&LEFT_STILE].features[0].piece.solid;
    // In the stile's own frame: x from 1 1/4 - 3/8 = 7/8 in (22,225,000)
    // out past its right edge at 1 1/4 in, y from -1/8 to 1/8 in, z from
    // 2 1/8 in (53,975,000) to 27 7/8 in (708,025,000).
    assert_eq!(
        *groove,
        cuboid(
            [22_225_000, -3_175_000, 53_975_000],
            [31_750_000 + REACH, 3_175_000, 708_025_000]
        )
    );
    for rail in [BOTTOM_RAIL, TOP_RAIL] {
        assert_eq!(removed(&derived, rail) * 10_000, 9_375 * CUBIC_INCH);
    }

    // The panel's corner at the left stile and the bottom rail lies in the
    // stile's groove.
    let corner = panel
        .features
        .iter()
        .map(|feature| in_world(&document, PANEL, &feature.piece.solid))
        .find(|extent| extent.min == inches([144, 16, 136]))
        .unwrap();
    assert_eq!(corner.max, inches([160, 32, 160]));
    let groove = in_world(&document, LEFT_STILE, groove);
    for axis in Axis::ALL {
        assert!(groove.min.along(axis) <= corner.min.along(axis));
        assert!(corner.max.along(axis) <= groove.max.along(axis));
    }

    // No two parts share any wood.
    let found = clashes(&document, &derived);
    assert!(found.found.is_empty(), "{:?}", found.found);
    assert!(found.unmeasured.is_empty(), "{:?}", found.unmeasured);
    assert_eq!(found.left_out, 0);
}
