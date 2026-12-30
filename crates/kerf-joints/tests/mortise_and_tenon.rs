// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The mortise and tenon, worked by hand.
//!
//! The stock is made up: a rail 3 1/2 in wide and 1 1/2 in thick into a
//! post 3 1/2 in square, the sizes of the woodworking reviewer's worked
//! example. 1/64 in is 396,875 nm, so 1/16 in is 1,587,500 nm, 1/2 in
//! 12,700,000 nm and 1 in 25,400,000 nm. One cubic inch is 25.4^3 =
//! 16,387.064 mm3.
//!
//! # The frames
//!
//! The post stands at the world's origin with its own axes along the
//! world's: its right face is at x = 1 3/4 in = 44,450,000 nm, and it runs
//! from z = 0 to 30 in. The rail lies along the world's +X, 20 in long,
//! with its bottom end on the post's right face and its upper edge 26 in
//! up. In the rail's own frame (`docs/adr/0001-frames-and-the-grid.md`)
//! its X is the world's +Z (its width is upright), its Y the world's -Y
//! and its Z the world's +X. Its origin is at the middle of its bottom
//! end, (1 3/4 in, 0, 26 in - 1 3/4 in = 24 1/4 in) in the world.
//!
//! In the rail's frame the joint is laid out like this: the end at the
//! joint looks along -Z; the post's grain runs along the rail's X, which
//! is the tenon's width; its thickness is across the rail's Y. The post
//! lies from z = -3 1/2 in to 0 in the rail's frame: it is 3 1/2 in deep.
//!
//! # The defaults, from Schwarz's rules
//!
//! - Thickness: a third of the smaller of the rail's 1 1/2 in and the
//!   post's 3 1/2 in across Y, 1/2 in, already on the 1/16 in grid.
//! - Width: half the rail's 3 1/2 in, 1 3/4 in.
//! - Length: five times 1/2 in is 2 1/2 in; three quarters of the post's
//!   3 1/2 in is 2 5/8 in; the smaller, 2 1/2 in. It leaves 1 in of the
//!   post behind it.
//! - Set back from the end: the post's top is 4 in above the rail and its
//!   bottom 22 1/2 in below, so the set-back is from the rail's upper
//!   edge: (3 1/2 - 1 3/4) / 2 = 7/8 in, which centres it.
//!
//! # The tenon and the mortise
//!
//! In the rail's frame the tenon runs across X from 1 3/4 - 7/8 = 7/8 in
//! down to 7/8 - 1 3/4 = -7/8 in, across Y from -1/4 to 1/4 in, and along
//! Z from 0 to -2 1/2 in. In the post's frame, which is the world's, that
//! is x from 1 3/4 - 2 1/2 = -3/4 in to 1 3/4 in, y from -1/4 to 1/4 in,
//! z from 24 1/4 - 7/8 = 23 3/8 in to 24 1/4 + 7/8 = 25 1/8 in. The
//! mortise is that box with its open end taken 1/64 in out past the
//! post's face: x up to 1 3/4 + 1/64 in.
//!
//! Volumes:
//!
//! - Tenon: 1 3/4 x 1/2 x 2 1/2 = 2.1875 in3 = 35,846.7025 mm3.
//! - Rail: its blank grows 2 1/2 in, 3 1/2 x 1 1/2 x 2 1/2 = 13.125 in3,
//!   of which the tenon is kept: 13.125 - 2.1875 = 10.9375 in3 =
//!   179,233.5125 mm3 is cut away, the two cheeks and the two edge
//!   shoulders. Its blank is 20 + 2 1/2 = 22 1/2 in long.
//! - Post: the mortise, as large as the tenon, 2.1875 in3.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Document, Face, Length, PartId, Point3, Setting, Stock, Value};
use kerf_geom::{Cuboid, Solid, Volume, box_volume, measure};
use kerf_joints::made_up::{self, inches_64, rail_and_post, stock};
use kerf_joints::{Deed, Derived, JointState, Level, MortiseAndTenon, Registry, Step, derive};

const RAIL: PartId = PartId::new(1);
const POST: PartId = PartId::new(2);

/// One cubic inch in cubic nanometres: 25,400,000^3.
const CUBIC_INCH: i128 = 25_400_000 * 25_400_000 * 25_400_000;

fn rail() -> Stock {
    stock("rail", inches_64(224), inches_64(96))
}

fn post() -> Stock {
    stock("post", inches_64(224), inches_64(224))
}

fn joined(top: i64, settings: Vec<Setting>) -> Document {
    made_up::joined(
        &MortiseAndTenon,
        vec![rail(), post()],
        rail_and_post(
            &rail(),
            &post(),
            inches_64(1280),
            inches_64(1920),
            inches_64(top),
            false,
        ),
        settings,
    )
    .unwrap()
}

fn worked(document: &Document) -> Derived {
    derive(document, &Registry::builtin())
}

fn cuboid(min: [i64; 3], max: [i64; 3]) -> Solid {
    Cuboid::new(
        Point3::from_nm(min[0], min[1], min[2]),
        Point3::from_nm(max[0], max[1], max[2]),
    )
    .unwrap()
    .into()
}

/// The volume taken from a part: its blank less its finished solid, both
/// exact.
fn removed(_: &Document, derived: &Derived, part: PartId) -> i128 {
    let shaped = &derived.parts[&part];
    let blank = kerf_geom::part_blank(shaped.blank).unwrap();
    box_volume(&blank.into()).unwrap() - box_volume(&shaped.solid).unwrap()
}

