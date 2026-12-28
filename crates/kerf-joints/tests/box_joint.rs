// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The box joint, worked by hand.
//!
//! Every case stands as `case_corner::turned` puts it: the front, part 1,
//! on its edge along the world's +X from the origin, its thickness along
//! Y; the side, part 2, on its edge along +Y, its thickness along X from
//! the front's end, and the front's outer face level with the side's far
//! end. Both stand as tall as they are wide, so the joint runs up the
//! world's Z and the fingers are stacked up it.
//!
//! Every finger is the width set but the two at the edges, which share
//! what the width leaves over equally: the count is the largest odd number
//! of fingers the width holds whole.
//!
//! 1/64 in is 396,875 nm; 1/4 in is 6,350,000 nm, 3/8 in 9,525,000, 3/4 in
//! 19,050,000, 2 in 50,800,000 and 3 3/4 in 95,250,000. Every solid is a
//! box, so every volume here is exact, in cubic nanometres, from the solid
//! trees, with no kernel.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, PartId, Setting, Value};
use kerf_geom::{Solid, box_volume, part_blank};
use kerf_joints::made_up::inches_64;
use kerf_joints::{BoxJoint, Derived, JointKind, JointState, Level, Registry, derive};

const FRONT: PartId = PartId::new(1);
const SIDE: PartId = PartId::new(2);
const FINGER: i128 = 19_050_000_i128 * 19_050_000 * 19_050_000;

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

