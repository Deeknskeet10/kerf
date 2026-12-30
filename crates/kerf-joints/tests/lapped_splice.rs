// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The dovetail and gooseneck splices, worked by hand.
//!
//! 1/64 in is 396,875 nm. One cubic inch is 16,387.064 mm3.
//!
//! # Frames
//!
//! Two timbers 6 in wide and 4 in thick, 18 in long each, lie on edge end
//! to end along the world's +X: Left from x = 0, Right from x = 18 in, the
//! width up the world's Z. Left's own X is the width (up), its own Y the
//! thickness, its own Z its length; its end at the joint is its top end.
//! By default the shape drops in across the width, from Left's own +X, the
//! top edge: the timbers are 6 in deep that way and 4 in across the shape.
//!
//! # The dovetail splice, the picture
//!
//! The made-up wood is a hardwood. The shape is half the depth, 3 in; the
//! seat the other 3 in. From the 4 in across: the dovetail 1/2 x 4 = 2 in
//! long (Kumiki's), 1/4 x 4 = 1 in wide at the neck (Kumiki's four-sided
//! dovetail splice), sloping 1 in 8 (a hardwood's, as Kerf's other
//! dovetails), so 2 / 8 = 1/4 in each side, 1 1/2 in at its end; the seat
//! 1/2 x 4 = 2 in long. The wood beside the socket at the wide end is (4 -
//! 1 1/2) / 2 = 1 1/4 in each side, more than a sixth of 4 in, 2/3 in.
//!
//! The dovetail is a trapezoid, (1 + 1 1/2) / 2 x 2 = 2 1/2 in2, 3 in
//! deep: 7 1/2 in3. Left grows 2 in, 2 x 4 x 6 = 48 in3, keeps the
//! dovetail, and loses 48 - 7 1/2 = 40 1/2 in3 of it; it loses the seat,
//! 2 x 4 x 3 = 24 in3, from its lower half: 64 1/2 in3 in all, cut 20 in
//! long. Right grows the seat, 2 in: of 48 in3 it keeps the lower 24 and
//! loses 24; it loses the socket, 7 1/2 in3: 31 1/2 in3, cut 20 in long.
//! Left comes away up its own +X, 3 in.
//!
//! In a softwood the slope is 1 in 6: on a 4 in timber 2 / 6 = 1/3 in each
//! side, 1 2/3 in at the end, 1 1/6 in beside it; on a 6 in one, the
//! dovetail 3 in long and 1 1/2 in at the neck, 1/2 in each side, 2 1/2 in
//! at the end, 1 3/4 in beside it (hardwood: 3/8 in, 2 1/4 in, 1 7/8 in).
//!
//! # The gooseneck splice, the picture
//!
//! From the Hokkaido report's Fig. 1, on the 4 in across: the gooseneck as
//! long as the timbers are across it, 4 in, its head and its neck 2 in
//! each; the neck 1/4 x 4 = 1 in wide; the head 3/8 x 4 = 1 1/2 in at the
//! hook, narrowing to the neck's 1 in at its end. Seen from above, 1 x 2 +
//! (1 1/2 + 1) / 2 x 2 = 4 1/2 in2, 3 in deep: 13 1/2 in3. Left grows 4
//! in, 4 x 4 x 6 = 96 in3, keeps 13 1/2 and loses 82 1/2, and loses the
//! seat, 24 in3: 106 1/2 in3, cut 22 in long. Right loses 24 + 13 1/2 = 37
//! 1/2 in3, cut 20 in.
//!
//! # Across the thickness
//!
//! Dropped in across the 4 in thickness, the shape is 2 in deep and is
//! measured across the 6 in width: the dovetail 3 in long, 1 1/2 in at the
//! neck, 3/8 in more each side, 2 1/4 in at its end: (1 1/2 + 2 1/4) / 2 x
//! 3 = 5 5/8 in2, 2 in deep: 11 1/4 in3. The seat is 3 in long. Left grows
//! 3 x 6 x 4 = 72 in3 and keeps 11 1/4; it loses the seat, 3 x 6 x 2 = 36
//! in3: 60 3/4 + 36 = 96 3/4 in3. Right loses half its 72 in3 growth, 36,
//! and the socket: 47 1/4 in3. Left comes away up its own +Y, 2 in.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Direction, Document, Face, PartId, Point3, SpeciesKind, Value};
use kerf_geom::{Solid, Volume, measure, part_blank};
use kerf_joints::made_up::{inches_64, joined, lying, part_at, plus, stock};
use kerf_joints::{
    Derived, DovetailSplice, GooseneckSplice, JointKind, JointState, Level, Registry, Step, derive,
};

const LEFT: PartId = PartId::new(1);
const RIGHT: PartId = PartId::new(2);
const CUBIC_INCH_MM3: f64 = 16_387.064; // not a length: a volume

fn case(kind: &dyn JointKind, name: &str) -> Document {
    kind.cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap()
        .document
}

