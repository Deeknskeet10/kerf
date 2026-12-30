// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Joining two parts, changing the joint, taking it away and picking it.
//!
//! The parts are those of a kind's own first case
//! (`kerf_joints::JointKind::cases`), with its joint taken away: made-up
//! stock that meets the way that kind wants. Which parameter a test
//! changes is read from the kind's declaration, never named here.

use kerf_core::{Document, JointId, Value};
use kerf_joints::{JointState, ParamKind, Registry};

use super::*;
use crate::session::joints::{Deleted, Joined, LockedOut};
use crate::test_kinds::{
    NEVER, framed_panel, legs_and_aprons, made_up_registry, session_on, unjoined_case,
};

const MORTISE: &str = "mortise-and-tenon";

/// A session on two parts that a mortise and tenon fits, with both
/// selected.
fn two_parts(test: &str) -> (TestFolder, Session, [PartId; 2]) {
    let folder = TestFolder::new(test);
    let (mut session, parts) = session_on(&folder, &unjoined_case(MORTISE), Registry::builtin());
    session.select_only(parts[0]);
    session.toggle(parts[1]);
    (folder, session, parts)
}

fn name(session: &Session, part: PartId) -> String {
    session
        .document()
        .part(part)
        .expect("the part")
        .name
        .clone()
}

/// The project's joints, by number.
fn joints(session: &Session) -> Vec<JointId> {
    session
        .document()
        .joints()
        .iter()
        .map(|joint| joint.id)
        .collect()
}

/// The kind's first length, by its declaration.
fn first_length(session: &Session) -> &'static str {
    session
        .registry()
        .kind(MORTISE)
        .expect("the kind")
        .params()
        .iter()
        .find(|param| param.kind == ParamKind::Length)
        .expect("a mortise and tenon has a length to set")
        .key
}

/// What the session works out follows the document: nothing joined, then
/// the joint fits and the part that meets grows past its stored end, then
/// back to nothing after Undo.
#[test]
fn the_project_is_worked_out_again_after_every_change() {
    let (_folder, mut session, [rail, post]) = two_parts("joining-worked-out");
    assert!(session.derived().joints.is_empty());
    let stored = session.document().size_of(rail).expect("a size");
    assert_eq!(session.shaped(rail).expect("worked out").blank, stored);

    let joint = session.join(MORTISE).expect("the joint is made");
    let worked = session.worked(joint).expect("worked out");
    assert_eq!(worked.state, JointState::Fits);
    let blank = session.shaped(rail).expect("worked out").blank;
    assert!(
        blank.length > stored.length,
        "the rail's length to cut, {:?}, is longer than between its shoulders, {:?}",
        blank.length,
        stored.length
    );
    assert_eq!(
        session.document().size_of(rail),
        Some(stored),
        "no stored size changes"
    );
    assert!(
        !session
            .shaped(post)
            .expect("worked out")
            .features
            .is_empty()
    );

    session.undo().expect("undo");
    assert!(session.derived().joints.is_empty());
    assert_eq!(session.shaped(rail).expect("worked out").blank, stored);
    session.redo().expect("redo");
    assert_eq!(
        session.worked(joint).expect("again").state,
        JointState::Fits
    );
}

/// Joining is one step, named for the parts and the kind, and the new joint
/// is the current one. Undo takes it away and Redo brings it back.
#[test]
fn joining_two_parts_is_one_step_that_names_them() {
    let (_folder, mut session, [rail, post]) = two_parts("joining-one-step");
    let joint = session.join(MORTISE).expect("the joint is made");
    let label = format!(
        "Join {} and {}: mortise and tenon",
        name(&session, rail),
        name(&session, post)
    );
    assert_eq!(session.undo_label(), Some(label.as_str()));
    assert_eq!(session.current_joint(), Some(joint));
    assert_eq!(joints(&session), [joint]);
    assert_eq!(session.undo().expect("undo"), Some(label.clone()));
    assert!(joints(&session).is_empty());
    assert_eq!(session.current_joint(), None);
    assert_eq!(session.redo().expect("redo"), Some(label));
    assert_eq!(joints(&session), [joint]);
}