/// The volume a mesh of the part's blank less its finished solid gives.
fn removed_on_the_mesh(derived: &Derived, part: PartId) -> Volume {
    let shaped = &derived.parts[&part];
    let blank: Solid = kerf_geom::part_blank(shaped.blank).unwrap().into();
    measure(&blank)
        .unwrap()
        .volume
        .less(measure(&shaped.solid).unwrap().volume)
}

#[test]
fn a_rail_into_a_post_takes_schwarzs_tenon() {
    let document = joined(1664, Vec::new());
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);

    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.toggle("through"), Some(false));
    assert_eq!(values.length("thickness"), Some(inches_64(32)));
    assert_eq!(values.length("width"), Some(inches_64(112)));
    assert_eq!(values.length("length"), Some(inches_64(160)));
    assert_eq!(values.length("set-back"), Some(inches_64(56)));
    assert_eq!(values.length("proud"), Some(Length::ZERO));
    assert!(!values.get("proud").unwrap().applies);
    assert!(values.get("length").unwrap().applies);
    assert!(values.0.iter().all(|value| !value.set));

    // The rail grows 2 1/2 in at its bottom end and keeps the tenon there.
    let rail = &derived.parts[&RAIL];
    assert_eq!(rail.growth, [(Face::Bottom, inches_64(160))]);
    assert_eq!(rail.blank.length, inches_64(1440));
    assert_eq!(rail.blank.width, inches_64(224));
    let tenon = cuboid(
        [-22_225_000, -6_350_000, -63_500_000],
        [22_225_000, 6_350_000, 0],
    );
    assert_eq!(rail.features.len(), 1);
    assert_eq!(rail.features[0].deed, Deed::Kept);
    assert_eq!(rail.features[0].piece.label, "tenon");
    assert_eq!(rail.features[0].piece.solid, tenon);

    // The mortise in the post's frame.
    let post = &derived.parts[&POST];
    assert!(post.growth.is_empty());
    assert_eq!(post.blank, document.size_of(POST).unwrap());
    let mortise = cuboid(
        [-19_050_000, -6_350_000, 593_725_000],
        [44_450_000 + 396_875, 6_350_000, 638_175_000],
    );
    assert_eq!(post.features[0].deed, Deed::Removed);
    assert_eq!(post.features[0].piece.label, "mortise");
    assert_eq!(post.features[0].piece.solid, mortise);

    // 10.9375 in3 from the rail and 2.1875 in3 from the post, exactly, and
    // so on the mesh within the contract's rule.
    assert_eq!(
        removed(&document, &derived, RAIL) * 10_000,
        109_375 * CUBIC_INCH
    );
    assert_eq!(
        removed(&document, &derived, POST) * 10_000,
        21_875 * CUBIC_INCH
    );
    assert!(removed_on_the_mesh(&derived, RAIL).equals(Volume::from_mm3(179_233.512_5)));
    assert!(removed_on_the_mesh(&derived, POST).equals(Volume::from_mm3(35_846.702_5)));

    // It comes apart by the rail drawing back along its own +Z, 2 1/2 in.
    let result = joint.result.as_ref().unwrap();
    assert_eq!(
        result.steps,
        [Step {
            moves: 0,
            along: Face::Top.outward(),
            travel: inches_64(160),
        }]
    );
    assert!(result.voids.is_empty());
    // Marked in the middle of where the rail meets the post: on its right
    // face, 24 1/4 in up.
    assert_eq!(joint.at, Point3::from_nm(44_450_000, 0, 615_950_000));
}

