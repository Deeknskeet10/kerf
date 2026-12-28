// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Fields the user types a value into: a length, or a name.
//!
//! A field shows the project's value until the user types in it. What is
//! typed is a [`Draft`], kept here and not in the project. It is read when
//! the user presses Enter or leaves the field:
//!
//! - If it is accepted, the draft is dropped and the field shows the
//!   project's value again, which is now the new one.
//! - If it is refused, the project is as it was. The draft stays in the
//!   field so that it can be put right, and the refusal's own words are
//!   kept to show beside it.
//! - Escape drops the draft: the old value is back.
//!
//! Save is the one thing that reads a field while the keyboard is still in
//! it ([`Fields::enter_now`]): what is typed is meant to be in the file. If
//! it is accepted it is saved with the rest. If it is refused the project
//! is saved as it stands, and the field keeps its text and the reason.
//!
//! A field that was only looked at is never read. A length that cannot be
//! shown exactly is shown rounded, and reading the rounded text back would
//! change the part behind the user's back.
//!
//! Every length here is written by `kerf_core::units::show` and read by
//! `kerf_core::units::read`. Nothing in this app reads or writes a length
//! itself.

use std::collections::{HashMap, HashSet};

use eframe::egui;
use kerf_core::units::{read, show};
use kerf_core::{Axis, JointId, LayerId, Length, PartId, Side, StockId, Units};

/// Which field of the project a draft belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FieldKey {
    /// A part's name.
    PartName(PartId),
    /// A part's length.
    Length(PartId),
    /// A part's width or thickness.
    Side(PartId, Side),
    /// A part's position along one axis.
    Position(PartId, Axis),
    /// A layer's name.
    LayerName(LayerId),
    /// One parameter of a joint, by the key its kind declares.
    JointValue(JointId, &'static str),
    /// The width of the saw's blade.
    Kerf,
    /// The lengths a stock is sold in, by [`FieldKey::stock_lengths`].
    StockLengths(u64),
}

impl FieldKey {
    /// The field of the lengths `stock` is sold in. A key is copied every
    /// frame, so it holds a number made from the stock's key and not the
    /// key itself. The number is the same in every frame of a run.
    #[must_use]
    pub fn stock_lengths(stock: &StockId) -> Self {
        use std::hash::{Hash as _, Hasher as _};
        let mut hasher = std::hash::DefaultHasher::new();
        stock.hash(&mut hasher);
        Self::StockLengths(hasher.finish())
    }

    /// The name egui knows the field's widget by. It is the same from one
    /// frame to the next, so the keyboard stays in the field.
    #[must_use]
    pub fn id(self) -> egui::Id {
        egui::Id::unique(("kerf field", self))
    }
}

/// What a screen reader calls a field.
#[derive(Debug, Clone, Copy)]
pub enum Named<'a> {
    /// What the label drawn beside it says. This is the label's widget.
    By(egui::Id),
    /// These words, where no label is drawn beside the field.
    As(&'a str),
}

/// What the user has typed into one field and the project has not taken.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Draft {
    text: String,
    /// Why the text was refused, in the refusal's own words.
    problem: Option<String>,
    /// Whether the text has been handed over to be read since it last
    /// changed. A draft is read once, not on every frame.
    handed_over: bool,
    /// Whether it was handed over by Enter, which leaves the field. If it
    /// is refused the keyboard goes back into the field.
    by_enter: bool,
}

/// The drafts of every field on show.
#[derive(Debug, Default)]
pub struct Fields {
    drafts: HashMap<FieldKey, Draft>,
    /// The fields shown in this frame. A draft whose field is gone is
    /// dropped: its part is no longer selected, or no longer there.
    shown: HashSet<FieldKey>,
    /// Whether the field that has the keyboard is to be read in this frame
    /// as it stands, without the keyboard leaving it.
    entering: bool,
}

impl Fields {
    /// Has the field that holds the keyboard read in this frame, as Enter
    /// would have it read, with the keyboard left where it is. The app asks
    /// for this before it saves, so that what is typed goes into the file.
    pub const fn enter_now(&mut self) {
        self.entering = true;
    }

    /// Shows a one-line field that holds `value` until the user types in
    /// it. Returns the text the user entered, in the frame they press Enter
    /// or leave the field having changed it.
    ///
    /// `named` says what a screen reader calls the field.
    pub fn text(
        &mut self,
        ui: &mut egui::Ui,
        key: FieldKey,
        value: &str,
        named: Named<'_>,
        width: f32,
    ) -> Option<String> {
        self.shown.insert(key);
        let id = key.id();
        let mut text = self
            .drafts
            .get(&key)
            .map_or_else(|| value.to_owned(), |draft| draft.text.clone());
        let response = ui.add(
            egui::TextEdit::singleline(&mut text)
                .id(id)
                .desired_width(width),
        );
        let response = match named {
            Named::By(label) => response.labelled_by(label),
            Named::As(name) => response.accessible_name(name),
        };

        if response.gained_focus() {
            // Typing replaces what is there, as in a calculator: the user
            // clicks the length and types the new one.
            select_all(ui.ctx(), id, &text);
        }
        if response.changed() {
            self.drafts.insert(
                key,
                Draft {
                    text,
                    ..Draft::default()
                },
            );
        }
        // Read where it stands, for a save: the keyboard stays in the field.
        let in_place = self.entering && response.has_focus();
        if !response.lost_focus() && !in_place {
            return None;
        }
        let (escape, enter) = ui.input(|input| {
            (
                input.key_pressed(egui::Key::Escape),
                input.key_pressed(egui::Key::Enter),
            )
        });
        if escape && !in_place {
            self.drafts.remove(&key);
            return None;
        }
        let draft = self.drafts.get_mut(&key)?;
        if draft.handed_over {
            return None;
        }
        draft.handed_over = true;
        draft.by_enter = enter && !in_place;
        Some(draft.text.clone())
    }

