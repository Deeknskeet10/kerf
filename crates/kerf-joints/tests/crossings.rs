// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The half lap's crossings with one part notched or with shoulders,
//! worked by hand: the cross-lap housing, the shouldered cross lap and the
//! cog, each the picture of its entry.
//!
//! One cubic inch is 25,400,000^3 nm3, 16,387.064 mm3. Each pair of
//! timbers crosses in the middle of each other, the first along the
//! world's X and the second along Y.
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
//! # The cog
//!
//! An upper beam 3 in thick and 6 in deep, on edge, from z = 5 to 11 in,
//! across a lower beam 4 in thick and 6 in deep from z = 0 to 6 in: they
//! overlap 1 in. The upper is first and is notched from below; its mouth
//! is the lower's 4 in less a shoulder of 1/2 in each side, 3 in, centred
//! on the lower. The upper loses the mouth across its own 3 in, 1 in deep:
//! 3 x 3 x 1 = 9 in3. The lower is cut back at each side by the shoulder,
//! 1/2 in, across the upper's 3 in and 1 in deep: 2 x 1/2 x 3 x 1 = 3 in3,
//! leaving the cog 3 in wide. 9 + 3 = 12 in3, the 4 x 3 x 1 of the
//! crossing. The upper comes away up, 1 in.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, Face, Length, PartId};
use kerf_geom::{Solid, Volume, measure, part_blank};
use kerf_joints::{Derived, HalfLap, JointKind, JointState, Registry, Step, derive};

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
fn a_cog_drops_the_upper_beam_over_a_cog_in_the_lower() {
    let document = picture("Cog");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(
        values.length("mouth-first"),
        Some(Length::from_nm(76_200_000))
    );
    assert!(!values.get("mouth-second").unwrap().applies);
    loses(&derived, ONE, 9.0);
    loses(&derived, OTHER, 3.0);
    assert_eq!(
        joint.result.as_ref().unwrap().steps,
        [Step {
            moves: 0,
            // The upper beam lies on edge along X, its own X up.
            along: Face::Right.outward(),
            travel: Length::from_nm(25_400_000),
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
