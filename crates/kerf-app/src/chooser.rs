// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The chooser of joints for two parts, in a box over the window.
//!
//! It is built from `kerf_joints::offers` and nothing else: how the two
//! parts meet, in one sentence of shop words, and every kind in the
//! registry's order with its name, what it is for and its picture. A kind
//! that does not fit is listed greyed out, with its reason in words. If the
//! parts do not meet, the reason is all there is, and nothing can be
//! chosen. No kind is named here: a kind added to the registry is in the
//! chooser with no change to this file.
//!
//! Each kind's button joins the parts with it at once, as one step. Tab
//! goes from one to the next, and Enter or the space bar presses one.
//! Escape, a click outside the box, or Cancel closes it with nothing done.

use std::collections::HashMap;

use eframe::egui;
use kerf_core::{Axis, Document, Face, Meeting, PartId, PartSize};
use kerf_joints::Offer;

use crate::fields::problem_text;
use crate::session::Session;

/// What the user chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chosen {
    /// The kind with this key.
    Kind(String),
    /// Nothing: the box is closed.
    Cancel,
}

/// The button that closes the chooser.
pub const CANCEL: &str = "Cancel";
/// What is written before the reason a kind does not fit. The words say
/// it; the grey only draws the eye away.
pub const DOES_NOT_FIT: &str = "Does not fit:";

/// How wide the chooser is, and how big a picture is, in points.
const WIDTH: f32 = 560.0;
const PICTURE: egui::Vec2 = egui::vec2(120.0, 90.0);

/// The heading of the chooser for two parts.
#[must_use]
pub fn heading(session: &Session, parts: [PartId; 2]) -> String {
    format!("Join {}", session.pair_names(parts))
}

/// The name of the button that joins the parts with a kind.
#[must_use]
pub fn kind_button(name: &str) -> String {
    format!("Join with {name}")
}

/// Draws the chooser for `parts` and says what was chosen, if anything was
/// in this frame. `pictures` holds the picture of each kind that has one,
/// by its key.
pub fn show(
    ctx: &egui::Context,
    session: &Session,
    parts: [PartId; 2],
    pictures: &HashMap<String, egui::TextureHandle>,
) -> Option<Chosen> {
    let document = session.document();
    let found = kerf_joints::offers(document, session.registry(), parts[0], parts[1]);
    let joined = document.joint_between(parts[0], parts[1]);
    let mut chosen = None;
    let modal = egui::Modal::new(egui::Id::unique("kerf join chooser")).show(ctx, |ui| {
        ui.set_width(WIDTH);
        ui.heading(heading(session, parts));
        ui.add_space(4.0);
        match &found.meeting {
            Ok(meeting) => {
                ui.add(egui::Label::new(meeting_words(document, meeting)).wrap());
            }
            Err(why) => {
                ui.add(
                    egui::Label::new(problem_text(
                        ui,
                        &format!("These parts do not meet. {}", why.show(document)),
                    ))
                    .wrap(),
                );
            }
        }
        if let Some(joint) = joined {
            ui.add(
                egui::Label::new(problem_text(
                    ui,
                    &format!(
                        "They are joined already, by a {}. Click its mark to change it, or \
                         remove it first.",
                        crate::session::joints::lower_first(&session.kind_name(&joint.kind))
                    ),
                ))
                .wrap(),
            );
        }
        ui.add_space(8.0);
        let can_join = found.meeting.is_ok() && joined.is_none();
        egui::ScrollArea::vertical()
            .max_height((ctx.content_rect().height() - 220.0).max(160.0))
            .show(ui, |ui| {
                // The kinds that fit come first, each group in the
                // registry's order: what can be chosen is not left below
                // the fold behind what cannot.
                let (fitting, others): (Vec<&Offer>, Vec<&Offer>) =
                    found.kinds.iter().partition(|offer| offer.fits.is_ok());
                for offer in fitting.into_iter().chain(others) {
                    if let Some(key) = offer_row(ui, session, offer, can_join, pictures) {
                        chosen = Some(Chosen::Kind(key));
                    }
                    ui.separator();
                }
            });
        ui.add_space(6.0);
        if ui.button(CANCEL).clicked() {
            chosen = Some(Chosen::Cancel);
        }
    });
    if chosen.is_none() && modal.should_close() {
        chosen = Some(Chosen::Cancel);
    }
    chosen
}

