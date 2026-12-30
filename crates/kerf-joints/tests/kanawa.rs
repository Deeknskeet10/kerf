// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The keyed oblique scarf, worked by hand.
//!
//! 1/64 in is 396,875 nm. One cubic inch is 16,387.064 mm3.
//!
//! # Frames
//!
//! Two timbers 6 in wide and 4 in thick, 18 in long each, lie on edge end
//! to end along the world's +X: Left from x = 0, Right from x = 18 in, the
//! width up the world's Z. Left's own X is the width (up), its own Y the
//! thickness, its own Z its length; its end at the joint is its top end.
//! By default the scarf runs across the thickness, 4 in, and the key
//! stands through the width, 6 in, as in the Hokkaido report's drawing.
//!
//! # The sizes
//!
//! - The scarf: twice the 6 in along the key, 12 in (more than twice the 4
//!   in across, 8 in). Each timber grows 6 in, and is cut 24 in long.
//! - The key: 4/8 = 1/2 in wide; 3 x 4 / 20 = 0.6 in long, 9.6 sixteenths,
//!   to the nearest 5/8 in; 6 + 1 = 7 in long as a blank.
//! - The tongues: 4/8 = 1/2 in.
//! - The stubs: 4/5 = 0.8 in, 12.8 sixteenths, 13/16 in; less than a third
//!   of 6 in.
//!
//! # The volumes
//!
//! The joint fills 12 x 4 x 6 = 288 in3, less the key's room, K, about 1/2 x
//! 5/8 x 6 = 1.875 in3 (its sides are whole steps of the slope, within one
//! step, under 1,449 nm, of 1/2 and 5/8 in). The two timbers' shares are
//! the same shape turned half round, so each keeps (288 - K) / 2 of it.
//! Left's blank is 24 x 4 x 6 = 576 in3, of which its body outside the
//! joint, 12 x 4 x 6 = 288 in3, is untouched: it loses 576 - 288 - (288 -
//! K) / 2 = 144 + K / 2 in3, about 144.9375. So does Right.
//!
//! # Coming apart
//!
//! The key out along Left's own +X, through the 6 in width. Then Left back
//! along its own -Z by the tongues' 1/2 in, then across the scarf along its
//! own +Y by the 4 in thickness.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Direction, Document, PartId, Point3, SpeciesKind, Value};
use kerf_geom::{Solid, Volume, measure, part_blank};
use kerf_joints::made_up::{inches_64, joined, lying, part_at, plus, stock};
use kerf_joints::{
    Derived, JointKind, JointState, Kanawa, Level, Registry, Size, Source, Step, derive,
};

const LEFT: PartId = PartId::new(1);
const RIGHT: PartId = PartId::new(2);
const CUBIC_INCH_MM3: f64 = 16_387.064; // not a length: a volume

fn case(name: &str) -> Document {
    Kanawa
        .cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap()
        .document
}

fn lost(derived: &Derived, part: PartId) -> Volume {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    measure(&blank)
        .unwrap()
        .volume
        .less(measure(&shaped.solid).unwrap().volume)
}

/// Within one step of the slope, the most a key's side can be from its
/// setting: 1,449 nm, the longest step a run of at most 1024 nm gives.
fn near(found: kerf_core::Length, sixty_fourths: i64) {
    let off = (found.nm() - inches_64(sixty_fourths).nm()).abs();
    assert!(
        off <= 1_449,
        "{found:?} is {off} nm from {sixty_fourths}/64 in"
    );
}

