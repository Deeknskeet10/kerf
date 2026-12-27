// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Joints in a document: what a document refuses, and the three commands.
//!
//! A document does not know what a kind of joint cuts, so the kinds here
//! are only keys. What is tested is what the document itself promises
//! (`docs/adr/0012-joints-in-the-document.md`).

use super::{FRAME, TOP, contents, locked_layer, mm, part, plank, refused};
use crate::{
    Arrangement, Command, Contents, Document, Editor, Face, Joint, JointFault, JointId, MAX_SIZE,
    Meeting, Member, ModelError, PartId, Setting, TextFault, Value,
};

const RAIL: PartId = PartId::new(1);
const LEG: PartId = PartId::new(2);
const POST: PartId = PartId::new(3);

/// The rail's top end against the leg's right side.
fn rail_on_leg() -> Meeting {
    Meeting::Butt {
        meets: Member::new(RAIL, Face::Top),
        receives: Member::new(LEG, Face::Right),
    }
}

fn joint(number: u64, meeting: Meeting) -> Joint {
    Joint {
        id: JointId::new(number),
        kind: "tenon".to_owned(),
        rules: 1,
        meeting,
        settings: Vec::new(),
    }
}

/// Three planks, parts 1 to 3, the third in the layer Top, and no joint.
fn three_parts() -> Contents {
    let mut contents = contents();
    contents.parts.push(part(2, &plank()));
    let mut post = part(3, &plank());
    post.layer = TOP;
    contents.parts.push(post);
    contents
}

/// The three parts with the rail joined to the leg by joint 1.
fn joined() -> Document {
    let mut contents = three_parts();
    contents.joints.push(joint(1, rail_on_leg()));
    Document::new(contents).unwrap()
}

fn refused_joint(joint: Joint) -> ModelError {
    let mut contents = three_parts();
    contents.joints.push(joint);
    Document::new(contents).unwrap_err()
}

fn bad(number: u64, fault: JointFault) -> ModelError {
    ModelError::BadJoint {
        joint: JointId::new(number),
        fault,
    }
}

#[test]
fn a_meeting_names_its_parts_in_order_and_its_arrangement() {
    let rail = Member::new(RAIL, Face::Top);
    let leg = Member::new(LEG, Face::Right);
    let cases = [
        (
            Meeting::Butt {
                meets: rail,
                receives: leg,
            },
            Arrangement::Butt,
        ),
        (
            Meeting::Corner {
                meets: rail,
                receives: leg,
                end: Face::Top,
            },
            Arrangement::Corner,
        ),
        (
            Meeting::Cross {
                one: rail,
                other: leg,
            },
            Arrangement::Cross,
        ),
        (
            Meeting::Splice {
                one: rail,
                other: leg,
            },
            Arrangement::Splice,
        ),
        (
            Meeting::EdgeToEdge {
                one: rail,
                other: leg,
            },
            Arrangement::EdgeToEdge,
        ),
    ];
    for (meeting, arrangement) in cases {
        assert_eq!(meeting.arrangement(), arrangement);
        assert_eq!(meeting.members(), [rail, leg]);
        assert_eq!(meeting.parts(), [RAIL, LEG]);
        assert!(meeting.joins(RAIL) && meeting.joins(LEG) && !meeting.joins(POST));
    }
    for arrangement in Arrangement::ALL {
        assert_eq!(
            Arrangement::from_word(arrangement.word()),
            Some(arrangement)
        );
    }
    assert_eq!(Arrangement::EdgeToEdge.to_string(), "edge-to-edge");
    assert_eq!(Arrangement::from_word("Butt"), None);
}

