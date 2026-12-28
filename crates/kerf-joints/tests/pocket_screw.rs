// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The pocket screw, worked by hand.
//!
//! The screw's line runs at a run of 1,000,000 and a rise of 267,949 (15
//! degrees) from the middle of the first part's thickness T on the face
//! that meets, back into the part and towards the face with the pockets.
//! Along the line, s from that point and w across it:
//!
//! - the way through is a band P = 1/8 in wide (and P along the joint)
//!   from past the face to s = b, half the screw;
//! - the pocket is a band W = 3/8 in wide (and W along the joint) from
//!   s = b on out past the pocket's face.
//!
//! A point of the pocket is in the part while s sin + w cos <= T/2, sin
//! and cos of the slant. Where that holds at s = b all across the band,
//! the pocket's section in the part is, w from -W/2 to W/2, the integral
//! of (T/2 - w cos) / sin - b, which is W (T / (2 sin) - b): the w term
//! is odd in w and adds nothing. The way through runs from the face that
//! meets, which crosses it on a slant, again odd in w, to b: its section
//! in the part is P b. Times their widths along the joint, each pocket
//! takes
//!
//! W^2 (T / (2 sin) - b) + P^2 b,
//!
//! sin = 267,949 / sqrt(1,000,000^2 + 267,949^2).
//!
//! The corners of the bands are moved to the nanometre grid, under half a
//! nanometre each; a move of half a nanometre of a face under 10 mm by
//! 60 mm changes a volume by under 3e-4 mm3. The figures here are held to
//! 1e-3 mm3 a pocket; the contract's own checks are exact.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, Length, PartId};
use kerf_geom::{Solid, Volume, measure, part_blank};
use kerf_joints::{
    Derived, JointKind, JointState, Level, PocketScrew, Registry, Size, Source, derive,
};

const ONE: PartId = PartId::new(1);
const OTHER: PartId = PartId::new(2);

fn case(name: &str) -> Document {
    PocketScrew
        .cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("no case {name}"))
        .document
}

fn removed(derived: &Derived, part: PartId) -> Volume {
    let blank: Solid = part_blank(derived.parts[&part].blank).unwrap().into();
    measure(&blank)
        .unwrap()
        .volume
        .less(measure(&derived.parts[&part].solid).unwrap().volume)
}

/// The first part's blank, in its own frame.
fn blank_bounds(derived: &Derived) -> kerf_geom::Extent {
    let blank: Solid = part_blank(derived.parts[&ONE].blank).unwrap().into();
    blank.bounds().unwrap()
}

/// The section of one pocket and its way through, as in this file's
/// notes, for material `thick` and a screw `screw` long, in sixty-fourths,
/// in whole nanometres: T hyp / (2 rise), with hyp a million times over
/// to the whole below, is under a nanometre short, and the volume under
/// W^2 x 1 nm = 1e-4 mm3.
fn by_hand(thick: i64, screw: i64) -> Volume {
    let sixty_fourth = i128::from(Length::SIXTY_FOURTH_INCH.nm());
    let (run, rise) = (1_000_000_i128, 267_949_i128);
    let hyp = ((run * run + rise * rise) * 1_000_000_000_000).isqrt();
    let t = i128::from(thick) * sixty_fourth;
    let b = i128::from(screw) * sixty_fourth / 2;
    let (w, p) = (24 * sixty_fourth, 8 * sixty_fourth);
    let along = t * hyp / (2 * rise * 1_000_000);
    Volume::from_nm3(w * w * (along - b) + p * p * b)
}

