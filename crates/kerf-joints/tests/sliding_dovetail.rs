// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sliding dovetail, worked by hand.
//!
//! 1/64 in is 396,875 nm; 1/32 in 793,750; 3/16 in 4,762,500; 1/4 in
//! 6,350,000; 3/8 in 9,525,000; 11 1/4 in 285,750,000. One cubic inch is
//! 16,387.064 mm3.
//!
//! The kind's first case is the dado's shelf and side (`tests/stopped.rs`
//! has the frames): a side 11 1/4 by 3/4 in, 12 in tall, and a shelf of
//! the same stock, 8 in long, on its front face, level with both its
//! edges. The shelf's own frame has x along the world's X (-5 5/8 to
//! 5 5/8 in), y across its thickness (-3/8 to 3/8 in, the world's Z) and z
//! along its length from its end on the side (the world's Y): the tail
//! grows at its bottom face, along its own -z.
//!
//! The depth is a third of the side's 3/4 in, 1/4 in. The neck is half the
//! shelf's 3/4 in, 3/8 in, centred: from y = -3/16 to 3/16 in. The slope is
//! the 14 degree bit's, 1 in 4, whatever the wood, and each side flares 1/4
//! / 4 = 1/16 in: at the bottom the tail runs from y = -1/4 to 1/4 in,
//! 1/2 in wide, the bit's width. Its section is (3/8 + 1/2) / 2 x 1/4 =
//! 0.109375 in2, and along the 11 1/4 in it is 1.23046875 in3.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Direction, Document, Face, Length, PartId, Point3, Square};
use kerf_geom::{Solid, Stance, Volume, measure, part_blank};
use kerf_joints::made_up::inches_64;
use kerf_joints::{Derived, JointKind, JointState, Registry, SlidingDovetail, Step, derive};

const SHELF: PartId = PartId::new(1);
const SIDE: PartId = PartId::new(2);
const CUBIC_INCH_MM3: f64 = 16_387.064; // not a length: a volume in mm3

fn case(name: &str) -> Document {
    SlidingDovetail
        .cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("no case \"{name}\""))
        .document
}

fn worked(document: &Document) -> Derived {
    let derived = derive(document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    derived
}

fn volume(solid: &Solid) -> Volume {
    measure(solid).unwrap().volume
}

/// The blank (grown at its faces) less the finished part, on the meshes.
fn removed(derived: &Derived, part: PartId) -> Volume {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    volume(&blank).less(volume(&shaped.solid))
}

type CubicInches = f64; // not a length: a volume

fn in3(cubic_inches: CubicInches) -> Volume {
    Volume::from_mm3(cubic_inches * CUBIC_INCH_MM3)
}

fn in_world(document: &Document, derived: &Derived, part: PartId) -> Solid {
    Stance::of(&document.part(part).unwrap().placement)
        .unwrap()
        .solid(&derived.parts[&part].solid)
        .unwrap()
}

/// The side loses the tail's own shape, 1.23046875 in3, because the
/// trench's mouth is exactly the neck at the side's face. The shelf grows
/// 1/4 in and keeps only the tail of what it grew: 3/4 x 1/4 x 11 1/4 =
/// 2.109375 in3 less the tail is 0.87890625 in3 taken from its blank.
/// It slides out towards the side's left face, the end the low stop is
/// at, until its far end, at the side's right face, has left the side:
/// 11 1/4 in.
#[test]
fn a_shelf_slides_into_a_dovetailed_trench_a_third_deep() {
    let document = case("a shelf slid into a side");
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("depth"), Some(inches_64(16)));
    assert_eq!(values.length("neck"), Some(inches_64(24)));
    assert_eq!(values.slope("slope"), Some((1, 4)));
    assert_eq!(values.length("stop-low"), Some(Length::ZERO));
    assert_eq!(values.length("stop-high"), Some(Length::ZERO));

    assert_eq!(
        derived.parts[&SHELF].growth,
        [(Face::Bottom, inches_64(16))]
    );
    assert!(removed(&derived, SIDE).equals(in3(1.230_468_75)));
    assert!(removed(&derived, SHELF).equals(in3(0.878_906_25)));
    let result = joint.result.as_ref().unwrap();
    assert!(result.voids.is_empty());
    assert_eq!(
        result.steps,
        [Step {
            moves: 0,
            along: Face::Left.outward(),
            travel: Length::from_nm(285_750_000),
        }]
    );
}