#[test]
fn a_setting_is_set_changed_and_cleared_by_its_key() {
    let length = Value::Length(mm(60));
    let through = Value::Toggle(true);
    let plain = joint(1, rail_on_leg());
    assert_eq!(plain.setting("length"), None);

    let set = plain
        .clone()
        .with_setting("length", Some(length.clone()))
        .with_setting("through", Some(through.clone()));
    assert_eq!(
        set.settings,
        [
            Setting::new("length", length),
            Setting::new("through", through.clone())
        ]
    );
    // Changing a value keeps its place; clearing one takes it out.
    let changed = set
        .clone()
        .with_setting("length", Some(Value::Length(mm(40))));
    assert_eq!(changed.setting("length"), Some(&Value::Length(mm(40))));
    assert_eq!(changed.settings[1].key, "through");
    let cleared = changed.with_setting("length", None);
    assert_eq!(cleared.settings, [Setting::new("through", through)]);
    // Clearing what was never set changes nothing.
    assert_eq!(plain.clone().with_setting("length", None), plain);
}

#[test]
fn a_document_with_a_sound_joint_is_accepted_and_finds_it() {
    let document = joined();
    assert_eq!(document.joints().len(), 1);
    assert_eq!(
        document.joint(JointId::new(1)).unwrap().meeting,
        rail_on_leg()
    );
    assert!(document.joint(JointId::new(2)).is_none());
    // Either order of the two parts finds the joint between them.
    assert_eq!(
        document.joint_between(RAIL, LEG).unwrap().id,
        JointId::new(1)
    );
    assert_eq!(
        document.joint_between(LEG, RAIL).unwrap().id,
        JointId::new(1)
    );
    assert!(document.joint_between(RAIL, POST).is_none());
    assert!(document.joint_between(RAIL, RAIL).is_none());
    assert_eq!(document.joints_of(LEG).count(), 1);
    assert_eq!(document.joints_of(POST).count(), 0);
    assert_eq!(document.next_joint_id(), JointId::new(2));
    assert_eq!(
        Document::new(three_parts()).unwrap().next_joint_id(),
        JointId::new(1)
    );
}

#[test]
fn a_joint_must_name_two_different_parts_that_exist() {
    let missing = Meeting::Butt {
        meets: Member::new(RAIL, Face::Top),
        receives: Member::new(PartId::new(9), Face::Right),
    };
    assert_eq!(
        refused_joint(joint(1, missing)),
        ModelError::NoSuchPart(PartId::new(9))
    );
    let itself = Meeting::Butt {
        meets: Member::new(RAIL, Face::Top),
        receives: Member::new(RAIL, Face::Right),
    };
    let refusal = refused_joint(joint(1, itself));
    assert_eq!(refusal, bad(1, JointFault::OnePart));
    assert_eq!(
        refusal.to_string(),
        "joint 1 is not in order: a joint needs two different parts"
    );
}

/// A kind numbers its rules from 1, so no joint was ever made under rules
/// 0. The project file refuses such a joint, and the document must too, or
/// a document could be saved that does not open again.
#[test]
fn a_joint_is_made_under_rules_numbered_from_one() {
    let butt = Meeting::Butt {
        meets: Member::new(RAIL, Face::Top),
        receives: Member::new(POST, Face::Right),
    };
    let mut unnumbered = joint(1, butt);
    unnumbered.rules = 0;
    let refusal = refused_joint(unnumbered);
    assert_eq!(refusal, bad(1, JointFault::NoRules));
    assert_eq!(
        refusal.to_string(),
        "joint 1 is not in order: its rules are number 0, and a kind's rules are numbered from 1"
    );
    let mut first = joint(1, butt);
    first.rules = 1;
    let mut contents = three_parts();
    contents.joints.push(first);
    Document::new(contents).expect("rules 1 is the first");
}

