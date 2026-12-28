// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Stock data files and their loader.
//!
//! Every stock size lives in a data file with its source. No lumber
//! dimension is written in code.
//!
//! The stock and species themselves are `kerf-core`'s types
//! ([`kerf_core::Stock`], [`kerf_core::Species`]), so that a project can
//! keep a copy of what it uses. This crate fills them in from its files and
//! remembers, for each size, the printed row it came from.
//!
//! A data file holds these lists (`docs/adr/0006-stock-data-sources.md`):
//!
//! - `[[source]]`: a document sizes were read from, recorded once.
//! - `[[size]]`: one row of a printed table, with the size as printed and a
//!   citation of the source, table, page and row.
//! - `[[lengths]]`: lengths printed as a range and a step, with a citation.
//! - `[[stock]]`: a kind of stock, such as a 2x4. It holds no size. It names
//!   the rows its sizes come from.
//! - `[[species]]`: a wood, with the colour Kerf draws it in.
//!
//! The header of `data/softwood.toml` describes every field.
//!
//! [`Catalog::from_toml_str`] reads such a file and refuses it whole on the
//! first fault, with a [`CatalogError`] that names the entry. A stock can
//! only come out of a file that passed, so each of its sizes leads back to
//! a cited row: [`Catalog::rows_of`] gives them.
//!
//! The built-in files are compiled in, so the app and the CLI need no data
//! folder at run time.
//!
//! ```
//! # fn main() -> Result<(), kerf_catalog::CatalogError> {
//! use kerf_core::{Dimension, StockId};
//!
//! let catalog = kerf_catalog::Catalog::builtin()?;
//! let id = StockId::new("2x4");
//! if let (Some(stock), Some(rows)) = (catalog.stock(&id), catalog.rows_of(&id)) {
//!     assert!(matches!(stock.thickness, Dimension::Fixed(_)));
//!     assert_eq!(rows.thickness().citation().table(), "Table 3");
//!     assert_eq!(stock.thickness.fixed(), Some(rows.thickness().length()));
//! }
//! # Ok(())
//! # }
//! ```

mod error;
mod load;
mod printed;

use std::fmt;

use kerf_core::{Length, Species, SpeciesId, Stock, StockId};

pub use error::{CatalogError, Disagreement, Entry};

/// The files compiled into Kerf, each with the name an error gives it.
const BUILTIN: [(&str, &str); 4] = [
    ("softwood.toml", include_str!("../data/softwood.toml")),
    ("hardwood.toml", include_str!("../data/hardwood.toml")),
    ("sheet.toml", include_str!("../data/sheet.toml")),
    ("species.toml", include_str!("../data/species.toml")),
];

/// Stock and species, and for each stock size the place it was read from.
///
/// A catalogue is whole: every species its stock names is in it, it names
/// one species for a new project to start with, and a
/// [`kerf_core::Document`] accepts everything it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    sources: Vec<Source>,
    /// In library order.
    stock: Vec<Stock>,
    /// The rows behind each stock, in the same order as `stock`.
    rows: Vec<StockRows>,
    species: Vec<Species>,
    default_species: Species,
}

