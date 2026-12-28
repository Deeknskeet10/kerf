// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Mirror, array and groups, in the session.
//!
//! The parts are the reference bench's (`samples/reference-bench.kerf`):
//! legs of 4x4, 3 1/2 in square and 35 1/4 in long, standing with the
//! middle of their bottom ends at (1 3/4, 1 3/4), (58 1/4, 1 3/4) and
//! (1 3/4, 22 1/4) in; a long apron of 2x4, 53 in, along X from x = 3 1/2
//! in; a short apron, 17 in, along Y from y = 3 1/2 in. Each apron is
//! tenoned into the legs at its two ends.

use std::collections::BTreeMap;

use kerf_core::{GroupId, JointId};
use kerf_io::shop::{Scope, cut_list};
use kerf_joints::{JointState, Level};

use super::*;

const LEG: PartId = PartId::new(1);
const SECOND_LEG: PartId = PartId::new(2);
const THIRD_LEG: PartId = PartId::new(3);
const LONG_APRON: PartId = PartId::new(5);
const SHORT_APRON: PartId = PartId::new(7);

/// A session on a copy of the reference bench.
fn bench(folder: &TestFolder) -> Session {
    let sample =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/reference-bench.kerf");
    let file = folder.path().join("reference-bench.kerf");
    fs::copy(&sample, &file).expect("the reference bench is copied");
    let copies = Autosave::in_folder(folder.path().join("copies"));
    let (session, not_opened) = crate::open_session(Some(&file), Some(copies)).expect("a session");
    assert_eq!(not_opened, None);
    session
}

/// Selects these parts and nothing else.
fn select(session: &mut Session, parts: &[PartId]) {
    session.clear_selection();
    for part in parts {
        session.toggle(*part);
    }
}

/// The three legs and the two aprons between them: four mortise and tenon
/// joints, every one between two of the five.
const CORNER: [PartId; 5] = [LEG, SECOND_LEG, THIRD_LEG, LONG_APRON, SHORT_APRON];

/// The joints between two of `parts`.
fn joints_among(session: &Session, parts: &[PartId]) -> Vec<JointId> {
    session
        .document()
        .joints()
        .iter()
        .filter(|joint| {
            joint
                .meeting
                .parts()
                .iter()
                .all(|part| parts.contains(part))
        })
        .map(|joint| joint.id)
        .collect()
}

/// Each cut list line as its size to cut, its stock and its wood, with how
/// many parts it holds.
fn cut_counts(session: &Session, parts: &[PartId]) -> BTreeMap<String, usize> {
    let list = cut_list(
        session.document(),
        session.derived(),
        &Scope::Parts(parts.to_vec()),
    );
    list.lines
        .iter()
        .map(|line| {
            (
                format!("{:?} {:?} {:?}", line.species, line.stock, line.to_cut),
                line.parts.len(),
            )
        })
        .collect()
}

/// A joint fits, with no warning.
fn fits_cleanly(session: &Session, joint: JointId) {
    let worked = session.worked(joint).expect("worked out");
    assert_eq!(worked.state, JointState::Fits, "{joint}");
    assert!(
        worked
            .findings
            .iter()
            .all(|finding| finding.level != Level::Warning),
        "{joint}: {:?}",
        worked.findings
    );
}

