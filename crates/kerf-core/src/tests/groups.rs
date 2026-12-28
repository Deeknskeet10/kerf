// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Groups in a document: a part's group, `SetGroup`, and the two helpers
//! (`docs/adr/0018-groups-and-what-the-view-leaves-out.md`).
//!
//! There is no record of a group. A number means something only by the
//! parts that carry it, so everything here is about parts.

use super::{FRAME, ONE, document, locked_layer, part, plank};
use crate::{Command, Document, Editor, GroupId, ModelError, PartId};

const TWO: PartId = PartId::new(2);
const THREE: PartId = PartId::new(3);

/// Part 1 from the shared document, then part 2 at the end and part 3
/// between them: the document's order is 1, 3, 2.
fn three_parts() -> Document {
    let mut document = document();
    document
        .apply(Command::add_part(&document, part(2, &plank())))
        .unwrap();
    document
        .apply(Command::AddPart {
            part: part(3, &plank()),
            at: 1,
        })
        .unwrap();
    document
}

fn group_of(document: &Document, part: PartId) -> Option<GroupId> {
    document.part(part).unwrap().group
}

fn members(document: &Document, group: GroupId) -> Vec<u64> {
    document
        .group_members(group)
        .map(|part| part.id.get())
        .collect()
}

/// A new part is in no group, so a document of new parts has no group,
/// and the first free number is 1.
#[test]
fn a_new_part_is_in_no_group() {
    let document = three_parts();
    for part in document.parts() {
        assert_eq!(part.group, None, "{}", part.id);
    }
    assert_eq!(document.next_group_id(), GroupId::new(1));
    assert!(members(&document, GroupId::new(1)).is_empty());
    assert_eq!(GroupId::new(7).to_string(), "group 7");
}

/// Putting a part in a group, and its undo: `SetGroup` with what the part
/// had. Taking it out again is the same command with `None`.
#[test]
fn a_part_is_put_in_a_group_and_taken_out() {
    let before = three_parts();
    let mut document = before.clone();
    let five = GroupId::new(5);
    let undo = document
        .apply(Command::SetGroup {
            part: ONE,
            group: Some(five),
        })
        .unwrap();
    assert_eq!(
        undo,
        Command::SetGroup {
            part: ONE,
            group: None
        }
    );
    assert_eq!(group_of(&document, ONE), Some(five));
    assert_eq!(group_of(&document, TWO), None);
    assert_eq!(members(&document, five), [1]);
    // One part carries 5, and the next free number is one past it.
    assert_eq!(document.next_group_id(), GroupId::new(6));
    // A document that holds a group could be opened from a file.
    assert_eq!(
        Document::new(document.contents().clone()),
        Ok(document.clone())
    );

    // Into another group: the undo puts it back in 5.
    let undo_move = document
        .apply(Command::SetGroup {
            part: ONE,
            group: Some(GroupId::new(2)),
        })
        .unwrap();
    assert_eq!(
        undo_move,
        Command::SetGroup {
            part: ONE,
            group: Some(five)
        }
    );
    document.apply(undo_move).unwrap();
    assert_eq!(group_of(&document, ONE), Some(five));

    document.apply(undo).unwrap();
    assert_eq!(document, before);
}

/// Refused, in the words the other part commands use, for a part that is
/// not in the document and for a part in a locked layer. The document is
/// unchanged.
#[test]
fn a_missing_part_or_a_locked_one_is_not_grouped() {
    let mut document = three_parts();
    let before = document.clone();
    let nine = PartId::new(9);
    assert_eq!(
        document.apply(Command::SetGroup {
            part: nine,
            group: Some(GroupId::new(1)),
        }),
        Err(ModelError::NoSuchPart(nine))
    );
    assert_eq!(document, before);

    document
        .apply(Command::SetLocked {
            layer: FRAME,
            locked: true,
        })
        .unwrap();
    let locked = document.clone();
    for group in [Some(GroupId::new(1)), None] {
        assert_eq!(
            document.apply(Command::SetGroup { part: ONE, group }),
            Err(locked_layer(FRAME, "Frame"))
        );
        assert_eq!(document, locked);
    }
}

/// Setting the group a part already has is allowed and changes nothing, as
/// setting a part's length to the length it has is: the document accepts
/// it and hands back the same command as its undo, and an editor does not
/// count it as a step.
#[test]
fn the_group_a_part_has_already_changes_nothing() {
    let mut document = three_parts();
    let before = document.clone();
    let same = Command::SetGroup {
        part: ONE,
        group: None,
    };
    assert_eq!(document.apply(same.clone()), Ok(same.clone()));
    assert_eq!(document, before);

    let mut editor = Editor::new(document);
    assert_eq!(editor.run("Ungroup", same), Ok(false));
    assert_eq!(editor.undo_label(), None);
}

/// Grouping three parts is one `All` that gives each the same new number,
/// and it is undone as one. The members come in the document's order,
/// 1, 3, 2, whatever order they were grouped in.
#[test]
fn three_parts_are_grouped_and_ungrouped_as_one_step() {
    let mut editor = Editor::new(three_parts());
    let before = editor.document().clone();
    let group = before.next_group_id();
    assert_eq!(group, GroupId::new(1));
    let grouping = Command::All(
        [TWO, THREE, ONE]
            .into_iter()
            .map(|part| Command::SetGroup {
                part,
                group: Some(group),
            })
            .collect(),
    );
    assert_eq!(editor.run("Group", grouping), Ok(true));
    let grouped = editor.document().clone();
    assert_eq!(members(&grouped, group), [1, 3, 2]);
    assert_eq!(grouped.next_group_id(), GroupId::new(2));
    assert!(members(&grouped, GroupId::new(2)).is_empty());

    // Ungrouping clears every member's number, as one step.
    let ungrouping = Command::All(
        grouped
            .group_members(group)
            .map(|part| Command::SetGroup {
                part: part.id,
                group: None,
            })
            .collect(),
    );
    assert_eq!(editor.run("Ungroup", ungrouping), Ok(true));
    assert_eq!(editor.document(), &before);

    editor.undo().unwrap();
    assert_eq!(editor.document(), &grouped);
    editor.undo().unwrap();
    assert_eq!(editor.document(), &before);
    assert_eq!(editor.undo_label(), None);
}

/// The next group number is found as the next part number is: one past the
/// highest a part carries, and when that is the largest number there is,
/// the lowest free one from 1. With parts in groups 1 and the largest, that
/// is 2.
#[test]
fn the_next_group_number_is_free_even_past_the_largest() {
    let mut document = three_parts();
    for (part, group) in [(ONE, 1), (THREE, u64::MAX)] {
        document
            .apply(Command::SetGroup {
                part,
                group: Some(GroupId::new(group)),
            })
            .unwrap();
    }
    assert_eq!(document.next_group_id(), GroupId::new(2));
}