impl Catalog {
    /// The catalogue compiled into Kerf: every built-in file, as one.
    ///
    /// # Errors
    ///
    /// The built-in files go through every check a file from anywhere else
    /// does, so a fault in one is an error here and not a panic. The schema
    /// test loads them, so a release cannot ship with one.
    pub fn builtin() -> Result<Self, CatalogError> {
        let files = BUILTIN
            .into_iter()
            .map(|(name, text)| {
                load::file(text).map_err(|error| CatalogError::InFile {
                    file: name,
                    error: Box::new(error),
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        load::merge(files)
    }

    /// Reads one data file as a whole catalogue. The file must hold all a
    /// catalogue needs: the species its stock names, and the species a new
    /// project starts with.
    ///
    /// # Errors
    ///
    /// The first rule the file breaks, as a [`CatalogError`] that names the
    /// entry and the fault.
    pub fn from_toml_str(text: &str) -> Result<Self, CatalogError> {
        load::merge(vec![load::file(text)?])
    }

    /// Every kind of stock, in the order a library lists them: boards,
    /// dimension lumber, timbers, hardwood, sheets, then anything else, and
    /// within each group from the thinnest to the thickest, and at one
    /// thickness from the narrowest to the widest.
    #[must_use]
    pub fn all_stock(&self) -> &[Stock] {
        &self.stock
    }

    /// The stock with this key, such as `2x4`.
    #[must_use]
    pub fn stock(&self, id: &StockId) -> Option<&Stock> {
        self.stock.iter().find(|stock| stock.id == *id)
    }

    /// Every species, in the order the data file lists them: softwoods,
    /// hardwoods, then panel faces.
    #[must_use]
    pub fn all_species(&self) -> &[Species] {
        &self.species
    }

    /// The species with this key, such as `red-oak`.
    #[must_use]
    pub fn species(&self, id: &SpeciesId) -> Option<&Species> {
        self.species.iter().find(|species| species.id == *id)
    }

    /// The species a new project starts with. Every catalogue has one: a
    /// set of files that names none is refused when it is read, so the app
    /// never has to make one up.
    #[must_use]
    pub const fn default_species(&self) -> &Species {
        &self.default_species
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

    /// The cited rows behind the sizes of the stock with this key, for
    /// showing where a size comes from. `None` if the catalogue has no such
    /// stock.
    #[must_use]
    pub fn rows_of(&self, id: &StockId) -> Option<&StockRows> {
        let place = self.stock.iter().position(|stock| stock.id == *id)?;
        self.rows.get(place)
    }
}

/// The printed rows behind one stock's sizes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockRows {
    thickness: SizeRow,
    rough_thickness: Option<SizeRow>,
    width: Option<SizeRow>,
    length: Option<SizeRow>,
    lengths: Option<LengthRun>,
}

impl StockRows {
    /// The row the thickness was read from.
    #[must_use]
    pub const fn thickness(&self) -> &SizeRow {
        &self.thickness
    }

    /// The row of the rough thickness the stock is sold and counted by,
    /// where its source gives one: hardwood's, before it is surfaced.
    #[must_use]
    pub const fn rough_thickness(&self) -> Option<&SizeRow> {
        self.rough_thickness.as_ref()
    }

    /// The row behind the width: the width itself where the stock comes at
    /// one, and the most a part can be where the width is the part's own
    /// and a sheet limits it. `None` where the width is free with no limit.
    #[must_use]
    pub const fn width(&self) -> Option<&SizeRow> {
        self.width.as_ref()
    }

    /// The row a sheet's one length was read from.
    #[must_use]
    pub const fn length(&self) -> Option<&SizeRow> {
        self.length.as_ref()
    }

    /// The range of lengths the stock is sold in, where a source gives one.
    #[must_use]
    pub const fn lengths(&self) -> Option<&LengthRun> {
        self.lengths.as_ref()
    }

    /// Where the sizes were read and what they measure, as one line for the
    /// user: a sentence for each place cited, and then anything else the
    /// user should know about stock measured that way. This is what a
    /// stock's `source` holds.
    ///
    /// The line is a citation in words, and it is the same in every
    /// project, whatever the project's units. So it does not give the two
    /// ends of a range: the stock holds them, and the app shows them in the
    /// project's units. A sheet's size is said by the name the sheet is
    /// sold under, `a 4 ft by 8 ft sheet`.
    #[must_use]
    pub fn in_words(&self) -> String {
        let mut sentences: Vec<String> = Vec::new();
        let mut add = |citation: &Citation, measures: String| {
            let sentence = format!(
                "{}, {}, page {}: {measures}.",
                citation.source, citation.table, citation.page
            );
            // A 2x4's thickness and width come from one table and measure
            // the same thing, and that is said once.
            if !sentences.contains(&sentence) {
                sentences.push(sentence);
            }
        };
        match &self.rough_thickness {
            // Hardwood's two thicknesses are two columns of one table, and
            // are said in one sentence.
            Some(rough) if same_place(&rough.citation, &self.thickness.citation) => add(
                &self.thickness.citation,
                format!("{}, and {}", self.thickness.in_words(), rough.in_words()),
            ),
            Some(rough) => {
                add(&self.thickness.citation, self.thickness.in_words());
                add(&rough.citation, rough.in_words());
            }
            None => add(&self.thickness.citation, self.thickness.in_words()),
        }
        match (self.width(), self.length()) {
            // The width and the length of a sheet are read at one place and
            // are one thing to a woodworker: the sheet.
            (Some(width), Some(length)) if is_one_sheet(width, length) => add(
                &width.citation,
                format!(
                    "a {} by {} sheet",
                    sheet_side(width.length),
                    sheet_side(length.length)
                ),
            ),
            (width, length) => {
                for row in [width, length].into_iter().flatten() {
                    add(&row.citation, row.in_words());
                }
            }
        }
        if let Some(run) = &self.lengths {
            add(&run.citation, run.measures.to_string());
        }

        // What a kind of size leaves to be said, once each, after the
        // places cited.
        let rows = [Some(&self.thickness), self.width(), self.length()];
        for remark in rows
            .into_iter()
            .flatten()
            .filter_map(|row| row.measures.remark())
        {
            if !sentences.iter().any(|sentence| sentence == remark) {
                sentences.push(remark.to_owned());
            }
        }
        sentences.join(" ")
    }
}

/// Whether a width row and a length row are the two sides of one sheet:
/// both give the size of a sheet, and both were read at one place.
fn is_one_sheet(width: &SizeRow, length: &SizeRow) -> bool {
    width.measures == Measure::GradedPanelSize
        && length.measures == Measure::GradedPanelSize
        && same_place(&width.citation, &length.citation)
}

/// Whether two citations are of one table on one page of one source.
fn same_place(one: &Citation, other: &Citation) -> bool {
    one.source == other.source && one.table == other.table && one.page == other.page
}

/// One side of a sheet as a lumber yard names it: in whole feet where it is
/// a whole number of feet, `4 ft`, and as the length writes itself where it
/// is not, `40 in` or `1250 mm`. The size is the row's own, read from the
/// data file, and only its spelling is chosen here.
fn sheet_side(side: Length) -> String {
    // A foot is 12 inches.
    let foot = 12 * Length::NM_PER_INCH;
    if side.nm() % foot == 0 {
        format!("{} ft", side.nm() / foot)
    } else {
        side.to_string()
    }
}

/// One row of a printed table: a size and where it was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SizeRow {
    key: String,
    extent: Extent,
    measures: Measure,
    length: Length,
    most: Option<Length>,
    rule: Option<Deduction>,
    citation: Citation,
}

impl SizeRow {
    /// The key stock entries name this row by.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Which way across a piece of stock the row measures.
    #[must_use]
    pub const fn extent(&self) -> Extent {
        self.extent
    }

    /// What kind of size the row gives.
    #[must_use]
    pub const fn measures(&self) -> Measure {
        self.measures
    }

    /// The size the row gives: the printed value the source says counts, or
    /// the size worked out by the source's rule. Where the row prints a
    /// least and a most, this is the least.
    #[must_use]
    pub const fn length(&self) -> Length {
        self.length
    }

    /// The most the same row allows, where it prints a least and a most, as
    /// a plywood thickness is printed. [`SizeRow::length`] is then the
    /// least, and a stock that names the row comes anywhere from the one to
    /// the other ([`kerf_core::Dimension::Range`]).
    #[must_use]
    pub const fn most(&self) -> Option<Length> {
        self.most
    }

    /// The rule the size was worked out by, where the table prints no size,
    /// as with timbers.
    #[must_use]
    pub const fn rule(&self) -> Option<Deduction> {
        self.rule
    }

    /// Where the row was read.
    #[must_use]
    pub const fn citation(&self) -> &Citation {
        &self.citation
    }

    /// What the size measures, with what a user needs to know about how it
    /// was arrived at.
    ///
    /// A row that prints a least and a most says that there are two, and
    /// not what they are: the stock holds both, and the app shows them in
    /// the project's units beside this line.
    fn in_words(&self) -> String {
        match (self.rule, self.most, self.measures) {
            (Some(rule), _, _) => format!(
                "{} (nominal {} less {})",
                self.measures, rule.nominal, rule.off
            ),
            (None, Some(_), Measure::MinimumSandedPanel) => {
                "the thinnest and the thickest a sanded panel may be, so measure your sheet"
                    .to_owned()
            }
            (None, Some(_), _) => format!(
                "{}, which is the least it may be, so measure your stock",
                self.measures
            ),
            (None, None, Measure::StandardRough) => {
                "the rough thickness it is sold and counted by".to_owned()
            }
            (None, None, _) => self.measures.to_string(),
        }
    }
}

/// A rule a size was worked out by: so much off the nominal size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deduction {
    nominal: Length,
    off: Length,
}

impl Deduction {
    /// The nominal size the rule was applied to.
    #[must_use]
    pub const fn nominal(self) -> Length {
        self.nominal
    }

    /// What the source's row takes off it.
    #[must_use]
    pub const fn off(self) -> Length {
        self.off
    }
}

/// Lengths a source gives as a range and a step: every length from
/// [`LengthRun::from`] to [`LengthRun::to`], [`LengthRun::step`] apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LengthRun {
    key: String,
    measures: Measure,
    from: Length,
    to: Length,
    step: Length,
    citation: Citation,
}

impl LengthRun {
    /// The key stock entries name this range by.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// What kind of lengths these are.
    #[must_use]
    pub const fn measures(&self) -> Measure {
        self.measures
    }

