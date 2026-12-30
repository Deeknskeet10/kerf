// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The scarf, worked by hand.
//!
//! 1/64 in is 396,875 nm. One cubic inch is 25,400,000^3 nm3, 16,387.064
//! mm3.
//!
//! # Frames
//!
//! Two timbers 6 in wide and 4 in thick, 30 in long each, lie on edge end
//! to end along the world's +X: Left from x = 0 to 30 in, Right from 30 to
//! 60 in, their width up the world's Z. In its own frame Left's box is x
//! from -3 to 3 in (the width, up), y from -2 to 2 in, z from 0 to 30 in;
//! its end at the joint is its top end, z = 30 in.
//!
//! # What holds it, and which way it runs
//!
//! Kerf's rule: a sheet good, or solid wood thinner than a third of its
//! width (a board), is glued, the slope across its thickness; anything
//! else (a timber) is bolted, the slope across its width. A 4x6 is 4 in
//! thick and 6 in wide: 4 x 3 = 12 is not less than 6, so it is a timber.
//! A 3/4 by 7 1/2 in board: 3/4 x 3 = 2 1/4 is less than 7 1/2.
//!
//! # The volumes
//!
//! Each timber grows by its share, half the length, and keeps the wedge
//! beside the slope there; it loses the other's wedge, the same shape,
//! from its own end. So each loses exactly the volume of its growth:
//! share x depth x the other size.
//!
//! # The plain scarf, the picture
//!
//! A hardwood 4x6, bolted: Tredgold's 3 times the 6 in depth across the
//! slope, 18 in; shares of 9 in. Left grows 9 in past its top end and keeps
//! a triangle with legs 9 in along and 3 in up, 13 1/2 in2, 4 in across, 54
//! in3, of a 9 x 6 x 4 = 216 in3 growth; it loses Right's wedge, 54 in3,
//! from its end: 216 - 54 + 54 = 216 in3, and is cut 30 + 9 = 39 in long.
//! Left lifts away up its own +X, the 6 in depth.
//!
//! # The nibbed scarf
//!
//! Bolted, the same 3 times: 18 in, shares of 9 in. Each nib is a sixth of
//! 6 in, 1 in. The slope runs from 5 in at 9 in inside Left's end, through
//! 3 in at the joint line, to 1 in at 9 in past it. Right's wedge in Left
//! is a trapezoid with sides 1 in and 3 in, 9 in apart: 18 in2, 72 in3;
//! Left keeps the same past its end, 72 of 216 in3: it loses 216 - 72 + 72
//! = 216 in3 and is cut 39 in long.
//!
//! # A board, glued
//!
//! 3/4 by 7 1/2 in, across its 3/4 in thickness, glued: 10 times 3/4 in,
//! 7 1/2 in, in either wood; shares of 3 3/4 in. The growth is 3 3/4 x 3/4
//! x 7 1/2 = 21.09375 in3, and each loses that; each is cut 96 + 3 3/4 =
//! 99 3/4 in long. Left drops along its own +Y, the 3/4 in.
//!
//! # A plywood strip
//!
//! 4 in wide, 1/2 in thick, glued across the thickness: the Wood Handbook's
//! 8 times 1/2 in, 4 in; shares of 2 in, a growth of 2 x 1/2 x 4 = 4 in3.
//! Each is cut 30 + 2 = 32 in long.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Direction, Document, Face, PartId, SpeciesKind, Value};
use kerf_geom::{Solid, Volume, measure, part_blank};
use kerf_joints::made_up::{inches_64, joined, lying, part_at, plus, stock};
use kerf_joints::{Derived, JointKind, JointState, Level, Registry, Scarf, Step, derive};

const LEFT: PartId = PartId::new(1);
const RIGHT: PartId = PartId::new(2);
const CUBIC_INCH_MM3: f64 = 16_387.064; // not a length: a volume

const BOLTED: &str = "A bolted scarf does not hold itself together: bolt or strap it through. \
                      Kerf does not draw the bolts.";
const PLAIN_BOLTED: &str = "Pushed end on, the thin end of each wedge bears on a slope, and \"the \
                            angular point of one piece tends to tear or split the other\" (Fidler, \
                            after Tredgold): for a timber that carries load, choose the nibbed \
                            scarf.";
const GLUED: &str = "A glued scarf is as strong as its glue line. The Wood Handbook: \"Joints cut \
                     with a slope of 1 in 12 or flatter (12 times the cross-sectional area) \
                     produce the highest strength.\"";

