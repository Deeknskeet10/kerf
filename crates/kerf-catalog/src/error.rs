// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What can be wrong with a stock data file.
//!
//! Each rule of `docs/adr/0006-stock-data-sources.md` has its own variant.
//! A message is written for the person adding a stock size: it names the
//! entry, says what is wrong with it, and where it can, what to write.

use std::fmt;

use kerf_core::{Length, ModelError, ParseLengthError, TextFault};

use crate::Extent;
use crate::load::SCHEMA;

/// One entry of a data file, as an error names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// A `[[source]]`, by its designation.
    Source(String),
    /// A `[[size]]` row, by its key.
    Size(String),
    /// A `[[lengths]]` entry, by its key.
    Lengths(String),
    /// A `[[stock]]` entry, by its id.
    Stock(String),
    /// A `[[species]]` entry, by its key.
    Species(String),
    /// The `[new_part]` table, of which a file has one.
    NewPart,
    /// An entry that lacks the field it is named by, so it is counted
    /// instead: the first `[[size]]` in the file is number 1.
    Unnamed {
        /// The list it is in: `source`, `size`, `lengths`, `stock` or
        /// `species`.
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
            Self::Lengths(key) => write!(formatter, "lengths entry `{key}`"),
            Self::Stock(id) => write!(formatter, "stock `{id}`"),
            Self::Species(key) => write!(formatter, "species `{key}`"),
            Self::NewPart => formatter.write_str("the [new_part] table"),
            Self::Unnamed { list, position } => {
                write!(formatter, "[[{list}]] entry number {position}")
            }
        }
    }
}

/// What a message about text the TOML reader refused starts with: the entry
/// the fault is in, where that could be found, and the file otherwise.
fn unread(entry: Option<&Entry>) -> String {
    entry.map_or_else(|| "the stock data file".to_owned(), ToString::to_string)
}

/// Two printed values of one size that do not agree.
///
/// A source prints each size twice, and a data file holds both, typed
/// separately. Kerf uses one and checks it against the other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disagreement {
    /// The row or the lengths entry.
    pub entry: Entry,
    /// The field whose value Kerf uses, such as `inch`.
    pub counts: &'static str,
    /// That value, as the file writes it.
    pub counted: String,
    /// The field whose value only checks the other, such as `mm`.
    pub checks: &'static str,
    /// That value, as the file writes it.
    pub checked: String,
    /// How far apart the two are.
    pub apart: Length,
    /// How far apart they may be: half of the last place the checking value
    /// is printed to.
    pub allowed: Length,
}

impl fmt::Display for Disagreement {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}: `{}` is \"{}\" and `{}` is \"{}\", which are {} nm apart. Going by the last \
             place the source prints, they may differ by {} nm at most: one of the two was \
             mistyped",
            self.entry,
            self.counts,
            self.counted,
            self.checks,
            self.checked,
            self.apart.nm(),
            self.allowed.nm()
        )
    }
}