/// Through and flush: the tenon is as long as the post is deep, 3 1/2 in,
/// and the mortise reaches out past both faces of the post. The rail
/// loses 3 1/2 x 1 1/2 x 3 1/2 - 1 3/4 x 1/2 x 3 1/2 = 18.375 - 3.0625 =
/// 15.3125 in3, and the post 3.0625 in3. Standing 1/8 in proud the tenon
/// is 3 5/8 in long and the rail loses (5.25 - 0.875) x 3.625 =
/// 15.859375 in3; the post loses the same 3.0625 in3.
#[test]
fn a_through_tenon_ends_level_with_the_far_side_or_proud_of_it() {
    let flush = joined(1664, vec![Setting::new("through", Value::Toggle(true))]);
    let derived = worked(&flush);
    let joint = &derived.joints[&flush.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    let values = joint.values.as_ref().unwrap();
    assert!(values.get("through").unwrap().set);
    assert_eq!(values.length("length"), Some(inches_64(224)));
    assert!(!values.get("length").unwrap().applies);
    assert!(values.get("proud").unwrap().applies);
    assert_eq!(
        derived.parts[&RAIL].growth,
        [(Face::Bottom, inches_64(224))]
    );
    assert_eq!(
        removed(&flush, &derived, RAIL) * 10_000,
        153_125 * CUBIC_INCH
    );
    assert_eq!(
        removed(&flush, &derived, POST) * 10_000,
        30_625 * CUBIC_INCH
    );
    let Solid::Difference(_, cuts) = &derived.parts[&POST].solid else {
        panic!("the post has a mortise cut out of it");
    };
    // From 1 3/4 in back past the post's left face to 1/64 in past its
    // right face.
    assert_eq!(
        cuts[0],
        cuboid(
            [-44_450_000 - 396_875, -6_350_000, 593_725_000],
            [44_450_000 + 396_875, 6_350_000, 638_175_000]
        )
    );

    let proud = joined(
        1664,
        vec![
            Setting::new("through", Value::Toggle(true)),
            Setting::new("proud", Value::Length(inches_64(8))),
        ],
    );
    let derived = worked(&proud);
    assert_eq!(
        derived.parts[&RAIL].growth,
        [(Face::Bottom, inches_64(232))]
    );
    assert_eq!(
        removed(&proud, &derived, RAIL) * 1_000_000,
        15_859_375 * CUBIC_INCH
    );
    assert_eq!(
        removed(&proud, &derived, POST) * 10_000,
        30_625 * CUBIC_INCH
    );
}

/// A blind mortise 1/8 in deeper than its 2 1/2 in tenon: the post loses
/// 1 3/4 x 1/2 x 2 5/8 = 2.296875 in3, and the space past the tenon,
/// 1 3/4 x 1/2 x 1/8 = 0.109375 in3, is a declared void in the post.
#[test]
fn a_deeper_mortise_leaves_a_declared_void() {
    let document = joined(
        1664,
        vec![Setting::new("mortise-deeper", Value::Length(inches_64(8)))],
    );
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    assert_eq!(
        removed(&document, &derived, POST) * 1_000_000,
        2_296_875 * CUBIC_INCH
    );
    let result = joint.result.as_ref().unwrap();
    assert_eq!(result.voids.len(), 1);
    assert_eq!(result.voids[0].within, 1);
    assert_eq!(
        box_volume(&result.voids[0].solid).unwrap() * 1_000_000,
        109_375 * CUBIC_INCH
    );
}

/// At a corner, the rail level with the post's top, the default tenon is
/// set back 7/8 in from the top: no warning. Set back nothing, the
/// mortise is open at the top of the post, and that is said; the cut
/// still reaches 1/64 in past the post's top, 30 in up.
#[test]
fn at_a_corner_the_tenon_keeps_back_from_the_end() {
    let document = joined(1920, Vec::new());
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    assert_eq!(
        joint.values.as_ref().unwrap().length("set-back"),
        Some(inches_64(56))
    );

    let open = joined(
        1920,
        vec![Setting::new("set-back", Value::Length(Length::ZERO))],
    );
    let derived = worked(&open);
    let joint = &derived.joints[&open.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    let said: Vec<String> = joint
        .findings
        .iter()
        .map(|finding| finding.says.show(&open))
        .collect();
    assert_eq!(
        said,
        [
            "The mortise is open at the end of Post. Short grain there splits easily: set the tenon \
          back from the end."
        ]
    );
    assert!(
        joint
            .findings
            .iter()
            .all(|finding| finding.level == Level::Warning)
    );
    let Solid::Difference(_, cuts) = &derived.parts[&POST].solid else {
        panic!("the post has a mortise cut out of it");
    };
    let Solid::Cuboid(mortise) = &cuts[0] else {
        panic!("the mortise is a box");
    };
    assert_eq!(mortise.max().z.nm(), 762_000_000 + 396_875);

    // Set back 1/4 in, less than the larger of the tenon's 1/2 in
    // thickness and 3/8 in: 1/2 in.
    let thin = joined(
        1920,
        vec![Setting::new("set-back", Value::Length(inches_64(16)))],
    );
    let derived = worked(&thin);
    let joint = &derived.joints[&thin.joints()[0].id];
    assert_eq!(
        joint.findings[0].says.show(&thin),
        "The mortise leaves only 1/4\" of wood at the end of Post, less than 1/2\". That short \
         grain can split out: set the tenon further back, move Rail away from the end of Post, \
         or use a half lap."
    );
    // Set back 1/2 in, it leaves as much as it needs: nothing is said.
    let enough = joined(
        1920,
        vec![Setting::new("set-back", Value::Length(inches_64(32)))],
    );
    let derived = worked(&enough);
    assert!(derived.joints[&enough.joints()[0].id].findings.is_empty());
}

/// A rail exactly midway up the 30 in post: its upper edge 1072/64 =
/// 16 3/4 in up, so it runs from 16 3/4 - 3 1/2 = 13 1/4 in up, 13 1/4 in
/// from the post's bottom and 30 - 16 3/4 = 13 1/4 in from its top. Neither
/// end is nearer, so only the joint says which edge of the rail a set-back
/// the user set is measured from: the upper, by the top of the post,
/// unless it is set to measure from the other edge. The setting applies
/// only here, and only with a set-back set: worked out, the set-back
/// centres the tenon, here 7/8 in from either edge (381 - 22.225 =
/// 358.775 to 425.45 - 22.225 = 403.225 mm), and which edge it is
/// measured from would move nothing.
///
/// Set back nothing, the 1 3/4 in tenon stands level with the rail's upper
/// edge, from 16 3/4 - 1 3/4 = 15 in up to 16 3/4 in (381 to 425.45 mm);
/// from the other edge, level with its lower edge, from 13 1/4 in up to 15 in
/// (336.55 to 381 mm). Either way the mortise runs from the tenon's tip,
/// 2 1/2 in into the post from its right face at 1 3/4 in (-19.05 mm), to
/// 1/64 in past that face, and is 1/2 in thick, centred (+-6.35 mm).
#[test]
fn a_rail_midway_measures_its_set_back_from_the_edge_the_joint_says() {
    let flush = Setting::new("set-back", Value::Length(Length::ZERO));
    let mortise_of = |document: &Document| {
        let derived = worked(document);
        let joint = &derived.joints[&document.joints()[0].id];
        assert_eq!(joint.state, JointState::Fits);
        let midway = joint
            .values
            .as_ref()
            .unwrap()
            .get("from-other-edge")
            .unwrap();
        let Solid::Difference(_, cuts) = &derived.parts[&POST].solid else {
            panic!("the post has a mortise cut out of it");
        };
        (midway.clone(), cuts[0].clone())
    };
    let mortise = |low: i64, high: i64| {
        cuboid(
            [-19_050_000, -6_350_000, low],
            [44_450_000 + 396_875, 6_350_000, high],
        )
    };

    let (midway, cut) = mortise_of(&joined(1072, Vec::new()));
    assert!(!midway.applies);
    assert_eq!(cut, mortise(358_775_000, 403_225_000));
    let (midway, cut) = mortise_of(&joined(
        1072,
        vec![Setting::new("from-other-edge", Value::Toggle(true))],
    ));
    assert!(!midway.applies);
    assert_eq!(cut, mortise(358_775_000, 403_225_000));

    let (midway, cut) = mortise_of(&joined(1072, vec![flush.clone()]));
    assert_eq!(midway.value, Value::Toggle(false));
    assert!(midway.applies && !midway.set);
    assert_eq!(cut, mortise(381_000_000, 425_450_000));

    let (midway, cut) = mortise_of(&joined(
        1072,
        vec![
            flush.clone(),
            Setting::new("from-other-edge", Value::Toggle(true)),
        ],
    ));
    assert_eq!(midway.value, Value::Toggle(true));
    assert!(midway.applies && midway.set);
    assert_eq!(cut, mortise(336_550_000, 381_000_000));

    // 1/64 in higher, the rail is nearer the top: the setting does nothing
    // and is not shown, and the tenon is level with the upper edge,
    // 1/64 in (396,875 nm) higher than before.
    let (midway, cut) = mortise_of(&joined(
        1073,
        vec![flush, Setting::new("from-other-edge", Value::Toggle(true))],
    ));
    assert!(!midway.applies);
    assert_eq!(cut, mortise(381_000_000 + 396_875, 425_450_000 + 396_875));
}

/// Odd sizes midway, the set-back worked out: a made-up rail 223/64 by
/// 97/64 in on edge into a post 225/64 in square and 1921/64 in long, its
/// upper edge 1072/64 in up, so 849/64 in from either end of the post.
///
/// In nanometres: the rail is 223 x 396,875 = 88,503,125 wide, its upper
/// edge at 1072 x 396,875 = 425,450,000 and its lower at 425,450,000 -
/// 88,503,125 = 336,946,875. The tenon is half the rail, 1 3/4 in less a
/// bit, rounded down to 1 11/16 in = 42,862,500 wide, leaving 88,503,125 -
/// 42,862,500 = 45,640,625, odd. Centred across the rail by its own sides,
/// as across its thickness, the low side gets 45,640,625 div 2 =
/// 22,820,312 of it and the high side 22,820,313. The rail's own X, its
/// width, runs up the post, so the tenon runs from 336,946,875 +
/// 22,820,312 = 359,767,187 up to 359,767,187 + 42,862,500 = 402,629,687.
/// (Measured from the post's top by the worked-out set-back of 22,820,312,
/// as before this round, it ran 1 nm higher, to 402,629,688.)
///
/// Across X: the tenon is 1/2 in thick (a third of the rail's 97/64 in,
/// rounded down to 1/16 in) and 5 x 1/2 = 2 1/2 in = 63,500,000 long, less
/// than three quarters of the post's 225/64 in rounded down (2 5/8 in).
/// The post's right face is at 89,296,875 - 44,648,437 = 44,648,438, so
/// the mortise runs from 44,648,438 - 63,500,000 = -18,851,562 to 1/64 in
/// past that face, 45,045,313; across Y, 1/2 in centred, +-6,350,000.
#[test]
fn an_odd_rail_midway_is_centred_by_its_own_sides() {
    let (rail, post) = (
        stock("odd-rail", inches_64(223), inches_64(97)),
        stock("odd-post", inches_64(225), inches_64(225)),
    );
    let document = made_up::joined(
        &MortiseAndTenon,
        vec![rail.clone(), post.clone()],
        rail_and_post(
            &rail,
            &post,
            inches_64(1279),
            inches_64(1921),
            inches_64(1072),
            false,
        ),
        Vec::new(),
    )
    .unwrap();
    let derived = worked(&document);
    assert_eq!(
        derived.joints[&document.joints()[0].id].state,
        JointState::Fits
    );
    let Solid::Difference(_, cuts) = &derived.parts[&POST].solid else {
        panic!("the post has a mortise cut out of it");
    };
    assert_eq!(
        cuts[0],
        cuboid(
            [-18_851_562, -6_350_000, 359_767_187],
            [45_045_313, 6_350_000, 402_629_687]
        )
    );
}

/// A made-up 1x4, 3 1/2 in by 3/4 in, laid flat into the post with its
/// upper face level with the post's top, 30 in up. The tenon follows the
/// rail and lies flat: its thickness, a third of the rail's 3/4 in (the
/// smaller beside the post's 30 in along that way), is 1/4 in, upright,
/// along the post's grain; centred on the rail it stands (3/4 - 1/4) / 2
/// = 1/4 in below the post's top. That is less than the larger of the
/// tenon's thickness and 3/8 in, 3/8 in: the wood left at the end of the
/// post, along whichever way runs along its grain, can split out. The
/// set-back is across the post's grain here and cannot help, so the words
/// offer what can: move the rail, or a half lap.
///
/// It is also more than six times as wide as it is thick: 1 3/4 in (half
/// of 3 1/2 in) by 1/4 in.
#[test]
fn a_flat_rail_level_with_the_top_of_a_post_leaves_too_little_above_its_mortise() {
    let board = stock("one-by-four", inches_64(224), inches_64(48));
    let document = made_up::joined(
        &MortiseAndTenon,
        vec![board.clone(), post()],
        rail_and_post(
            &board,
            &post(),
            inches_64(1280),
            inches_64(1920),
            inches_64(1920),
            true,
        ),
        Vec::new(),
    )
    .unwrap();
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("thickness"), Some(inches_64(16)));
    assert_eq!(values.length("width"), Some(inches_64(112)));
    let said: Vec<String> = joint
        .findings
        .iter()
        .map(|finding| finding.says.show(&document))
        .collect();
    assert_eq!(
        said,
        [
            "The tenon is 1 3/4\" wide and 1/4\" thick, more than six times as wide as it is \
             thick. The rail shrinks and swells across its width and the mortise does not, so \
             a tenon that wide works loose: make it narrower with a haunch beside it, a \
             haunched tenon, or cut it as two tenons with a gap between them, which Kerf does \
             not draw yet.",
            "The mortise leaves only 1/4\" of wood at the end of Post, less than 3/8\". That \
             short grain can split out: move Rail away from the end of Post, or use a half lap."
        ]
    );
    assert!(
        joint
            .findings
            .iter()
            .all(|finding| finding.level == Level::Warning)
    );
}

/// The rail on edge moved 1 in towards the post's face at y = 1 3/4 in,
/// so that its face is flush with the post's: y from 1/4 to 1 3/4 in.
/// With the default 1/2 in tenon, centred on the rail, y from 3/4 to
/// 1 1/4 in, the wall left beside the mortise is 1 3/4 - 1 1/4 = 1/2 in,
/// exactly the tenon's thickness: nothing is said. A 3/4 in tenon, y from
/// 5/8 to 1 3/8 in, leaves 3/8 in, thinner than the tenon (American
/// Woodworker: the sides of the mortise at least as thick as the tenon).
#[test]
fn a_mortise_wall_thinner_than_the_tenon_is_warned_about() {
    let flush = |settings: Vec<Setting>| {
        let mut parts = rail_and_post(
            &rail(),
            &post(),
            inches_64(1280),
            inches_64(1920),
            inches_64(1664),
            false,
        );
        parts[0].placement.origin.y = inches_64(64);
        made_up::joined(&MortiseAndTenon, vec![rail(), post()], parts, settings).unwrap()
    };
    let document = flush(Vec::new());
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);

    let thick = flush(vec![Setting::new(
        "thickness",
        Value::Length(inches_64(48)),
    )]);
    let derived = worked(&thick);
    let said: Vec<String> = derived.joints[&thick.joints()[0].id]
        .findings
        .iter()
        .map(|finding| finding.says.show(&thick))
        .collect();
    assert_eq!(
        said,
        [
            "The mortise leaves only 3/8\" of wood beside it in Post, thinner than the tenon is \
          thick (3/4\"). The walls of a mortise want to be at least as thick as the tenon: \
          make the tenon thinner, or move Rail in from the face of Post."
        ]
    );
}

