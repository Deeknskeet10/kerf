// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The housed joint, worked by hand: a 4 by 6 in beam let 3/4 in into a 6
//! in post.
//!
//! 1/64 in is 396,875 nm; 3/4 in is 19,050,000, 2 in 50,800,000, 2 1/4 in
//! 57,150,000, 3 in 76,200,000, 12 in 304,800,000, 18 in 457,200,000 and
//! 24 in 609,600,000. One cubic inch is 25,400,000^3 nm3, 16,387.064 mm3.
//!
//! # Frames
//!
//! The post stands at the world's origin, 24 in tall, 6 in square: its own
//! frame is the world's, its box x and y from -3 to 3 in, z from 0 to 24
//! in. The beam lies on edge along the world's +X with its bottom end on
//! the post's right face, x = 3 in; it is 4 in thick across the world's Y,
//! centred on the post, and 6 in deep, its upper edge 18 in up, so it runs
//! from z = 12 to 18 in (`made_up::rail_and_post`). Its own X is the
//! world's Z, its Z the world's X, and its Y, Z x X, the world's -Y. Its
//! origin is at (3 in, 0, 15 in): its box is x from -3 to 3 in, y from -2
//! to 2 in.
//!
//! # The housing
//!
//! The post is 6 in deep along the beam. A quarter of that is 1 1/2 in,
//! more than Timber Frame HQ's 3/4 in, so the depth is 3/4 in. The beam
//! grows 3/4 in past its bottom end and keeps all of it: in its own frame
//! x -3 to 3 in, y -2 to 2 in, z -3/4 in to 0. Nothing of its blank is cut
//! away.
//!
//! The post loses the beam's section, 3/4 in deep: in its frame x from 3 -
//! 3/4 = 2 1/4 in to 3 in (and 1/64 in past the face it opens through), y
//! from -2 to 2 in, z from 12 to 18 in, closed on all four sides. 4 x 6 x
//! 3/4 = 18 in3. The beam comes away along its own +Z, 3/4 in.
//!
//! With the beam's upper edge level with the post's top, 24 in, the beam
//! runs from z = 18 to 24 in and the housing runs out through the top: z
//! from 18 in to 24 in and 1/64 in past it. Still 18 in3.
//!
//! A rail 3 in by 3/4 in into a leg 1 3/4 in square: a quarter of 1 3/4
//! in is 7/16 in, less than 3/4 in, and already on the 1/16 in grid, so
//! the housing is 7/16 in deep: 3 x 3/4 x 7/16 = 0.984375 in3.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, Face, Length, PartId, Point3, Setting, Stock, Value};
use kerf_geom::{Cuboid, Solid, Volume, box_volume, measure, part_blank};
use kerf_joints::made_up::{self, inches_64, rail_and_post, stock};
use kerf_joints::{Deed, Derived, Housed, JointState, Level, Registry, Step, derive};

const BEAM: PartId = PartId::new(1);
const POST: PartId = PartId::new(2);
const CUBIC_INCH: i128 = 25_400_000 * 25_400_000 * 25_400_000;
const R: i64 = 396_875;

fn housed(beam: &Stock, post: &Stock, top: i64, settings: Vec<Setting>) -> Document {
    made_up::joined(
        &Housed,
        vec![beam.clone(), post.clone()],
        rail_and_post(
            beam,
            post,
            inches_64(768),
            inches_64(1536),
            inches_64(top),
            false,
        ),
        settings,
    )
    .unwrap()
}

fn post() -> Stock {
    stock("post", inches_64(384), inches_64(384))
}

fn beam() -> Stock {
    stock("beam", inches_64(384), inches_64(256))
}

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

