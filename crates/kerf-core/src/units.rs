// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How lengths are shown to the user and read from what the user types.
//!
//! Inches or metric is a setting of the project and changes only what is
//! shown: the model holds nanometres either way (`AGENTS.md`). Every length
//! the app shows and every length field it reads goes through this module,
//! so the whole app agrees on one spelling.

/// The units a project shows its lengths in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Units {
    /// Inches with a fraction, as a tape measure reads: `28 1/2`.
    FractionalInches,
    /// Inches with a decimal point: `28.5`.
    DecimalInches,
    /// Millimetres: `723.9`.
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
