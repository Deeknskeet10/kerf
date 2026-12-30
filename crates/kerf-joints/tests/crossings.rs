// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The half lap's crossings with one part notched or with shoulders,
//! worked by hand: the cross-lap housing, the shouldered cross lap and the
//! cog, each the picture of its entry.
//!
//! One cubic inch is 25,400,000^3 nm3, 16,387.064 mm3. Each pair of
//! timbers crosses in the middle of each other, the first along the
//! world's X and the second along Y, but for the cogged joint (below).
//!
//! # The cross-lap housing
//!
//! A beam 4 in thick and 6 in deep, on edge, from z = 0 to 6 in; a joist 2
//! in thick and 6 in deep across it, from z = 4 1/2 to 10 1/2 in. The beam
//! is first and is notched; the joist is let into it whole. They overlap
//! 1 1/2 in along Z, so the notch is the joist's 2 in across the beam's
//! whole 4 in, 1 1/2 in deep: 2 x 4 x 1 1/2 = 12 in3 out of the beam, and
//! nothing out of the joist. The beam comes away down, 1 1/2 in.
//!
//! # The shouldered cross lap
//!
//! Two 4 in squares lying flat and flush, z = 0 to 4 in. Each shoulder is
//! an eighth of 4 in, 1/2 in, so each mouth is 3 in wide, centred. The
//! depth plane is at half, 2 in. The crossing is 4 x 4 in seen from above,
//! and the mouths cross in a 3 x 3 in square in its middle. The first part
//! loses:
//!
//! - inside the mouths, above the plane: 3 x 3 x 2 = 18 in3;
//! - beyond the second's mouth along the first's width, over the whole 4
//!   in band: on each side a trapezoid between the mouth's edge, 3 in long,
//!   and the first's side, 4 in long, 1/2 in apart, (3 + 4) / 2 x 1/2 =
//!   1 3/4 in2; two of them, 3 1/2 in2, times 4 in, 14 in3.
//!
//! 32 in3 in all; the second loses the same by the same count, and the two
//! together are the 64 in3 of the crossing.
//!
//! # The cogged joint
//!
//! Turned for the library's camera, the first along the world's Y and the
//! second along X. The first part, 3 in thick and 6 in deep, on edge, from
//! z = 4 1/2 to 10 1/2 in, crosses the second, 4 in thick and 6 in deep
//! from z = 0 to 6 in: they overlap 1 1/2 in, a quarter of the first's 6
//! in and so not warned of. The first is notched from below; its mouth is
//! the second's 4 in less a shoulder of 1/2 in each side, 3 in, centred on
//! the second. The first loses the mouth across its own 3 in, 1 1/2 in
//! deep: 3 x 3 x 1 1/2 = 13 1/2 in3. The second is cut back at each side by
//! the shoulder, 1/2 in, across the first's 3 in and 1 1/2 in deep: 2 x 1/2
//! x 3 x 1 1/2 = 4 1/2 in3, leaving the cog 3 in wide. 13 1/2 + 4 1/2 = 18
//! in3, the 4 x 3 x 1 1/2 of the crossing. The first comes away up, 1 1/2
//! in.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Document, Face, Length, PartId, Point3, Setting, Value};
use kerf_geom::{Solid, Volume, measure, part_blank};
use kerf_joints::made_up::{inches_64, joined, lying, part_at, plus, stock};
use kerf_joints::{Derived, HalfLap, JointKind, JointState, Level, Registry, Step, derive};

const ONE: PartId = PartId::new(1);
const OTHER: PartId = PartId::new(2);
const CUBIC_INCH_MM3: f64 = 16_387.064; // not a length: a volume

fn picture(name: &str) -> Document {
    let variant = HalfLap
        .variants()
        .into_iter()
        .find(|variant| variant.name == name)
        .unwrap();
    HalfLap.cases()[variant.case].document.clone()
}

fn removed(derived: &Derived, part: PartId) -> Volume {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    measure(&blank)
        .unwrap()
        .volume
        .less(measure(&shaped.solid).unwrap().volume)
}

