// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The status line: what the app last did, or why it did not.
//!
//! A refusal starts with [`NOT_DONE`] and is drawn in the warning colour.
//! The words say it was refused; the colour only draws the eye.

use eframe::egui;

use crate::action::Actions;
use crate::fields::problem_text;
use crate::offers::{self, Now, Offer};
use crate::session::Session;

/// What a refusal starts with in the status line.
pub const NOT_DONE: &str = "Not done:";

/// What the status line says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    /// The words, as they are shown.
    text: String,
    /// Whether they say that something was refused.
    refused: bool,
}

impl Status {
    /// Something the app did.
    #[must_use]
    pub fn did(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            refused: false,
        }
    }

    /// Something the app did not do, with the reason in the refusal's own
    /// words.
    #[must_use]
    pub fn refused(why: impl std::fmt::Display) -> Self {
        Self {
            text: format!("{NOT_DONE} {why}"),
            refused: true,
        }
    }

    /// These words and then `next`'s on the one line: something that was
    /// done in the middle of what `next` goes on saying.
    #[must_use]
    pub fn then(&self, next: &Self) -> Self {
        Self {
            text: format!("{} {}", self.text, next.text),
            refused: self.refused || next.refused,
        }
    }

    /// The words, as they are shown.
    #[cfg(test)]
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether the words say that something was refused.
    #[cfg(test)]
    #[must_use]
    pub const fn is_refusal(&self) -> bool {
        self.refused
    }
}

/// How many parts the project holds and how many are selected, in words.
#[must_use]
pub fn tally(session: &Session) -> String {
    let parts = session.document().parts().len();
    let selected = session.selection().len();
    let parts = match parts {
        0 => "No parts".to_owned(),
        1 => "1 part".to_owned(),
        many => format!("{many} parts"),
    };
    if selected == 0 {
        parts
    } else {
        format!("{parts}, {selected} selected")
    }
}

/// How many parts Hide and Isolate have taken out of the view, in words.
#[must_use]
pub fn out_of_sight(count: usize) -> String {
    match count {
        1 => "1 part out of sight".to_owned(),
        many => format!("{many} parts out of sight"),
    }
}

/// Draws the status line: `status` on the left, the tally of parts on the
/// right, and before the tally, while the worker writes a file, `busy`, so
/// that it stays in sight whatever else the status says meanwhile.
///
/// While any part is out of sight it says how many, beside a Show all
/// button: no part is lost from view without a way back in sight.
pub fn show_line(
    ui: &mut egui::Ui,
    now: &Now<'_>,
    status: &Status,
    busy: Option<String>,
    actions: &mut Actions,
) {
    let session = now.session;
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(tally(session));
            let hidden = session.out_of_sight().len();
            if hidden > 0 {
                ui.separator();
                offers::button(ui, &Offer::ShowAll.entry(now), actions);
                ui.label(out_of_sight(hidden));
            }
            if let Some(busy) = busy {
                ui.separator();
                ui.label(busy);
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let text = if status.refused {
                    problem_text(ui, &status.text)
                } else {
                    egui::RichText::new(&status.text)
                };
                ui.add(egui::Label::new(text).truncate())
                    .on_hover_text(&status.text);
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_says_so_in_words() {
        let refused = Status::refused("layer 2 is locked");
        assert_eq!(refused.text(), "Not done: layer 2 is locked");
        assert!(refused.is_refusal());

        let did = Status::did("Added 2x4.");
        assert_eq!(did.text(), "Added 2x4.");
        assert!(!did.is_refusal());
        assert_eq!(Status::default().text(), "");
    }
}
