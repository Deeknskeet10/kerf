// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Reading a stock data file and checking it against the rules.
//!
//! The file is read in two steps. Serde reads the text into the `Raw`
//! structs, where almost every field is optional, and refuses any field it
//! does not know. The functions below then build the public types, and
//! every rule is checked there. A field is optional to serde so that a
//! missing one is reported with the name of its entry, which serde's own
//! message would leave out.

use std::collections::BTreeMap;

use kerf_core::Length;
use serde::Deserialize;
use serde::de::IgnoredAny;
use toml::Value;
use toml::value::Datetime;

use crate::{Catalog, CatalogError, Citation, Entry, Measure, Side, SizeRow, Source, Stock};

/// The schema this version of Kerf reads.
pub(crate) const SCHEMA: i64 = 1;

/// One 1/64 in: 25,400,000 / 64 = 396,875 nm, with nothing left over. Inch
/// sizes must be whole multiples of it (`AGENTS.md`).
const SIXTY_FOURTH_INCH: Length = Length::from_nm(Length::NM_PER_INCH / 64);

/// How far a printed millimetre figure may be from its inch value. The
/// tables round millimetres to 0.1 mm, which moves a value by at most half
/// of that: 1,000,000 / 20 = 50,000 nm.
pub(crate) const MM_ROUNDING: Length = Length::from_nm(Length::NM_PER_MM / 20);

/// The words `side` takes, for a message.
const SIDES: &str = "\"thickness\" or \"width\"";