/// A join that cannot be made leaves the project as it was: not two parts
/// selected, a kind Kerf does not know, parts joined already, a part in a
/// locked layer.
#[test]
fn a_join_that_is_refused_changes_nothing() {
    let (_folder, mut session, [rail, post]) = two_parts("joining-refused");
    let before = session.document().clone();

    session.select_only(rail);
    assert!(matches!(
        session.join(MORTISE),
        Err(SessionError::NotTwoParts)
    ));
    session.toggle(post);
    assert!(matches!(
        session.join("no-such-joint"),
        Err(SessionError::UnknownKind(_))
    ));
    assert_eq!(session.document(), &before);

    let layer = session.document().layers()[0].id;
    session.set_locked(layer, true).expect("the layer locks");
    let locked = session.document().clone();
    let refused = session
        .join(MORTISE)
        .expect_err("a locked layer holds its parts");
    assert!(
        matches!(refused, SessionError::Model(ModelError::LayerLocked { .. })),
        "{refused}"
    );
    assert_eq!(session.document(), &locked);
    assert_eq!(session.undo_label(), Some("Lock layer"));

    session.set_locked(layer, false).expect("the layer unlocks");
    session.join(MORTISE).expect("joined");
    let joined = session.document().clone();
    let again = session.join(MORTISE).expect_err("joined already");
    assert_eq!(
        again.to_string(),
        format!(
            "{} and {} are joined already: mortise and tenon. Change that joint, or remove it \
             first",
            name(&session, rail),
            name(&session, post)
        )
    );
    assert_eq!(session.document(), &joined);
}

/// A kind that does not fit is refused with its own reason, and the
/// project is left as it was.
#[test]
fn a_kind_that_does_not_fit_says_why_and_changes_nothing() {
    let folder = TestFolder::new("joining-does-not-fit");
    let (mut session, [one, other]) =
        session_on(&folder, &unjoined_case(MORTISE), made_up_registry());
    session.select_only(one);
    session.toggle(other);
    let before = session.document().clone();
    let refused = session.join("made-up-never").expect_err("it fits nothing");
    assert_eq!(
        refused.to_string(),
        format!("this joint does not fit here: made-up never. {NEVER}")
    );
    assert_eq!(session.document(), &before);
    assert_eq!(session.undo_label(), None);
}

/// With a joint current, Delete removes the joint and leaves its parts,
/// as one step. With none, it removes the selected parts as before.
#[test]
fn delete_with_a_joint_current_removes_only_the_joint() {
    let (_folder, mut session, [rail, post]) = two_parts("joining-delete");
    let joint = session.join(MORTISE).expect("joined");
    assert_eq!(session.delete().expect("deleted"), Deleted::Joint);
    assert!(joints(&session).is_empty());
    assert_eq!(session.document().parts().len(), 2);
    let label = format!(
        "Remove the joint between {} and {}: mortise and tenon",
        name(&session, rail),
        name(&session, post)
    );
    assert_eq!(session.undo_label(), Some(label.as_str()));
    assert_eq!(session.current_joint(), None);
    assert_eq!(selected(&session), [rail.get(), post.get()]);

    session.undo().expect("undo");
    assert_eq!(joints(&session), [joint]);
    // The joint is back, and is not current: Delete now removes the parts
    // and their joint together.
    assert_eq!(session.delete().expect("deleted"), Deleted::Parts(2));
    assert!(session.document().parts().is_empty());
    assert!(joints(&session).is_empty());
    session.undo().expect("undo");
    assert_eq!(joints(&session), [joint]);
    assert_eq!(session.document().parts().len(), 2);
}