/// A face-frame rail 2 1/2 in wide and 3/4 in thick into a stile of the
/// same thickness, both of a hardwood. Kreg's chart gives a 1 1/4 in
/// screw for 3/4 in material, and a joint up to 3 in long takes one. The
/// wood is hard, so fine thread, and Kreg's indoor chart has a fine-thread
/// screw 1 1/4 in long with a Maxi-Loc head. The faces are flush both
/// sides, so the stile runs past neither of the rail's faces: the pocket
/// is in the back face.
///
/// At s = b = 5/8 in the pocket's corners are b sin +- W/2 cos from the
/// middle, 4.109 +- 4.600 mm, inside the 9.525 mm to either face. The
/// pocket takes 9.525^2 x (19.05 / (2 x 0.258819) - 15.875) + 3.175^2 x
/// 15.875 = 90.7256 x 20.9268 + 160.030 = 2,058.63 mm3, and the stile
/// nothing.
#[test]
fn one_fine_thread_screw_holds_a_face_frame_rail() {
    let document = case("a face-frame rail into a stile, defaults");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    assert_eq!(
        said(&document),
        vec![(
            Level::Note,
            "Kreg's manual lists basswood and poplar with the woods for coarse-thread screws: \
             if Post is one of those, set the thread to coarse."
                .to_owned()
        )]
    );
    let values = worked.values.as_ref().unwrap();
    assert_eq!(values.choice("thread"), Some("fine"));
    assert_eq!(values.choice("pocket-face"), Some("back"));
    assert_eq!(values.length("screw-length").unwrap().nm(), 31_750_000);
    assert_eq!(values.count("count"), Some(1));
    assert!(!values.get("margin").unwrap().applies);

    let figure = by_hand(48, 80);
    assert!((figure.mm3() - 2_058.63).abs() < 0.01, "{figure}");
    let found = removed(&derived, ONE);
    assert!(
        (found.mm3() - figure.mm3()).abs() <= 1e-3,
        "{found} mm3, by hand {figure}"
    );
    assert!(removed(&derived, OTHER).mm3().abs() <= 1e-6);

    let result = worked.result.as_ref().unwrap();
    assert_eq!(result.accessories.len(), 1);
    let screw = &result.accessories[0];
    assert_eq!(screw.label, "pocket screw, #7 fine thread, Maxi-Loc head");
    assert_eq!(screw.source, Source::Bought);
    assert_eq!(
        screw.size,
        Size::Long {
            length: kerf_core::Length::from_nm(31_750_000)
        }
    );
    assert!(screw.solid.is_none());
    assert!(screw.locks);
    assert_eq!(screw.travel.nm(), 31_750_000);
    // The pocket is in the back face, the rail's own -Y: the void reaches
    // its low side and not its high one.
    let void = result.voids[0].solid.bounds().unwrap();
    let blank = blank_bounds(&derived);
    assert_eq!(void.min.y, blank.min.y);
    assert!(void.max.y < blank.max.y);
}