/// The SPEC's example: a blind mortise 3 3/8 in deep in a post 3 1/2 in
/// deep leaves 1/8 in on the far side, less than a quarter of the depth.
#[test]
fn a_mortise_that_leaves_little_wood_behind_it_says_so() {
    let document = joined(
        1664,
        vec![Setting::new("length", Value::Length(inches_64(216)))],
    );
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    let said: Vec<String> = joint
        .findings
        .iter()
        .map(|finding| finding.says.show(&document))
        .collect();
    assert_eq!(
        said,
        ["The mortise leaves 1/8\" of wood on the far side of Post."]
    );
}

/// A short tenon, and a wide thin one, are warned about by Schwarz's
/// rules: at least five times the thickness long, at most six times it
/// wide.
#[test]
fn a_short_or_wide_tenon_is_warned_about() {
    let document = joined(
        1664,
        vec![
            Setting::new("length", Value::Length(inches_64(64))),
            Setting::new("thickness", Value::Length(inches_64(16))),
            Setting::new("width", Value::Length(inches_64(112))),
        ],
    );
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    let said: Vec<String> = joint
        .findings
        .iter()
        .map(|finding| finding.says.show(&document))
        .collect();
    assert_eq!(
        said,
        [
            "The tenon goes 1\" into Post, less than five times its thickness: a tenon up to \
             1 1/4\" fits here and holds better.",
            "The tenon is 1 3/4\" wide and 1/4\" thick, more than six times as wide as it is \
             thick. The rail shrinks and swells across its width and the mortise does not, so \
             a tenon that wide works loose: make it narrower with a haunch beside it, a \
             haunched tenon, or cut it as two tenons with a gap between them, which Kerf does \
             not draw yet."
        ]
    );
}