/// Picking a joint selects both its parts and makes it current; picking a
/// part selects only that part, and no joint is current.
#[test]
fn picking_a_joint_selects_both_parts_and_picking_a_part_one() {
    let (_folder, mut session, [rail, post]) = two_parts("joining-picking");
    let joint = session.join(MORTISE).expect("joined");
    session.select_only(post);
    assert_eq!(session.current_joint(), None);
    assert_eq!(selected(&session), [post.get()]);

    session.select_joint(joint).expect("picked");
    assert_eq!(session.current_joint(), Some(joint));
    assert_eq!(selected(&session), [rail.get(), post.get()]);
    session.clear_selection();
    assert_eq!(session.current_joint(), None);

    // A joint whose part is in a ghosted layer cannot be picked.
    let layer = session.document().layers()[0].id;
    session
        .set_visibility(layer, Visibility::Ghosted)
        .expect("ghosted");
    assert!(matches!(
        session.select_joint(joint),
        Err(SessionError::CannotPick(_))
    ));
    assert!(session.selection().is_empty());
    assert!(matches!(
        session.select_joint(JointId::new(99)),
        Err(SessionError::NoSuchJoint(_))
    ));
}

/// "Select everything joined" grows the selection through joints, and only
/// through joints.
#[test]
fn select_everything_joined_follows_the_joints() {
    let (_folder, mut session, [rail, post]) = two_parts("joining-everything-joined");
    session.join(MORTISE).expect("joined");
    // A copy of the rail on its own, joined to nothing.
    session.select_only(rail);
    session.duplicate_selected().expect("copied");
    let loose = *session.selection().first().expect("the copy");
    session.select_only(post);
    assert_eq!(session.select_joined(), 2);
    assert_eq!(selected(&session), [rail.get(), post.get()]);
    session.select_only(loose);
    assert_eq!(session.select_joined(), 1);
    assert_eq!(selected(&session), [loose.get()]);
}

/// A value is set as one step named for its parameter, shows as set, and
/// is put back to worked out as another.
#[test]
fn a_value_is_set_and_put_back_to_worked_out() {
    let (_folder, mut session, _) = two_parts("joining-value");
    let joint = session.join(MORTISE).expect("joined");
    let key = first_length(&session);
    let label = session
        .registry()
        .kind(MORTISE)
        .and_then(|kind| kind.params().iter().find(|param| param.key == key))
        .expect("the parameter")
        .label
        .to_lowercase();
    let resolved = |session: &Session| {
        session
            .worked(joint)
            .and_then(|worked| worked.values.as_ref())
            .and_then(|values| values.get(key))
            .cloned()
            .expect("the value is worked out")
    };
    let worked_out = resolved(&session);
    assert!(!worked_out.set);
    let Value::Length(was) = worked_out.value else {
        panic!("a length");
    };
    // A sixteenth of an inch less.
    let less = Length::from_nm(was.nm() - INCH / 16);

    // What the change would do is seen before it is made.
    let change = session
        .joint_value_change(joint, key, Some(Value::Length(less)))
        .expect("the change");
    assert_eq!(change.label, format!("Change {label}"));
    let (_, would_be) = session.preview_derived(&change.command).expect("previewed");
    let would = would_be.joints[&joint].values.as_ref().expect("values");
    assert_eq!(would.length(key), Some(less));
    assert_eq!(
        resolved(&session).value,
        Value::Length(was),
        "nothing is made yet"
    );

    assert!(
        session
            .set_joint_value(joint, key, Some(Value::Length(less)))
            .expect("set")
    );
    assert_eq!(
        session.undo_label(),
        Some(format!("Change {label}").as_str())
    );
    let set = resolved(&session);
    assert!(set.set);
    assert_eq!(set.value, Value::Length(less));

    session
        .set_joint_value(joint, key, None)
        .expect("worked out again");
    assert_eq!(
        session.undo_label(),
        Some(format!("Work out {label} again").as_str())
    );
    assert_eq!(resolved(&session), worked_out);
    session.undo().expect("undo");
    assert_eq!(resolved(&session).value, Value::Length(less));
    session.undo().expect("undo");
    assert_eq!(resolved(&session), worked_out);

    assert!(matches!(
        session.set_joint_value(joint, "no-such-setting", None),
        Err(SessionError::NoSuchParam(_))
    ));
}

