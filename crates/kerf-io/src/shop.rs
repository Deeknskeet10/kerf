// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a project is taken to the shop with: the cut list, the cutting
//! layout and the shopping list
//! (`docs/adr/0015-shop-lists-and-the-cutting-layout.md`).
//!
//! Everything here is worked out from the document and from what
//! `kerf_joints::derive` gives, in whole nanometres, with no kernel and no
//! float. None of it is saved. The lists hold lengths and keys, not text:
//! [`words`] turns them into what the app, the command line and the files
//! show, so that all of them say a thing the same way.
//!
//! - [`cut_list`]: every part at its size to cut, the same pieces of wood
//!   on one line.
//! - [`plan`]: what the parts are cut from. Boards, by the board rule;
//!   sheets, counted by strips; hardwood, by volume; and stock that lists
//!   no lengths, by its total.
//! - [`shopping_list`]: what to buy, read off a plan.
//!
//! The rules are the ADR's, and each is one a woodworker can follow with a
//! pencil. `docs/milestone-3-plan.md` works the reference project through
//! by hand, and `tests/reference_bench.rs` holds this module to it.

use kerf_core::{
    JointId, LayerId, Length, Part, PartId, PartSize, Saw, SizeNote, SpeciesId, StockId,
};
pub use kerf_joints::{Size, Source};

/// Which parts a list covers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Scope {
    /// Every part of the project, whatever its layer shows.
    #[default]
    Project,
    /// The parts in these layers.
    Layers(Vec<LayerId>),
    /// These parts.
    Parts(Vec<PartId>),
}

impl Scope {
    /// Whether the list covers `part`.
    #[must_use]
    pub fn covers(&self, part: &Part) -> bool {
        match self {
            Self::Project => true,
            Self::Layers(layers) => layers.contains(&part.layer),
            Self::Parts(parts) => parts.contains(&part.id),
        }
    }
}

/// One line of the cut list: parts that are the same piece of wood.
///
/// Parts share a line when their species, their stock, their three sizes
/// to cut, their three stored sizes, their notes and their flag are equal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutLine {
    /// The wood.
    pub species: SpeciesId,
    /// The stock.
    pub stock: StockId,
    /// The parts, in the document's order. How many there are is the
    /// line's quantity.
    pub parts: Vec<PartId>,
    /// Each name among them with how many parts have it, in the order the
    /// names first come.
    pub names: Vec<(String, usize)>,
    /// The layers the parts are in, in the document's order of layers.
    pub layers: Vec<LayerId>,
    /// The piece of wood to cut: the part's blank, its tenons included.
    pub to_cut: PartSize,
    /// The sizes the part is stored at: its length is from shoulder to
    /// shoulder. Equal to `to_cut` where no joint grows the part.
    pub stored: PartSize,
    /// What to say about the size: ripped, planed, larger than the stock.
    pub notes: Vec<SizeNote>,
    /// A joint of these parts does not fit, so the size to cut is missing
    /// whatever that joint would add.
    pub unsure: bool,
}

/// The cut list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CutList {
    /// The lines: by the species' name, then by the stock's name with its
    /// numbers compared by value, then longest first, widest first,
    /// thickest first, and then by the lowest part number on the line.
    pub lines: Vec<CutLine>,
    /// What the joints of the listed parts bring with them that is made
    /// in the shop: loose tenons, splines, pegs, wedges. They are not
    /// parts: no species, no stock, not laid out, not in the wood to buy
    /// (`docs/adr/0020-what-a-joint-brings-with-it.md`).
    pub also_make: Vec<Accessories>,
    /// The joints of the listed parts that do not fit, in the order of their
    /// numbers. Such a joint brings nothing with it, so what it would need
    /// is missing from `also_make`.
    pub misfits: Vec<JointId>,
}

/// Things the joints bring with them of one label, source and size,
/// counted together (`docs/adr/0020-what-a-joint-brings-with-it.md`).
///
/// One is counted where the part it sits in is in the list's scope and
/// its joint fits. A joint that does not fit brings nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accessories {
    /// What they are: `dowel`, `loose tenon`.
    pub label: &'static str,
    /// Bought or made.
    pub source: Source,
    /// Their size: for those `trimmed`, the blank to cut.
    pub size: Size,
    /// Whether they are cut larger than the room they fill and sawn off
    /// once driven home: pegs, wedges (`kerf_joints::Accessory::trimmed`).
    /// The lists name them so ([`words::listed`]) and say once what to do
    /// ([`words::TO_TRIM`]). Two of the same label and size are not counted
    /// together where one is trimmed and the other is not.
    pub trimmed: bool,
    /// How many.
    pub count: usize,
    /// The parts they sit in, each once, in the document's order.
    pub parts: Vec<PartId>,
}

