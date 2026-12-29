// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tongue and groove, worked by hand.
//!
//! 1/64 in is 396,875 nm; 1/32 in 793,750; 1/4 in 6,350,000; 3/8 in
//! 9,525,000; 2 1/2 in 63,500,000; 6 in 152,400,000. One cubic inch is
//! 25,400,000^3 nm3.
//!
//! The kind's first case: two boards of made-up 6 by 3/4 in stock, each
//! cut 5 in wide and 6 in long, lying flat side by side with their grain
//! along the world's Y and their widths along its X, the left board from
//! the origin and the right from x = 5 in. Each board's own X is the
//! world's X and its own Y the world's -Z: its own frame has x from -2 1/2
//! to 2 1/2 in, y from -3/8 to 3/8 in, z from 0 to 6 in. The left board's
//! right face, at its own x = 2 1/2 in, is on the right board's left face.
//!
//! The tongue is on the left board, the first joined. A third of the
//! boards' 3/4 in is 1/4 in, a whole 1/16 in: the tongue is 1/4 in thick
//! and 1/4 in long, centred, so its shoulders are (3/4 - 1/4) / 2 = 1/4 in
//! each; the groove is 1/32 in deeper than the tongue is long.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Face, PartId, Point3};
use kerf_geom::{Cuboid, Solid, Volume, box_volume, measure, part_blank};
use kerf_joints::made_up::inches_64;
use kerf_joints::{Derived, JointKind, JointState, Registry, Step, TongueAndGroove, derive};

const LEFT: PartId = PartId::new(1);
const RIGHT: PartId = PartId::new(2);
const CUBIC_INCH: i128 = 25_400_000 * 25_400_000 * 25_400_000;
const REACH: i64 = 396_875;

fn cuboid(min: [i64; 3], max: [i64; 3]) -> Solid {
    Cuboid::new(
        Point3::from_nm(min[0], min[1], min[2]),
        Point3::from_nm(max[0], max[1], max[2]),
    )
    .unwrap()
    .into()
}

fn removed(derived: &Derived, part: PartId) -> i128 {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    box_volume(&blank).unwrap() - box_volume(&shaped.solid).unwrap()
}

fn removed_on_the_mesh(derived: &Derived, part: PartId) -> Volume {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    measure(&blank)
        .unwrap()
        .volume
        .less(measure(&shaped.solid).unwrap().volume)
}

/// The left board grows 1/4 in at its right edge, so it is cut 5 1/4 in
/// wide, and keeps the tongue: x from 2 1/2 in to 2 3/4 in (63,500,000 to
/// 69,850,000), y from -3/8 + 1/4 = -1/8 in to 1/8 in, the whole 6 in.
/// What it loses of its blank is the two shoulders' wood, 1/4 x (3/4 -
/// 1/4) x 6 = 0.75 in3.
///
/// The right board loses the groove, 1/4 + 1/32 = 9/32 in deep (7,143,750
/// nm), from its left face at x = -2 1/2 in and 1/64 in past it, through
/// both ends: 9/32 x 1/4 x 6 = 0.421875 in3. The 1/32 in past the tongue's
/// end is a void of 1/32 x 1/4 x 6 = 0.046875 in3.
#[test]
fn a_tongue_a_third_of_the_boards_in_a_groove_1_32_in_deeper() {
    let document = TongueAndGroove.cases().remove(0).document;
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("tongue-thickness"), Some(inches_64(16)));
    assert_eq!(values.length("tongue-length"), Some(inches_64(16)));
    assert_eq!(values.length("shoulder"), Some(inches_64(16)));
    assert_eq!(values.length("groove-deeper"), Some(inches_64(2)));

    let left = &derived.parts[&LEFT];
    assert_eq!(left.growth, [(Face::Right, inches_64(16))]);
    assert_eq!(left.blank.width, inches_64(336));
    assert_eq!(left.features[0].piece.label, "tongue");
    assert_eq!(
        left.features[0].piece.solid,
        cuboid(
            [63_500_000, -3_175_000, 0],
            [69_850_000, 3_175_000, 152_400_000]
        )
    );
    assert_eq!(removed(&derived, LEFT) * 100, 75 * CUBIC_INCH);

    let right = &derived.parts[&RIGHT];
    assert_eq!(right.features[0].piece.label, "groove");
    assert_eq!(
        right.features[0].piece.solid,
        cuboid(
            [-63_500_000 - REACH, -3_175_000, -REACH],
            [-63_500_000 + 7_143_750, 3_175_000, 152_400_000 + REACH]
        )
    );
    assert_eq!(removed(&derived, RIGHT) * 1_000_000, 421_875 * CUBIC_INCH);
    assert!(removed_on_the_mesh(&derived, RIGHT).equals(Volume::from_mm3(0.421_875 * 16_387.064)));
    let result = joint.result.as_ref().unwrap();
    assert_eq!(result.voids.len(), 1);
    assert_eq!(
        result.voids[0].solid,
        cuboid(
            [-63_500_000 + 6_350_000, -3_175_000, 0],
            [-63_500_000 + 7_143_750, 3_175_000, 152_400_000]
        )
    );
    // It comes out the way it went in, as far as the tongue is long.
    assert_eq!(
        result.steps,
        [Step {
            moves: 0,
            along: Face::Left.outward(),
            travel: inches_64(16),
        }]
    );
}

