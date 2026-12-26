// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The properties of what is selected.
//!
//! With one part selected: its name, stock, wood and layer, its three
//! sizes, and where it is. Every size and place is a field that is typed
//! into. With several parts selected: how many, and the wood, the layer
//! and Delete for all of them at once, each as one step to undo.
//!
//! The panel reads what the model says and repeats it. Which woods a stock
//! is sold in, whether a side is the stock's or the part's own, and what a
//! size that differs from the stock means are all asked of the model.

use eframe::egui;
use kerf_core::{Axis, Document, LayerId, Part, PartId, Side, SpeciesId, Stock, size_notes};

use crate::action::{Action, Actions};
use crate::fields::{FieldKey, Fields, Named, show_problem};
use crate::panels::{library, row};
use crate::session::{Anchor, Session, SideSource, side_source};

/// The name of the field that holds a part's name.
pub const NAME: &str = "Name";
/// The name of the choice of wood.
pub const WOOD: &str = "Wood";
/// The name of the choice of layer.
pub const LAYER: &str = "Layer";
/// The name of the field that holds a part's length.
pub const LENGTH: &str = "Length";
/// The name of the field that holds a part's width.
pub const WIDTH: &str = "Width";
/// The name of the field that holds a part's thickness.
pub const THICKNESS: &str = "Thickness";
/// The names of the three fields that hold where a part is.
pub const POSITION: [(Axis, &str); 3] = [
    (Axis::X, "Position X"),
    (Axis::Y, "Position Y"),
    (Axis::Z, "Position Z"),
];
/// What the panel says when no part is selected.
pub const NOTHING_SELECTED: &str =
    "Nothing is selected. Click a part in the view, or add one from the library.";
/// What is shown in a choice when the selected parts differ.
pub const MIXED: &str = "Not all the same";

/// How wide a field is, in points.
const FIELD: f32 = 96.0;
/// How wide a choice is, in points.
const CHOICE: f32 = 190.0;

/// The name of the button that puts a side back to its stock's size.
#[must_use]
pub fn stock_size_button(side: Side) -> String {
    format!("Use the stock\u{2019}s {side}")
}

/// How many parts are selected, in words.
#[must_use]
pub fn count_heading(count: usize) -> String {
    format!("{count} parts selected")
}

/// The name of the button that removes the selected parts.
#[must_use]
pub fn delete_button(count: usize) -> String {
    if count == 1 {
        "Delete this part".to_owned()
    } else {
        format!("Delete these {count} parts")
    }
}

/// Draws the panel.
pub fn show_panel(
    ui: &mut egui::Ui,
    session: &Session,
    fields: &mut Fields,
    actions: &mut Actions,
) {
    ui.add_space(4.0);
    ui.heading("Properties");
    ui.add_space(2.0);
    let selection = session.selection();
    let mut selected = selection.iter().copied();
    match (selected.next(), selection.len()) {
        (None, _) => {
            ui.add(egui::Label::new(egui::RichText::new(NOTHING_SELECTED).weak()).wrap());
        }
        (Some(part), 1) => one_part(ui, session, part, fields, actions),
        (Some(_), count) => several_parts(ui, session, count, actions),
    }
}

/// The properties of one part.
fn one_part(
    ui: &mut egui::Ui,
    session: &Session,
    id: PartId,
    fields: &mut Fields,
    actions: &mut Actions,
) {
    let document = session.document();
    let (Some(part), Some(size)) = (document.part(id), document.size_of(id)) else {
        return;
    };
    let Some(stock) = document.stock(&part.stock) else {
        return;
    };
    let units = document.units();
    if document.layer(part.layer).is_some_and(|layer| layer.locked) {
        ui.add(
            egui::Label::new(
                "This part\u{2019}s layer is locked, so the part cannot be changed. Unlock the \
                 layer in the list below to change it.",
            )
            .wrap(),
        );
        ui.add_space(2.0);
    }

    let key = FieldKey::PartName(id);
    row(ui, NAME, |ui, label| {
        if let Some(name) = fields.text(ui, key, &part.name, Named::By(label), CHOICE) {
            actions.push_from(key, Action::RenamePart(id, name));
        }
    });
    show_problem(ui, fields, key);
    row(ui, "Stock", |ui, _| {
        ui.add(
            egui::Label::new(format!(
                "{}, {}",
                stock.name,
                library::section(stock, units)
            ))
            .truncate(),
        )
        .on_hover_text(&stock.source);
    });
    row(ui, WOOD, |ui, label| {
        wood_choice(ui, session, Some(&part.species), label, actions);
    });
    row(ui, LAYER, |ui, label| {
        layer_choice(ui, document, Some(part.layer), label, actions);
    });

    ui.separator();
    let key = FieldKey::Length(id);
    row(ui, LENGTH, |ui, label| {
        if let Some(length) = fields.length(ui, key, size.length, units, Named::By(label), FIELD) {
            actions.push_from(key, Action::SetLength(id, length));
        }
    });
    show_problem(ui, fields, key);
    for (side, name, now) in [
        (Side::Width, WIDTH, size.width),
        (Side::Thickness, THICKNESS, size.thickness),
    ] {
        let key = FieldKey::Side(id, side);
        row(ui, name, |ui, label| {
            if let Some(to) = fields.length(ui, key, now, units, Named::By(label), FIELD) {
                actions.push_from(key, Action::SetSide(id, side, to));
            }
            side_note(ui, part, stock, side, actions);
        });
        show_problem(ui, fields, key);
    }
    for note in size_notes(part, stock) {
        ui.add(egui::Label::new(note.describe(units)).wrap());
    }

    ui.separator();
    if let Some((position, anchor)) = session.position_of(id) {
        ui.label(match anchor {
            Anchor::LowestCorner => "Where its lowest corner is",
            Anchor::BottomEnd => "Where the middle of its bottom end is",
        });
        for (axis, name) in POSITION {
            let key = FieldKey::Position(id, axis);
            row(ui, name, |ui, label| {
                let now = position.along(axis);
                if let Some(to) = fields.length(ui, key, now, units, Named::By(label), FIELD) {
                    actions.push_from(key, Action::SetPosition(id, axis, to));
                }
            });
            show_problem(ui, fields, key);
        }
    }

    ui.separator();
    if ui.button(delete_button(1)).clicked() {
        actions.push(Action::DeleteSelected);
    }
}