/// Mirrored on each axis, the three legs and two aprons get copies at the
/// mirror's side, the joints between them come along and fit with no
/// warning, the cut list holds each line twice over, and one undo takes it
/// all back.
///
/// By hand, across X: the corner reaches furthest along X at the second
/// leg's far face, 58 1/4 + 1 3/4 = 60 in, so the mirror stands at x = 60
/// in. The first leg runs from x = 0 to 3 1/2 in; its image runs from
/// 2 x 60 - 3 1/2 = 116 1/2 in to 2 x 60 - 0 = 120 in, with the same Y
/// (0 to 3 1/2 in) and Z (0 to 35 1/4 in).
#[test]
fn a_corner_of_legs_and_aprons_is_mirrored_on_each_axis() {
    for across in Axis::ALL {
        let folder = TestFolder::new("session-mirror-corner");
        let mut session = bench(&folder);
        let joints = joints_among(&session, &CORNER);
        assert_eq!(joints.len(), 4, "two aprons, tenoned at both ends");
        select(&mut session, &CORNER);
        let before = session.document().clone();
        let lines_before = cut_counts(&session, &CORNER);

        assert_eq!(session.mirror_selected(across).expect("mirrored"), 5);
        let copies: Vec<PartId> = session.selection().iter().copied().collect();
        assert_eq!(copies.len(), 5, "the copies are selected");
        assert_eq!(session.undo_label(), Some("Mirror 5 parts"));
        let copied_joints: Vec<JointId> = joints_among(&session, &copies);
        assert_eq!(copied_joints.len(), 4, "across {across:?}");
        for joint in joints.iter().chain(&copied_joints) {
            fits_cleanly(&session, *joint);
        }
        let mut all = CORNER.to_vec();
        all.extend(&copies);
        let lines_after = cut_counts(&session, &all);
        assert_eq!(
            lines_after,
            lines_before
                .iter()
                .map(|(line, count)| (line.clone(), 2 * count))
                .collect::<BTreeMap<_, _>>(),
            "across {across:?}: each line twice over"
        );

        if across == Axis::X {
            let leg_copy = copies[0];
            let image = box_of(&session, leg_copy);
            let inch = |sixteenths: i64| Length::from_nm(sixteenths * INCH / 16);
            assert_eq!(
                image.min,
                Point3::new(inch(116 * 16 + 8), Length::ZERO, Length::ZERO)
            );
            assert_eq!(
                image.max,
                Point3::new(inch(120 * 16), inch(3 * 16 + 8), inch(35 * 16 + 4))
            );
        }

        session.undo().expect("undo");
        assert_eq!(session.document(), &before, "across {across:?}: one step");
    }
}

/// One part is mirrored alone: "Mirror Leg". A part of a length that is an
/// odd number of nanometres is mirrored exactly: its image is its box
/// turned about the mirror, to the nanometre.
///
/// By hand: a 2x4 of 24 in and one nanometre lies along X from x = 0, so
/// it ends at 609 600 001 nm and the mirror stands there; its image runs
/// from 609 600 001 to 2 x 609 600 001 - 0 = 1 219 200 002 nm.
#[test]
fn one_part_and_an_odd_length_are_mirrored_exactly() {
    let folder = TestFolder::new("session-mirror-odd");
    let mut session = session_in(&folder);
    let part = add(&mut session, "2x4");
    session
        .set_length(part, Length::from_nm(24 * INCH + 1))
        .expect("an odd length");
    session
        .set_position(part, Axis::X, Length::ZERO)
        .expect("moved");
    session.rename_part(part, "Leg").expect("a name");
    let began = box_of(&session, part);
    assert_eq!(began.max.x.nm(), 609_600_001);
    session.mirror_selected(Axis::X).expect("mirrored");
    assert_eq!(session.undo_label(), Some("Mirror Leg"));
    let copy = *session.selection().first().expect("the copy");
    let image = box_of(&session, copy);
    assert_eq!(image.min.x.nm(), 609_600_001);
    assert_eq!(image.max.x.nm(), 1_219_200_002);
    assert_eq!((image.min.y, image.max.y), (began.min.y, began.max.y));
    assert_eq!((image.min.z, image.max.z), (began.min.z, began.max.z));
}

/// A mirror of a part in a locked layer is refused, in the model's words,
/// and changes nothing.
#[test]
fn a_locked_layer_refuses_a_mirror_an_array_and_a_group() {
    let folder = TestFolder::new("session-mirror-locked");
    let mut session = bench(&folder);
    select(&mut session, &[LEG, SECOND_LEG]);
    let layer = session.document().part(LEG).expect("the leg").layer;
    session.set_locked(layer, true).expect("locked");
    let before = session.document().clone();
    let name = session
        .document()
        .layer(layer)
        .expect("the layer")
        .name
        .clone();
    let is_the_lock = |refused: Result<usize, SessionError>| {
        matches!(
            refused,
            Err(SessionError::Model(ModelError::LayerLocked { layer: locked, name: ref said }))
                if locked == layer && *said == name
        )
    };
    assert!(is_the_lock(session.mirror_selected(Axis::X)));
    assert!(is_the_lock(session.array_selected(
        2,
        Length::from_nm(INCH),
        Axis::X
    )));
    assert!(is_the_lock(session.group_selected()));
    assert_eq!(session.document(), &before);
}