/// One part on a board or on a strip of a sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Piece {
    /// The part.
    pub part: PartId,
    /// Its length to cut.
    pub length: Length,
}

/// One board to buy, and the parts cut from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    /// The length it is bought at: one of the lengths its stock lists.
    pub length: Length,
    /// The parts, in the order they were laid on it: longest first.
    pub pieces: Vec<Piece>,
    /// What is left: the board less its parts, less the cuts between them,
    /// less one more cut to free the last part, and never less than
    /// nothing.
    pub left_over: Length,
}

/// How much `cuts` cuts of the saw's blade take more than the `spare` wood
/// left for them, where the layout did not allow for the blade (ADR 0015,
/// "Amended after the woodworking review"). `None` where the blade was
/// allowed for, has no width, or fits in what is spare.
fn short(cuts: usize, spare: Length, saw: Saw) -> Option<Length> {
    if saw.allow_kerf || !saw.kerf.is_positive() || cuts == 0 {
        return None;
    }
    let take = i128::try_from(cuts)
        .unwrap_or(i128::MAX)
        .saturating_mul(i128::from(saw.kerf.nm()));
    let spare = i128::from(spare.nm().max(0));
    (take > spare).then(|| Length::from_nm(i64::try_from(take - spare).unwrap_or(i64::MAX)))
}

/// What is left of `room` once `sizes` are laid side by side with one
/// `allowance` between each two, never less than nothing.
fn spare(room: Length, sizes: impl Iterator<Item = Length>, allowance: Length) -> Length {
    let mut count: i128 = 0;
    let mut used: i128 = 0;
    for size in sizes {
        used = used.saturating_add(i128::from(size.nm()));
        count += 1;
    }
    let between = (count - 1)
        .max(0)
        .saturating_mul(i128::from(allowance.nm().max(0)));
    let left = i128::from(room.nm()) - used.saturating_add(between);
    // What is left is at most `room`, so it fits an `i64`.
    Length::from_nm(i64::try_from(left.max(0)).unwrap_or(0))
}

impl Board {
    /// The cuts between its parts: one fewer than its parts, and none for
    /// a board with none.
    #[must_use]
    pub fn cuts(&self) -> usize {
        self.pieces.len().saturating_sub(1)
    }

    /// Where the layout did not allow for the blade, how much the cuts
    /// between the parts take more than the board has left over: `None`
    /// where the blade was allowed for, has no width, or fits.
    #[must_use]
    pub fn short_by(&self, saw: Saw) -> Option<Length> {
        short(self.cuts(), self.left_over, saw)
    }
}

/// The boards for the parts of one species cut from one stock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Boards {
    /// The wood.
    pub species: SpeciesId,
    /// The stock.
    pub stock: StockId,
    /// The boards, in the order they were started.
    pub boards: Vec<Board>,
    /// Parts longer than the longest length the stock lists. They are on
    /// no board.
    pub too_long: Vec<Piece>,
}

/// The parts of one species cut from a stock that lists no lengths. There
/// is nothing to lay them out on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unlisted {
    /// The wood.
    pub species: SpeciesId,
    /// The stock.
    pub stock: StockId,
    /// The parts, longest first.
    pub pieces: Vec<Piece>,
    /// Their lengths to cut, added up, with nothing for the saw.
    pub total: Length,
    /// The longest of them.
    pub longest: Length,
}

/// A strip ripped from a sheet, as long as the sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Strip {
    /// Its width: the width to cut of its first part.
    pub width: Length,
    /// The parts cut from it along its length, in the order they were
    /// laid on it.
    pub pieces: Vec<Piece>,
}

/// One sheet to buy, and the strips ripped from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheet {
    /// The strips, widest first.
    pub strips: Vec<Strip>,
}

