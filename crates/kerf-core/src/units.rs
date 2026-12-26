// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How lengths and angles are shown to the user and read from what the
//! user types (ADR 0011).
//!
//! Inches or metric is a setting of the project and changes only what is
//! shown: the model holds nanometres either way (`AGENTS.md`). Every length
//! the app shows and every length field it reads goes through this module,
//! so the whole app agrees on one spelling.
//!
//! - [`show()`] writes a length in the project's [`Units`], and says whether
//!   what it wrote is the length itself or the nearest value the setting
//!   can write. A [`Shown`] that is not exact prints with `~` before it.
//! - [`read()`] reads a length field: a number in the project's units or with
//!   a unit of its own, feet and inches, and simple arithmetic. It works in
//!   exact fractions, rounds once to the nanometre, and says if it did.
//!   What it refuses comes back as an [`EntryError`] to show beside the
//!   field.
//! - [`show_angle`] and [`read_angle`] do the same for angles, in degrees.
//! - [`drag_step`] and [`round_to`] give a drag the steps it moves in.
//!
//! A field shows the value it read, not the text: `11/2` typed in an inch
//! project comes back as `5 1/2"`, and what [`show()`] writes, [`read()`] reads
//! back to the same length whenever it was exact.
//!
//! Files do not use this module. They hold the one exact spelling that
//! [`Length`](crate::Length) itself reads and writes (ADR 0010).

mod angle;
mod error;
mod lex;
mod ratio;
mod read;
mod show;

#[cfg(test)]
mod tests;

pub use angle::{read_angle, show_angle};
pub use error::EntryError;
pub use read::{Read, read};
pub use show::{Shown, drag_step, round_to, show};

/// The units a project shows its lengths in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Units {
    /// Inches to the nearest 1/64 with a fraction, as a tape measure reads:
    /// `28 1/2"`.
    FractionalInches,
    /// Inches with a decimal point and at most four places: `28.5"`.
    DecimalInches,
    /// Millimetres with at most three places: `723.9 mm`.
    Millimetres,
}

impl Units {
    /// Every choice, in the order a list offers them.
    pub const ALL: [Self; 3] = [
        Self::FractionalInches,
        Self::DecimalInches,
        Self::Millimetres,
    ];
}