#[test]
fn the_picture_by_the_hokkaido_reports_sizes() {
    let document = case("two 4x6 timbers on edge");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("length"), Some(inches_64(768)));
    assert_eq!(values.length("key"), Some(inches_64(32)));
    assert_eq!(values.length("key-length"), Some(inches_64(40)));
    assert_eq!(values.length("tongue"), Some(inches_64(32)));
    assert_eq!(values.length("stub"), Some(inches_64(52)));
    assert_eq!(values.choice("across"), Some("thickness"));
    assert_eq!(derived.parts[&LEFT].blank.length, inches_64(24 * 64));
    assert_eq!(derived.parts[&RIGHT].blank.length, inches_64(24 * 64));

    let result = joint.result.as_ref().unwrap();
    let key = &result.accessories[0];
    assert_eq!((key.label, key.source), ("key", Source::Made));
    assert!(key.trimmed && key.locks);
    let Size::Flat {
        width,
        thickness,
        length,
    } = key.size
    else {
        panic!("{:?}", key.size);
    };
    near(width, 40);
    near(thickness, 32);
    assert_eq!(length, inches_64(7 * 64));
    assert_eq!(key.travel, inches_64(384));

    // K, measured, is the key's room; it is 1.875 in3 to within one step
    // of the slope on each side: (1/2 + 5/8) x 1,449 nm x 6 in.
    let k = measure(key.solid.as_ref().unwrap()).unwrap().volume;
    let k_in3 = k.mm3() / CUBIC_INCH_MM3;
    assert!((k_in3 - 1.875).abs() < 4e-4, "K is {k_in3} in3");
    let expected = Volume::from_mm3(144.0 * CUBIC_INCH_MM3 + k.mm3() / 2.0);
    for part in [LEFT, RIGHT] {
        let found = lost(&derived, part);
        assert!(
            found.equals(expected),
            "{part} loses {found:?}, not {expected:?}"
        );
    }

    assert_eq!(
        result.steps,
        [
            Step {
                moves: 0,
                along: Direction::minus(Axis::Z),
                travel: inches_64(32),
            },
            Step {
                moves: 0,
                along: Direction::plus(Axis::Y),
                travel: inches_64(256),
            },
        ]
    );
    assert!(
        joint
            .findings
            .iter()
            .all(|finding| finding.level == Level::Note),
        "{:?}",
        joint.findings
    );
}

#[test]
fn without_stub_tenons_it_warns_that_it_can_slide_sideways() {
    let document = case("without stub tenons");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let warnings: Vec<String> = joint
        .findings
        .iter()
        .filter(|finding| finding.level == Level::Warning)
        .map(|finding| finding.says.show(&document))
        .collect();
    assert_eq!(
        warnings,
        [
            "Without stub tenons nothing holds the timbers from sliding apart sideways, along the \
          key: fasten the joint, or keep the stubs."
        ]
    );
}

/// With nothing set but the way the scarf runs, between ordinary timbers
/// 1 1/2 to 8 in thick and 3 1/2 to 12 in wide, 8 ft long, softwood or
/// hardwood, the joint fits with nothing but its note.
#[test]
fn a_default_keyed_oblique_scarf_never_warns() {
    for wood in [SpeciesKind::Softwood, SpeciesKind::Hardwood] {
        for thickness in [96, 224, 352, 512] {
            for width in [224, 352, 480, 608, 736] {
                for across in ["thickness", "width"] {
                    let timber = stock("timber", inches_64(width), inches_64(thickness));
                    let along_x = lying(plus(Axis::Z), plus(Axis::X)).unwrap();
                    let parts = vec![
                        part_at(
                            1,
                            "Left",
                            &timber,
                            inches_64(6144),
                            along_x,
                            Point3::default(),
                        ),
                        part_at(
                            2,
                            "Right",
                            &timber,
                            inches_64(6144),
                            along_x,
                            Point3::new(
                                inches_64(6144),
                                kerf_core::Length::ZERO,
                                kerf_core::Length::ZERO,
                            ),
                        ),
                    ];
                    let settings = vec![kerf_core::Setting::new(
                        "across",
                        Value::Choice(across.to_owned()),
                    )];
                    let document = joined(&Kanawa, vec![timber], parts, settings).unwrap();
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
                        "{width} by {thickness}, {across}: {:?}",
                        joint.findings
                    );
                    assert!(
                        joint
                            .findings
                            .iter()
                            .all(|finding| finding.level == Level::Note),
                        "{width} by {thickness}, {across}: {:?}",
                        joint.findings
                    );
                }
            }
        }
    }
}
