// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The half lap, worked by hand: a corner lap, a cross lap and a splice
//! lap, all of one made-up stock 3 in wide and 3/4 in thick.
//!
//! 1/64 in is 396,875 nm; 3/8 in is 9,525,000, 3/4 in 19,050,000, 1 1/2
//! in 38,100,000 and 3 in 76,200,000. One cubic inch is 25,400,000^3
//! nm3, 16,387.064 mm3.
//!
//! # Frames
//!
//! A part lying along the world's +X with its width along +Y has its own
//! X along the world's +Y, its Z along +X and so its Y along Z x X = +Z.
//! One lying along +Y with its width along +X has its X along +X, its Z
//! along +Y and its Y along Y x X = -Z. Its width runs from -1 1/2 in to
//! 1 1/2 in and its thickness from -3/8 in to 3/8 in in its own frame
//! (`docs/adr/0001-frames-and-the-grid.md`).
//!
//! # The corner lap
//!
//! The stile lies along +Y, its box from the world's origin: x 0 to 3 in,
//! y 0 to 24 in, z 0 to 3/4 in. Its frame's origin is at (1 1/2 in, 0,
//! 3/8 in). The rail lies along +X, 18 in long, with its bottom end on the
//! stile's right edge: x 3 to 21 in, y 21 to 24 in (its far side level
//! with the stile's top end), z 0 to 3/4 in. Its frame's origin is at
//! (3 in, 22 1/2 in, 3/8 in).
//!
//! In the rail's frame its end at the joint looks along -Z; the stile
//! lies from z = -3 in to 0, from x = -22 1/2 in to 1 1/2 in, and from
//! y = -3/8 to 3/8 in: level with the rail on both faces, so the rail
//! keeps its +Y (its front, the world's top) by default. The two share
//! 3/4 in along Y, half of it 3/8 in, already on the 1/16 in grid.
//!
//! - The rail grows 3 in at its bottom end and keeps x -1 1/2 to 1 1/2 in,
//!   y 0 to 3/8 in, z -3 in to 0: 3 x 3/8 x 3 = 3.375 in3 of its 3 x 3/4
//!   x 3 = 6.75 in3 of growth, so 3.375 in3 of its blank is cut away.
//! - The stile loses the same box: in the world x 0 to 3 in, y 21 to 24
//!   in, z 3/8 to 3/4 in; in its own frame x -1 1/2 to 1 1/2 in, z 21 to
//!   24 in, y -3/8 in to 0, taken 1/64 in past the edges, the top end and
//!   the top face it runs out through. 3.375 in3.
//!
//! # The cross lap
//!
//! The first rail along +X, x 0 to 24 in, y 10 1/2 to 13 1/2 in; the
//! second along +Y, x 10 1/2 to 13 1/2 in, y 0 to 24 in; both z 0 to 3/4
//! in. They are level, so the first is cut from its face that looks up
//! (its front). The plane is the second's lower face, y = -3/8 in in the
//! first's frame, moved up by 3/8 in: y = 0. Each loses 3 x 3 x 3/8 =
//! 3.375 in3; in its own frame each notch is x -1 1/2 to 1 1/2 in (and
//! 1/64 in past both sides), y 0 to 3/8 in (and 1/64 in past the face),
//! z 10 1/2 to 13 1/2 in. The first part comes away down, 3/4 in.
//!
//! # The splice lap
//!
//! Two rails end to end along +X, 18 in each: x 0 to 18 in and 18 to 36
//! in. The lap is 3 in long, as the rails are wide (Kerf's own default),
//! and 3/8 in deep. The left rail grows 3 in at its top end and keeps y 0
//! to 3/8 in there; the right rail loses that box from its bottom end, in
//! its own frame z from 0 (1/64 in past its end) to 3 in. Each loses
//! 3.375 in3 of its blank.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Document, Face, Length, PartId, Point3, Setting, Stock, Value};
use kerf_geom::{Cuboid, Solid, Volume, box_volume, measure, part_blank};
use kerf_joints::made_up::{self, inches_64, lying, part_at, plus, stock};
use kerf_joints::{Deed, Derived, HalfLap, JointState, Level, Registry, Step, derive};

const ONE: PartId = PartId::new(1);
const OTHER: PartId = PartId::new(2);
const CUBIC_INCH: i128 = 25_400_000 * 25_400_000 * 25_400_000;
const R: i64 = 396_875;

fn frame_stock() -> Stock {
    stock("frame", inches_64(192), inches_64(48))
}