/// The sheets for the parts of one species cut from one sheet stock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheets {
    /// The wood.
    pub species: SpeciesId,
    /// The stock.
    pub stock: StockId,
    /// The width of one sheet.
    pub width: Length,
    /// The length of one sheet.
    pub length: Length,
    /// The sheets, in the order they were started.
    pub sheets: Vec<Sheet>,
    /// Parts wider or longer than a sheet. They are on no sheet.
    pub too_big: Vec<PartId>,
}

/// What one strip of a sheet leaves for its crosscuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StripMarks {
    /// Its width.
    pub width: Length,
    /// The crosscuts between its parts: one fewer than its parts.
    pub cuts: usize,
    /// What is left of the sheet's length along it, as laid out.
    pub spare: Length,
    /// How much its crosscuts take more than `spare`, where the blade was
    /// not allowed for; as [`Board::short_by`].
    pub short_by: Option<Length>,
    /// It uses the sheet's full length: nothing is left along it.
    pub full_length: bool,
}

/// What one sheet leaves for its cuts, across it and along each strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetMarks {
    /// The rips between its strips: one fewer than its strips.
    pub rips: usize,
    /// What is left of the sheet's width, as laid out.
    pub spare: Length,
    /// How much the rips take more than `spare`, where the blade was not
    /// allowed for; as [`Board::short_by`].
    pub short_by: Option<Length>,
    /// It uses the sheet's full width: nothing is left across it.
    pub full_width: bool,
    /// Each strip, in the sheet's order.
    pub strips: Vec<StripMarks>,
}

impl SheetMarks {
    /// Whether anything is marked: tight across or along a strip, or full
    /// width or length.
    #[must_use]
    pub fn any(&self) -> bool {
        self.short_by.is_some()
            || self.full_width
            || self
                .strips
                .iter()
                .any(|strip| strip.short_by.is_some() || strip.full_length)
    }
}

impl Sheets {
    /// What `sheet`, one of these, leaves for its cuts with `saw`: across
    /// it, the rips between strips against what is left of its width;
    /// along each strip, the crosscuts against what is left of its length;
    /// and whether it is used to its full width or a strip to its full
    /// length, which is marked whatever the switch says.
    #[must_use]
    pub fn marks(&self, sheet: &Sheet, saw: Saw) -> SheetMarks {
        let allowance = saw.allowance();
        let rips = sheet.strips.len().saturating_sub(1);
        let across = spare(
            self.width,
            sheet.strips.iter().map(|strip| strip.width),
            allowance,
        );
        let strips = sheet
            .strips
            .iter()
            .map(|strip| {
                let cuts = strip.pieces.len().saturating_sub(1);
                let along = spare(
                    self.length,
                    strip.pieces.iter().map(|piece| piece.length),
                    allowance,
                );
                StripMarks {
                    width: strip.width,
                    cuts,
                    spare: along,
                    short_by: short(cuts, along, saw),
                    full_length: !strip.pieces.is_empty() && along == Length::ZERO,
                }
            })
            .collect();
        SheetMarks {
            rips,
            spare: across,
            short_by: short(rips, across, saw),
            full_width: !sheet.strips.is_empty() && across == Length::ZERO,
            strips,
        }
    }
}

/// An amount of wood, exactly: so many cubic nanometres.
///
/// A part of the largest size a document holds is under 2^108 of them, so
/// more than a million such parts can be added before the count is full.
/// Adding past that stops at the most the count holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Volume {
    /// Cubic nanometres.
    pub cubic_nm: u128,
}

/// The hardwood of one species from one stock, bought by volume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hardwood {
    /// The wood.
    pub species: SpeciesId,
    /// The stock.
    pub stock: StockId,
    /// The parts, in the document's order.
    pub parts: Vec<PartId>,
    /// The thickness the volume is counted on: the stock's rough
    /// thickness, or `None` where it has none and each part is counted on
    /// its own thickness to cut.
    pub rough_thickness: Option<Length>,
    /// The volume in the parts: for each part the thickness counted on,
    /// times its width to cut, times its length to cut. Nothing is added
    /// for waste.
    pub volume: Volume,
    /// The longest length to cut among the parts.
    pub longest: Length,
    /// The widest width to cut among the parts.
    pub widest: Length,
}

