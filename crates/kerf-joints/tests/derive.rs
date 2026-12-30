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
    Axis, Command, Dimension, Document, Face, Joint, JointId, Length, Meeting, PartId, Point3,
    Setting, Side, SizeNote, Sizing, Stock, Value,
};
use kerf_geom::{Cuboid, Solid};
use kerf_joints::made_up::{self, inches_64, rail_and_post, stock};
use kerf_joints::{
    Butt, Case, Finding, Growth, JointKind, JointResult, JointState, Level, Miter, MortiseAndTenon,
    Param, ParamKind, PartCut, Piece, Refusal, Registry, Resolved, Says, Site, Step, Values,
    clashes, derive,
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
    only_where_it_applies: false,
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
            accessories: Vec::new(),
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

/// Where joints together would grow a part past its stock, the one that
/// asks the most at that face is refused, and the rest are tried again.
/// The rail's stock is 3 1/2 in wide and the rail is ripped to 3 in, so
/// 1/2 in is left. Against the post a strip grows its right edge 5/8 in;
/// against a second post at its other end, 1/8 in. Together they ask
/// 5/8 in there, 1/8 in more than is left: the first is refused with
/// that 1/8 in (3 + 5/8 - 3 1/2), for it does not fit even alone. Without
/// it the rail grows 1/8 in, 3 1/8 in to cut, within its stock, and the
/// second is cut.
#[test]
fn only_the_joint_that_asks_too_much_at_a_face_is_refused() {
    let mut parts = rail_and_post(
        &rail(),
        &post(),
        inches_64(1280),
        inches_64(1920),
        inches_64(1664),
        false,
    );
    parts[0].width = Sizing::Own(inches_64(192));
    // The rail's top end is at 1 3/4 + 20 = 21 3/4 in; the second post's
    // left face is there, its middle 1 3/4 in further on.
    parts.push(made_up::part(
        3,
        "Far post",
        &post(),
        inches_64(1920),
        made_up::STANDING,
        Point3::new(inches_64(1392 + 112), Length::ZERO, Length::ZERO),
    ));
    let loose = made_up::document(vec![rail(), post()], parts, Vec::new()).unwrap();
    let by = |sixty_fourths: i64| vec![Setting::new("by", Value::Length(inches_64(sixty_fourths)))];
    let document = with_joints(
        loose,
        vec![
            (&EdgeStrip, RAIL, POST, by(40)),
            (&EdgeStrip, RAIL, PartId::new(3), by(8)),
        ],
    );
    let derived = derive(&document, &registry());
    assert_eq!(
        state_words(&document, &derived.joints[&JointId::new(1)].state),
        "Rail would have to be 1/8\" wider than its stock gives to take this joint. Make Rail \
         smaller by that much, or the joint shallower."
    );
    assert_eq!(derived.joints[&JointId::new(2)].state, JointState::Fits);
    let shaped = &derived.parts[&RAIL];
    assert_eq!(shaped.growth, [(Face::Right, inches_64(8))]);
    assert_eq!(shaped.blank.width, inches_64(200));
    assert!(shaped.unsure);
}

/// The finished solid is the stored box less what is removed, with what
/// is kept joined on after, kept shallow: a union of the box and the tenon
/// for the rail, a difference of the box and the mortise for the post.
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

/// One cubic inch in cubic nanometres: 25,400,000^3.
const CUBIC_INCH: i128 = 25_400_000 * 25_400_000 * 25_400_000;

/// `document` with joints of these kinds between these parts, as
/// `detect` finds them to meet, numbered from 1, each with its settings.
fn with_joints(
    document: Document,
    joints: Vec<(&dyn JointKind, PartId, PartId, Vec<Setting>)>,
) -> Document {
    let mut contents = document.contents().clone();
    for (number, (kind, one, other, settings)) in joints.into_iter().enumerate() {
        let meeting = kerf_joints::detect(&document, one, other).unwrap();
        let mut joint = kerf_joints::new_joint(&document, kind, meeting);
        joint.id = JointId::new(number as u64 + 1);
        joint.settings = settings;
        contents.joints.push(joint);
    }
    Document::new(contents).unwrap()
}

/// The exact volume of a part's finished solid, and the same on its mesh.
fn finished_volume(derived: &kerf_joints::Derived, part: PartId) -> (i128, kerf_geom::Volume) {
    let solid = &derived.parts[&part].solid;
    (
        kerf_geom::box_volume(solid).unwrap(),
        kerf_geom::measure(solid).unwrap().volume,
    )
}

/// A rail with a tenon on its end and a groove along its edge. The rail
/// and post are those of `rail_and_post`, the rail's upper edge 26 in up:
/// it is 3 1/2 in wide (upright), 1 1/2 in thick (y from -3/4 to 3/4 in)
/// and 20 in long, from x = 1 3/4 in to 21 3/4 in. A made-up panel 1/4 in
/// thick, cut 6 in wide from 8 in stock and 20 in long, stands on the
/// rail's upper edge with its grain along the rail's, y from -1/8 to
/// 1/8 in. Its edge is the narrower, so it meets: a groove, set 1/2 in
/// deep, z from 25 1/2 to 26 in, along the rail and out through both its
/// ends, where it is cut 1/64 in past them. The tenon is set back nothing
/// from the rail's upper edge: z from 26 - 1 3/4 = 24 1/4 in to 26 in, y
/// from -1/4 to 1/4 in, 2 1/2 in long past the rail's end.
///
/// The groove runs out through the rail's end where the tenon is, over
/// 1/4 in (y) by 1/2 in (z), and a housing that runs out through an end
/// runs on through what the part is grown by there (ADR 0013), as the saw
/// that ploughs the groove before the tenon is cut does: the tenon loses
/// the groove along its whole 2 1/2 in, 1/4 x 1/2 x 2 1/2 = 0.3125 in3.
/// The rail is its stored box, 3 1/2 x 1 1/2 x 20 = 105 in3, less the
/// groove inside it, 1/4 x 1/2 x 20 = 2.5 in3, with the tenon, 1/2 x 1 3/4
/// x 2 1/2 = 2.1875 in3, less the groove through it: 104.375 in3 exactly.
/// (Before that rule the tenon was left whole, 104.6875 in3.)
#[test]
fn a_groove_out_through_an_end_runs_on_through_the_tenon_there() {
    let panel = stock("panel", inches_64(512), inches_64(16));
    let mut parts = rail_and_post(
        &rail(),
        &post(),
        inches_64(1280),
        inches_64(1920),
        inches_64(1664),
        false,
    );
    let mut board = made_up::part(
        3,
        "Panel",
        &panel,
        inches_64(1280),
        made_up::lying(made_up::plus(Axis::Z), made_up::plus(Axis::X)).unwrap(),
        Point3::default(),
    );
    board.width = Sizing::Own(inches_64(384));
    parts.push(made_up::put_at(
        board,
        &panel,
        Point3::new(inches_64(112), inches_64(-8), inches_64(1664)),
    ));
    let loose = made_up::document(vec![rail(), post(), panel], parts, Vec::new()).unwrap();
    let document = with_joints(
        loose,
        vec![
            (
                &MortiseAndTenon,
                RAIL,
                POST,
                vec![Setting::new("set-back", Value::Length(Length::ZERO))],
            ),
            (
                &kerf_joints::Groove,
                PartId::new(3),
                RAIL,
                vec![Setting::new("depth", Value::Length(inches_64(32)))],
            ),
        ],
    );
    let registry = Registry::builtin();
    let derived = derive(&document, &registry);
    for worked in derived.joints.values() {
        assert_eq!(state_words(&document, &worked.state), "fits");
    }
    let (exact, mesh) = finished_volume(&derived, RAIL);
    assert_eq!(exact * 1_000, 104_375 * CUBIC_INCH);
    assert!(mesh.equals(kerf_geom::Volume::from_mm3(104.375 * 16_387.064)));
}

/// A leg with a mortise open at its top and a tenon on that same end. The
/// rail of `rail_and_post` is level with the top of the 30 in post, its
/// tenon set back nothing, so its mortise is open at the post's top and
/// cut 1/64 in past it: x from 1 3/4 - 2 1/2 = -3/4 in to 1 3/4 in, y
/// from -1/4 to 1/4 in, z from 30 - 1 3/4 = 28 1/4 in to 30 in, 2.1875
/// in3 inside the post. On the post's top lies a made-up beam of the same
/// 3 1/2 in square stock, 20 in long along the world's X, centred over
/// the post, and the post's top end has a tenon set 1/2 in thick, 1 3/4 in
/// wide and 2 in long into it: the post is square, so its width runs
/// along the beam's grain, x from -7/8 to 7/8 in, y from -1/4 to 1/4 in.
///
/// The mortise's cut past the top lies over the tenon's root for
/// 1 5/8 in (x from -3/4 to 7/8 in) by 1/2 in, and runs on through the
/// tenon the post is grown by there (ADR 0013), as the chisel that chops
/// the open mortise does: 1 5/8 x 1/2 x 2 = 1.625 in3 of the tenon goes.
/// The post is its box, 3 1/2 x 3 1/2 x 30 = 367.5 in3, less the mortise,
/// with the tenon, 1/2 x 1 3/4 x 2 = 1.75 in3, less that: 365.4375 in3
/// exactly. (Before that rule the tenon was left whole, 367.0625 in3.)
#[test]
fn a_mortise_open_at_an_end_runs_on_through_the_tenon_there() {
    let mut parts = rail_and_post(
        &rail(),
        &post(),
        inches_64(1280),
        inches_64(1920),
        inches_64(1920),
        false,
    );
    parts.push(made_up::part_at(
        3,
        "Beam",
        &post(),
        inches_64(1280),
        made_up::lying(made_up::plus(Axis::Y), made_up::plus(Axis::X)).unwrap(),
        Point3::new(inches_64(-640), inches_64(-112), inches_64(1920)),
    ));
    let loose = made_up::document(vec![rail(), post()], parts, Vec::new()).unwrap();
    let length =
        |key: &str, sixty_fourths: i64| Setting::new(key, Value::Length(inches_64(sixty_fourths)));
    let document = with_joints(
        loose,
        vec![
            (
                &MortiseAndTenon,
                RAIL,
                POST,
                vec![Setting::new("set-back", Value::Length(Length::ZERO))],
            ),
            (
                &MortiseAndTenon,
                POST,
                PartId::new(3),
                vec![
                    length("thickness", 32),
                    length("width", 112),
                    length("length", 128),
                ],
            ),
        ],
    );
    let derived = derive(&document, &Registry::builtin());
    for worked in derived.joints.values() {
        assert_eq!(state_words(&document, &worked.state), "fits");
    }
    assert_eq!(derived.parts[&POST].growth, [(Face::Top, inches_64(128))]);
    let (exact, mesh) = finished_volume(&derived, POST);
    assert_eq!(exact * 10_000, 3_654_375 * CUBIC_INCH);
    assert!(mesh.equals(kerf_geom::Volume::from_mm3(365.4375 * 16_387.064)));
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

/// The made-up rail into the made-up post with a mortise and tenon, the
/// post `post_length` long and the rail's upper edge `top` up, as
/// `detect` finds them to meet.
fn mortised(post_length: i64, top: i64) -> Document {
    made_up::joined(
        &MortiseAndTenon,
        vec![rail(), post()],
        rail_and_post(
            &rail(),
            &post(),
            inches_64(1280),
            inches_64(post_length),
            inches_64(top),
            false,
        ),
        Vec::new(),
    )
    .unwrap()
}

/// `document` with `command` applied.
fn changed(document: &Document, command: Command) -> Document {
    let mut document = document.clone();
    document.apply(command).unwrap();
    document
}

fn length_of(part: PartId, sixty_fourths: i64) -> Command {
    Command::SetLength {
        part,
        length: inches_64(sixty_fourths),
    }
}

/// A rail level with the top of a post, 30 in long, is stored as a
/// corner. Made 2 in longer, the post's top is 32 in up and the rail's
/// upper edge 2 in below it: the end of the rail still meets the same
/// side of the same post, so the joint still fits and is handed to the
/// kind as a butt. It works out exactly what a rail 2 in below the top of
/// a 32 in post works out, joined there from the start: the tenon 1/2 in
/// by 1 3/4 in by 2 1/2 in, set back 7/8 in, and the mortise from
/// 26 1/2 in plus 7/8 in, 27 3/8 in, to 29 1/8 in up, where it was,
/// measured from the post's bottom. Its first length again, everything is as at first.
#[test]
fn lengthening_a_post_keeps_its_corner_joint_and_follows_it() {
    let first = mortised(1920, 1920);
    assert!(matches!(
        first.joints()[0].meeting,
        Meeting::Corner { end: Face::Top, .. }
    ));
    let at_first = derive(&first, &registry());
    let joint = first.joints()[0].id;
    assert!(matches!(
        at_first.joints[&joint].stands,
        Some(Meeting::Corner { .. })
    ));

    let longer = changed(&first, length_of(POST, 2048));
    let worked = derive(&longer, &registry());
    let after = &worked.joints[&joint];
    assert_eq!(after.state, JointState::Fits);
    assert!(matches!(after.stands, Some(Meeting::Butt { .. })));
    assert_eq!(
        worked.parts[&POST].features, at_first.parts[&POST].features,
        "the mortise stays where the rail is"
    );
    let values = after.values.as_ref().unwrap();
    assert_eq!(values.length("thickness"), Some(inches_64(32)));
    assert_eq!(values.length("width"), Some(inches_64(112)));
    assert_eq!(values.length("length"), Some(inches_64(160)));
    assert_eq!(values.length("set-back"), Some(inches_64(56)));

    // Joined below the top from the start: the same, to the last field.
    let below = mortised(2048, 1920);
    assert!(matches!(below.joints()[0].meeting, Meeting::Butt { .. }));
    assert_eq!(worked, derive(&below, &registry()));

    let again = changed(&longer, length_of(POST, 1920));
    assert_eq!(derive(&again, &registry()), at_first);
}

/// A rail against the middle of a post, stored as a butt: the post made
/// 2 in longer changes nothing about the joint or either part but the
/// post's length.
#[test]
fn lengthening_a_post_leaves_a_joint_in_its_middle_alone() {
    let first = mortised(1920, 1664);
    let at_first = derive(&first, &registry());
    let joint = first.joints()[0].id;
    let longer = changed(&first, length_of(POST, 2048));
    let worked = derive(&longer, &registry());
    assert_eq!(worked.joints[&joint], at_first.joints[&joint]);
    assert_eq!(worked.parts[&RAIL], at_first.parts[&RAIL]);
    assert_eq!(worked.parts[&POST].features, at_first.parts[&POST].features);
    assert_eq!(worked.parts[&POST].blank.length, inches_64(2048));
}

/// The tenon's length follows the post's depth by the kind's rule: the
/// smaller of five times the 1/2 in thickness, 2 1/2 in, and three
/// quarters of the depth rounded down to 1/16 in. The post's own width,
/// across which the tenon goes, is set and the post moved by half the
/// change so that its right face stays on the rail's end (1 3/4 in from
/// the post's first middle):
///
/// - 3 in, moved 1/4 in towards the rail: 3/4 x 3 = 2 1/4 in.
/// - 3 1/4 in, moved 1/8 in: 3/4 x 3 1/4 = 2 7/16 in.
/// - 4 in, moved 1/4 in away: 3/4 x 4 = 3 in, so five times, 2 1/2 in.
#[test]
fn a_tenon_follows_the_depth_of_its_post() {
    let first = mortised(1920, 1664);
    let joint = first.joints()[0].id;
    for (width, moved, length) in [(192, 16, 144), (208, 8, 156), (256, -16, 160)] {
        let mut placement = first.part(POST).unwrap().placement.clone();
        placement.origin.x = inches_64(moved);
        let document = changed(
            &changed(
                &first,
                Command::SetSizing {
                    part: POST,
                    side: Side::Width,
                    sizing: Sizing::Own(inches_64(width)),
                },
            ),
            Command::SetPlacement {
                part: POST,
                placement,
            },
        );
        let worked = derive(&document, &registry());
        let after = &worked.joints[&joint];
        assert_eq!(
            state_words(&document, &after.state),
            "fits",
            "a post {width}/64 in wide"
        );
        assert_eq!(
            after.values.as_ref().unwrap().length("length"),
            Some(inches_64(length)),
            "a post {width}/64 in wide"
        );
        assert_eq!(
            worked.parts[&RAIL].growth,
            [(Face::Bottom, inches_64(length))]
        );
    }
}

/// A miter needs a corner. The made-up frame: a stile 3 in wide and 24
/// in long lying along the world's +Y from the origin, and a rail as wide
/// lying along +X with its end on the stile's right edge and its far side
/// at 24 in, level with the stile's top. Made 2 in longer, the stile's top
/// is at 26 in and the rail stops 2 in short of it: the joint does not
/// fit, in the miter's words. Its first length again, everything is as at
/// first.
#[test]
fn a_miter_stops_fitting_when_its_corner_is_gone_and_fits_again() {
    let frame = stock("frame", inches_64(192), inches_64(48));
    let first = made_up::joined(
        &Miter,
        vec![frame.clone()],
        vec![
            made_up::part_at(
                1,
                "Rail",
                &frame,
                inches_64(1152),
                made_up::lying(made_up::plus(Axis::Y), made_up::plus(Axis::X)).unwrap(),
                Point3::new(inches_64(192), inches_64(1344), Length::ZERO),
            ),
            made_up::part_at(
                2,
                "Stile",
                &frame,
                inches_64(1536),
                made_up::lying(made_up::plus(Axis::X), made_up::plus(Axis::Y)).unwrap(),
                Point3::default(),
            ),
        ],
        Vec::new(),
    )
    .unwrap();
    let registry = Registry::builtin();
    let at_first = derive(&first, &registry);
    let joint = first.joints()[0].id;
    assert_eq!(at_first.joints[&joint].state, JointState::Fits);

    let longer = changed(&first, length_of(POST, 1664));
    let worked = derive(&longer, &registry);
    let after = &worked.joints[&joint];
    assert_eq!(
        state_words(&longer, &after.state),
        "Rail does not end level with the end of Stile: it stops 2\" short of it. A miter \
         needs a corner."
    );
    assert!(matches!(after.stands, Some(Meeting::Butt { .. })));
    assert!(after.result.is_none());

    let again = changed(&longer, length_of(POST, 1536));
    assert_eq!(derive(&again, &registry), at_first);
}

/// A value of the wrong sort for each parameter of each kind, set on its
/// first case: the finding that says so names the setting by its label
/// with the joint's parts filled in, never `{first}` or `{second}`, and a
/// label that stands for a part says that part's name.
#[test]
fn a_setting_of_the_wrong_sort_is_named_with_the_parts() {
    let registry = Registry::builtin();
    let mut named = 0;
    for kind in registry.kinds() {
        let case = kind.cases().remove(0).document;
        let parts = case.joints()[0].meeting.parts();
        let names = parts.map(|part| case.part(part).unwrap().name.clone());
        for param in kind.params() {
            let wrong = match param.kind {
                ParamKind::Toggle => Value::Length(inches_64(64)),
                _ => Value::Toggle(true),
            };
            let mut contents = case.contents().clone();
            contents.joints[0].settings = vec![Setting::new(param.key, wrong)];
            let document = Document::new(contents).unwrap();
            let derived = derive(&document, &registry);
            let worked = &derived.joints[&document.joints()[0].id];
            let what = format!("{} / {}", kind.key(), param.key);
            let finding = worked
                .findings
                .iter()
                .find(|finding| finding.about == param.key && finding.level == Level::Wrong)
                .unwrap_or_else(|| panic!("{what}: no finding"));
            let words = finding.says.show(&document);
            for finding in &worked.findings {
                let shown = finding.says.show(&document);
                assert!(
                    !shown.contains("{first}") && !shown.contains("{second}"),
                    "{what}: {shown}"
                );
            }
            for (word, name) in [("{first}", &names[0]), ("{second}", &names[1])] {
                if param.label.contains(word) {
                    named += 1;
                    assert!(words.contains(name.as_str()), "{what}: {words}");
                }
            }
        }
    }
    // The half lap's two notch widths, at least, name a part.
    assert!(named >= 2, "{named}");
}
