// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! From a document to its finished parts: the rules `derive` keeps
//! whatever the kind (`docs/adr/0013-what-a-joint-does-to-a-part.md`).
//!
//! The stock is made up. A kind made up for these tests, "edge strip",
//! grows the part that meets by a strip past its right edge, so that the
//! rule for growth past an edge can be tried: no kind built in grows an
//! edge yet.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Instant;

use kerf_core::{
    Dimension, Document, Face, Joint, JointId, Length, PartId, Point3, Setting, SizeNote, Sizing,
    Stock, Value,
};
use kerf_geom::{Cuboid, Solid};
use kerf_joints::made_up::{self, inches_64, rail_and_post, stock};
use kerf_joints::{
    Butt, Case, Finding, Growth, JointKind, JointResult, JointState, Level, MortiseAndTenon, Param,
    ParamKind, PartCut, Piece, Refusal, Registry, Resolved, Says, Site, Step, Values, clashes,
    derive,
};

const RAIL: PartId = PartId::new(1);
const POST: PartId = PartId::new(2);

/// A kind for these tests only: the part that meets grows `by` past its
/// right edge, and keeps all of it.
struct EdgeStrip;

const BY: &[Param] = &[Param {
    key: "by",
    label: "Strip",
    help: "How far the strip stands past the edge.",
    group: "",
    kind: ParamKind::Length,
}];

impl JointKind for EdgeStrip {
    fn key(&self) -> &'static str {
        "edge-strip"
    }
    fn rules(&self) -> u32 {
        1
    }
    fn name(&self) -> &'static str {
        "Edge strip"
    }
    fn about(&self) -> &'static str {
        "A strip past an edge, for tests."
    }
    fn params(&self) -> &'static [Param] {
        BY
    }
    fn accepts(&self, _site: &Site) -> Result<(), Says> {
        Ok(())
    }
    fn resolve(&self, _site: &Site, joint: &Joint) -> Values {
        let by = match joint.setting("by") {
            Some(Value::Length(by)) => *by,
            _ => inches_64(16),
        };
        Values(vec![Resolved {
            key: "by",
            value: Value::Length(by),
            set: joint.setting("by").is_some(),
            limits: kerf_joints::Limits::None,
            applies: true,
        }])
    }
    fn check(&self, _site: &Site, _values: &Values) -> Vec<Finding> {
        Vec::new()
    }
    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let by = values.length("by").unwrap();
        let own = site.own_box(0);
        let strip = Cuboid::new(
            own.min.with(kerf_core::Axis::X, own.max.x),
            own.max.with(
                kerf_core::Axis::X,
                Length::from_nm(own.max.x.nm() + by.nm()),
            ),
        )
        .unwrap();
        Ok(JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face: Face::Right,
                        by,
                        keeps: vec![Piece {
                            label: "strip",
                            solid: strip.into(),
                        }],
                    }],
                    removes: Vec::new(),
                },
                PartCut::default(),
            ],
            voids: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: Face::Top.outward(),
                travel: Length::ZERO,
            }],
        })
    }
    fn cases(&self) -> Vec<Case> {
        Vec::new()
    }
    fn refusals(&self) -> Vec<Refusal> {
        Vec::new()
    }
}

fn rail() -> Stock {
    stock("rail", inches_64(224), inches_64(96))
}

fn post() -> Stock {
    stock("post", inches_64(224), inches_64(224))
}

/// The rail into the post, joined by `kind` with `settings`, and the
/// joint changed by `change`.
fn joined(
    kind: &dyn JointKind,
    rail: Stock,
    settings: Vec<Setting>,
    change: impl FnOnce(&mut Joint),
) -> Document {
    let document = made_up::joined(
        kind,
        vec![rail.clone(), post()],
        rail_and_post(
            &rail,
            &post(),
            inches_64(1280),
            inches_64(1920),
            inches_64(1664),
            false,
        ),
        settings,
    )
    .unwrap();
    let mut contents = document.contents().clone();
    change(&mut contents.joints[0]);
    Document::new(contents).unwrap()
}

fn registry() -> Registry {
    Registry::of(vec![
        Box::new(Butt),
        Box::new(MortiseAndTenon),
        Box::new(EdgeStrip),
    ])
}