fn loses(
    derived: &Derived,
    part: PartId,
    cubic_inches: f64, // not a length: a volume
) {
    let found = removed(derived, part);
    assert!(
        found.equals(Volume::from_mm3(cubic_inches * CUBIC_INCH_MM3)),
        "{part} loses {found:?}, not {cubic_inches} in3"
    );
}

#[test]
fn a_cross_lap_housing_notches_the_beam_alone() {
    let document = picture("Cross-lap housing");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.choice("notched"), Some("first"));
    assert!(!values.get("depth").unwrap().applies);
    assert!(!values.get("mouth-first").unwrap().applies);
    loses(&derived, ONE, 12.0);
    loses(&derived, OTHER, 0.0);
    assert!(derived.parts[&OTHER].features.is_empty());
    let steps = &joint.result.as_ref().unwrap().steps;
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].moves, 0);
    assert_eq!(steps[0].travel, Length::from_nm(38_100_000));
}

#[test]
fn a_shouldered_cross_lap_divides_the_corners_on_the_diagonals() {
    let document = picture("Shouldered cross lap");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    // 4 in less 1/2 in each side.
    assert_eq!(
        values.length("mouth-first"),
        Some(Length::from_nm(76_200_000))
    );
    assert_eq!(
        values.length("mouth-second"),
        Some(Length::from_nm(76_200_000))
    );
    assert!(values.get("mouth-first").unwrap().applies);
    loses(&derived, ONE, 32.0);
    loses(&derived, OTHER, 32.0);
    // Each loses its share inside the mouths and two shoulders beyond.
    assert_eq!(derived.parts[&ONE].features.len(), 3);
    assert_eq!(derived.parts[&OTHER].features.len(), 3);
}

#[test]
fn a_cogged_joint_drops_the_first_part_over_a_cog_in_the_second() {
    let document = picture("Cogged joint");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(
        values.length("mouth-first"),
        Some(Length::from_nm(76_200_000))
    );
    assert!(!values.get("mouth-second").unwrap().applies);
    loses(&derived, ONE, 13.5);
    loses(&derived, OTHER, 4.5);
    assert_eq!(
        joint.result.as_ref().unwrap().steps,
        [Step {
            moves: 0,
            // The first lies on edge along Y, its own X up.
            along: Face::Right.outward(),
            travel: Length::from_nm(38_100_000),
        }]
    );
}

#[test]
fn a_plain_cross_lap_is_cut_as_before() {
    // With nothing set the crossing's settings are a cross lap's, and the
    // cut is milestone 2's: one box out of each part.
    let document = HalfLap.cases()[9].document.clone();
    let derived = derive(&document, &Registry::builtin());
    let values = derived.joints[&document.joints()[0].id]
        .values
        .clone()
        .unwrap();
    assert_eq!(values.choice("notched"), Some("both"));
    assert_eq!(values.toggle("shoulders"), Some(false));
    for part in [ONE, OTHER] {
        assert_eq!(derived.parts[&part].features.len(), 1);
    }
}

/// Two timbers on edge crossing in the middle of each other, 24 in long:
/// the first, "Beam", along the world's X with its bottom at z = 0; the
/// second, "Joist", along Y with its bottom `z` sixty-fourths up. The
/// stocks are `[depth, thickness]` in sixty-fourths.
fn on_edge(stocks: [[i64; 2]; 2], z: i64, settings: Vec<Setting>) -> Document {
    let beam = stock("beam", inches_64(stocks[0][0]), inches_64(stocks[0][1]));
    let joist = stock("joist", inches_64(stocks[1][0]), inches_64(stocks[1][1]));
    let along_x = lying(plus(Axis::Z), plus(Axis::X)).unwrap();
    let along_y = lying(plus(Axis::Z), plus(Axis::Y)).unwrap();
    // Each centred on the other's middle, 12 in along: an even count of
    // sixty-fourths halves exactly.
    let parts = vec![
        part_at(
            1,
            "Beam",
            &beam,
            inches_64(1536),
            along_x,
            Point3::new(
                Length::ZERO,
                inches_64(768 - stocks[0][1] / 2),
                Length::ZERO,
            ),
        ),
        part_at(
            2,
            "Joist",
            &joist,
            inches_64(1536),
            along_y,
            Point3::new(
                inches_64(768 - stocks[1][1] / 2),
                Length::ZERO,
                inches_64(z),
            ),
        ),
    ];
    let stocks = vec![beam, joist];
    joined(&HalfLap, stocks, parts, settings).unwrap()
}