/// A part is met on a side: met on an end, it would be the part that
/// meets. A corner is at an end. A share of a crossing is cut from a side,
/// a splice is between two ends, and parts side by side meet on sides.
#[test]
fn the_faces_of_a_joint_must_suit_its_meeting() {
    let end = |part| Member::new(part, Face::Bottom);
    let side = |part| Member::new(part, Face::Front);
    let wrong = [
        Meeting::Butt {
            meets: end(RAIL),
            receives: end(LEG),
        },
        Meeting::Corner {
            meets: end(RAIL),
            receives: end(LEG),
            end: Face::Top,
        },
        Meeting::Corner {
            meets: end(RAIL),
            receives: side(LEG),
            end: Face::Left,
        },
        Meeting::Cross {
            one: end(RAIL),
            other: side(LEG),
        },
        Meeting::Cross {
            one: side(RAIL),
            other: end(LEG),
        },
        Meeting::Splice {
            one: side(RAIL),
            other: end(LEG),
        },
        Meeting::Splice {
            one: end(RAIL),
            other: side(LEG),
        },
        Meeting::EdgeToEdge {
            one: end(RAIL),
            other: side(LEG),
        },
        Meeting::EdgeToEdge {
            one: side(RAIL),
            other: end(LEG),
        },
    ];
    for meeting in wrong {
        assert_eq!(
            refused_joint(joint(1, meeting)),
            bad(1, JointFault::WrongFace),
            "{meeting:?}"
        );
    }
    let right = [
        // A part may meet with an end or with a side.
        Meeting::Butt {
            meets: end(RAIL),
            receives: side(LEG),
        },
        Meeting::Butt {
            meets: side(RAIL),
            receives: side(LEG),
        },
        Meeting::Corner {
            meets: end(RAIL),
            receives: side(LEG),
            end: Face::Bottom,
        },
        Meeting::Cross {
            one: side(RAIL),
            other: side(LEG),
        },
        Meeting::Splice {
            one: end(RAIL),
            other: end(LEG),
        },
        Meeting::EdgeToEdge {
            one: side(RAIL),
            other: side(LEG),
        },
    ];
    for meeting in right {
        let mut contents = three_parts();
        contents.joints.push(joint(1, meeting));
        assert!(Document::new(contents).is_ok(), "{meeting:?}");
    }
}

#[test]
fn the_settings_of_a_joint_must_be_in_order() {
    let with = |settings: Vec<Setting>| {
        let mut joint = joint(1, rail_on_leg());
        joint.settings = settings;
        joint
    };
    let twice = with(vec![
        Setting::new("length", Value::Length(mm(60))),
        Setting::new("length", Value::Length(mm(40))),
    ]);
    let refusal = refused_joint(twice);
    assert_eq!(refusal, bad(1, JointFault::SetTwice("length".to_owned())));
    assert_eq!(
        refusal.to_string(),
        "joint 1 is not in order: it sets \"length\" twice"
    );

    // A length may be nothing or less, for an offset, and may reach the
    // largest size either way. One nanometre beyond is refused.
    let length = |nm: i64| {
        with(vec![Setting::new(
            "offset",
            Value::Length(crate::Length::from_nm(nm)),
        )])
    };
    for nm in [0, -1, MAX_SIZE.nm(), -MAX_SIZE.nm()] {
        let mut contents = three_parts();
        contents.joints.push(length(nm));
        assert!(Document::new(contents).is_ok(), "{nm}");
    }
    for nm in [MAX_SIZE.nm() + 1, -MAX_SIZE.nm() - 1, i64::MIN, i64::MAX] {
        assert_eq!(
            refused_joint(length(nm)),
            bad(1, JointFault::LengthOutOfRange("offset".to_owned())),
            "{nm}"
        );
    }

    for (rise, run) in [(0, 6), (1, 0), (0, 0)] {
        let slope = with(vec![Setting::new("slope", Value::Slope { rise, run })]);
        assert_eq!(
            refused_joint(slope),
            bad(1, JointFault::NoSlope("slope".to_owned()))
        );
    }

    let no_key = with(vec![Setting::new("", Value::Toggle(true))]);
    assert_eq!(
        refused_joint(no_key),
        ModelError::BadText {
            what: "a setting's key",
            fault: TextFault::Empty
        }
    );
    let no_choice = with(vec![Setting::new("side", Value::Choice(" up".to_owned()))]);
    assert_eq!(
        refused_joint(no_choice),
        ModelError::BadText {
            what: "a setting's choice",
            fault: TextFault::SpaceAtAnEnd
        }
    );
    let mut no_kind = joint(1, rail_on_leg());
    no_kind.kind = String::new();
    assert_eq!(
        refused_joint(no_kind),
        ModelError::BadText {
            what: "a joint's kind",
            fault: TextFault::Empty
        }
    );

    let sound = with(vec![
        Setting::new("length", Value::Length(mm(60))),
        Setting::new("count", Value::Count(3)),
        Setting::new("through", Value::Toggle(false)),
        Setting::new("side", Value::Choice("up".to_owned())),
        Setting::new("slope", Value::Slope { rise: 1, run: 6 }),
    ]);
    let mut contents = three_parts();
    contents.joints.push(sound);
    assert!(Document::new(contents).is_ok());
}