fn state_words(document: &Document, state: &JointState) -> String {
    match state {
        JointState::Fits => "fits".to_owned(),
        JointState::DoesNotFit(why) => why.show(document),
    }
}

/// A part no joint touches is its plain stored box, and nothing is said
/// about it.
#[test]
fn a_part_with_no_joint_is_its_plain_box() {
    let document = made_up::document(
        vec![rail(), post()],
        rail_and_post(
            &rail(),
            &post(),
            inches_64(1280),
            inches_64(1920),
            inches_64(1664),
            false,
        ),
        Vec::new(),
    )
    .unwrap();
    let derived = derive(&document, &Registry::builtin());
    assert!(derived.joints.is_empty());
    for part in document.parts() {
        let shaped = &derived.parts[&part.id];
        let size = document.size_of(part.id).unwrap();
        assert_eq!(
            shaped.solid,
            Solid::Cuboid(kerf_geom::part_blank(size).unwrap())
        );
        assert_eq!(shaped.blank, size);
        assert!(shaped.growth.is_empty() && shaped.features.is_empty() && shaped.notes.is_empty());
        assert!(!shaped.unsure);
    }
}

/// A kind this Kerf does not know, and rules newer than the kind's: the
/// joint is kept, cuts nothing, and both parts are unsure.
#[test]
fn an_unknown_kind_or_newer_rules_cut_nothing() {
    let unknown = joined(&MortiseAndTenon, rail(), Vec::new(), |joint| {
        joint.kind = "dovetail".to_owned()
    });
    let derived = derive(&unknown, &registry());
    let worked = &derived.joints[&JointId::new(1)];
    assert_eq!(
        state_words(&unknown, &worked.state),
        "This Kerf does not know the joint \"dovetail\". It may have been made by a newer Kerf. \
         It is kept as it is and cuts nothing."
    );
    assert_eq!(worked.values, None);
    assert_eq!(worked.result, None);
    for part in [RAIL, POST] {
        let shaped = &derived.parts[&part];
        assert!(shaped.unsure);
        assert!(matches!(shaped.solid, Solid::Cuboid(_)));
    }
    // Where the parts meet all the same: on the post's right face.
    assert_eq!(worked.at, Point3::from_nm(44_450_000, 0, 615_950_000));

    let newer = joined(&MortiseAndTenon, rail(), Vec::new(), |joint| {
        joint.rules = 2
    });
    let derived = derive(&newer, &registry());
    assert_eq!(
        state_words(&newer, &derived.joints[&JointId::new(1)].state),
        "This mortise and tenon was made by a newer Kerf, whose rules this one does not have. \
         It is kept as it is and cuts nothing."
    );
}

/// A joint whose parts no longer stand the way it says is marked between
/// the middles of its parts. Moved 1/4 in away, the rail's middle is 10 in
/// along it from its bottom end, at (1 3/4 + 1/4 + 10, 0, 24 1/4) =
/// (12, 0, 24 1/4) in; the post's middle is at (0, 0, 15) in. Halfway is
/// (6, 0, 19 5/8) in.
#[test]
fn a_joint_that_does_not_fit_is_marked_between_its_parts() {
    let document = joined(&MortiseAndTenon, rail(), Vec::new(), |_| {});
    let mut contents = document.contents().clone();
    contents.parts[0].placement.origin.x =
        Length::from_nm(contents.parts[0].placement.origin.x.nm() + inches_64(16).nm());
    let moved = Document::new(contents).unwrap();
    let derived = derive(&moved, &registry());
    let worked = &derived.joints[&JointId::new(1)];
    assert_eq!(
        state_words(&moved, &worked.state),
        "Rail stops 1/4\" short of Post."
    );
    assert_eq!(
        worked.at,
        Point3::new(inches_64(6 * 64), Length::ZERO, inches_64(19 * 64 + 40))
    );
}

