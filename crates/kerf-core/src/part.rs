// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A part: a piece cut from stock.
//!
//! A part holds what the user decided: which stock, which species, which
//! layer, how long, and where it stands. Its shape is worked out from that
//! and never saved (`AGENTS.md`).
//!
//! The section follows the stock where the stock settles it, and is the
//! part's own where the stock leaves it free or the user says otherwise
//! ([`Sizing`]). A part made narrower or thinner than its stock has been
//! ripped or planed, and [`size_notes`] says so: that is a real operation in
//! the shop, and the cut list must show it. Stock that comes at some size
//! between a least and a most, as a sheet of plywood does, is not planed to
//! a size between those two: that size is the sheet as the user measured
//! it.

use crate::units::{Units, show};
use crate::{
    Axis, Dimension, GroupId, LayerId, Length, PartId, Placement, Side, SpeciesId, Stock, StockId,
};

/// Where one side of a part's section comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sizing {
    /// The size the stock comes at.
    Stock,
    /// The part's own size: set by the user where the stock leaves the side
    /// free, or given in place of the stock's.
    Own(Length),
}

/// A part of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// Its number. It never changes while the part exists.
    pub id: PartId,
    /// The name shown to the user. Parts may share a name.
    pub name: String,
    /// The stock it is cut from.
    pub stock: StockId,
    /// The wood it is made of.
    pub species: SpeciesId,
    /// The layer it is in.
    pub layer: LayerId,
    /// Its length from shoulder to shoulder, along its Z
    /// (`docs/adr/0002-length-model.md`).
    pub length: Length,
    /// Across its width, its X.
    pub width: Sizing,
    /// Across its thickness, its Y.
    pub thickness: Sizing,
    /// Where it stands.
    pub placement: Placement,
    /// The group it is selected with, if any (ADR 0018).
    pub group: Option<GroupId>,
}

impl Part {
    /// A new part of `stock`, at the sizes the stock starts a part with:
    /// its own size where it has one, the least where it comes within a
    /// range, the suggested size where a side is free, and the suggested
    /// length.
    #[must_use]
    pub fn of_stock(
        id: PartId,
        name: impl Into<String>,
        stock: &Stock,
        species: SpeciesId,
        layer: LayerId,
        placement: Placement,
    ) -> Self {
        let starting = |dimension: Dimension| match dimension {
            Dimension::Fixed(_) | Dimension::Range { .. } => Sizing::Stock,
            Dimension::Free { suggested, .. } => Sizing::Own(suggested),
        };
        Self {
            id,
            name: name.into(),
            stock: stock.id.clone(),
            species,
            layer,
            length: stock.suggested_length,
            width: starting(stock.width),
            thickness: starting(stock.thickness),
            placement,
            group: None,
        }
    }

    /// Where the given side of the section comes from.
    #[must_use]
    pub const fn sizing(&self, side: Side) -> Sizing {
        match side {
            Side::Width => self.width,
            Side::Thickness => self.thickness,
        }
    }

    /// The part's three sizes, given the stock it names.
    #[must_use]
    pub fn size(&self, stock: &Stock) -> PartSize {
        let across = |side: Side| match self.sizing(side) {
            Sizing::Own(size) => size,
            // A document does not hold a part that leans on a size its
            // stock leaves free. If one is asked about anyway, it gets the
            // size a new part would start with.
            Sizing::Stock => stock.side(side).starting(),
        };
        PartSize {
            width: across(Side::Width),
            thickness: across(Side::Thickness),
            length: self.length,
        }
    }
}

/// The three sizes of a part, in its own frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PartSize {
    /// Across the width: along the part's X.
    pub width: Length,
    /// Across the thickness: along the part's Y.
    pub thickness: Length,
    /// From shoulder to shoulder: along the part's Z.
    pub length: Length,
}

impl PartSize {
    /// The size along one of the part's own axes.
    #[must_use]
    pub const fn along(self, axis: Axis) -> Length {
        match axis {
            Axis::X => self.width,
            Axis::Y => self.thickness,
            Axis::Z => self.length,
        }
    }
}