    /// The shortest length.
    #[must_use]
    pub const fn from(&self) -> Length {
        self.from
    }

    /// The longest length.
    #[must_use]
    pub const fn to(&self) -> Length {
        self.to
    }

    /// How far each length is from the next.
    #[must_use]
    pub const fn step(&self) -> Length {
        self.step
    }

    /// Where the range was read.
    #[must_use]
    pub const fn citation(&self) -> &Citation {
        &self.citation
    }

    /// Every length of the range, shortest first.
    #[must_use]
    pub fn lengths(&self) -> Vec<Length> {
        let mut lengths = Vec::new();
        let mut next = Some(self.from);
        // The loader lets a range through only with a step above nothing
        // and an end no part may exceed, so this stops after a few hundred
        // lengths at most.
        while let Some(length) = next.filter(|length| *length <= self.to) {
            lengths.push(length);
            next = length.checked_add(self.step);
        }
        lengths
    }
}

/// Which way across a piece of stock a row measures.
///
/// `kerf-core`'s `Side` names the two sides of a section. A row of a table
/// may also give a length, as the one length of a sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extent {
    /// The thickness: along a part's Y.
    Thickness,
    /// The width: along a part's X.
    Width,
    /// The length: along a part's Z.
    Length,
}

impl Extent {
    /// Every choice.
    pub const ALL: [Self; 3] = [Self::Thickness, Self::Width, Self::Length];

