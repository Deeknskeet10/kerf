// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The drop-in dovetail, worked by hand.
//!
//! 1/64 in is 396,875 nm. One cubic inch is 25,400,000^3 nm3, 16,387.064
//! mm3.
//!
//! # Frames
//!
//! The girder lies on edge along the world's +Y from the origin, 4 in
//! thick along X and 6 in deep up Z. The joist, 2 in thick and 5 in deep,
//! lies on edge along +X from the girder's right face, x = 4 in, centred
//! along the girder, its top level with the girder's, 6 in up, so it runs
//! from z = 1 to 6 in. Its own X is the world's Z (up), its Z the world's
//! X, its Y the world's -Y; its end on the girder is its bottom end.
//!
//! # The picture
//!
//! The made-up wood is a hardwood: a slope of 1 in 8. The depth is half
//! the joist's 5 in, 2 1/2 in; the length half the girder's 4 in, 2 in;
//! the width at the end three quarters of the joist's 2 in, 1 1/2 in. Over
//! 2 in the slope takes 2/8 = 1/4 in off each side, so the neck is 1 1/2 -
//! 1/2 = 1 in. Seen from above the dovetail is a trapezoid of (1 1/2 + 1) /
//! 2 x 2 = 2 1/2 in2, 2 1/2 in deep: 6 1/4 in3. The girder loses that.
//! The joist grows 2 in past its end, a box 2 x 2 x 5 = 20 in3, and keeps
//! only the dovetail, so it loses 20 - 6 1/4 = 13 3/4 in3 of its blank. It
//! lifts out up, its own +X, 2 1/2 in.
//!
//! # Housed 1/2 in
//!
//! The joist grows 1/2 + 2 = 2 1/2 in, and the girder loses its section 1/2
//! in deep, 2 x 5 x 1/2 = 5 in3, and the dovetail beyond, 6 1/4 in3: 11
//! 1/4 in3. The joist loses 2 1/2 x 2 x 5 - 5 - 6 1/4 = 13 3/4 in3. It
//! lifts out the whole 5 in it meets the girder over.
//!
//! # Turned over
//!
//! A joist 6 in deep is level with the girder on both faces; turned over,
//! the dovetail drops in from the bottom, half of 6 in deep: 2 1/2 x 3 =
//! 7 1/2 in3. It comes away down, its own -X, 3 in.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, Face, Length, PartId};
use kerf_geom::{Solid, Volume, measure, part_blank};
use kerf_joints::made_up::inches_64;
use kerf_joints::{Derived, DropInDovetail, JointKind, JointState, Registry, Step, derive};

const JOIST: PartId = PartId::new(1);
const GIRDER: PartId = PartId::new(2);
const CUBIC_INCH_MM3: f64 = 16_387.064; // not a length: a volume

fn case(name: &str) -> Document {
    DropInDovetail
        .cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap()
        .document
}

fn loses(
    derived: &Derived,
    part: PartId,
    cubic_inches: f64, // not a length: a volume
) {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    let found = measure(&blank)
        .unwrap()
        .volume
        .less(measure(&shaped.solid).unwrap().volume);
    assert!(
        found.equals(Volume::from_mm3(cubic_inches * CUBIC_INCH_MM3)),
        "{part} loses {found:?}, not {cubic_inches} in3"
    );
}

#[test]
fn a_joist_drops_into_a_girder_level_on_top() {
    let document = case("a 2x5 joist into a 4x6 girder, level on top");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    assert!(joint.findings.is_empty());
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("depth"), Some(inches_64(160)));
    assert_eq!(values.length("length"), Some(inches_64(128)));
    assert_eq!(values.length("wide-end"), Some(inches_64(96)));
    assert_eq!(values.slope("slope"), Some((1, 8)));
    assert_eq!(values.length("housing"), Some(Length::ZERO));
    assert!(!values.get("other-face").unwrap().applies);
    assert_eq!(
        derived.parts[&JOIST].growth,
        [(Face::Bottom, inches_64(128))]
    );
    loses(&derived, GIRDER, 6.25);
    loses(&derived, JOIST, 13.75);
    assert_eq!(
        joint.result.as_ref().unwrap().steps,
        [Step {
            moves: 0,
            along: Face::Right.outward(),
            travel: inches_64(160),
        }]
    );
}

#[test]
fn a_housed_dovetail_lets_the_whole_end_in_first() {
    let document = case("housed 1/2 in as well");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    assert_eq!(
        derived.parts[&JOIST].growth,
        [(Face::Bottom, inches_64(160))]
    );
    loses(&derived, GIRDER, 11.25);
    loses(&derived, JOIST, 13.75);
    assert_eq!(
        joint.result.as_ref().unwrap().steps[0].travel,
        inches_64(320)
    );
}

#[test]
fn a_joist_level_both_ways_can_be_turned_over() {
    let document = case("the same, dropped in from the other face");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert!(values.get("other-face").unwrap().applies);
    assert_eq!(values.length("depth"), Some(inches_64(192)));
    loses(&derived, GIRDER, 7.5);
    assert_eq!(
        joint.result.as_ref().unwrap().steps,
        [Step {
            moves: 0,
            along: Face::Left.outward(),
            travel: inches_64(192),
        }]
    );
}
