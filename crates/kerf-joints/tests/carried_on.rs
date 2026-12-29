// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A housing that runs out through an end of a part runs on through what
//! the part is grown by at that end: the cabinet's drawer corner, worked
//! by hand.
//!
//! The corner of a drawer, made up as the sample cabinet's is, with the
//! kinds' default sizes. In the world, X across the drawer, Y from front
//! to back, Z up:
//!
//! - The front, 8 in long along X, 4 7/8 in wide up Z, 3/4 in thick along
//!   Y: x from 0 to 8 in, y from 0 to 3/4 in, z from 0 to 4 7/8 in.
//! - The left side, 10 1/2 in long along Y, 4 1/4 in wide up Z, 1/2 in
//!   thick along X, its front end on the front's back face: x from 0 to
//!   1/2 in, y from 3/4 to 11 1/4 in, z from 0 to 4 1/4 in.
//! - The bottom, 1/4 in thick, 10 1/2 in long along Y and 7 in wide along
//!   X, between the side and x = 7 1/2 in, its underside 1/4 in up: x
//!   from 1/2 to 7 1/2 in, y from 3/4 to 11 1/4 in, z from 1/4 to 1/2 in.
//!
//! The side meets the front with a half-blind dovetail, its default half
//! pins 1/4 in wide, so the side grows its tails forward into the front.
//! The bottom goes into a groove along the side and into a stopped groove
//! in the front, so it grows at its left edge and at its front end, and
//! keeps the corner between the two. That corner stands in front of the
//! side's front end, inside the front, where the lowest tail is: the tail
//! runs from the foot of the side, 1/4 in of half pin above z = 0, and the
//! groove, from z = 1/4 to 1/2 in, falls in it.
//!
//! Before the rule, the side's groove stopped at its front end, the tail
//! was left whole across the groove, and the bottom's corner and the tail
//! shared the wood where the groove would have run on: run before the rule
//! was written, this test found them sharing 24.0045 mm3, 1/4 x 3/32 x 1/16
//! = 3/2048 in3. With the rule the
//! groove is cut on through the tail as a saw cuts it, and the parts share
//! nothing: the tail, met by the box of the groove carried on past the
//! side's front end, has no wood in it.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Document, JointId, Length, Part, PartId, Point3, Stock};
use kerf_geom::{Cuboid, Solid, Volume, measure};
use kerf_joints::made_up::{self, inches_64, lying, plus, stock};
use kerf_joints::{
    Deed, Dovetail, Groove, JointKind, JointState, Registry, clashes, derive, detect, new_joint,
};

const FRONT: PartId = PartId::new(1);
const SIDE: PartId = PartId::new(2);
const BOTTOM: PartId = PartId::new(3);

fn part(
    id: u64,
    name: &str,
    stock: &Stock,
    length: i64,
    facing: (Axis, Axis),
    low: [i64; 3],
) -> Part {
    made_up::part_at(
        id,
        name,
        stock,
        inches_64(length),
        lying(plus(facing.0), plus(facing.1)).unwrap(),
        Point3::new(inches_64(low[0]), inches_64(low[1]), inches_64(low[2])),
    )
}

/// The settings of `kind`'s entry `name`.
fn entry(kind: &dyn JointKind, name: &str) -> Vec<kerf_core::Setting> {
    kind.variants()
        .into_iter()
        .find(|entry| entry.name == name)
        .unwrap_or_else(|| panic!("no entry {name}"))
        .settings
}

