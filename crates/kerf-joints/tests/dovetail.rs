// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The dovetail, worked by hand.
//!
//! Every case stands as `case_corner::boxed` puts it: a side standing on
//! its edge along the world's +Y, its thickness along X from the origin,
//! and a front on its edge along +X, its end on the side's inner face and
//! its back face level with the side's far end. The front is the tail
//! board and the side the pin board. The joint runs up the world's Z.
//!
//! The slope is a rise across the board for a run along it: 1 in 6 takes
//! 1 in across off each side of a tail for every 6 in of its length. A
//! tail is a trapezoid on the tail board's face, wide at its end and
//! narrow at the shoulder, so that it cannot be drawn out along the tail
//! board; it goes through the tail board's thickness, and the joint comes
//! apart along the pin board's length.
//!
//! The tails' corners are whole nanometres: the flare, how much the slope
//! takes off each side over the tail's length, is rounded to the nearest
//! nanometre once for the joint. The volumes here are judged on the mesh,
//! against the figure worked by hand.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, PartId, Setting, Value};
use kerf_geom::{Solid, Volume, measure, part_blank};
use kerf_joints::{Derived, Dovetail, JointKind, JointState, Level, Registry, derive};

const FRONT: PartId = PartId::new(1);
const SIDE: PartId = PartId::new(2);

fn case(name: &str) -> Document {
    Dovetail
        .cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("no case {name}"))
        .document
}

/// What a part loses from its blank, on the mesh.
fn removed(derived: &Derived, part: PartId) -> Volume {
    let blank: Solid = part_blank(derived.parts[&part].blank).unwrap().into();
    measure(&blank)
        .unwrap()
        .volume
        .less(measure(&derived.parts[&part].solid).unwrap().volume)
}

/// The trapezoid's area, in nm2, of a tail `wide` across at its end,
/// `narrow` at its shoulder and `long` from one to the other, times the
/// tail board's `thickness`: one tail's volume in nm3.
fn tail(wide: i128, narrow: i128, long: i128, thickness: i128) -> i128 {
    (wide + narrow) * long / 2 * thickness
}

fn assert_removed(derived: &Derived, part: PartId, nm3: i128) {
    let found = removed(derived, part);
    assert!(
        found.equals(Volume::from_nm3(nm3)),
        "{part} loses {found}, and by hand {}",
        Volume::from_nm3(nm3)
    );
}

/// Two boards 3/4 in thick and 6 in wide, through, as worked out:
///
/// - the slope 1 in 6, the made-up stock being softwood boards;
/// - half pins half the tail board's thickness, 3/8 in (9,525,000 nm);
/// - pins a third of it, 1/4 in (6,350,000 nm);
/// - tails as many as make each about as wide as the board is thick with
///   its pin: (6 - 2 x 3/8 + 1/4) / (3/4 + 1/4) = 5.5, rounded down, 5.
///
/// At the tails' ends the width is shared as 3/8 + 5 tails + 4 pins of
/// 1/4 + 3/8 in, so each tail is (6 - 3/4 - 1) / 5 = 0.85 in, 21,590,000
/// nm, wide. The tails are as long as the side is thick, 3/4 in,
/// 19,050,000 nm, and the slope takes 19,050,000 / 6 = 3,175,000 nm (1/8
/// in) off each side over that, so each is 21,590,000 - 6,350,000 =
/// 15,240,000 nm at the shoulder. One tail's face is (21,590,000 +
/// 15,240,000) / 2 x 19,050,000 = 350,805,750,000,000 nm2, and through the
/// front's 3/4 in it is 6.68e21 nm3, 6,682.85 mm3.
///
/// The side loses five sockets, each the tail's shape; the front grows
/// 3/4 in past its end, 3/4 x 6 x 3/4 in of blank, and keeps the five
/// tails, losing the rest.
#[test]
fn five_tails_through_three_quarter_boards() {
    let document = case("a drawer corner of 3/4 in boards, through, defaults");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    assert!(worked.findings.is_empty(), "{:?}", worked.findings);
    let values = worked.values.as_ref().unwrap();
    assert_eq!(values.slope("slope"), Some((1, 6)));
    assert_eq!(values.count("tails"), Some(5));
    let one = tail(21_590_000, 15_240_000, 19_050_000, 19_050_000);
    assert_removed(&derived, SIDE, 5 * one);
    let growth: i128 = 19_050_000 * 152_400_000 * 19_050_000;
    assert_removed(&derived, FRONT, growth - 5 * one);
    let result = worked.result.as_ref().unwrap();
    assert_eq!(result.cuts[0].grows[0].by.nm(), 19_050_000);
    // It comes apart along the side's length, not along the front's.
    assert_eq!(result.steps.len(), 1);
    assert_eq!(result.steps[0].travel.nm(), 19_050_000);
    assert_eq!(result.steps[0].along.axis, kerf_core::Axis::Y);
}

