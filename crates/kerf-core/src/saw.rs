// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The saw: how wide its blade cuts, and whether a cutting layout leaves
//! room for that.
//!
//! A saw turns a strip of wood as wide as its blade into dust: its kerf.
//! Four parts of 24 in do not come out of a board of 96 in, because the
//! three cuts between them take wood as well. A cutting layout that leaves
//! one blade width for every cut says so before the board is bought.
//!
//! Some woodworkers allow for the blade at the saw instead, by cutting on
//! the waste side of the line, and want the layout to leave it out. So the
//! setting is a width and a switch (`docs/SPEC.md`, milestone 3, added by
//! the user on 2026-12-24).
//!
//! The setting is about the layout and the shopping list alone. It never
//! changes a part's size, in the model or in the cut list.

use crate::Length;

/// The project's saw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Saw {
    /// The width of the blade's cut. From nothing up to [`Saw::WIDEST`].
    pub kerf: Length,
    /// Whether a cutting layout leaves one blade width for every cut. Off,
    /// it leaves none, and the woodworker allows for the blade at the saw.
    pub allow_kerf: bool,
}

impl Saw {
    /// The kerf a new project starts with: 1/8 in, the figure
    /// `docs/SPEC.md` gives for milestone 3. It is a setting's starting
    /// value and not the size of any stock.
    pub const USUAL_KERF: Length = Length::from_nm(Length::NM_PER_INCH / 8);

    /// The widest kerf a project may hold: 1 in. No blade a part is cut to
    /// length with is near it, and a kerf mistyped as `18` for `1/8` is
    /// refused and not laid out.
    pub const WIDEST: Length = Length::from_nm(Length::NM_PER_INCH);

    /// What a layout leaves for each cut: the kerf with the switch on,
    /// nothing with it off.
    #[must_use]
    pub const fn allowance(self) -> Length {
        if self.allow_kerf {
            self.kerf
        } else {
            Length::ZERO
        }
    }

    /// Whether the kerf is one a project may hold: not less than nothing
    /// and not more than [`Saw::WIDEST`].
    #[must_use]
    pub fn is_in_order(self) -> bool {
        Length::ZERO <= self.kerf && self.kerf <= Self::WIDEST
    }
}

impl Default for Saw {
    /// A blade 1/8 in wide, allowed for in the layout.
    fn default() -> Self {
        Self {
            kerf: Self::USUAL_KERF,
            allow_kerf: true,
        }
    }
}
