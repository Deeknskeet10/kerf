// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The layers: one block for each, in the user's order.
//!
//! A layer has a name that is typed, a mark for the one new parts go to, a
//! three-way choice between shown, ghost and hidden, a lock, and how many
//! parts it holds, with a button that selects them. Each of those is a word
//! or a filled dot as well as a colour. A layer is for showing and hiding
//! only: nothing here changes a part.

use eframe::egui;
use kerf_core::{Layer, LayerId, Visibility};

use crate::action::{Action, Actions};
use crate::fields::{FieldKey, Fields, Named, show_problem};
use crate::offers::{self, Now};
use crate::panels::context;
use crate::session::{Session, Shift};

/// How much room the count of parts is given beside a layer's name, in
/// points.
const COUNT_ROOM: f32 = 64.0;
/// How much room the Up and Down buttons are given on the same line.
const MOVE_ROOM: f32 = 98.0;

/// The button that adds a layer.
pub const ADD: &str = "Add layer";

/// The three ways a layer can be seen, each with its word.
pub const WAYS: [(Visibility, &str); 3] = [
    (Visibility::Shown, "Shown"),
    (Visibility::Ghosted, "Ghost"),
    (Visibility::Hidden, "Hidden"),
];

/// The name of a layer's name field, for a screen reader and for a test.
#[must_use]
pub fn name_field(layer: &Layer) -> String {
    format!("Name of {}", layer.name)
}

/// The name of the mark that makes a layer the one new parts go to.
#[must_use]
pub fn current_mark(layer: &Layer) -> String {
    format!("New parts go to {}", layer.name)
}

/// The name of one of a layer's three ways of being seen.
#[must_use]
pub fn way_choice(layer: &Layer, word: &str) -> String {
    format!("{}: {word}", layer.name)
}

/// The name of a layer's lock.
#[must_use]
pub fn lock(layer: &Layer) -> String {
    format!("{}: locked", layer.name)
}

/// The name of one of a layer's buttons: "Up", "Down" or "Remove".
#[must_use]
pub fn button(layer: &Layer, word: &str) -> String {
    format!("{}: {word}", layer.name)
}

/// How many parts a layer holds, in words.
#[must_use]
pub fn count(parts: usize) -> String {
    match parts {
        0 => "no parts".to_owned(),
        1 => "1 part".to_owned(),
        many => format!("{many} parts"),
    }
}

/// The words beside the mark of the layer new parts go to.
const CURRENT_MARK: &str = "New parts go here";
/// The word on the button that removes a layer.
const REMOVE: &str = "Remove";
/// The word on the button that selects a layer's parts.
pub const SELECT_PARTS: &str = "Select parts";
/// What that button says when the pointer rests on it.
const SELECT_PARTS_HINT: &str = "Selects the parts in this layer and no others. What you then \
                                 change in Properties, such as the wood, is changed for all of \
                                 them in one step.";
/// Why the button takes no click on a layer with no parts.
const NO_PARTS_TO_SELECT: &str = "This layer holds no parts.";
/// Why it takes no click on a layer that is not shown.
const NOT_SHOWN_TO_SELECT: &str = "The parts of a layer that is hidden or a ghost cannot be \
                                   picked. Choose Shown first.";

/// What the status line says once a layer's parts are selected.
#[must_use]
pub fn selected_said(session: &Session, layer: LayerId) -> String {
    let name = session
        .document()
        .layer(layer)
        .map_or_else(|| layer.to_string(), |layer| layer.name.clone());
    match session.selection().len() {
        0 => format!("No part of {name} can be picked."),
        1 => format!("The 1 part of {name} is selected."),
        many => format!("The {many} parts of {name} are selected."),
    }
}

/// Draws the panel.
pub fn show_panel(ui: &mut egui::Ui, now: &Now<'_>, fields: &mut Fields, actions: &mut Actions) {
    let session = now.session;
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.heading("Layers");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(ADD).clicked() {
                actions.push(Action::AddLayer);
            }
        });
    });
    ui.add_space(2.0);
    let document = session.document();
    let last = document.layers().len().saturating_sub(1);
    egui::ScrollArea::vertical()
        .id_salt("kerf layers list")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (place, layer) in document.layers().iter().enumerate() {
                let holds = document.parts_in(layer.id).count();
                let is_current = session.current_layer() == layer.id;
                let block = egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    one_layer(
                        ui,
                        layer,
                        Facts {
                            holds,
                            is_current,
                            is_first: place == 0,
                            is_last: place == last,
                        },
                        fields,
                        actions,
                    );
                });
                // A right click anywhere on the block offers what its
                // widgets do, and adding its parts to the selection.
                block.response.container_context_menu(|ui| {
                    offers::menu_list(ui, &context::layer_list(layer.id), now, actions);
                });
            }
        });
}