/// A blind tenon shorter than twice its thickness is warned about whether
/// or not a longer one fits (American Woodworker: "a tenon should be at
/// least twice as long as it is thick."). The default 1/2 in tenon set
/// 3/4 in long is short of twice 1/2 in, 1 in, and of the 2 1/2 in that
/// fits.
#[test]
fn a_tenon_shorter_than_twice_its_thickness_is_warned_about() {
    let document = joined(
        1664,
        vec![Setting::new("length", Value::Length(inches_64(48)))],
    );
    let derived = worked(&document);
    let said: Vec<String> = derived.joints[&document.joints()[0].id]
        .findings
        .iter()
        .map(|finding| finding.says.show(&document))
        .collect();
    assert_eq!(
        said,
        [
            "The tenon goes 3/4\" into Post, less than five times its thickness: a tenon up to \
             2 1/2\" fits here and holds better.",
            "The tenon is only 3/4\" long, less than twice its thickness (1\"). A tenon that \
             short has too little glue face to hold: make it longer, or choose another joint."
        ]
    );
}

/// The woodshed's post on its sill: a part 3 1/2 in square tenoned into
/// one 5 1/2 in square, the made-up stand-ins for a 4x4 and a 6x6 (their
/// sizes as the reviewer's worked example takes them, not catalogue
/// figures). It stands as the rail does, on edge, its upper edge 26 in up
/// a 30 in post, so the post is 5 1/2 in deep along the tenon.
///
/// - Thickness: a third of the smaller of 3 1/2 and 5 1/2 in, 1 1/6 in,
///   down to the 1/16 in grid, 1 1/8 in.
/// - The length that fits: five times 1 1/8 in is 5 5/8 in; three quarters
///   of 5 1/2 in is 4 1/8 in; the smaller, 4 1/8 in.
/// - Set to 2 1/2 in: under 4 1/8 in, so short of the length that fits;
///   over twice 1 1/8 in, 2 1/4 in, so not short of American Woodworker's
///   least.
/// - Two pegs, each half the thickness, 9/16 in, thinner than the 3/4 in
///   Nichols's end and edge distances are held to; 3/8 in and up from the
///   shoulder, and the tenon over Schwarz's 1 1/4 in to drawbore.
///
/// A tenon held by pegs is not given the five-times warning: that rule is
/// for a furniture tenon held by the glue on its cheeks, and a pegged
/// tenon "is transferred into the mortised member by the pegs acting in
/// double shear" (TFEC Technical Bulletin No. 01). So with pegs the joint
/// says nothing, and without them it gets the five-times warning alone.
#[test]
fn a_pegged_tenon_is_not_held_to_five_times_its_thickness() {
    let tenoned = stock("post", inches_64(224), inches_64(224));
    let sill = stock("sill", inches_64(352), inches_64(352));
    let said = |settings: Vec<Setting>| -> Vec<String> {
        let document = made_up::joined(
            &MortiseAndTenon,
            vec![tenoned.clone(), sill.clone()],
            rail_and_post(
                &tenoned,
                &sill,
                inches_64(1280),
                inches_64(1920),
                inches_64(1664),
                false,
            ),
            settings,
        )
        .unwrap();
        let derived = worked(&document);
        let joint = &derived.joints[&document.joints()[0].id];
        assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
        joint
            .findings
            .iter()
            .filter(|finding| finding.level == Level::Warning)
            .map(|finding| finding.says.show(&document))
            .collect()
    };
    let short = Setting::new("length", Value::Length(inches_64(160)));
    assert_eq!(
        said(vec![short.clone(), Setting::new("pegs", Value::Count(2))]),
        Vec::<String>::new()
    );
    assert_eq!(
        said(vec![short]),
        [
            "The tenon goes 2 1/2\" into Post, less than five times its thickness: a tenon up \
             to 4 1/8\" fits here and holds better."
        ]
    );
}