#[test]
fn no_two_joints_share_a_number_or_a_pair_of_parts() {
    let same_number = refused(|contents| {
        *contents = three_parts();
        contents.joints.push(joint(1, rail_on_leg()));
        contents.joints.push(joint(
            1,
            Meeting::Butt {
                meets: Member::new(RAIL, Face::Bottom),
                receives: Member::new(POST, Face::Left),
            },
        ));
    });
    assert_eq!(same_number, ModelError::DuplicateJoint(JointId::new(1)));

    // The same two parts the other way round are still the same two.
    let same_pair = refused(|contents| {
        *contents = three_parts();
        contents.joints.push(joint(1, rail_on_leg()));
        contents.joints.push(joint(
            2,
            Meeting::Butt {
                meets: Member::new(LEG, Face::Bottom),
                receives: Member::new(RAIL, Face::Left),
            },
        ));
    });
    assert_eq!(
        same_pair,
        ModelError::AlreadyJoined {
            one: LEG,
            other: RAIL,
            by: JointId::new(1)
        }
    );
    assert_eq!(
        same_pair.to_string(),
        "part 2 and part 1 are already joined, by joint 1"
    );
}

/// The joint between the rail and the post, as joint 2.
fn rail_on_post() -> Joint {
    joint(
        2,
        Meeting::Butt {
            meets: Member::new(RAIL, Face::Bottom),
            receives: Member::new(POST, Face::Left),
        },
    )
}

#[test]
fn adding_and_removing_a_joint_undo_each_other() {
    let before = joined();
    let mut document = before.clone();

    let undo_add = document
        .apply(Command::add_joint(&before, rail_on_post()))
        .unwrap();
    assert_eq!(undo_add, Command::RemoveJoint(JointId::new(2)));
    assert_eq!(document.joints().len(), 2);
    assert_eq!(document.joints()[1], rail_on_post());

    let undo_remove = document.apply(undo_add).unwrap();
    assert_eq!(document, before);
    assert_eq!(
        undo_remove,
        Command::AddJoint {
            joint: rail_on_post(),
            at: 1
        }
    );

    // Removing the first of two and undoing puts it back in its place.
    document.apply(undo_remove).unwrap();
    let two = document.clone();
    let back = document
        .apply(Command::RemoveJoint(JointId::new(1)))
        .unwrap();
    assert_eq!(document.joints(), [rail_on_post()]);
    document.apply(back).unwrap();
    assert_eq!(document, two);
}

#[test]
fn a_joint_that_is_not_in_order_is_not_added_and_nothing_changes() {
    let before = joined();
    let refusals = [
        (
            Command::add_joint(&before, joint(1, rail_on_post().meeting)),
            ModelError::DuplicateJoint(JointId::new(1)),
        ),
        (
            Command::add_joint(&before, joint(2, rail_on_leg())),
            ModelError::AlreadyJoined {
                one: RAIL,
                other: LEG,
                by: JointId::new(1),
            },
        ),
        (
            Command::AddJoint {
                joint: rail_on_post(),
                at: 2,
            },
            ModelError::BadIndex { index: 2, len: 1 },
        ),
        (
            Command::RemoveJoint(JointId::new(7)),
            ModelError::NoSuchJoint(JointId::new(7)),
        ),
        (
            Command::ReplaceJoint(joint(7, rail_on_leg())),
            ModelError::NoSuchJoint(JointId::new(7)),
        ),
    ];
    for (command, refusal) in refusals {
        let mut document = before.clone();
        assert_eq!(document.apply(command.clone()), Err(refusal), "{command:?}");
        assert_eq!(document, before);
    }
}