    /// Shows a field that holds a length, written as the project's units
    /// write it. Returns the length the user entered. An entry that cannot
    /// be read is refused here, with the reader's own words.
    pub fn length(
        &mut self,
        ui: &mut egui::Ui,
        key: FieldKey,
        value: Length,
        units: Units,
        named: Named<'_>,
        width: f32,
    ) -> Option<Length> {
        let shown = show(value, units).to_string();
        let entered = self.text(ui, key, &shown, named, width)?;
        if entered.trim() == shown {
            // What the field showed, given back, is the stored length to
            // the nanometre. A rounded length such as `~96 1/16"` read back
            // would round the stored one, which the user did not change.
            return Some(value);
        }
        match read(&entered, units) {
            Ok(read) => Some(read.length),
            Err(error) => {
                self.refuse(ui.ctx(), key, error.to_string());
                None
            }
        }
    }

    /// Shows a field that holds a list of lengths, each written as the
    /// project's units write it and separated by commas. Returns the
    /// lengths the user entered, in the order typed. An entry that cannot
    /// be read is refused here, with the reader's own words.
    pub fn lengths(
        &mut self,
        ui: &mut egui::Ui,
        key: FieldKey,
        value: &[Length],
        units: Units,
        named: Named<'_>,
        width: f32,
    ) -> Option<Vec<Length>> {
        let shown = show_lengths(value, units);
        let entered = self.text(ui, key, &shown, named, width)?;
        match read_lengths(&entered, units, value) {
            Ok(read) => Some(read),
            Err(error) => {
                self.refuse(ui.ctx(), key, error);
                None
            }
        }
    }

    /// What is typed in this field and not yet entered, if anything: what
    /// the joint's panel shows before it is made.
    #[must_use]
    pub fn draft(&self, key: FieldKey) -> Option<&str> {
        self.drafts.get(&key).map(|draft| draft.text.as_str())
    }

    /// Why the entry in this field was refused, if it was.
    #[must_use]
    pub fn problem(&self, key: FieldKey) -> Option<&str> {
        self.drafts.get(&key)?.problem.as_deref()
    }

    /// Notes that the entry in `key` was refused, and why. The text stays
    /// in the field. If the user pressed Enter, the keyboard goes back into
    /// the field so the entry can be put right.
    pub fn refuse(&mut self, ctx: &egui::Context, key: FieldKey, why: String) {
        let Some(draft) = self.drafts.get_mut(&key) else {
            return;
        };
        draft.problem = Some(why);
        if draft.by_enter {
            ctx.memory_mut(|memory| memory.request_focus(key.id()));
        }
    }

    /// Notes that the project took the entry in `key`: the draft is
    /// dropped, and the field shows the project's value, which is now the
    /// one that was entered.
    pub fn accept(&mut self, key: FieldKey) {
        self.drafts.remove(&key);
    }

    /// Drops every draft: another project is open, and each field shows
    /// what that project holds.
    pub fn forget_all(&mut self) {
        self.drafts.clear();
    }

    /// Ends a frame: drafts of fields that were not shown are dropped.
    pub fn end_frame(&mut self) {
        let shown = std::mem::take(&mut self.shown);
        self.drafts.retain(|key, _| shown.contains(key));
        self.entering = false;
    }
}

/// Lengths as a field of them shows them: each as the units write it,
/// separated by commas.
#[must_use]
pub fn show_lengths(lengths: &[Length], units: Units) -> String {
    lengths
        .iter()
        .map(|length| show(*length, units).to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Reads a list of lengths separated by commas, each as a length field
/// reads it. Nothing between two commas, or nothing at all, is no length.
///
/// An entry written exactly as the field showed one of `stored` is that
/// stored length, to the nanometre: a length the units round, such as
/// 2440 mm shown as `~96 1/16"`, is kept as it was rather than read back
/// rounded. Only what the user typed is read.
///
/// # Errors
///
/// The reader's own words for the first length that cannot be read.
pub fn read_lengths(text: &str, units: Units, stored: &[Length]) -> Result<Vec<Length>, String> {
    text.split(',')
        .map(str::trim)
        .filter(|each| !each.is_empty())
        .map(|each| {
            if let Some(kept) = stored
                .iter()
                .find(|length| show(**length, units).to_string() == each)
            {
                return Ok(*kept);
            }
            read(each, units)
                .map(|read| read.length)
                .map_err(|error| error.to_string())
        })
        .collect()
}

/// Selects all of the text in the field `id`.
pub fn select_all(ctx: &egui::Context, id: egui::Id, text: &str) {
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::select_all_str(text)));
    egui::TextEdit::store_state(ctx, id, state);
}

/// What is written in front of a refusal beside a field. The words say
/// that nothing changed; colour alone would not.
pub const NOT_CHANGED: &str = "Not changed:";

/// Shows why a field's entry was refused, across the whole width. Does
/// nothing if it was not refused.
pub fn show_problem(ui: &mut egui::Ui, fields: &Fields, key: FieldKey) {
    if let Some(problem) = fields.problem(key) {
        let text = problem_text(ui, &format!("{NOT_CHANGED} {problem}"));
        ui.add(egui::Label::new(text).wrap());
    }
}

/// A refusal's words in the colour egui keeps for warnings. The words carry
/// the meaning; the colour only draws the eye to them.
pub fn problem_text(ui: &egui::Ui, problem: &str) -> egui::RichText {
    egui::RichText::new(problem).color(ui.visuals().warn_fg_color)
}