/// A setting the kind does not have is a warning and the joint is cut; a
/// value of the wrong sort is wrong, and the joint is not.
#[test]
fn settings_the_kind_does_not_know_or_of_the_wrong_sort() {
    let stray = joined(
        &MortiseAndTenon,
        rail(),
        vec![Setting::new("wedges", Value::Count(2))],
        |_| {},
    );
    let derived = derive(&stray, &registry());
    let worked = &derived.joints[&JointId::new(1)];
    assert_eq!(worked.state, JointState::Fits);
    assert_eq!(worked.findings.len(), 1);
    assert_eq!(worked.findings[0].level, Level::Warning);
    assert_eq!(
        worked.findings[0].says.show(&stray),
        "This joint holds a setting \"wedges\" that a mortise and tenon does not have. It does \
         nothing."
    );

    let wrong = joined(
        &MortiseAndTenon,
        rail(),
        vec![Setting::new("through", Value::Length(inches_64(1)))],
        |_| {},
    );
    let derived = derive(&wrong, &registry());
    let worked = &derived.joints[&JointId::new(1)];
    assert_eq!(
        state_words(&wrong, &worked.state),
        "The setting \"Through\" holds the wrong sort of value: it takes yes or no."
    );
    assert_eq!(worked.findings[0].about, "through");
    assert!(worked.values.is_some());
    assert!(derived.parts[&RAIL].unsure);
}

/// Growth past an edge needs stock that can give it. The rail's stock is
/// 3 1/2 in wide. Ripped to 3 1/4 in, a strip of 1/4 in past its edge
/// makes a blank 3 1/2 in wide: it fits, and nothing is said about a rip,
/// for the blank is judged. At full width the same strip would make the
/// rail 1/4 in wider than its stock gives, and the joint does not fit.
/// Stock that is free across the width with no most is never short.
#[test]
fn growth_past_an_edge_needs_the_stock_to_give_it() {
    let ripped = joined(&EdgeStrip, rail(), Vec::new(), |_| {});
    let mut contents = ripped.contents().clone();
    contents.parts[0].width = Sizing::Own(inches_64(208));
    let ripped = Document::new(contents).unwrap();
    let derived = derive(&ripped, &registry());
    assert_eq!(derived.joints[&JointId::new(1)].state, JointState::Fits);
    let shaped = &derived.parts[&RAIL];
    assert_eq!(shaped.blank.width, inches_64(224));
    assert_eq!(shaped.growth, [(Face::Right, inches_64(16))]);
    assert!(shaped.notes.is_empty(), "{:?}", shaped.notes);
    // Without the joint the same part is a rip.
    let mut bare = ripped.contents().clone();
    bare.joints.clear();
    let bare = Document::new(bare).unwrap();
    assert_eq!(
        derive(&bare, &registry()).parts[&RAIL].notes,
        [SizeNote::Ripped {
            from: inches_64(224),
            to: inches_64(208)
        }]
    );

    let full = joined(
        &EdgeStrip,
        kerf_joints::made_up::stock("rail", inches_64(224), inches_64(96)),
        Vec::new(),
        |_| {},
    );
    let derived = derive(&full, &registry());
    assert_eq!(
        state_words(&full, &derived.joints[&JointId::new(1)].state),
        "Rail would have to be 1/4\" wider than its stock gives to take this joint. Make Rail \
         smaller by that much, or the joint shallower."
    );
    let shaped = &derived.parts[&RAIL];
    assert!(shaped.unsure && shaped.growth.is_empty());
    assert_eq!(shaped.blank.width, inches_64(224));

    let mut free = rail();
    free.width = Dimension::Free {
        suggested: inches_64(224),
        most: None,
    };
    let document = joined(&EdgeStrip, free, Vec::new(), |_| {});
    let derived = derive(&document, &registry());
    assert_eq!(derived.joints[&JointId::new(1)].state, JointState::Fits);
    assert_eq!(derived.parts[&RAIL].blank.width, inches_64(240));
}

/// The finished solid is the stored box with what is kept, less what is
/// removed, kept shallow: a union of the box and the tenon for the rail,
/// a difference of the box and the mortise for the post.
#[test]
fn the_finished_solid_is_one_union_and_one_difference() {
    let document = joined(&MortiseAndTenon, rail(), Vec::new(), |_| {});
    let derived = derive(&document, &registry());
    let Solid::Union(rail) = &derived.parts[&RAIL].solid else {
        panic!("the rail is its box and its tenon");
    };
    assert_eq!(rail.len(), 2);
    assert!(matches!(rail[0], Solid::Cuboid(_)));
    let Solid::Difference(post, cuts) = &derived.parts[&POST].solid else {
        panic!("the post is its box less its mortise");
    };
    assert!(matches!(**post, Solid::Cuboid(_)));
    assert_eq!(cuts.len(), 1);
}

