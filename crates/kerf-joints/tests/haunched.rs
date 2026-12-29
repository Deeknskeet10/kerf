// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The haunched tenon, the mortise and tenon's entry, worked by hand.
//!
//! A door's top rail, 2 1/2 by 3/4 in and 6 in long, on edge with its
//! bottom end against the right edge of its stile, the same stock, 10 in
//! tall, the rail's upper edge level with the stile's top and their faces
//! level.
//!
//! The tenon is a third of 3/4 in thick, 1/4 in; half the rail's 2 1/2 in
//! wide, 1 1/4 in; set back (2 1/2 - 1 1/4) / 2 = 5/8 in from the rail's
//! upper edge; and five times its thickness long, 1 1/4 in, which is less
//! than three quarters of the stile's 2 1/2 in. The groove a groove in the
//! stile's edge would be is half its 3/4 in, 3/8 in, so the haunch is 3/8
//! - 1/64 = 23/64 in long: 5/8 in wide, 1/4 in thick.
//!
//! The rail grows 1 1/4 in: 1 1/4 x 2 1/2 x 3/4 = 2.34375 in3. It keeps the
//! tenon, 1 1/4 x 1 1/4 x 1/4 = 0.390625 in3, and the haunch, 5/8 x 23/64
//! x 1/4 = 0.05615234375 in3, and loses 2.34375 - 0.390625 -
//! 0.05615234375 = 1.89697265625 in3. The stile loses the mortise, 0.390625
//! in3, and the haunch's notch, open at its top, 0.05615234375 in3:
//! 0.44677734375 in3.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, PartId};
use kerf_geom::{Solid, Volume, measure, part_blank};
use kerf_joints::made_up::inches_64;
use kerf_joints::{Derived, JointKind, JointState, MortiseAndTenon, Registry, derive};

const RAIL: PartId = PartId::new(1);
const STILE: PartId = PartId::new(2);

fn case(name: &str) -> Document {
    MortiseAndTenon
        .cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("no case \"{name}\""))
        .document
}

fn removed(derived: &Derived, part: PartId) -> Volume {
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

#[test]
fn a_haunch_fills_the_set_back_and_the_stile_is_notched_for_it() {
    let document = case("a door's rail into its stile at the top, a haunched tenon");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.toggle("haunched"), Some(true));
    assert_eq!(values.length("haunch-length"), Some(inches_64(23)));
    assert_eq!(values.length("set-back"), Some(inches_64(40)));
    assert_eq!(values.length("length"), Some(inches_64(80)));
    let labels: Vec<&str> = derived.parts[&RAIL]
        .features
        .iter()
        .map(|feature| feature.piece.label)
        .collect();
    assert!(labels.contains(&"haunch"), "{labels:?}");
    assert!(removed(&derived, RAIL).equals(in3(1.896_972_656_25)));
    assert!(removed(&derived, STILE).equals(in3(0.446_777_343_75)));
}

/// The entry is the kind's, with the haunch on; a joint without the
/// setting is cut as it always was, with no haunch and no notch.
#[test]
fn the_haunched_tenon_is_an_entry_and_old_joints_are_cut_as_before() {
    let entries = MortiseAndTenon.variants();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "Haunched tenon");
    assert_eq!(MortiseAndTenon.rules(), 1);
    for case in MortiseAndTenon.cases() {
        if case.name.contains("haunch") {
            continue;
        }
        let derived = derive(&case.document, &Registry::builtin());
        for part in derived.parts.values() {
            assert!(
                part.features
                    .iter()
                    .all(|feature| !feature.piece.label.contains("haunch")),
                "{}",
                case.name
            );
        }
    }
}

/// An apron 4 by 3/4 in into a leg 1 3/4 in square, level with its top.
/// The rail meets a broad face of the leg, as wide as it is thick, so the
/// groove the groove kind works out there is a third of the leg, 1 3/4 / 3
/// = 0.583 in, rounded down to 1/16 in, 9/16 in. The haunch is held to a
/// groove of 3/8 in, Kerf's own cap, and is 3/8 - 1/64 = 23/64 in long, as
/// in the door's stile, not 9/16 - 1/64 = 35/64 in.
#[test]
fn a_haunch_in_a_leg_fills_a_groove_of_at_most_three_eighths() {
    let document = case("an apron into a leg at its top, a haunched tenon");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("haunch-length"), Some(inches_64(23)));
}
