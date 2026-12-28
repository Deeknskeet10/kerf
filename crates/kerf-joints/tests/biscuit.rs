// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The biscuit joint, worked by hand.
//!
//! The blade is a round of 50 mm (50,000,000 nm), the slot and the
//! biscuit 4 mm (4,000,000 nm) thick. A #20 slot is 12 mm deep, so the
//! blade's centre stands 38 mm past the face it is plunged into, and the
//! slot is the slice of its round beyond that face
//! (`kerf_geom::slice_area`), 2 x sqrt(50^2 - 38^2) = 64.99 mm long on the
//! face. A #20 biscuit is 56 by 23 mm, two slices back to back of a round
//! through its tips and the middle of its sides: (56^2 / 4 + 11.5^2) / 23
//! = 39.836956... mm, 39,836,956 nm to the nanometre below, each reaching
//! 11.5 mm from the joint's plane (`kerf_geom::lens_area`).
//!
//! # Two boards edge to edge
//!
//! Two boards 4 in wide, 3/4 in thick and 13 in long. The joint is 3/4
//! in thick, so #20 (sold for 3/4 in and thicker); its slot, 64.99 mm, is
//! shorter than the 13 in of the joint. The end biscuits stand in 2 in;
//! the 9 in between them needs two gaps of no more than 8 in: three
//! biscuits, at 2, 6 1/2 and 11 in. Centred across the 3/4 in.
//!
//! Each board loses three slots, each the slice of the blade's round
//! beyond its face times 4 mm. The slot is cut 1/64 in past the face, and
//! the part of it inside the board ends on the face at two corners where
//! the round's sides cross it, which are not on the nanometre grid; the
//! slice that `slice_area` gives has them moved to the grid, under half a
//! nanometre each along the face. Each such move changes the area by less
//! than half a nanometre times the round's side, 2 x 50 mm x sin(pi/32) =
//! 9.8 mm: under 5,000,000 nm2 for the two, and 2e13 nm3, 2e-5 mm3, for
//! a slot 4 mm thick. That is the bound the removed volume is held to
//! here, three slots' worth; the contract's own checks are exact.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, Length, PartId};
use kerf_geom::{Slice, Solid, Volume, lens_area, measure, part_blank, slice_area};
use kerf_joints::{Biscuit, Derived, JointKind, JointState, Registry, Size, Source, derive};

const ONE: PartId = PartId::new(1);
const OTHER: PartId = PartId::new(2);
const MM: i64 = 1_000_000;

fn case(name: &str) -> Document {
    Biscuit
        .cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("no case {name}"))
        .document
}

fn removed(derived: &Derived, part: PartId) -> Volume {
    let blank: Solid = part_blank(derived.parts[&part].blank).unwrap().into();
    measure(&blank)
        .unwrap()
        .volume
        .less(measure(&derived.parts[&part].solid).unwrap().volume)
}

/// The two boards, as worked out in this file's notes.
#[test]
fn three_number_twenty_biscuits_join_two_boards() {
    let document = case("two boards edge to edge, defaults");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    assert!(worked.findings.is_empty(), "{:?}", worked.findings);
    let values = worked.values.as_ref().unwrap();
    assert_eq!(values.choice("size"), Some("20"));
    assert_eq!(values.count("count"), Some(3));
    assert_eq!(values.length("margin").unwrap().nm(), 50_800_000);
    assert_eq!(values.length("from-back").unwrap().nm(), 9_525_000);

    let slot = slice_area(
        Length::from_nm(50 * MM),
        Slice {
            across: 0,
            positive: true,
            beyond: Length::from_nm(38 * MM),
        },
    ) * i128::from(4 * MM);
    let bound = 3.0 * 2e-5;
    for part in [ONE, OTHER] {
        let found = removed(&derived, part).mm3();
        let figure = Volume::from_nm3(3 * slot).mm3();
        assert!(
            (found - figure).abs() <= bound,
            "{part}: {found} mm3, and by hand {figure} mm3"
        );
    }

    let result = worked.result.as_ref().unwrap();
    assert_eq!(result.accessories.len(), 3);
    let biscuit =
        lens_area(Length::from_nm(39_836_956), Length::from_nm(11_500_000)) * i128::from(4 * MM);
    let mut along = Vec::new();
    for accessory in &result.accessories {
        assert_eq!(accessory.label, "biscuit");
        assert_eq!(accessory.source, Source::Bought);
        assert_eq!(accessory.size, Size::Named("#20"));
        assert_eq!(accessory.within, 0);
        assert!(!accessory.locks);
        let solid = accessory.solid.as_ref().unwrap();
        let found = measure(solid).unwrap().volume;
        assert!(
            found.equals(Volume::from_nm3(biscuit)),
            "a biscuit holds {found}, and by hand {}",
            Volume::from_nm3(biscuit)
        );
        let bounds = solid.bounds().unwrap();
        // 23 mm across the joint, 4 mm thick.
        assert_eq!(bounds.max.x.nm() - bounds.min.x.nm(), 23 * MM);
        assert_eq!(bounds.max.y.nm() - bounds.min.y.nm(), 4 * MM);
        along.push((bounds.min.z.nm() + bounds.max.z.nm()) / 2);
    }
    along.sort_unstable();
    // 2, 6 1/2 and 11 in along the boards' grain.
    assert_eq!(along, vec![50_800_000, 165_100_000, 279_400_000]);
    // The board comes away by a biscuit's width.
    assert_eq!(result.steps[0].travel.nm(), 23 * MM);
}

/// A rail 2 1/2 in wide into the edge of a stile: a #20 slot, 64.99 mm,
/// is longer than the 2 1/2 in (63.5 mm) of the joint, so the size steps
/// down to #10, whose slot, 10.5 mm deep, is 2 x sqrt(50^2 - 39.5^2) =
/// 61.31 mm long. 2 1/2 in less two margins of 2 in is less than nothing:
/// one biscuit, in the middle.
#[test]
fn a_narrow_rail_takes_one_smaller_biscuit() {
    let document = case("a frame rail into a stile, one biscuit");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    let values = worked.values.as_ref().unwrap();
    assert_eq!(values.choice("size"), Some("10"));
    assert_eq!(values.count("count"), Some(1));
    let result = worked.result.as_ref().unwrap();
    assert_eq!(result.accessories.len(), 1);
    assert_eq!(result.accessories[0].size, Size::Named("#10"));
}
