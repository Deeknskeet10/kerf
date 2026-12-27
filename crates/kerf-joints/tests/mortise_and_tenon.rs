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

use kerf_core::{Document, Face, Length, PartId, Point3, Setting, Stock, Value};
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

    // Set back 1/4 in, less than the tenon's 1/2 in thickness.
    let thin = joined(
        1920,
        vec![Setting::new("set-back", Value::Length(inches_64(16)))],
    );
    let derived = worked(&thin);
    let joint = &derived.joints[&thin.joints()[0].id];
    assert_eq!(
        joint.findings[0].says.show(&thin),
        "The mortise leaves only 1/4\" of wood at the end of Post. That short grain can split \
         out: set the tenon further back."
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
            "The tenon goes 1\" into Post, less than five times its thickness (1 1/4\"). A \
             longer tenon holds better.",
            "The tenon is more than six times as wide as it is thick. A tenon that wide is \
             better split in two."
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
