// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Stock: what a part is cut from, and which of its sizes are given.
//!
//! A 2x4 comes with its width and thickness. A part cut from a sheet of
//! plywood has whatever width the user chooses, up to the sheet's. And the
//! sheet itself is sold by a name such as 3/4 and comes at some thickness
//! between a least and a most that its standard allows, so the user
//! measures it. So each side of a stock's section is one of three kinds:
//! [`Dimension::Fixed`], and a part takes it; [`Dimension::Range`], and a
//! part takes the least until the user gives what was measured; or
//! [`Dimension::Free`], and a part carries its own
//! (`docs/adr/0008-the-document-model.md`).
//!
//! The types are here so that a document can hold a copy of the stock it
//! uses and open the same on another machine. `kerf-catalog` fills them in
//! from its data files, where every size has a source. No size is written in
//! this crate.

use crate::{Length, SpeciesId, StockId};

/// One of the two sides of a part's section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    /// Across the width: a part's X.
    Width,
    /// Across the thickness: a part's Y.
    Thickness,
}

/// One side of a stock's section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dimension {
    /// The stock comes at this size, and a part takes it unless the part
    /// says otherwise.
    Fixed(Length),
    /// The stock comes at some size from `least` to `most`, and which one
    /// is found by measuring the piece: a sheet of plywood is made to a
    /// thickness between two limits. A part that takes the stock as it
    /// comes is drawn at the least. A part given a size of its own anywhere
    /// from the least to the most is the stock as it was measured, with
    /// nothing planed or ripped.
    Range {
        /// The least the stock is made at.
        least: Length,
        /// The most the stock is made at.
        most: Length,
    },
    /// The stock does not settle this size: the user sets it on each part.
    Free {
        /// The size a new part starts with.
        suggested: Length,
        /// The most the stock can give, such as the width of a sheet.
        /// `None` where there is no such limit.
        most: Option<Length>,
    },
}

impl Dimension {
    /// The size a new part starts with: the stock's own size, the least of
    /// a range, or the suggested size of a free side.
    #[must_use]
    pub const fn starting(self) -> Length {
        match self {
            Self::Fixed(size)
            | Self::Range { least: size, .. }
            | Self::Free {
                suggested: size, ..
            } => size,
        }
    }

    /// The size a part has when it takes the stock as it comes, if the
    /// stock settles one: its fixed size, or the least of a range.
    #[must_use]
    pub const fn fixed(self) -> Option<Length> {
        match self {
            Self::Fixed(size) | Self::Range { least: size, .. } => Some(size),
            Self::Free { .. } => None,
        }
    }

    /// The most the stock can give on this side: its fixed size, the most
    /// of a range, or the limit of a free one.
    #[must_use]
    pub const fn most(self) -> Option<Length> {
        match self {
            Self::Fixed(size) | Self::Range { most: size, .. } => Some(size),
            Self::Free { most, .. } => most,
        }
    }
}

/// The group a kind of stock is listed under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    /// Softwood less than 2 in thick by name, such as a 1x6.
    Board,
    /// Softwood from 2 in to 4 in thick by name, such as a 2x4 or a 4x4.
    Dimension,
    /// Softwood 5 in thick or more by name.
    Timber,
    /// Hardwood sold by the quarter of an inch of thickness.
    Hardwood,
    /// A panel: plywood, MDF, hardboard or OSB.
    Sheet,
    /// Anything else, including stock the user describes.
    Other,
}

/// Which way the grain of a kind of stock runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Grain {
    /// Along the length, as in every board, and as the face of a plywood
    /// sheet runs along the sheet's length.
    AlongLength,
    /// The stock has no grain direction, as with MDF.
    None,
}

/// A kind of stock, as a catalogue lists it and a project keeps a copy of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stock {
    /// The key parts name it by.
    pub id: StockId,
    /// The name it is sold and listed by, such as `2x4`.
    pub name: String,
    /// The group it is listed under.
    pub category: Category,
    /// Across a part's width, its X.
    pub width: Dimension,
    /// Across a part's thickness, its Y.
    pub thickness: Dimension,
    /// The length a new part starts with.
    pub suggested_length: Length,
    /// The lengths it is sold in, shortest first. For a sheet this is the
    /// one length of the sheet. Empty where no source gives them.
    pub lengths: Vec<Length>,
    /// Which way the grain runs.
    pub grain: Grain,
    /// The species it is usually sold in, the commonest first. A part may
    /// still be given any species.
    pub species: Vec<SpeciesId>,
    /// Where the sizes were read and what they measure, in words.
    pub source: String,
    /// The thickness it is named and counted by, where that is not the
    /// thickness a part is drawn at. Hardwood is sold by its thickness as
    /// sawn, before it is surfaced, and a board foot is counted on that: a
    /// 4/4 board is counted 1 in thick although a part cut from it is
    /// thinner. `None` for stock that is not sold by volume, and where no
    /// source gives the figure.
    pub rough_thickness: Option<Length>,
}

impl Stock {
    /// The given side of the section.
    #[must_use]
    pub const fn side(&self, side: Side) -> Dimension {
        match side {
            Side::Width => self.width,
            Side::Thickness => self.thickness,
        }
    }

    /// The longest length it is sold in, if any is known.
    #[must_use]
    pub fn longest(&self) -> Option<Length> {
        self.lengths.iter().copied().max()
    }
}
