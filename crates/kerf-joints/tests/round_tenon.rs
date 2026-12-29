// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The round tenon, worked by hand.
//!
//! A chair's stretcher 1 1/4 in square and 16 in long, its bottom end
//! against the right face of a leg 1 3/4 in square and 18 in tall, its
//! upper side 8 in up: the leg's right face is at x = 7/8 in, and the
//! stretcher runs from 6 3/4 to 8 in up, its middle at 7 3/8 in up and
//! y = 0.
//!
//! The tenon is half the smaller of the parts' sides across, 1 1/4 / 2 =
//! 5/8 in, which is already a whole sixteenth; three quarters of the leg's
//! 1 3/4 in deep, 1 5/16 in. Its round is the outline ADR 0022 gives for a
//! radius of 5/16 in, whose area A is `round_area`'s. It runs from the
//! shoulder at x = 7/8 in to x = 7/8 - 1 5/16 = -7/16 in.
//!
//! The stretcher grows 1 5/16 in, 1 5/16 x 1 1/4 x 1 1/4 = 2.05078125 in3,
//! and keeps the round, 1 5/16 A: it loses 2.05078125 - 1.3125 A in3. The
//! leg loses the round mortise, 1.3125 A in3.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, PartId};
use kerf_geom::{Solid, Volume, measure, part_blank, round_area};
use kerf_joints::made_up::inches_64;
use kerf_joints::{Derived, JointKind, JointState, Registry, RoundTenon, derive};

const RAIL: PartId = PartId::new(1);
const POST: PartId = PartId::new(2);

type CubicInches = f64; // not a length: a volume
type SquareInches = f64; // not a length: an area

fn in3(cubic_inches: CubicInches) -> Volume {
    Volume::from_mm3(cubic_inches * 16_387.064)
}

/// The round's area for a radius of 5/16 in, in square inches.
fn area() -> SquareInches {
    #[expect(clippy::cast_precision_loss, reason = "a small exact area")]
    let nm2 = round_area(inches_64(20)) as f64; // not a length: an area
    nm2 / (25_400_000.0_f64 * 25_400_000.0) // not a length: an area
}

fn removed(derived: &Derived, part: PartId) -> Volume {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    measure(&blank)
        .unwrap()
        .volume
        .less(measure(&shaped.solid).unwrap().volume)
}

fn case(name: &str) -> Document {
    RoundTenon
        .cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("no case \"{name}\""))
        .document
}

#[test]
fn a_stretchers_round_tenon_goes_three_quarters_into_the_leg() {
    let document = case("a chair's stretcher into its leg");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("diameter"), Some(inches_64(40)));
    assert_eq!(values.length("length"), Some(inches_64(84)));

    let a = area();
    assert!(removed(&derived, RAIL).equals(in3(2.050_781_25 - 1.3125 * a)));
    assert!(removed(&derived, POST).equals(in3(1.3125 * a)));

    // In the stretcher's own frame, centred on its section with its
    // bottom end at z = 0, the tenon reaches 1 5/16 in past that end.
    let rail = derived.parts[&RAIL].solid.bounds().unwrap();
    assert_eq!(rail.min.z, inches_64(-84));
    let result = joint.result.as_ref().unwrap();
    assert!(result.accessories.is_empty());
    assert_eq!(result.steps.len(), 1);
    assert_eq!(result.steps[0].travel, inches_64(84));
}

#[test]
fn nothing_about_a_round_tenon_is_handed() {
    let document = case("a chair's stretcher into its leg");
    let joint = &document.joints()[0];
    assert_eq!(RoundTenon.mirrored(joint), joint.settings);
    assert_eq!(RoundTenon.rules(), 1);
    assert_eq!(RoundTenon.key(), "round-tenon");
}

/// What a case's joint says, warnings only, with `settings` set.
fn warnings(name: &str, settings: &[(&str, kerf_core::Value)]) -> Vec<String> {
    let mut contents = case(name).contents().clone();
    for (key, value) in settings {
        contents.joints[0]
            .settings
            .push(kerf_core::Setting::new(*key, value.clone()));
    }
    let document = Document::new(contents).unwrap();
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    joint
        .findings
        .iter()
        .filter(|finding| finding.level == kerf_joints::Level::Warning)
        .map(|finding| finding.says.show(&document))
        .collect()
}

/// A stretcher 3/4 in square into a leg 1 1/8 in square: three quarters
/// of 1 1/8 in is 27/32 in, 13/16 in rounded down, which would leave 5/16
/// in behind the hole, under 3/8 in. The default is the shorter of that
/// and 1 1/8 - 3/8 = 3/4 in: 3/4 in, leaving 3/8 in, and no warning. The
/// tenon is half of 3/4 in, 3/8 in across.
#[test]
fn a_shallow_leg_keeps_three_eighths_behind_its_hole() {
    let name = "a thin stretcher into a thin leg";
    let document = case(name);
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("diameter"), Some(inches_64(24)));
    assert_eq!(values.length("length"), Some(inches_64(48)));
    assert_eq!(warnings(name, &[]), Vec::<String>::new());
}

/// The chair's tenon set 1 1/2 in long into the 1 3/4 in leg: 1/4 in left
/// behind the hole.
#[test]
fn too_little_behind_the_hole_is_warned_about() {
    assert_eq!(
        warnings(
            "a chair's stretcher into its leg",
            &[("length", kerf_core::Value::Length(inches_64(96)))]
        ),
        vec![
            "Only 1/4\" of Post is left behind the mortise: leave at least 3/8\" there. Make \
             the tenon shorter."
                .to_owned()
        ]
    );
}

/// The chair's stretcher level with the top of its leg: its 5/8 in tenon
/// is centred 5/8 in below the top, so its hole comes to 5/8 - 5/16 = 5/16
/// in of it, short grain under 3/8 in.
#[test]
fn a_hole_near_the_end_of_the_leg_is_warned_about() {
    assert_eq!(
        warnings("a chair's stretcher at the top of its leg", &[]),
        vec![
            "Only 5/16\" of Post is left between the mortise and its end, short grain that can \
             split out: leave at least 3/8\". Move Rail further from the end of Post, or make the \
             tenon thinner."
                .to_owned()
        ]
    );
}