/// The kinds of entry that a field of a stock entry can name. `lengths`
/// names a range of lengths, or the row of a sheet's one length. The other
/// fields name a size row.
fn named_by(field: &str) -> &'static str {
    if field == "lengths" {
        "[[lengths]] entry or [[size]] row"
    } else {
        "[[size]] row"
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
    #[error("{} cannot be read.\n{message}", unread(.entry.as_ref()))]
    Toml {
        /// The entry the fault is in. `None` where the text is not TOML at
        /// all, or the fault is outside every entry.
        entry: Option<Entry>,
        /// The TOML reader's message, with the line it points at.
        message: String,
    },

    /// A fault in one of the files compiled into Kerf, with the file's name.
    #[error("{file}: {error}")]
    InFile {
        /// The file, as it is named in `crates/kerf-catalog/data`.
        file: &'static str,
        /// What is wrong in it.
        error: Box<Self>,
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

    /// A name, a key or another piece of text starts or ends with a space,
    /// or holds a line break or a tab. Two keys that differ only by such a
    /// character would look the same and be different.
    #[error("{entry}: `{field}` {fault}")]
    BadText {
        /// The entry.
        entry: Entry,
        /// The field.
        field: &'static str,
        /// What is wrong with the text.
        fault: TextFault,
    },

    /// Two entries of one kind share a name.
    #[error("there is more than one {entry}: each needs a name of its own")]
    Duplicate {
        /// The entry, by the name both carry.
        entry: Entry,
    },

    /// A `[[size]]` row and a `[[lengths]]` entry share a key. A stock's
    /// `lengths` names either kind by its key, so it could mean both.
    #[error(
        "the key `{key}` is used by a [[size]] row and by a [[lengths]] entry: a stock's \
         `lengths` names either kind by its key, so each needs a key of its own"
    )]
    SharedKey {
        /// The key both carry.
        key: String,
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
        allowed: String,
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

    /// A source is recorded in two files, and the two records differ. One
    /// of them was read from another file, or mistyped.
    #[error(
        "source `{designation}` is recorded in more than one data file, and the records \
         differ: they must be the same, letter for letter"
    )]
    SourcesDisagree {
        /// The source.
        designation: String,
    },

    /// A printed size is not text the length parser reads.
    #[error("{entry}: `{field}` is not a length: {error}")]
    BadLength {
        /// The row or the lengths entry.
        entry: Entry,
        /// The field, such as `inch` or `feet.from`.
        field: &'static str,
        /// The parser's reason.
        error: ParseLengthError,
    },

    /// A printed size is in another field's unit.
    #[error(
        "{entry}: `{field}` is \"{found}\", which is in the wrong unit: this field holds the \
         size as the source prints it in that unit, and ends in {wanted}"
    )]
    WrongUnit {
        /// The row or the lengths entry.
        entry: Entry,
        /// The field.
        field: &'static str,
        /// What the file holds.
        found: String,
        /// The ending the field takes, ready to print.
        wanted: String,
    },

    /// A size, a step between lengths, or what a rule takes off, is nothing.
    #[error("{entry}: `{field}` is zero, and no stock has a side, a length or a step of no size")]
    ZeroSize {
        /// The row or the lengths entry.
        entry: Entry,
        /// The field.
        field: &'static str,
    },

    /// A size in inches or feet is not a whole number of 1/64 in.
    #[error(
        "{entry}: `{field}` is \"{found}\", which is not a whole number of 1/64 in. Kerf \
         keeps inch sizes on that grid: check the fraction against the table"
    )]
    OffInchGrid {
        /// The row or the lengths entry.
        entry: Entry,
        /// The field.
        field: &'static str,
        /// What the file holds.
        found: String,
    },

    /// The two printed values of one size are further apart than the
    /// source's rounding allows, so one of them was mistyped. The details
    /// are boxed only to keep this type small: every load returns it.
    #[error("{0}")]
    PrintedSizesDisagree(Box<Disagreement>),

    /// A size row gives a printed size and a rule to work one out. It must
    /// be one or the other.
    #[error(
        "size row `{size}` holds both a printed size (`inch`, `mm`) and a rule (`nominal`, \
         `off`): a row is read one way or the other"
    )]
    TwoForms {
        /// The row's key.
        size: String,
    },

    /// The values of an entry are each sound and do not fit together.
    #[error("{entry}: {fault}")]
    NotInOrder {
        /// The entry.
        entry: Entry,
        /// What does not fit.
        fault: &'static str,
    },

    /// A size does not say where it was read.
    #[error(
        "{entry} has no citation: every size needs `cite.source`, `cite.table`, `cite.page` \
         and `cite.row`, which say where it was read"
    )]
    NoCitation {
        /// The row or the lengths entry.
        entry: Entry,
    },

    /// A citation names a source the file does not record.
    #[error("{entry} cites `{designation}`, and the file has no [[source]] with that designation")]
    UnknownSource {
        /// The row or the lengths entry.
        entry: Entry,
        /// The designation the citation names.
        designation: String,
    },

    /// A citation names a page the source does not have.
    #[error("{entry} cites page {page} of `{designation}`, which has pages 1 to {pages}")]
    NoSuchPage {
        /// The row or the lengths entry.
        entry: Entry,
        /// The source.
        designation: String,
        /// The cited page.
        page: u32,
        /// The source's page count.
        pages: u32,
    },

    /// A stock entry names a size row or a lengths entry the file does not
    /// hold.
    #[error(
        "stock `{stock}`: `{field}` names `{key}`, and the file has no {} with that key",
        named_by(.field)
    )]
    UnknownSize {
        /// The stock entry's id.
        stock: String,
        /// The field: `thickness`, `width`, `width.most` or `lengths`.
        field: &'static str,
        /// The key it names.
        key: String,
    },

    /// A stock entry holds a size, or something else that is not text, where
    /// the key of a size row belongs.
    #[error(
        "stock `{stock}`: `{field}` is {found}, where the key of a size row belongs. A stock \
         entry holds no sizes of its own: put the size in a [[size]] row with its citation, \
         and write that row's key here"
    )]
    NotARowKey {
        /// The stock entry's id.
        stock: String,
        /// The field: `thickness`, `width`, `width.most` or `lengths`.
        field: &'static str,
        /// The value, as the file writes it.
        found: String,
    },

    /// A stock entry's thickness names a width row, or the like. Swapped
    /// thickness and width would turn every part cut from the stock on its
    /// side.
    #[error(
        "stock `{stock}`: `{field}` names the size row `{key}`, which measures a {found} \
         where a {wanted} belongs"
    )]
    WrongSide {
        /// The stock entry's id.
        stock: String,
        /// The field that names the row.
        field: &'static str,
        /// The row's key.
        key: String,
        /// What the row measures.
        found: Extent,
        /// What the field needs.
        wanted: Extent,
    },

    /// A stock entry names a species the catalogue does not hold.
    #[error(
        "stock `{stock}` is sold in the species `{key}`, and no data file has a [[species]] \
         with that key"
    )]
    UnknownSpecies {
        /// The stock entry's id.
        stock: String,
        /// The species key it names.
        key: String,
    },

    /// A species' colour is not three amounts of red, green and blue.
    #[error(
        "species `{species}`: `colour` is {found}, which is not a colour: write how much red, \
         green and blue, each a whole number from 0 to 255, like [230, 206, 158]"
    )]
    NotAColour {
        /// The species' key.
        species: String,
        /// The value, as the file writes it.
        found: String,
    },

    /// No file says which species a new project starts with.
    #[error(
        "no data file has a `default_species` line: one file names the species a new project \
         starts with"
    )]
    NoDefaultSpecies,

    /// More than one `default_species` line was found. There is one such
    /// species, so only one file may name it.
    #[error("more than one data file has a `default_species` line: only one may")]
    DefaultSpeciesTwice,

    /// `default_species` names a species the catalogue does not hold.
    #[error("`default_species` is `{key}`, and no data file has a [[species]] with that key")]
    UnknownDefaultSpecies {
        /// The key it names.
        key: String,
    },

    /// The stock and species are each sound by this crate's rules, and a
    /// project would still refuse them. `kerf-core` has the last word on
    /// what a project may hold, so its check is run on every catalogue.
    #[error("a project could not hold this catalogue: {0}")]
    Model(ModelError),
}
