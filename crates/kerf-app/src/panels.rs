// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The panels round the 3D view: the menu bar, the library, the properties
//! of what is selected, the layers and the status line.
//!
//! A panel reads the session and draws it. What the user does there it
//! says as an [`Action`](crate::action::Action); it changes nothing itself
//! and knows no rule of woodworking. What a stock allows, what a size note
//! says and whether a change is refused all come from the model.

pub mod array;
pub mod context;
pub mod joint;
pub mod layers;
pub mod library;
pub mod lists;
pub mod menu;
pub mod notices;
pub mod properties;
pub mod status;
pub mod toolbar;

use eframe::egui;

/// How wide the column of field names is in the properties panel, in
/// points.
const NAME_COLUMN: f32 = 76.0;

/// Writes a few words on a dark plate over whatever is there, starting at
/// `at` and moved as far as it takes to stay inside `within`: the length
/// beside an end that is being pulled, the name of a stock that is being
/// carried.
pub fn plate(
    ui: &egui::Ui,
    painter: &egui::Painter,
    at: egui::Pos2,
    text: &str,
    within: egui::Rect,
) {
    const MARGIN: egui::Vec2 = egui::vec2(7.0, 4.0);
    let font = egui::TextStyle::Body.resolve(ui.style());
    // A long plate is wrapped, so that it stays within the view.
    let wrap = (within.width() - 2.0 * MARGIN.x).clamp(80.0, 420.0);
    let galley = painter.layout(text.to_owned(), font, egui::Color32::WHITE, wrap);
    let size = galley.size() + 2.0 * MARGIN;
    let corner = egui::pos2(
        at.x.min(within.max.x - size.x).max(within.min.x),
        at.y.min(within.max.y - size.y).max(within.min.y),
    );
    painter.rect(
        egui::Rect::from_min_size(corner, size),
        4.0,
        egui::Color32::from_black_alpha(225),
        egui::Stroke::new(1.0, egui::Color32::WHITE),
        egui::StrokeKind::Inside,
    );
    painter.galley(corner + MARGIN, galley, egui::Color32::WHITE);
}

/// One line of a panel: a name in a column of fixed width, then whatever
/// `contents` draws. `contents` is given the name's widget, to say which
/// field the name belongs to.
pub fn row<R>(
    ui: &mut egui::Ui,
    name: &str,
    contents: impl FnOnce(&mut egui::Ui, egui::Id) -> R,
) -> R {
    row_with_help(ui, name, None, contents)
}

/// [`row`], with a sentence of help that the name shows when the pointer
/// rests on it.
pub fn row_with_help<R>(
    ui: &mut egui::Ui,
    name: &str,
    help: Option<&str>,
    contents: impl FnOnce(&mut egui::Ui, egui::Id) -> R,
) -> R {
    row_in_column(ui, name, help, NAME_COLUMN, contents)
}

/// How wide a column must be to hold each of `names` on one line, and
/// never narrower than the panel's own column of names: a panel whose names
/// are longer than most keeps its fields in a line under one another.
#[must_use]
pub fn name_column<'a>(ui: &egui::Ui, names: impl IntoIterator<Item = &'a str>) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let spacing = ui.spacing().item_spacing.x;
    names
        .into_iter()
        .map(|name| {
            ui.painter()
                .layout_no_wrap(name.to_owned(), font.clone(), egui::Color32::WHITE)
                .size()
                .x
                + spacing
        })
        .fold(NAME_COLUMN, f32::max)
        .ceil()
}

/// [`row_with_help`], with the column of names `column` wide.
pub fn row_in_column<R>(
    ui: &mut egui::Ui,
    name: &str,
    help: Option<&str>,
    column: f32,
    contents: impl FnOnce(&mut egui::Ui, egui::Id) -> R,
) -> R {
    row_wrapped(ui, name, help, column, None, contents)
}

/// [`row_in_column`], with a name wider than `wrap_at` wrapped onto more
/// lines within the column, where it is given: a name that holds a part's
/// name can be as long as that name, and must not widen the panel.
pub fn row_wrapped<R>(
    ui: &mut egui::Ui,
    name: &str,
    help: Option<&str>,
    column: f32,
    wrap_at: Option<f32>,
    contents: impl FnOnce(&mut egui::Ui, egui::Id) -> R,
) -> R {
    ui.horizontal(|ui| {
        let starts_at = ui.cursor().left();
        let font = egui::TextStyle::Body.resolve(ui.style());
        let long = wrap_at.filter(|wrap_at| {
            ui.painter()
                .layout_no_wrap(name.to_owned(), font, egui::Color32::WHITE)
                .size()
                .x
                > *wrap_at
        });
        let mut label = match long {
            Some(wrap_at) => {
                ui.allocate_ui(egui::vec2(wrap_at, ui.spacing().interact_size.y), |ui| {
                    ui.add(egui::Label::new(name).wrap())
                })
                .inner
            }
            None => ui.label(name),
        };
        if let Some(help) = help {
            // Said of a setting greyed out too: what it is, and often why
            // it does not apply.
            label = label.on_hover_text(help).on_disabled_hover_text(help);
        }
        // Whatever the name's length, what follows starts one column on.
        let used = ui.cursor().left() - starts_at;
        if used < column {
            ui.add_space(column - used);
        }
        contents(ui, label.id)
    })
    .inner
}
