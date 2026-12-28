// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The dowel joint, worked by hand.
//!
//! 1/64 in is 396,875 nm; 1/16 in 1,587,500; 1/8 in 3,175,000; 3/4 in
//! 19,050,000; 13/16 in 20,637,500; 1 1/2 in 38,100,000. A dowel and its
//! holes are rounds (`docs/adr/0022-round-and-slanted-cuts.md`): each
//! one's volume is its outline's area, `kerf_geom::round_area`, times its
//! length, and the volumes are judged on the mesh against that figure.
//!
//! # An apron into a leg
//!
//! The apron is 3 in wide and 3/4 in thick, on edge, its end on the side
//! of a leg 1 3/4 in square (`made_up::rail_and_post`). Worked out:
//!
//! - the diameter is the largest sold no more than a third of the 3/4 in
//!   thickness: 1/4 in (5/16 in is more than 1/4 in);
//! - the deepest hole the leg takes is two thirds of its 1 3/4 in, 1.1667
//!   in, rounded down to 1 1/8 in; half the only length sold in 1/4 in, 1
//!   1/2 in, is 3/4 in, which is less, so each dowel reaches 3/4 in into
//!   each part, and each hole is 3/4 + 1/16 = 13/16 in deep;
//! - the dowels stand in from the ends of the joint by its thickness,
//!   3/4 in, more than 1/8 + 1/4 in; 3 - 2 x 3/4 = 1 1/2 in between holds
//!   no whole 6 in, so the count is the least, two: one 3/4 in in from
//!   each edge of the apron, 1 1/2 in apart.
//!
//! Each part loses two holes 13/16 in deep inside it (what is cut past
//! the face it opens through is outside the part). Each dowel is 1 1/2 in
//! long, and each hole leaves 1/16 in of room at its bottom, declared.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Document, PartId};
use kerf_geom::{Solid, Volume, measure, part_blank, round_area};
use kerf_joints::{Derived, Dowel, JointKind, JointState, Level, Registry, Size, Source, derive};

const ONE: PartId = PartId::new(1);
const OTHER: PartId = PartId::new(2);

/// 1/8 in, the radius of a 1/4 in dowel.
const EIGHTH: i64 = 3_175_000;