/// The apron of the reviewer's bench: 53 in between two posts 3 1/2 in
/// square, a tenon at each end. Its length to cut is 53 + 2 x 2 1/2 =
/// 58 in. Lengthening the far post moves nothing and changes no joint;
/// moving it 1/2 in away leaves the apron short, and that joint says so.
#[test]
fn an_apron_between_two_posts_is_cut_long_by_both_tenons() {
    let rail = rail();
    let post = post();
    let mut parts = rail_and_post(
        &rail,
        &post,
        inches_64(53 * 64),
        inches_64(1920),
        inches_64(1664),
        false,
    );
    let far = made_up::part(
        3,
        "Far post",
        &post,
        inches_64(1920),
        made_up::STANDING,
        Point3::new(inches_64((53 + 3) * 64 + 32), Length::ZERO, Length::ZERO),
    );
    parts.push(far);
    let loose = made_up::document(vec![rail.clone(), post.clone()], parts, Vec::new()).unwrap();
    let mut contents = loose.contents().clone();
    for (number, other) in [(1, POST), (2, PartId::new(3))] {
        let meeting = kerf_joints::detect(&loose, RAIL, other).unwrap();
        let mut joint = kerf_joints::new_joint(&loose, &MortiseAndTenon, meeting);
        joint.id = kerf_core::JointId::new(number);
        contents.joints.push(joint);
    }
    let document = Document::new(contents.clone()).unwrap();
    let derived = worked(&document);
    let apron = &derived.parts[&RAIL];
    assert_eq!(apron.blank.length, inches_64(58 * 64));
    assert_eq!(
        apron.growth,
        [(Face::Top, inches_64(160)), (Face::Bottom, inches_64(160))]
    );
    assert!(!apron.unsure);

    let mut longer = contents.clone();
    longer.parts[2].length = inches_64(2000);
    let again = worked(&Document::new(longer).unwrap());
    assert_eq!(again.parts[&RAIL], derived.parts[&RAIL]);

    let mut away = contents;
    away.parts[2].placement.origin.x =
        Length::from_nm(away.parts[2].placement.origin.x.nm() + inches_64(32).nm());
    let away = Document::new(away).unwrap();
    let again = worked(&away);
    let JointState::DoesNotFit(why) = &again.joints[&kerf_core::JointId::new(2)].state else {
        panic!("the far joint no longer fits");
    };
    assert_eq!(why.show(&away), "Rail stops 1/2\" short of Far post.");
    let apron = &again.parts[&RAIL];
    assert!(apron.unsure);
    assert_eq!(apron.blank.length, inches_64(53 * 64 + 160));
}