/// Two hundred and one parts and three hundred and twenty joints: 41
/// posts in a row 23 1/2 in apart, and between each pair four rails, at
/// 6, 12, 18 and 24 in up, each with a mortise and tenon at both ends.
/// Every joint fits and every rail is 20 in between shoulders and 25 in
/// to cut. Two tenons of 2 1/2 in from either side of a post 3 1/2 in
/// deep, at one height, run 1 1/2 in into each other: in each of the 39
/// posts with rails on both sides, at each of the four heights, the two
/// rails clash inside the post, 156 clashes, and no others. The time is
/// printed; the SPEC
/// asks for a few milliseconds and it is not a pass mark here, since a
/// test build is not optimised.
#[test]
fn a_large_project_is_worked_out_quickly() {
    let rail = rail();
    let post = post();
    let step = inches_64(23 * 64 + 32).nm();
    let mut parts = Vec::new();
    let mut id = 0;
    let mut next = || {
        id += 1;
        id
    };
    let mut posts = Vec::new();
    for column in 0..41 {
        let number = next();
        posts.push(PartId::new(number));
        parts.push(made_up::part(
            number,
            &format!("Post {column}"),
            &post,
            inches_64(1920),
            made_up::STANDING,
            Point3::from_nm(step * column, 0, 0),
        ));
    }
    let mut rails = Vec::new();
    for column in 0..40 {
        for level in 1..=4 {
            let mut pair = rail_and_post(
                &rail,
                &post,
                inches_64(1280),
                inches_64(1920),
                inches_64(384 * level),
                false,
            );
            let mut one = pair.remove(0);
            let number = next();
            one.id = PartId::new(number);
            one.name = format!("Rail {column}-{level}");
            one.placement.origin.x = Length::from_nm(one.placement.origin.x.nm() + step * column);
            rails.push((
                PartId::new(number),
                posts[column as usize],
                posts[column as usize + 1],
            ));
            parts.push(one);
        }
    }
    let loose = made_up::document(vec![rail.clone(), post.clone()], parts, Vec::new()).unwrap();
    let mut contents = loose.contents().clone();
    let mut number = 0;
    for (rail, left, right) in &rails {
        for post in [left, right] {
            let meeting = kerf_joints::detect(&loose, *rail, *post).unwrap();
            number += 1;
            let mut joint = kerf_joints::new_joint(&loose, &MortiseAndTenon, meeting);
            joint.id = JointId::new(number);
            contents.joints.push(joint);
        }
    }
    let document = Document::new(contents).unwrap();
    assert_eq!(
        (document.parts().len(), document.joints().len()),
        (201, 320)
    );

    let registry = Registry::builtin();
    let started = Instant::now();
    let runs = 20;
    let mut derived = derive(&document, &registry);
    for _ in 1..runs {
        derived = derive(&document, &registry);
    }
    let each = started.elapsed() / runs;
    eprintln!("derive: 201 parts and 320 joints in {each:?} each, over {runs} runs");

    assert!(
        derived
            .joints
            .values()
            .all(|worked| worked.state == JointState::Fits)
    );
    for (rail, _, _) in &rails {
        assert_eq!(derived.parts[rail].blank.length, inches_64(1600));
    }
    let started = Instant::now();
    let found = clashes(&document, &derived);
    eprintln!("clashes: {:?}", started.elapsed());
    assert_eq!(found.found.len(), 156);
    assert!(found.unmeasured.is_empty());
    assert_eq!(found.left_out, 0);
    for clash in &found.found {
        let inside = clash.inside.expect("each clash is inside a post");
        assert!(posts[1..40].contains(&inside));
        let [one, other] = clash.parts;
        let said = clash.says().show(&document);
        assert!(
            said.ends_with(&format!(
                " run into each other inside {}.",
                document.part(inside).unwrap().name
            )),
            "{said}"
        );
        // Volume shared: 1 3/4 x 1/2 x 1 1/2 = 1.3125 in3.
        assert!(
            clash
                .volume
                .equals(kerf_geom::Volume::from_mm3(1.3125 * 16_387.064)),
            "{one} {other} {}",
            clash.volume
        );
    }
}
