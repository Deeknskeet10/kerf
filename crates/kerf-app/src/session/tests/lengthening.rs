// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A length typed in the Properties panel keeps the part's lowest corner
//! where it is, whichever way the part's own length runs.
//!
//! A part's place is its bottom end, and its own Z runs from there along
//! its length. A part turned over, or mirrored (ADR 0017), has its own Z
//! pointing down a world axis: kept at its bottom end it would grow down
//! through the floor. The panel shows the lowest corner, and that is what
//! a typed length keeps.

use kerf_core::{Angle, Axis, JointId};
use kerf_joints::JointState;

use super::*;
use crate::test_kinds::{session_on, unjoined_case};

fn quarter() -> Angle {
    Angle::from_degrees(90)
}

/// The axis a part's length runs along, by its box: the longest side.
fn length_axis(found: &Extent) -> Axis {
    Axis::ALL
        .into_iter()
        .max_by_key(|axis| {
            found
                .max
                .along(*axis)
                .checked_sub(found.min.along(*axis))
                .expect("a box of a part fits")
                .nm()
        })
        .expect("three axes")
}

/// A 2x4 made 24 in long, then turned by `turns` (each a number of quarter
/// turns about an axis, about its middle).
fn turned_stud(test: &str, turns: &[(Axis, i32)]) -> (TestFolder, Session, PartId) {
    let folder = TestFolder::new(test);
    let mut session = session_in(&folder);
    let part = add(&mut session, "2x4");
    session
        .set_length(part, Length::from_nm(24 * INCH))
        .expect("a 24 in stud");
    for (axis, quarters) in turns {
        session
            .turn_selected(*axis, quarter().times(*quarters))
            .expect("the part turns");
    }
    (folder, session, part)
}

/// A way a part can lie: its name, the turns that lay it so, and the axis its
/// length then runs along.
type Way = (&'static str, &'static [(Axis, i32)], Axis);

/// An upright part and the same part turned over, each typed from 24 in to
/// 30 in, and a part lying along +X and its copy turned to lie along -X.
///
/// By hand: each box starts at its lowest corner `c` and is 24 in along
/// its length axis `a`. Typed to 30 in, it still starts at `c` and ends at
/// `c + 30 in` along `a`, 6 in past where it ended; across the other two
/// axes nothing changes. One undo puts length and place back.
#[test]
fn a_typed_length_keeps_the_lowest_corner_however_the_part_lies() {
    let ways: [Way; 4] = [
        ("lying along +X", &[], Axis::X),
        ("lying along -X", &[(Axis::Z, 2)], Axis::X),
        ("upright", &[(Axis::Y, -1)], Axis::Z),
        (
            "upright, turned over",
            &[(Axis::Y, -1), (Axis::X, 2)],
            Axis::Z,
        ),
    ];
    for (way, turns, along) in ways {
        let (_folder, mut session, part) = turned_stud("session-typed-length", turns);
        let began = box_of(&session, part);
        assert_eq!(length_axis(&began), along, "{way}");
        assert_eq!(
            began.max.along(along).nm() - began.min.along(along).nm(),
            24 * INCH,
            "{way}"
        );
        let before = session.document().clone();

        session
            .set_length(part, Length::from_nm(30 * INCH))
            .expect("a longer part");
        let now = box_of(&session, part);
        assert_eq!(now.min, began.min, "{way}: the lowest corner stays");
        assert_eq!(
            now.max,
            began.max.with(
                along,
                Length::from_nm(began.min.along(along).nm() + 30 * INCH)
            ),
            "{way}: 6 in more at the far end, and nothing else"
        );
        assert_eq!(
            now.max.along(along).nm() - began.max.along(along).nm(),
            6 * INCH,
            "{way}"
        );
        assert_eq!(session.undo_label(), Some("Set length"), "{way}");
        session.undo().expect("undo");
        assert_eq!(session.document(), &before, "{way}: one step");
    }
}

