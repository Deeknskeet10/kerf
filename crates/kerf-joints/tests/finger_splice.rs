// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The finger splice, worked by hand.
//!
//! 1/64 in is 396,875 nm. One cubic inch is 16,387.064 mm3.
//!
//! # Frames
//!
//! Two boards 3 1/2 in wide and 3/4 in thick, 12 in long each, lie flat end
//! to end along the world's +X: Left from x = 0, Right from x = 12 in, the
//! width along the world's Y. Left's own Z is the world's X, its own X the
//! width; its end at the joint is its top end, z = 12 in.
//!
//! # The picture
//!
//! Kumiki's count: 3 1/2 / 3/4 = 4.67, to the nearest whole 5 fingers,
//! each 3 1/2 / 5 = 0.7 in wide (exactly 1,778,000 nm, so all five are
//! even). Its length: twice 0.7, 1.4 in, 22.4 sixteenths, to the nearest
//! 1/16 in 1 3/8 in. Each board's share is 11/16 in.
//!
//! Left grows 11/16 in: 11/16 x 3 1/2 x 3/4 = 1.8046875 in3. It keeps the
//! first, third and fifth fingers there, 3/5 of it, and loses the other
//! 2/5, 0.721875 in3. Within its stored box it loses the slots of Right's
//! second and fourth fingers, 11/16 in long: 2/5 of 1.8046875, 0.721875
//! in3. Left loses 1.44375 in3 and is cut 12 11/16 in long. Right keeps
//! 2/5 of its growth and loses 3/5, 1.0828125 in3, and the slots of Left's
//! three fingers, 1.0828125 in3: 2.165625 in3, and is cut 12 11/16 in.
//! Left comes away along its own -Z, 1 3/8 in.
//!
//! # Two fingers
//!
//! Each finger is 1 3/4 in, and the length follows the count as set:
//! twice 1 3/4, 3 1/2 in, already on the grid, a share of 1 3/4 in. Each
//! board grows 1 3/4 x 3 1/2 x 3/4 = 4.59375 in3, keeps half of it, and
//! loses the other half and the half of its end the other's finger fills:
//! 2.296875 + 2.296875 = 4.59375 in3 each.
//!
//! # How much glue
//!
//! The glue holds on the fingers' side-grain cheeks: between n fingers
//! there are n - 1 of them, each as long as a finger and as deep as the
//! board is thick. Over the board's section, W wide and t thick, that is
//! (n - 1) x L x t / (W x t) = (n - 1) x L / W. The picture: 4 x 1 3/8 /
//! 3 1/2 = 5 1/2 / 3 1/2 = 1.571..., 1.6 to a tenth. Two fingers: 1 x 3
//! 1/2 / 3 1/2 = 1.0.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Direction, Document, Face, PartId, Point3, SpeciesKind};
use kerf_geom::{Solid, Volume, measure, part_blank};
use kerf_joints::made_up::{inches_64, joined, lying, part_at, plus, stock};
use kerf_joints::{Derived, FingerSplice, JointKind, JointState, Level, Registry, Step, derive};

const LEFT: PartId = PartId::new(1);
const RIGHT: PartId = PartId::new(2);
const CUBIC_INCH_MM3: f64 = 16_387.064; // not a length: a volume

fn case(name: &str) -> Document {
    FingerSplice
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
fn five_fingers_of_a_board_thickness_in_a_one_by_four() {
    let document = case("two 1x4 boards, fingers seen from above");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.count("fingers"), Some(5));
    assert_eq!(values.length("length"), Some(inches_64(88)));
    assert_eq!(derived.parts[&LEFT].growth, [(Face::Top, inches_64(44))]);
    assert_eq!(
        derived.parts[&RIGHT].growth,
        [(Face::Bottom, inches_64(44))]
    );
    assert_eq!(derived.parts[&LEFT].blank.length, inches_64(812));
    assert_eq!(derived.parts[&RIGHT].blank.length, inches_64(812));
    loses(&derived, LEFT, 1.443_75);
    loses(&derived, RIGHT, 2.165_625);
    assert_eq!(
        joint.result.as_ref().unwrap().steps,
        [Step {
            moves: 0,
            along: Direction::minus(Axis::Z),
            travel: inches_64(88),
        }]
    );
    assert!(
        joint
            .findings
            .iter()
            .all(|finding| finding.level == Level::Note)
    );
}

fn glue_note(cheeks: &str) -> String {
    format!(
        "A finger splice holds by its glue: glue every finger. Its glued cheeks of side grain \
         are {cheeks} times the boards' section, and the Wood Handbook asks a glued end joint \
         for 10 times \"to approximate the tensile strength of clear solid wood\": it is much \
         weaker than the board. To lengthen a board that carries load, a scarf is the stronger \
         way."
    )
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

#[test]
fn the_note_says_how_many_times_the_section_the_glue_is() {
    assert_eq!(
        notes(&case("two 1x4 boards, fingers seen from above")),
        [glue_note("1.6")]
    );
    assert_eq!(notes(&case("two fingers, the fewest")), [glue_note("1.0")]);
}

#[test]
fn two_fingers_split_the_width_in_half() {
    let document = case("two fingers, the fewest");
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    assert_eq!(
        joint.values.as_ref().unwrap().length("length"),
        Some(inches_64(224))
    );
    loses(&derived, LEFT, 4.593_75);
    loses(&derived, RIGHT, 4.593_75);
}

/// With nothing set, between ordinary boards and timbers 1 1/2 to 8 in
/// thick and 3 1/2 to 12 in wide, softwood or hardwood, the splice fits
/// with nothing but its note.
#[test]
fn a_default_finger_splice_never_warns() {
    for wood in [SpeciesKind::Softwood, SpeciesKind::Hardwood] {
        for thickness in [48, 96, 224, 352, 512] {
            for width in [224, 352, 480, 608, 736] {
                let board = stock("board", inches_64(width), inches_64(thickness));
                let along_x = lying(plus(Axis::Y), plus(Axis::X)).unwrap();
                let parts = vec![
                    part_at(
                        1,
                        "Left",
                        &board,
                        inches_64(3072),
                        along_x,
                        Point3::default(),
                    ),
                    part_at(
                        2,
                        "Right",
                        &board,
                        inches_64(3072),
                        along_x,
                        Point3::new(
                            inches_64(3072),
                            kerf_core::Length::ZERO,
                            kerf_core::Length::ZERO,
                        ),
                    ),
                ];
                let document = joined(&FingerSplice, vec![board], parts, Vec::new()).unwrap();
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
                    "{width} by {thickness}: {:?}",
                    joint.findings
                );
                assert!(
                    joint
                        .findings
                        .iter()
                        .all(|finding| finding.level == Level::Note),
                    "{width} by {thickness}: {:?}",
                    joint.findings
                );
            }
        }
    }
}