/// What the panel shows of a layer beyond what the layer itself holds.
#[derive(Debug, Clone, Copy)]
struct Facts {
    /// How many parts are in it.
    holds: usize,
    /// Whether new parts go to it.
    is_current: bool,
    is_first: bool,
    is_last: bool,
}

/// One layer's block.
fn one_layer(
    ui: &mut egui::Ui,
    layer: &Layer,
    facts: Facts,
    fields: &mut Fields,
    actions: &mut Actions,
) {
    let mut press = |ui: &mut egui::Ui, word: &str, enabled: bool, action: Action| {
        let pressed = ui
            .add_enabled(enabled, egui::Button::new(word).small())
            .accessible_name(button(layer, word));
        if pressed.clicked() {
            actions.push(action);
        }
    };

    // The name and the count, with the two buttons that move the layer in
    // the list at the right.
    let key = FieldKey::LayerName(layer.id);
    let mut renamed = None;
    ui.horizontal(|ui| {
        // The name takes the room the rest leave. No label is drawn beside
        // it: what the field shows is the layer's name.
        let room = (ui.available_width() - COUNT_ROOM - MOVE_ROOM).max(60.0);
        let name = name_field(layer);
        renamed = fields.text(ui, key, &layer.name, Named::As(&name), room);
        ui.label(count(facts.holds));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            press(
                ui,
                "Down",
                !facts.is_last,
                Action::MoveLayer(layer.id, Shift::Down),
            );
            press(
                ui,
                "Up",
                !facts.is_first,
                Action::MoveLayer(layer.id, Shift::Up),
            );
        });
    });

    // How it is seen, and whether it is locked.
    let mut seen = None;
    let mut locked = layer.locked;
    let mut lock_changed = false;
    ui.horizontal(|ui| {
        for (way, word) in WAYS {
            let choice = ui
                .radio(layer.visibility == way, word)
                .accessible_name(way_choice(layer, word));
            if choice.clicked() {
                seen = Some(way);
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            lock_changed = ui
                .checkbox(&mut locked, "Locked")
                .accessible_name(lock(layer))
                .changed();
        });
    });

    // Whether new parts go to it, the button that selects its parts, and
    // the button that removes it: on one line where the panel is wide
    // enough for the three, and otherwise the two buttons on a line of
    // their own, so that none is drawn over another.
    let one_line = {
        let font = egui::TextStyle::Button.resolve(ui.style());
        let wide = |words: &str| {
            ui.painter()
                .layout_no_wrap(words.to_owned(), font.clone(), egui::Color32::PLACEHOLDER)
                .size()
                .x
        };
        let spacing = ui.spacing();
        let needed = spacing.icon_width
            + spacing.icon_spacing
            + wide(CURRENT_MARK)
            + wide(SELECT_PARTS)
            + wide(REMOVE)
            + 4.0 * spacing.button_padding.x
            + 2.0 * spacing.item_spacing.x;
        ui.available_width() >= needed
    };
    let current = |ui: &mut egui::Ui| {
        ui.radio(facts.is_current, CURRENT_MARK)
            .accessible_name(current_mark(layer))
            .clicked()
    };
    let mut buttons = |ui: &mut egui::Ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Whether a layer may be removed is the model's to say: one
            // that holds parts, or the last one, is refused in the model's
            // words.
            press(ui, REMOVE, true, Action::RemoveLayer(layer.id));
            let can_pick = facts.holds > 0 && layer.visibility == Visibility::Shown;
            ui.add_enabled(can_pick, egui::Button::new(SELECT_PARTS).small())
                .accessible_name(button(layer, SELECT_PARTS))
                .on_hover_text(SELECT_PARTS_HINT)
                .on_disabled_hover_text(if facts.holds == 0 {
                    NO_PARTS_TO_SELECT
                } else {
                    NOT_SHOWN_TO_SELECT
                })
                .clicked()
        })
        .inner
    };
    let (made_current, select) = if one_line {
        ui.horizontal(|ui| (current(ui), buttons(ui))).inner
    } else {
        (
            ui.horizontal(current).inner,
            ui.horizontal(&mut buttons).inner,
        )
    };

    if let Some(name) = renamed {
        actions.push_from(key, Action::RenameLayer(layer.id, name));
    }
    if let Some(way) = seen {
        actions.push(Action::SetVisibility(layer.id, way));
    }
    if lock_changed {
        actions.push(Action::SetLocked(layer.id, locked));
    }
    if made_current {
        actions.push(Action::MakeCurrent(layer.id));
    }
    if select {
        actions.push(Action::SelectLayer(layer.id));
    }
    show_problem(ui, fields, key);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_of_parts_reads_as_words() {
        assert_eq!(count(0), "no parts");
        assert_eq!(count(1), "1 part");
        assert_eq!(count(12), "12 parts");
    }
}
