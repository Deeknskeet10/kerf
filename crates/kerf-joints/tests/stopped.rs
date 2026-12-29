// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The stopped dado, the stopped groove and the room a panel is left by
//! its width (milestone 4), worked by hand.
//!
//! 1/64 in is 396,875 nm, so 1/16 in is 1,587,500 nm, 1/4 in 6,350,000,
//! 3/8 in 9,525,000, 3/4 in 19,050,000 and 1 in 25,400,000. One cubic inch
//! is 25,400,000^3 nm3.
//!
//! # The side and its shelf
//!
//! The cases are the dado's own (`Dado::cases`, from the ninth on). The
//! side is 11 1/4 in wide, 3/4 in thick and 12 in tall, standing with its
//! own axes along the world's from the origin. In its own frame its width
//! runs from -5 5/8 in to 5 5/8 in (-142,875,000 to 142,875,000 nm), its
//! thickness from -3/8 to 3/8 in, and its length from 0 to 12 in. Its own
//! X is the world's, so its right face, at the high X, is the end of the
//! trench the stop `stop-high` is measured at.
//!
//! The shelf, 8 in long, lies flat along the world's +Y from the side's
//! front face, its upper face 8 in up, so its lower face is at 7 1/4 in
//! (184,150,000) and its upper at 8 in (203,200,000). Its left edge is at
//! the world's x = 0, level with the side's left face. A dado is a third of
//! the side's 3/4 in deep, 1/4 in, rounded down to 1/16 in: in the side's
//! frame from y = 3/8 - 1/4 = 1/8 in (3,175,000) to the front face at 3/8
//! in, and 1/64 in past it where it opens.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, Face, Joint, Length, PartId, Point3, Setting, Value};
use kerf_geom::{Cuboid, Solid, Volume, box_volume, measure, part_blank};
use kerf_joints::made_up::inches_64;
use kerf_joints::{Dado, Derived, Groove, JointKind, JointState, Registry, derive};

const MEETS: PartId = PartId::new(1);
const RECEIVES: PartId = PartId::new(2);
const CUBIC_INCH: i128 = 25_400_000 * 25_400_000 * 25_400_000;
const REACH: i64 = 396_875;

fn cuboid(min: [i64; 3], max: [i64; 3]) -> Solid {
    Cuboid::new(
        Point3::from_nm(min[0], min[1], min[2]),
        Point3::from_nm(max[0], max[1], max[2]),
    )
    .unwrap()
    .into()
}

/// The case of `kind` named `name`.
fn case(kind: &dyn JointKind, name: &str) -> Document {
    kind.cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("{} has no case \"{name}\"", kind.key()))
        .document
}