/// What the parts in a scope are cut from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The saw the plan was laid out for.
    pub saw: Saw,
    /// Stock bought by the piece that lists lengths, one entry for each
    /// species and stock.
    pub boards: Vec<Boards>,
    /// Stock bought by the piece that lists no lengths.
    pub unlisted: Vec<Unlisted>,
    /// Sheets.
    pub sheets: Vec<Sheets>,
    /// Hardwood.
    pub hardwood: Vec<Hardwood>,
    /// Parts in the plan whose size to cut is not sure, because a joint of
    /// theirs does not fit. In the document's order.
    pub unsure: Vec<PartId>,
    /// What the joints of the parts in the plan bring with them that is
    /// bought: dowels, biscuits, screws. Nothing is laid out for them; the
    /// shopping list counts them under its hardware.
    pub hardware: Vec<Accessories>,
    /// The joints of the parts in the plan that do not fit, in the order of
    /// their numbers: what they would need is missing from `hardware`.
    pub misfits: Vec<JointId>,
}

/// How one species of one stock is bought.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Buy {
    /// So many boards of each length, shortest length first.
    Boards(Vec<(Length, usize)>),
    /// The stock lists no lengths: the pieces, their total and the longest.
    InAll {
        /// The parts' lengths to cut, added up.
        total: Length,
        /// The longest of them.
        longest: Length,
        /// How many pieces.
        pieces: usize,
        /// The total with the saw's allowance for each cut between two
        /// pieces: equal to `total` with the blade not allowed for or one
        /// piece. A sum past the most a length holds stops there.
        with_cuts: Length,
    },
    /// So many sheets of this size.
    Sheets {
        /// How many.
        count: usize,
        /// The width of one.
        width: Length,
        /// The length of one.
        length: Length,
    },
    /// By volume.
    Hardwood {
        /// The volume in the parts, with nothing added for waste.
        volume: Volume,
        /// The thickness it was counted on, or `None` where the stock has
        /// no rough thickness and the parts' own was used.
        rough_thickness: Option<Length>,
        /// The longest length to cut among the parts.
        longest: Length,
        /// The widest width to cut among the parts.
        widest: Length,
    },
}

/// One line of the shopping list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShoppingLine {
    /// The wood.
    pub species: SpeciesId,
    /// The stock.
    pub stock: StockId,
    /// What to buy.
    pub buy: Buy,
    /// Parts of this species and stock that the line does not cover,
    /// because they are too long for any board or too big for a sheet.
    pub left_out: Vec<PartId>,
    /// Parts of this species and stock whose size to cut is not sure,
    /// because a joint of theirs does not fit. In the document's order.
    pub unsure: Vec<PartId>,
    /// How many of the line's boards or sheets are tight, or for a sheet
    /// used to its full width or length: see [`Board::short_by`] and
    /// [`Sheets::marks`].
    pub tight: usize,
}

/// What one species comes to on the shopping list, for each way it is
/// bought (ADR 0015: "Each species has its totals").
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BuyTotals {
    /// Boards bought by the piece, of every stock that lists lengths. Their
    /// lengths are not added up: a foot of 2x4 and a foot of 2x6 are not
    /// one total.
    pub boards: usize,
    /// For each stock that lists no lengths, the total length of its
    /// parts, in the list's order. A sum past the most a length holds
    /// stops there.
    pub in_all: Vec<(StockId, Length)>,
    /// Sheets, of every size.
    pub sheets: usize,
    /// Hardwood, the volume in the parts, or `None` where none is bought
    /// by volume.
    pub volume: Option<Volume>,
}

/// The shopping list: in the cut list's order of species and stock.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShoppingList {
    /// The lines.
    pub lines: Vec<ShoppingLine>,
    /// The hardware: what the joints bring with them that is bought, by
    /// label and then by size.
    pub hardware: Vec<Accessories>,
    /// The joints that do not fit, as [`Plan::misfits`].
    pub misfits: Vec<JointId>,
}

mod accessories;
mod buy;
pub mod csv;
mod layout;
mod list;
mod order;
pub mod table;
mod volume;
pub mod words;

#[cfg(test)]
pub(crate) mod fixings;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_accessories;
#[cfg(test)]
mod tests_trimmed;

pub use accessories::{accessories, misfits};
pub use buy::shopping_list;
pub use layout::{count_sheets, lay_out, plan};
pub use list::cut_list;
pub use volume::{BOARD_FOOT_CUBIC_INCHES, CUBIC_NM_PER_BOARD_FOOT, CUBIC_NM_PER_CUBIC_METRE};