/// An array of 4 copies of the long apron 6 in apart along Z: the copies
/// stand 6, 12, 18 and 24 in above it, are selected with it, and are one
/// step, "Array of 4: Long apron". The count must be from 1 to 200 and the
/// distance more or less than nothing.
#[test]
fn an_array_makes_its_copies_where_hand_arithmetic_puts_them() {
    let folder = TestFolder::new("session-array");
    let mut session = bench(&folder);
    select(&mut session, &[LONG_APRON]);
    let began = box_of(&session, LONG_APRON);
    let before = session.document().clone();
    let made = session
        .array_selected(4, Length::from_nm(6 * INCH), Axis::Z)
        .expect("an array");
    assert_eq!(made, 4);
    assert_eq!(session.undo_label(), Some("Array of 4: Long apron"));
    let selected: Vec<PartId> = session.selection().iter().copied().collect();
    assert_eq!(selected.len(), 5, "the copies with the apron");
    assert!(selected.contains(&LONG_APRON));
    for (place, copy) in selected
        .iter()
        .filter(|part| **part != LONG_APRON)
        .enumerate()
    {
        let rise = Length::from_nm(6 * INCH * (place as i64 + 1));
        let image = box_of(&session, *copy);
        assert_eq!(
            image.min,
            began
                .min
                .with(Axis::Z, began.min.z.checked_add(rise).expect("fits"))
        );
        assert_eq!(
            image.max,
            began
                .max
                .with(Axis::Z, began.max.z.checked_add(rise).expect("fits"))
        );
    }
    session.undo().expect("undo");
    assert_eq!(session.document(), &before, "one step");

    // The limits, and the words of each refusal.
    for (count, step) in [(0, 6 * INCH), (201, 6 * INCH), (3, 0)] {
        let refused = session
            .array_selected(count, Length::from_nm(step), Axis::Z)
            .expect_err("refused");
        let words = refused.to_string();
        match count {
            0 | 201 => assert_eq!(
                words,
                format!("give from 1 to 200 copies; {count} is not in that range")
            ),
            _ => assert!(matches!(refused, SessionError::NoDistance), "{words}"),
        }
        assert_eq!(session.document(), &before);
    }
    // A minus distance runs the other way.
    session
        .array_selected(1, Length::from_nm(-6 * INCH), Axis::X)
        .expect("the other way");
    let copy = *session
        .selection()
        .iter()
        .find(|part| **part != LONG_APRON)
        .expect("the copy");
    assert_eq!(
        box_of(&session, copy).min.x.nm(),
        began.min.x.nm() - 6 * INCH
    );
}

/// The array of a joined pair carries its joints with every copy.
#[test]
fn an_array_copies_the_joints_with_each_copy() {
    let folder = TestFolder::new("session-array-joints");
    let mut session = bench(&folder);
    select(&mut session, &[LEG, SHORT_APRON]);
    let joints = joints_among(&session, &[LEG, SHORT_APRON]);
    assert_eq!(joints.len(), 1);
    session
        .array_selected(2, Length::from_nm(-10 * INCH), Axis::X)
        .expect("two copies, out to the left");
    let copies: Vec<PartId> = session
        .selection()
        .iter()
        .copied()
        .filter(|part| ![LEG, SHORT_APRON].contains(part))
        .collect();
    assert_eq!(copies.len(), 4);
    let copied = joints_among(&session, &copies);
    assert_eq!(copied.len(), 2, "one joint with each copy");
    for joint in copied {
        assert_eq!(
            session.worked(joint).expect("worked").state,
            JointState::Fits
        );
    }
}

/// Group, the click rule both ways, Shift-click, and Ungroup, each one step.
#[test]
fn a_click_selects_the_group_and_a_second_click_the_part() {
    let folder = TestFolder::new("session-groups");
    let mut session = bench(&folder);
    select(&mut session, &[LEG]);
    assert!(
        matches!(session.group_selected(), Err(SessionError::TooFewToGroup)),
        "one part is no group"
    );
    select(&mut session, &[LEG, LONG_APRON, SECOND_LEG]);
    assert_eq!(session.group_selected().expect("grouped"), 3);
    assert_eq!(session.undo_label(), Some("Group 3 parts"));
    let group = session.document().part(LEG).and_then(|part| part.group);
    assert!(group.is_some());
    assert_eq!(session.selected_group().map(|(_, count)| count), Some(3));

    session.clear_selection();
    session.click_part(LONG_APRON, false);
    let whole: Vec<PartId> = vec![LEG, SECOND_LEG, LONG_APRON];
    assert_eq!(
        session.selection().iter().copied().collect::<Vec<_>>(),
        whole
    );
    session.click_part(LONG_APRON, false);
    assert_eq!(
        session.selection().iter().copied().collect::<Vec<_>>(),
        [LONG_APRON],
        "a second click picks the part"
    );
    session.click_part(LONG_APRON, false);
    assert_eq!(session.selection().len(), 3, "a third the group again");

    // Shift-click takes the whole group out, and puts it back.
    session.click_part(THIRD_LEG, false);
    session.click_part(LEG, true);
    assert_eq!(session.selection().len(), 4);
    session.click_part(SECOND_LEG, true);
    assert_eq!(
        session.selection().iter().copied().collect::<Vec<_>>(),
        [THIRD_LEG]
    );
    // A part out of sight is left out of its group's selection.
    select(&mut session, &[SECOND_LEG]);
    session.hide_selected().expect("hidden");
    session.click_part(LEG, false);
    assert_eq!(
        session.selection().iter().copied().collect::<Vec<_>>(),
        [LEG, LONG_APRON]
    );
    session.show_all();

    // A right click on a part of a group that is not selected selects
    // the group; on a selected part it leaves the selection be.
    select(&mut session, &[THIRD_LEG]);
    session.select_for_menu(LEG);
    assert_eq!(session.selection().len(), 3);
    session.click_part(LEG, false);
    session.select_for_menu(LEG);
    assert_eq!(
        session.selection().iter().copied().collect::<Vec<_>>(),
        [LEG]
    );

    select(&mut session, &[LEG, SECOND_LEG, LONG_APRON]);
    assert_eq!(session.ungroup_selected().expect("ungrouped"), 3);
    assert!(
        session
            .document()
            .part(LEG)
            .is_some_and(|part| part.group.is_none())
    );
    session.undo().expect("undo");
    assert_eq!(
        session.document().part(LEG).and_then(|part| part.group),
        group
    );
}

