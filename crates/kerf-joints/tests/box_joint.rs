// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The box joint, worked by hand.
//!
//! Every case stands as `case_corner::boxed` puts it: a side standing on
//! its edge along the world's +Y, its thickness along X from the origin,
//! and a front on its edge along +X, its end on the side's inner face and
//! its back face level with the side's far end. Both stand as tall as
//! they are wide, from z = 0, so the joint runs up the world's Z and the
//! fingers are stacked up it, the first at the bottom.
//!
//! 1/64 in is 396,875 nm; 1/4 in is 6,350,000 nm, 3/4 in 19,050,000, 2 in
//! 50,800,000 and 3 3/4 in 95,250,000. Every solid is a box, so every
//! volume here is exact, in cubic nanometres, from the solid trees, with
//! no kernel.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, PartId, Setting, Value};
use kerf_geom::{Solid, box_volume, part_blank};
use kerf_joints::made_up::inches_64;
use kerf_joints::{BoxJoint, Derived, JointKind, JointState, Level, Registry, derive};

const FRONT: PartId = PartId::new(1);
const SIDE: PartId = PartId::new(2);

fn case(name: &str) -> Document {
    BoxJoint
        .cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("no case {name}"))
        .document
}

/// What a part loses from its blank, exactly: the blank's volume less the
/// finished part's.
fn removed(derived: &Derived, part: PartId) -> i128 {
    let blank: Solid = part_blank(derived.parts[&part].blank).unwrap().into();
    box_volume(&blank).unwrap() - box_volume(&derived.parts[&part].solid).unwrap()
}

/// Two boards 3/4 in thick and 3 3/4 in wide. The finger's width is the
/// thinner board's thickness, 3/4 in, and 3 3/4 / (2 x 3/4) = 2.5, so the
/// count is 2 x 2 + 1 = 5 fingers of exactly 3/4 in: the front has the
/// first, third and fifth, the side the second and fourth.
///
/// The front grows past its end by the side's 3/4 in, a slab of 3/4 x
/// 3/4 x 3 3/4 in, and keeps three fingers of 3/4 x 3/4 x 3/4 in; it
/// loses the other two from its blank: 2 x 0.421875 = 0.84375 in3, 2 x
/// 19,050,000^3 nm3. The side loses a slot for each of the front's three
/// fingers: 3 x 19,050,000^3 nm3. Nothing is said about the joint.
#[test]
fn five_fingers_of_three_quarters_in_a_box_corner() {
    let document = case("a box corner of 3/4 in boards, defaults");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    assert!(worked.findings.is_empty(), "{:?}", worked.findings);
    let finger: i128 = 19_050_000_i128.pow(3);
    assert_eq!(removed(&derived, FRONT), 2 * finger);
    assert_eq!(removed(&derived, SIDE), 3 * finger);
    assert_eq!(derived.parts[&FRONT].growth.len(), 1);
    assert_eq!(derived.parts[&FRONT].growth[0].1, inches_64(48));
    let result = worked.result.as_ref().unwrap();
    assert_eq!(result.cuts[0].grows[0].keeps.len(), 3);
    assert_eq!(result.cuts[1].removes.len(), 3);
    assert_eq!(result.steps.len(), 1);
    assert_eq!(result.steps[0].travel, inches_64(48));
}

/// The same boards with the edge fingers set on the side: the front keeps
/// the second and fourth, and loses the first, third and fifth, 3 x
/// 19,050,000^3 nm3; the side loses two slots.
#[test]
fn the_edge_fingers_on_the_side() {
    let document = case("the edge fingers on the side");
    let derived = derive(&document, &Registry::builtin());
    let finger: i128 = 19_050_000_i128.pow(3);
    assert_eq!(removed(&derived, FRONT), 3 * finger);
    assert_eq!(removed(&derived, SIDE), 2 * finger);
}

/// Boards 1/4 in thick and 2 in wide: fingers meant to be 1/4 in, and 2 /
/// (2 x 1/4) = 4, so 9 fingers. 50,800,000 nm by 9 is 5,644,444 each with
/// 4 nm left, which go one each to the pairs beside the middle finger,
/// the fourth and sixth and then the third and seventh:
///
/// 5,644,444 5,644,444 5,644,445 5,644,445 5,644,444 5,644,445 5,644,445
/// 5,644,444 5,644,444
///
/// The front keeps the first, third, fifth, seventh and ninth: 5,644,444 +
/// 5,644,445 + 5,644,444 + 5,644,445 + 5,644,444 = 28,222,222 nm of the
/// width, each 1/4 by 1/4 in across, so the side loses 28,222,222 x
/// 6,350,000^2 nm3; the front loses the rest of its growth, (50,800,000 -
/// 28,222,222) x 6,350,000^2 = 22,577,778 x 6,350,000^2. Nine fingers of
/// 1/4 in make 2 1/4 in, not 2 in, so a note says how they come out.
#[test]
fn nine_fingers_spread_evenly_over_two_inches() {
    let document = case("thin boards, nine fingers spread evenly");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    let square: i128 = 6_350_000_i128.pow(2);
    assert_eq!(removed(&derived, SIDE), 28_222_222 * square);
    assert_eq!(removed(&derived, FRONT), 22_577_778 * square);
    assert_eq!(worked.findings.len(), 1, "{:?}", worked.findings);
    assert_eq!(worked.findings[0].level, Level::Note);
    let words = worked.findings[0].says.show(&document);
    assert!(
        words.starts_with("9 fingers of 1/4\" do not make the 2\" of the joint"),
        "{words}"
    );
    assert!(words.ends_with("9 fingers, with a whole one of Front at both edges."));
}

/// Fingers set to 1/16 in in the same thin boards: 2 / (2 x 1/16) = 16,
/// so 33 fingers of 50,800,000 / 33 = 1,539,393 nm and a little, under
/// 1/8 in: a warning that no cutter makes slots that narrow.
#[test]
fn fingers_narrower_than_a_saw_kerf_are_warned_about() {
    let document = case("the narrowest fingers, 1/16 in");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    let result = worked.result.as_ref().unwrap();
    assert_eq!(result.cuts[0].grows[0].keeps.len(), 17);
    let warning = worked
        .findings
        .iter()
        .find(|finding| finding.level == Level::Warning)
        .unwrap();
    assert!(
        warning
            .says
            .show(&document)
            .contains("narrower than 1/8\", the kerf of a standard saw blade"),
        "{:?}",
        warning.says.show(&document)
    );
}

/// Fingers set to 3/16 in in 3/4 in boards: 3 3/4 / (2 x 3/16) = 10, so 21
/// fingers of about 0.18 in, wide enough to cut and less than half as wide
/// as the boards are thick: a warning that they break off.
#[test]
fn fingers_less_than_half_the_thickness_are_warned_about() {
    let mut contents = case("a box corner of 3/4 in boards, defaults")
        .contents()
        .clone();
    contents.joints[0].settings = vec![Setting::new("finger-width", Value::Length(inches_64(12)))];
    let document = Document::new(contents).unwrap();
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    let words: Vec<String> = worked
        .findings
        .iter()
        .filter(|finding| finding.level == Level::Warning)
        .map(|finding| finding.says.show(&document))
        .collect();
    assert_eq!(words.len(), 1, "{words:?}");
    assert!(
        words[0].ends_with(
            "less than half as wide as Front is thick: fingers that thin break off easily and \
             are slow to cut."
        ),
        "{}",
        words[0]
    );
}