fn along_x() -> kerf_core::Square {
    lying(plus(Axis::Y), plus(Axis::X)).unwrap()
}

fn along_y() -> kerf_core::Square {
    lying(plus(Axis::X), plus(Axis::Y)).unwrap()
}

fn joined(parts: Vec<kerf_core::Part>, settings: Vec<Setting>) -> Document {
    made_up::joined(&HalfLap, vec![frame_stock()], parts, settings).unwrap()
}

fn corner(settings: Vec<Setting>) -> Document {
    joined(
        vec![
            part_at(
                1,
                "Rail",
                &frame_stock(),
                inches_64(1152),
                along_x(),
                Point3::new(inches_64(192), inches_64(1344), Length::ZERO),
            ),
            part_at(
                2,
                "Stile",
                &frame_stock(),
                inches_64(1536),
                along_y(),
                Point3::default(),
            ),
        ],
        settings,
    )
}

fn cross() -> Document {
    joined(
        vec![
            part_at(
                1,
                "Rail",
                &frame_stock(),
                inches_64(1536),
                along_x(),
                Point3::new(Length::ZERO, inches_64(672), Length::ZERO),
            ),
            part_at(
                2,
                "Stile",
                &frame_stock(),
                inches_64(1536),
                along_y(),
                Point3::new(inches_64(672), Length::ZERO, Length::ZERO),
            ),
        ],
        Vec::new(),
    )
}

fn splice() -> Document {
    joined(
        vec![
            part_at(
                1,
                "Left",
                &frame_stock(),
                inches_64(1152),
                along_x(),
                Point3::default(),
            ),
            part_at(
                2,
                "Right",
                &frame_stock(),
                inches_64(1152),
                along_x(),
                Point3::new(inches_64(1152), Length::ZERO, Length::ZERO),
            ),
        ],
        Vec::new(),
    )
}

fn cuboid(min: [i64; 3], max: [i64; 3]) -> Solid {
    Cuboid::new(
        Point3::from_nm(min[0], min[1], min[2]),
        Point3::from_nm(max[0], max[1], max[2]),
    )
    .unwrap()
    .into()
}

fn removed(derived: &Derived, part: PartId) -> i128 {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    box_volume(&blank).unwrap() - box_volume(&shaped.solid).unwrap()
}

fn removed_on_the_mesh(derived: &Derived, part: PartId) -> Volume {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    measure(&blank)
        .unwrap()
        .volume
        .less(measure(&shaped.solid).unwrap().volume)
}

/// 3.375 in3, exactly and on the mesh.
fn loses_three_and_three_eighths(derived: &Derived, part: PartId) {
    assert_eq!(removed(derived, part) * 1_000, 3_375 * CUBIC_INCH);
    assert!(removed_on_the_mesh(derived, part).equals(Volume::from_mm3(3.375 * 16_387.064)));
}

#[test]
fn a_corner_lap_halves_both_and_the_rail_grows_across_the_stile() {
    let document = corner(Vec::new());
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("depth"), Some(inches_64(24)));
    assert_eq!(values.toggle("other-face"), Some(false));
    assert!(values.get("other-face").unwrap().applies);
    assert!(!values.get("length").unwrap().applies);

    let rail = &derived.parts[&ONE];
    assert_eq!(rail.growth, [(Face::Bottom, inches_64(192))]);
    assert_eq!(rail.blank.length, inches_64(1344));
    assert_eq!(rail.features[0].deed, Deed::Kept);
    assert_eq!(rail.features[0].piece.label, "lap");
    assert_eq!(
        rail.features[0].piece.solid,
        cuboid([-38_100_000, 0, -76_200_000], [38_100_000, 9_525_000, 0])
    );
    let stile = &derived.parts[&OTHER];
    assert_eq!(stile.features[0].deed, Deed::Removed);
    assert_eq!(
        stile.features[0].piece.solid,
        cuboid(
            [-38_100_000 - R, -9_525_000 - R, 533_400_000],
            [38_100_000 + R, 0, 609_600_000 + R]
        )
    );
    loses_three_and_three_eighths(&derived, ONE);
    loses_three_and_three_eighths(&derived, OTHER);
    assert_eq!(
        joint.result.as_ref().unwrap().steps,
        [Step {
            moves: 0,
            along: Face::Front.outward(),
            travel: inches_64(24),
        }]
    );
}