/// What stands after a width or a thickness: where the size comes from,
/// and the way back to the stock's size if the part has its own.
fn side_note(ui: &mut egui::Ui, part: &Part, stock: &Stock, side: Side, actions: &mut Actions) {
    match side_source(part, stock, side) {
        SideSource::FromStock => {
            ui.weak("as the stock comes");
        }
        SideSource::Free => {
            ui.weak("yours to choose");
        }
        SideSource::OwnInsteadOfStock => {
            let back = ui
                .button("Use stock size")
                .accessible_name(stock_size_button(side));
            if back.clicked() {
                actions.push(Action::UseStockSize(part.id, side));
            }
        }
    }
}

/// What several selected parts have in common, and what can be done to
/// all of them.
fn several_parts(ui: &mut egui::Ui, session: &Session, count: usize, actions: &mut Actions) {
    let document = session.document();
    let parts = || {
        session
            .selection()
            .iter()
            .filter_map(|id| document.part(*id))
    };
    ui.strong(count_heading(count));
    ui.add_space(2.0);

    let wood = shared(parts().map(|part| &part.species));
    row(ui, WOOD, |ui, label| {
        wood_choice(ui, session, wood, label, actions);
    });
    let layer = shared(parts().map(|part| part.layer));
    row(ui, LAYER, |ui, label| {
        layer_choice(ui, document, layer, label, actions);
    });
    ui.add(
        egui::Label::new(
            egui::RichText::new("A change here is made to every selected part, as one step.")
                .weak(),
        )
        .wrap(),
    );

    ui.separator();
    if ui.button(delete_button(count)).clicked() {
        actions.push(Action::DeleteSelected);
    }
}

/// The one value every item has, or `None` if they differ or there are
/// none.
fn shared<T: PartialEq>(mut items: impl Iterator<Item = T>) -> Option<T> {
    let first = items.next()?;
    items.all(|item| item == first).then_some(first)
}

/// What the choice of wood says when no wood suits every selected part.
pub const NO_WOOD_FOR_ALL: &str = "No wood is sold for all of these parts.";

/// The choice of wood for the selected parts. `now` is the wood they all
/// have, if they have one. The woods offered are the ones the session says
/// every selected part's stock is sold in.
fn wood_choice(
    ui: &mut egui::Ui,
    session: &Session,
    now: Option<&SpeciesId>,
    label: egui::Id,
    actions: &mut Actions,
) {
    let shown = now
        .and_then(|id| session.wood(id))
        .map_or(MIXED, |species| species.name.as_str());
    egui::ComboBox::from_id_salt("kerf wood choice")
        .selected_text(shown)
        .width(CHOICE)
        .show_ui(ui, |ui| {
            let woods = session.woods_for_selection();
            if woods.is_empty() {
                ui.weak(NO_WOOD_FOR_ALL);
            }
            for species in woods {
                let chosen = now == Some(&species.id);
                if ui.selectable_label(chosen, &species.name).clicked() {
                    actions.push(Action::SetSpecies(species.id.clone()));
                }
            }
        })
        .response
        .labelled_by(label);
}

/// The choice of layer for the selected parts. `now` is the layer they
/// are all in, if they are in one.
fn layer_choice(
    ui: &mut egui::Ui,
    document: &Document,
    now: Option<LayerId>,
    label: egui::Id,
    actions: &mut Actions,
) {
    let shown = now
        .and_then(|id| document.layer(id))
        .map_or(MIXED, |layer| layer.name.as_str());
    egui::ComboBox::from_id_salt("kerf layer choice")
        .selected_text(shown)
        .width(CHOICE)
        .show_ui(ui, |ui| {
            for layer in document.layers() {
                if ui
                    .selectable_label(now == Some(layer.id), &layer.name)
                    .clicked()
                {
                    actions.push(Action::MoveToLayer(layer.id));
                }
            }
        })
        .response
        .labelled_by(label);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_parts_share_is_what_every_one_of_them_has() {
        assert_eq!(shared([3, 3, 3].into_iter()), Some(3));
        assert_eq!(shared([3, 4, 3].into_iter()), None);
        assert_eq!(shared([7].into_iter()), Some(7));
        assert_eq!(shared(std::iter::empty::<u8>()), None);
    }

    #[test]
    fn the_delete_button_says_how_many() {
        assert_eq!(delete_button(1), "Delete this part");
        assert_eq!(delete_button(3), "Delete these 3 parts");
        assert_eq!(count_heading(2), "2 parts selected");
    }
}