/// The same boards half-blind. The lap is what is left of the side's
/// 3/4 in when the sockets go three quarters of it, 9/16 in, deep: 3/16
/// in. The tails are 9/16 in, 14,287,500 nm, long, and the front grows
/// that much. The slope takes 14,287,500 / 6 = 2,381,250 nm off each side,
/// so a tail is 21,590,000 nm at its end and 16,827,500 at the shoulder:
/// (21,590,000 + 16,827,500) / 2 x 14,287,500 nm2 of face, through the
/// front's 3/4 in. The side keeps its outer face whole: it loses only the
/// five sockets, which stop 3/16 in short of it.
#[test]
fn five_tails_half_blind() {
    let document = case("a drawer corner of 3/4 in boards, half-blind");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    let values = worked.values.as_ref().unwrap();
    assert_eq!(values.toggle("half-blind"), Some(true));
    assert_eq!(values.length("lap").unwrap().nm(), 4_762_500);
    let one = tail(21_590_000, 16_827_500, 14_287_500, 19_050_000);
    assert_removed(&derived, SIDE, 5 * one);
    let growth: i128 = 14_287_500 * 152_400_000 * 19_050_000;
    assert_removed(&derived, FRONT, growth - 5 * one);
    assert_eq!(
        worked.result.as_ref().unwrap().cuts[0].grows[0].by.nm(),
        14_287_500
    );
}

/// Boards 1/4 in thick and 2 in wide: half pins of half the 1/4 in, 1/8
/// in, are raised to the 1/4 in an edge needs; pins of a third of it, to
/// the nearest 1/16 in, 1/16 in, are raised to 1/8 in; and (2 - 1/2 +
/// 1/8) / (1/4 + 1/8) = 4.33 tails, 4. Each tail is (2 - 1/2 - 3 x 1/8) /
/// 4 = 9/32 in, 7,143,750 nm, wide at its end.
///
/// The tails are 1/4 in, 6,350,000 nm, long, and 6,350,000 / 6 is
/// 1,058,333.33...: the flare is rounded to 1,058,333 nm, the corners
/// moved by a third of a nanometre. A tail is so 7,143,750 - 2,116,666 =
/// 5,027,084 nm at its shoulder: (7,143,750 + 5,027,084) / 2 x 6,350,000
/// = 38,642,397,950,000 nm2 of face, through 1/4 in.
#[test]
fn four_tails_in_thin_boards_with_their_corners_moved_to_the_grid() {
    let document = case("thin boards");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    let values = worked.values.as_ref().unwrap();
    assert_eq!(values.count("tails"), Some(4));
    assert_eq!(values.length("half-pin-width").unwrap().nm(), 6_350_000);
    assert_eq!(values.length("pin-width").unwrap().nm(), 3_175_000);
    let one = tail(7_143_750, 5_027_084, 6_350_000, 6_350_000);
    assert_eq!(one, 38_642_397_950_000 * 6_350_000);
    assert_removed(&derived, SIDE, 4 * one);
    let growth: i128 = 6_350_000 * 50_800_000 * 6_350_000;
    assert_removed(&derived, FRONT, growth - 4 * one);
}

/// A hardwood board takes the shallower slope, 1 in 8.
#[test]
fn hardwood_takes_one_in_eight() {
    let document = case("hardwood boards, one in eight");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.values.as_ref().unwrap().slope("slope"), Some((1, 8)));
}

/// A slope steeper than 1 in 5 and one shallower than 1 in 8 are warned
/// about; half pins under 1/4 in too.
#[test]
fn slopes_and_half_pins_out_of_the_usual_are_warned_about() {
    let with = |settings: Vec<Setting>| {
        let mut contents = case("a drawer corner of 3/4 in boards, through, defaults")
            .contents()
            .clone();
        contents.joints[0].settings = settings;
        let document = Document::new(contents).unwrap();
        let derived = derive(&document, &Registry::builtin());
        let worked = derived.joints.values().next().unwrap().clone();
        assert_eq!(worked.state, JointState::Fits);
        worked
            .findings
            .iter()
            .filter(|finding| finding.level == Level::Warning)
            .map(|finding| finding.says.show(&document))
            .collect::<Vec<String>>()
    };
    let steep = with(vec![Setting::new(
        "slope",
        Value::Slope { rise: 1, run: 4 },
    )]);
    assert_eq!(steep.len(), 1, "{steep:?}");
    assert!(steep[0].contains("1 in 4"), "{}", steep[0]);
    let shallow = with(vec![Setting::new(
        "slope",
        Value::Slope { rise: 1, run: 10 },
    )]);
    assert_eq!(shallow.len(), 1, "{shallow:?}");
    let thin_edges = with(vec![Setting::new(
        "half-pin-width",
        Value::Length(kerf_joints::made_up::inches_64(8)),
    )]);
    assert_eq!(thin_edges.len(), 1, "{thin_edges:?}");
    assert!(thin_edges[0].contains("1/8\""), "{}", thin_edges[0]);
    assert!(
        with(vec![Setting::new(
            "slope",
            Value::Slope { rise: 1, run: 5 }
        )])
        .is_empty()
    );
}

/// The kind lists one entry, the half-blind dovetail, whose picture is
/// the half-blind case; the kind itself is the through dovetail, so the
/// chooser does not show one joint twice.
#[test]
fn the_half_blind_dovetail_is_the_kinds_one_entry() {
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
