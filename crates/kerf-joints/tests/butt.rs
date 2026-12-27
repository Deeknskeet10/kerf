// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The butt joint's notes. A butt cuts nothing, so what it has to say is
//! all there is to test beyond the contract.
//!
//! The stock is made up: a rail 3 1/2 in by 1 1/2 in and a post 3 1/2 in
//! square, in the scene of `made_up::rail_and_post`. The post stands with
//! its own axes along the world's, so its grain is upright and its right
//! face, where the rail's end meets it, runs across its grain along the
//! world's Y.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Category, Document, Length, Point3, Stock};
use kerf_joints::made_up::{self, inches_64, lying, part, plus, rail_and_post, stock};
use kerf_joints::{Butt, JointState, Level, Registry, derive};

fn rail() -> Stock {
    stock("rail", inches_64(224), inches_64(96))
}

fn post() -> Stock {
    stock("post", inches_64(224), inches_64(224))
}

fn butted(post: &Stock, flat: bool) -> Document {
    made_up::joined(
        &Butt,
        vec![rail(), post.clone()],
        rail_and_post(
            &rail(),
            post,
            inches_64(1280),
            inches_64(1920),
            inches_64(1600),
            flat,
        ),
        Vec::new(),
    )
    .unwrap()
}

/// The notes on the joint, each with its level.
fn notes(document: &Document) -> Vec<(Level, String)> {
    let derived = derive(document, &Registry::builtin());
    let worked = &derived.joints[&document.joints()[0].id];
    assert_eq!(worked.state, JointState::Fits);
    worked
        .findings
        .iter()
        .map(|finding| (finding.level, finding.says.show(document)))
        .collect()
}

/// The rail on edge: its end meets the post's side across 1 1/2 in of the
/// post's grain (its thickness, along the world's Y), not more than 3 in.
/// End grain holds glue poorly, which is true of every such butt: a note.
#[test]
fn an_end_on_a_side_is_a_note_about_end_grain() {
    assert_eq!(
        notes(&butted(&post(), false)),
        [(
            Level::Note,
            "The end of Rail is glued to the side of Post. End grain holds glue poorly: add \
             screws or dowels, or choose a stronger joint."
                .to_owned()
        )]
    );
}

/// The rail laid flat: its end meets the post's side across 3 1/2 in of
/// the post's grain (its width, along the world's Y), more than American
/// Woodworker's 3 in. The post is solid wood and moves across its grain
/// there (Wood Handbook), so the note says to fix it at the middle only.
/// A post cut from a sheet does not move so, and is not told.
#[test]
fn an_end_across_more_than_3_in_of_solid_wood_is_fixed_at_the_middle() {
    assert_eq!(
        notes(&butted(&post(), true)),
        [(
            Level::Note,
            "The end of Rail is glued to the side of Post. End grain holds glue poorly: add \
             screws or dowels, or choose a stronger joint. Post is solid wood, and the end \
             meets 3 1/2\" of it across its grain, which swells and shrinks: fix it at the \
             middle only, so that Post can move."
                .to_owned()
        )]
    );
    let mut sheet = post();
    sheet.category = Category::Sheet;
    assert_eq!(notes(&butted(&sheet, true)).len(), 1);
    assert!(!notes(&butted(&sheet, true))[0].1.contains("middle"));
}

/// Two rails end to end, each 30 in along the world's X: a note that names
/// the half-lap splice.
#[test]
fn ends_together_are_a_note_that_names_the_half_lap_splice() {
    let facing = lying(plus(Axis::Z), plus(Axis::X)).unwrap();
    let length = inches_64(1920);
    let document = made_up::joined(
        &Butt,
        vec![rail()],
        vec![
            part(1, "Left rail", &rail(), length, facing, Point3::default()),
            part(
                2,
                "Right rail",
                &rail(),
                length,
                facing,
                Point3::new(length, Length::ZERO, Length::ZERO),
            ),
        ],
        Vec::new(),
    )
    .unwrap();
    assert_eq!(
        notes(&document),
        [(
            Level::Note,
            "Left rail and Right rail meet end to end. Glue will not hold end grain to end \
             grain: join them with a half-lap splice, or fix a plate across the joint."
                .to_owned()
        )]
    );
}
