// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The array's dialog: how many copies, how far apart, and which way.
//!
//! What is typed is checked as it is typed, and each field says beside it
//! what is wrong with it. The rules are the session's: the dialog reads the
//! text, hands the numbers to [`Session::array_preview`], and puts each
//! refusal beside the field it is about. While the numbers are good, the
//! view shows the copies as ghosts before they are made (the app passes
//! [`Checked::preview`] to the view).

use eframe::egui;
use kerf_core::units::{self, read};
use std::collections::BTreeSet;

use kerf_core::{Axis, Command, Document, Length, PartId};

use crate::session::{Revision, Session, SessionError, axis_name};

/// The dialog's heading.
pub const HEADING: &str = "Array";
/// The count field's name.
pub const COUNT: &str = "How many copies";
/// The distance field's name.
pub const DISTANCE: &str = "Distance between copies";
/// The axis choice's name.
pub const ALONG: &str = "Along";
/// The button that makes the copies.
pub const MAKE: &str = "Make the copies";
/// The button that closes the dialog and makes nothing.
pub const CANCEL: &str = "Cancel";

/// What is typed in the dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// The count, as typed.
    pub count: String,
    /// The distance from one copy to the next, as typed.
    pub distance: String,
    /// The axis the row runs along.
    pub along: Axis,
}

impl Asked {
    /// The dialog as it opens: three copies along X, each the selection's
    /// own reach along X beyond the one before, so they touch.
    #[must_use]
    pub fn opening(session: &Session) -> Self {
        let along = Axis::X;
        Self {
            count: "3".to_owned(),
            distance: reach_text(session, along),
            along,
        }
    }
}

/// The selection's reach along `along`, as the project writes lengths, or
/// nothing if it has none.
fn reach_text(session: &Session, along: Axis) -> String {
    session
        .selection_reach(along)
        .map(|reach| units::show(reach, session.document().units()).to_string())
        .unwrap_or_default()
}

/// What the dialog's fields come to.
#[derive(Debug, Clone, Default)]
pub struct Checked {
    /// What is wrong with the count, if anything.
    pub count_problem: Option<String>,
    /// What is wrong with the distance, if anything.
    pub distance_problem: Option<String>,
    /// What is wrong with the array as a whole, if anything.
    pub problem: Option<String>,
    /// The array to make, when nothing is wrong: the count, the step and
    /// the axis.
    pub ready: Option<(u32, Length, Axis)>,
    /// The step it would be, and its copies, to show as ghosts.
    pub preview: Option<(Command, Vec<PartId>)>,
}

/// Checks what is typed, by the session's rules. The window keeps the
/// answer in a [`Remembered`]; tests ask for it directly.
#[cfg(test)]
#[must_use]
pub fn check(session: &Session, asked: &Asked) -> Checked {
    worked_out(session, asked).0
}

/// [`check`], with the project as the copies would leave it when they can
/// be made.
fn worked_out(session: &Session, asked: &Asked) -> (Checked, Option<Document>) {
    let mut made = None;
    let mut checked = Checked::default();
    let count = match asked.count.trim().parse::<u32>() {
        Ok(count) => Some(count),
        Err(_) => {
            checked.count_problem = Some(format!(
                "Type a whole number of copies, such as 4; \u{201c}{}\u{201d} is not one.",
                asked.count.trim()
            ));
            None
        }
    };
    let step = match read(&asked.distance, session.document().units()) {
        Ok(read) => Some(read.length),
        Err(error) => {
            checked.distance_problem = Some(error.to_string());
            None
        }
    };
    let (Some(count), Some(step)) = (count, step) else {
        return (checked, None);
    };
    match session.array_preview(count, step, asked.along) {
        Ok((command, copies)) => match session.preview(&command) {
            Ok(document) => {
                checked.ready = Some((count, step, asked.along));
                checked.preview = Some((command, copies));
                made = Some(document);
            }
            Err(error) => checked.problem = Some(error.to_string()),
        },
        Err(error @ SessionError::CopiesOutOfRange { .. }) => {
            checked.count_problem = Some(error.to_string());
        }
        Err(error @ (SessionError::NoDistance | SessionError::TooFar)) => {
            checked.distance_problem = Some(error.to_string());
        }
        Err(error) => checked.problem = Some(error.to_string()),
    }
    (checked, made)
}

/// What the dialog's fields came to, kept until what is typed, the project
/// or the selection changes. Working the copies out is the costly part of
/// the dialog, a copy of the whole project with each copy in it, and a
/// frame is drawn for every move of the pointer: it is done once for each
/// change instead of each time the dialog and the view ask.
#[derive(Debug, Default)]
pub struct Remembered {
    key: Option<(Asked, Revision, BTreeSet<PartId>)>,
    checked: Checked,
    made: Option<Document>,
    /// How many times the copies were worked out, for tests.
    #[cfg(test)]
    pub works: usize,
}

