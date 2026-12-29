// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The nuki, worked by hand.
//!
//! A post 3 1/2 in square and 30 in tall stands on the floor about the
//! Z axis, x and y from -1 3/4 to 1 3/4 in. A nuki 3 by 3/4 in and 24 in
//! long runs through it along X, on edge, from x = -12 to 12 in, y from
//! -3/8 to 3/8 in, its underside 12 in up and its top 15 in up.
//!
//! The notch is an eighth of the nuki's 3 in height, 3/8 in, under the nuki
//! over the post's width, x from -1 3/4 to 1 3/4 in: it loses 3 1/2 x 3/8
//! x 3/4 = 0.984375 in3. The wedge is over the nuki, driven along +X: its
//! thin end at x = 1 3/4 in is 3/8 + 1/16 = 7/16 in thick, and over the
//! post's 3 1/2 in it thickens at the TFEC's 1 in 12 by 3 1/2 / 12 in,
//! 88,900,000 / 12 nm to the nearest nanometre, r = 7,408,333 nm. So the mortise's top runs from
//! 15 7/16 + r in up at x = -1 3/4 in down to 15 7/16 in up at x = 1 3/4
//! in, and its floor is the notch's top, 12 3/8 in up.
//!
//! The post loses the mortise inside it, 3/4 in thick: 3 1/2 x (15 7/16 -
//! 12 3/8) plus the triangle 1/2 x 3 1/2 x r, so 0.75 x (10.71875 + 1.75
//! r) = 8.0390625 + 1.3125 r in3. The wedge fills what the notched nuki
//! leaves of it: 3/4 x 3 1/2 x (7/16 + 7/16 + r) / 2 = 1.1484375 + 1.3125
//! r in3. Taken apart, the nuki goes up 3/8 in, then out along -X until its
//! end at x = 12 in is past the post's face at x = -1 3/4 in: 13 3/4 in.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, PartId, Setting, Value};
use kerf_geom::{Solid, Stance, Volume, measure, part_blank};
use kerf_joints::made_up::inches_64;
use kerf_joints::{Derived, JointKind, JointState, Nuki, Registry, Size, Source, derive};

const NUKI: PartId = PartId::new(1);
const POST: PartId = PartId::new(2);

/// The note on the wedge, as the joint gives it.
const WEDGE_NOTE: &str = "Note: The wedge is listed as a blank to cut, 1\" longer than Post is \
     wide: drive it home over Nuki and saw its ends off flush with the faces of Post.";

type CubicInches = f64; // not a length: a volume
type Inches = f64; // not a length: worked by hand, compared through `in3`

fn in3(cubic_inches: CubicInches) -> Volume {
    Volume::from_mm3(cubic_inches * 16_387.064)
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
    Nuki.cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("no case \"{name}\""))
        .document
}

#[test]
fn the_wedge_holds_the_notched_nuki_down_in_its_mortise() {
    let document = case("a nuki through a post");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    // One note, on the wedge to cut long, and nothing else.
    let said: Vec<String> = joint
        .findings
        .iter()
        .map(|finding| format!("{:?}: {}", finding.level, finding.says.show(&document)))
        .collect();
    assert_eq!(said, vec![WEDGE_NOTE.to_owned()]);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("notch"), Some(inches_64(24)));
    assert_eq!(values.length("wedge-room"), Some(inches_64(28)));
    assert_eq!(values.slope("wedge-taper"), Some((1, 12)));

    let r: Inches = 7_408_333.0 / 25_400_000.0;
    assert!(removed(&derived, NUKI).equals(in3(0.984_375)));
    assert!(removed(&derived, POST).equals(in3(8.039_062_5 + 1.3125 * r)));

    let result = joint.result.as_ref().unwrap();
    assert_eq!(result.steps.len(), 2);
    let nuki = result.steps[0].moves;
    assert_eq!(result.steps[1].moves, nuki);
    assert_eq!(result.steps[0].travel, inches_64(24));
    assert_eq!(result.steps[1].travel, inches_64(880));

    assert_eq!(result.accessories.len(), 1);
    let wedge = &result.accessories[0];
    assert_eq!(wedge.label, "wedge");
    assert_eq!(wedge.source, Source::Made);
    assert!(wedge.locks);
    assert_eq!(wedge.within, 1 - nuki);
    assert_eq!(wedge.travel, inches_64(224));
    assert_eq!(
        wedge.size,
        // At its head the wedge is 7/16 in + r, 0.7292 in, under the
        // nuki's 3/4 in: the 3/4 in is its width.
        Size::Flat {
            width: inches_64(48),
            thickness: kerf_core::Length::from_nm(inches_64(28).nm() + 7_408_333),
            length: inches_64(288),
        }
    );
    // The blank to cut: 1 in longer than the post's 3 1/2 in, 4 1/2 in.
    assert!(wedge.trimmed);
    let solid = wedge.solid.as_ref().unwrap();
    assert!(
        measure(solid)
            .unwrap()
            .volume
            .equals(in3(1.148_437_5 + 1.3125 * r))
    );
    let post = Stance::of(&document.part(POST).unwrap().placement).unwrap();
    let bounds = post.solid(solid).unwrap().bounds().unwrap();
    assert_eq!(bounds.min.x, inches_64(-112));
    assert_eq!(bounds.max.x, inches_64(112));
    assert_eq!(bounds.min.y, inches_64(-24));
    assert_eq!(bounds.max.y, inches_64(24));
    assert_eq!(bounds.min.z, inches_64(960));
    assert_eq!(
        bounds.max.z,
        kerf_core::Length::from_nm(inches_64(988).nm() + 7_408_333)
    );
}

#[test]
fn a_mirror_turns_both_wedge_settings_over() {
    let document = case("a nuki through a post");
    let joint = &document.joints()[0];
    assert_eq!(
        Nuki.mirrored(joint),
        vec![
            Setting::new("wedge-below", Value::Toggle(true)),
            Setting::new("wedge-other-way", Value::Toggle(true)),
        ]
    );
    assert_eq!(Nuki.key(), "nuki");
}
