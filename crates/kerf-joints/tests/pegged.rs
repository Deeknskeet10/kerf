// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The pegged tenon, the mortise and tenon's entry, worked by hand.
//!
//! A rail 3 1/2 by 1 1/2 in and 10 in long, on edge with its bottom end
//! against the right face of a post 3 1/2 in square and 20 in tall, the
//! rail's upper edge 16 in up: the post's right face is at x = 1 3/4 in,
//! and the rail runs from 12 1/2 to 16 in up.
//!
//! The tenon is worked out as for any mortise and tenon: a third of 1 1/2
//! in thick, 1/2 in; half of 3 1/2 in wide, 1 3/4 in; five times its
//! thickness long, 2 1/2 in, less than three quarters of the post's 3 1/2
//! in (2 5/8 in); set back (3 1/2 - 1 3/4) / 2 = 7/8 in from the rail's
//! upper edge, which is nearer the post's top: from 13 3/8 to 15 1/8 in up.
//!
//! Two pegs, each half the tenon's thickness across, 1/4 in; their centres
//! the larger of 3/8 in and one and a half diameters (3/8 in) in from the
//! shoulder, at x = 1 3/4 - 3/8 = 1 3/8 in; each in the middle of its half
//! of the tenon's width, 7/16 in and 1 5/16 in up from its lower edge:
//! 13 13/16 and 14 11/16 in up. Each runs through the post from face to
//! face, 3 1/2 in long, and the tenon is left 2 1/2 - 3/8 = 2 1/8 in past
//! it, more than the two and a half diameters Nichols asks. Each peg is
//! listed to cut 1 in longer than the post is thick, 3 1/2 + 1 = 4 1/2 in,
//! to be pointed and trimmed flush (a trimmed accessory, ADR 0020).
//!
//! A peg is a round (ADR 0022) of radius 1/8 in, whose area A is
//! `round_area`'s, a little under pi / 64 in2. The rail grows 2 1/2 in,
//! 2 1/2 x 3 1/2 x 1 1/2 = 13.125 in3, and keeps the tenon, 2 1/2 x 1 3/4 x
//! 1/2 = 2.1875 in3, less two holes each A x 1/2 in: it loses A in3 more
//! than 10.9375 in3. The post loses the mortise, 2.1875 in3, and the holes through
//! its walls on either side of the tenon, two each A x (3 1/2 - 1/2) in:
//! 2.1875 in3 + 6 A. Each peg is A x 3 1/2 in.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, Length, PartId, Value};
use kerf_geom::{Solid, Stance, Volume, measure, part_blank, round_area};
use kerf_joints::made_up::inches_64;
use kerf_joints::{
    Derived, JointKind, JointState, Level, MortiseAndTenon, Registry, Size, Source, derive,
};

const RAIL: PartId = PartId::new(1);
const POST: PartId = PartId::new(2);

fn case(name: &str) -> Document {
    MortiseAndTenon
        .cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("no case \"{name}\""))
        .document
}

fn removed(derived: &Derived, part: PartId) -> Volume {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    measure(&blank)
        .unwrap()
        .volume
        .less(measure(&shaped.solid).unwrap().volume)
}

type CubicInches = f64; // not a length: a volume
type SquareInches = f64; // not a length: an area

fn in3(cubic_inches: CubicInches) -> Volume {
    Volume::from_mm3(cubic_inches * 16_387.064)
}

/// The round's area for a radius of 1/8 in, in square inches.
fn peg_area() -> SquareInches {
    #[expect(clippy::cast_precision_loss, reason = "a small exact area")]
    let nm2 = round_area(inches_64(8)) as f64; // not a length: an area
    nm2 / (25_400_000.0_f64 * 25_400_000.0) // not a length: an area
}

const PEGGED: &str = "a pegged tenon, two pegs, rail into a post";

