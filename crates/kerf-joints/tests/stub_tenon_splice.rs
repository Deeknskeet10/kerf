// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The stub tenon splice, worked by hand.
//!
//! 1/64 in is 396,875 nm. One cubic inch is 16,387.064 mm3.
//!
//! # Frames
//!
//! Two timbers 6 in wide and 4 in thick, 18 in long each, lie on edge end
//! to end along the world's +X: Left from x = 0, Right from x = 18 in.
//! Left's own X is the world's Z (its width, up), its Z the world's X; its
//! end at the joint is its top end.
//!
//! # The picture: one tongue across the width
//!
//! Kumiki's rules: the tongue is a third of the thickness across it, 4 / 3
//! = 1 1/3 in, which is 21 1/3 sixteenths, to the nearest 1/16 in 1 5/16
//! in; it is half the lesser of 6 in and 4 in long, 2 in. It runs the
//! whole 6 in of the width: 6 x 1 5/16 x 2 = 15 3/4 in3. Left grows 2 in,
//! 6 x 4 x 2 = 48 in3, and keeps the tongue: it loses 48 - 15 3/4 = 32 1/4
//! in3, and is cut 20 in long. Right loses the slot, 15 3/4 in3, and is cut
//! 18 in. Left comes away along its own -Z, 2 in.
//!
//! # The default: one blind tongue
//!
//! The same 4x6. The tongue is centred and stops short of all four faces:
//! a third of the 4 in thickness, 1 5/16 in, by a third of the 6 in width,
//! 2 in, and 2 in long: 1 5/16 x 2 x 2 = 5 1/4 in3. Left grows 48 in3 and
//! keeps the tongue: it loses 48 - 5 1/4 = 42 3/4 in3, and is cut 20 in
//! long. Right loses the mortise, closed on all four sides, 5 1/4 in3. Seen
//! on Right's end the mortise leaves (6 - 2) / 2 = 2 in of wood each side
//! across the width and (4 - 1 5/16) / 2 = 1 11/32 in across the thickness.
//!
//! # A cross in 4 in posts
//!
//! Each tongue is 1 5/16 in, 4 in across and 2 in long. Seen on the end,
//! the cross is 4 x 1 5/16 twice, less the square where they cross:
//! 5 1/4 + 5 1/4 - 1 5/16 x 1 5/16 = 10 1/2 - 1 185/256 = 8 199/256 in2,
//! 2 in long: 17 71/128 in3 = 17.5546875. Left grows 4 x 4 x 2 = 32 in3 and
//! loses 32 - 17.5546875 = 14.4453125 in3; Right loses 17.5546875 in3.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Document, Face, PartId, Point3, SpeciesKind, Value};
use kerf_geom::{Solid, Volume, measure, part_blank};
use kerf_joints::made_up::{inches_64, joined, lying, part_at, plus, stock};
use kerf_joints::{Derived, JointKind, JointState, Level, Registry, StubTenonSplice, derive};

const LEFT: PartId = PartId::new(1);
const RIGHT: PartId = PartId::new(2);
const CUBIC_INCH_MM3: f64 = 16_387.064; // not a length: a volume

fn case(name: &str) -> Document {
    StubTenonSplice
        .cases()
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
fn one_tongue_across_the_width_by_kumikis_rules() {
    let document = case("a tongue across the width");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("thickness"), Some(inches_64(84)));
    assert_eq!(values.length("length"), Some(inches_64(128)));
    assert!(!values.get("width").unwrap().applies);
    assert_eq!(derived.parts[&LEFT].growth, [(Face::Top, inches_64(128))]);
    assert!(derived.parts[&RIGHT].growth.is_empty());
    assert_eq!(derived.parts[&LEFT].blank.length, inches_64(20 * 64));
    loses(&derived, LEFT, 32.25);
    loses(&derived, RIGHT, 15.75);
    let step = joint.result.as_ref().unwrap().steps[0];
    assert_eq!((step.moves, step.travel), (0, inches_64(128)));
    assert_eq!(step.along, kerf_core::Direction::minus(Axis::Z));
    assert!(
        joint
            .findings
            .iter()
            .all(|finding| finding.level == Level::Note)
    );
}

fn notes(document: &Document) -> Vec<String> {
    let derived = derive(document, &Registry::builtin());
    derived.joints[&document.joints()[0].id]
        .findings
        .iter()
        .filter(|finding| finding.level == Level::Note)
        .map(|finding| finding.says.show(document))
        .collect()
}

const IN_LINE_BOTH_WAYS: &str = "keeps the timbers in line both ways, but does not hold them \
                                 from pulling apart: use it where they are pressed together, or \
                                 fasten it.";

#[test]
fn a_blind_tongue_is_the_default_closed_on_all_four_sides() {
    let document = case("two 4x6 timbers, a blind tongue");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.choice("shape"), Some("blind"));
    assert_eq!(values.length("thickness"), Some(inches_64(84)));
    assert_eq!(values.length("width"), Some(inches_64(128)));
    assert_eq!(values.length("length"), Some(inches_64(128)));
    assert_eq!(derived.parts[&LEFT].blank.length, inches_64(20 * 64));
    loses(&derived, LEFT, 42.75);
    loses(&derived, RIGHT, 5.25);
    assert_eq!(
        notes(&document),
        [format!("A blind tongue {IN_LINE_BOTH_WAYS}")]
    );
}

#[test]
fn each_shape_says_what_it_holds() {
    assert_eq!(
        notes(&case("two 4x4 posts, a cross")),
        [format!("A cross {IN_LINE_BOTH_WAYS}")]
    );
    let through = "A tongue that runs through keeps the timbers in line across it only: they can \
                   slide apart along it, and nothing holds them from pulling apart. Use it where \
                   they are held some other way, or fasten it.";
    assert_eq!(notes(&case("a tongue across the width")), [through]);
    assert_eq!(notes(&case("a tongue across the thickness")), [through]);
}

#[test]
fn a_cross_of_two_tongues_leaves_four_corners() {
    let document = case("two 4x4 posts, a cross");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    loses(&derived, LEFT, 14.445_312_5);
    loses(&derived, RIGHT, 17.554_687_5);
}

/// With nothing set, between ordinary timbers 1 1/2 to 8 in thick and 3
/// 1/2 to 12 in wide, softwood or hardwood, each shape fits with nothing
/// but its note.
#[test]
fn a_default_stub_tenon_splice_never_warns() {
    for wood in [SpeciesKind::Softwood, SpeciesKind::Hardwood] {
        for thickness in [96, 224, 352, 512] {
            for width in [224, 352, 480, 608, 736] {
                for shape in ["blind", "across-width", "across-thickness", "cross"] {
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
                        "shape",
                        Value::Choice(shape.to_owned()),
                    )];
                    let document = joined(&StubTenonSplice, vec![timber], parts, settings).unwrap();
                    let mut contents = document.contents().clone();
                    for species in &mut contents.species {
                        species.kind = wood;
                    }
                    let document = Document::new(contents).unwrap();
                    let derived = derive(&document, &Registry::builtin());
                    let joint = &derived.joints[&document.joints()[0].id];
                    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
                    assert!(
                        joint
                            .findings
                            .iter()
                            .all(|finding| finding.level == Level::Note),
                        "{width} by {thickness}, {shape}: {:?}",
                        joint.findings
                    );
                }
            }
        }
    }
}