/// Two boards of `board`, `long` sixty-fourths each, lying flat end to
/// end, with `settings`.
fn boards(board: &kerf_core::Stock, long: i64, settings: Vec<kerf_core::Setting>) -> Document {
    let along_x = lying(plus(Axis::Y), plus(Axis::X)).unwrap();
    let parts = vec![
        part_at(
            1,
            "Left",
            board,
            inches_64(long),
            along_x,
            Point3::default(),
        ),
        part_at(
            2,
            "Right",
            board,
            inches_64(long),
            along_x,
            Point3::new(
                inches_64(long),
                kerf_core::Length::ZERO,
                kerf_core::Length::ZERO,
            ),
        ),
    ];
    joined(&FingerSplice, vec![board.clone()], parts, settings).unwrap()
}

/// A finger is at least 1/16 in wide (Kerf's own figure), so a board W
/// wide takes at most W / (1/16 in) fingers, rounded down, and the count
/// worked out is held to that.
///
/// - A veneer 1/32 in thick and 48 in wide: Kumiki's count is 48 / (1/32)
///   = 1,536 fingers; held to 48 x 16 = 768, each exactly 1/16 in wide
///   (1,587,500 nm), and the fingers twice that, 1/8 in long.
/// - A metric veneer 0.5 mm thick and 1220 mm wide: 1220 / 0.5 = 2,440;
///   held to 1,220,000,000 / 1,587,500 = 768.5..., 768, each
///   1,220,000,000 / 768 = 1,588,541.67 nm, so 1,588,541 nm with 512 nm
///   over (768 x 1,588,541 = 1,219,999,488), and the fingers twice
///   1,588,541 nm, 3,177,082 nm, 8.004 sixty-fourths, to the nearest 1/16
///   in 2/16 in.
#[test]
fn a_thin_wide_board_gets_no_finger_narrower_than_a_sixteenth() {
    let veneer = stock("veneer", inches_64(3072), inches_64(2));
    let metric = stock(
        "metric",
        kerf_core::Length::from_nm(1_220_000_000),
        kerf_core::Length::from_nm(500_000),
    );
    for board in [veneer, metric] {
        let document = boards(&board, 768, Vec::new());
        let derived = derive(&document, &Registry::builtin());
        let joint = &derived.joints[&document.joints()[0].id];
        assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
        let values = joint.values.as_ref().unwrap();
        assert_eq!(values.count("fingers"), Some(768), "{}", board.id);
        assert_eq!(values.length("length"), Some(inches_64(8)), "{}", board.id);
        assert!(
            joint
                .findings
                .iter()
                .all(|finding| finding.level == Level::Note),
            "{:?}",
            joint.findings
        );
    }
}

/// A 1x4 is 3 1/2 in wide, 56 sixteenths: 56 fingers fit, each 1/16 in,
/// and 57 do not. 4096, the most of anything a joint takes, on a 1x6, 5
/// 1/2 in, 88 sixteenths, is refused in the same words; a million is kept
/// out before the kind sees it, and no finger is cut.
#[test]
fn a_finger_narrower_than_a_sixteenth_is_refused() {
    let said = |document: &Document| {
        let derived = derive(document, &Registry::builtin());
        let joint = &derived.joints[&document.joints()[0].id];
        match &joint.state {
            JointState::DoesNotFit(says) => Some(says.show(document)),
            JointState::Fits => None,
        }
    };
    let set = |count: u32| {
        vec![kerf_core::Setting::new(
            "fingers",
            kerf_core::Value::Count(count),
        )]
    };
    let one_by_four = stock("board", inches_64(224), inches_64(48));
    assert_eq!(said(&boards(&one_by_four, 768, set(56))), None);
    assert_eq!(
        said(&boards(&one_by_four, 768, set(57))).as_deref(),
        Some(
            "57 fingers cannot be laid across 3 1/2\": each would be narrower than 1/16\", too \
             thin to cut. Use at most 56."
        )
    );
    let one_by_six = stock("board", inches_64(352), inches_64(48));
    assert_eq!(
        said(&boards(&one_by_six, 768, set(4096))).as_deref(),
        Some(
            "4096 fingers cannot be laid across 5 1/2\": each would be narrower than 1/16\", \
             too thin to cut. Use at most 88."
        )
    );
    assert_eq!(
        said(&boards(&one_by_six, 768, set(1_000_000))).as_deref(),
        Some(
            "The setting \"Fingers\" is 1000000, more than the 4096 of anything Kerf takes in \
             one joint. Set it within that."
        )
    );
}