/// A leg and its mirror image across Z (ADR 0017), each typed to the same
/// new length, end with the same heights: both stand on the floor. The
/// mirrored leg's own Z points down, so without the rule it would grow
/// down through the floor.
#[test]
fn a_mirrored_leg_and_its_original_grow_the_same_way() {
    for across in Axis::ALL {
        let (_folder, mut session, leg) = turned_stud("session-mirrored-length", &[(Axis::Y, -1)]);
        let copies = {
            session.mirror_selected(across).expect("the mirror image");
            session.selection().iter().copied().collect::<Vec<_>>()
        };
        let [copy] = copies.as_slice() else {
            panic!("one copy: {copies:?}");
        };
        for part in [leg, *copy] {
            session
                .set_length(part, Length::from_nm(30 * INCH))
                .expect("a longer leg");
        }
        let (original, mirrored) = (box_of(&session, leg), box_of(&session, *copy));
        if across == Axis::Z {
            // The image stands on the leg's top: 24 in up, and 30 in tall.
            assert_eq!(mirrored.min.z.nm(), 24 * INCH, "across {across:?}");
            assert_eq!(mirrored.max.z.nm(), 54 * INCH, "across {across:?}");
        } else {
            assert_eq!(
                (mirrored.min.z, mirrored.max.z),
                (original.min.z, original.max.z),
                "across {across:?}: the same heights"
            );
        }
        assert_eq!(original.min.z, Length::ZERO);
        assert_eq!(original.max.z.nm(), 30 * INCH);
    }
}

/// A part at a free angle keeps its bottom end, as before: moving it back
/// along its length would need a sine.
#[test]
fn a_part_at_a_free_angle_keeps_its_bottom_end_when_its_length_changes() {
    let (_folder, mut session, part) = turned_stud("session-length-at-an-angle", &[]);
    session
        .turn_selected(Axis::Z, Angle::from_degrees(30))
        .expect("the part turns");
    let held = session.document().part(part).expect("the part").clone();
    session
        .set_length(part, Length::from_nm(30 * INCH))
        .expect("a longer part");
    let now = session.document().part(part).expect("the part");
    assert_eq!(now.placement, held.placement);
}

/// A rail tenoned into a post at each end, the three turned over together
/// so that the rail's own length runs down -X. Typed a longer length, the
/// rail keeps its low end, so the joint at that end still fits, and only
/// its high end moves, 1 in further into the other post.
#[test]
fn a_rail_turned_over_and_lengthened_keeps_its_lower_joint() {
    let folder = TestFolder::new("session-rail-lengthened");
    let (mut session, [rail, post]) = session_on(
        &folder,
        &unjoined_case("mortise-and-tenon"),
        kerf_joints::Registry::builtin(),
    );
    session.select_only(rail);
    session.toggle(post);
    let first: JointId = session.join("mortise-and-tenon").expect("the first joint");
    let rail_box = box_of(&session, rail);
    let along = length_axis(&rail_box);
    let post_box = box_of(&session, post);
    // A second post at the rail's other end, as far past it as the first
    // is before it.
    let at_low_end = post_box.max.along(along) <= rail_box.min.along(along);
    session.select_only(post);
    session.duplicate_selected().expect("a second post");
    let other = *session.selection().first().expect("the copy");
    let to = if at_low_end {
        rail_box.max.along(along)
    } else {
        let width = post_box.max.along(along).nm() - post_box.min.along(along).nm();
        Length::from_nm(rail_box.min.along(along).nm() - width)
    };
    session
        .set_position(other, along, to)
        .expect("moved to the far end");
    for axis in Axis::ALL.into_iter().filter(|axis| *axis != along) {
        session
            .set_position(other, axis, post_box.min.along(axis))
            .expect("in line with the first post");
    }
    session.select_only(rail);
    session.toggle(other);
    let second = session.join("mortise-and-tenon").expect("the second joint");

    // Turned over together, about an axis square to the rail: the rail's
    // own length now runs the other way.
    let about = Axis::ALL
        .into_iter()
        .find(|axis| *axis != along && *axis != Axis::Z)
        .unwrap_or(Axis::Z);
    session.select_only(rail);
    session.toggle(post);
    session.toggle(other);
    session
        .turn_selected(about, quarter().times(2))
        .expect("turned over");
    for joint in [first, second] {
        assert_eq!(
            session.worked(joint).expect("worked").state,
            JointState::Fits
        );
    }
    let rail_box = box_of(&session, rail);
    let low_joint = [(first, post), (second, other)]
        .into_iter()
        .find(|(_, post)| box_of(&session, *post).max.along(along) <= rail_box.min.along(along))
        .map(|(joint, _)| joint)
        .expect("one post is at the rail's low end");

    let length = session.document().size_of(rail).expect("a size").length;
    session
        .set_length(rail, Length::from_nm(length.nm() + INCH))
        .expect("a longer rail");
    let now = box_of(&session, rail);
    assert_eq!(now.min, rail_box.min, "the low end stays");
    assert_eq!(
        now.max.along(along).nm(),
        rail_box.max.along(along).nm() + INCH,
        "the high end moves 1 in"
    );
    assert_eq!(
        session.worked(low_joint).expect("worked").state,
        JointState::Fits,
        "the joint at the low end still fits"
    );
}
