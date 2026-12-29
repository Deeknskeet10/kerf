// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The wedged half dovetail, worked by hand.
//!
//! A rail 3 1/2 by 1 1/2 in and 10 in long, on edge with its bottom end
//! against the right face of a post 3 1/2 in square and 20 in tall, at
//! x = 1 3/4 in, the rail from 12 1/2 to 16 in up.
//!
//! The tenon goes half through the post, 1 3/4 in; it is a third of 1 1/2
//! in thick, 1/2 in, centred; the drop is three tenths of the rail's 3 1/2
//! in height, 1.05 in, to the nearest 1/16, 1 1/16 in. The wedge is above,
//! towards the post's top. The tenon's upper edge is the rail's, 16 in up;
//! its lower edge runs from 16 - (3 1/2 - 1 1/16) = 13 9/16 in up at the
//! shoulder down to 12 1/2 in up at its tip.
//!
//! The tenon's side is a trapezoid (2 7/16 + 3 1/2) / 2 x 1 3/4 =
//! 5.1953125 in2, so it is 2.59765625 in3. The rail grows 1 3/4 x 3 1/2 x
//! 1 1/2 = 9.1875 in3 and keeps the tenon: it loses 6.58984375 in3. The
//! post loses the tenon and the room above it, 1 3/4 x 1 1/16 x 1/2 =
//! 0.9296875 in3, which the wedge fills: 3.52734375 in3.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Direction, Document, PartId, Setting, Value};
use kerf_geom::{Solid, Stance, Volume, measure, part_blank};
use kerf_joints::made_up::inches_64;
use kerf_joints::{
    Derived, JointKind, JointState, Registry, Size, Source, WedgedHalfDovetail, derive,
};

const RAIL: PartId = PartId::new(1);
const POST: PartId = PartId::new(2);

/// The note on the wedge, as the joint gives it.
const WEDGE_NOTE: &str = "Note: The wedge is listed as a blank to cut, 1\" longer than its room: \
     drive it home over the tenon and saw off what stands out of Post flush with its face.";

type CubicInches = f64; // not a length: a volume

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
    WedgedHalfDovetail
        .cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("no case \"{name}\""))
        .document
}

#[test]
fn the_tenon_drops_onto_its_slope_and_the_wedge_fills_the_room_above() {
    let document = case("a rail on edge into a post");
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
    assert_eq!(values.length("length"), Some(inches_64(112)));
    assert_eq!(values.length("drop"), Some(inches_64(68)));
    assert_eq!(values.length("thickness"), Some(inches_64(32)));
    assert_eq!(values.toggle("wedge-below"), Some(false));

    assert!(removed(&derived, RAIL).equals(in3(6.589_843_75)));
    assert!(removed(&derived, POST).equals(in3(3.527_343_75)));

    let result = joint.result.as_ref().unwrap();
    // Up 1 1/16 in, the rail's own +X, then back out 1 3/4 in, its own +Z.
    assert_eq!(result.steps.len(), 2);
    assert_eq!(result.steps[0].moves, 0);
    assert_eq!(result.steps[0].along, Direction::plus(Axis::X));
    assert_eq!(result.steps[0].travel, inches_64(68));
    assert_eq!(result.steps[1].moves, 0);
    assert_eq!(result.steps[1].along, Direction::plus(Axis::Z));
    assert_eq!(result.steps[1].travel, inches_64(112));

    assert_eq!(result.accessories.len(), 1);
    let wedge = &result.accessories[0];
    assert_eq!(wedge.label, "wedge");
    assert_eq!(wedge.source, Source::Made);
    assert!(wedge.locks);
    assert_eq!(wedge.within, 1);
    assert_eq!(
        wedge.size,
        Size::Flat {
            width: inches_64(68),
            thickness: inches_64(32),
            length: inches_64(176),
        }
    );
    // The blank to cut: 1 in longer than the 1 3/4 in room, 2 3/4 in.
    assert!(wedge.trimmed);
    let solid = wedge.solid.as_ref().unwrap();
    assert!(measure(solid).unwrap().volume.equals(in3(0.929_687_5)));
    // In the world: from the post's right face 1 3/4 in in, over the rail
    // from 16 to 17 1/16 in up, 1/2 in thick about y = 0.
    let post = Stance::of(&document.part(POST).unwrap().placement).unwrap();
    let bounds = post.solid(solid).unwrap().bounds().unwrap();
    assert_eq!(bounds.min.x, inches_64(0));
    assert_eq!(bounds.max.x, inches_64(112));
    assert_eq!(bounds.min.z, inches_64(1024));
    assert_eq!(bounds.max.z, inches_64(1092));
    assert_eq!(bounds.min.y, inches_64(-16));
    assert_eq!(bounds.max.y, inches_64(16));
}

#[test]
fn a_mirror_puts_the_wedge_on_the_other_side_by_name() {
    let document = case("a rail on edge into a post");
    let joint = &document.joints()[0];
    assert_eq!(
        WedgedHalfDovetail.mirrored(joint),
        vec![Setting::new("wedge-below", Value::Toggle(true))]
    );
    assert_eq!(WedgedHalfDovetail.key(), "wedged-half-dovetail");
}
