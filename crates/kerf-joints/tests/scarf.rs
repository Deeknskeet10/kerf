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
//! 60 in, their width up the world's Z. Left's own Z is the world's X, its
//! X the world's Z (up) and its Y, Z x X, the world's -Y... in its own
//! frame its box is x from -3 to 3 in (the width, up), y from -2 to 2 in,
//! z from 0 to 30 in; its end at the joint is its top end, z = 30 in.
//!
//! # The plain scarf, the picture
//!
//! The made-up wood is a hardwood: Tredgold's bolted scarf is 3 times the
//! depth across the slope. The slope runs across the width, 6 in: 18 in
//! long, already on the 1/16 in grid. Each timber's share is 9 in. The
//! slope runs from the end of Right's wedge, 9 in inside Left's end at the
//! bottom of the width (x = -3 in in Left's frame), through the joint line
//! at the middle, x = 0, to the end of Left's wedge, 9 in past Left's end
//! at x = 3 in: Left keeps its wedge on its upper face.
//!
//! Left grows 9 in past its top end and keeps above the slope there: a
//! triangle with legs 9 in along and 3 in up, 13 1/2 in2, 4 in across, 54
//! in3. The growth is 9 x 6 x 4 = 216 in3, so 216 - 54 = 162 in3 of it is
//! cut away. Within its stored box Left loses Right's wedge, below the
//! slope: a triangle with legs 9 in and 3 in, 54 in3. Left loses 162 + 54 =
//! 216 in3 of its blank, and is cut 39 in long. Right, the same turned
//! half round, loses 216 in3 and is cut 39 in long. Left lifts away up its
//! own +X, the 6 in depth.
//!
//! # The nibbed scarf
//!
//! With indents Tredgold's figure is 2 times the depth: 12 in, a share of
//! 6 in. Each nib is a sixth of 6 in, 1 in. The slope runs from 5 in up at
//! 6 in inside Left's end, through 3 in up at the joint line, to 1 in up at
//! 6 in past it, measured down from Left's upper face. Right's wedge in Left is the trapezoid with sides 1 in and
//! 3 in, 6 in apart: 12 in2, 48 in3. Left keeps past its end the trapezoid
//! with sides 3 in and 1 in: 48 in3 of a 144 in3 growth. Left loses 144 -
//! 48 + 48 = 144 in3 and is cut 36 in long.
//!
//! # In softwood, across the thickness
//!
//! Across the thickness, 4 in, a hardwood's scarf is 12 in: shares of 6
//! in, the slope from 4 in to 2 in to nothing. Left keeps past its end a
//! triangle of 6 x 2 / 2 = 6 in2, 6 in across: 36 in3 of a 6 x 4 x 6 =
//! 144 in3 growth, and loses Right's wedge, 36 in3: 144 in3 in all.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Direction, Document, Face, PartId, SpeciesKind, Value};
use kerf_geom::{Solid, Volume, measure, part_blank};
use kerf_joints::made_up::{inches_64, joined, lying, part_at, plus, stock};
use kerf_joints::{Derived, JointKind, JointState, Level, Registry, Scarf, Step, derive};

const LEFT: PartId = PartId::new(1);
const RIGHT: PartId = PartId::new(2);
const CUBIC_INCH_MM3: f64 = 16_387.064; // not a length: a volume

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

#[test]
fn a_plain_scarf_is_three_times_the_depth_and_grows_each_timber_by_half() {
    let document = case("two 4x6 beams scarfed across their depth");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("length"), Some(inches_64(18 * 64)));
    assert_eq!(values.choice("across"), Some("width"));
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
    assert_eq!(
        said(&document, Level::Note),
        [
            "A scarf does not hold itself together: bolt or strap it through, or glue it. Kerf \
          does not draw the bolts."
        ]
    );
}

#[test]
fn a_nibbed_scarf_is_twice_the_depth_with_nibs_a_sixth_deep() {
    let document = case("two 4x6 beams, nibbed");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("length"), Some(inches_64(12 * 64)));
    assert_eq!(values.length("nib"), Some(inches_64(64)));
    assert_eq!(derived.parts[&LEFT].blank.length, inches_64(36 * 64));
    loses(&derived, LEFT, 144.0);
    loses(&derived, RIGHT, 144.0);
    assert!(said(&document, Level::Warning).is_empty());
}

#[test]
fn across_the_thickness_the_scarf_follows_the_thickness() {
    let document = case("across the thickness");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("length"), Some(inches_64(12 * 64)));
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
    loses(&derived, LEFT, 144.0);
    assert_eq!(
        joint.result.as_ref().unwrap().steps[0].along,
        Direction::minus(Axis::X)
    );
}

/// 6 in deep in softwood: 6 x 6 = 36 in; nibbed, 4 x 6 = 24 in. A
/// softwood scarf of a hardwood's 18 in is warned of in Tredgold's words.
#[test]
fn a_softwood_scarf_is_six_times_the_depth_and_a_short_one_is_warned_of() {
    let plain = timbers(384, 256, 3072, SpeciesKind::Softwood, Vec::new());
    let derived = derive(&plain, &Registry::builtin());
    let values = derived.joints[&plain.joints()[0].id]
        .values
        .clone()
        .unwrap();
    assert_eq!(values.length("length"), Some(inches_64(36 * 64)));
    let nibbed = timbers(
        384,
        256,
        3072,
        SpeciesKind::Softwood,
        vec![kerf_core::Setting::new("nibs", Value::Toggle(true))],
    );
    let derived = derive(&nibbed, &Registry::builtin());
    let values = derived.joints[&nibbed.joints()[0].id]
        .values
        .clone()
        .unwrap();
    assert_eq!(values.length("length"), Some(inches_64(24 * 64)));
    let short = timbers(
        384,
        256,
        3072,
        SpeciesKind::Softwood,
        vec![kerf_core::Setting::new(
            "length",
            Value::Length(inches_64(18 * 64)),
        )],
    );
    assert_eq!(
        said(&short, Level::Warning),
        [
            "The scarf is 18\" long. Tredgold makes a bolted scarf 3 times the depth of the beam \
          in a hardwood and 6 times in a softwood, 36\" here: make it longer."
        ]
    );
}

/// With nothing set, a scarf between ordinary timbers, 1 1/2 to 8 in thick
/// and 3 1/2 to 12 in wide, 8 ft long, in softwood or hardwood, plain or
/// nibbed, has no refusal and no warning.
#[test]
fn a_default_scarf_never_warns() {
    for wood in [SpeciesKind::Softwood, SpeciesKind::Hardwood] {
        for thickness in [96, 224, 352, 512] {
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
