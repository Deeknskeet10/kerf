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
use kerf_joints::made_up::inches_64;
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
    assert_eq!(worked.findings.len(), 1);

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

/// What the joint says, level and words, in the project's units.
fn said(document: &Document) -> Vec<(Level, String)> {
    let derived = derive(document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    worked
        .findings
        .iter()
        .map(|finding| (finding.level, finding.says.show(document)))
        .collect()
}

/// The note says what is marked out: the diameter, both depths, and the
/// centres from one end. The apron's two dowels stand 3/4 in in from each
/// end of its 3 in: 3/4 in and 3 - 3/4 = 2 1/4 in from one end.
#[test]
fn the_note_gives_the_diameter_and_the_centres_from_one_end() {
    let document = case("an apron into a leg, defaults");
    assert_eq!(
        said(&document),
        vec![(
            Level::Note,
            "Drill holes 1/4\" across, 13/16\" deep in Rail and 13/16\" deep in Post, centred \
             on the 3/4\" thickness, their centres 3/4\" and 2 1/4\" from one end of the joint."
                .to_owned()
        )]
    );
}

/// Boards 2 in wide and 1/2 in thick, edge to edge over 10 in. A third of
/// 1/2 in is under every diameter sold, so the smallest, 1/4 in, which
/// leaves (1/2 - 1/4) / 2 = 1/8 in each side and is no more than half the
/// thickness. The ends stand in by the thickness, 1/2 in (more than 1/8 +
/// 1/4 in); 10 - 2 x 1/2 = 9 in between. Set to two dowels by hand, they
/// are 9 in apart. Kreg spaces dowels in 1/2 in stock 5 in to 8 in apart,
/// so 9 in is warned about, though it is under the 10 in of thicker stock.
/// (Left to itself Kerf puts three there, 4 1/2 in apart.)
#[test]
fn dowels_in_half_inch_stock_are_held_to_eight_inches_apart() {
    let warnings: Vec<String> = said(&case(
        "thin boards edge to edge, 10 in, two dowels set by hand",
    ))
    .into_iter()
    .filter(|(level, _)| *level == Level::Warning)
    .map(|(_, words)| words)
    .collect();
    assert_eq!(
        warnings,
        vec![
            "The dowels are 9\" apart, more than the 8\" Kreg's guide gives as the widest \
             spacing in 1/2\" stock: add more."
                .to_owned()
        ]
    );
}

/// 3/8 in dowels in 1/2 in boards leave (1/2 - 3/8) / 2 = 1/16 in of wood
/// each side, exactly the least Kerf takes: the joint fits, and 3/8 in is
/// more than half of 1/2 in, which is warned about. (7/16 in leaves 1/32
/// in and is refused; that is among the kind's refusals.)
#[test]
fn a_wall_of_exactly_a_sixteenth_is_taken_and_warned_about() {
    let found = said(&case("3/8 in dowels in 1/2 in boards, 1/16 in walls"));
    assert!(found.iter().all(|(level, _)| *level != Level::Wrong));
    assert!(
        found.contains(&(
            Level::Warning,
            "Dowels 3/8\" across are more than half the 1/2\" thickness of the joint, the most \
             Kreg's guide gives. Rockler: \"Thicker dowels will leave the walls of your stock \
             too thin, weakening the joint.\""
                .to_owned()
        )),
        "{found:?}"
    );
}

/// A batten 3 in wide on edge across a solid top 10 in wide holds the top
/// across its grain for 10 in, past the 4 in WOODWEB gives: warned. Across
/// a top 4 in wide, exactly 4 in, it is not; nor across a plywood top,
/// which does not move.
#[test]
fn a_batten_across_a_solid_top_is_warned_about() {
    let across = |words: &[(Level, String)]| {
        words
            .iter()
            .filter(|(_, said)| said.contains("across its grain"))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(
        across(&said(&case("a batten across a top"))),
        vec![(
            Level::Warning,
            "Top is solid wood, which swells and shrinks across its grain, and this joint holds \
             Batten across that grain for 10\": past 4\", the most WOODWEB's furniture makers \
             glue across the grain, the wood cracks or the joint breaks as it moves. Fasten it \
             with buttons, figure-8 fasteners or screws in slotted holes instead."
                .to_owned()
        )]
    );
    assert!(across(&said(&case("a batten across a top 4 in wide"))).is_empty());
    assert!(across(&said(&case("a batten across a plywood top"))).is_empty());
}

/// Boards of the kind's 4 by 3/4 in stock,
/// edge to edge over 745/64 = 11 41/64 in, the length the cabinet's joint
/// had. A third of 3/4 in is 1/4 in, a size sold: 1/4 in dowels. The ends
/// stand in by the thickness, 3/4 in, so 745/64 - 2 x 48/64 = 649/64 =
/// 10 9/64 in is left between the outer dowels. One dowel each 6 in gives
/// 649/64 / 6 = 1, and one more: 2. But two would be 10 9/64 in apart, more
/// than the 10 in Kreg gives as the widest in stock over 1/2 in, so the
/// count is the least that keeps them within it: 10 9/64 / 10 = 1.0140625,
/// up to 2 gaps, 3 dowels, 649/128 = 5 9/128 in apart. Nothing is warned
/// about.
#[test]
fn the_worked_count_keeps_the_spacing_it_warns_about() {
    let document = case("boards edge to edge, 11 41/64 in");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    let values = worked.values.as_ref().unwrap();
    assert_eq!(values.length("diameter"), Some(inches_64(16)));
    assert_eq!(values.length("margin"), Some(inches_64(48)));
    assert_eq!(values.count("count"), Some(3));
    let warnings: Vec<_> = said(&document)
        .into_iter()
        .filter(|(level, _)| *level == Level::Warning)
        .collect();
    assert_eq!(warnings, Vec::new());
}

/// The panel's most is held to what the door takes. Two boards 4 in wide
/// and 3/4 in thick, 1200 in (100 ft) long, edge to edge, with 1/4 in
/// dowels: the dowel's own most is the edge over the diameter, 1200 /
/// 1/4 = 4800, past the 4096 of anything Kerf takes in one joint, so the
/// panel offers 1 to 4096.
#[test]
fn the_most_dowels_offered_is_no_more_than_the_door_takes() {
    use kerf_joints::made_up::{joined, lying, part_at, plus, stock};
    let board = stock("board", inches_64(256), inches_64(48));
    let facing = lying(plus(Axis::X), plus(Axis::Y)).unwrap();
    let long = inches_64(76_800);
    let parts = vec![
        part_at(
            1,
            "Left board",
            &board,
            long,
            facing,
            kerf_core::Point3::default(),
        ),
        part_at(
            2,
            "Right board",
            &board,
            long,
            facing,
            kerf_core::Point3::new(
                inches_64(256),
                kerf_core::Length::ZERO,
                kerf_core::Length::ZERO,
            ),
        ),
    ];
    let document = joined(&Dowel, vec![board], parts, Vec::new()).unwrap();
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits, "{:?}", worked.findings);
    let count = worked
        .values
        .as_ref()
        .unwrap()
        .0
        .iter()
        .find(|resolved| resolved.key == "count")
        .unwrap();
    assert_eq!(
        count.limits,
        kerf_joints::Limits::Count {
            least: 1,
            most: 4096
        }
    );
}
