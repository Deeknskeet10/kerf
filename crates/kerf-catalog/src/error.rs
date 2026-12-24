// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What can be wrong with a stock data file.
//!
//! Each rule of `docs/adr/0006-stock-data-sources.md` has its own variant.
//! A message is written for the person adding a stock size: it names the
//! entry, says what is wrong with it, and where it can, what to write.

use std::fmt;

use kerf_core::{Length, ParseLengthError};

use crate::Side;
use crate::load::{MM_ROUNDING, SCHEMA};

/// One entry of a data file, as an error names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// A `[[source]]`, by its designation.
    Source(String),
    /// A `[[size]]` row, by its key.
    Size(String),
    /// A `[[stock]]` entry, by its name.
    Stock(String),
    /// An entry that lacks the field it is named by, so it is counted
    /// instead: the first `[[size]]` in the file is number 1.
    Unnamed {
        /// The list it is in: `source`, `size` or `stock`.
        list: &'static str,
        /// Its place in that list, counted from 1.
        position: usize,
    },
}

impl fmt::Display for Entry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(designation) => write!(formatter, "source `{designation}`"),
            Self::Size(key) => write!(formatter, "size row `{key}`"),
            Self::Stock(name) => write!(formatter, "stock `{name}`"),
            Self::Unnamed { list, position } => {
                write!(formatter, "[[{list}]] entry number {position}")
            }
        }
    }
}