fn case(name: &str) -> Document {
    Dowel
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

fn assert_volume(found: Volume, nm3: i128, what: &str) {
    assert!(
        found.equals(Volume::from_nm3(nm3)),
        "{what}: {found}, and by hand {}",
        Volume::from_nm3(nm3)
    );
}

/// The apron and the leg, as worked out in this file's notes.
#[test]
fn two_quarter_inch_dowels_join_an_apron_to_a_leg() {
    let document = case("an apron into a leg, defaults");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    let values = worked.values.as_ref().unwrap();
    assert_eq!(values.length("diameter").unwrap().nm(), 2 * EIGHTH);
    assert_eq!(values.length("dowel-length").unwrap().nm(), 38_100_000);
    assert_eq!(values.length("depth-in-other").unwrap().nm(), 20_637_500);
    assert_eq!(values.length("room").unwrap().nm(), 1_587_500);
    assert_eq!(values.length("margin").unwrap().nm(), 19_050_000);
    assert_eq!(values.count("count"), Some(2));
    // Nothing to warn about; the note says how deep to drill.
    assert!(
        worked
            .findings
            .iter()
            .all(|finding| finding.level == Level::Note),
        "{:?}",
        worked.findings
    );
    assert_eq!(
        worked.findings[0].says.show(&document),
        "Drill the holes 13/16\" deep in Rail and 13/16\" deep in Post."
    );

    let area = round_area(kerf_core::Length::from_nm(EIGHTH));
    assert_volume(removed(&derived, ONE), 2 * area * 20_637_500, "the apron");
    assert_volume(removed(&derived, OTHER), 2 * area * 20_637_500, "the leg");

    let result = worked.result.as_ref().unwrap();
    assert_eq!(result.accessories.len(), 2);
    for dowel in &result.accessories {
        assert_eq!(dowel.label, "dowel");
        assert_eq!(dowel.source, Source::Bought);
        assert_eq!(
            dowel.size,
            Size::Round {
                diameter: kerf_core::Length::from_nm(2 * EIGHTH),
                length: kerf_core::Length::from_nm(38_100_000),
            }
        );
        assert_eq!(dowel.within, 0);
        assert!(!dowel.locks);
        assert_eq!(dowel.travel.nm(), 19_050_000);
        let solid = dowel.solid.as_ref().unwrap();
        assert_volume(measure(solid).unwrap().volume, area * 38_100_000, "a dowel");
    }
    // The two dowels stand 3/4 in in from each edge of the apron, whose
    // width runs along its own X from -1 1/2 to 1 1/2 in.
    let mut centres: Vec<i64> = result
        .accessories
        .iter()
        .map(|dowel| {
            let bounds = dowel.solid.as_ref().unwrap().bounds().unwrap();
            (bounds.min.x.nm() + bounds.max.x.nm()) / 2
        })
        .collect();
    centres.sort_unstable();
    assert_eq!(centres, vec![-19_050_000, 19_050_000]);
    // Four voids, 1/16 in of room at the bottom of each hole.
    assert_eq!(result.voids.len(), 4);
    for void in &result.voids {
        assert_volume(
            measure(&void.solid).unwrap().volume,
            area * 1_587_500,
            "room",
        );
    }
    // The apron comes away by a dowel's length, so that each dowel can be
    // drawn from it clear of the leg.
    assert_eq!(result.steps.len(), 1);
    assert_eq!(result.steps[0].travel.nm(), 38_100_000);
}

/// Two boards 4 in wide, 3/4 in thick and 20 in long, edge to edge: 1/4
/// in dowels 1 1/2 in long as for the apron (the other board is 4 in
/// across, and takes a hole of up to 2 5/8 in), 3/4 in in from each end.
/// 20 - 1 1/2 = 18 1/2 in between holds three whole 6 in, so four dowels,
/// spread over 18 1/2 in = 469,900,000 nm in three gaps of 156,633,333,
/// 156,633,334 and 156,633,333 nm. The row runs along the boards' grain.
#[test]
fn four_dowels_join_two_boards_edge_to_edge() {
    let document = case("two boards edge to edge");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    assert_eq!(worked.values.as_ref().unwrap().count("count"), Some(4));
    let area = round_area(kerf_core::Length::from_nm(EIGHTH));
    assert_volume(
        removed(&derived, ONE),
        4 * area * 20_637_500,
        "the left board",
    );
    assert_volume(
        removed(&derived, OTHER),
        4 * area * 20_637_500,
        "the right board",
    );
    let result = worked.result.as_ref().unwrap();
    let mut centres: Vec<i64> = result
        .accessories
        .iter()
        .map(|dowel| {
            let bounds = dowel.solid.as_ref().unwrap().bounds().unwrap();
            assert_eq!(dowel.out.axis, Axis::X);
            (bounds.min.z.nm() + bounds.max.z.nm()) / 2
        })
        .collect();
    centres.sort_unstable();
    let first = 19_050_000;
    assert_eq!(
        centres,
        vec![
            first,
            first + 156_633_333,
            first + 313_266_667,
            first + 469_900_000
        ]
    );
}

/// Boards 47/64 in thick, 3 63/64 in wide and 959/64 in long, edge to
/// edge: 1/4 in dowels, 3/4 in in (47/64 in to the nearest 1/16 in), and
/// 959 x 396,875 - 2 x 19,050,000 = 342,503,125 nm between, which holds
/// two whole 6 in: three dowels. Two gaps cannot share an odd length
/// evenly, so each is 171,251,562 nm and one nanometre is left at the
/// high end; spread from the other end, it is left at the low end, and
/// every dowel stands a nanometre further along. The setting that says so
/// applies here, and not to the even boards above.
#[test]
fn an_odd_nanometre_goes_to_the_end_the_setting_says() {
    let high = derive(
        &case("odd boards edge to edge, three dowels with a nanometre over"),
        &Registry::builtin(),
    );
    let low = derive(
        &case("odd boards edge to edge, spread from the other end"),
        &Registry::builtin(),
    );
    let centres = |derived: &Derived| {
        let worked = derived.joints.values().next().unwrap();
        assert_eq!(worked.state, JointState::Fits);
        let applies = worked
            .values
            .as_ref()
            .unwrap()
            .get("row-from-other-end")
            .unwrap()
            .applies;
        assert!(applies);
        let mut found: Vec<i64> = worked
            .result
            .as_ref()
            .unwrap()
            .accessories
            .iter()
            .map(|dowel| dowel.solid.as_ref().unwrap().bounds().unwrap().min.z.nm())
            .collect();
        found.sort_unstable();
        found
    };
    let (at_high, at_low) = (centres(&high), centres(&low));
    assert_eq!(at_high.len(), 3);
    assert_eq!(at_high[1] - at_high[0], 171_251_562);
    assert_eq!(at_high[2] - at_high[1], 171_251_562);
    for (one, other) in at_high.iter().zip(&at_low) {
        assert_eq!(other - one, 1);
    }
    let even = derive(&case("two boards edge to edge"), &Registry::builtin());
    let worked = even.joints.values().next().unwrap();
    assert!(
        !worked
            .values
            .as_ref()
            .unwrap()
            .get("row-from-other-end")
            .unwrap()
            .applies
    );
}

/// A box corner of 1/2 in boards: the side takes holes of at most two
/// thirds of its 1/2 in, 5/16 in, so the 1/4 in dowels reach 5/16 - 1/16
/// = 1/4 in into it and 1 1/4 in into the front. A quarter inch is less
/// than one and a half times the diameter, 3/8 in, and that is warned
/// about for the side alone.
#[test]
fn a_thin_side_takes_a_short_reach_and_says_so() {
    let document = case("a box corner of 1/2 in boards");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    let values = worked.values.as_ref().unwrap();
    assert_eq!(values.length("depth-in-other").unwrap().nm(), 7_937_500);
    let warnings: Vec<String> = worked
        .findings
        .iter()
        .filter(|finding| finding.level == Level::Warning)
        .map(|finding| finding.says.show(&document))
        .collect();
    assert_eq!(
        warnings,
        vec![
            "The dowels reach only 1/4\" into Side: a dowel's reach into each part should be \
             one and a half to two times its diameter, 3/8\" or more."
                .to_owned()
        ]
    );
}