/// Something about a part's size that the user and the cut list should be
/// told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SizeNote {
    /// The part is narrower than its stock: it is ripped.
    Ripped {
        /// The width the stock comes at.
        from: Length,
        /// The width of the part.
        to: Length,
    },
    /// The part is thinner than its stock: it is planed or resawn.
    Planed {
        /// The thickness the stock comes at.
        from: Length,
        /// The thickness of the part.
        to: Length,
    },
    /// The part is larger on one side than its stock can give.
    LargerThanStock {
        /// Which side.
        side: Side,
        /// The most the stock gives.
        stock: Length,
        /// The size of the part.
        part: Length,
    },
    /// The part is smaller on one side than its stock is made. The stock
    /// comes at some size between a least and a most, and the part is below
    /// the least: no piece sold under that name is so small. This is not a
    /// rip or a pass through the planer, which nobody gives a sheet of
    /// plywood. Either the size was mistyped, or the part wants the next
    /// stock down.
    SmallerThanStock {
        /// Which side.
        side: Side,
        /// The least the stock is made at.
        least: Length,
        /// The size of the part.
        part: Length,
    },
    /// The part is longer than the longest length its stock is sold in.
    LongerThanStock {
        /// The longest length sold.
        longest: Length,
        /// The length of the part.
        part: Length,
    },
}

impl SizeNote {
    /// The note in the words of the shop, with its lengths shown in
    /// `units`: `ripped from 3 1/2" to 3" wide`. The app's panel and the
    /// command-line tool both say it this way.
    #[must_use]
    pub fn describe(&self, units: Units) -> String {
        let shown = |length: Length| show(length, units).to_string();
        match *self {
            Self::Ripped { from, to } => {
                format!("ripped from {} to {} wide", shown(from), shown(to))
            }
            Self::Planed { from, to } => {
                format!("planed from {} to {} thick", shown(from), shown(to))
            }
            Self::LargerThanStock { side, stock, part } => {
                let more = match side {
                    Side::Width => "wider",
                    Side::Thickness => "thicker",
                };
                format!(
                    "{more} than its stock: {} against {}",
                    shown(part),
                    shown(stock)
                )
            }
            Self::SmallerThanStock { side, least, part } => {
                let less = match side {
                    Side::Width => "narrower",
                    Side::Thickness => "thinner",
                };
                format!(
                    "{less} than the stock is made: {} against at least {}",
                    shown(part),
                    shown(least)
                )
            }
            Self::LongerThanStock { longest, part } => format!(
                "longer than the longest length listed: {} against {}",
                shown(part),
                shown(longest)
            ),
        }
    }
}

/// What should be said about the size of `part`, cut from `stock`. Empty
/// for a part that takes its stock as it comes, and for one whose own size
/// lies within the range its stock comes in, both ends included.
#[must_use]
pub fn size_notes(part: &Part, stock: &Stock) -> Vec<SizeNote> {
    let mut notes = Vec::new();
    for side in [Side::Width, Side::Thickness] {
        let Sizing::Own(own) = part.sizing(side) else {
            continue;
        };
        let dimension = stock.side(side);
        match dimension {
            Dimension::Fixed(from) if own < from => notes.push(match side {
                Side::Width => SizeNote::Ripped { from, to: own },
                Side::Thickness => SizeNote::Planed { from, to: own },
            }),
            // From the least to the most is the stock as it was measured,
            // and nothing is said. Below the least is not a cut: the stock
            // is not made that small.
            Dimension::Range { least, .. } if own < least => {
                notes.push(SizeNote::SmallerThanStock {
                    side,
                    least,
                    part: own,
                });
            }
            Dimension::Fixed(_) | Dimension::Range { .. } | Dimension::Free { .. } => {}
        }
        match dimension.most() {
            Some(most) if own > most => notes.push(SizeNote::LargerThanStock {
                side,
                stock: most,
                part: own,
            }),
            _ => {}
        }
    }
    match stock.longest() {
        Some(longest) if part.length > longest => notes.push(SizeNote::LongerThanStock {
            longest,
            part: part.length,
        }),
        _ => {}
    }
    notes
}