fn drawer_corner() -> Document {
    let front = stock("front", inches_64(312), inches_64(48));
    let side = stock("side", inches_64(272), inches_64(32));
    // The bottom is placed as a part 7 in wide, then cut from a sheet 48 in
    // wide, so that it has room in its stock to grow into its grooves.
    let bottom = stock("bottom", inches_64(448), inches_64(16));
    let sheet = stock("sheet", inches_64(3072), inches_64(16));
    let parts = vec![
        // Width up Z, length along X.
        part(1, "Front", &front, 512, (Axis::Z, Axis::X), [0, 0, 0]),
        // Width up Z, length along Y.
        part(2, "Side", &side, 672, (Axis::Z, Axis::Y), [0, 48, 0]),
        // Width along X, length along Y.
        part(3, "Bottom", &bottom, 672, (Axis::X, Axis::Y), [32, 48, 16]),
    ];
    // The bottom is plywood, as the cabinet's is, so that it wants no room
    // to swell in its grooves.
    let made =
        made_up::document(vec![front, side, bottom, sheet.clone()], parts, Vec::new()).unwrap();
    let mut contents = made.contents().clone();
    let mut plywood = contents.species[0].clone();
    plywood.id = kerf_core::SpeciesId::new("plywood");
    plywood.name = "Plywood".to_owned();
    plywood.kind = kerf_core::SpeciesKind::Panel;
    contents.species.push(plywood);
    contents.parts[2].species = kerf_core::SpeciesId::new("plywood");
    contents.parts[2].stock = sheet.id.clone();
    contents.parts[2].width = kerf_core::Sizing::Own(inches_64(448));
    let loose = Document::new(contents).unwrap();
    let mut contents = loose.contents().clone();
    let joints: [(PartId, PartId, &dyn JointKind, Vec<kerf_core::Setting>); 3] = [
        (
            SIDE,
            FRONT,
            &Dovetail,
            entry(&Dovetail, "Half-blind dovetail"),
        ),
        (BOTTOM, SIDE, &Groove, Vec::new()),
        (BOTTOM, FRONT, &Groove, entry(&Groove, "Stopped groove")),
    ];
    for (number, (one, other, kind, settings)) in joints.into_iter().enumerate() {
        let meeting = detect(&loose, one, other).unwrap();
        let mut joint = new_joint(&loose, kind, meeting);
        joint.id = JointId::new(number as u64 + 1);
        joint.settings = settings;
        contents.joints.push(joint);
    }
    Document::new(contents).unwrap()
}

#[test]
fn the_tail_carries_the_sides_groove_and_nothing_clashes() {
    let document = drawer_corner();
    let derived = derive(&document, &Registry::builtin());
    for joint in document.joints() {
        let worked = &derived.joints[&joint.id];
        assert_eq!(worked.state, JointState::Fits, "{:?}", worked.findings);
    }
    let found = clashes(&document, &derived);
    assert!(found.unmeasured.is_empty(), "{:?}", found.unmeasured);
    assert!(found.found.is_empty(), "{:?}", found.found);

    // The side grows forward, past its front end at its own z = 0, by the
    // tails' length; its groove is the one removal of the groove joint.
    let side = &derived.parts[&SIDE];
    let grown = side
        .growth
        .iter()
        .find(|(face, _)| *face == kerf_core::Face::Bottom)
        .map(|(_, by)| *by)
        .unwrap();
    assert!(grown.is_positive());
    let groove = side
        .features
        .iter()
        .find(|feature| feature.deed == Deed::Removed && feature.joint == JointId::new(2))
        .unwrap();
    let bounds = groove.piece.solid.bounds().unwrap();
    // The groove's box, from the side's front end forward through all the
    // side grows there: nothing of the side is left in it.
    let carried_on = Cuboid::new(
        Point3::new(bounds.min.x, bounds.min.y, Length::from_nm(-grown.nm())),
        Point3::new(bounds.max.x, bounds.max.y, Length::ZERO),
    )
    .unwrap();
    let left = measure(&Solid::Intersection(vec![
        side.solid.clone(),
        Solid::Cuboid(carried_on),
    ]))
    .unwrap()
    .volume;
    assert!(left.equals(Volume::from_mm3(0.0)), "{left:?}");
    // And the groove does run through the side's front end.
    assert!(bounds.min.z < Length::ZERO, "{bounds:?}");
}
