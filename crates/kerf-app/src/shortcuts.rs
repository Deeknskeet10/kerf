// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The keyboard shortcuts, each named once.
//!
//! The menus show a shortcut beside its entry and [`take`] turns the key
//! into the entry's own [`Action`], so a shortcut and its entry cannot do
//! different things.
//!
//! No shortcut but Save and Save As acts on the project while a text field
//! has the keyboard: there Delete removes a letter, Ctrl+A selects the text
//! and Ctrl+Z undoes the typing. The app does not call [`take`] then.
//!
//! Save and Save As mean nothing else in a field, and a save that does not
//! happen is work that can be lost. So [`take_save`] is asked whenever no
//! dialog is open: in a field, and in the middle of a drag in the view.

use eframe::egui::{Context, Key, KeyboardShortcut, Modifiers};
use kerf_core::Axis;

use crate::action::{Action, Actions};

const CTRL: Modifiers = Modifiers::COMMAND;
const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);

/// File, New.
pub const NEW: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::N);
/// File, Open.
pub const OPEN: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::O);
/// File, Save.
pub const SAVE: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::S);
/// File, Save As.
pub const SAVE_AS: KeyboardShortcut = KeyboardShortcut::new(CTRL_SHIFT, Key::S);
/// Edit, Undo.
pub const UNDO: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::Z);
/// Edit, Redo.
pub const REDO: KeyboardShortcut = KeyboardShortcut::new(CTRL_SHIFT, Key::Z);
/// Edit, Redo, as some keyboards have it.
pub const REDO_TOO: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::Y);
/// Edit, Delete.
pub const DELETE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Delete);
/// Edit, Select all.
pub const SELECT_ALL: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::A);
/// Edit, Select the next part.
pub const SELECT_NEXT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::PageDown);
/// Edit, Select the part before.
pub const SELECT_BEFORE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::PageUp);
/// Edit, Add the next part to the selection: the keyboard's Shift-click.
pub const ADD_NEXT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::SHIFT, Key::PageDown);
/// Edit, Add the part before to the selection.
pub const ADD_BEFORE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::SHIFT, Key::PageUp);
/// Edit, Duplicate.
pub const DUPLICATE: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::D);
/// Edit, Join: the chooser for the two selected parts.
pub const JOIN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::J);
/// Edit, Select everything joined.
pub const SELECT_JOINED: KeyboardShortcut = KeyboardShortcut::new(Modifiers::SHIFT, Key::J);
/// A quarter turn of the selected parts about each world axis: the axis's
/// own letter. With Shift it is the quarter turn back.
pub const TURN: [(Axis, KeyboardShortcut, KeyboardShortcut); 3] = [
    (
        Axis::X,
        KeyboardShortcut::new(Modifiers::NONE, Key::X),
        KeyboardShortcut::new(Modifiers::SHIFT, Key::X),
    ),
    (
        Axis::Y,
        KeyboardShortcut::new(Modifiers::NONE, Key::Y),
        KeyboardShortcut::new(Modifiers::SHIFT, Key::Y),
    ),
    (
        Axis::Z,
        KeyboardShortcut::new(Modifiers::NONE, Key::Z),
        KeyboardShortcut::new(Modifiers::SHIFT, Key::Z),
    ),
];
/// View, Frame all. The 3D view takes this key itself.
pub const FRAME_ALL: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Home);
/// View, Zoom in. The 3D view takes this key itself.
pub const ZOOM_IN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Plus);
/// View, Zoom out. The 3D view takes this key itself.
pub const ZOOM_OUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Minus);

/// The shortcuts that act on the project while no text is being typed and
/// nothing is being dragged, each with what it asks for.
///
/// egui matches a shortcut even when more modifiers are held than it names,
/// so one that names Shift comes before the same key without it.
const ALL: [(KeyboardShortcut, Action); 14] = [
    (NEW, Action::New),
    (OPEN, Action::Open),
    (REDO, Action::Redo),
    (REDO_TOO, Action::Redo),
    (UNDO, Action::Undo),
    (SELECT_ALL, Action::SelectAll),
    (DUPLICATE, Action::Duplicate),
    (DELETE, Action::DeleteSelected),
    (SELECT_JOINED, Action::SelectJoined),
    (JOIN, Action::OpenJoin),
    (
        ADD_NEXT,
        Action::SelectNeighbour {
            forward: true,
            adding: true,
        },
    ),
    (
        ADD_BEFORE,
        Action::SelectNeighbour {
            forward: false,
            adding: true,
        },
    ),
    (
        SELECT_NEXT,
        Action::SelectNeighbour {
            forward: true,
            adding: false,
        },
    ),
    (
        SELECT_BEFORE,
        Action::SelectNeighbour {
            forward: false,
            adding: false,
        },
    ),
];

/// Save or Save As, if its shortcut was pressed in this frame. The key is
/// used up. Save As is tried first: egui matches Ctrl+S when Shift is held
/// as well.
#[must_use]
pub fn take_save(ctx: &Context) -> Option<Action> {
    [(SAVE_AS, Action::SaveAs), (SAVE, Action::Save)]
        .into_iter()
        .find_map(|(shortcut, action)| {
            ctx.input_mut(|input| input.consume_shortcut(&shortcut))
                .then_some(action)
        })
}

/// Turns the other shortcuts pressed in this frame into what they ask for.
/// Each key is used up, so that no widget acts on it as well.
pub fn take(ctx: &Context, actions: &mut Actions) {
    for (shortcut, action) in ALL {
        if ctx.input_mut(|input| input.consume_shortcut(&shortcut)) {
            actions.push(action);
        }
    }
    // After the list above, which has used up Ctrl+Z and Ctrl+Y: a letter
    // alone does not match a key pressed with Ctrl. The turn back is tried
    // first, because a letter alone also matches the letter with Shift.
    for (axis, turn, turn_back) in TURN {
        if ctx.input_mut(|input| input.consume_shortcut(&turn_back)) {
            actions.push(Action::QuarterTurn(axis, -1));
        }
        if ctx.input_mut(|input| input.consume_shortcut(&turn)) {
            actions.push(Action::QuarterTurn(axis, 1));
        }
    }
}

/// The turn key for an axis and the key for the turn back.
#[must_use]
pub fn turn_keys(about: Axis) -> (KeyboardShortcut, KeyboardShortcut) {
    let (_, turn, turn_back) = match about {
        Axis::X => TURN[0],
        Axis::Y => TURN[1],
        Axis::Z => TURN[2],
    };
    (turn, turn_back)
}
