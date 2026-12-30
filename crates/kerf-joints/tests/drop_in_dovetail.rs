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
//! X, its Y the world's -Y; its end on the girder is its bottom end. The
//! joist's width, in the rules below, is its 2 in across the dovetail; its
//! depth the 5 in up Z; the girder's thickness the 4 in the dovetail runs
//! into.
//!
//! # The rules with nothing set
//!
//! - The neck: half the joist's width, rounded up to 1/16 in.
//! - The length: the lesser of half the girder's thickness and the
//!   joist's width, rounded down to 1/16 in.
//! - The depth: half the joist's depth, to the nearest 1/16 in, where the
//!   girder reaches past the joist's other face to seat it; three quarters
//!   of it, rounded up, where it does not.
//! - The housing: 1/2 in, no more than a quarter of the girder's
//!   thickness rounded down to 1/16 in; nothing where the dovetail is the
//!   joist's whole depth.
//!
//! # The picture
//!
//! The made-up wood is a hardwood: a slope of 1 in 8. The depth is half
//! the joist's 5 in, 2 1/2 in; the length the lesser of half the girder's
//! 4 in and the joist's 2 in, 2 in; the neck half the joist's 2 in, 1 in.
//! Over 2 in the slope adds 2/8 = 1/4 in each side, so the wide end is 1 +
//! 1/2 = 1 1/2 in, three quarters of the joist. The housing is 1/2 in, no
//! more than a quarter of 4 in. Seen from above the dovetail is a
//! trapezoid of (1 + 1 1/2) / 2 x 2 = 2 1/2 in2, 2 1/2 in deep: 6 1/4 in3.
//! The girder loses the joist's section 1/2 in deep, 2 x 5 x 1/2 = 5 in3,
//! and the dovetail beyond: 11 1/4 in3. The joist grows 1/2 + 2 = 2 1/2 in
//! past its end, a box 2 1/2 x 2 x 5 = 25 in3, keeps the housed end and
//! the dovetail, so it loses 25 - 5 - 6 1/4 = 13 3/4 in3 of its blank. It
//! lifts out up, its own +X, the whole 5 in it meets the girder over, so
//! that its end leaves the housing.
//!
//! # With no housing
//!
//! The joist grows 2 in and keeps only the dovetail: it loses 2 x 2 x 5 -
//! 6 1/4 = 13 3/4 in3, and the girder 6 1/4 in3. It lifts out 2 1/2 in. It
//! hangs on the dovetail, its end cut away for 5 - 2 1/2 = 2 1/2 in of its
//! 5 in depth, more than a quarter: a warning.
//!
//! # A joist as deep as the girder, turned over
//!
//! A joist 6 in deep is level with the girder on both faces, so nothing
//! of the girder lies past its other face to seat it: the depth is three
//! quarters of 6 in, 4 1/2 in. The housing is 1/2 in and runs out through
//! both faces. Turned over, the dovetail drops in from the bottom; the
//! girder loses the dovetail, 2 1/2 x 4 1/2 = 11 1/4 in3, and the housing,
//! 2 x 6 x 1/2 = 6 in3: 17 1/4 in3. It comes away down, its own -X, the
//! whole 6 in.
//!
//! # The dovetail through the girder
//!
//! The same joist with the dovetail set to its whole 6 in: nothing is
//! below it, so nothing is housed. The socket runs from the girder's top
//! to its bottom, 2 1/2 x 6 = 15 in3. The joist grows 2 in, 2 x 2 x 6 =
//! 24 in3, and keeps the dovetail: it loses 9 in3. It lifts out 6 in, and
//! it would come out downwards too: nothing below holds it.
//!
//! # A rail lying flat into the top edge of an apron
//!
//! An apron 1 in thick and 4 in deep on edge along Y; a rail 2 in wide
//! and 3/4 in thick lying flat along X from the apron's right face, its
//! top level with the apron's, the dovetail its whole 3/4 in. The neck is
//! half the rail's 2 in, 1 in; the length the lesser of half the apron's 1
//! in and the rail's 2 in, 1/2 in; over 1/2 in the slope adds 1/16 in each
//! side, so the wide end is 1 1/8 in. Nothing is housed. The apron loses
//! (1 + 1 1/8) / 2 x 1/2 x 3/4 = 17/32 x 3/4 = 51/128 in3; the rail grows
//! 1/2 in, 2 x 1/2 x 3/4 = 3/4 in3 = 96/128, and loses 96/128 - 51/128 =
//! 45/128 in3. It lifts out 3/4 in.
//!
//! # A joist at the girder's end
//!
//! The picture's joist with its side flush with the girder's end: the
//! socket's wide end, 1 1/2 in, centred on the joist's 2 in, leaves 1/4 in
//! of girder past it, less than the dovetail's 2 in length.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Document, Face, Length, PartId, Point3, Setting, SpeciesKind, Value};
use kerf_geom::{Solid, Volume, measure, part_blank};
use kerf_joints::made_up::{inches_64, joined, lying, part_at, plus, stock};
use kerf_joints::{Derived, DropInDovetail, JointKind, JointState, Level, Registry, Step, derive};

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

