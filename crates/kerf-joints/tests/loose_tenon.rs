// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The loose tenon, worked by hand. Every solid is a box, so every figure
//! is exact.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, Length, PartId};
use kerf_geom::{Solid, Volume, measure, part_blank};
use kerf_joints::{Derived, JointKind, JointState, LooseTenon, Registry, Size, Source, derive};

const ONE: PartId = PartId::new(1);
const OTHER: PartId = PartId::new(2);
const MM: i128 = 1_000_000;

fn case(name: &str) -> Document {
    LooseTenon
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

fn holds(found: Volume, nm3: i128) {
    assert!(
        found.equals(Volume::from_nm3(nm3)),
        "{found}, and by hand {}",
        Volume::from_nm3(nm3)
    );
}

/// An apron 3 in wide and 3/4 in thick into a leg 1 3/4 in square.
///
/// - Thickness: a third of 3/4 in, 1/4 in, a whole sixteenth: 6,350,000.
/// - Width: half of 3 in, 1 1/2 in: 38,100,000.
/// - Depth: five times 1/4 in, 1 1/4 in, against three quarters of the
///   leg's 1 3/4 in, 1 5/16 in: 1 1/4 in, 31,750,000, in both parts.
/// - The tenon: 2 x 1 1/4 in less 1/16 in, 2 7/16 in: 61,912,500 long,
///   so 1/32 in, 793,750, is left at each mortise's bottom.
///
/// Each part loses 31,750,000 x 38,100,000 x 6,350,000 nm3, 7,681.44 mm3;
/// the tenon is 61,912,500 x 38,100,000 x 6,350,000, 14,978.80 mm3; each
/// room for glue 793,750 x 38,100,000 x 6,350,000, 192.04 mm3. The tenon
/// reaches 1 7/32 in into each part, more than twice its 1/4 in: nothing
/// is said.
#[test]
fn a_made_tenon_joins_an_apron_to_a_leg() {
    let document = case("an apron into a leg, made, defaults");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    assert!(worked.findings.is_empty(), "{:?}", worked.findings);
    let values = worked.values.as_ref().unwrap();
    assert_eq!(values.choice("tenon"), Some("made"));
    assert_eq!(values.length("tenon-thickness").unwrap().nm(), 6_350_000);
    assert_eq!(values.length("tenon-width").unwrap().nm(), 38_100_000);
    assert_eq!(values.length("mortise-depth").unwrap().nm(), 31_750_000);
    assert!(!values.get("domino").unwrap().applies);

    let section = 38_100_000_i128 * 6_350_000;
    holds(removed(&derived, ONE), 31_750_000 * section);
    holds(removed(&derived, OTHER), 31_750_000 * section);
    let result = worked.result.as_ref().unwrap();
    assert_eq!(result.voids.len(), 2);
    for void in &result.voids {
        holds(measure(&void.solid).unwrap().volume, 793_750 * section);
    }
    assert_eq!(result.accessories.len(), 1);
    let tenon = &result.accessories[0];
    assert_eq!(tenon.label, "loose tenon");
    assert_eq!(tenon.source, Source::Made);
    assert_eq!(
        tenon.size,
        Size::Flat {
            width: Length::from_nm(38_100_000),
            thickness: Length::from_nm(6_350_000),
            length: Length::from_nm(61_912_500),
        }
    );
    holds(
        measure(tenon.solid.as_ref().unwrap()).unwrap().volume,
        61_912_500 * section,
    );
    // Its grain, its length, runs along the apron's: its own Z.
    let bounds = tenon.solid.as_ref().unwrap().bounds().unwrap();
    assert_eq!(bounds.max.z.nm() - bounds.min.z.nm(), 61_912_500);
    assert_eq!(result.steps[0].travel.nm(), 61_912_500);
}

/// The same apron with a Domino. A third of 3/4 in is 6.35 mm: 6 mm is
/// the thickest no thicker, and 20 mm wide fits the 3 in. Festool sells
/// that thickness 40 mm long only, and half of it, 20 mm, is less than
/// three quarters of the leg (33.3 mm). The mortises are 20 mm deep and
/// the Domino fills them: 6 x 20 x 20 = 2,400 mm3 from each part, the
/// Domino 4,800 mm3, and no room.
#[test]
fn a_domino_joins_the_same_apron() {
    let document = case("an apron into a leg, bought");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    assert!(worked.findings.is_empty(), "{:?}", worked.findings);
    let values = worked.values.as_ref().unwrap();
    assert_eq!(values.choice("domino"), Some("6x20x40"));
    assert!(!values.get("tenon-thickness").unwrap().applies);
    holds(removed(&derived, ONE), 6 * 20 * 20 * MM * MM * MM);
    holds(removed(&derived, OTHER), 6 * 20 * 20 * MM * MM * MM);
    let result = worked.result.as_ref().unwrap();
    assert!(result.voids.is_empty());
    let tenon = &result.accessories[0];
    assert_eq!(tenon.source, Source::Bought);
    assert_eq!(tenon.size, Size::Named("Domino 6 x 20 x 40 mm"));
    holds(
        measure(tenon.solid.as_ref().unwrap()).unwrap().volume,
        6 * 20 * 40 * MM * MM * MM,
    );
}

/// A rail 5 1/2 in wide and 1 1/2 in thick into a post 3 1/2 in square. A
/// third of 38.1 mm is 12.7 mm. The DF 500, the default, cuts tenons no
/// thicker than 10 mm: the thickest it cuts no thicker than 12.7 mm and
/// no wider than the 139.7 mm joint is 10 mm, and of its 10 mm sizes it
/// cuts only 10x24x50, whose half, 25 mm, is under three quarters of the
/// post's 88.9 mm (66.7 mm) and of the rail's 24 in.
///
/// Set to the DF 700: 12 mm is its thickest no thicker than 12.7 mm. Half
/// of 140 mm, 70 mm, is more than 66.7 mm; half of 100 mm is not:
/// 12x26x100, which the DF 500 does not cut.
#[test]
fn a_heavy_rail_takes_the_thickest_domino_its_joiner_cuts() {
    let worked_domino = |name: &str| {
        let document = case(name);
        let derived = derive(&document, &Registry::builtin());
        let worked = derived.joints.values().next().unwrap();
        assert_eq!(worked.state, JointState::Fits);
        let values = worked.values.as_ref().unwrap();
        (
            values.choice("machine").unwrap().to_owned(),
            values.choice("domino").unwrap().to_owned(),
        )
    };
    assert_eq!(
        worked_domino("a heavy rail into a post, bought"),
        ("df-500".to_owned(), "10x24x50".to_owned())
    );
    assert_eq!(
        worked_domino("a heavy rail into a post, bought, DF 700"),
        ("df-700".to_owned(), "12x26x100".to_owned())
    );
}

/// A plywood shelf 6 in wide laid flat with its end in a solid side: the
/// side's grain runs upright, so it moves along the 6 in of the joint and
/// the plywood does not. 6 in is past 4 in: warned. A solid apron into a
/// leg, whose grain runs along the joint, is not.
#[test]
fn a_plywood_shelf_into_a_solid_side_is_warned_about() {
    let document = case("a plywood shelf laid flat into a solid side");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    let said: Vec<String> = worked
        .findings
        .iter()
        .map(|finding| finding.says.show(&document))
        .collect();
    assert!(
        said.iter().any(|words| words.starts_with(
            "Post is solid wood, which swells and shrinks across its grain, and this joint holds \
             Rail across that grain for 6\""
        )),
        "{said:?}"
    );
}

/// Two 1/2 in boards at a corner: a third of 12.7 mm is 4.23 mm, so 4 mm,
/// sold 20 mm long; its half, 10 mm, is more than three quarters of 1/2
/// in (9.525 mm), but it is the only length, so it is taken, and the
/// mortise stops 2.7 mm short of the far face.
#[test]
fn half_inch_boards_take_the_smallest_domino() {
    let document = case("a box corner of 1/2 in boards, bought");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    let values = worked.values.as_ref().unwrap();
    assert_eq!(values.choice("domino"), Some("4x17x20"));
}
