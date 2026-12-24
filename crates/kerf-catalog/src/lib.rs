// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Stock data files and their loader.
//!
//! Every stock size lives in a data file with its source. No lumber
//! dimension is written in code.
//!
//! A data file has three lists (`docs/adr/0006-stock-data-sources.md`):
//!
//! - `[[source]]`: a document sizes were read from, recorded once.
//! - `[[size]]`: one row of a printed table, with the size as printed and a
//!   citation of the source, table, page and row.
//! - `[[stock]]`: a kind of stock, such as a 2x4. It holds no size. It names
//!   the row for its thickness and the row for its width.
//!
//! [`Catalog::from_toml_str`] reads such a file and refuses it whole on the
//! first fault, with a [`CatalogError`] that names the entry. A [`Stock`]
//! can only come out of a file that passed, so each of its sizes leads back
//! to a cited row.
//!
//! The built-in files are compiled in, so the app and the CLI need no data
//! folder at run time.
//!
//! ```
//! # fn main() -> Result<(), kerf_catalog::CatalogError> {
//! let catalog = kerf_catalog::Catalog::builtin()?;
//! if let Some(stock) = catalog.stock("2x4") {
//!     let citation = stock.thickness_row().citation();
//!     assert_eq!(citation.table(), "Table 3");
//!     assert!(stock.thickness() < stock.width());
//! }
//! # Ok(())
//! # }
//! ```

mod error;
mod load;

use std::fmt;

use kerf_core::Length;

pub use error::{CatalogError, Entry};

/// The built-in softwood sizes.
const SOFTWOOD: &str = include_str!("../data/softwood.toml");

/// Stock sizes, each with the place it was read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    sources: Vec<Source>,
    stock: Vec<Stock>,
}

impl Catalog {
    /// The catalogue compiled into Kerf.
    ///
    /// # Errors
    ///
    /// The built-in file goes through every check a file from anywhere else
    /// does, so a fault in it is an error here and not a panic. The schema
    /// test loads it, so a release cannot ship with one.
    pub fn builtin() -> Result<Self, CatalogError> {
        Self::from_toml_str(SOFTWOOD)
    }

    /// Reads a stock data file.
    ///
    /// # Errors
    ///
    /// The first rule the file breaks, as a [`CatalogError`] that names the
    /// entry and the fault.
    pub fn from_toml_str(text: &str) -> Result<Self, CatalogError> {
        load::catalog(text)
    }

    /// The stock entry with this name, such as `2x4`.
    #[must_use]
    pub fn stock(&self, name: &str) -> Option<&Stock> {
        self.stock.iter().find(|stock| stock.name == name)
    }

    /// Every source the catalogue's sizes were read from.
    #[must_use]
    pub fn sources(&self) -> &[Source] {
        &self.sources
    }

    /// The source with this designation: the one a [`Citation`] names.
    #[must_use]
    pub fn source(&self, designation: &str) -> Option<&Source> {
        self.sources
            .iter()
            .find(|source| source.designation == designation)
    }
}

/// A kind of stock: a name and the two table rows that give its
/// cross-section.
///
/// A part's +X is its width and +Y its thickness
/// (`docs/adr/0001-frames-and-the-grid.md`), and `kerf_geom::stock_blank`
/// takes `(width, thickness, length)` in that order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stock {
    name: String,
    thickness: SizeRow,
    width: SizeRow,
}

impl Stock {
    /// The name it is looked up by.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The thickness: the size along a part's +Y.
    #[must_use]
    pub fn thickness(&self) -> Length {
        self.thickness.length
    }

    /// The width: the size along a part's +X.
    #[must_use]
    pub fn width(&self) -> Length {
        self.width.length
    }

    /// The table row the thickness was read from.
    #[must_use]
    pub fn thickness_row(&self) -> &SizeRow {
        &self.thickness
    }

    /// The table row the width was read from.
    #[must_use]
    pub fn width_row(&self) -> &SizeRow {
        &self.width
    }
}

/// One row of a printed table: a size and where it was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SizeRow {
    key: String,
    side: Side,
    measures: Measure,
    length: Length,
    citation: Citation,
}

impl SizeRow {
    /// The key stock entries name this row by.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Which side of a piece of stock the row measures.
    #[must_use]
    pub fn side(&self) -> Side {
        self.side
    }

    /// What kind of size the row gives.
    #[must_use]
    pub fn measures(&self) -> Measure {
        self.measures
    }

    /// The size, worked out from the inch value the table prints.
    #[must_use]
    pub fn length(&self) -> Length {
        self.length
    }

    /// Where the row was read.
    #[must_use]
    pub fn citation(&self) -> &Citation {
        &self.citation
    }
}

/// A side of a piece of stock's cross-section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The thickness: along a part's +Y.
    Thickness,
    /// The width: along a part's +X.
    Width,
}

impl Side {
    /// The word a data file uses for this side. It is also the name of the
    /// field of a stock entry that holds this side's row.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Thickness => "thickness",
            Self::Width => "width",
        }
    }

    /// The other side, for the message about a swapped pair.
    pub(crate) fn other(self) -> Self {
        match self {
            Self::Thickness => Self::Width,
            Self::Width => Self::Thickness,
        }
    }
}

impl fmt::Display for Side {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// What kind of size a row gives.
///
/// A size from a lumber table is not a measurement of a board. Milestone 1
/// decides how the app words this for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    /// The least a piece may measure after surfacing, for lumber sold dry.
    /// The source defines "dry".
    MinimumDressedDry,
}

impl Measure {
    /// The words a data file uses for this kind of size.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MinimumDressedDry => "minimum dressed size, dry",
        }
    }
}

impl fmt::Display for Measure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Where a size was read: enough to find the row again in the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Citation {
    source: String,
    table: String,
    page: u32,
    row: String,
}

impl Citation {
    /// The designation of the source. [`Catalog::source`] gives its record.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// The table, as the source numbers it.
    #[must_use]
    pub fn table(&self) -> &str {
        &self.table
    }

    /// The page of the source's file, counted from 1.
    #[must_use]
    pub fn page(&self) -> u32 {
        self.page
    }

    /// Words that pick out the one row of the table.
    #[must_use]
    pub fn row(&self) -> &str {
        &self.row
    }
}

/// A document sizes were read from, with what is needed to find the same
/// file again and to notice a different one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    designation: String,
    title: String,
    publisher: String,
    edition: String,
    date: String,
    address: String,
    retrieved: String,
    sha256: String,
    pages: u32,
}

impl Source {
    /// What the document is cited as. Citations name a source by this.
    #[must_use]
    pub fn designation(&self) -> &str {
        &self.designation
    }

    /// Its title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Who published it.
    #[must_use]
    pub fn publisher(&self) -> &str {
        &self.publisher
    }

    /// Which edition was read.
    #[must_use]
    pub fn edition(&self) -> &str {
        &self.edition
    }

    /// The date printed on it.
    #[must_use]
    pub fn date(&self) -> &str {
        &self.date
    }

    /// Where the file was fetched from.
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    /// The day the file was fetched, year first: `2000-06-01`.
    #[must_use]
    pub fn retrieved(&self) -> &str {
        &self.retrieved
    }

    /// The SHA-256 checksum of the file that was read: 64 hex digits.
    #[must_use]
    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    /// How many pages the file has.
    #[must_use]
    pub fn pages(&self) -> u32 {
        self.pages
    }
}