fn case(name: &str) -> Document {
    Scarf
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

fn said(document: &Document, level: Level) -> Vec<String> {
    let derived = derive(document, &Registry::builtin());
    derived.joints[&document.joints()[0].id]
        .findings
        .iter()
        .filter(|finding| finding.level == level)
        .map(|finding| finding.says.show(document))
        .collect()
}

/// Two timbers of `width` by `thickness` sixty-fourths, `long` each, end to
/// end on edge along the world's X, of `wood`, with `settings`.
fn timbers(
    width: i64,
    thickness: i64,
    long: i64,
    wood: SpeciesKind,
    settings: Vec<kerf_core::Setting>,
) -> Document {
    let timber = stock("timber", inches_64(width), inches_64(thickness));
    let along_x = lying(plus(Axis::Z), plus(Axis::X)).unwrap();
    let parts = vec![
        part_at(
            1,
            "Left",
            &timber,
            inches_64(long),
            along_x,
            kerf_core::Point3::default(),
        ),
        part_at(
            2,
            "Right",
            &timber,
            inches_64(long),
            along_x,
            kerf_core::Point3::new(
                inches_64(long),
                kerf_core::Length::ZERO,
                kerf_core::Length::ZERO,
            ),
        ),
    ];
    let document = joined(&Scarf, vec![timber], parts, settings).unwrap();
    let mut contents = document.contents().clone();
    for species in &mut contents.species {
        species.kind = wood;
    }
    Document::new(contents).unwrap()
}

fn set(key: &str, value: &str) -> kerf_core::Setting {
    kerf_core::Setting::new(key, Value::Choice(value.to_owned()))
}

fn nibbed() -> kerf_core::Setting {
    kerf_core::Setting::new("nibs", Value::Toggle(true))
}

/// The scarf's length, which way it runs and what holds it, as resolved.
fn resolved(document: &Document) -> (kerf_core::Length, String, String) {
    let derived = derive(document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    (
        values.length("length").unwrap(),
        values.choice("across").unwrap().to_owned(),
        values.choice("held-by").unwrap().to_owned(),
    )
}

#[test]
fn a_plain_scarf_in_a_timber_is_bolted_three_times_the_depth() {
    let document = case("two 4x6 beams scarfed across their depth");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("length"), Some(inches_64(18 * 64)));
    assert_eq!(values.choice("across"), Some("width"));
    assert_eq!(values.choice("held-by"), Some("bolts"));
    assert!(!values.get("nib").unwrap().applies);
    assert_eq!(derived.parts[&LEFT].growth, [(Face::Top, inches_64(576))]);
    assert_eq!(
        derived.parts[&RIGHT].growth,
        [(Face::Bottom, inches_64(576))]
    );
    assert_eq!(derived.parts[&LEFT].blank.length, inches_64(39 * 64));
    assert_eq!(derived.parts[&RIGHT].blank.length, inches_64(39 * 64));
    loses(&derived, LEFT, 216.0);
    loses(&derived, RIGHT, 216.0);
    assert_eq!(
        joint.result.as_ref().unwrap().steps,
        [Step {
            moves: 0,
            along: Direction::plus(Axis::X),
            travel: inches_64(384),
        }]
    );
    assert!(said(&document, Level::Warning).is_empty());
    assert_eq!(said(&document, Level::Note), [BOLTED, PLAIN_BOLTED]);
}

#[test]
fn a_nibbed_scarf_is_as_long_as_a_plain_one_with_nibs_a_sixth_deep() {
    let document = case("two 4x6 beams, nibbed");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("length"), Some(inches_64(18 * 64)));
    assert_eq!(values.length("nib"), Some(inches_64(64)));
    assert_eq!(derived.parts[&LEFT].blank.length, inches_64(39 * 64));
    loses(&derived, LEFT, 216.0);
    loses(&derived, RIGHT, 216.0);
    assert!(said(&document, Level::Warning).is_empty());
    assert_eq!(said(&document, Level::Note), [BOLTED]);
}

/// A nib shallower than a sixth of the depth: 1/2 in of 6 in, where a sixth
/// is 1 in.
#[test]
fn a_nib_shallower_than_a_sixth_of_the_depth_is_warned_of() {
    let document = timbers(
        384,
        256,
        1920,
        SpeciesKind::Hardwood,
        vec![
            nibbed(),
            kerf_core::Setting::new("nib", Value::Length(inches_64(32))),
        ],
    );
    assert_eq!(
        said(&document, Level::Warning),
        [
            "The nibs are 1/2\" deep, less than a sixth of the 6\" the timbers are deep across the \
          slope. The Colliery Engineer Co. says a square butt at the end of a slope \"should \
          never be less than one-sixth the depth of the timber\": make them at least 1\"."
        ]
    );
    // Exactly a sixth does not warn.
    let sixth = timbers(
        384,
        256,
        1920,
        SpeciesKind::Hardwood,
        vec![
            nibbed(),
            kerf_core::Setting::new("nib", Value::Length(inches_64(64))),
        ],
    );
    assert!(said(&sixth, Level::Warning).is_empty());
}

