// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The biscuit joint, worked by hand.
//!
//! The blade is a round of 50 mm (50,000,000 nm), the slot and the
//! biscuit 4 mm (4,000,000 nm) thick. A #20 slot is 12.3 mm deep (Lamello), so
//! the blade's centre stands 37.7 mm past the face it is plunged into, and
//! the slot is the slice of its round beyond that face
//! (`kerf_geom::slice_area`), 2 x sqrt(50^2 - 37.7^2) = 65.69 mm long on
//! the face. A #20 biscuit is 56 by 23 mm, two slices back to back of a round
//! through its tips and the middle of its sides: (56^2 / 4 + 11.5^2) / 23
//! = 39.836956... mm, 39,836,956 nm to the nanometre below, each reaching
//! 11.5 mm from the joint's plane (`kerf_geom::lens_area`).
//!
//! # Two boards edge to edge
//!
//! Two boards 4 in wide, 3/4 in thick and 13 in long. The joint is 3/4
//! in thick, so #20 (sold for 3/4 in and thicker); its slot, 65.69 mm, is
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
            beyond: Length::from_nm(37_700_000),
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

/// A rail 2 1/2 in wide into the edge of a stile: a #20 slot, 65.69 mm,
/// is longer than the 2 1/2 in (63.5 mm) of the joint, so the size steps
/// down to #10, whose slot, 10 mm deep, is 2 x sqrt(50^2 - 40^2) = 60 mm
/// long. 2 1/2 in less two margins of 2 in is less than nothing:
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

/// What the joint says, level and words, in the project's units.
fn said(document: &Document) -> Vec<(kerf_joints::Level, String)> {
    let derived = derive(document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    worked
        .findings
        .iter()
        .map(|finding| (finding.level, finding.says.show(document)))
        .collect()
}

/// Lamello's least thickness for a slot in a face is by size: 13 mm for
/// #20, 11 mm for #10. A divider 5/8 in thick (15.875 mm, so #10 by
/// Trend's sizes) on edge on a bottom 1/2 in (12.7 mm) thick: 12.7 is not
/// less than 11, and the 10 mm slot leaves 2.7 mm below it: nothing is
/// said. A shelf 3/4 in thick with #20 set on the same bottom: 12.7 is
/// less than 13, which is warned about; the 12.3 mm slot still leaves 0.4
/// mm, so it fits.
#[test]
fn the_least_thickness_for_a_slot_in_a_face_is_by_size() {
    use kerf_joints::Level;
    let ten = case("#10 biscuits into the face of 1/2 in stock");
    let derived = derive(&ten, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.values.as_ref().unwrap().choice("size"), Some("10"));
    assert_eq!(said(&ten), Vec::new());
    assert_eq!(
        said(&case("#20 biscuits into the face of 1/2 in stock")),
        vec![(
            Level::Warning,
            "Bottom is 1/2\" thick where the slots are cut in its face, less than the 13 mm \
             Lamello gives as the least for a #20 slot in a face."
                .to_owned()
        )]
    );
}

/// A rail 1 1/2 in thick into a post: over the 1 in DeWalt joins with one
/// biscuit across the thickness, and Kerf draws one row: a note says so.
#[test]
fn a_joint_over_an_inch_thick_has_a_note_on_a_second_row() {
    use kerf_joints::Level;
    let found = said(&case("a heavy rail into a post"));
    assert!(
        found.contains(&(
            Level::Note,
            "The joint is 1 1/2\" thick. DeWalt's manual advises one biscuit in the middle of \
             material up to 1\" thick, and says thicker stock may take 2 biscuits across the \
             thickness for greater strength. Kerf draws one row."
                .to_owned()
        )),
        "{found:?}"
    );
}

/// A batten on edge across a solid top 10 in wide holds the top across its
/// grain for 10 in, past 4 in: warned.
#[test]
fn a_batten_across_a_solid_top_is_warned_about() {
    let found = said(&case("a batten across a top"));
    assert!(
        found
            .iter()
            .any(|(level, words)| *level == kerf_joints::Level::Warning
                && words.starts_with(
                    "Top is solid wood, which swells and shrinks across its grain, and this joint \
                 holds Batten across that grain for 10\""
                )),
        "{found:?}"
    );
}