/// What the joint of `document` says, by level, as the user reads it.
fn said(document: &Document, level: Level) -> Vec<String> {
    let derived = derive(document, &Registry::builtin());
    derived.joints[&document.joints()[0].id]
        .findings
        .iter()
        .filter(|finding| finding.level == level)
        .map(|finding| finding.says.show(document))
        .collect()
}

#[test]
fn a_joist_drops_into_a_girder_level_on_top() {
    let document = case("a 2x5 joist into a 4x6 girder, level on top");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("depth"), Some(inches_64(160)));
    assert_eq!(values.length("length"), Some(inches_64(128)));
    assert_eq!(values.length("neck"), Some(inches_64(64)));
    assert_eq!(values.slope("slope"), Some((1, 8)));
    assert_eq!(values.length("housing"), Some(inches_64(32)));
    assert!(!values.get("other-face").unwrap().applies);
    assert_eq!(
        derived.parts[&JOIST].growth,
        [(Face::Bottom, inches_64(160))]
    );
    loses(&derived, GIRDER, 11.25);
    loses(&derived, JOIST, 13.75);
    assert_eq!(
        joint.result.as_ref().unwrap().steps,
        [Step {
            moves: 0,
            along: Face::Right.outward(),
            travel: inches_64(320),
        }]
    );
}

#[test]
fn with_no_housing_the_joist_hangs_on_its_dovetail() {
    let document = case("no housing: the joist hung on its dovetail");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    assert_eq!(
        derived.parts[&JOIST].growth,
        [(Face::Bottom, inches_64(128))]
    );
    loses(&derived, GIRDER, 6.25);
    loses(&derived, JOIST, 13.75);
    assert_eq!(
        joint.result.as_ref().unwrap().steps[0].travel,
        inches_64(160)
    );
    assert_eq!(
        said(&document, Level::Warning),
        [
            "With no housing, Joist hangs on its dovetail alone: its end is cut away for 2 1/2\" \
             of its 5\" depth where it bears, more than the quarter of its depth that the \
             residential code (IRC R502.8.1) allows in a notch at the end of a sawn joist. \
             House its end in Girder to give it a seat, or cut the dovetail deeper."
        ]
    );
}

#[test]
fn a_joist_level_both_ways_can_be_turned_over() {
    let document = case("the same, dropped in from the other face");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert!(values.get("other-face").unwrap().applies);
    assert_eq!(values.length("depth"), Some(inches_64(288)));
    assert_eq!(values.length("housing"), Some(inches_64(32)));
    loses(&derived, GIRDER, 17.25);
    assert_eq!(
        joint.result.as_ref().unwrap().steps,
        [Step {
            moves: 0,
            along: Face::Left.outward(),
            travel: inches_64(384),
        }]
    );
}

#[test]
fn a_dovetail_the_joists_whole_depth_runs_through_the_girder() {
    let document = case("a dovetail the joist's whole depth, through the girder");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("housing"), Some(Length::ZERO));
    loses(&derived, GIRDER, 15.0);
    loses(&derived, JOIST, 9.0);
    assert_eq!(
        joint.result.as_ref().unwrap().steps[0].travel,
        inches_64(384)
    );
}

#[test]
fn a_rail_lying_flat_drops_its_whole_thickness_into_an_apron() {
    let document = case("a rail lying flat, dovetailed its whole thickness into an apron");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("neck"), Some(inches_64(64)));
    assert_eq!(values.length("length"), Some(inches_64(32)));
    assert_eq!(values.length("housing"), Some(Length::ZERO));
    loses(&derived, GIRDER, 51.0 / 128.0);
    loses(&derived, JOIST, 45.0 / 128.0);
    assert_eq!(
        joint.result.as_ref().unwrap().steps[0].travel,
        inches_64(48)
    );
}

#[test]
fn a_socket_near_the_girders_end_is_warned_of() {
    let document = case("a joist flush with the end of the girder");
    assert_eq!(
        said(&document, Level::Warning),
        [
            "The socket's wide end is only 1/4\" from the end of Girder, less than the \
             dovetail's 2\" length: the short grain there can split out. Move Joist further \
             from the end of Girder, or make the dovetail shorter or narrower."
        ]
    );
}

#[test]
fn a_narrow_neck_is_warned_of() {
    // A neck of 3/4 in on the picture's 2 in joist: less than its half, 1 in.
    let mut document = case("a 2x5 joist into a 4x6 girder, level on top");
    let mut contents = document.contents().clone();
    contents.joints[0].settings = vec![Setting::new("neck", Value::Length(inches_64(48)))];
    document = Document::new(contents).unwrap();
    assert_eq!(
        said(&document, Level::Warning),
        [
            "The dovetail's neck is 3/4\", less than half the width of Joist, 1\": it can \
             break off there. Make the neck wider, and if that leaves no shoulder at the \
             dovetail's end, the dovetail shorter or its slope gentler."
        ]
    );
}