/// Group numbers 2 and the last there is, each held by two parts, all four
/// duplicated: the two new groups take numbers that are in use nowhere and
/// differ from each other. Counted on from the free number 1 the second
/// copy group would be 2, the first group's own.
#[test]
fn copies_take_group_numbers_that_are_free() {
    let folder = TestFolder::new("session-regroup-free");
    let mut session = bench(&folder);
    let (low, last) = (GroupId::new(2), GroupId::new(u64::MAX));
    let grouping = Command::All(
        [
            (LEG, low),
            (SECOND_LEG, low),
            (THIRD_LEG, last),
            (LONG_APRON, last),
        ]
        .into_iter()
        .map(|(part, group)| Command::SetGroup {
            part,
            group: Some(group),
        })
        .collect(),
    );
    session.run("Group", grouping).expect("grouped");
    let four = [LEG, SECOND_LEG, THIRD_LEG, LONG_APRON];
    select(&mut session, &four);
    session.duplicate_selected().expect("copied");
    let copies: Vec<PartId> = session
        .selection()
        .iter()
        .copied()
        .filter(|part| !four.contains(part))
        .collect();
    let group_of = |part: PartId| {
        session
            .document()
            .part(part)
            .and_then(|part| part.group)
            .expect("grouped")
    };
    let new: Vec<GroupId> = copies.iter().map(|part| group_of(*part)).collect();
    assert_eq!(new.len(), 4);
    assert_eq!(new[0], new[1], "the copies of one group share a number");
    assert_eq!(new[2], new[3]);
    assert_ne!(new[0], new[2], "two groups, two numbers");
    for group in [new[0], new[2]] {
        assert!(![low, last].contains(&group), "{group:?} is new");
    }
    for part in four {
        assert!(
            [low, last].contains(&group_of(part)),
            "the originals keep theirs"
        );
    }
}

/// Copies of grouped parts are grouped among themselves, with a new
/// number; a lone copy of a grouped part is in no group. Duplicate, Mirror
/// and Array alike.
#[test]
fn copies_of_a_group_are_a_new_group_and_a_lone_copy_is_in_none() {
    for way in ["duplicate", "mirror", "array"] {
        let folder = TestFolder::new("session-regroup");
        let mut session = bench(&folder);
        select(&mut session, &[LEG, SECOND_LEG]);
        session.group_selected().expect("grouped");
        let group: GroupId = session
            .document()
            .part(LEG)
            .and_then(|part| part.group)
            .expect("a group");
        let copy = |session: &mut Session| match way {
            "duplicate" => session.duplicate_selected().map(|_| ()),
            "mirror" => session.mirror_selected(Axis::Y).map(|_| ()),
            _ => session
                .array_selected(1, Length::from_nm(40 * INCH), Axis::Y)
                .map(|_| ()),
        };
        copy(&mut session).expect("copied");
        let copies: Vec<PartId> = session
            .selection()
            .iter()
            .copied()
            .filter(|part| ![LEG, SECOND_LEG].contains(part))
            .collect();
        assert_eq!(copies.len(), 2, "{way}");
        let groups: Vec<Option<GroupId>> = copies
            .iter()
            .map(|part| session.document().part(*part).and_then(|part| part.group))
            .collect();
        assert!(groups[0].is_some(), "{way}: the copies are grouped");
        assert_eq!(groups[0], groups[1], "{way}: in one group");
        assert_ne!(groups[0], Some(group), "{way}: a new group");

        // One part of the group copied alone is in no group.
        select(&mut session, &[LEG]);
        copy(&mut session).expect("copied");
        let lone = *session
            .selection()
            .iter()
            .find(|part| **part != LEG)
            .expect("the copy");
        assert_eq!(
            session.document().part(lone).and_then(|part| part.group),
            None,
            "{way}"
        );
    }
}