/// One kind in the chooser: its picture, its button, what it is for, and
/// why it does not fit if it does not. Returns its key if it was chosen.
fn offer_row(
    ui: &mut egui::Ui,
    session: &Session,
    offer: &Offer,
    can_join: bool,
    pictures: &HashMap<String, egui::TextureHandle>,
) -> Option<String> {
    let about = session
        .registry()
        .kind(offer.key)
        .map_or("", |kind| kind.about());
    let fits = offer.fits.is_ok() && can_join;
    let mut chosen = None;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(PICTURE, egui::Sense::hover());
        match pictures.get(offer.key) {
            Some(picture) => {
                let tint = if fits {
                    egui::Color32::WHITE
                } else {
                    egui::Color32::from_gray(110)
                };
                egui::Image::new(picture)
                    .fit_to_exact_size(PICTURE)
                    .tint(tint)
                    .paint_at(ui, rect);
            }
            None => {
                ui.painter().rect_stroke(
                    rect,
                    4.0,
                    egui::Stroke::new(1.0, ui.visuals().weak_text_color()),
                    egui::StrokeKind::Inside,
                );
            }
        }
        ui.vertical(|ui| {
            let button = ui
                .add_enabled(
                    fits,
                    egui::Button::new(egui::RichText::new(offer.name).strong()),
                )
                .accessible_name(kind_button(offer.name));
            if button.clicked() {
                chosen = Some(offer.key.to_owned());
            }
            ui.add(egui::Label::new(egui::RichText::new(about).weak()).wrap());
            if let Err(why) = &offer.fits
                && can_join
            {
                ui.add(
                    egui::Label::new(problem_text(
                        ui,
                        &format!("{DOES_NOT_FIT} {}", why.show(session.document())),
                    ))
                    .wrap(),
                );
            }
        });
    });
    chosen
}

/// How two parts meet, in one sentence of shop words. A face is said by
/// what it is to its part (an end, an edge, a broad face), never by its
/// name in a file.
#[must_use]
pub fn meeting_words(document: &Document, meeting: &Meeting) -> String {
    let name = |part: PartId| {
        document
            .part(part)
            .map_or_else(|| part.to_string(), |held| held.name.clone())
    };
    let side = |part: PartId, face: Face| {
        let what = match document.size_of(part) {
            Some(size) => side_word(face, size),
            None => "a side",
        };
        format!("{what} of {}", name(part))
    };
    let [one, other] = meeting.members();
    let sentence = match meeting {
        Meeting::Butt { .. } => format!(
            "{} meets {}, away from its ends.",
            side(one.part, one.face),
            side(other.part, other.face)
        ),
        Meeting::Corner { .. } => format!(
            "{} meets {} at its end, making a corner.",
            side(one.part, one.face),
            side(other.part, other.face)
        ),
        Meeting::Cross { .. } => format!(
            "{} and {} pass through each other, crossing.",
            name(one.part),
            name(other.part)
        ),
        Meeting::Splice { .. } => format!(
            "{} and {} meet end to end.",
            name(one.part),
            name(other.part)
        ),
        Meeting::EdgeToEdge { .. } => format!(
            "{} and {} lie side by side, edge to edge.",
            name(one.part),
            name(other.part)
        ),
    };
    capitalised(&sentence)
}

/// What a face is to a part of `size`: an end, an edge (one of the
/// narrower pair of sides), or a broad face. On a part as wide as it is
/// thick, such as a square post, no side is an edge or a face more than
/// another: it is a side.
const fn side_word(face: Face, size: PartSize) -> &'static str {
    let edge = match face.axis() {
        Axis::Z => return "the end",
        _ if size.width.nm() == size.thickness.nm() => return "a side",
        // Across the width the sides are the thickness wide.
        Axis::X => size.thickness.nm() <= size.width.nm(),
        Axis::Y => size.width.nm() <= size.thickness.nm(),
    };
    if edge { "an edge" } else { "a face" }
}

/// A sentence with its first letter in upper case.
fn capitalised(sentence: &str) -> String {
    let mut letters = sentence.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

#[cfg(test)]
mod tests {
    use kerf_joints::Registry;

    use super::*;

    /// How the parts of the first case of the built-in kind `key` meet, in
    /// words, with the names of its two parts.
    fn first_case_words(key: &str) -> (String, [String; 2]) {
        let registry = Registry::builtin();
        let case = registry
            .kind(key)
            .expect("a built-in kind")
            .cases()
            .into_iter()
            .next()
            .expect("a case");
        let document = &case.document;
        let meeting = &document.joints()[0].meeting;
        let names = meeting.parts().map(|part| {
            document
                .part(part)
                .map(|held| held.name.clone())
                .expect("a part")
        });
        (meeting_words(document, meeting), names)
    }

    /// A rail's end into a post three and a half inches square: no side of
    /// the post is an edge or a face more than another.
    #[test]
    fn a_square_post_has_sides() {
        let (words, [rail, post]) = first_case_words("mortise-and-tenon");
        assert_eq!(
            words,
            format!("The end of {rail} meets a side of {post}, away from its ends.")
        );
    }

    /// A shelf's end into the broad face of a case side, a board.
    #[test]
    fn a_board_has_an_edge_and_a_face() {
        let (words, [shelf, side]) = first_case_words("dado");
        assert_eq!(
            words,
            format!("The end of {shelf} meets a face of {side}, away from its ends.")
        );
    }
}