fn loses(
    derived: &Derived,
    part: PartId,
    cubic_inches: f64, // not a length: a volume
) {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    let found = measure(&blank)
        .unwrap()
        .volume
        .less(measure(&shaped.solid).unwrap().volume);
    assert!(
        found.equals(Volume::from_mm3(cubic_inches * CUBIC_INCH_MM3)),
        "{part} loses {found:?}, not {cubic_inches} in3"
    );
}

#[test]
fn a_dovetail_splice_with_a_quarter_neck() {
    let document = case(&DovetailSplice, "two 4x6 timbers on edge");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("depth"), Some(inches_64(192)));
    assert_eq!(values.length("length"), Some(inches_64(128)));
    assert_eq!(values.length("neck"), Some(inches_64(64)));
    assert_eq!(values.slope("slope"), Some((1, 8)));
    assert_eq!(values.length("seat"), Some(inches_64(128)));
    assert_eq!(derived.parts[&LEFT].growth, [(Face::Top, inches_64(128))]);
    assert_eq!(
        derived.parts[&RIGHT].growth,
        [(Face::Bottom, inches_64(128))]
    );
    assert_eq!(derived.parts[&LEFT].blank.length, inches_64(20 * 64));
    assert_eq!(derived.parts[&RIGHT].blank.length, inches_64(20 * 64));
    loses(&derived, LEFT, 64.5);
    loses(&derived, RIGHT, 31.5);
    assert_eq!(
        joint.result.as_ref().unwrap().steps,
        [Step {
            moves: 0,
            along: Direction::plus(Axis::X),
            travel: inches_64(192),
        }]
    );
    assert!(
        joint
            .findings
            .iter()
            .all(|finding| finding.level == Level::Note)
    );
}

#[test]
fn a_gooseneck_splice_by_the_hokkaido_reports_sizes() {
    let document = case(&GooseneckSplice, "two 4x6 timbers on edge");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("length"), Some(inches_64(256)));
    assert_eq!(values.length("neck"), Some(inches_64(64)));
    assert_eq!(values.length("head"), Some(inches_64(96)));
    assert_eq!(values.length("head-length"), Some(inches_64(128)));
    assert_eq!(derived.parts[&LEFT].blank.length, inches_64(22 * 64));
    assert_eq!(derived.parts[&RIGHT].blank.length, inches_64(20 * 64));
    loses(&derived, LEFT, 106.5);
    loses(&derived, RIGHT, 37.5);
}

#[test]
fn across_the_thickness_the_dovetail_is_measured_across_the_width() {
    let document = case(&DovetailSplice, "dropped in across the thickness");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("depth"), Some(inches_64(128)));
    assert_eq!(values.length("neck"), Some(inches_64(96)));
    loses(&derived, LEFT, 96.75);
    loses(&derived, RIGHT, 47.25);
    assert_eq!(
        joint.result.as_ref().unwrap().steps[0].along,
        Direction::plus(Axis::Y)
    );
}

#[test]
fn dropped_in_from_the_other_face_it_comes_away_the_other_way() {
    let document = case(&GooseneckSplice, "dropped in from the other face");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    loses(&derived, LEFT, 106.5);
    loses(&derived, RIGHT, 37.5);
    assert_eq!(
        joint.result.as_ref().unwrap().steps[0].along,
        Direction::minus(Axis::X)
    );
}

/// With nothing set, between ordinary timbers 1 1/2 to 8 in thick and 3
/// 1/2 to 12 in wide, softwood or hardwood, either way across, each kind
/// fits with nothing but its note.
#[test]
fn a_default_lapped_splice_never_warns() {
    let kinds: [&dyn JointKind; 2] = [&DovetailSplice, &GooseneckSplice];
    for kind in kinds {
        for wood in [SpeciesKind::Softwood, SpeciesKind::Hardwood] {
            for thickness in [96, 224, 352, 512] {
                for width in [224, 352, 480, 608, 736] {
                    for across in ["width", "thickness"] {
                        let timber = stock("timber", inches_64(width), inches_64(thickness));
                        let along_x = lying(plus(Axis::Z), plus(Axis::X)).unwrap();
                        let parts = vec![
                            part_at(
                                1,
                                "Left",
                                &timber,
                                inches_64(3072),
                                along_x,
                                Point3::default(),
                            ),
                            part_at(
                                2,
                                "Right",
                                &timber,
                                inches_64(3072),
                                along_x,
                                Point3::new(
                                    inches_64(3072),
                                    kerf_core::Length::ZERO,
                                    kerf_core::Length::ZERO,
                                ),
                            ),
                        ];
                        let settings = vec![kerf_core::Setting::new(
                            "across",
                            Value::Choice(across.to_owned()),
                        )];
                        let document = joined(kind, vec![timber], parts, settings).unwrap();
                        let mut contents = document.contents().clone();
                        for species in &mut contents.species {
                            species.kind = wood;
                        }
                        let document = Document::new(contents).unwrap();
                        let derived = derive(&document, &Registry::builtin());
                        let joint = &derived.joints[&document.joints()[0].id];
                        assert_eq!(
                            joint.state,
                            JointState::Fits,
                            "{} {width} by {thickness}, {across}: {:?}",
                            kind.key(),
                            joint.findings
                        );
                        assert!(
                            joint
                                .findings
                                .iter()
                                .all(|finding| finding.level == Level::Note),
                            "{} {width} by {thickness}, {across}: {:?}",
                            kind.key(),
                            joint.findings
                        );
                    }
                }
            }
        }
    }
}