#[test]
fn a_beam_is_let_three_quarters_into_a_post_in_a_closed_housing() {
    let document = housed(&beam(), &post(), 1152, Vec::new());
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    assert_eq!(
        joint.values.as_ref().unwrap().length("depth"),
        Some(inches_64(48))
    );
    // The one thing said: a note that nothing holds it against pulling out.
    assert_eq!(joint.findings.len(), 1);
    assert_eq!(joint.findings[0].level, Level::Note);
    assert_eq!(
        joint.findings[0].says.show(&document),
        "A housed joint does not hold against pulling out: bolt it, screw or spike it, or let \
         the frame hold it; for a pegged joint, choose a mortise and tenon."
    );

    let beam = &derived.parts[&BEAM];
    assert_eq!(beam.growth, [(Face::Bottom, inches_64(48))]);
    assert_eq!(beam.features[0].deed, Deed::Kept);
    assert_eq!(beam.features[0].piece.label, "housed end");
    assert_eq!(
        beam.features[0].piece.solid,
        cuboid(
            [-76_200_000, -50_800_000, -19_050_000],
            [76_200_000, 50_800_000, 0]
        )
    );
    assert_eq!(removed(&derived, BEAM), 0);

    let post = &derived.parts[&POST];
    assert_eq!(post.features[0].deed, Deed::Removed);
    assert_eq!(post.features[0].piece.label, "housing");
    assert_eq!(
        post.features[0].piece.solid,
        cuboid(
            [57_150_000, -50_800_000, 304_800_000],
            [76_200_000 + R, 50_800_000, 457_200_000]
        )
    );
    assert_eq!(removed(&derived, POST), 18 * CUBIC_INCH);
    assert!(removed_on_the_mesh(&derived, POST).equals(Volume::from_mm3(18.0 * 16_387.064)));
    assert_eq!(
        joint.result.as_ref().unwrap().steps,
        [Step {
            moves: 0,
            along: Face::Top.outward(),
            travel: inches_64(48),
        }]
    );
}

#[test]
fn a_beam_level_with_the_top_of_the_post_opens_the_housing_there() {
    let document = housed(&beam(), &post(), 1536, Vec::new());
    let derived = derive(&document, &Registry::builtin());
    assert_eq!(
        derived.parts[&POST].features[0].piece.solid,
        cuboid(
            [57_150_000, -50_800_000, 457_200_000],
            [76_200_000 + R, 50_800_000, 609_600_000 + R]
        )
    );
    assert_eq!(removed(&derived, POST), 18 * CUBIC_INCH);
}

#[test]
fn in_small_stock_the_housing_is_a_quarter_of_the_leg() {
    let rail = stock("rail", inches_64(192), inches_64(48));
    let leg = stock("leg", inches_64(112), inches_64(112));
    let document = housed(&rail, &leg, 1152, Vec::new());
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(
        joint.values.as_ref().unwrap().length("depth"),
        Some(inches_64(28))
    );
    // 3 x 3/4 x 7/16 in3 = 63/64 in3.
    assert_eq!(removed(&derived, POST) * 64, 63 * CUBIC_INCH);
}

#[test]
fn a_set_depth_is_kept() {
    let document = housed(
        &beam(),
        &post(),
        1152,
        vec![Setting::new("depth", Value::Length(inches_64(64)))],
    );
    let derived = derive(&document, &Registry::builtin());
    assert_eq!(derived.parts[&BEAM].growth, [(Face::Bottom, inches_64(64))]);
    // 4 x 6 x 1 = 24 in3.
    assert_eq!(removed(&derived, POST), 24 * CUBIC_INCH);
    let _ = Length::ZERO;
}

/// The beam's upper edge 1/4 in below the post's top, 23 3/4 in up: the
/// housing, from z = 17 3/4 to 23 3/4 in, leaves 1/4 in of post above it,
/// less than 3/8 in. At 23 5/8 in it leaves exactly 3/8 in, and nothing is
/// said but the note. Level with the top, it runs out and leaves no lip.
#[test]
fn a_housing_near_the_end_of_the_post_is_warned_of() {
    let warnings = |top| {
        let document = housed(&beam(), &post(), top, Vec::new());
        let derived = derive(&document, &Registry::builtin());
        derived.joints[&document.joints()[0].id]
            .findings
            .iter()
            .filter(|finding| finding.level == Level::Warning)
            .map(|finding| finding.says.show(&document))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        warnings(1520),
        [
            "The housing leaves only 1/4\" of Post at its end, short grain that can split \
             out: leave at least 3/8\". Move Rail further from the end of Post, or bring it \
             level with the end so that the housing runs out through it."
        ]
    );
    assert!(warnings(1512).is_empty());
    assert!(warnings(1536).is_empty());
}