#[test]
fn two_pegs_go_through_the_post_and_the_tenon_where_the_hand_puts_them() {
    let document = case(PEGGED);
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.count("pegs"), Some(2));
    assert_eq!(values.length("peg-diameter"), Some(inches_64(16)));
    assert_eq!(values.length("peg-from-shoulder"), Some(inches_64(24)));
    assert_eq!(values.length("drawbore"), Some(inches_64(4)));
    assert_eq!(values.length("thickness"), Some(inches_64(32)));
    assert_eq!(values.length("length"), Some(inches_64(160)));

    let a = peg_area();
    assert!(removed(&derived, RAIL).equals(in3(10.9375 + a)));
    assert!(removed(&derived, POST).equals(in3(2.1875 + 6.0 * a)));

    let result = joint.result.as_ref().unwrap();
    assert_eq!(result.accessories.len(), 2);
    let post = Stance::of(&document.part(POST).unwrap().placement).unwrap();
    let mut heights = Vec::new();
    for peg in &result.accessories {
        assert_eq!(peg.label, "peg");
        assert_eq!(peg.source, Source::Made);
        assert!(peg.locks);
        assert_eq!(peg.within, 1);
        assert_eq!(
            peg.size,
            Size::Round {
                diameter: inches_64(16),
                length: inches_64(288)
            }
        );
        assert!(peg.trimmed);
        let solid = peg.solid.as_ref().unwrap();
        assert!(measure(solid).unwrap().volume.equals(in3(a * 3.5)));
        // In the world: 1 3/8 in out, through the post from y = -1 3/4 to
        // 1 3/4 in, about its height.
        let bounds = post.solid(solid).unwrap().bounds().unwrap();
        assert_eq!(bounds.min.x, inches_64(88 - 8));
        assert_eq!(bounds.max.x, inches_64(88 + 8));
        assert_eq!(bounds.min.y, inches_64(-112));
        assert_eq!(bounds.max.y, inches_64(112));
        heights.push(Length::from_nm((bounds.min.z.nm() + bounds.max.z.nm()) / 2));
    }
    heights.sort();
    assert_eq!(heights, vec![inches_64(884), inches_64(940)]);

    // The drawbore is a step in the notes, not a shape.
    let notes: Vec<_> = joint
        .findings
        .iter()
        .filter(|finding| finding.level == Level::Note)
        .map(|finding| finding.says.show(&document))
        .collect();
    assert_eq!(
        notes,
        vec![
            "Drawbore the pegs: bore the hole through the tenon 1/16\" nearer the shoulder than \
             the holes through Post, so that driving each peg draws the shoulder tight."
                .to_owned(),
            "Cut each peg 1\" longer than Post is thick, point one end to drive it, and saw \
             both ends flush once it is home. Kerf draws it flush and does not draw the point. \
             Make the pegs of a hard wood, even in a softwood frame: the Timber Frame \
             Engineering Council tables pegs of maple, birch, ash, oak and locust in frames of \
             pine and fir as well as oak, and the Hokkaido tests used oak pins."
                .to_owned()
        ]
    );
    assert!(
        joint
            .findings
            .iter()
            .all(|finding| finding.level == Level::Note)
    );
}

/// No pegs is the default, and a joint that sets none, or sets none and no
/// drawbore, is cut as it always was: the same result to the nanometre as
/// the case with nothing set.
#[test]
fn a_tenon_with_no_pegs_is_cut_as_before() {
    let plain = case("rail into a post, defaults");
    let mut contents = plain.contents().clone();
    contents.joints[0].settings = vec![
        kerf_core::Setting::new("pegs", Value::Count(0)),
        kerf_core::Setting::new("drawbore", Value::Length(inches_64(8))),
    ];
    let set = Document::new(contents).unwrap();
    let registry = Registry::builtin();
    let (one, other) = (derive(&plain, &registry), derive(&set, &registry));
    let id = plain.joints()[0].id;
    assert_eq!(one.joints[&id].result, other.joints[&id].result);
    assert_eq!(one.parts, other.parts);
    assert!(
        one.joints[&id]
            .result
            .as_ref()
            .unwrap()
            .accessories
            .is_empty()
    );
    assert_eq!(
        one.joints[&id].values.as_ref().unwrap().count("pegs"),
        Some(0)
    );
    assert!(one.joints[&id].findings.is_empty());
}

#[test]
fn the_pegged_tenon_is_an_entry_with_two_pegs() {
    let entry = MortiseAndTenon
        .variants()
        .into_iter()
        .find(|entry| entry.name == "Pegged tenon")
        .unwrap();
    assert_eq!(
        entry.settings,
        vec![kerf_core::Setting::new("pegs", Value::Count(2))]
    );
    assert_eq!(MortiseAndTenon.cases()[entry.case].name, PEGGED);
    assert_eq!(MortiseAndTenon.rules(), 1);
}

/// Every warning a case gives, with `settings` added, in its own words.
fn warnings_with(name: &str, settings: &[(&str, Value)]) -> Vec<String> {
    let mut contents = case(name).contents().clone();
    for (key, value) in settings {
        contents.joints[0]
            .settings
            .retain(|setting| setting.key != *key);
        contents.joints[0]
            .settings
            .push(kerf_core::Setting::new(*key, value.clone()));
    }
    let document = Document::new(contents).unwrap();
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    joint
        .findings
        .iter()
        .filter(|finding| finding.level == kerf_joints::Level::Warning)
        .map(|finding| finding.says.show(&document))
        .collect()
}

const HEAVY: &str = "a through tenon with four pegs, in a heavy timber";