/// Two 4x6 timbers on edge of `wood`, 18 in each, the shape dropped in
/// across the width, with `settings`.
fn timbers(kind: &dyn JointKind, wood: SpeciesKind, settings: Vec<kerf_core::Setting>) -> Document {
    let timber = stock("timber", inches_64(384), inches_64(256));
    let along_x = lying(plus(Axis::Z), plus(Axis::X)).unwrap();
    let parts = vec![
        part_at(
            1,
            "Left",
            &timber,
            inches_64(1152),
            along_x,
            Point3::default(),
        ),
        part_at(
            2,
            "Right",
            &timber,
            inches_64(1152),
            along_x,
            Point3::new(
                inches_64(1152),
                kerf_core::Length::ZERO,
                kerf_core::Length::ZERO,
            ),
        ),
    ];
    let document = joined(kind, vec![timber], parts, settings).unwrap();
    let mut contents = document.contents().clone();
    for species in &mut contents.species {
        species.kind = wood;
    }
    Document::new(contents).unwrap()
}

fn said(document: &Document, level: Level) -> Vec<String> {
    let derived = derive(document, &Registry::builtin());
    derived.joints[&document.joints()[0].id]
        .findings
        .iter()
        .filter(|finding| finding.level == level)
        .map(|finding| finding.says.show(document))
        .collect()
}

fn length(sixty_fourths: i64) -> Value {
    Value::Length(inches_64(sixty_fourths))
}

/// In a softwood the dovetail slopes 1 in 6.
#[test]
fn a_softwood_dovetail_slopes_one_in_six() {
    let document = timbers(&DovetailSplice, SpeciesKind::Softwood, Vec::new());
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.values.as_ref().unwrap().slope("slope"), Some((1, 6)));
    assert!(said(&document, Level::Warning).is_empty());
}

/// A 3 in neck sloping 1 in 8 over 2 in: 1/4 in more each side, 3 1/2 in at
/// the end, leaving (4 - 3 1/2) / 2 = 1/4 in beside the socket, less than
/// 4 / 6 = 2/3 in.
#[test]
fn thin_wood_beside_the_socket_is_warned_of() {
    let document = timbers(
        &DovetailSplice,
        SpeciesKind::Hardwood,
        vec![kerf_core::Setting::new("neck", length(192))],
    );
    assert_eq!(
        said(&document, Level::Warning),
        [
            "The wood beside the dovetail's socket is 1/4\" at its widest, less than a sixth of \
          the 4\" the timbers are across it: it may split off when the joint is driven \
          together. Make the dovetail narrower or its slope shallower."
        ]
    );
}

/// A 4 in gooseneck with a 3 in head has a 1 in neck, less than half the 4
/// in across it; with a 1 in head, the head is.
#[test]
fn a_short_neck_or_head_is_warned_of() {
    let short_neck = timbers(
        &GooseneckSplice,
        SpeciesKind::Hardwood,
        vec![kerf_core::Setting::new("head-length", length(192))],
    );
    assert_eq!(
        said(&short_neck, Level::Warning),
        [
            "The neck is 1\" long, less than half the 4\" the timbers are across the gooseneck: \
          the short grain beside the socket, between the end of Right and the hook, may shear \
          off. In the Hokkaido tests (report No. 541) the neck was half the joint, and the joint \
          at least as long as the timbers were wide."
        ]
    );
    let short_head = timbers(
        &GooseneckSplice,
        SpeciesKind::Hardwood,
        vec![kerf_core::Setting::new("head-length", length(64))],
    );
    assert_eq!(
        said(&short_head, Level::Warning),
        [
            "The head is 1\" long, less than half the 4\" the timbers are across the gooseneck: \
          it may shear off along the grain, as most of the Hokkaido tests (report No. 541) \
          failed, with the head half the joint and the joint at least as long as the timbers \
          were wide."
        ]
    );
}

#[test]
fn a_lapped_splice_says_to_set_it_over_a_support() {
    for (kind, word) in [
        (&DovetailSplice as &dyn JointKind, "dovetail"),
        (&GooseneckSplice, "gooseneck"),
    ] {
        let document = case(kind, "two 4x6 timbers on edge");
        assert_eq!(
            said(&document, Level::Note),
            [format!(
                "A {word} splice is weak in bending: set it over a support, where its seat \
                 carries the load, or just past one, the timber with the seat running on over the \
                 support. JAANUS names both, the joint set \"squarely set upon a supportive \
                 member such as a pillar\" and the joint in the part of the member \"which \
                 extends beyond the supportive timber\", and of the second says \"This results \
                 in a certain weakness in the jointed member.\" Against pulling apart it holds \
                 only as far as its head and the wood beside its neck do."
            )]
        );
    }
}