/// What holds it: moved 1/64 in out of the trench, or across it either
/// way, the shelf runs into the side; moved along the trench, it does
/// not.
#[test]
fn it_is_held_every_way_but_along_the_trench() {
    let document = case("a shelf slid into a side");
    let derived = worked(&document);
    let shelf = in_world(&document, &derived, SHELF);
    let side = in_world(&document, &derived, SIDE);
    let moved = |way: Direction| {
        let by = 396_875;
        let offset = Point3::default().with(
            way.axis,
            Length::from_nm(if way.positive { by } else { -by }),
        );
        let shifted = shelf.moved(Square::IDENTITY, offset).unwrap();
        volume(&Solid::Intersection(vec![shifted, side.clone()]))
    };
    use kerf_core::Axis;
    // Out of the trench is the world's +Y; across it the world's Z.
    for way in [
        Direction::plus(Axis::Y),
        Direction::plus(Axis::Z),
        Direction::minus(Axis::Z),
    ] {
        assert!(!moved(way).is_nothing(), "free along {way:?}");
    }
    for way in [Direction::plus(Axis::X), Direction::minus(Axis::X)] {
        assert!(moved(way).is_nothing(), "held along {way:?}");
    }
}

/// A shelf set back 1 in from the side's right face: the trench stops
/// with it, and it slides in from the left. Its section is the same, so
/// the side loses 10 1/4 in of it, 0.109375 x 10.25 = 1.12109375 in3,
/// and it slides out 10 1/4 in.
#[test]
fn a_set_back_shelf_slides_in_from_the_open_end() {
    let document = case("a shelf set back 1 in, the trench stopped at the front");
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(
        joint.values.as_ref().unwrap().length("stop-high"),
        Some(inches_64(64))
    );
    assert!(removed(&derived, SIDE).equals(in3(1.121_093_75)));
    let result = joint.result.as_ref().unwrap();
    assert_eq!(result.steps[0].along, Face::Left.outward());
    assert_eq!(result.steps[0].travel, inches_64(656));
}

/// The flush shelf with a stop of 1 in at the front: the trench runs 10
/// 1/4 in, and the shelf's tail stops with it, so the shelf loses the
/// tail's last inch too: 0.87890625 + 0.109375 = 0.98828125 in3.
#[test]
fn a_flush_shelf_with_a_stop_loses_the_end_of_its_tail() {
    let document = case("a flush shelf, the trench stopped 1 in short at the front");
    let derived = worked(&document);
    assert!(removed(&derived, SIDE).equals(in3(1.121_093_75)));
    assert!(removed(&derived, SHELF).equals(in3(0.988_281_25)));
}

/// The depth is held to the usual bit's 1/2 in: heavy stock 1 3/4 in
/// thick would take 7/12 in, rounded down 9/16 in, and gets 1/2 in.
#[test]
fn the_depth_is_held_to_the_bit() {
    let document = case("heavy stock, the depth held to 1/2 in");
    let derived = worked(&document);
    let values = derived.joints[&document.joints()[0].id]
        .values
        .clone()
        .unwrap();
    assert_eq!(values.length("depth"), Some(inches_64(32)));
    assert_eq!(values.length("neck"), Some(inches_64(56)));
}

/// Nothing is said about wood moving, though the shelf crosses the side's
/// grain: the joint is glued at the front or not at all.
#[test]
fn nothing_is_said_about_the_grain() {
    for case in SlidingDovetail.cases() {
        let derived = derive(&case.document, &Registry::builtin());
        let joint = &derived.joints[&case.document.joints()[0].id];
        for finding in &joint.findings {
            let said = finding.says.show(&case.document);
            assert!(!said.contains("across the grain"), "{}: {said}", case.name);
        }
    }
}