impl Remembered {
    /// What `asked` comes to in the session as it stands, worked out only
    /// if it was not already.
    pub fn check(&mut self, session: &Session, asked: &Asked) -> &Checked {
        let key = (
            asked.clone(),
            session.revision(),
            session.selection().clone(),
        );
        if self.key.as_ref() != Some(&key) {
            let (checked, made) = worked_out(session, asked);
            #[cfg(test)]
            {
                self.works += 1;
            }
            self.key = Some(key);
            self.checked = checked;
            self.made = made;
        }
        &self.checked
    }

    /// The copies to show as ghosts, the change that makes them and the
    /// project it leaves, as last worked out.
    #[must_use]
    pub fn shown(&self) -> Option<(&Command, &[PartId], &Document)> {
        let (command, copies) = self.checked.preview.as_ref()?;
        Some((command, copies, self.made.as_ref()?))
    }

    /// Lets go of what was worked out, as the dialog closes.
    pub fn forget(&mut self) {
        self.key = None;
        self.checked = Checked::default();
        self.made = None;
    }
}

/// What the user answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Make this many copies, this far apart, along this axis.
    Make(u32, Length, Axis),
    /// Make nothing.
    Cancel,
}

/// How far the dialog stands in from the view's corner, in points.
const CORNER_GAP: f32 = 8.0;
/// How dark the window behind the dialog is made: lightly, for the ghosts
/// of the copies in the view are what the dialog is about.
const BACKDROP: u8 = 30;

/// Shows the dialog at the top left corner of the view, `view`, so that
/// the copies it shows are in sight beside it, with the window behind it
/// only lightly dimmed. Escape, or a click outside it, is Cancel; Enter in
/// a field is Make when nothing is wrong.
pub fn show(
    ctx: &egui::Context,
    session: &Session,
    asked: &mut Asked,
    remembered: &mut Remembered,
    view: Option<egui::Rect>,
) -> Option<Answer> {
    let mut answer = None;
    let checked = remembered.check(session, asked);
    let id = egui::Id::unique("kerf array");
    let area = match view {
        Some(view) => egui::Modal::default_area(id).anchor(
            egui::Align2::LEFT_TOP,
            view.left_top().to_vec2() + egui::vec2(CORNER_GAP, CORNER_GAP),
        ),
        None => egui::Modal::default_area(id),
    };
    let modal = egui::Modal::new(id)
        .area(area)
        .backdrop_color(egui::Color32::from_black_alpha(BACKDROP))
        .show(ctx, |ui| {
            ui.set_width(380.0);
            ui.heading(HEADING);
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    "Copies of the selected parts in a row, each the distance beyond the one \
                 before, with the joints between them. The copies are shown faintly until \
                 they are made.",
                )
                .wrap(),
            );
            ui.add_space(8.0);
            let mut entered = false;
            egui::Grid::new("kerf array fields")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label(COUNT);
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut asked.count)
                            .desired_width(80.0)
                            .id_salt("kerf array count"),
                    );
                    let field = field.accessible_name(COUNT);
                    if field.gained_focus() {
                        // As every field: what it holds is selected, so typing
                        // replaces it.
                        crate::fields::select_all(ui.ctx(), field.id, &asked.count);
                    }
                    entered |=
                        field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                    ui.end_row();

                    ui.label(DISTANCE);
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut asked.distance)
                            .desired_width(140.0)
                            .id_salt("kerf array distance"),
                    );
                    let field = field.accessible_name(DISTANCE);
                    if field.gained_focus() {
                        crate::fields::select_all(ui.ctx(), field.id, &asked.distance);
                    }
                    entered |=
                        field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                    ui.end_row();

                    ui.label(ALONG);
                    ui.horizontal(|ui| {
                        for axis in Axis::ALL {
                            let chosen = asked.along == axis;
                            if ui
                                .selectable_label(chosen, axis_name(axis))
                                .on_hover_text(format!("The row runs along {}.", axis_name(axis)))
                                .clicked()
                                && !chosen
                            {
                                // The distance follows the axis while it is
                                // still the one the dialog gave.
                                if asked.distance == reach_text(session, asked.along) {
                                    asked.distance = reach_text(session, axis);
                                }
                                asked.along = axis;
                            }
                        }
                    });
                    ui.end_row();
                });
            for problem in [
                checked.count_problem.as_deref().map(|why| (COUNT, why)),
                checked
                    .distance_problem
                    .as_deref()
                    .map(|why| (DISTANCE, why)),
                checked.problem.as_deref().map(|why| ("", why)),
            ]
            .into_iter()
            .flatten()
            {
                let (field, why) = problem;
                let words = if field.is_empty() {
                    why.to_owned()
                } else {
                    format!("{field}: {why}")
                };
                ui.add(egui::Label::new(crate::fields::problem_text(ui, &words)).wrap());
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let make = ui.add_enabled(checked.ready.is_some(), egui::Button::new(MAKE));
                if (make.clicked() || entered)
                    && let Some((count, step, along)) = checked.ready
                {
                    answer = Some(Answer::Make(count, step, along));
                }
                if ui.button(CANCEL).clicked() {
                    answer = Some(Answer::Cancel);
                }
            });
        });
    if answer.is_none() && modal.should_close() {
        answer = Some(Answer::Cancel);
    }
    answer
}