/// Across the thickness of a 4x6, still bolted, it being a timber: 3 x 4 =
/// 12 in, shares of 6 in, a growth of 6 x 4 x 6 = 144 in3.
#[test]
fn across_the_thickness_the_scarf_follows_the_thickness() {
    let document = case("across the thickness");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("length"), Some(inches_64(12 * 64)));
    assert_eq!(values.choice("held-by"), Some("bolts"));
    loses(&derived, LEFT, 144.0);
    loses(&derived, RIGHT, 144.0);
    assert_eq!(
        joint.result.as_ref().unwrap().steps[0].along,
        Direction::plus(Axis::Y)
    );
}

/// Turned over, the wedge of the part picked first lies on its other face:
/// the same volumes, and it drops away the other way.
#[test]
fn sloped_the_other_way_the_first_timber_drops_the_other_way() {
    let document = case("sloped the other way, nibbed");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    loses(&derived, LEFT, 216.0);
    assert_eq!(
        joint.result.as_ref().unwrap().steps[0].along,
        Direction::minus(Axis::X)
    );
}

/// A softwood 4x6, bolted: 6 x 6 = 36 in, nibbed or not. Glued instead, 10
/// x 6 = 60 in. Bolted across the thickness, 6 x 4 = 24 in. A softwood
/// scarf of a hardwood's 18 in is warned of in Tredgold's words.
#[test]
fn a_softwood_timber_is_six_times_the_depth_and_a_short_one_is_warned_of() {
    let wood = SpeciesKind::Softwood;
    let plain = timbers(384, 256, 3072, wood, Vec::new());
    assert_eq!(
        resolved(&plain),
        (inches_64(36 * 64), "width".to_owned(), "bolts".to_owned())
    );
    let nibbed = timbers(384, 256, 3072, wood, vec![nibbed()]);
    assert_eq!(resolved(&nibbed).0, inches_64(36 * 64));
    let glued = timbers(384, 256, 6144, wood, vec![set("held-by", "glue")]);
    assert_eq!(
        resolved(&glued),
        (inches_64(60 * 64), "width".to_owned(), "glue".to_owned())
    );
    assert_eq!(said(&glued, Level::Note), [GLUED]);
    let thin = timbers(384, 256, 3072, wood, vec![set("across", "thickness")]);
    assert_eq!(
        resolved(&thin),
        (
            inches_64(24 * 64),
            "thickness".to_owned(),
            "bolts".to_owned()
        )
    );
    let short = timbers(
        384,
        256,
        3072,
        wood,
        vec![kerf_core::Setting::new(
            "length",
            Value::Length(inches_64(18 * 64)),
        )],
    );
    assert_eq!(
        said(&short, Level::Warning),
        [
            "The scarf is 18\" long. Tredgold makes a bolted scarf 3 times the depth across the \
          slope in a hardwood and 6 times in a softwood, 36\" here: make it longer."
        ]
    );
}

/// A 3/4 by 7 1/2 in board, of either wood: glued across its thickness, 7
/// 1/2 in; bolted instead, Tredgold's 3 x 3/4 = 2 1/4 in in a hardwood and
/// 6 x 3/4 = 4 1/2 in in a softwood; glued across its width, 10 x 7 1/2 =
/// 75 in. Shorter than 7 1/2 in, glued, is warned of in the Wood Handbook's
/// words.
#[test]
fn a_board_is_glued_across_its_thickness_ten_times_as_long() {
    for (wood, bolted) in [(SpeciesKind::Hardwood, 144), (SpeciesKind::Softwood, 288)] {
        let board = timbers(480, 48, 6144, wood, Vec::new());
        assert_eq!(
            resolved(&board),
            (inches_64(480), "thickness".to_owned(), "glue".to_owned())
        );
        let derived = derive(&board, &Registry::builtin());
        assert_eq!(derived.parts[&LEFT].blank.length, inches_64(6384));
        loses(&derived, LEFT, 21.093_75);
        loses(&derived, RIGHT, 21.093_75);
        assert_eq!(
            derived.joints[&board.joints()[0].id]
                .result
                .as_ref()
                .unwrap()
                .steps[0]
                .along,
            Direction::plus(Axis::Y)
        );
        assert!(said(&board, Level::Warning).is_empty());
        assert_eq!(said(&board, Level::Note), [GLUED]);

        let bolts = timbers(480, 48, 6144, wood, vec![set("held-by", "bolts")]);
        assert_eq!(
            resolved(&bolts),
            (
                inches_64(bolted),
                "thickness".to_owned(),
                "bolts".to_owned()
            )
        );
        let wide = timbers(480, 48, 6144, wood, vec![set("across", "width")]);
        assert_eq!(
            resolved(&wide),
            (inches_64(4800), "width".to_owned(), "glue".to_owned())
        );
        let short = timbers(
            480,
            48,
            6144,
            wood,
            vec![kerf_core::Setting::new(
                "length",
                Value::Length(inches_64(192)),
            )],
        );
        assert_eq!(
            said(&short, Level::Warning),
            [
                "The scarf is 3\" long. To come near the strength of the wood, the Wood Handbook \
              asks a glued scarf in solid wood for a glued face at least 10 times the timbers' \
              section, a scarf 7 1/2\" long here: make it longer."
            ]
        );
    }
}