/// Turned over, the rail keeps its back (the world's bottom) and the
/// stile loses its lower half: in the stile's frame, whose Y is the
/// world's -Z, y from 0 to 3/8 in and past.
#[test]
fn a_corner_lap_turned_over_keeps_the_other_face() {
    let document = corner(vec![Setting::new("other-face", Value::Toggle(true))]);
    let derived = derive(&document, &Registry::builtin());
    assert_eq!(
        derived.parts[&ONE].features[0].piece.solid,
        cuboid([-38_100_000, -9_525_000, -76_200_000], [38_100_000, 0, 0])
    );
    assert_eq!(
        derived.parts[&OTHER].features[0].piece.solid,
        cuboid(
            [-38_100_000 - R, 0, 533_400_000],
            [38_100_000 + R, 9_525_000 + R, 609_600_000 + R]
        )
    );
    assert_eq!(
        derived.joints[&document.joints()[0].id]
            .result
            .as_ref()
            .unwrap()
            .steps[0]
            .along,
        Face::Back.outward()
    );
}

#[test]
fn a_cross_lap_takes_half_from_each_and_grows_nothing() {
    let document = cross();
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    assert!(
        !joint
            .values
            .as_ref()
            .unwrap()
            .get("other-face")
            .unwrap()
            .applies
    );
    let notch = cuboid(
        [-38_100_000 - R, 0, 266_700_000],
        [38_100_000 + R, 9_525_000 + R, 342_900_000],
    );
    for part in [ONE, OTHER] {
        let shaped = &derived.parts[&part];
        assert!(shaped.growth.is_empty());
        assert_eq!(shaped.features.len(), 1);
        assert_eq!(shaped.features[0].deed, Deed::Removed);
        assert_eq!(shaped.features[0].piece.solid, notch, "{part}");
        loses_three_and_three_eighths(&derived, part);
    }
    assert_eq!(
        joint.result.as_ref().unwrap().steps,
        [Step {
            moves: 0,
            along: Face::Back.outward(),
            travel: inches_64(48),
        }]
    );
}

#[test]
fn a_splice_lap_grows_the_first_rail_along_the_second() {
    let document = splice();
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("length"), Some(inches_64(192)));
    assert_eq!(values.length("depth"), Some(inches_64(24)));
    let left = &derived.parts[&ONE];
    assert_eq!(left.growth, [(Face::Top, inches_64(192))]);
    assert_eq!(
        left.features[0].piece.solid,
        cuboid(
            [-38_100_000, 0, 457_200_000],
            [38_100_000, 9_525_000, 533_400_000]
        )
    );
    assert_eq!(
        derived.parts[&OTHER].features[0].piece.solid,
        cuboid(
            [-38_100_000 - R, 0, -R],
            [38_100_000 + R, 9_525_000 + R, 76_200_000]
        )
    );
    loses_three_and_three_eighths(&derived, ONE);
    loses_three_and_three_eighths(&derived, OTHER);
    // A splice, and only a splice, carries a note: the Wood Handbook's
    // warning that it is weak in bending. The corner lap above has none.
    assert_eq!(joint.findings.len(), 1);
    assert_eq!(joint.findings[0].level, Level::Note);
    assert_eq!(
        joint.findings[0].says.show(&document),
        "A half-lap splice is weak in bending: set it over a support, or bolt or peg it through."
    );
}

/// Half of a 13/64 in board is 6 1/2 sixty-fourths, nearer 8/64 than
/// 4/64: the default depth is 1/8 in, and the other share 5/64 in.
#[test]
fn the_half_is_rounded_to_the_nearest_sixteenth() {
    let thin = stock("thin", inches_64(131), inches_64(13));
    let document = made_up::joined(
        &HalfLap,
        vec![thin.clone()],
        vec![
            part_at(
                1,
                "Left",
                &thin,
                inches_64(800),
                along_x(),
                Point3::default(),
            ),
            part_at(
                2,
                "Right",
                &thin,
                inches_64(800),
                along_x(),
                Point3::new(inches_64(800), Length::ZERO, Length::ZERO),
            ),
        ],
        Vec::new(),
    )
    .unwrap();
    let derived = derive(&document, &Registry::builtin());
    let values = derived.joints[&document.joints()[0].id]
        .values
        .clone()
        .unwrap();
    assert_eq!(values.length("depth"), Some(inches_64(8)));
    // 131/64 in rounds down to 128/64, 2 in.
    assert_eq!(values.length("length"), Some(inches_64(128)));
}