/// A joint that does not fit because its parts were moved is fitted again
/// to the way they now meet, keeping its kind and settings, as one step.
/// Where they meet as it says, or do not meet at all, it is refused.
#[test]
fn a_joint_is_fitted_again_to_the_way_its_parts_now_meet() {
    let (_folder, mut session, [rail, post]) = two_parts("joining-fit-again");
    let joint = session.join(MORTISE).expect("joined");
    assert!(matches!(
        session.fit_again(joint),
        Err(SessionError::MeetsAsItSays)
    ));
    assert!(
        session.swap_of(joint).is_none(),
        "an end on a side has one reading"
    );
    assert!(matches!(
        session.swap_joint(joint),
        Err(SessionError::NoSwap)
    ));

    // The post turned a quarter turn where it stands: the rail now meets
    // another side of it, and the joint as stored no longer stands.
    session.select_only(post);
    session
        .turn_selected(Axis::Z, kerf_core::Angle::from_degrees(90))
        .expect("turned");
    let worked = session.worked(joint).expect("worked out");
    assert!(
        matches!(worked.state, JointState::DoesNotFit(_)),
        "{:?}",
        worked.state
    );
    assert!(session.shaped(rail).expect("worked out").unsure);
    let stored = session.document().joint(joint).expect("the joint").clone();

    session.fit_again(joint).expect("fitted again");
    let fitted = session.document().joint(joint).expect("the joint").clone();
    assert_ne!(fitted.meeting, stored.meeting);
    assert_eq!(
        (&fitted.kind, &fitted.settings),
        (&stored.kind, &stored.settings)
    );
    assert_eq!(
        session.worked(joint).expect("worked out").state,
        JointState::Fits
    );
    assert_eq!(
        session.undo_label(),
        Some(
            format!(
                "Fit the joint between {} and {} again",
                name(&session, rail),
                name(&session, post)
            )
            .as_str()
        )
    );
    session.undo().expect("undo");
    assert_eq!(session.document().joint(joint), Some(&stored));

    // Moved well away, they do not meet at all.
    session
        .set_position(post, Axis::Y, Length::from_nm(40 * INCH))
        .expect("moved");
    let before = session.document().clone();
    assert!(matches!(
        session.fit_again(joint),
        Err(SessionError::DoNotMeet(_))
    ));
    assert_eq!(session.document(), &before);
}

/// A copy of joined parts is joined the same way, with new numbers, in the
/// same step. A part copied without the part it is joined to is copied
/// with no joint.
#[test]
fn copying_joined_parts_copies_their_joint() {
    let (_folder, mut session, [rail, post]) = two_parts("joining-copy");
    let joint = session.join(MORTISE).expect("joined");
    let original = session.document().joint(joint).expect("the joint").clone();
    session.duplicate_selected().expect("copied");
    let copies: Vec<PartId> = session.selection().iter().copied().collect();
    assert_eq!(copies.len(), 2);
    let all = session.document().joints().to_vec();
    assert_eq!(all.len(), 2);
    let copy = &all[1];
    assert_ne!(copy.id, original.id);
    assert_eq!(copy.meeting.parts(), [copies[0], copies[1]]);
    assert_eq!(
        (&copy.kind, copy.rules, &copy.settings),
        (&original.kind, original.rules, &original.settings)
    );
    assert_eq!(copy.meeting.arrangement(), original.meeting.arrangement());
    assert_eq!(
        session.worked(copy.id).expect("worked out").state,
        JointState::Fits
    );
    assert_eq!(session.undo_label(), Some("Duplicate 2 parts"));
    session.undo().expect("undo");
    assert_eq!(joints(&session), [joint]);
    assert_eq!(session.document().parts().len(), 2);

    // One part alone: no joint comes with it.
    session.select_only(rail);
    session.duplicate_selected().expect("copied");
    assert_eq!(joints(&session), [joint]);
    assert_eq!(session.document().parts().len(), 3);
    let _ = post;
}

