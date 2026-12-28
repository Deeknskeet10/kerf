// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The dovetail, worked by hand.
//!
//! Every case stands as `case_corner::turned` puts it: the board that
//! meets, part 1, on its edge along the world's +X from the origin, its
//! thickness along Y; the board it meets, part 2, on its edge along +Y,
//! its thickness along X from the first's end, and the first's outer face
//! level with the second's far end. The joint runs up the world's Z. The
//! tail board is named Side, and the pin board Front or Back.
//!
//! The slope is a rise across the board for a run along it: 1 in 8 takes
//! 1 in across off each side of a tail for every 8 in of its length. The
//! made-up wood is a hardwood, so 1 in 8 is worked out unless a case makes
//! it a softwood. A tail is a trapezoid on its board's face, wide at its
//! end and narrow at its shoulder; it goes through its board's thickness.
//! A tail `wide` at its end, `long` and with `flare` taken off each side
//! has a face of (wide + wide - 2 flare) / 2 x long = (wide - flare) x
//! long, a whole number of nm2 as the flare is.
//!
//! The volumes here are judged on the mesh, against the figure worked by
//! hand.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Document, PartId, Setting, Value};
use kerf_geom::{Solid, Stance, Volume, measure, part_blank};
use kerf_joints::made_up::{inches_64, joined, lying, part_at, plus, stock};
use kerf_joints::{Derived, Dovetail, JointKind, JointState, Level, Registry, Worked, derive};

const FIRST: PartId = PartId::new(1);
const SECOND: PartId = PartId::new(2);

fn case(name: &str) -> Document {
    Dovetail
        .cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("no case {name}"))
        .document
}

