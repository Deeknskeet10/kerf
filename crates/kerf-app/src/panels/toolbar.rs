// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The toolbar: one row of picture buttons under the menu bar, on every
//! page, for what is done most. It is a list of offers ([`list`]), with the
//! units at its right end.
//!
//! Each button shows its offer's picture ([`crate::drawings`]). Resting the
//! pointer on it gives its name, its key and its sentence, or why it cannot
//! be done; its accessible name is its words, so a screen reader and a test
//! find it by name. A switch that is on is drawn pressed, with a bar under
//! its picture: told by a shape and not by a colour alone.

use eframe::egui;
use kerf_core::{Axis, Units};

use crate::action::Actions;
use crate::drawings::{self, Drawing};
use crate::offers::{self, Entry, Now, Offer, Slot};

/// What a screen reader calls the toolbar, and how a test finds it.
pub const NAME: &str = "Toolbar";
/// What a screen reader calls the choice of units at its end.
pub const UNITS: &str = "Units";

/// How wide and tall a button is, in points.
pub const BUTTON: f32 = 28.0;
/// How far apart two buttons of a group are, in points.
const BETWEEN: f32 = 2.0;
/// How wide the choice of units is, in points.
const UNITS_WIDTH: f32 = 104.0;

/// The toolbar's buttons, in their groups.
#[must_use]
pub fn list() -> Vec<Slot> {
    let mut slots = vec![
        Slot::Offer(Offer::Undo),
        Slot::Offer(Offer::Redo),
        Slot::Gap,
        Slot::Offer(Offer::SelectSeveral),
        Slot::Offer(Offer::Lift),
        Slot::Offer(Offer::Join),
        Slot::Gap,
        Slot::Offer(Offer::Duplicate),
        Slot::Offer(Offer::MirrorMenu),
        Slot::Offer(Offer::Array),
        Slot::Offer(Offer::Group),
        Slot::Offer(Offer::Ungroup),
        Slot::Offer(Offer::Delete),
        Slot::Gap,
    ];
    slots.extend(Axis::ALL.map(|about| Slot::Offer(Offer::QuarterTurn(about))));
    slots.extend([
        Slot::Gap,
        Slot::Offer(Offer::Hide),
        Slot::Offer(Offer::Isolate),
        Slot::Offer(Offer::ShowAll),
        Slot::Gap,
        Slot::Offer(Offer::XRay),
        Slot::Offer(Offer::JointMarks),
        Slot::Offer(Offer::Measure),
        Slot::Gap,
        Slot::Offer(Offer::FrameAll),
    ]);
    slots
}

/// Draws the toolbar.
pub fn show(ui: &mut egui::Ui, now: &Now<'_>, actions: &mut Actions) {
    let row = ui.horizontal(|ui| {
        // The row is a toolbar to a screen reader, and a test can tell its
        // buttons from the panels' buttons of the same name.
        let id = ui.unique_id();
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_role(egui::accesskit::Role::Toolbar);
            node.set_label(NAME);
        });
        ui.spacing_mut().item_spacing.x = BETWEEN;
        for slot in list() {
            match slot {
                Slot::Offer(Offer::MirrorMenu) => mirror_button(ui, now, actions),
                Slot::Offer(offer) => {
                    tool_button(ui, &offer.entry(now), actions);
                }
                Slot::Gap => {
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(4.0);
                }
                Slot::Sub(..) | Slot::Note(_) => {}
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            units_choice(ui, now, actions);
        });
    });
    let _ = row;
}

/// The button for the three mirrors: a click opens a small menu of them,
/// each with its words and its axis.
fn mirror_button(ui: &mut egui::Ui, now: &Now<'_>, actions: &mut Actions) {
    let response = picture_button(ui, &Offer::MirrorMenu.entry(now));
    egui::Popup::menu(&response)
        .id(egui::Id::unique(MIRROR_MENU))
        .show(|ui| {
            for across in Axis::ALL {
                offers::menu_entry(ui, &Offer::Mirror(across).entry(now), actions);
            }
        });
}

/// The id of the small menu of mirrors, for a test to tell it is open.
pub const MIRROR_MENU: &str = "kerf toolbar mirror menu";

/// One picture button. Returns its response.
pub fn tool_button(ui: &mut egui::Ui, entry: &Entry, actions: &mut Actions) -> egui::Response {
    let response = picture_button(ui, entry);
    if response.clicked() {
        actions.push(entry.action.clone());
    }
    response
}

/// A picture button that asks for nothing itself. Returns its response.
fn picture_button(ui: &mut egui::Ui, entry: &Entry) -> egui::Response {
    let can = entry.why_not.is_none();
    let on = entry.on == Some(true);
    let hover = offers::hover_words(ui, entry);
    let response = ui
        .add_enabled_ui(can, |ui| {
            let (rect, response) =
                ui.allocate_exact_size(egui::vec2(BUTTON, BUTTON), egui::Sense::click());
            let words = entry.words.clone();
            let enabled = ui.is_enabled();
            response.widget_info(|| match entry.on {
                Some(on) => egui::WidgetInfo::selected(egui::Role::Button, enabled, on, &words),
                None => egui::WidgetInfo::labeled(egui::Role::Button, enabled, &words),
            });
            if ui.is_rect_visible(rect) {
                paint(ui, rect, &response, entry.picture, on);
            }
            response
        })
        .inner;
    response
        .on_hover_text(&hover)
        .on_disabled_hover_text(&hover)
}

/// Paints a button: a frame while the pointer is on it or while it is on,
/// its picture in the text colour, and while it is on a bar under the
/// picture.
fn paint(
    ui: &egui::Ui,
    rect: egui::Rect,
    response: &egui::Response,
    picture: Option<Drawing>,
    on: bool,
) {
    let visuals = ui.style().interact_selectable(response, on);
    let painter = ui.painter();
    if on || response.hovered() || response.has_focus() {
        painter.rect(
            rect,
            visuals.corner_radius,
            visuals.weak_bg_fill,
            visuals.bg_stroke,
            egui::StrokeKind::Inside,
        );
    }
    let colour = visuals.fg_stroke.color;
    if let Some(picture) = picture {
        drawings::draw(painter, drawings::corner_in(rect), picture, colour);
    }
    if on {
        // Under the picture, clear of it: a switch that is on is told by
        // this shape and not by its colour alone.
        let y = (rect.bottom() - 2.0).round();
        painter.line_segment(
            [
                egui::pos2(rect.left() + 6.0, y),
                egui::pos2(rect.right() - 6.0, y),
            ],
            egui::Stroke::new(2.0, colour),
        );
    }
}

/// The units at the right end of the row: a small list that drops down and
/// shows the units in use.
fn units_choice(ui: &mut egui::Ui, now: &Now<'_>, actions: &mut Actions) {
    let in_use = Offer::Units(now.session.document().units()).entry(now);
    let shown = in_use.short.clone().unwrap_or_else(|| in_use.words.clone());
    let choice = egui::ComboBox::from_id_salt("kerf toolbar units")
        .selected_text(shown)
        .width(UNITS_WIDTH)
        .show_ui(ui, |ui| {
            for units in Units::ALL {
                offers::choice(ui, &Offer::Units(units).entry(now), actions);
            }
        });
    let _ = choice
        .response
        .accessible_name(UNITS)
        .on_hover_text("The units every length is shown in. Sizes do not change.");
}