/// A project opened after another starts with nothing worked out from the
/// old one, and with no joint current.
#[test]
fn another_project_is_worked_out_afresh() {
    let (_folder, mut session, _) = two_parts("joining-another-project");
    let joint = session.join(MORTISE).expect("joined");
    assert!(session.worked(joint).is_some());
    session.new_project().expect("a new project");
    assert_eq!(session.current_joint(), None);
    assert!(session.derived().joints.is_empty());
    assert!(session.derived().parts.is_empty());
    let _: &Document = session.document();
}

/// A session on `document` with every part selected.
fn all_selected(test: &str, document: &Document) -> (TestFolder, Session) {
    let folder = TestFolder::new(test);
    let (mut session, _) = session_on(&folder, document, Registry::builtin());
    let parts: Vec<PartId> = session
        .document()
        .parts()
        .iter()
        .map(|part| part.id)
        .collect();
    session.clear_selection();
    for part in parts {
        session.toggle(part);
    }
    (folder, session)
}

/// The places where a panel and its frame meet, by hand (see
/// `framed_panel`): eight, none joined.
#[test]
fn the_places_where_several_parts_meet_are_found_once_each() {
    let (_folder, session) = all_selected("joining-among", &framed_panel());
    let parts: Vec<PartId> = session.selection().iter().copied().collect();
    let among = session.meetings_among(&parts);
    assert_eq!(among.joined, 0);
    let pairs: Vec<[u64; 2]> = among
        .open
        .iter()
        .map(|open| open.pair.map(PartId::get))
        .collect();
    // The panel, 1, meets all four; each rail, 4 and 5, meets each stile,
    // 2 and 3.
    assert_eq!(
        pairs,
        [
            [1, 2],
            [1, 3],
            [1, 4],
            [1, 5],
            [2, 4],
            [2, 5],
            [3, 4],
            [3, 5]
        ]
    );
    // The groove fits the panel on all four members: its ends on the rails,
    // and its long edges on the stiles as a stopped groove, since along a
    // stile the panel stops short of the stile's ends. A rail's end on a
    // stile's edge is open at the stile's end, a rabbet: four fit, and the
    // four corners do not, all for that reason.
    let tally = among.tally(session.document(), "groove", None);
    assert_eq!((tally.fits, tally.fails), (4, 4));
    let reason = tally.why_not.expect("a reason");
    assert_eq!(reason.given, 4);
    assert_eq!(reason.at.map(PartId::get), [2, 4]);
    assert_eq!(
        reason.words,
        "This housing is open at the end of Left stile: that is a rabbet."
    );
    let butt = among.tally(session.document(), "butt", None);
    assert_eq!((butt.fits, butt.fails, butt.why_not), (8, 0, None));
}

/// Where a kind fits only some of the places, the places left are said by
/// their parts, and those parts become the selection: in the door frame
/// (see `framed_panel`) the groove fits the panel on all four members,
/// [1, 2] to [1, 5], and the four corners are left, which between them
/// touch the two stiles and the two rails and not the panel.
#[test]
fn the_parts_at_the_places_left_are_selected() {
    let (_folder, mut session) = all_selected("joining-left", &framed_panel());
    let joined = session.join_several("groove", None).expect("four grooves");
    assert_eq!(joined.made, 4);
    assert_eq!(
        joined
            .left
            .iter()
            .map(|pair| pair.map(PartId::get))
            .collect::<Vec<_>>(),
        [[2, 4], [2, 5], [3, 4], [3, 5]]
    );
    assert_eq!(
        session
            .selection()
            .iter()
            .map(|part| part.get())
            .collect::<Vec<_>>(),
        [2, 3, 4, 5]
    );
}

