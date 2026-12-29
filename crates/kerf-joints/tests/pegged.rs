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
             both ends flush once it is home. Kerf draws it flush and does not draw the point."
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
