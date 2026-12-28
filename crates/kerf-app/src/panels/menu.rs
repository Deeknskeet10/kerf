// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The menu bar: File, Edit, View and Project. The View menu also chooses
//! what the middle of the window shows, as its tabs do.
//!
//! Every entry is one [`Action`], the same one its shortcut asks for. Undo
//! and Redo say what they would undo and do again. The Project menu holds
//! what is set once for the whole project: the wood a new part gets.

use eframe::egui;
use kerf_core::units::show;
use kerf_core::{Length, Units};

use crate::action::{Action, Actions};
use crate::session::Session;
use crate::shop::{Page, Saved};
use crate::shortcuts;

/// The Undo entry when there is nothing to undo.
pub const UNDO: &str = "Undo";
/// The Redo entry when there is nothing to do again.
pub const REDO: &str = "Redo";
/// The entry that copies the selected parts.
pub const DUPLICATE: &str = "Duplicate";
/// The entry that opens the chooser of joints for the two selected parts.
pub const JOIN: &str = "Join\u{2026}";
/// The entry that removes the current joint and leaves its parts.
pub const REMOVE_JOINT: &str = "Remove joint";
/// What the Delete entry says while a joint is current.
pub const DELETE_JOINT: &str = "Delete the joint";
/// The entry that grows the selection through joints.
pub const SELECT_JOINED: &str = "Select everything joined";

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

/// The menu that holds what is set for the whole project.
pub const PROJECT: &str = "Project";
/// The heading over the choice of the wood a new part gets.
pub const DEFAULT_WOOD: &str = "Wood for new parts";
/// What stands under that heading: what the choice does, by the model's
/// rule for the wood of a new part.
pub const DEFAULT_WOOD_RULE: &str = "A new part is made of this wood if its stock is sold in it, \
                                     and otherwise of the first wood its stock is sold in. Parts \
                                     already in the project keep their wood.";

/// How wide the Project menu is, in points: room for its rule on four
/// lines.
const PROJECT_WIDTH: f32 = 260.0;
/// How much of the window's height is left clear round the list of woods,
/// in points: the menu bar, the heading, the wood in use and the rule above
/// it, and the status line below.
const ROUND_THE_WOODS: f32 = 200.0;

/// The name of a wood in that choice, for a screen reader and for a test.
#[must_use]
pub fn default_wood_entry(wood: &str) -> String {
    format!("{DEFAULT_WOOD}: {wood}")
}

/// The line under the heading that names the wood in use. The list below
/// it may be longer than the window is tall, and the wood in use may then
/// be out of sight in it.
#[must_use]
pub fn default_wood_now(session: &Session) -> String {
    format!("Now: {}", default_wood_name(session))
}

/// What the status line says once the wood for new parts is set.
#[must_use]
pub fn default_wood_said(session: &Session) -> String {
    format!(
        "New parts are {}, where their stock is sold in it.",
        default_wood_name(session)
    )
}

/// The name of the wood a new part gets.
fn default_wood_name(session: &Session) -> String {
    let id = session.document().default_species();
    session
        .wood(id)
        .map_or_else(|| id.to_string(), |species| species.name.clone())
}

/// The Project menu: the wood a new part gets. The wood in use is named
/// under the heading. Every wood is a round button, and the one in use
/// holds a dot: which it is, is told by its name and by a shape, and not by
/// a colour.
fn project_menu(ui: &mut egui::Ui, session: &Session, actions: &mut Actions) {
    ui.set_width(PROJECT_WIDTH);
    let room = (ui.ctx().content_rect().height() - ROUND_THE_WOODS).max(80.0);
    // A menu is given a height to start from, which is less than the list
    // of woods needs. It may have what the window has.
    ui.set_max_height(room + ROUND_THE_WOODS);
    // A menu spreads its entries to its full width. Words set that way
    // stand apart: these are set as a paragraph is.
    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.strong(DEFAULT_WOOD);
        ui.label(default_wood_now(session));
        ui.add(egui::Label::new(egui::RichText::new(DEFAULT_WOOD_RULE).weak()).wrap());
    });
    ui.add_space(2.0);
    let now = session.document().default_species();
    egui::ScrollArea::vertical()
        .id_salt("kerf wood for new parts")
        .max_height(room)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for species in session.all_woods() {
                let chosen = species.id == *now;
                let choice = ui
                    .radio(chosen, &species.name)
                    .accessible_name(default_wood_entry(&species.name));
                if choice.clicked() {
                    actions.push(Action::SetDefaultWood(species.id.clone()));
                    ui.close();
                }
            }
        });
}

/// The File menu's entry that holds the files Kerf writes for other
/// programs.
pub const EXPORT: &str = "Export";

/// The Export entry that saves `saved`: `Cut list as CSV…`, `Lists as
/// PDF…`, `Model as 3MF…`.
#[must_use]
pub fn export_entry(saved: Saved) -> String {
    let what = match saved {
        Saved::CutList => kerf_io::shop::words::CUT_LIST,
        Saved::ShoppingList => kerf_io::shop::words::SHOPPING_LIST,
        Saved::Lists => "Lists",
        Saved::ThreeMf | Saved::Stl => "Model",
    };
    format!("{what} as {}\u{2026}", saved.kind())
}

/// Draws the menu bar. `page` is what the middle of the window shows.
pub fn show_bar(ui: &mut egui::Ui, session: &Session, page: Page, actions: &mut Actions) {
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
            ui.menu_button(EXPORT, |ui| {
                for saved in Saved::ALL {
                    // The lists for a spreadsheet, the lists for printing,
                    // and the model, each a group of its own.
                    if matches!(saved, Saved::Lists | Saved::ThreeMf) {
                        ui.separator();
                    }
                    entry(
                        ui,
                        &export_entry(saved),
                        None,
                        true,
                        Action::SaveList(saved),
                        actions,
                    );
                }
            });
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
            // With a joint current, Delete takes the joint and leaves its
            // parts: the entry says which it will do.
            let delete = if session.current_joint().is_some() {
                DELETE_JOINT
            } else {
                "Delete"
            };
            entry(
                ui,
                delete,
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
            ui.separator();
            entry(
                ui,
                JOIN,
                Some(&shortcuts::JOIN),
                session.selection().len() == 2,
                Action::OpenJoin,
                actions,
            );
            match session.current_joint() {
                Some(joint) => entry(
                    ui,
                    REMOVE_JOINT,
                    None,
                    true,
                    Action::RemoveJoint(joint),
                    actions,
                ),
                None => {
                    ui.add_enabled(false, egui::Button::new(REMOVE_JOINT))
                        .on_disabled_hover_text("Click a joint's mark first.");
                }
            }
            entry(
                ui,
                SELECT_JOINED,
                Some(&shortcuts::SELECT_JOINED),
                some_selected && !session.document().joints().is_empty(),
                Action::SelectJoined,
                actions,
            );
            ui.separator();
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
            for each in Page::ALL {
                if ui.radio(page == each, each.name()).clicked() {
                    if page != each {
                        actions.push(Action::ShowPage(each));
                    }
                    ui.close();
                }
            }
            ui.separator();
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

        ui.menu_button(PROJECT, |ui| project_menu(ui, session, actions));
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