/// Joining several parts makes one joint at each place the kind fits, in
/// one step that one Undo takes away whole; the selection stays; and two
/// parts selected, or a kind that fits nowhere, are refused with nothing
/// done.
#[test]
fn several_parts_are_joined_in_one_step() {
    let (_folder, mut session) = all_selected("joining-several", &legs_and_aprons());
    let selected = session.selection().clone();
    let joined = session
        .join_several(MORTISE, None)
        .expect("the tenons are made");
    assert_eq!(
        joined,
        Joined {
            made: 8,
            left: Vec::new(),
            locked: 0
        }
    );
    assert_eq!(session.document().joints().len(), 8);
    // Each joint has a number of its own.
    let mut numbers = joints(&session);
    numbers.dedup();
    assert_eq!(numbers.len(), 8);
    assert_eq!(session.selection(), &selected);
    assert_eq!(
        session.undo().expect("undone").as_deref(),
        Some("Join 8 parts: mortise and tenon at 8 meetings")
    );
    assert!(session.document().joints().is_empty());

    assert!(matches!(
        session.join_several("made-up-never", None),
        Err(SessionError::UnknownKind(key)) if key == "made-up-never"
    ));
    // Legs do not meet legs.
    let legs: Vec<PartId> = session
        .document()
        .parts()
        .iter()
        .filter(|part| part.name == "Leg")
        .map(|part| part.id)
        .collect();
    session.clear_selection();
    for leg in &legs {
        session.toggle(*leg);
    }
    assert!(matches!(
        session.join_several(MORTISE, None),
        Err(SessionError::FitsNoMeeting { .. })
    ));
    session.clear_selection();
    session.toggle(legs[0]);
    session.toggle(legs[1]);
    assert!(matches!(
        session.join_several(MORTISE, None),
        Err(SessionError::TooFewToJoin)
    ));
    assert!(session.document().joints().is_empty());
}

/// The workbench's legs and aprons with one leg on a locked layer, every
/// part selected. A locked part can be selected, but not changed, so the
/// two places at that leg are left out, once, for the lock, and each kind
/// is counted at the other places only; the rest are joined in one
/// step, which one Undo takes away whole.
///
/// By hand: each of the four aprons' two ends meets a leg, eight places,
/// two at each leg. The mortise and tenon fits all eight (see
/// `several_parts_are_joined_in_one_step`). With one leg locked: it fits
/// 8 - 2 = 6, the two at the leg left out, so it fits 6 of 6.
#[test]
fn a_part_on_a_locked_layer_is_left_and_the_rest_joined() {
    let (_folder, mut session) = all_selected("joining-locked", &legs_and_aprons());
    let everything = session.selection().clone();
    let leg = session
        .document()
        .parts()
        .iter()
        .find(|part| part.name == "Leg")
        .map(|part| part.id)
        .expect("a leg");
    let layer = session.add_layer().expect("a layer");
    session.rename_layer(layer, "Front legs").expect("named");
    session.select_only(leg);
    session.move_selected_to_layer(layer).expect("moved");
    session.set_locked(layer, true).expect("locked");
    session.clear_selection();
    for part in &everything {
        session.toggle(*part);
    }
    assert_eq!(
        session.selection(),
        &everything,
        "a locked part is selected"
    );

    let parts: Vec<PartId> = everything.iter().copied().collect();
    let among = session.meetings_among(&parts);
    assert_eq!(among.open.len(), 8);
    let at_the_leg: Vec<[PartId; 2]> = among
        .open
        .iter()
        .filter(|open| open.pair.contains(&leg))
        .map(|open| open.pair)
        .collect();
    assert_eq!(at_the_leg.len(), 2);
    assert!(
        among
            .open
            .iter()
            .all(|open| open.locked.is_some() == open.pair.contains(&leg))
    );
    // The two at the leg are left out once, for the lock, and each kind is
    // counted at the other six only: the tenon fits all six.
    assert_eq!(
        among.locked,
        Some(LockedOut {
            places: 2,
            words: "Leg is on the layer Front legs, which is locked: unlock it to join this \
                    part."
                .to_owned()
        })
    );
    assert_eq!(among.open_to_join(), 6);
    let tally = among.tally(session.document(), MORTISE, None);
    assert_eq!((tally.fits, tally.fails, tally.why_not), (6, 0, None));

    // What the chooser counted is what joining does.
    let joined = session
        .join_among(MORTISE, None, &among)
        .expect("six tenons");
    assert_eq!(
        joined,
        Joined {
            made: 6,
            left: at_the_leg.clone(),
            locked: 2
        }
    );
    assert_eq!(session.document().joints().len(), 6);
    assert!(
        session
            .document()
            .joints()
            .iter()
            .all(|joint| !joint.meeting.parts().contains(&leg))
    );
    assert_eq!(
        session.undo().expect("undone").as_deref(),
        Some("Join 8 parts: mortise and tenon at 6 meetings")
    );
    assert!(session.document().joints().is_empty());
}