/// The heavy timber: a beam 9 29/64 by 7 11/64 in into a timber 9 41/64 in
/// square. Its tenon is a third of 7 11/64 in, 2.390625 in, down to 2 3/8
/// in thick, and half of 9 29/64 in, 4.7265625 in, down to 4 11/16 in wide;
/// its pegs half of 2 3/8 in, held to 1 in. Four pegs, each in the middle
/// of its quarter of the width, are 4 11/16 / 8 = 0.5859375 in from the
/// edges, 37/64 in rounded down; Nichols's 1 in peg wants about 2.6
/// diameters, 2.6 in. One peg in the middle is 4 11/16 / 2 = 2.34375 in
/// from either edge, still short, so the warning does not offer it.
#[test]
fn pegs_too_near_the_tenons_edges_are_warned_about() {
    let said = warnings_with(HEAVY, &[]);
    assert!(
        said.iter().any(|words| words
            == "The pegs' centres are only 37/64\" from the tenon's edges, less than 2.6 times \
                their diameter. In tests of oak pegs in tenons, a 3/4\" peg needed about 3 \
                diameters to the edge, and a 1\" peg about 2.6, to develop its full strength: \
                use fewer or thinner pegs, or make the tenon wider."),
        "{said:?}"
    );
}

/// Two 3/4 in pegs set by hand in the same tenon: 4 11/16 / 4 = 1 11/64 in
/// from the edges, under Nichols's 3 diameters, 2 1/4 in; one peg in the
/// middle, 2.34375 in from either edge, keeps them, so the warning says to
/// use one.
#[test]
fn two_pegs_that_one_would_better_are_told_to_be_one() {
    let said = warnings_with(
        HEAVY,
        &[
            ("pegs", Value::Count(2)),
            ("peg-diameter", Value::Length(inches_64(48))),
        ],
    );
    assert!(
        said.iter().any(|words| words
            == "The pegs' centres are only 1 11/64\" from the tenon's edges, less than 3 times \
                their diameter. In tests of oak pegs in tenons, a 3/4\" peg needed about 3 \
                diameters to the edge, and a 1\" peg about 2.6, to develop its full strength: \
                use one peg, in the middle of the tenon."),
        "{said:?}"
    );
    // The same pegs as one: 2.34375 in from the edges, no word.
    let said = warnings_with(
        HEAVY,
        &[
            ("pegs", Value::Count(1)),
            ("peg-diameter", Value::Length(inches_64(48))),
        ],
    );
    assert!(
        said.iter().all(|words| !words.contains("edges")),
        "{said:?}"
    );
}

/// The picture's 1/4 in pegs are thinner than any Nichols tested: no word
/// on their edges, though they are 7/16 in from them, under 3 diameters.
#[test]
fn pegs_thinner_than_any_tested_are_not_held_to_the_tests() {
    assert_eq!(warnings_with(PEGGED, &[]), Vec::<String>::new());
}

/// One 1 in peg through the heavy timber's through tenon, 9 41/64 in long,
/// set 6 57/64 in from the shoulder: 2 3/4 in of tenon past it, more than
/// two and a half diameters but less than the 2.8 Nichols gives a 1 in peg.
#[test]
fn a_one_inch_peg_wants_2_8_diameters_past_it() {
    let said = warnings_with(
        HEAVY,
        &[
            ("pegs", Value::Count(1)),
            ("peg-from-shoulder", Value::Length(inches_64(441))),
        ],
    );
    assert!(
        said.iter().any(|words| words
            == "Only 2 3/4\" of the tenon is left past the pegs' centres, less than 2.8 times \
                their diameter. In tests of oak pegs in tenons, a 3/4\" peg needed about two and \
                a half diameters there, and a 1\" peg about 2.8, to develop its full strength \
                before the end of the tenon split out: set the pegs nearer the shoulder, or make \
                the tenon longer."),
        "{said:?}"
    );
}

/// The picture's tenon cut 1 in long and drawbored, as it is by default:
/// shorter than Schwarz's 1 1/4 in. Its pegs, 3/8 in in, leave 5/8 in past
/// them, two and a half of their 1/4 in diameters exactly: no word on that.
/// The tenon is also warned about for being under five times its
/// thickness, as any tenon is.
#[test]
fn a_short_drawbored_tenon_is_warned_about() {
    assert_eq!(
        warnings_with(PEGGED, &[("length", Value::Length(inches_64(64)))]),
        vec![
            "The tenon goes 1\" into Post, less than five times its thickness: a tenon up to 2 \
             1/2\" fits here and holds better."
                .to_owned(),
            "The tenon is only 1\" long to drawbore. Schwarz: \"if your tenon is any shorter \
             than 1-1/4″, then you risk blowing out the grain in the tenon, ruining your \
             mechanical fit.\" Make the tenon longer, or set the drawbore to nothing and glue \
             the joint."
                .to_owned()
        ]
    );
}