/// A 1/2 in plywood strip 4 in wide: glued across its thickness, 8 x 1/2 =
/// 4 in, a growth of 4 in3; across its width, 8 x 4 = 32 in.
#[test]
fn a_plywood_strip_is_glued_eight_times_its_thickness() {
    let document = case("a scarf in plywood strips");
    let derived = derive(&document, &Registry::builtin());
    assert_eq!(
        resolved(&document),
        (inches_64(256), "thickness".to_owned(), "glue".to_owned())
    );
    assert_eq!(derived.parts[&LEFT].blank.length, inches_64(32 * 64));
    loses(&derived, LEFT, 4.0);
    loses(&derived, RIGHT, 4.0);
    assert!(said(&document, Level::Warning).is_empty());
    let wide = timbers(
        256,
        32,
        3072,
        SpeciesKind::Panel,
        vec![set("across", "width")],
    );
    assert_eq!(
        resolved(&wide),
        (inches_64(32 * 64), "width".to_owned(), "glue".to_owned())
    );
    let short = timbers(
        256,
        32,
        3072,
        SpeciesKind::Panel,
        vec![kerf_core::Setting::new(
            "length",
            Value::Length(inches_64(128)),
        )],
    );
    assert_eq!(
        said(&short, Level::Warning),
        [
            "The scarf is 2\" long. The Wood Handbook gives a slope of 1 in 8 as typical for a \
          structural scarf in plywood, 4\" here: make it longer, or glue it only where it carries \
          little."
        ]
    );
}

/// A scarf shorter than the timbers are deep is no longer refused: it is
/// warned of, as any short scarf is.
#[test]
fn a_steep_scarf_fits_and_is_warned_of() {
    let document = case("a scarf a quarter as long as the timbers are deep");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    assert_eq!(said(&document, Level::Warning).len(), 1);
}

/// A scarf 1/64 in long across a timber 14 in deep, plain and nibbed, is
/// only a short scarf: it fits and is warned of, and is not refused for a
/// shape Kerf could not build. Its slope is 896 times as steep as it is
/// long; carried past the timber by whole steps of its half length, 1/128
/// in along, it would rise 7 in a step and leave the grid.
#[test]
fn the_shortest_scarf_across_a_deep_timber_is_built() {
    for settings in [vec![], vec![nibbed()]] {
        let mut settings = settings;
        settings.push(set("across", "width"));
        settings.push(kerf_core::Setting::new(
            "length",
            Value::Length(inches_64(1)),
        ));
        let document = timbers(896, 256, 1536, SpeciesKind::Hardwood, settings);
        let derived = derive(&document, &Registry::builtin());
        let joint = &derived.joints[&document.joints()[0].id];
        assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
        assert!(!said(&document, Level::Warning).is_empty());
    }
}

/// With nothing set, a scarf between ordinary boards and timbers, 3/4 to 8
/// in thick and 3 1/2 to 12 in wide, 8 ft long, in softwood or hardwood,
/// plain or nibbed, has no refusal and no warning.
#[test]
fn a_default_scarf_never_warns() {
    for wood in [SpeciesKind::Softwood, SpeciesKind::Hardwood] {
        for thickness in [48, 96, 224, 352, 512] {
            for width in [224, 352, 480, 608, 736] {
                for nibs in [false, true] {
                    let document = timbers(
                        width,
                        thickness,
                        96 * 64,
                        wood,
                        vec![kerf_core::Setting::new("nibs", Value::Toggle(nibs))],
                    );
                    let derived = derive(&document, &Registry::builtin());
                    let joint = &derived.joints[&document.joints()[0].id];
                    assert_eq!(
                        joint.state,
                        JointState::Fits,
                        "{width} by {thickness}, {wood:?}, nibs {nibs}: {:?}",
                        joint.findings
                    );
                    assert!(
                        joint
                            .findings
                            .iter()
                            .all(|finding| finding.level == Level::Note),
                        "{width} by {thickness}, {wood:?}, nibs {nibs}: {:?}",
                        joint.findings
                    );
                }
            }
        }
    }
}