fn worked(document: &Document) -> (Derived, Worked) {
    let derived = derive(document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap().clone();
    assert_eq!(worked.state, JointState::Fits, "{:?}", worked.findings);
    (derived, worked)
}

/// What a part loses from its blank, on the mesh.
fn removed(derived: &Derived, part: PartId) -> Volume {
    let blank: Solid = part_blank(derived.parts[&part].blank).unwrap().into();
    measure(&blank)
        .unwrap()
        .volume
        .less(measure(&derived.parts[&part].solid).unwrap().volume)
}

/// The tails' volume: each `(wide - flare) x long`, through `thickness`.
fn tails(wide: &[i128], flare: i128, long: i128, thickness: i128) -> i128 {
    wide.iter().map(|wide| (wide - flare) * long).sum::<i128>() * thickness
}

fn assert_removed(derived: &Derived, part: PartId, nm3: i128) {
    let found = removed(derived, part);
    assert!(
        found.equals(Volume::from_nm3(nm3)),
        "{part} loses {found}, and by hand {}",
        Volume::from_nm3(nm3)
    );
}

/// Two boards 3/4 in thick and 6 in (152,400,000 nm) wide, through, the
/// tails on the side, which meets the front. As worked out:
///
/// - the slope 1 in 8, the made-up wood being a hardwood;
/// - half pins half the tail board's thickness, 3/8 in (9,525,000 nm);
/// - pins a third of it, 1/4 in (6,350,000 nm);
/// - tails 2 in apart: (6 - 2 x 3/8 + 1/4) / 2 = 2.75, nearest 3.
///
/// At the tails' ends the width is shared as 3/8 + 3 tails + 2 pins of
/// 1/4 + 3/8 in, so the tails share 152,400,000 - 19,050,000 - 12,700,000
/// = 120,650,000 nm: 40,216,666 each and 2 left, one to each end tail,
/// 40,216,667 + 40,216,666 + 40,216,667. The tails are as long as the
/// front is thick, 19,050,000 nm, and the flare is 19,050,000 / 8 =
/// 2,381,250 nm. The tails hold (120,650,000 - 3 x 2,381,250) x
/// 19,050,000 x 19,050,000 = 113,506,250 x 19,050,000^2 nm3, which the
/// front loses; the side grows 3/4 x 6 x 3/4 in and loses the rest,
/// (152,400,000 - 113,506,250) x 19,050,000^2 = 38,893,750 x 19,050,000^2.
#[test]
fn three_tails_through_three_quarter_boards() {
    let document = case("a drawer corner of 3/4 in boards, through, defaults");
    let (derived, worked) = worked(&document);
    assert!(worked.findings.is_empty(), "{:?}", worked.findings);
    let values = worked.values.as_ref().unwrap();
    assert_eq!(values.slope("slope"), Some((1, 8)));
    assert_eq!(values.count("tails"), Some(3));
    let held = tails(
        &[40_216_667, 40_216_666, 40_216_667],
        2_381_250,
        19_050_000,
        19_050_000,
    );
    assert_eq!(held, 113_506_250 * 19_050_000_i128.pow(2));
    assert_removed(&derived, SECOND, held);
    assert_removed(&derived, FIRST, 38_893_750 * 19_050_000_i128.pow(2));
    let result = worked.result.as_ref().unwrap();
    assert_eq!(result.cuts[0].grows[0].by.nm(), 19_050_000);
    // It comes apart along the front's length, not along the side's.
    assert_eq!(result.steps.len(), 1);
    assert_eq!(result.steps[0].travel.nm(), 19_050_000);
    assert_eq!(result.steps[0].along.axis, Axis::Y);
}

/// The same boards half-blind. The lap is what is left of the front's 3/4
/// in when the sockets go three quarters of it, 9/16 in, deep: 3/16 in.
/// The tails are 9/16 in, 14,287,500 nm, long, and the side grows that
/// much. 14,287,500 / 8 = 1,785,937.5, so the flare is 1,785,938 nm, a
/// half going up. The tails hold (120,650,000 - 3 x 1,785,938) x
/// 14,287,500 x 19,050,000 = 115,292,186 x 14,287,500 x 19,050,000 nm3.
/// The front keeps its outer face whole: it loses only the sockets.
#[test]
fn three_tails_half_blind() {
    let document = case("a drawer corner of 3/4 in boards, half-blind");
    let (derived, worked) = worked(&document);
    let values = worked.values.as_ref().unwrap();
    assert_eq!(values.toggle("half-blind"), Some(true));
    assert_eq!(values.length("lap").unwrap().nm(), 4_762_500);
    let held = tails(
        &[40_216_667, 40_216_666, 40_216_667],
        1_785_938,
        14_287_500,
        19_050_000,
    );
    assert_eq!(held, 115_292_186 * 14_287_500 * 19_050_000);
    assert_removed(&derived, SECOND, held);
    let growth: i128 = 14_287_500 * 152_400_000 * 19_050_000;
    assert_removed(&derived, FIRST, growth - held);
    assert_eq!(
        worked.result.as_ref().unwrap().cuts[0].grows[0].by.nm(),
        14_287_500
    );
}

/// Softwood boards 1/4 in thick and 2 in wide, four tails set, so 1 in 6:
/// half pins of half the 1/4 in, 1/8 in, are raised to the 1/4 in an edge
/// needs; pins of a third of it, to the nearest 1/16 in, 1/16 in, are
/// raised to 1/8 in. Each tail is (2 - 1/2 - 3 x 1/8) / 4 = 9/32 in,
/// 7,143,750 nm, wide at its end.
///
/// The tails are 1/4 in, 6,350,000 nm, long, and 6,350,000 / 6 is
/// 1,058,333.33...: the flare is 1,058,333 nm, the corners moved by a
/// third of a nanometre. Each tail's face is (7,143,750 - 1,058,333) x
/// 6,350,000 = 6,085,417 x 6,350,000 nm2, through 1/4 in.
#[test]
fn four_tails_in_thin_softwood_with_their_corners_moved_to_the_grid() {
    let document = case("thin softwood boards, four tails");
    let (derived, worked) = worked(&document);
    let values = worked.values.as_ref().unwrap();
    assert_eq!(values.slope("slope"), Some((1, 6)));
    assert_eq!(values.length("half-pin-width").unwrap().nm(), 6_350_000);
    assert_eq!(values.length("pin-width").unwrap().nm(), 3_175_000);
    let held = tails(&[7_143_750; 4], 1_058_333, 6_350_000, 6_350_000);
    assert_eq!(held, 4 * 6_085_417 * 6_350_000_i128.pow(2));
    assert_removed(&derived, SECOND, held);
    let growth: i128 = 6_350_000 * 50_800_000 * 6_350_000;
    assert_removed(&derived, FIRST, growth - held);
}

/// The slope follows the wood the tail board is made of: 1 in 8 in a
/// hardwood, 1 in 6 in a softwood, and 1 in 6 in a panel.
#[test]
fn the_slope_is_chosen_by_the_wood() {
    let slope = |name| {
        let (_, worked) = worked(&case(name));
        worked.values.as_ref().unwrap().slope("slope")
    };
    assert_eq!(slope("one tail"), Some((1, 8)));
    assert_eq!(slope("softwood boards, one in six"), Some((1, 6)));
    assert_eq!(slope("plywood boards, one in six"), Some((1, 6)));
}

/// From 1 in 4 to 1 in 8 nothing is said. Outside it, a note that the
/// slope is unusual, and no claim that it fails. Half pins under 1/4 in
/// are warned about.
#[test]
fn slopes_out_of_the_usual_are_noted_and_thin_half_pins_warned_about() {
    let with = |settings: Vec<Setting>| {
        let mut contents = case("one tail").contents().clone();
        contents.joints[0].settings = settings;
        let document = Document::new(contents).unwrap();
        let (_, worked) = worked(&document);
        worked
            .findings
            .iter()
            .map(|finding| (finding.level, finding.says.show(&document)))
            .collect::<Vec<_>>()
    };
    let slope = |rise, run| vec![Setting::new("slope", Value::Slope { rise, run })];
    assert!(with(slope(1, 4)).is_empty());
    assert!(with(slope(1, 8)).is_empty());
    let unusual = "is unusual: dovetails cut by hand run from 1 in 5 to 1 in 8, and a dovetail \
                   jig's 14 degree bit cuts about 1 in 4.";
    assert_eq!(
        with(slope(1, 3)),
        vec![(Level::Note, format!("A slope of 1 in 3 {unusual}"))]
    );
    assert_eq!(
        with(slope(1, 9)),
        vec![(Level::Note, format!("A slope of 1 in 9 {unusual}"))]
    );
    let thin_edges = with(vec![Setting::new(
        "half-pin-width",
        Value::Length(inches_64(8)),
    )]);
    assert_eq!(thin_edges.len(), 1, "{thin_edges:?}");
    assert_eq!(thin_edges[0].0, Level::Warning);
    assert!(thin_edges[0].1.contains("1/8\""), "{}", thin_edges[0].1);
}

/// A back 1/2 in thick and 4 1/2 in wide between sides 1/2 in thick and
/// 5 in wide, lifted 1/2 in so that its top is level with theirs, the
/// tails on the side, which runs past the back. The joint runs over the
/// back's 4 1/2 in, 114,300,000 nm.
///
/// The tail board is the side, 1/2 in: half pins 1/4 in (6,350,000), pins
/// a sixth of an inch to the nearest 1/16, 3/16 in (4,762,500). Tails 2 in
/// apart: (4 1/2 - 1/2 + 3/16) / 2 = 2.09, nearest 2. They share
/// 114,300,000 - 12,700,000 - 4,762,500 = 96,837,500 nm, 48,418,750
/// each. They are as long as the back is thick, 12,700,000 nm, and the
/// flare is 12,700,000 / 8 = 1,587,500.
///
/// The tails hold (96,837,500 - 2 x 1,587,500) x 12,700,000 x 12,700,000
/// = 93,662,500 x 12,700,000^2 nm3. The back grows 1/2 in over its 4 1/2
/// in end, 114,300,000 x 12,700,000^2, keeps the pins and loses the tails'
/// room, 93,662,500 x 12,700,000^2. The side loses the pins' room, the
/// square less the tails: (114,300,000 - 93,662,500) x 12,700,000^2 =
/// 20,637,500 x 12,700,000^2; its 1/2 in below the back is left whole.
#[test]
fn a_narrower_back_with_the_tails_on_the_side_that_runs_past() {
    let document =
        case("a narrower back between the sides, above the bottom, the tails on the side");
    let (derived, worked) = worked(&document);
    assert!(worked.findings.is_empty(), "{:?}", worked.findings);
    let values = worked.values.as_ref().unwrap();
    assert_eq!(values.count("tails"), Some(2));
    assert_eq!(values.length("pin-width").unwrap().nm(), 4_762_500);
    let held = tails(&[48_418_750; 2], 1_587_500, 12_700_000, 12_700_000);
    assert_eq!(held, 93_662_500 * 12_700_000_i128.pow(2));
    assert_removed(&derived, FIRST, held);
    assert_removed(&derived, SECOND, 20_637_500 * 12_700_000_i128.pow(2));
    // The back is drawn back off the side along its own length, its Z.
    let step = &worked.result.as_ref().unwrap().steps[0];
    assert_eq!(step.travel.nm(), 12_700_000);
    assert_eq!(step.along.axis, Axis::Z);
}

/// A side 1/2 in thick and 6 in wide into a front 3/4 in thick and 7 in
/// wide that stands 1/2 in below it. The joint runs over the side's 6 in.
/// Half pins 1/4 in, pins 3/16 in, tails 2 in apart: (6 - 1/2 + 3/16) / 2
/// = 2.84, nearest 3. They share 152,400,000 - 12,700,000 - 9,525,000 =
/// 130,175,000 nm: 43,391,666 each and 2 left, to the end tails. They are
/// 3/4 in long, the flare 2,381,250.
///
/// The tails hold (130,175,000 - 3 x 2,381,250) x 19,050,000 x 12,700,000
/// = 123,031,250 x 19,050,000 x 12,700,000 nm3, which the front loses.
/// The side grows 3/4 in over its 6 in end and loses the rest:
/// (152,400,000 - 123,031,250) x 19,050,000 x 12,700,000 = 29,368,750 x
/// 19,050,000 x 12,700,000.
#[test]
fn a_taller_front_is_jointed_where_it_overlaps_the_side() {
    let document = case("a front taller than the side, standing past both its edges");
    let (derived, _) = worked(&document);
    let held = tails(
        &[43_391_667, 43_391_666, 43_391_667],
        2_381_250,
        19_050_000,
        12_700_000,
    );
    assert_eq!(held, 123_031_250 * 19_050_000 * 12_700_000);
    assert_removed(&derived, SECOND, held);
    assert_removed(&derived, FIRST, 29_368_750 * 19_050_000 * 12_700_000);
}

/// The tails on the board that meets, with the boards one way, cut the
/// same solids as the tails on the board that runs past, with the boards
/// the other way.
///
/// One way, as `turned` puts it: the side, 6 in long, along X from the
/// origin, y from 5 1/4 to 6 in; the front, 6 in long, along Y from the
/// origin, x from 6 to 6 3/4 in. The other way: the side runs past, 6 3/4
/// in long, x from 0; the front is 5 1/4 in long, y from 0, its end on the
/// side's inner face and its outer face level with the side's end.
#[test]
fn the_tails_on_either_board_cut_the_same_solids() {
    let board = stock("drawer-board", inches_64(384), inches_64(48));
    let along_x = lying(plus(Axis::Z), plus(Axis::X)).unwrap();
    let along_y = lying(plus(Axis::Z), plus(Axis::Y)).unwrap();
    let at = |x, y| kerf_core::Point3::new(inches_64(x), inches_64(y), inches_64(0));
    let one_way = case("a drawer corner of 3/4 in boards, through, defaults");
    let other_way = joined(
        &Dovetail,
        vec![board.clone()],
        vec![
            part_at(1, "Side", &board, inches_64(432), along_x, at(0, 336)),
            part_at(2, "Front", &board, inches_64(336), along_y, at(384, 0)),
        ],
        vec![Setting::new("tails-on", Value::Choice("met".to_owned()))],
    )
    .unwrap();
    let (one, worked_one) = worked(&one_way);
    let (other, worked_other) = worked(&other_way);
    // The front meets the side the other way: the tails are on the part
    // that runs past.
    assert_eq!(
        worked_other.values.as_ref().unwrap().choice("tails-on"),
        Some("met")
    );
    assert_eq!(
        worked_one.values.as_ref().unwrap().choice("tails-on"),
        Some("meets")
    );
    for part in [FIRST, SECOND] {
        let in_world = |document: &Document, derived: &Derived| {
            Stance::of(&document.part(part).unwrap().placement)
                .unwrap()
                .solid(&derived.parts[&part].solid)
                .unwrap()
        };
        let (a, b) = (in_world(&one_way, &one), in_world(&other_way, &other));
        for (x, y) in [(&a, &b), (&b, &a)] {
            let left = measure(&Solid::Difference(Box::new(x.clone()), vec![y.clone()]))
                .unwrap()
                .volume;
            assert!(
                left.is_nothing(),
                "{part}: {left} of one is not in the other"
            );
        }
    }
}

/// The kind is the through dovetail; its one entry is the half-blind
/// dovetail, whose picture is the half-blind case, so the chooser does not
/// show one joint twice.
#[test]
fn the_half_blind_dovetail_is_the_kinds_one_entry() {
    assert_eq!(Dovetail.name(), "Through dovetail");
    let variants = Dovetail.variants();
    assert_eq!(variants.len(), 1);
    assert_eq!(variants[0].name, "Half-blind dovetail");
    assert_eq!(
        variants[0].settings,
        vec![Setting::new("half-blind", Value::Toggle(true))]
    );
    assert_eq!(
        Dovetail.cases()[variants[0].case].name,
        "a drawer corner of 3/4 in boards, half-blind"
    );
}
