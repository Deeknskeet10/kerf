// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Wood species: what a part is made of, apart from its size.
//!
//! A species has a name and a colour to draw it in. It holds no physical
//! data yet; when it does, each figure needs a source, as stock sizes do.

use crate::SpeciesId;

/// A colour as a screen shows it: red, green and blue from 0 to 255.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Colour {
    /// How much red.
    pub red: u8,
    /// How much green.
    pub green: u8,
    /// How much blue.
    pub blue: u8,
}

impl Colour {
    /// The colour with these three amounts.
    #[must_use]
    pub const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }
}

/// The broad kind of a species, for grouping in lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpeciesKind {
    /// Wood from a conifer, such as pine or fir.
    Softwood,
    /// Wood from a broad-leaved tree, such as oak or maple.
    Hardwood,
    /// The face or the make-up of a panel, such as birch plywood or MDF.
    Panel,
}

/// A wood species, as a catalogue lists it and a project keeps a copy of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Species {
    /// The key parts name it by.
    pub id: SpeciesId,
    /// The name shown to the user, such as `Red oak`.
    pub name: String,
    /// Its broad kind.
    pub kind: SpeciesKind,
    /// The colour its parts are drawn in.
    pub colour: Colour,
}