fn worked(document: &Document) -> Derived {
    let derived = derive(document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    derived
}

fn length(derived: &Derived, document: &Document, key: &str) -> Option<Length> {
    derived.joints[&document.joints()[0].id]
        .values
        .as_ref()
        .unwrap()
        .length(key)
}

/// The blank's volume less the finished part's, exactly.
fn removed(derived: &Derived, part: PartId) -> i128 {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    box_volume(&blank).unwrap() - box_volume(&shaped.solid).unwrap()
}

/// The same on the meshes, in cubic inches.
fn removed_on_the_mesh(derived: &Derived, part: PartId) -> Volume {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    measure(&blank)
        .unwrap()
        .volume
        .less(measure(&shaped.solid).unwrap().volume)
}

type CubicInches = f64; // not a length: a volume

fn in3(cubic_inches: CubicInches) -> Volume {
    Volume::from_mm3(cubic_inches * 16_387.064)
}

/// A shelf 10 1/4 in wide, level with the side's left face, stops 1 in
/// short of its right: the dado stops with it, 1 in short, with nothing
/// set. The trench runs from past the left face (-142,875,000 - 1/64 in)
/// to the shelf's right edge, -142,875,000 + 10 1/4 in (260,350,000) =
/// 117,475,000. The side loses 10 1/4 x 1/4 x 3/4 = 1.921875 in3; the
/// shelf is housed whole and loses nothing.
#[test]
fn a_shelf_set_back_from_the_front_gets_a_dado_stopped_with_it() {
    let document = case(
        &Dado,
        "a shelf set back 1 in from the front, a stopped dado",
    );
    let derived = worked(&document);
    assert_eq!(length(&derived, &document, "stop-low"), Some(Length::ZERO));
    assert_eq!(
        length(&derived, &document, "stop-high"),
        Some(inches_64(64))
    );
    let side = &derived.parts[&RECEIVES];
    assert_eq!(side.features[0].piece.label, "dado");
    assert_eq!(
        side.features[0].piece.solid,
        cuboid(
            [-142_875_000 - REACH, 3_175_000, 184_150_000],
            [117_475_000, 9_525_000 + REACH, 203_200_000]
        )
    );
    assert_eq!(
        removed(&derived, RECEIVES) * 1_000_000,
        1_921_875 * CUBIC_INCH
    );
    assert!(removed_on_the_mesh(&derived, RECEIVES).equals(in3(1.921_875)));
    let shelf = &derived.parts[&MEETS];
    assert_eq!(shelf.growth, [(Face::Bottom, inches_64(16))]);
    assert_eq!(removed(&derived, MEETS), 0);
    let joint = &derived.joints[&document.joints()[0].id];
    assert!(joint.result.as_ref().unwrap().voids.is_empty());
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
}

/// A shelf of the side's full width with a stop of 3/4 in set at the
/// right: the trench ends at 142,875,000 - 19,050,000 = 123,825,000, and
/// the side loses 10 1/2 x 1/4 x 3/4 = 1.96875 in3. The shelf grows its
/// 1/4 in only where the trench is: its own frame is the side's across
/// (its X along the world's), so its housed end runs to x = 123,825,000,
/// and the corner left out is its notch, 3/4 x 3/4 x 1/4 = 0.140625 in3,
/// counted as taken from its blank.
#[test]
fn a_flush_shelf_with_a_stop_set_is_notched_at_its_corner() {
    let document = case(
        &Dado,
        "a flush shelf notched for a dado stopped 3/4 in short",
    );
    let derived = worked(&document);
    let side = &derived.parts[&RECEIVES];
    assert_eq!(
        side.features[0].piece.solid,
        cuboid(
            [-142_875_000 - REACH, 3_175_000, 184_150_000],
            [123_825_000, 9_525_000 + REACH, 203_200_000]
        )
    );
    assert_eq!(removed(&derived, RECEIVES) * 100_000, 196_875 * CUBIC_INCH);
    let shelf = &derived.parts[&MEETS];
    assert_eq!(shelf.features[0].piece.label, "housed end");
    assert_eq!(
        shelf.features[0].piece.solid,
        cuboid(
            [-142_875_000, -9_525_000, -6_350_000],
            [123_825_000, 9_525_000, 0]
        )
    );
    assert_eq!(removed(&derived, MEETS) * 1_000_000, 140_625 * CUBIC_INCH);
    assert!(removed_on_the_mesh(&derived, MEETS).equals(in3(0.140_625)));
}

/// The set-back shelf with the stop set to 3/4 in, short of where the
/// shelf stops (1 in): the trench runs on 1/4 in past the shelf's edge,
/// from 117,475,000 to 123,825,000, empty, a void of 1/4 x 1/4 x 3/4 =
/// 0.046875 in3. The side loses 10 1/2 x 1/4 x 3/4 = 1.96875 in3.
#[test]
fn a_dado_run_on_past_its_shelf_leaves_a_declared_void() {
    let document = case(&Dado, "a set-back shelf, the dado run on 1/4 in past it");
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    let voids = &joint.result.as_ref().unwrap().voids;
    assert_eq!(voids.len(), 1);
    assert_eq!(voids[0].within, 1);
    assert_eq!(
        voids[0].solid,
        cuboid(
            [117_475_000, 3_175_000, 184_150_000],
            [123_825_000, 9_525_000, 203_200_000]
        )
    );
    assert_eq!(removed(&derived, RECEIVES) * 100_000, 196_875 * CUBIC_INCH);
    assert_eq!(removed(&derived, MEETS), 0);
}

/// Stops of 6 in at both ends leave none of the trench under the shelf,
/// and the joint says so; a dado run through both edges still says what
/// it always said.
#[test]
fn stops_that_leave_nothing_are_refused() {
    let refusals = Dado.refusals();
    let found = refusals
        .iter()
        .find(|refusal| refusal.case.name == "stops that leave the dado none of the shelf")
        .unwrap();
    assert_eq!(
        found.says,
        "The stops leave none of the dado where Shelf meets Side: set them nearer the edges."
    );
}

// # The stile and its panel
//
// The stile is 2 1/2 in wide and 3/4 in thick, 12 in tall, standing from
// the origin; in its own frame x runs from -1 1/4 in (-31,750,000) to
// 1 1/4 in, y from -3/8 to 3/8 in, z from 0 to 12 in. The panel, 1/4 in
// thick and 7 in wide as drawn, stands with its left edge on the stile's
// right edge, its thickness from 1/4 to 1/2 in across the stile's 3/4 in
// (y from -1/8 to 1/8 in in the stile's frame), 8 in tall from 2 in up.

/// Between a door's rails the panel stops 2 in short of each end of the
/// stile, and the groove runs on past it at both ends by its own depth,
/// to meet the rails' grooves behind the rails' ends. In an edge the depth
/// is half the 3/4 in edge, 3/8 in, so each stop is 2 - 3/8 = 1 5/8 in
/// (104/64); a solid panel 7 in wide is left 1/8 in a foot of its width,
/// rounded up to 1/16 in, and never less than 1/8 in: 1/8 in. The groove
/// runs from x = 1 1/4 - 3/8 = 7/8 in (22,225,000) to the edge and past
/// it, y from -1/8 to 1/8 in, z from 1 5/8 in (41,275,000) to 10 3/8 in
/// (263,525,000). The stile loses 8 3/4 x 1/4 x 3/8 = 0.8203125 in3, and
/// the panel grows 3/8 - 1/8 = 1/4 in at its left edge.
///
/// The voids: the room under the panel's edge, x from 7/8 to 1 in
/// (25,400,000), z from 2 in (50,800,000) to 10 in (254,000,000), and the
/// groove run on past the panel at each end, the full depth, z from 1 5/8
/// to 2 in and from 10 to 10 3/8 in.
#[test]
fn a_panel_between_rails_gets_a_groove_run_on_past_it_at_both_ends() {
    let document = case(
        &Groove,
        "a panel between a door's rails, its groove stopped at both ends of the stile",
    );
    let derived = worked(&document);
    assert_eq!(length(&derived, &document, "depth"), Some(inches_64(24)));
    assert_eq!(length(&derived, &document, "room"), Some(inches_64(8)));
    assert_eq!(
        length(&derived, &document, "stop-low"),
        Some(inches_64(104))
    );
    assert_eq!(
        length(&derived, &document, "stop-high"),
        Some(inches_64(104))
    );
    let stile = &derived.parts[&RECEIVES];
    assert_eq!(stile.features[0].piece.label, "groove");
    assert_eq!(
        stile.features[0].piece.solid,
        cuboid(
            [22_225_000, -3_175_000, 41_275_000],
            [31_750_000 + REACH, 3_175_000, 263_525_000]
        )
    );
    assert_eq!(
        removed(&derived, RECEIVES) * 10_000_000,
        8_203_125 * CUBIC_INCH
    );
    assert!(removed_on_the_mesh(&derived, RECEIVES).equals(in3(0.820_312_5)));
    assert_eq!(derived.parts[&MEETS].growth, [(Face::Left, inches_64(16))]);
    let joint = &derived.joints[&document.joints()[0].id];
    let voids: Vec<Solid> = joint
        .result
        .as_ref()
        .unwrap()
        .voids
        .iter()
        .map(|void| void.solid.clone())
        .collect();
    assert_eq!(
        voids,
        [
            cuboid(
                [22_225_000, -3_175_000, 50_800_000],
                [25_400_000, 3_175_000, 254_000_000]
            ),
            cuboid(
                [22_225_000, -3_175_000, 41_275_000],
                [31_750_000, 3_175_000, 50_800_000]
            ),
            cuboid(
                [22_225_000, -3_175_000, 254_000_000],
                [31_750_000, 3_175_000, 263_525_000]
            ),
        ]
    );
}

/// The run-on stops at the stile's end where that is nearer than the
/// groove's depth: a panel 3/8 in short of the top of the stile, exactly
/// the depth, and one 1/8 in short, each get a groove run out through the
/// top (a stop of nothing). The panel 3/8 in short, 11 5/8 in tall from
/// the bottom, is grooved its whole 12 in: 12 x 1/4 x 3/8 = 1.125 in3.
#[test]
fn a_groove_runs_out_through_an_end_nearer_than_its_depth() {
    for name in [
        "a panel 3/8 in short of the top of the stile, the groove run out through it",
        "a panel 1/8 in short of the top of the stile, the groove run out through it",
    ] {
        let document = case(&Groove, name);
        let derived = worked(&document);
        assert_eq!(
            length(&derived, &document, "stop-high"),
            Some(Length::ZERO),
            "{name}"
        );
        assert_eq!(
            length(&derived, &document, "stop-low"),
            Some(Length::ZERO),
            "{name}"
        );
        assert_eq!(
            removed(&derived, RECEIVES) * 1000,
            1125 * CUBIC_INCH,
            "{name}"
        );
    }
}

/// The room by the panel's width (the groove's second rules), in a stile
/// 1 in thick, whose edge takes a groove 1/2 in deep, so that the room's
/// cap of half the depth is 1/4 in: a panel 23 in wide is left 23 / 12
/// eighths, 1.92 eighths, 3.83 sixteenths, rounded up to 1/4 in; one 18
/// in wide 3 sixteenths, 3/16 in; a plywood panel 1/8 in, to go in. The 23 in panel
/// saved with the first rules keeps the 1/8 in it always had.
#[test]
fn a_solid_panel_is_left_room_by_its_width() {
    for (name, room) in [
        ("a solid panel 23 in wide, 1/4 in of room", 16),
        ("a solid panel 18 in wide, 3/16 in of room", 12),
        ("a plywood panel in a groove, 1/8 in at its edge", 8),
        (
            "a wide solid panel saved with the first rules, 1/8 in of room",
            8,
        ),
    ] {
        let document = case(&Groove, name);
        let derived = worked(&document);
        assert_eq!(
            length(&derived, &document, "room"),
            Some(inches_64(room)),
            "{name}"
        );
        let joint = &derived.joints[&document.joints()[0].id];
        assert!(joint.findings.is_empty(), "{name}: {:?}", joint.findings);
    }
}

/// A groove runs along its stile's own Z, which a mirrored copy turns
/// over: the copy's stop at one end is the original's at the other.
#[test]
fn a_mirrored_groove_swaps_its_stops() {
    let joint = Joint {
        settings: vec![
            Setting::new("depth", Value::Length(inches_64(24))),
            Setting::new("stop-low", Value::Length(inches_64(64))),
        ],
        ..case(&Groove, "a panel's edge in a groove in a stile").joints()[0].clone()
    };
    assert_eq!(
        Groove.mirrored(&joint),
        [
            Setting::new("depth", Value::Length(inches_64(24))),
            Setting::new("stop-high", Value::Length(inches_64(64))),
        ]
    );
    // A dado runs along the side's own X, which the copy keeps.
    assert_eq!(Dado.mirrored(&joint), joint.settings);
}

/// The groove's rules are now the second; the dado keeps its first, and
/// both still read a joint of the first.
#[test]
fn the_groove_has_second_rules() {
    assert_eq!(Groove.rules(), 2);
    assert_eq!(Dado.rules(), 1);
}

/// The room by the panel's width is held to half the groove's depth, so
/// that a shallow groove still takes its panel, and Kerf says so when it
/// is: a solid panel 23 in wide wants 23 / 12 x 1/8 in, 0.24 in, rounded up
/// to 1/16 in, 1/4 in; in the edge of a stile 3/4 in thick the groove is
/// 3/8 in deep, half of that 3/16 in. So it gets 3/16 in, and the warning
/// names both and the cure: a groove twice the room it wants, 1/2 in, or a
/// narrower panel. The same panel in a stile 1 in thick, its groove 1/2 in,
/// gets its 1/4 in and nothing is said (`a_solid_panel_is_left_room_by_its_width`).
#[test]
fn a_room_held_to_half_the_groove_is_warned_about() {
    let document = case(
        &Groove,
        "a solid panel 23 in wide in a 3/4 in stile, its room held to 3/16 in",
    );
    let derived = worked(&document);
    assert_eq!(length(&derived, &document, "depth"), Some(inches_64(24)));
    assert_eq!(length(&derived, &document, "room"), Some(inches_64(12)));
    let joint = &derived.joints[&document.joints()[0].id];
    let said: Vec<String> = joint
        .findings
        .iter()
        .map(|finding| finding.says.show(&document))
        .collect();
    assert_eq!(
        said,
        [
            "Panel is solid wood 23\" wide, and wants 1/4\" of room at each edge to swell: 1/8\" \
             for each foot of its width. The groove, 3/8\" deep, leaves it 3/16\", half its depth. \
             Cut the groove 1/2\" deep, or make Panel narrower."
        ]
    );
    // Set by hand, the room is the user's, and nothing is said.
    let mut contents = document.contents().clone();
    contents.joints[0]
        .settings
        .push(Setting::new("room", Value::Length(inches_64(12))));
    let set = Document::new(contents).unwrap();
    let derived = worked(&set);
    assert!(derived.joints[&set.joints()[0].id].findings.is_empty());
}

/// A panel of plywood or MDF does not move, but is left 1/8 in at every
/// edge and end so that it goes in: "Add 1/2" to the length and width of
/// these openings, and cut your 1/4" plywood panels to this size", in
/// grooves "3/8" deep" (Woodcraft, "Building Paneled Doors"): 3/8 in less
/// a quarter of the 1/2 in, 1/8 in, at each of the four. In a 3/8 in
/// groove it grows 3/8 - 1/8 = 1/4 in, at an edge and at an end alike.
#[test]
fn a_sheet_panel_is_left_an_eighth_at_every_edge_and_end() {
    for name in [
        "a plywood panel in a groove, 1/8 in at its edge",
        "a plywood panel's end in the edge of a rail, 1/8 in of room",
    ] {
        let document = case(&Groove, name);
        let derived = worked(&document);
        assert_eq!(
            length(&derived, &document, "room"),
            Some(inches_64(8)),
            "{name}"
        );
        let grown = &derived.parts[&MEETS].growth;
        assert_eq!(grown.len(), 1, "{name}");
        assert_eq!(grown[0].1, inches_64(16), "{name}");
        let joint = &derived.joints[&document.joints()[0].id];
        assert!(joint.findings.is_empty(), "{name}: {:?}", joint.findings);
    }
}