/// A cross rail on edge into the side of an apron on edge, level with it
/// top and bottom, both the made-up 3 1/2 in by 1 1/2 in rail.
fn on_edge(settings: Vec<Setting>) -> Document {
    let rail = rail();
    made_up::joined(
        &MortiseAndTenon,
        vec![rail.clone()],
        vec![
            made_up::part_at(
                1,
                "Cross rail",
                &rail,
                inches_64(1152),
                made_up::lying(made_up::plus(Axis::Z), made_up::plus(Axis::Y)).unwrap(),
                Point3::new(inches_64(640), inches_64(96), Length::ZERO),
            ),
            made_up::part_at(
                2,
                "Apron",
                &rail,
                inches_64(1920),
                made_up::lying(made_up::plus(Axis::Z), made_up::plus(Axis::X)).unwrap(),
                Point3::default(),
            ),
        ],
        settings,
    )
    .unwrap()
}

/// A rail on edge into the side of another rail on edge, level with it,
/// as a bench's cross rail meets its apron.
///
/// The apron lies along the world's +X from the origin, on edge: its box
/// is x from 0 to 30 in, y from 0 to 1 1/2 in, z from 0 to 3 1/2 in. The
/// cross rail lies along +Y with its bottom end on the apron's back face
/// (y = 1 1/2 in), x from 10 to 11 1/2 in, z from 0 to 3 1/2 in. Its own
/// X is the world's +Z (its width upright), its Y the world's +X and its
/// Z the world's +Y; its origin is at (10 3/4 in, 1 1/2 in, 1 3/4 in).
/// The apron's own X is the world's +Z, its Y the world's -Y and its Z
/// the world's +X; its origin is at (0, 3/4 in, 1 3/4 in).
///
/// The tenon follows the rail: its width runs along the rail's 3 1/2 in,
/// upright, across the apron's grain; its thickness across the rail's
/// 1 1/2 in.
///
/// - Thickness: a third of the smaller of the rail's 1 1/2 in and the
///   apron's 30 in along the world's X: 1/2 in.
/// - Width: half of 3 1/2 in, 1 3/4 in; centred, 7/8 in from the rail's
///   top and bottom.
/// - Length: five times 1/2 in is 2 1/2 in; three quarters of the apron's
///   1 1/2 in is 1 1/8 in, on the grid; the smaller, 1 1/8 in. It leaves
///   3/8 in behind it, a quarter of 1 1/2 in, so no warning; and as it is
///   the longest blind tenon the kind works out there, it is not called
///   short.
///
/// In the rail's frame the tenon is x from -7/8 to 7/8 in, y from -1/4 to
/// 1/4 in, z from -1 1/8 in to 0. In the world it is x from 10 1/2 to 11
/// in, y from 3/8 in to 1 1/2 in, z from 7/8 to 2 5/8 in. In the apron's
/// frame: x from 7/8 - 1 3/4 = -7/8 in to 7/8 in; y from -(1 1/2 - 3/4)
/// = -3/4 in, reached out 1/64 in, to -(3/8 - 3/4) = 3/8 in; z from
/// 10 1/2 to 11 in.
///
/// Volumes: the tenon 1/2 x 1 3/4 x 1 1/8 = 0.984375 in3. The rail's
/// blank grows 1 1/8 in, 3 1/2 x 1 1/2 x 1 1/8 = 5.90625 in3, of which the
/// tenon is kept: 4.921875 in3 is cut away. The apron loses the mortise,
/// 0.984375 in3.
#[test]
fn a_rail_on_edge_into_a_rail_on_edge_takes_an_upright_tenon() {
    let document = on_edge(Vec::new());
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("thickness"), Some(inches_64(32)));
    assert_eq!(values.length("width"), Some(inches_64(112)));
    assert_eq!(values.length("length"), Some(inches_64(72)));
    assert_eq!(values.length("set-back"), Some(inches_64(56)));

    let cross = &derived.parts[&RAIL];
    assert_eq!(cross.growth, [(Face::Bottom, inches_64(72))]);
    assert_eq!(
        cross.features[0].piece.solid,
        cuboid(
            [-22_225_000, -6_350_000, -28_575_000],
            [22_225_000, 6_350_000, 0]
        )
    );
    let apron = &derived.parts[&POST];
    assert_eq!(
        apron.features[0].piece.solid,
        cuboid(
            [-22_225_000, -19_050_000 - 396_875, 266_700_000],
            [22_225_000, 9_525_000, 279_400_000]
        )
    );
    assert_eq!(
        removed(&document, &derived, RAIL) * 1_000_000,
        4_921_875 * CUBIC_INCH
    );
    assert_eq!(
        removed(&document, &derived, POST) * 1_000_000,
        984_375 * CUBIC_INCH
    );
}