    /// The word a data file uses for it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Thickness => "thickness",
            Self::Width => "width",
            Self::Length => "length",
        }
    }
}

impl fmt::Display for Extent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// What kind of size a row gives.
///
/// A size from a standard is not a measurement of the board in the user's
/// shop. Each row says what its number stands for, in words from this short
/// list. [`StockRows::in_words`] makes the line a user reads from them:
/// mostly the words as they are, and plainer ones for a sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    /// The least a piece of softwood lumber may measure after surfacing,
    /// sold dry. The source defines "dry", and PS 20-25 defines it only for
    /// lumber of less than nominal 5 in thickness.
    MinimumDressedDry,
    /// The least a timber may measure after surfacing, where the source
    /// takes the same amount off the nominal size whether the timber is
    /// green or dry. PS 20-25 does so for nominal 5 and 6, and says timbers
    /// are often sold without drying.
    MinimumDressedGreenOrDry,
    /// The least thickness a sanded plywood panel of a performance category
    /// may have. The row also gives the most, and a stock that names the
    /// row comes anywhere between the two.
    MinimumSandedPanel,
    /// The width and length of the plywood panel that the standard's grade
    /// rules are written for. The standard sets no size for a sheet. A user
    /// is told the size by its name in the trade, `a 4 ft by 8 ft sheet`.
    GradedPanelSize,
    /// The standard thickness of hardwood lumber surfaced on two sides.
    StandardSurfaced,
    /// The standard thickness of hardwood lumber as sawn, before it is
    /// surfaced. Hardwood is named by it in quarters of an inch, and its
    /// board feet are counted on it. No part is drawn at it.
    StandardRough,
    /// Lengths that a handbook says retail yards often hold.
    RetailYardLengths,
    /// The standard lengths of a kind of lumber.
    StandardLengths,
}

impl Measure {
    /// Every choice.
    pub const ALL: [Self; 8] = [
        Self::MinimumDressedDry,
        Self::MinimumDressedGreenOrDry,
        Self::MinimumSandedPanel,
        Self::GradedPanelSize,
        Self::StandardSurfaced,
        Self::StandardRough,
        Self::RetailYardLengths,
        Self::StandardLengths,
    ];

    /// The words a data file uses for this kind of size.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MinimumDressedDry => "minimum dressed size, dry",
            Self::MinimumDressedGreenOrDry => "minimum dressed size, the same green or dry",
            Self::MinimumSandedPanel => "minimum thickness, sanded panel",
            Self::GradedPanelSize => "panel size the grades are written for",
            Self::StandardSurfaced => "standard thickness, surfaced two sides",
            Self::StandardRough => "standard thickness, rough",
            Self::RetailYardLengths => "lengths often found in retail yards",
            Self::StandardLengths => "standard lengths",
        }
    }

    /// What else a user should know about stock measured this way, as a
    /// sentence of its own after the places cited.
    const fn remark(self) -> Option<&'static str> {
        match self {
            // PS 20-25, section 2.7, note: lumber of nominal 5 in or
            // greater thickness (timbers) is often manufactured and sold
            // without drying. The standard's word is "often".
            Self::MinimumDressedGreenOrDry => Some("Timbers are often sold green."),
            Self::MinimumDressedDry
            | Self::MinimumSandedPanel
            | Self::GradedPanelSize
            | Self::StandardSurfaced
            | Self::StandardRough
            | Self::RetailYardLengths
            | Self::StandardLengths => None,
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

    /// The table, as the source numbers it. For a size given in the text,
    /// the heading of the section.
    #[must_use]
    pub fn table(&self) -> &str {
        &self.table
    }

    /// The page of the source's file, counted from 1.
    #[must_use]
    pub const fn page(&self) -> u32 {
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
    pub const fn pages(&self) -> u32 {
        self.pages
    }
}