#[test]
fn replacing_a_joint_changes_it_in_place_and_undoes() {
    let before = joined();
    let mut document = before.clone();
    let longer = joint(1, rail_on_leg()).with_setting("length", Some(Value::Length(mm(60))));

    let undo = document
        .apply(Command::ReplaceJoint(longer.clone()))
        .unwrap();
    assert_eq!(document.joints(), [longer]);
    assert_eq!(undo, Command::ReplaceJoint(joint(1, rail_on_leg())));
    document.apply(undo).unwrap();
    assert_eq!(document, before);

    // A joint may be replaced by one between the same parts the other way
    // round, and by one that joins another part.
    let swapped = joint(
        1,
        Meeting::Butt {
            meets: Member::new(LEG, Face::Bottom),
            receives: Member::new(RAIL, Face::Left),
        },
    );
    document.apply(Command::ReplaceJoint(swapped)).unwrap();
    document
        .apply(Command::ReplaceJoint(joint(1, rail_on_post().meeting)))
        .unwrap();
    assert!(document.joint_between(RAIL, POST).is_some());
    assert!(document.joint_between(RAIL, LEG).is_none());
}

#[test]
fn a_joint_is_not_replaced_by_one_that_another_joint_already_is() {
    let mut document = joined();
    document
        .apply(Command::add_joint(&joined(), rail_on_post()))
        .unwrap();
    let before = document.clone();
    // Joint 2 made to join the rail and the leg, which joint 1 joins.
    let refusal = document.apply(Command::ReplaceJoint(joint(2, rail_on_leg())));
    assert_eq!(
        refusal,
        Err(ModelError::AlreadyJoined {
            one: RAIL,
            other: LEG,
            by: JointId::new(1)
        })
    );
    assert_eq!(document, before);
    let unsound = joint(
        2,
        Meeting::Splice {
            one: Member::new(RAIL, Face::Left),
            other: Member::new(POST, Face::Top),
        },
    );
    assert_eq!(
        document.apply(Command::ReplaceJoint(unsound)),
        Err(bad(2, JointFault::WrongFace))
    );
    assert_eq!(document, before);
}

#[test]
fn a_joined_part_is_removed_only_together_with_its_joints() {
    let mut document = joined();
    document
        .apply(Command::add_joint(&joined(), rail_on_post()))
        .unwrap();
    let before = document.clone();

    let refusal = document.apply(Command::RemovePart(LEG));
    assert_eq!(
        refusal,
        Err(ModelError::PartJoined {
            part: LEG,
            joint: JointId::new(1)
        })
    );
    assert_eq!(
        refusal.unwrap_err().to_string(),
        "part 2 cannot be removed while joint 1 joins it"
    );
    assert_eq!(document, before);

    // Removing the leg takes joint 1 with it and leaves joint 2.
    let undo = document
        .apply(Command::remove_parts(&before, &[LEG]))
        .unwrap();
    assert!(document.part(LEG).is_none());
    assert_eq!(document.joints(), [rail_on_post()]);
    document.apply(undo).unwrap();
    assert_eq!(document, before);

    // Removing the rail takes both joints, each once.
    let undo = document
        .apply(Command::remove_parts(&before, &[RAIL, LEG]))
        .unwrap();
    assert!(document.joints().is_empty());
    assert_eq!(document.parts().len(), 1);
    document.apply(undo).unwrap();
    assert_eq!(document, before);

    // A part with no joint is removed as before.
    let mut plain = Document::new(three_parts()).unwrap();
    plain
        .apply(Command::remove_parts(&plain.clone(), &[POST]))
        .unwrap();
    assert!(plain.part(POST).is_none());
}