/// Why a stock data file was refused.
///
/// A file is refused whole on its first fault. No size from a file with a
/// fault in it reaches the rest of Kerf.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CatalogError {
    /// The text is not TOML, a value has the wrong type, or a field is not
    /// one Kerf knows. A misspelt field name lands here. `message` shows the
    /// line.
    #[error("the stock data file cannot be read.\n{message}")]
    Toml {
        /// The TOML reader's message, with the line it points at.
        message: String,
    },

    /// The file does not say which schema it is written in.
    #[error(
        "the stock data file has no `schema` line: it starts with `schema = {}`",
        SCHEMA
    )]
    NoSchema,

    /// The file is written in a schema this version of Kerf does not read.
    #[error(
        "the stock data file says `schema = {found}`, and this version of Kerf reads only \
         `schema = {}`",
        SCHEMA
    )]
    UnknownSchema {
        /// The value of `schema`, as the file writes it.
        found: String,
    },

    /// A field that every entry of this kind must have is absent or empty.
    #[error("{entry} has no `{field}`, or it is empty")]
    Missing {
        /// The entry.
        entry: Entry,
        /// The field, written as in the file: `edition`, `cite.table`.
        field: &'static str,
    },

    /// Two entries of one kind share a name.
    #[error("there is more than one {entry}: each needs a name of its own")]
    Duplicate {
        /// The entry, by the name both carry.
        entry: Entry,
    },

    /// A field that takes a word from a short list holds something else.
    #[error("{entry}: `{field}` is \"{found}\", which Kerf does not know: write {allowed}")]
    NotOneOf {
        /// The entry.
        entry: Entry,
        /// The field.
        field: &'static str,
        /// What the file holds.
        found: String,
        /// The words the field takes, ready to print.
        allowed: &'static str,
    },

    /// A source's checksum is not a SHA-256 checksum.
    #[error(
        "source `{designation}`: `sha256` is \"{found}\", which is not a SHA-256 checksum: \
         write the 64 digits, each 0 to 9 or a to f, that `sha256sum` prints for the file"
    )]
    BadChecksum {
        /// The source.
        designation: String,
        /// What the file holds.
        found: String,
    },

    /// The day a source was retrieved is not a date.
    #[error(
        "source `{designation}`: `retrieved` is {found}, which is not a day: write the date \
         with no quotes and no time, year first, like 2000-06-01"
    )]
    NotADay {
        /// The source.
        designation: String,
        /// The value, as the file writes it.
        found: String,
    },

    /// A source is recorded as having no pages.
    #[error(
        "source `{designation}`: `pages` is 0: write how many pages the file has, so that \
         each cited page can be checked against it"
    )]
    NoPages {
        /// The source.
        designation: String,
    },

    /// A printed size is not text the length parser reads.
    #[error("size row `{size}`: `{field}` is not a length: {error}")]
    BadLength {
        /// The row's key.
        size: String,
        /// `inch` or `mm`.
        field: &'static str,
        /// The parser's reason.
        error: ParseLengthError,
    },

    /// A printed size is in the other field's unit.
    #[error(
        "size row `{size}`: `{field}` is \"{found}\", which is in the wrong unit: `inch` holds \
         the size the table prints in inches and ends in \" in\", `mm` holds the size it \
         prints in millimetres and ends in \" mm\""
    )]
    WrongUnit {
        /// The row's key.
        size: String,
        /// `inch` or `mm`.
        field: &'static str,
        /// What the file holds.
        found: String,
    },

    /// A size row holds a size of nothing.
    #[error("size row `{size}`: `inch` is zero, and no stock has a side of no size")]
    ZeroSize {
        /// The row's key.
        size: String,
    },

    /// An inch size is not a whole number of 1/64 in.
    #[error(
        "size row `{size}`: `inch` is \"{found}\", which is not a whole number of 1/64 in. \
         Kerf keeps inch sizes on that grid: check the fraction against the table"
    )]
    OffInchGrid {
        /// The row's key.
        size: String,
        /// What the file holds.
        found: String,
    },

    /// The inch value and the millimetre value of one row are further apart
    /// than the table's rounding allows, so one of them was mistyped.
    #[error(
        "size row `{size}`: `inch` is \"{inch}\" and `mm` is \"{mm}\", which are {} nm apart. \
         The printed table rounds to 0.1 mm, so they may differ by {} nm at most: one of the \
         two was mistyped",
        .apart.nm(),
        MM_ROUNDING.nm()
    )]
    PrintedSizesDisagree {
        /// The row's key.
        size: String,
        /// The inch value, as the file writes it.
        inch: String,
        /// The millimetre value, as the file writes it.
        mm: String,
        /// How far apart the two are.
        apart: Length,
    },

    /// A size row does not say where it was read.
    #[error(
        "size row `{size}` has no citation: every size needs `cite.source`, `cite.table`, \
         `cite.page` and `cite.row`, which say where it was read"
    )]
    NoCitation {
        /// The row's key.
        size: String,
    },

    /// A citation names a source the file does not record.
    #[error(
        "size row `{size}` cites `{designation}`, and the file has no [[source]] with that \
         designation"
    )]
    UnknownSource {
        /// The row's key.
        size: String,
        /// The designation the citation names.
        designation: String,
    },

    /// A citation names a page the source does not have.
    #[error("size row `{size}` cites page {page} of `{designation}`, which has pages 1 to {pages}")]
    NoSuchPage {
        /// The row's key.
        size: String,
        /// The source.
        designation: String,
        /// The cited page.
        page: u32,
        /// The source's page count.
        pages: u32,
    },

    /// A stock entry names a size row the file does not hold.
    #[error(
        "stock `{stock}`: `{side}` names the size row `{key}`, and the file has no [[size]] \
         row with that key"
    )]
    UnknownSize {
        /// The stock entry's name.
        stock: String,
        /// Which of its two sides.
        side: Side,
        /// The key it names.
        key: String,
    },

    /// A stock entry holds a size, or something else that is not text, where
    /// the key of a size row belongs.
    #[error(
        "stock `{stock}`: `{side}` is {found}, where the key of a size row belongs. A stock \
         entry holds no sizes of its own: put the size in a [[size]] row with its citation, \
         and write that row's key here"
    )]
    NotARowKey {
        /// The stock entry's name.
        stock: String,
        /// Which of its two sides.
        side: Side,
        /// The value, as the file writes it.
        found: String,
    },

    /// A stock entry's thickness names a width row, or its width names a
    /// thickness row.
    #[error(
        "stock `{stock}`: `{side}` names the size row `{key}`, which measures a {}. \
         Thickness and width may have been swapped",
        .side.other()
    )]
    WrongSide {
        /// The stock entry's name.
        stock: String,
        /// The side of the stock entry that names the row.
        side: Side,
        /// The row's key.
        key: String,
    },
}
