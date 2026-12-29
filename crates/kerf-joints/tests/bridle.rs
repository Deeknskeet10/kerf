// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The bridle, worked by hand.
//!
//! The kind's first case: a rail and a post of made-up 2 1/2 by 3/4 in
//! stock, the rail 6 in long, on edge, its bottom end against the post's
//! right edge, its upper edge level with the post's top, 6 in up: a
//! frame's corner. Their thicknesses run along the world's Y, both from
//! -3/8 to 3/8 in, so their faces are level. The tongue is a third of
//! 3/4 in, 1/4 in; the cheeks 1/4 in each.
//!
//! At a corner the fork is on the post, the part that runs past, by
//! default, as Andy Rae slots the stiles: the post is slotted at its end,
//! and the rail's end is cut to a tongue. Which part carries the fork, the
//! corner square where the two cross lies inside the post as drawn, and
//! the rail's end stops at the post's edge: so either way it is the rail
//! that grows into the square, by the post's width along the joint,
//! 2 1/2 in, and is cut longer, 6 + 2 1/2 = 8 1/2 in, and the post is cut
//! to its drawn 6 in.
//!
//! - Fork on the post: the rail's growth is 2 1/2 x 3/4 x 2 1/2 = 4.6875
//!   in3, of which it keeps the tongue, 1/4 x 2 1/2 x 2 1/2 = 1.5625 in3,
//!   and loses the two cheeks' wood, 3.125 in3. The post loses the slot,
//!   1.5625 in3, and keeps its two cheeks.
//! - Fork on the rail: the rail keeps the two cheeks, 1.5625 in3 each, and
//!   loses the slot between them, 1.5625 in3; the post loses the wood the
//!   cheeks stand in, 3.125 in3, and keeps the tongue.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, Face, PartId};
use kerf_geom::{Solid, Volume, measure, part_blank};
use kerf_joints::made_up::inches_64;
use kerf_joints::{Bridle, Derived, JointKind, JointState, Registry, Step, derive};

const RAIL: PartId = PartId::new(1);
const POST: PartId = PartId::new(2);

fn case(name: &str) -> Document {
    Bridle
        .cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("no case \"{name}\""))
        .document
}

fn worked(document: &Document) -> Derived {
    let derived = derive(document, &Registry::builtin());
    assert_eq!(
        derived.joints[&document.joints()[0].id].state,
        JointState::Fits
    );
    derived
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

fn in3(cubic_inches: CubicInches) -> Volume {
    Volume::from_mm3(cubic_inches * 16_387.064)
}

#[test]
fn a_corner_bridle_has_a_tongue_a_third_of_the_parts() {
    let document = case("a frame's corner");
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("tongue-thickness"), Some(inches_64(16)));
    assert_eq!(values.length("back-cheek"), Some(inches_64(16)));
    assert_eq!(values.choice("fork-on"), Some("second"));
    let rail = &derived.parts[&RAIL];
    assert_eq!(rail.growth, [(Face::Bottom, inches_64(160))]);
    assert_eq!(rail.blank.length, inches_64(544));
    assert!(removed(&derived, RAIL).equals(in3(3.125)));
    assert!(removed(&derived, POST).equals(in3(1.5625)));
    assert_eq!(derived.parts[&POST].blank.length, inches_64(384));
    assert!(derived.parts[&POST].growth.is_empty());
    let result = joint.result.as_ref().unwrap();
    assert_eq!(
        result.steps,
        [Step {
            moves: 0,
            along: Face::Top.outward(),
            travel: inches_64(160),
        }]
    );
}

/// The tee: the post 10 in tall and the rail's upper edge 6 1/4 in up, so
/// the rail is away from the post's ends and the post's tongue has a
/// shoulder each side. The volumes are the corner's.
#[test]
fn a_tee_bridle_cuts_the_same_wood_away_from_the_end() {
    let document = case("a tee, a rail into the middle of a post");
    let derived = worked(&document);
    assert!(removed(&derived, RAIL).equals(in3(1.5625)));
    assert!(removed(&derived, POST).equals(in3(3.125)));
    let names: Vec<&str> = Bridle.variants().iter().map(|entry| entry.name).collect();
    assert_eq!(names, ["Tee bridle"]);
}

/// A back cheek of 3/16 in leaves the front one 3/4 - 3/16 - 1/4 = 5/16
/// in; 3/16 in is less than a third of 3/4 in, a warning.
#[test]
fn a_thin_cheek_is_warned_about() {
    let document = case("the tongue set off centre");
    let derived = worked(&document);
    let said: Vec<String> = derived.joints[&document.joints()[0].id]
        .findings
        .iter()
        .map(|finding| finding.says.show(&document))
        .collect();
    assert_eq!(
        said,
        [
            "A cheek of Post is only 3/16\" thick, less than a third of the parts' 3/4\". A \
          cheek that thin splits off: make the tongue thinner, or centre it."
        ]
    );
}

/// Parts 5 in wide hold each other across the grain for 5 in, past 4 in,
/// if glued: the post along the rail's grain, the rail along the post's.
/// It is said once, for the joint, and says "if glued".
#[test]
fn wide_parts_are_warned_about_the_grain_once() {
    let document = case("wide parts, held across the grain past 4 in");
    let derived = worked(&document);
    let said: Vec<String> = derived.joints[&document.joints()[0].id]
        .findings
        .iter()
        .map(|finding| finding.says.show(&document))
        .collect();
    assert_eq!(
        said,
        [
            "Post is solid wood, which swells and shrinks across its grain. If the bridle is \
          glued, it holds Post to Rail across that grain for 5\": past 4\", the most \
          WOODWEB's furniture makers glue across the grain, the wood cracks or the joint \
          breaks as it moves. Make the parts narrower, or choose a mortise and tenon."
        ]
    );
}

/// The fork set on the rail at the corner: the volumes the other way
/// round, and the rail still the part cut longer, 8 1/2 in.
#[test]
fn the_fork_can_go_on_the_rail_at_a_corner() {
    let document = case("a frame's corner, the fork on the rail");
    let derived = worked(&document);
    let rail = &derived.parts[&RAIL];
    assert_eq!(rail.blank.length, inches_64(544));
    assert!(removed(&derived, RAIL).equals(in3(1.5625)));
    assert!(removed(&derived, POST).equals(in3(3.125)));
}

/// The fork's choices name the parts.
#[test]
fn the_fork_s_choices_name_the_parts() {
    let param = Bridle
        .params()
        .iter()
        .find(|param| param.key == "fork-on")
        .unwrap();
    let kerf_joints::ParamKind::Choice(choices) = param.kind else {
        panic!("a choice");
    };
    let named: Vec<String> = choices
        .iter()
        .map(|choice| kerf_joints::naming(choice.label, ["Rail", "Post"]).into_owned())
        .collect();
    assert_eq!(named, ["On Rail", "On Post"]);
}