/// The words `measures` takes, for a message.
const MEASURES: &str = "\"minimum dressed size, dry\"";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    /// `schema_is_known` has checked this before the struct is read. It is
    /// named here only so that `deny_unknown_fields` lets it through.
    #[serde(rename = "schema")]
    _schema: IgnoredAny,
    #[serde(default)]
    source: Vec<RawSource>,
    #[serde(default)]
    size: Vec<RawSize>,
    #[serde(default)]
    stock: Vec<RawStock>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSource {
    designation: Option<String>,
    title: Option<String>,
    publisher: Option<String>,
    edition: Option<String>,
    date: Option<String>,
    address: Option<String>,
    /// Any value, so that one that is not a date is reported by this
    /// source's name.
    retrieved: Option<Value>,
    sha256: Option<String>,
    pages: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSize {
    key: Option<String>,
    side: Option<String>,
    measures: Option<String>,
    inch: Option<String>,
    mm: Option<String>,
    cite: Option<RawCitation>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCitation {
    source: Option<String>,
    table: Option<String>,
    page: Option<u32>,
    row: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStock {
    name: Option<String>,
    /// Any value, so that a number typed where a row key belongs is
    /// reported as that, by this entry's name.
    thickness: Option<Value>,
    width: Option<Value>,
}

/// Reads a data file and checks every rule.
///
/// Sources are checked first, then size rows, which cite them, then stock
/// entries, which name size rows.
pub(crate) fn catalog(text: &str) -> Result<Catalog, CatalogError> {
    schema_is_known(text)?;
    let raw: RawFile = toml::from_str(text).map_err(unreadable)?;

    let mut sources: Vec<Source> = Vec::new();
    for (index, raw) in raw.source.into_iter().enumerate() {
        let source = source(raw, index + 1)?;
        if sources
            .iter()
            .any(|known| known.designation == source.designation)
        {
            return Err(CatalogError::Duplicate {
                entry: Entry::Source(source.designation),
            });
        }
        sources.push(source);
    }

    let mut sizes: BTreeMap<String, SizeRow> = BTreeMap::new();
    for (index, raw) in raw.size.into_iter().enumerate() {
        let row = size_row(raw, index + 1, &sources)?;
        if sizes.contains_key(&row.key) {
            return Err(CatalogError::Duplicate {
                entry: Entry::Size(row.key),
            });
        }
        sizes.insert(row.key.clone(), row);
    }

    let mut stock: Vec<Stock> = Vec::new();
    for (index, raw) in raw.stock.into_iter().enumerate() {
        let entry = stock_entry(raw, index + 1, &sizes)?;
        if stock.iter().any(|known| known.name == entry.name) {
            return Err(CatalogError::Duplicate {
                entry: Entry::Stock(entry.name),
            });
        }
        stock.push(entry);
    }

    Ok(Catalog { sources, stock })
}

fn unreadable(error: toml::de::Error) -> CatalogError {
    CatalogError::Toml {
        message: error.to_string(),
    }
}

/// Checks the schema version before anything else is looked at.
///
/// A file written for a later Kerf will hold fields this one does not know.
/// Reading the version first means such a file is refused for its version,
/// which is the true reason, and not for its first new field.
fn schema_is_known(text: &str) -> Result<(), CatalogError> {
    let file: toml::Table = toml::from_str(text).map_err(unreadable)?;
    match file.get("schema") {
        None => Err(CatalogError::NoSchema),
        Some(Value::Integer(SCHEMA)) => Ok(()),
        Some(other) => Err(CatalogError::UnknownSchema {
            found: other.to_string(),
        }),
    }
}

/// The text of a field that must be there and must not be empty.
fn required(
    value: Option<String>,
    entry: &Entry,
    field: &'static str,
) -> Result<String, CatalogError> {
    value
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| CatalogError::Missing {
            entry: entry.clone(),
            field,
        })
}

/// A source, with every field present. `position` counts from 1 and names
/// a source that has no designation.
fn source(raw: RawSource, position: usize) -> Result<Source, CatalogError> {
    let unnamed = Entry::Unnamed {
        list: "source",
        position,
    };
    let designation = required(raw.designation, &unnamed, "designation")?;
    let entry = Entry::Source(designation.clone());
    let missing = |field| CatalogError::Missing {
        entry: entry.clone(),
        field,
    };

    let title = required(raw.title, &entry, "title")?;
    let publisher = required(raw.publisher, &entry, "publisher")?;
    let edition = required(raw.edition, &entry, "edition")?;
    let date = required(raw.date, &entry, "date")?;
    let address = required(raw.address, &entry, "address")?;

    // A TOML date and nothing more: a day with no time of day.
    let retrieved = match raw.retrieved.ok_or_else(|| missing("retrieved"))? {
        Value::Datetime(Datetime {
            date: Some(day),
            time: None,
            offset: None,
        }) => day.to_string(),
        other => {
            return Err(CatalogError::NotADay {
                designation,
                found: other.to_string(),
            });
        }
    };

    // SHA-256 is 256 bits, which is 64 hex digits. Lower case only, as
    // `sha256sum` prints it, so that a checksum has one spelling.
    let sha256 = required(raw.sha256, &entry, "sha256")?;
    let is_checksum = sha256.len() == 64
        && sha256
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    if !is_checksum {
        return Err(CatalogError::BadChecksum {
            designation,
            found: sha256,
        });
    }

    let pages = raw.pages.ok_or_else(|| missing("pages"))?;
    if pages == 0 {
        return Err(CatalogError::NoPages { designation });
    }

    Ok(Source {
        designation,
        title,
        publisher,
        edition,
        date,
        address,
        retrieved,
        sha256,
        pages,
    })
}

/// A size row, checked. `position` counts from 1 and names a row that has
/// no key.
fn size_row(raw: RawSize, position: usize, sources: &[Source]) -> Result<SizeRow, CatalogError> {
    let unnamed = Entry::Unnamed {
        list: "size",
        position,
    };
    let key = required(raw.key, &unnamed, "key")?;
    let entry = Entry::Size(key.clone());

    let side = required(raw.side, &entry, "side")?;
    let side = [Side::Thickness, Side::Width]
        .into_iter()
        .find(|known| known.as_str() == side)
        .ok_or_else(|| CatalogError::NotOneOf {
            entry: entry.clone(),
            field: "side",
            found: side,
            allowed: SIDES,
        })?;

    let measures = required(raw.measures, &entry, "measures")?;
    let measures = [Measure::MinimumDressedDry]
        .into_iter()
        .find(|known| known.as_str() == measures)
        .ok_or_else(|| CatalogError::NotOneOf {
            entry: entry.clone(),
            field: "measures",
            found: measures,
            allowed: MEASURES,
        })?;

    let (inch_text, inch) = printed(raw.inch, &key, &entry, "inch", " in")?;
    let (mm_text, mm) = printed(raw.mm, &key, &entry, "mm", " mm")?;

    if inch == Length::ZERO {
        return Err(CatalogError::ZeroSize { size: key });
    }
    if inch.nm() % SIXTY_FOURTH_INCH.nm() != 0 {
        return Err(CatalogError::OffInchGrid {
            size: key,
            found: inch_text,
        });
    }
    // The parser reads no minus sign, so neither value is below zero and
    // the difference cannot overflow.
    let apart = Length::from_nm((inch.nm() - mm.nm()).abs());
    if apart > MM_ROUNDING {
        return Err(CatalogError::PrintedSizesDisagree {
            size: key,
            inch: inch_text,
            mm: mm_text,
            apart,
        });
    }

    let citation = citation(raw.cite, &key, &entry, sources)?;

    Ok(SizeRow {
        key,
        side,
        measures,
        // The inch value is the one the table says counts. The millimetre
        // figure was only a check on it.
        length: inch,
        citation,
    })
}

/// One of a row's two printed sizes: its text and its length. The length
/// parser reads both units, so `unit` (a space and the unit) is checked
/// here to keep each value in its own field.
fn printed(
    text: Option<String>,
    key: &str,
    entry: &Entry,
    field: &'static str,
    unit: &str,
) -> Result<(String, Length), CatalogError> {
    let text = required(text, entry, field)?;
    let length = text
        .parse::<Length>()
        .map_err(|error| CatalogError::BadLength {
            size: key.to_owned(),
            field,
            error,
        })?;
    if !text.ends_with(unit) {
        return Err(CatalogError::WrongUnit {
            size: key.to_owned(),
            field,
            found: text,
        });
    }
    Ok((text, length))
}

/// A row's citation: all four parts present, a source the file records,
/// and a page that source has.
fn citation(
    raw: Option<RawCitation>,
    key: &str,
    entry: &Entry,
    sources: &[Source],
) -> Result<Citation, CatalogError> {
    let raw = raw
        .filter(|raw| {
            raw.source.is_some() || raw.table.is_some() || raw.page.is_some() || raw.row.is_some()
        })
        .ok_or_else(|| CatalogError::NoCitation {
            size: key.to_owned(),
        })?;

    let source = required(raw.source, entry, "cite.source")?;
    let table = required(raw.table, entry, "cite.table")?;
    let page = raw.page.ok_or_else(|| CatalogError::Missing {
        entry: entry.clone(),
        field: "cite.page",
    })?;
    let row = required(raw.row, entry, "cite.row")?;

    let Some(cited) = sources.iter().find(|known| known.designation == source) else {
        return Err(CatalogError::UnknownSource {
            size: key.to_owned(),
            designation: source,
        });
    };
    if page == 0 || page > cited.pages {
        return Err(CatalogError::NoSuchPage {
            size: key.to_owned(),
            designation: source,
            page,
            pages: cited.pages,
        });
    }

    Ok(Citation {
        source,
        table,
        page,
        row,
    })
}

/// A stock entry, with both of its rows found. `position` counts from 1
/// and names an entry that has no name.
fn stock_entry(
    raw: RawStock,
    position: usize,
    sizes: &BTreeMap<String, SizeRow>,
) -> Result<Stock, CatalogError> {
    let unnamed = Entry::Unnamed {
        list: "stock",
        position,
    };
    let name = required(raw.name, &unnamed, "name")?;
    let thickness = named_row(raw.thickness, &name, Side::Thickness, sizes)?;
    let width = named_row(raw.width, &name, Side::Width, sizes)?;
    Ok(Stock {
        name,
        thickness,
        width,
    })
}

/// The size row that one side of a stock entry names.
///
/// The value must be the key of a row. A number is refused, and so is text
/// the length parser reads, because either would be a size with no source.
/// The row must measure the side that names it.
fn named_row(
    value: Option<Value>,
    stock: &str,
    side: Side,
    sizes: &BTreeMap<String, SizeRow>,
) -> Result<SizeRow, CatalogError> {
    let missing = || CatalogError::Missing {
        entry: Entry::Stock(stock.to_owned()),
        field: side.as_str(),
    };
    let key = match value.ok_or_else(missing)? {
        Value::String(key) if key.trim().is_empty() => return Err(missing()),
        Value::String(key) if key.parse::<Length>().is_err() => key,
        size_or_other => {
            return Err(CatalogError::NotARowKey {
                stock: stock.to_owned(),
                side,
                found: size_or_other.to_string(),
            });
        }
    };

    let Some(row) = sizes.get(&key) else {
        return Err(CatalogError::UnknownSize {
            stock: stock.to_owned(),
            side,
            key,
        });
    };
    if row.side != side {
        return Err(CatalogError::WrongSide {
            stock: stock.to_owned(),
            side,
            key,
        });
    }
    Ok(row.clone())
}