/// Groups are saved and opened again, and the lists are the same with and
/// without them.
#[test]
fn a_group_is_saved_and_the_lists_do_not_see_it() {
    let folder = TestFolder::new("session-group-saved");
    let mut session = bench(&folder);
    let all: Vec<PartId> = session
        .document()
        .parts()
        .iter()
        .map(|part| part.id)
        .collect();
    let lines = cut_counts(&session, &all);
    select(&mut session, &CORNER);
    session.group_selected().expect("grouped");
    assert_eq!(
        cut_counts(&session, &all),
        lines,
        "the cut list is the same"
    );
    let file = folder.path().join("grouped.kerf");
    session.save_as(&file).expect("saved");
    let copies = Autosave::in_folder(folder.path().join("copies-again"));
    let (opened, not_opened) = crate::open_session(Some(&file), Some(copies)).expect("opened");
    assert_eq!(not_opened, None);
    assert_eq!(opened.document(), session.document());
    let grouped = opened.document().part(LEG).and_then(|part| part.group);
    assert!(grouped.is_some());
    assert_eq!(
        opened
            .document()
            .group_members(grouped.expect("a group"))
            .count(),
        5
    );
}

/// Mirror, Array and Group are each one step: undone, the whole document
/// is as it was, group numbers included; done again, it is as the step
/// left it. The corner's legs are grouped first, so that the copies carry
/// group numbers of their own.
#[test]
fn mirror_array_and_group_are_each_undone_and_done_again_whole() {
    type Step = fn(&mut Session) -> Result<usize, SessionError>;
    let steps: [(&str, Step); 3] = [
        ("mirror", |session| session.mirror_selected(Axis::Y)),
        ("array", |session| {
            session.array_selected(3, Length::from_nm(40 * INCH), Axis::Y)
        }),
        ("group", |session| {
            select(session, &[SHORT_APRON, LONG_APRON]);
            session.group_selected()
        }),
    ];
    for (name, step) in steps {
        let folder = TestFolder::new("session-copies-undone");
        let mut session = bench(&folder);
        select(&mut session, &[LEG, SECOND_LEG]);
        session.group_selected().expect("grouped");
        select(&mut session, &CORNER);
        let before = session.document().clone();
        step(&mut session).expect(name);
        let after = session.document().clone();
        assert_ne!(after, before, "{name} changed the project");

        assert!(session.undo().expect("undone").is_some(), "{name}");
        assert_eq!(*session.document(), before, "{name} undone");
        assert!(session.redo().expect("done again").is_some(), "{name}");
        assert_eq!(*session.document(), after, "{name} done again");
        let groups = |document: &Document| -> Vec<Option<GroupId>> {
            document.parts().iter().map(|part| part.group).collect()
        };
        assert_eq!(groups(session.document()), groups(&after), "{name}");
    }
}

/// The parts of a hidden layer are out of sight whatever Isolate does, so
/// Isolate's count, Show all's and the status line's leave them out: one
/// leg isolated, and three of the others in a layer that is then hidden.
#[test]
fn a_hidden_layers_parts_are_not_counted_out_of_sight() {
    let folder = TestFolder::new("session-isolate-hidden");
    let mut session = bench(&folder);
    let all = session.document().parts().len();
    let shut = session.add_layer().expect("a layer");
    select(&mut session, &[SECOND_LEG, THIRD_LEG, LONG_APRON]);
    session.move_selected_to_layer(shut).expect("moved");
    session
        .set_visibility(shut, Visibility::Hidden)
        .expect("hidden");
    select(&mut session, &[LEG]);
    let seen_others = all - 1 - 3;
    assert_eq!(session.isolate_selected().expect("isolated"), seen_others);
    assert_eq!(session.out_of_sight_count(), seen_others);
    assert_eq!(session.show_all(), seen_others);
    assert_eq!(session.out_of_sight_count(), 0);
}