fn worked(document: &Document) -> (Derived, kerf_joints::Worked) {
    let derived = derive(document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap().clone();
    assert_eq!(worked.state, JointState::Fits, "{:?}", worked.findings);
    (derived, worked)
}

fn said(document: &Document, worked: &kerf_joints::Worked, level: Level) -> Vec<String> {
    worked
        .findings
        .iter()
        .filter(|finding| finding.level == level)
        .map(|finding| finding.says.show(document))
        .collect()
}

/// Two boards 3/4 in thick and 3 3/4 in wide. The finger worked out is the
/// thinner board's thickness, 3/4 in, and 3 3/4 / 3/4 = 5 whole, so 5
/// fingers of exactly 3/4 in: the front has the first, third and fifth,
/// the side the second and fourth.
///
/// The front grows past its end by the side's 3/4 in and keeps three
/// fingers of 3/4 x 3/4 x 3/4 in; it loses the other two from its blank,
/// 2 x 19,050,000^3 nm3. The side loses a slot for each of the front's
/// three: 3 x 19,050,000^3 nm3. Nothing is said about the joint.
#[test]
fn five_fingers_of_three_quarters_in_a_box_corner() {
    let document = case("a box corner of 3/4 in boards, defaults");
    let (derived, worked) = worked(&document);
    assert!(worked.findings.is_empty(), "{:?}", worked.findings);
    assert_eq!(removed(&derived, FRONT), 2 * FINGER);
    assert_eq!(removed(&derived, SIDE), 3 * FINGER);
    assert_eq!(derived.parts[&FRONT].growth[0].1, inches_64(48));
    let result = worked.result.as_ref().unwrap();
    assert_eq!(result.cuts[0].grows[0].keeps.len(), 3);
    assert_eq!(result.cuts[1].removes.len(), 3);
    assert_eq!(result.steps[0].travel, inches_64(48));
}

/// The same boards with the edge fingers set on the side: the front keeps
/// the second and fourth, and loses the first, third and fifth, 3 x
/// 19,050,000^3 nm3; the side loses two slots.
#[test]
fn the_edge_fingers_on_the_side() {
    let document = case("the edge fingers on the side");
    let (derived, _) = worked(&document);
    assert_eq!(removed(&derived, FRONT), 3 * FINGER);
    assert_eq!(removed(&derived, SIDE), 2 * FINGER);
}

/// Boards 1/4 in thick and 2 in wide: fingers 1/4 in. 2 / 1/4 = 8 whole,
/// so 7 fingers: five of 1/4 in in the middle, 5/4 in, and 2 - 5/4 = 3/4
/// in left for the two at the edges, 3/8 in each. The widths:
///
/// 9,525,000 6,350,000 6,350,000 6,350,000 6,350,000 6,350,000 9,525,000
///
/// The front keeps the first, third, fifth and seventh: 9,525,000 +
/// 6,350,000 + 6,350,000 + 9,525,000 = 31,750,000 nm of the width, each
/// 1/4 by 1/4 in across, so the side loses 31,750,000 x 6,350,000^2 nm3
/// and the front the rest of its growth, (50,800,000 - 31,750,000) x
/// 6,350,000^2 = 19,050,000 x 6,350,000^2.
///
/// Seven fingers of 1/4 in make 1 3/4 in and nine 2 1/4 in: a note names
/// both.
#[test]
fn the_leftover_goes_to_the_two_edge_fingers() {
    let document = case("thin boards, the leftover in the edge fingers");
    let (derived, worked) = worked(&document);
    let square: i128 = 6_350_000_i128.pow(2);
    assert_eq!(removed(&derived, SIDE), 31_750_000 * square);
    assert_eq!(removed(&derived, FRONT), 19_050_000 * square);
    let kept = &worked.result.as_ref().unwrap().cuts[0].grows[0].keeps;
    // In the front's own frame the joint runs along its X, its width.
    let width = |solid: &Solid| {
        let bounds = solid.bounds().unwrap();
        bounds.max.x.nm() - bounds.min.x.nm()
    };
    let widths: Vec<i64> = kept.iter().map(|piece| width(&piece.solid)).collect();
    assert_eq!(widths, vec![9_525_000, 6_350_000, 6_350_000, 9_525_000]);
    assert_eq!(
        said(&document, &worked, Level::Note),
        vec![
            "7 fingers of 1/4\" leave 3/8\" at each edge: make the boards 1 3/4\" or 2 1/4\" \
             wide for fingers all 1/4\"."
                .to_owned()
        ]
    );
    assert!(said(&document, &worked, Level::Warning).is_empty());
}

/// Fingers set to 1/16 in in the same thin boards: 2 / 1/16 = 32 whole, so
/// 31 fingers, 29 of 1/16 in and (2 - 29/16) / 2 = 3/32 in at each edge.
/// The front keeps the 16 odd-numbered ones. 1/16 in is under the
/// narrowest usual cutter, 1/8 in.
#[test]
fn fingers_narrower_than_a_saw_kerf_are_warned_about() {
    let document = case("the narrowest fingers, 1/16 in");
    let (_, worked) = worked(&document);
    let result = worked.result.as_ref().unwrap();
    assert_eq!(result.cuts[0].grows[0].keeps.len(), 16);
    assert_eq!(
        said(&document, &worked, Level::Warning),
        vec![
            "The fingers are 1/16\" wide, narrower than the narrowest usual cutter, 1/8\", \
             the kerf of a standard saw blade."
                .to_owned()
        ]
    );
}

/// Fingers set to 3/16 in in 3/4 in boards, under half the 3/4 in worked
/// out: a warning that they break off. 3 3/4 / 3/16 = 20 whole, so 19
/// fingers, 17 of 3/16 in and (3 3/4 - 51/16) / 2 = 9/32 in at each edge.
#[test]
fn fingers_less_than_half_the_usual_are_warned_about() {
    let mut contents = case("a box corner of 3/4 in boards, defaults")
        .contents()
        .clone();
    contents.joints[0].settings = vec![Setting::new("finger-width", Value::Length(inches_64(12)))];
    let document = Document::new(contents).unwrap();
    let (_, worked) = worked(&document);
    assert_eq!(
        said(&document, &worked, Level::Warning),
        vec![
            "The fingers are 3/16\" wide, less than half the 3/4\" worked out for boards this \
             thick: fingers that thin break off easily and are slow to cut."
                .to_owned()
        ]
    );
    assert_eq!(
        said(&document, &worked, Level::Note),
        vec![
            "19 fingers of 3/16\" leave 9/32\" at each edge: make the boards 3 9/16\" or \
             3 15/16\" wide for fingers all 3/16\"."
                .to_owned()
        ]
    );
}

/// Boards 2 in thick and 10 in wide: the finger worked out is capped at
/// 3/4 in, not 2 in. 10 / 3/4 = 13.33, 13 whole, so 13 fingers, 11 of 3/4
/// in and (10 - 33/4) / 2 = 7/8 in at each edge. 13 x 3/4 = 9 3/4 in and
/// 15 x 3/4 = 11 1/4 in.
#[test]
fn heavy_boards_get_fingers_a_jig_can_cut() {
    let document = case("a chest of heavy boards, the fingers 3/4 in");
    let (_, worked) = worked(&document);
    assert_eq!(
        worked.values.as_ref().unwrap().length("finger-width"),
        Some(inches_64(48))
    );
    let kept = &worked.result.as_ref().unwrap().cuts[0].grows[0].keeps;
    assert_eq!(kept.len(), 7);
    assert!(said(&document, &worked, Level::Warning).is_empty());
    assert_eq!(
        said(&document, &worked, Level::Note),
        vec![
            "13 fingers of 3/4\" leave 7/8\" at each edge: make the boards 9 3/4\" or 11 1/4\" \
             wide for fingers all 3/4\"."
                .to_owned()
        ]
    );
}

/// Fingers set to 1 in on the same boards are wider than the widest dado
/// set, 13/16 in. 10 / 1 = 10 whole, so 9 fingers, 7 of 1 in and 3 / 2 =
/// 1 1/2 in at each edge.
#[test]
fn fingers_wider_than_a_dado_set_are_noted() {
    let document = case("heavy boards with fingers 1 in, cut by hand");
    let (_, worked) = worked(&document);
    let notes = said(&document, &worked, Level::Note);
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert_eq!(
        notes[0],
        "Fingers 1\" wide are wider than the widest dado set, 13/16\": they are cut by hand or \
         on a bandsaw, not on a box joint jig."
    );
}

/// A back 2 1/4 in wide, lifted 1 1/2 in so that its top is level with the
/// 3 3/4 in side's: the joint runs where they overlap, 2 1/4 in, three
/// fingers of 3/4 in exactly. The back keeps two, the first and third, and
/// loses the middle one, 19,050,000^3 nm3; the side loses two slots, 2 x
/// 19,050,000^3 nm3, and keeps the 1 1/2 in below the back whole.
#[test]
fn a_narrower_back_is_jointed_where_it_overlaps_the_side() {
    let document = case("a narrower back above the bottom, its top level with the side's");
    let (derived, worked) = worked(&document);
    assert!(worked.findings.is_empty(), "{:?}", worked.findings);
    assert_eq!(removed(&derived, FRONT), FINGER);
    assert_eq!(removed(&derived, SIDE), 2 * FINGER);
}

/// A front 5 in wide standing 1/2 in below the 3 3/4 in side and 3/4 in
/// above it: the joint runs over the side's 3 3/4 in, five fingers of 3/4
/// in. The front grows 3/4 in over its whole 5 in end, 19,050,000 x
/// 127,000,000 x 19,050,000 nm3, and keeps three fingers, 3 x
/// 19,050,000^3: it loses (127,000,000 - 57,150,000) x 19,050,000^2 =
/// 69,850,000 x 19,050,000^2 nm3. The side loses three slots.
#[test]
fn a_taller_front_is_jointed_where_it_overlaps_the_side() {
    let document = case("a front taller than the side, standing past both its edges");
    let (derived, _) = worked(&document);
    assert_eq!(
        removed(&derived, FRONT),
        69_850_000 * 19_050_000_i128.pow(2)
    );
    assert_eq!(removed(&derived, SIDE), 3 * FINGER);
}