/// A joint cuts both its parts, so it is held by a lock on either.
#[test]
fn a_locked_layer_holds_the_joints_of_its_parts() {
    let lock = |document: &mut Document, layer, locked| {
        document
            .apply(Command::SetLocked { layer, locked })
            .unwrap();
    };
    let refusal = Err(locked_layer(TOP, "Top"));

    // The post is in the layer Top. Nothing joins it yet.
    let mut document = joined();
    lock(&mut document, TOP, true);
    let before = document.clone();
    assert_eq!(
        document.apply(Command::add_joint(&before, rail_on_post())),
        refusal
    );
    // A joint between two free parts is not held by another layer's lock.
    let longer = joint(1, rail_on_leg()).with_setting("length", Some(Value::Length(mm(60))));
    document.apply(Command::ReplaceJoint(longer)).unwrap();
    // But it cannot be moved onto the locked part.
    let held = document.clone();
    assert_eq!(
        document.apply(Command::ReplaceJoint(joint(1, rail_on_post().meeting))),
        refusal
    );
    assert_eq!(document, held);

    // With a joint on the post, and the post then locked, the joint can be
    // neither removed nor replaced, and its parts cannot be removed.
    let mut document = joined();
    document
        .apply(Command::add_joint(&joined(), rail_on_post()))
        .unwrap();
    lock(&mut document, TOP, true);
    let before = document.clone();
    assert_eq!(
        document.apply(Command::RemoveJoint(JointId::new(2))),
        refusal
    );
    assert_eq!(
        document.apply(Command::ReplaceJoint(
            rail_on_post().with_setting("depth", Some(Value::Length(mm(5))))
        )),
        refusal
    );
    assert_eq!(
        document.apply(Command::remove_parts(&before, &[RAIL])),
        refusal
    );
    assert_eq!(document, before);

    // Unlocked, all of it goes through.
    lock(&mut document, TOP, false);
    document
        .apply(Command::remove_parts(&document.clone(), &[RAIL]))
        .unwrap();
    assert!(document.joints().is_empty());
}

#[test]
fn a_joint_is_one_step_in_the_history() {
    let mut editor = Editor::new(Document::new(three_parts()).unwrap());
    let empty = editor.document().clone();
    let add = Command::add_joint(editor.document(), joint(1, rail_on_leg()));
    assert_eq!(editor.run("Join", add), Ok(true));
    let with_joint = editor.state();

    let same = Command::ReplaceJoint(joint(1, rail_on_leg()));
    assert_eq!(editor.run("Change joint", same), Ok(false));
    assert_eq!(editor.state(), with_joint);

    let remove = Command::remove_parts(editor.document(), &[LEG]);
    assert_eq!(editor.run("Delete", remove), Ok(true));
    assert!(editor.document().joints().is_empty());

    assert_eq!(editor.undo(), Ok(Some("Delete".to_owned())));
    assert_eq!(editor.state(), with_joint);
    assert_eq!(editor.document().joints().len(), 1);
    assert_eq!(editor.undo(), Ok(Some("Join".to_owned())));
    assert_eq!(editor.document(), &empty);
    assert_eq!(editor.redo(), Ok(Some("Join".to_owned())));
    assert_eq!(editor.redo(), Ok(Some("Delete".to_owned())));
    assert!(editor.document().part(LEG).is_none());
}

/// The frame layer's name, used by the helpers of the parent module.
#[test]
fn the_three_parts_are_in_two_layers() {
    let document = Document::new(three_parts()).unwrap();
    assert_eq!(document.part(RAIL).unwrap().layer, FRAME);
    assert_eq!(document.part(POST).unwrap().layer, TOP);
}