fn warnings(document: &Document) -> Vec<String> {
    let derived = derive(document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    joint
        .findings
        .iter()
        .filter(|finding| finding.level == Level::Warning)
        .map(|finding| finding.says.show(document))
        .collect()
}

fn notched_first() -> Setting {
    Setting::new("notched", Value::Choice("first".to_owned()))
}

/// A 2 by 5 in joist with its bottom 1 1/2 in up, across a 4 by 6 in beam
/// notched alone: they overlap 6 - 1 1/2 = 4 1/2 in, and the notch in the
/// beam is that deep, more than a quarter of its 6 in, 1 1/2 in. Moved to
/// overlap 1 1/2 in, its bottom 4 1/2 in up, the notch is a quarter and
/// nothing is said.
#[test]
fn a_notch_in_one_part_deeper_than_a_quarter_of_it_is_warned_of() {
    let deep = on_edge([[384, 256], [320, 128]], 96, vec![notched_first()]);
    assert_eq!(
        warnings(&deep),
        [
            "The notch in Beam is 4 1/2\" deep, more than a quarter of the 6\" depth of Beam: \
             notch both timbers, half the depth from each, or move them to overlap less."
        ]
    );
    let shallow = on_edge([[384, 256], [320, 128]], 288, vec![notched_first()]);
    assert!(warnings(&shallow).is_empty());
}

/// Two dividers 3/4 in thick and 3 in deep on edge, flush, with
/// shoulders: an eighth of 3/4 in is 3/32 in, which rounds down to 1/16
/// in, so the shoulder is the least, 1/8 in, and each notch is 3/4 - 2 x
/// 1/8 = 1/2 in wide. Set to 5/8 in, a notch leaves shoulders of (3/4 -
/// 5/8) / 2 = 1/16 in.
#[test]
fn a_shoulder_is_never_a_sixteenth_in_three_quarter_stock() {
    let shoulders = || Setting::new("shoulders", Value::Toggle(true));
    let document = on_edge([[192, 48], [192, 48]], 0, vec![shoulders()]);
    let derived = derive(&document, &Registry::builtin());
    let values = derived.joints[&document.joints()[0].id]
        .values
        .clone()
        .unwrap();
    assert_eq!(values.length("mouth-first"), Some(inches_64(32)));
    assert_eq!(values.length("mouth-second"), Some(inches_64(32)));
    assert!(warnings(&document).is_empty());
    let thin = on_edge(
        [[192, 48], [192, 48]],
        0,
        vec![
            shoulders(),
            Setting::new("mouth-first", Value::Length(inches_64(40))),
        ],
    );
    assert_eq!(
        warnings(&thin),
        [
            "The notch in Beam leaves Beam shoulders only 1/16\" wide beside it, less than 1/8\": \
             slivers that thin break off. Make the notch narrower."
        ]
    );
}

/// The three entries' settings with nothing else set, at ordinary sizes,
/// fit and warn of nothing: timbers 1/4, 3/8, 1/2, 3/4, 1 1/2, 3 1/2, 4 and
/// 6 in thick and 6 in deep on edge, crossing, each pair either flush (the
/// shouldered cross lap) or overlapping a quarter of the first's 6 in, 1
/// 1/2 in (the cross-lap housing and the cogged joint).
#[test]
fn the_entries_say_nothing_at_ordinary_sizes() {
    let thick = [16, 24, 32, 48, 96, 224, 256, 384];
    let mut failures = Vec::new();
    for variant in HalfLap.variants() {
        let flush = variant
            .settings
            .iter()
            .all(|setting| setting.key != "notched");
        for one in thick {
            for other in thick {
                let z = if flush { 0 } else { 288 };
                let document = on_edge([[384, one], [384, other]], z, variant.settings.clone());
                let said = warnings(&document);
                if !said.is_empty() {
                    failures.push(format!("{} {one}/64 x {other}/64: {said:?}", variant.name));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
