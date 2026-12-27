// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The menu bar: File, Edit and View.
//!
//! Every entry is one [`Action`], the same one its shortcut asks for. Undo
//! and Redo say what they would undo and do again.

use eframe::egui;
use kerf_core::units::show;
use kerf_core::{Length, Units};

use crate::action::{Action, Actions};
use crate::session::Session;
use crate::shortcuts;

/// The Undo entry when there is nothing to undo.
pub const UNDO: &str = "Undo";
/// The Redo entry when there is nothing to do again.
pub const REDO: &str = "Redo";
/// The entry that copies the selected parts.
pub const DUPLICATE: &str = "Duplicate";

/// The Undo entry for a step with this label.
#[must_use]
pub fn undo_entry(label: &str) -> String {
    format!("{UNDO}: {label}")
}

/// The Redo entry for a step with this label.
#[must_use]
pub fn redo_entry(label: &str) -> String {
    format!("{REDO}: {label}")
}

/// The name of a units setting in the View menu, with a length written its
/// way so that the choice shows what it does: 28 1/2 inches, which every
/// setting writes exactly.
#[must_use]
pub fn units_entry(units: Units) -> String {
    let name = match units {
        Units::FractionalInches => "Fractional inches",
        Units::DecimalInches => "Decimal inches",
        Units::Millimetres => "Millimetres",
    };
    // 57 half inches. A length for show, not the size of anything.
    let example = Length::from_nm(57 * (Length::NM_PER_INCH / 2));
    format!("{name}, as in {}", show(example, units))
}

/// Draws the menu bar.
pub fn show_bar(ui: &mut egui::Ui, session: &Session, actions: &mut Actions) {
    egui::MenuBar::new().ui(ui, |ui| {
        ui.menu_button("File", |ui| {
            entry(ui, "New", Some(&shortcuts::NEW), true, Action::New, actions);
            entry(
                ui,
                "Open\u{2026}",
                Some(&shortcuts::OPEN),
                true,
                Action::Open,
                actions,
            );
            ui.separator();
            entry(
                ui,
                "Save",
                Some(&shortcuts::SAVE),
                true,
                Action::Save,
                actions,
            );
            entry(
                ui,
                "Save As\u{2026}",
                Some(&shortcuts::SAVE_AS),
                true,
                Action::SaveAs,
                actions,
            );
            ui.separator();
            entry(ui, "Quit", None, true, Action::Quit, actions);
        });

        ui.menu_button("Edit", |ui| {
            let undo = session
                .undo_label()
                .map_or_else(|| UNDO.to_owned(), undo_entry);
            entry(
                ui,
                &undo,
                Some(&shortcuts::UNDO),
                session.undo_label().is_some(),
                Action::Undo,
                actions,
            );
            let redo = session
                .redo_label()
                .map_or_else(|| REDO.to_owned(), redo_entry);
            entry(
                ui,
                &redo,
                Some(&shortcuts::REDO),
                session.redo_label().is_some(),
                Action::Redo,
                actions,
            );
            ui.separator();
            let some_selected = !session.selection().is_empty();
            let some_parts = !session.document().parts().is_empty();
            entry(
                ui,
                DUPLICATE,
                Some(&shortcuts::DUPLICATE),
                some_selected,
                Action::Duplicate,
                actions,
            );
            entry(
                ui,
                "Delete",
                Some(&shortcuts::DELETE),
                some_selected,
                Action::DeleteSelected,
                actions,
            );
            entry(
                ui,
                "Select all",
                Some(&shortcuts::SELECT_ALL),
                some_parts,
                Action::SelectAll,
                actions,
            );
            // The keyboard's way to pick parts: one at a time, and one more.
            for (text, shortcut, forward, adding) in [
                ("Select the next part", &shortcuts::SELECT_NEXT, true, false),
                (
                    "Select the part before",
                    &shortcuts::SELECT_BEFORE,
                    false,
                    false,
                ),
                ("Select the next part too", &shortcuts::ADD_NEXT, true, true),
                (
                    "Select the part before too",
                    &shortcuts::ADD_BEFORE,
                    false,
                    true,
                ),
            ] {
                entry(
                    ui,
                    text,
                    Some(shortcut),
                    some_parts,
                    Action::SelectNeighbour { forward, adding },
                    actions,
                );
            }
        });

        ui.menu_button("View", |ui| {
            let now = session.document().units();
            for units in Units::ALL {
                if ui.radio(now == units, units_entry(units)).clicked() {
                    actions.push(Action::SetUnits(units));
                    ui.close();
                }
            }
            ui.separator();
            entry(
                ui,
                "Frame all",
                Some(&shortcuts::FRAME_ALL),
                true,
                Action::FrameAll,
                actions,
            );
            entry(
                ui,
                "Zoom in",
                Some(&shortcuts::ZOOM_IN),
                true,
                Action::ZoomIn,
                actions,
            );
            entry(
                ui,
                "Zoom out",
                Some(&shortcuts::ZOOM_OUT),
                true,
                Action::ZoomOut,
                actions,
            );
        });
    });
}

/// One entry of a menu, with its shortcut beside it.
fn entry(
    ui: &mut egui::Ui,
    text: &str,
    shortcut: Option<&egui::KeyboardShortcut>,
    enabled: bool,
    action: Action,
    actions: &mut Actions,
) {
    let mut button = egui::Button::new(text);
    if let Some(shortcut) = shortcut {
        button = button.shortcut_text(ui.ctx().format_shortcut(shortcut));
    }
    if ui.add_enabled(enabled, button).clicked() {
        actions.push(action);
        ui.close();
    }
}
