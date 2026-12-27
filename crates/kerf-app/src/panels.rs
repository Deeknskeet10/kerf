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

pub mod layers;
pub mod library;
pub mod menu;
pub mod properties;
pub mod status;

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
    let galley = painter.layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE);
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
    ui.horizontal(|ui| {
        let starts_at = ui.cursor().left();
        let label = ui.label(name);
        // Whatever the name's length, what follows starts one column on.
        let used = ui.cursor().left() - starts_at;
        if used < NAME_COLUMN {
            ui.add_space(NAME_COLUMN - used);
        }
        contents(ui, label.id)
    })
    .inner
}