/// A joist `widths[0]` across and `depths[0]` deep, on edge along the
/// world's +X, its end on the right face of a girder `widths[1]` thick and
/// `depths[1]` deep lying on edge along +Y, 48 in long, the joist in the
/// middle of it and level with it on top; in `wood`.
fn ordinary(widths: [i64; 2], depths: [i64; 2], wood: SpeciesKind) -> Document {
    let joist = stock("joist", inches_64(depths[0]), inches_64(widths[0]));
    let girder = stock("girder", inches_64(depths[1]), inches_64(widths[1]));
    let along_x = lying(plus(Axis::Z), plus(Axis::X)).unwrap();
    let along_y = lying(plus(Axis::Z), plus(Axis::Y)).unwrap();
    let parts = vec![
        part_at(
            1,
            "Joist",
            &joist,
            inches_64(24 * 64),
            along_x,
            Point3::new(
                inches_64(widths[1]),
                inches_64(24 * 64 - widths[0] / 2),
                inches_64(depths[1] - depths[0]),
            ),
        ),
        part_at(
            2,
            "Girder",
            &girder,
            inches_64(48 * 64),
            along_y,
            Point3::default(),
        ),
    ];
    let document = joined(&DropInDovetail, vec![joist, girder], parts, Vec::new()).unwrap();
    let mut contents = document.contents().clone();
    contents.species[0].kind = wood;
    Document::new(contents).unwrap()
}

/// With nothing set, a drop-in dovetail at ordinary sizes fits, says
/// nothing, and keeps a neck of at least half the joist's width: joists
/// 3/4, 1 1/2, 2, 3 1/2, 4 and 6 in wide into girders 1 3/4, 3 1/2, 5 1/2,
/// 6 and 8 in thick, each 4, 6, 8, 10 or 12 in deep, every pair in which
/// the joist is no deeper than the girder, in a softwood and a hardwood.
#[test]
fn the_defaults_hold_at_ordinary_sizes() {
    let joists = [48, 96, 128, 224, 256, 384];
    let girders = [112, 224, 352, 384, 512];
    let depths = [256, 384, 512, 640, 768];
    let mut failures = Vec::new();
    let mut count = 0;
    for wood in [SpeciesKind::Softwood, SpeciesKind::Hardwood] {
        for joist in joists {
            for girder in girders {
                for joist_deep in depths {
                    for girder_deep in depths.into_iter().filter(|deep| *deep >= joist_deep) {
                        let document = ordinary([joist, girder], [joist_deep, girder_deep], wood);
                        let derived = derive(&document, &Registry::builtin());
                        let worked = &derived.joints[&document.joints()[0].id];
                        count += 1;
                        let at = format!(
                            "{joist}/64 x {joist_deep}/64 into {girder}/64 x {girder_deep}/64, \
                             {wood:?}"
                        );
                        if worked.state != JointState::Fits {
                            failures.push(format!("{at}: {:?}", worked.state));
                            continue;
                        }
                        let said: Vec<String> = worked
                            .findings
                            .iter()
                            .filter(|finding| finding.level != Level::Note)
                            .map(|finding| finding.says.show(&document))
                            .collect();
                        if !said.is_empty() {
                            failures.push(format!("{at}: {said:?}"));
                        }
                        let neck = worked.values.as_ref().unwrap().length("neck").unwrap();
                        if 2 * neck.nm() < inches_64(joist).nm() {
                            failures.push(format!("{at}: a neck of {neck:?}"));
                        }
                    }
                }
            }
        }
    }
    // 6 joists x 5 girders x 15 pairs of depths x 2 woods.
    assert_eq!(count, 900);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The picture is the first case turned as a whole: the girder standing,
/// the face the dovetail drops from looking along the world's +Y. Every
/// figure in the joist's and the girder's own frames is the first case's.
#[test]
fn the_picture_is_the_first_case_turned() {
    let picture = DropInDovetail.cases().remove(0).document;
    let derived = derive(&picture, &Registry::builtin());
    let joint = &derived.joints[&picture.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    assert_eq!(
        derived.parts[&JOIST].growth,
        [(Face::Bottom, inches_64(160))]
    );
    loses(&derived, GIRDER, 11.25);
    loses(&derived, JOIST, 13.75);
    let step = joint.result.as_ref().unwrap().steps[0];
    assert_eq!(step.along, Face::Right.outward());
    assert_eq!(step.travel, inches_64(320));
    // The joist's own +X is the world's +Y.
    let joist = picture.part(JOIST).unwrap();
    assert_eq!(
        kerf_geom::Stance::of(&joist.placement)
            .unwrap()
            .direction(step.along),
        kerf_core::Direction::plus(Axis::Y)
    );
}