/// The made-up rail laid flat, level with the top of the post. The tenon
/// follows the rail, so it lies flat too: 1 3/4 in wide across the post's
/// grain (half the rail's 3 1/2 in), 1/2 in thick upright (a third of the
/// rail's 1 1/2 in, the smaller beside the post's 30 in), 2 1/2 in long
/// (five times 1/2 in, less than three quarters of 3 1/2 in, 2 5/8 in),
/// set back 7/8 in, centred. Before the tenon followed the rail it stood
/// upright along the post's grain, 3/4 in wide (half of 1 1/2 in) and
/// 3/4 in thick (a third of 3 1/2 in is 1 1/8 in, held to the width),
/// 2 5/8 in long. The rail's blank grows 2 1/2 in and loses
/// 3 1/2 x 1 1/2 x 2 1/2 - 1 3/4 x 1/2 x 2 1/2 = 13.125 - 2.1875 =
/// 10.9375 in3, as the upright rail does.
#[test]
fn a_rail_laid_flat_takes_a_flat_tenon() {
    let document = made_up::joined(
        &MortiseAndTenon,
        vec![rail(), post()],
        rail_and_post(
            &rail(),
            &post(),
            inches_64(1280),
            inches_64(1920),
            inches_64(1920),
            true,
        ),
        Vec::new(),
    )
    .unwrap();
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("thickness"), Some(inches_64(32)));
    assert_eq!(values.length("width"), Some(inches_64(112)));
    assert_eq!(values.length("length"), Some(inches_64(160)));
    assert_eq!(values.length("set-back"), Some(inches_64(56)));
    assert_eq!(
        removed(&document, &derived, RAIL) * 10_000,
        109_375 * CUBIC_INCH
    );
    assert_eq!(
        removed(&document, &derived, POST) * 10_000,
        21_875 * CUBIC_INCH
    );
}

/// A stub tenon in thin stock is ordinary work: a tenon set shorter than
/// the kind would make it is called short, one as long as it makes it is
/// not, and a through tenon never is. The rail on edge into the apron
/// takes 1 1/8 in; set to 1 in it is short of both 2 1/2 in and 1 1/8 in.
#[test]
fn a_tenon_is_called_short_only_where_a_longer_one_would_fit() {
    let said = |document: &Document| -> Vec<String> {
        let derived = worked(document);
        derived.joints[&document.joints()[0].id]
            .findings
            .iter()
            .map(|finding| finding.says.show(document))
            .collect()
    };
    let short = on_edge(vec![Setting::new("length", Value::Length(inches_64(64)))]);
    // The words name the length that fits, 1 1/8 in, not five times the
    // thickness, 2 1/2 in, which does not.
    assert_eq!(
        said(&short),
        [
            "The tenon goes 1\" into Apron, less than five times its thickness: a tenon up to \
             1 1/8\" fits here and holds better."
        ]
    );
    let through = on_edge(vec![Setting::new("through", Value::Toggle(true))]);
    assert!(said(&through).is_empty(), "{:?}", said(&through));
}

/// A mortise across the grain is warned about only where it is both long
/// across the grain and deep, Kerf's own rule: more than half the
/// receiving part's width across its grain, and more than half its
/// thickness. The cross rail's default, 1 3/4 in of the apron's 3 1/2 in
/// and 1 1/8 in of its 1 1/2 in, is not more than half the width (the
/// bench's cross rails are this), and nothing is said. A tenon set 2 in
/// wide is, and it goes 1 1/8 in deep, more than 3/4 in.
#[test]
fn a_mortise_long_and_deep_across_the_grain_is_warned_about() {
    let said = |document: &Document| -> Vec<String> {
        let derived = worked(document);
        derived.joints[&document.joints()[0].id]
            .findings
            .iter()
            .map(|finding| finding.says.show(document))
            .collect()
    };
    let wide = on_edge(vec![Setting::new("width", Value::Length(inches_64(128)))]);
    assert_eq!(
        said(&wide),
        [
            "The mortise runs 2\" across the grain of Apron, more than half its 3 1/2\" width, \
             and 1 1/8\" deep, more than half its 1 1/2\" thickness. That cuts through most of \
             the long grain holding Apron together there: make the tenon narrower or shorter."
        ]
    );
    let shorter = on_edge(vec![
        Setting::new("width", Value::Length(inches_64(128))),
        Setting::new("thickness", Value::Length(inches_64(24))),
        Setting::new("length", Value::Length(inches_64(48))),
    ]);
    // 3/4 in deep is not more than half of 1 1/2 in. Set 3/8 in thick, the
    // tenon is twice its thickness long, but short of the 1 1/8 in that
    // fits (three quarters of 1 1/2 in, less than five times 3/8 in).
    assert_eq!(
        said(&shorter),
        [
            "The tenon goes 3/4\" into Apron, less than five times its thickness: a tenon up to \
             1 1/8\" fits here and holds better."
        ]
    );
}