/// Parts left out on two locked layers: each layer is named once, with
/// the first part on it, and the sentence is in the plural.
///
/// By hand: the first leg (part 1) is put on a locked layer "Front legs"
/// and the first short apron (part 7) on a locked layer "End aprons". The
/// places come in the order of their lower part's number, and part 1 is
/// the lowest, so its layer is named first. The words: "Leg is on the
/// layer Front legs and Short apron on the layer End aprons, which are
/// locked: unlock them to join these parts."
#[test]
fn parts_on_two_locked_layers_name_each_layer_once() {
    let (_folder, mut session) = all_selected("joining-two-locks", &legs_and_aprons());
    let everything = session.selection().clone();
    let [leg, apron] = [PartId::new(1), PartId::new(7)];
    assert_eq!(session.part_name(leg), "Leg");
    assert_eq!(session.part_name(apron), "Short apron");
    for (part, name) in [(leg, "Front legs"), (apron, "End aprons")] {
        let layer = session.add_layer().expect("a layer");
        session.rename_layer(layer, name).expect("named");
        session.select_only(part);
        session.move_selected_to_layer(layer).expect("moved");
        session.set_locked(layer, true).expect("locked");
    }
    let parts: Vec<PartId> = everything.iter().copied().collect();
    let among = session.meetings_among(&parts);
    let left = among
        .open
        .iter()
        .filter(|open| open.pair.contains(&leg) || open.pair.contains(&apron))
        .count();
    assert_eq!(
        among.locked,
        Some(LockedOut {
            places: left,
            words: "Leg is on the layer Front legs and Short apron on the layer End aprons, \
                    which are locked: unlock them to join these parts."
                .to_owned()
        })
    );
}

/// What the chooser worked out is used to join only while the project is
/// as it was: after a change under it, it is refused with nothing joined,
/// and not worked out again here, which can take far longer than a frame.
/// Worked out again (in the window, by the places' worker), what joining
/// does follows the project as it now is, not as it was shown.
///
/// By hand: the legs and aprons meet in eight places, and the mortise and
/// tenon fits all eight. Worked out then, one place joined by hand: what
/// was worked out is refused, the one joint stays alone; worked out again,
/// joining makes the other 7, not a second joint at the place already
/// joined.
#[test]
fn what_was_worked_out_for_a_state_that_has_passed_is_refused() {
    let (_folder, mut session) = all_selected("joining-stale", &legs_and_aprons());
    let everything = session.selection().clone();
    let parts: Vec<PartId> = everything.iter().copied().collect();
    let among = session.meetings_among(&parts);
    assert_eq!(among.tally(session.document(), MORTISE, None).fits, 8);
    let [one, other] = among.open[0].pair;
    session.clear_selection();
    session.toggle(one);
    session.toggle(other);
    session.join(MORTISE).expect("one tenon by hand");
    let revision = session.revision();
    assert!(matches!(
        session.join_among(MORTISE, None, &among),
        Err(SessionError::Stale)
    ));
    assert_eq!(session.revision(), revision, "nothing is joined");
    assert_eq!(session.document().joints().len(), 1);
    let among = session.meetings_among(&parts);
    let joined = session
        .join_among(MORTISE, None, &among)
        .expect("the other tenons");
    assert_eq!(joined.made, 7);
    assert_eq!(session.document().joints().len(), 8);
    let mut pairs: Vec<[PartId; 2]> = session
        .document()
        .joints()
        .iter()
        .map(|joint| {
            let mut pair = joint.meeting.parts();
            pair.sort_unstable();
            pair
        })
        .collect();
    pairs.sort_unstable();
    pairs.dedup();
    assert_eq!(pairs.len(), 8, "no place is joined twice");
}