/// Two pine boards 5 1/2 in wide and 3/4 in thick, edge to edge over 20
/// in. Past 5 in, Kreg puts one 1 in from each end and the rest no more
/// than 8 in apart: the 18 in between needs 18 / 8 = 2.25, so three gaps,
/// four pockets 6 in apart at 1, 7, 13 and 19 in. Pine is a softwood:
/// coarse thread, #8, which the chart has 1 1/4 in long.
#[test]
fn four_coarse_thread_screws_join_two_pine_boards() {
    let document = case("two pine boards edge to edge");
    let derived = derive(&document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    assert!(worked.findings.is_empty(), "{:?}", worked.findings);
    let result = worked.result.as_ref().unwrap();
    assert_eq!(result.accessories.len(), 4);
    for screw in &result.accessories {
        assert_eq!(screw.label, "pocket screw, #8 coarse thread, Maxi-Loc head");
    }
    let from = blank_bounds(&derived).min.z.nm();
    let mut centres: Vec<i64> = result
        .voids
        .iter()
        .map(|void| {
            let bounds = void.solid.bounds().unwrap();
            (bounds.min.z.nm() + bounds.max.z.nm()) / 2 - from
        })
        .collect();
    centres.sort_unstable();
    assert_eq!(
        centres,
        vec![25_400_000, 177_800_000, 330_200_000, 482_600_000]
    );
    let found = removed(&derived, ONE);
    let figure = Volume::from_mm3(4.0 * by_hand(48, 80).mm3());
    assert!(
        (found.mm3() - figure.mm3()).abs() <= 4e-3,
        "{found} mm3, by hand {figure}"
    );
}

/// What the joint says, level and words, in the project's units.
fn said(document: &Document) -> Vec<(Level, String)> {
    let derived = derive(document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    assert_eq!(worked.state, JointState::Fits);
    worked
        .findings
        .iter()
        .map(|finding| (finding.level, finding.says.show(document)))
        .collect()
}

/// The first accessory's label and size.
fn screw_of(document: &Document) -> (&'static str, Size) {
    let derived = derive(document, &Registry::builtin());
    let worked = derived.joints.values().next().unwrap();
    let screw = &worked.result.as_ref().unwrap().accessories[0];
    (screw.label, screw.size)
}

/// A rail 1 1/2 in thick into a post: the chart's last line, a 2 1/2 in
/// screw. Kreg's indoor chart has no fine-thread screw that long, so Kerf
/// counts coarse ones and says so.
#[test]
fn a_heavy_rail_takes_coarse_screws_and_says_why() {
    let document = case("a heavy rail into a post");
    let found = said(&document);
    assert!(
        found.contains(&(
            Level::Note,
            "Kreg's chart has no fine-thread pocket screw 2 1/2\" long, so Kerf counts \
             coarse-thread ones."
                .to_owned()
        )),
        "{found:?}"
    );
    assert_eq!(
        screw_of(&document).0,
        "pocket screw, #8 coarse thread, Maxi-Loc head"
    );
}

/// A box corner of 1/2 in boards: the side, met on its face, is 1/2 in
/// thick, under 5/8 in, so the K5 manual's 3/4 in screw, which the chart
/// has in fine thread with a pan head. Its point stands half its length,
/// 3/8 in, on from the exit, 3/8 x cos 15 = 0.3622 in into the side: 0.5 -
/// 0.3622 = 0.1378 in is left, over the 1/8 in Kerf leaves. Across, it
/// stands 3/8 x sin 15 = 0.0971 in from the middle of the front's 1/2 in
/// towards its outside face, which the side is flush with: 0.25 - 0.0971 =
/// 0.1529 in. Nothing is said but the note on the thread.
///
/// The guide's 1 in screw, set by hand: 1/2 x cos 15 = 0.4830 in into the
/// side, 0.0170 in left, about 1/64 in: warned about.
#[test]
fn half_inch_boards_take_a_three_quarter_inch_pan_head_screw() {
    let document = case("a box corner of 1/2 in boards");
    assert_eq!(
        screw_of(&document),
        (
            "pocket screw, fine thread, pan head",
            Size::Long {
                length: kerf_core::Length::from_nm(19_050_000)
            }
        )
    );
    assert!(
        said(&document)
            .iter()
            .all(|(level, _)| *level == Level::Note)
    );
    let long = said(&case("a box corner of 1/2 in boards, 1 in screws"));
    assert!(
        long.contains(&(
            Level::Warning,
            "Screws 1\" long leave only ~1/64\" of Side past their points, less than the 1/8\" \
             Kerf leaves: choose shorter ones."
                .to_owned()
        )),
        "{long:?}"
    );
}

/// The same corner in plywood: a panel takes coarse thread, which the
/// chart has not 3/4 in long, so fine; and the pockets are on the inside
/// of the corner, which Kreg advises against in low-cost plywood.
#[test]
fn pockets_inside_a_plywood_corner_have_a_note() {
    let document = case("a box corner of 1/2 in plywood");
    assert_eq!(
        said(&document),
        vec![
            (
                Level::Note,
                "Kreg's chart has no coarse-thread pocket screw 3/4\" long, so Kerf counts \
                 fine-thread ones."
                    .to_owned()
            ),
            (
                Level::Note,
                "The pockets are on the inside of the corner. Kreg: \"If you’re building with \
                 low-cost plywood, though, you’ll probably want to have the pocket holes on the \
                 outside facing in.\" From the inside the screw's tip may break away soft plies \
                 and push them out the edge of Side."
                    .to_owned()
            ),
        ]
    );
}

/// The thread is a setting: set to coarse in a hardwood face frame, the
/// label follows it, and the note on basswood and poplar goes.
#[test]
fn the_thread_set_by_hand_names_the_screw() {
    let document = case("a face-frame rail into a stile, coarse thread");
    assert_eq!(
        screw_of(&document).0,
        "pocket screw, #8 coarse thread, Maxi-Loc head"
    );
    assert_eq!(said(&document), Vec::new());
}

/// A batten on edge across a solid top 10 in wide: warned.
#[test]
fn a_batten_across_a_solid_top_is_warned_about() {
    let found = said(&case("a batten across a top"));
    assert!(
        found.iter().any(|(level, words)| *level == Level::Warning
            && words.starts_with(
                "Top is solid wood, which swells and shrinks across its grain, and this joint \
                 holds Batten across that grain for 10\""
            )),
        "{found:?}"
    );
}