/// With the tongue on the second board, the right one grows at its left
/// edge and the left one is grooved: the same solids the other way round.
#[test]
fn the_tongue_can_go_on_the_other_board() {
    let document = TongueAndGroove.cases().remove(1).document;
    let derived = derive(&document, &Registry::builtin());
    assert_eq!(derived.parts[&RIGHT].growth, [(Face::Left, inches_64(16))]);
    assert!(derived.parts[&LEFT].growth.is_empty());
    assert_eq!(removed(&derived, LEFT) * 1_000_000, 421_875 * CUBIC_INCH);
    assert_eq!(removed(&derived, RIGHT) * 100, 75 * CUBIC_INCH);
}

/// A shoulder of 3/16 in on the back face leaves the other 3/4 - 3/16 -
/// 1/4 = 5/16 in, and the groove's wall on the back face 3/16 in, less
/// than a third of the boards' 3/4 in (1/4 in): a warning.
#[test]
fn a_thin_wall_beside_the_groove_is_warned_about() {
    let document = TongueAndGroove
        .cases()
        .into_iter()
        .find(|case| case.name == "the tongue set off centre, towards the back face")
        .unwrap()
        .document;
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    let said: Vec<String> = joint
        .findings
        .iter()
        .map(|finding| finding.says.show(&document))
        .collect();
    assert_eq!(
        said,
        [
            "The groove leaves only 3/16\" of wood beside it in Right board, less than a third of \
          the boards' 3/4\". A wall that thin breaks away: make the tongue thinner, or centre it."
        ]
    );
}

/// The tongue runs along the boards' width, which their thickness does
/// not limit, and in a back it is there to hide the gap when the boards
/// shrink: so it is never shorter than 1/4 in, the bottom of Rockler's
/// range, where the grooved board is wide enough to take it. Back boards
/// 3/8 in thick, each 3 1/2 in wide: a third of 3/8 in is 1/8 in, the
/// tongue's thickness; its length is 1/4 in, not 1/8 in. Heavy planks 2 in
/// thick: a third is 5/8 in, rounded down to 1/16 in, which is more than
/// 1/4 in and stays.
#[test]
fn a_tongue_is_at_least_a_quarter_inch_long() {
    for (name, thickness, length) in [
        ("thin boards, a back", 8, 16),
        ("heavy planks, a floor", 40, 40),
        ("two 3/4 in boards, defaults", 16, 16),
    ] {
        let document = TongueAndGroove
            .cases()
            .into_iter()
            .find(|case| case.name == name)
            .unwrap()
            .document;
        let derived = derive(&document, &Registry::builtin());
        let values = derived.joints[&document.joints()[0].id]
            .values
            .clone()
            .unwrap();
        assert_eq!(
            values.length("tongue-thickness"),
            Some(inches_64(thickness)),
            "{name}"
        );
        assert_eq!(
            values.length("tongue-length"),
            Some(inches_64(length)),
            "{name}"
        );
    }
}

/// Where the grooved board is not wider than a 1/4 in tongue and its
/// 1/32 in of room, the third stands: strips 3/16 in thick and 9/32 in wide,
/// exactly 1/4 + 1/32 in, would have the groove cut right through, so they
/// take a third of 3/16 in rounded down to 1/16 in, a tongue 1/16 in long,
/// in a groove 1/16 + 1/32 = 3/32 in deep.
#[test]
fn a_narrow_board_keeps_the_third() {
    let document = TongueAndGroove
        .cases()
        .into_iter()
        .find(|case| case.name == "narrow strips, the tongue a third")
        .unwrap()
        .document;
    let derived = derive(&document, &Registry::builtin());
    let values = derived.joints[&document.joints()[0].id]
        .values
        .clone()
        .unwrap();
    assert_eq!(values.length("tongue-length"), Some(inches_64(4)));
}

/// "Tongue on" names the boards: its choices read as the parts' names.
#[test]
fn the_tongue_s_choices_name_the_boards() {
    let param = TongueAndGroove
        .params()
        .iter()
        .find(|param| param.key == "tongue-on")
        .unwrap();
    let kerf_joints::ParamKind::Choice(choices) = param.kind else {
        panic!("a choice");
    };
    let named: Vec<String> = choices
        .iter()
        .map(|choice| kerf_joints::naming(choice.label, ["Left board", "Right board"]).into_owned())
        .collect();
    assert_eq!(named, ["On Left board", "On Right board"]);
}
