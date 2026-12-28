// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Reading stock data files and checking them against the rules.
//!
//! A file is read in two steps. Serde reads the text into the `Raw`
//! structs, where almost every field is optional, and refuses any field it
//! does not know. The functions below then build the public types, and
//! every rule is checked there. A field is optional to serde so that a
//! missing one is reported with the name of its entry, which serde's own
//! message would leave out.
//!
//! [`file()`] reads one file and checks all that can be checked within it.
//! [`merge()`] puts files together into a catalogue and checks what only the
//! whole can show: that each species a stock names exists, and that there
//! is one species to start a project with.

use std::collections::BTreeMap;

use kerf_core::{
    Category, Colour, Contents, Dimension, Document, Grain, Layer, LayerId, Length, MAX_NAME_CHARS,
    MAX_SIZE, Species, SpeciesId, SpeciesKind, Stock, StockId, TextFault, Units,
};
use serde::Deserialize;
use serde::de::IgnoredAny;
use toml::Value;
use toml::de::{DeTable, DeValue};
use toml::value::Datetime;

use crate::printed::{self, Printed, Unit};
use crate::{
    Catalog, CatalogError, Citation, Deduction, Disagreement, Entry, Extent, LengthRun, Measure,
    SizeRow, Source, StockRows,
};

/// The schema this version of Kerf reads.
///
/// Schema 1 was milestone 0's: one file, softwood only, with a stock entry
/// named by `name` and every size taken from the inch column. Schema 2
/// added `record`, ranges, rules, `[[lengths]]`, `[[species]]`, `[new_part]`
/// and the stock fields `id`, `category`, `grain`, `lengths` and `species`.
/// Schema 3 added the stock field `rough_thickness` and the kind of size
/// "standard thickness, rough".
pub(crate) const SCHEMA: i64 = 3;

/// One list of a data file: what it is called, the field its entries are
/// named by, and the way an error names one.
struct List {
    name: &'static str,
    named_by: &'static str,
    entry: fn(String) -> Entry,
}

const LISTS: [List; 5] = [
    List {
        name: "source",
        named_by: "designation",
        entry: Entry::Source,
    },
    List {
        name: "size",
        named_by: "key",
        entry: Entry::Size,
    },
    List {
        name: "lengths",
        named_by: "key",
        entry: Entry::Lengths,
    },
    List {
        name: "stock",
        named_by: "id",
        entry: Entry::Stock,
    },
    List {
        name: "species",
        named_by: "key",
        entry: Entry::Species,
    },
];

const INCHES: &[Unit] = &[Unit::Inch];
const MILLIMETRES: &[Unit] = &[Unit::Millimetre];
const FEET: &[Unit] = &[Unit::Foot];
const METRIC: &[Unit] = &[Unit::Metre, Unit::Millimetre];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    /// `schema_is_known` has checked this before the struct is read. It is
    /// named here only so that `deny_unknown_fields` lets it through.
    #[serde(rename = "schema")]
    _schema: IgnoredAny,
    default_species: Option<String>,
    new_part: Option<RawNewPart>,
    #[serde(default)]
    source: Vec<RawSource>,
    #[serde(default)]
    size: Vec<RawSize>,
    #[serde(default)]
    lengths: Vec<RawLengths>,
    #[serde(default)]
    stock: Vec<RawStock>,
    #[serde(default)]
    species: Vec<RawSpecies>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNewPart {
    length: Option<String>,
    free_width: Option<String>,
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
    record: Option<String>,
    inch: Option<String>,
    mm: Option<String>,
    check_rounded_to: Option<String>,
    most: Option<RawMost>,
    nominal: Option<String>,
    off: Option<RawOff>,
    cite: Option<RawCitation>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMost {
    inch: Option<String>,
    mm: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOff {
    inch: Option<String>,
    mm: Option<String>,
    from: Option<String>,
    to: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLengths {
    key: Option<String>,
    measures: Option<String>,
    feet: Option<RawRun>,
    metric: Option<RawRun>,
    cite: Option<RawCitation>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRun {
    from: Option<String>,
    to: Option<String>,
    step: Option<String>,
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
    id: Option<String>,
    name: Option<String>,
    category: Option<String>,
    grain: Option<String>,
    /// Any value for these four, so that a number typed where a row key
    /// belongs is reported as that, by this entry's name.
    thickness: Option<Value>,
    rough_thickness: Option<Value>,
    width: Option<Value>,
    lengths: Option<Value>,
    species: Option<Vec<String>>,
}

/// What a stock entry writes for a width it does not settle.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFree {
    free: Option<bool>,
    most: Option<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSpecies {
    key: Option<String>,
    name: Option<String>,
    kind: Option<String>,
    /// Any value. Serde would read three numbers out of a list of four and
    /// say nothing, so the list is checked by hand.
    colour: Option<Value>,
}

/// One data file, read and checked as far as it can be on its own.
pub(crate) struct File {
    sources: Vec<Source>,
    stock: Vec<(Stock, StockRows)>,
    species: Vec<Species>,
    default_species: Option<String>,
}

/// The size rows and length ranges of one file, by key. Stock entries name
/// them.
#[derive(Default)]
struct Tables {
    sizes: BTreeMap<String, SizeRow>,
    runs: BTreeMap<String, LengthRun>,
}

/// Where a new part starts, from a file's `[new_part]` table.
#[derive(Default)]
struct NewPart {
    length: Option<Length>,
    free_width: Option<Length>,
}

/// Which of a row's two printed values Kerf uses.
#[derive(Clone, Copy)]
enum Record {
    Inch,
    Mm,
}

/// Reads one data file and checks every rule that one file can break.
///
/// Sources are checked first, then size rows and length ranges, which cite
/// them, then stock entries, which name those.
pub(crate) fn file(text: &str) -> Result<File, CatalogError> {
    schema_is_known(text)?;
    let raw: RawFile = toml::from_str(text).map_err(|error| unreadable(text, &error))?;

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

    let mut tables = Tables::default();
    for (index, raw) in raw.size.into_iter().enumerate() {
        let row = size_row(raw, index + 1, &sources)?;
        if tables.sizes.contains_key(&row.key) {
            return Err(CatalogError::Duplicate {
                entry: Entry::Size(row.key),
            });
        }
        tables.sizes.insert(row.key.clone(), row);
    }
    for (index, raw) in raw.lengths.into_iter().enumerate() {
        let run = length_run(raw, index + 1, &sources)?;
        if tables.runs.contains_key(&run.key) {
            return Err(CatalogError::Duplicate {
                entry: Entry::Lengths(run.key),
            });
        }
        // A stock's `lengths` names either kind by its key, so the two
        // kinds share one set of keys.
        if tables.sizes.contains_key(&run.key) {
            return Err(CatalogError::SharedKey { key: run.key });
        }
        tables.runs.insert(run.key.clone(), run);
    }

    let new_part = new_part(raw.new_part)?;

    let mut stock: Vec<(Stock, StockRows)> = Vec::new();
    for (index, raw) in raw.stock.into_iter().enumerate() {
        let (entry, rows) = stock_entry(raw, index + 1, &tables, &new_part)?;
        if stock.iter().any(|(known, _)| known.id == entry.id) {
            return Err(CatalogError::Duplicate {
                entry: Entry::Stock(entry.id.as_str().to_owned()),
            });
        }
        stock.push((entry, rows));
    }

    let mut species: Vec<Species> = Vec::new();
    for (index, raw) in raw.species.into_iter().enumerate() {
        let entry = species_entry(raw, index + 1)?;
        if species.iter().any(|known| known.id == entry.id) {
            return Err(CatalogError::Duplicate {
                entry: Entry::Species(entry.id.as_str().to_owned()),
            });
        }
        species.push(entry);
    }

    Ok(File {
        sources,
        stock,
        species,
        default_species: raw.default_species,
    })
}

/// Puts files together into one catalogue, and checks what only the whole
/// can show.
pub(crate) fn merge(files: Vec<File>) -> Result<Catalog, CatalogError> {
    let mut sources: Vec<Source> = Vec::new();
    let mut stock: Vec<(Stock, StockRows)> = Vec::new();
    let mut species: Vec<Species> = Vec::new();
    let mut default_key: Option<String> = None;

    for file in files {
        for source in file.sources {
            // Each file records the sources it cites, so two files that
            // cite one document both record it. The records must be the
            // same: a difference means one was read from another file.
            match sources
                .iter()
                .find(|known| known.designation == source.designation)
            {
                Some(known) if *known == source => {}
                Some(_) => {
                    return Err(CatalogError::SourcesDisagree {
                        designation: source.designation,
                    });
                }
                None => sources.push(source),
            }
        }
        for (entry, rows) in file.stock {
            if stock.iter().any(|(known, _)| known.id == entry.id) {
                return Err(CatalogError::Duplicate {
                    entry: Entry::Stock(entry.id.as_str().to_owned()),
                });
            }
            stock.push((entry, rows));
        }
        for entry in file.species {
            if species.iter().any(|known| known.id == entry.id) {
                return Err(CatalogError::Duplicate {
                    entry: Entry::Species(entry.id.as_str().to_owned()),
                });
            }
            species.push(entry);
        }
        if let Some(key) = file.default_species
            && default_key.replace(key).is_some()
        {
            return Err(CatalogError::DefaultSpeciesTwice);
        }
    }

    for (entry, _) in &stock {
        if let Some(unknown) = entry
            .species
            .iter()
            .find(|key| !species.iter().any(|known| known.id == **key))
        {
            return Err(CatalogError::UnknownSpecies {
                stock: entry.id.as_str().to_owned(),
                key: unknown.as_str().to_owned(),
            });
        }
    }

    let default_key = default_key.ok_or(CatalogError::NoDefaultSpecies)?;
    let Some(default_species) = species
        .iter()
        .find(|known| known.id.as_str() == default_key)
        .cloned()
    else {
        return Err(CatalogError::UnknownDefaultSpecies { key: default_key });
    };

    // Library order. The sort keeps the files' own order between two
    // entries of one group and one size.
    stock.sort_by_key(|(entry, _)| {
        (
            shelf(entry.category),
            entry.thickness.starting(),
            entry.width.starting(),
        )
    });
    let (stock, rows): (Vec<Stock>, Vec<StockRows>) = stock.into_iter().unzip();

    // `kerf-core` decides what a project may hold, and a project copies its
    // stock and species from here. Its rules are run on the lot, so that
    // nothing a project would refuse can be offered. The units and the
    // layer are only there to make a whole project.
    Document::new(Contents {
        units: Units::FractionalInches,
        default_species: default_species.id.clone(),
        stock: stock.clone(),
        species: species.clone(),
        layers: vec![Layer::new(LayerId::new(1), "Layer 1")],
        parts: Vec::new(),
        joints: Vec::new(),
        saw: kerf_core::Saw::default(),
    })
    .map_err(CatalogError::Model)?;

    Ok(Catalog {
        sources,
        stock,
        rows,
        species,
        default_species,
    })
}

/// Where a group stands in the library: boards first, then thicker
/// softwood, then hardwood, then sheets.
const fn shelf(category: Category) -> u8 {
    match category {
        Category::Board => 0,
        Category::Dimension => 1,
        Category::Timber => 2,
        Category::Hardwood => 3,
        Category::Sheet => 4,
        Category::Other => 5,
    }
}

/// The TOML reader's refusal, with the entry it happened in where that can
/// be found.
fn unreadable(text: &str, error: &toml::de::Error) -> CatalogError {
    CatalogError::Toml {
        entry: error.span().and_then(|span| entry_at(text, span.start)),
        message: error.to_string(),
    }
}

/// The entry that holds the byte at `offset` of a file's text.
///
/// The TOML reader says where in the text a fault is, and not which entry
/// that is. An entry runs from its `[[header]]` to the next header, and the
/// reader records where each header starts, so the entry is the one whose
/// header is the last to start at or before the fault. `None` if no entry
/// starts before it, as for a fault in the lines at the top of the file,
/// or if the last header is not one Kerf knows, as for `[[stocks]]`.
///
/// The text is read a second time here, leniently: a fault in one line
/// still leaves the headers above it readable.
fn entry_at(text: &str, offset: usize) -> Option<Entry> {
    let (file, _) = DeTable::parse_recoverable(text);

    // The last header at or before the fault, and the entry it opens, if
    // it opens one.
    let mut last: Option<(usize, Option<Entry>)> = None;
    let mut starts_at = |start: usize, entry: Option<Entry>| {
        if start <= offset && last.as_ref().is_none_or(|(known, _)| *known <= start) {
            last = Some((start, entry));
        }
    };

    for (key, value) in file.get_ref() {
        let key: &str = key.get_ref();
        match value.get_ref() {
            DeValue::Array(entries) => {
                let list = LISTS.iter().find(|list| list.name == key);
                for (index, entry) in entries.iter().enumerate() {
                    let named = list.map(|list| {
                        entry
                            .get_ref()
                            .as_table()
                            .and_then(|fields| fields.get(list.named_by))
                            .and_then(|value| value.get_ref().as_str())
                            .filter(|name| !name.trim().is_empty())
                            .map_or(
                                Entry::Unnamed {
                                    list: list.name,
                                    position: index + 1,
                                },
                                |name| (list.entry)(name.to_owned()),
                            )
                    });
                    starts_at(entry.span().start, named);
                }
            }
            DeValue::Table(_) => {
                starts_at(
                    value.span().start,
                    (key == "new_part").then_some(Entry::NewPart),
                );
            }
            _ => {}
        }
    }
    last.and_then(|(_, entry)| entry)
}

/// Checks the schema version before anything else is looked at.
///
/// A file written for another Kerf holds fields this one does not know, or
/// lacks ones it needs. Reading the version first means such a file is
/// refused for its version, which is the true reason, and not for the first
/// field that differs.
fn schema_is_known(text: &str) -> Result<(), CatalogError> {
    let file: toml::Table = toml::from_str(text).map_err(|error| unreadable(text, &error))?;
    match file.get("schema") {
        None => Err(CatalogError::NoSchema),
        Some(Value::Integer(SCHEMA)) => Ok(()),
        Some(other) => Err(CatalogError::UnknownSchema {
            found: other.to_string(),
        }),
    }
}

/// What is wrong with a piece of text as a file holds it, if anything.
///
/// These are `kerf-core`'s rules for a name or a key, kept for every text
/// in a data file: a citation with a line break in it would break the line
/// the app shows it on.
fn text_fault(text: &str) -> Option<TextFault> {
    if text.is_empty() {
        Some(TextFault::Empty)
    } else if text.trim() != text {
        Some(TextFault::SpaceAtAnEnd)
    } else if text.chars().any(char::is_control) {
        Some(TextFault::ControlCharacter)
    } else {
        None
    }
}

/// The text of a field that must be there: not empty, with no space at
/// either end and no line break.
fn required(
    value: Option<String>,
    entry: &Entry,
    field: &'static str,
) -> Result<String, CatalogError> {
    let text = value
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| CatalogError::Missing {
            entry: entry.clone(),
            field,
        })?;
    match text_fault(&text) {
        Some(fault) => Err(CatalogError::BadText {
            entry: entry.clone(),
            field,
            fault,
        }),
        None => Ok(text),
    }
}

/// The text of a key or a name, which must also be short enough for a list
/// to show.
fn named(
    value: Option<String>,
    entry: &Entry,
    field: &'static str,
) -> Result<String, CatalogError> {
    let text = required(value, entry, field)?;
    if text.chars().count() > MAX_NAME_CHARS {
        return Err(CatalogError::BadText {
            entry: entry.clone(),
            field,
            fault: TextFault::TooLong,
        });
    }
    Ok(text)
}

/// Words as a message lists them: `"a", "b" or "c"`.
fn listed(words: &[&str]) -> String {
    let quoted: Vec<String> = words.iter().map(|word| format!("\"{word}\"")).collect();
    match quoted.as_slice() {
        [] => String::new(),
        [only] => only.clone(),
        [first @ .., last] => format!("{} or {last}", first.join(", ")),
    }
}

/// What a field that takes a word from a short list stands for.
fn one_of<T: Copy, const N: usize>(
    value: Option<String>,
    entry: &Entry,
    field: &'static str,
    choices: [(&'static str, T); N],
) -> Result<T, CatalogError> {
    let word = required(value, entry, field)?;
    choices
        .iter()
        .find(|(known, _)| *known == word)
        .map(|(_, choice)| *choice)
        .ok_or_else(|| CatalogError::NotOneOf {
            entry: entry.clone(),
            field,
            found: word,
            allowed: listed(&choices.map(|(known, _)| known)),
        })
}

/// A source, with every field present. `position` counts from 1 and names
/// a source that has no designation.
fn source(raw: RawSource, position: usize) -> Result<Source, CatalogError> {
    let unnamed = Entry::Unnamed {
        list: "source",
        position,
    };
    let designation = named(raw.designation, &unnamed, "designation")?;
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
    let sha256 = raw
        .sha256
        .filter(|text| !text.is_empty())
        .ok_or_else(|| missing("sha256"))?;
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

/// One printed value of a size: the field it is written in, its text, and
/// what it reads as.
struct PrintedField {
    field: &'static str,
    text: String,
    printed: Printed,
}

/// Reads a field that holds a size as the source prints it, in one of
/// `units`.
fn printed_in(
    text: Option<String>,
    entry: &Entry,
    field: &'static str,
    units: &[Unit],
) -> Result<PrintedField, CatalogError> {
    let text = required(text, entry, field)?;
    let printed = printed::read(&text).map_err(|error| CatalogError::BadLength {
        entry: entry.clone(),
        field,
        error,
    })?;
    // The reader knows every unit, so each value is held to its own field
    // here. An inch value typed under `mm` would otherwise check itself.
    if !units.contains(&printed.unit) {
        let endings: Vec<&str> = units.iter().map(|unit| unit.ending()).collect();
        return Err(CatalogError::WrongUnit {
            entry: entry.clone(),
            field,
            found: text,
            wanted: listed(&endings),
        });
    }
    Ok(PrintedField {
        field,
        text,
        printed,
    })
}

/// A value Kerf uses must be more than nothing, and one in inches or feet
/// must be on the 1/64 in grid (`AGENTS.md`).
fn usable(entry: &Entry, value: &PrintedField) -> Result<Length, CatalogError> {
    let length = value.printed.length;
    if length == Length::ZERO {
        return Err(CatalogError::ZeroSize {
            entry: entry.clone(),
            field: value.field,
        });
    }
    if value.printed.unit.is_customary() && length.nm() % Length::SIXTY_FOURTH_INCH.nm() != 0 {
        return Err(CatalogError::OffInchGrid {
            entry: entry.clone(),
            field: value.field,
            found: value.text.clone(),
        });
    }
    Ok(length)
}

/// The size Kerf uses, out of the two printed values of it: `counts`, once
/// `checks` has agreed with it.
///
/// The two may differ by half of the last place `checks` is printed to,
/// which is how far rounding can have moved it. `rounded_to` replaces that
/// last place where the source rounded further than its digits show.
fn agreed(
    entry: &Entry,
    counts: &PrintedField,
    checks: &PrintedField,
    rounded_to: Option<Length>,
) -> Result<Length, CatalogError> {
    let length = usable(entry, counts)?;
    let allowed = rounded_to.map_or(checks.printed.half_step, |step| {
        Length::from_nm(step.nm() / 2)
    });
    // The parser reads no minus sign, so neither value is below zero and
    // the difference cannot overflow.
    let apart = Length::from_nm((length.nm() - checks.printed.length.nm()).abs());
    if apart > allowed {
        return Err(CatalogError::PrintedSizesDisagree(Box::new(Disagreement {
            entry: entry.clone(),
            counts: counts.field,
            counted: counts.text.clone(),
            checks: checks.field,
            checked: checks.text.clone(),
            apart,
            allowed,
        })));
    }
    Ok(length)
}

/// The size of an inch value and a millimetre value of one thing, by the
/// row's `record`.
fn by_record(
    entry: &Entry,
    record: Record,
    inch: &PrintedField,
    mm: &PrintedField,
    rounded_to: Option<Length>,
) -> Result<Length, CatalogError> {
    match record {
        Record::Inch => agreed(entry, inch, mm, rounded_to),
        Record::Mm => agreed(entry, mm, inch, rounded_to),
    }
}

/// A size row, checked. `position` counts from 1 and names a row that has
/// no key.
fn size_row(raw: RawSize, position: usize, sources: &[Source]) -> Result<SizeRow, CatalogError> {
    let unnamed = Entry::Unnamed {
        list: "size",
        position,
    };
    let key = named(raw.key, &unnamed, "key")?;
    let entry = Entry::Size(key.clone());

    let extent = one_of(
        raw.side,
        &entry,
        "side",
        Extent::ALL.map(|extent| (extent.as_str(), extent)),
    )?;
    let measures = one_of(
        raw.measures,
        &entry,
        "measures",
        Measure::ALL.map(|measure| (measure.as_str(), measure)),
    )?;
    let record = one_of(
        raw.record,
        &entry,
        "record",
        [("inch", Record::Inch), ("mm", Record::Mm)],
    )?;

    let has_rule = raw.nominal.is_some() || raw.off.is_some();
    let has_printed = raw.inch.is_some()
        || raw.mm.is_some()
        || raw.most.is_some()
        || raw.check_rounded_to.is_some();
    let (length, most, rule) = if has_rule {
        if has_printed {
            return Err(CatalogError::TwoForms { size: key });
        }
        let rule = worked_out(&entry, record, raw.nominal, raw.off)?;
        // `worked_out` has checked that less comes off than there is.
        let length = Length::from_nm(rule.nominal.nm() - rule.off.nm());
        (length, None, Some(rule))
    } else {
        let rounded_to = raw
            .check_rounded_to
            .map(|text| rounding(&entry, text))
            .transpose()?;
        let inch = printed_in(raw.inch, &entry, "inch", INCHES)?;
        let mm = printed_in(raw.mm, &entry, "mm", MILLIMETRES)?;
        let length = by_record(&entry, record, &inch, &mm, rounded_to)?;
        let most = raw
            .most
            .map(|most| {
                let inch = printed_in(most.inch, &entry, "most.inch", INCHES)?;
                let mm = printed_in(most.mm, &entry, "most.mm", MILLIMETRES)?;
                let most = by_record(&entry, record, &inch, &mm, rounded_to)?;
                if most <= length {
                    return Err(CatalogError::NotInOrder {
                        entry: entry.clone(),
                        fault: "`most` is not more than the size itself, which is the least \
                                the row allows",
                    });
                }
                Ok(most)
            })
            .transpose()?;
        (length, most, None)
    };

    let citation = citation(raw.cite, &entry, sources)?;

    Ok(SizeRow {
        key,
        extent,
        measures,
        length,
        most,
        rule,
        citation,
    })
}

/// What a row's checking value was rounded to, where its digits alone do
/// not say: `check_rounded_to = "10 mm"`.
fn rounding(entry: &Entry, text: String) -> Result<Length, CatalogError> {
    let field = "check_rounded_to";
    let value = printed_in(Some(text), entry, field, &Unit::ALL)?;
    if value.printed.length == Length::ZERO {
        return Err(CatalogError::ZeroSize {
            entry: entry.clone(),
            field,
        });
    }
    Ok(value.printed.length)
}

/// The rule of a row that prints no size: so much off the nominal size.
///
/// This is the one place a size is worked out and not copied. The source
/// gives timbers no other way (`docs/adr/0006-stock-data-sources.md`), and
/// the row holds everything the sum needs, each part as printed.
fn worked_out(
    entry: &Entry,
    record: Record,
    nominal: Option<String>,
    off: Option<RawOff>,
) -> Result<Deduction, CatalogError> {
    let out_of_order = |fault| CatalogError::NotInOrder {
        entry: entry.clone(),
        fault,
    };

    let nominal = usable(entry, &printed_in(nominal, entry, "nominal", INCHES)?)?;
    let off = off.ok_or_else(|| CatalogError::Missing {
        entry: entry.clone(),
        field: "off",
    })?;
    let off_inch = printed_in(off.inch, entry, "off.inch", INCHES)?;
    let off_mm = printed_in(off.mm, entry, "off.mm", MILLIMETRES)?;
    let taken = by_record(entry, record, &off_inch, &off_mm, None)?;

    // The printed row covers a range of nominal sizes. The last may be
    // left out for a row that covers every size from the first up.
    let from = usable(entry, &printed_in(off.from, entry, "off.from", INCHES)?)?;
    let to = off
        .to
        .map(|text| usable(entry, &printed_in(Some(text), entry, "off.to", INCHES)?))
        .transpose()?;
    if to.is_some_and(|to| to < from) {
        return Err(out_of_order("`off.to` is less than `off.from`"));
    }
    if nominal < from || to.is_some_and(|to| nominal > to) {
        return Err(out_of_order(
            "`nominal` is not one of the nominal sizes the cited row covers, which run from \
             `off.from` to `off.to`",
        ));
    }
    if taken >= nominal {
        return Err(out_of_order(
            "what comes `off` is as much as the `nominal` size, or more",
        ));
    }

    Ok(Deduction {
        nominal,
        off: taken,
    })
}

/// A range of lengths, checked. `position` counts from 1 and names an
/// entry that has no key.
fn length_run(
    raw: RawLengths,
    position: usize,
    sources: &[Source],
) -> Result<LengthRun, CatalogError> {
    let unnamed = Entry::Unnamed {
        list: "lengths",
        position,
    };
    let key = named(raw.key, &unnamed, "key")?;
    let entry = Entry::Lengths(key.clone());
    let out_of_order = |fault| CatalogError::NotInOrder {
        entry: entry.clone(),
        fault,
    };

    let measures = one_of(
        raw.measures,
        &entry,
        "measures",
        Measure::ALL.map(|measure| (measure.as_str(), measure)),
    )?;

    // The feet are what Kerf uses: softwood and hardwood are both sold by
    // the foot, and the sources' metres are those feet rounded.
    let feet = raw.feet.unwrap_or_default();
    let metric = raw.metric.unwrap_or_default();
    let from = agreed(
        &entry,
        &printed_in(feet.from, &entry, "feet.from", FEET)?,
        &printed_in(metric.from, &entry, "metric.from", METRIC)?,
        None,
    )?;
    let to = agreed(
        &entry,
        &printed_in(feet.to, &entry, "feet.to", FEET)?,
        &printed_in(metric.to, &entry, "metric.to", METRIC)?,
        None,
    )?;
    let step = agreed(
        &entry,
        &printed_in(feet.step, &entry, "feet.step", FEET)?,
        &printed_in(metric.step, &entry, "metric.step", METRIC)?,
        None,
    )?;

    if to < from {
        return Err(out_of_order("`feet.to` is less than `feet.from`"));
    }
    // No part can be longer than this, and it keeps the list of lengths
    // short however small the step.
    if to > MAX_SIZE {
        return Err(out_of_order("`feet.to` is longer than any part can be"));
    }
    // `usable` has refused a step of nothing, and the three are not below
    // zero, so neither the difference nor the remainder can fail.
    if (to.nm() - from.nm()) % step.nm() != 0 {
        return Err(out_of_order(
            "`feet.to` is not a whole number of steps from `feet.from`",
        ));
    }

    let citation = citation(raw.cite, &entry, sources)?;

    Ok(LengthRun {
        key,
        measures,
        from,
        to,
        step,
        citation,
    })
}

/// A citation: all four parts present, a source the file records, and a
/// page that source has.
fn citation(
    raw: Option<RawCitation>,
    entry: &Entry,
    sources: &[Source],
) -> Result<Citation, CatalogError> {
    let raw = raw
        .filter(|raw| {
            raw.source.is_some() || raw.table.is_some() || raw.page.is_some() || raw.row.is_some()
        })
        .ok_or_else(|| CatalogError::NoCitation {
            entry: entry.clone(),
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
            entry: entry.clone(),
            designation: source,
        });
    };
    if page == 0 || page > cited.pages {
        return Err(CatalogError::NoSuchPage {
            entry: entry.clone(),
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

/// A file's `[new_part]` table: sizes that are not stock sizes and have no
/// source, so they are held apart from every row.
fn new_part(raw: Option<RawNewPart>) -> Result<NewPart, CatalogError> {
    let starting = |text: Option<String>, field: &'static str| {
        let Some(text) = text else {
            return Ok(None);
        };
        let entry = Entry::NewPart;
        let text = required(Some(text), &entry, field)?;
        let length = text
            .parse::<Length>()
            .map_err(|error| CatalogError::BadLength {
                entry: entry.clone(),
                field,
                error,
            })?;
        if length == Length::ZERO {
            return Err(CatalogError::ZeroSize { entry, field });
        }
        Ok(Some(length))
    };
    let Some(raw) = raw else {
        return Ok(NewPart::default());
    };
    Ok(NewPart {
        length: starting(raw.length, "length")?,
        free_width: starting(raw.free_width, "free_width")?,
    })
}

/// A stock entry, with each of its rows found. `position` counts from 1
/// and names an entry that has no id.
fn stock_entry(
    raw: RawStock,
    position: usize,
    tables: &Tables,
    new_part: &NewPart,
) -> Result<(Stock, StockRows), CatalogError> {
    let unnamed = Entry::Unnamed {
        list: "stock",
        position,
    };
    let id = named(raw.id, &unnamed, "id")?;
    let entry = Entry::Stock(id.clone());
    let missing = |entry: &Entry, field| CatalogError::Missing {
        entry: entry.clone(),
        field,
    };
    let out_of_order = |fault| CatalogError::NotInOrder {
        entry: entry.clone(),
        fault,
    };

    let name = named(raw.name, &entry, "name")?;
    let category = one_of(
        raw.category,
        &entry,
        "category",
        [
            ("board", Category::Board),
            ("dimension", Category::Dimension),
            ("timber", Category::Timber),
            ("hardwood", Category::Hardwood),
            ("sheet", Category::Sheet),
            ("other", Category::Other),
        ],
    )?;
    let grain = one_of(
        raw.grain,
        &entry,
        "grain",
        [("along length", Grain::AlongLength), ("none", Grain::None)],
    )?;

    let thickness_value = raw.thickness.ok_or_else(|| missing(&entry, "thickness"))?;
    let thickness_row = size_named(
        row_key(thickness_value, &id, "thickness")?,
        &id,
        "thickness",
        Extent::Thickness,
        tables,
    )?;
    let rough_row = raw
        .rough_thickness
        .map(|value| rough_thickness(value, &id, tables))
        .transpose()?;

    let (width, width_row) = match raw.width.ok_or_else(|| missing(&entry, "width"))? {
        // A width the stock does not settle: `{ free = true }`, with the
        // most it can be where a sheet limits it.
        table @ Value::Table(_) => {
            let free: RawFree = table.try_into().map_err(|error| CatalogError::Toml {
                entry: Some(entry.clone()),
                message: error.to_string(),
            })?;
            if free.free != Some(true) {
                return Err(out_of_order(
                    "`width` is a table that does not say `free = true`: write the key of a \
                     size row, or `{ free = true }` for a width the stock does not settle",
                ));
            }
            let most_row = free
                .most
                .map(|value| {
                    size_named(
                        row_key(value, &id, "width.most")?,
                        &id,
                        "width.most",
                        Extent::Width,
                        tables,
                    )
                })
                .transpose()?;
            let suggested = new_part
                .free_width
                .ok_or_else(|| missing(&Entry::NewPart, "free_width"))?;
            if most_row.as_ref().is_some_and(|row| suggested > row.length) {
                return Err(out_of_order(
                    "the width a new part starts with, `free_width` in [new_part], is more \
                     than the stock gives",
                ));
            }
            let most = most_row.as_ref().map(|row| row.length);
            (Dimension::Free { suggested, most }, most_row)
        }
        value => {
            let row = size_named(
                row_key(value, &id, "width")?,
                &id,
                "width",
                Extent::Width,
                tables,
            )?;
            (settled_by(&row), Some(row))
        }
    };

    // `lengths` names a range, or the row of a sheet's one length.
    let (length_row, run) = match raw.lengths {
        None => (None, None),
        Some(value) => {
            let key = row_key(value, &id, "lengths")?;
            match tables.runs.get(&key) {
                Some(run) => (None, Some(run.clone())),
                None => (
                    Some(size_named(key, &id, "lengths", Extent::Length, tables)?),
                    None,
                ),
            }
        }
    };
    let lengths = match (&length_row, &run) {
        (Some(row), _) => vec![row.length],
        (None, Some(run)) => run.lengths(),
        (None, None) => Vec::new(),
    };

    let mut species: Vec<SpeciesId> = Vec::new();
    for key in raw.species.unwrap_or_default() {
        if let Some(fault) = text_fault(&key) {
            return Err(CatalogError::BadText {
                entry: entry.clone(),
                field: "species",
                fault,
            });
        }
        let key = SpeciesId::new(key);
        if species.contains(&key) {
            return Err(out_of_order("`species` lists a species twice"));
        }
        species.push(key);
    }

    let suggested_length = new_part
        .length
        .ok_or_else(|| missing(&Entry::NewPart, "length"))?;

    let rows = StockRows {
        thickness: thickness_row,
        rough_thickness: rough_row,
        width: width_row,
        length: length_row,
        lengths: run,
    };
    let stock = Stock {
        id: StockId::new(id),
        name,
        category,
        width,
        thickness: settled_by(&rows.thickness),
        suggested_length,
        lengths,
        grain,
        species,
        source: rows.in_words(),
        rough_thickness: rows.rough_thickness.as_ref().map(|row| row.length),
    };
    Ok((stock, rows))
}

/// The side of a stock that a row settles. A row that prints one size gives
/// a side that comes at that size. A row that prints a least and a most, as
/// a plywood thickness is printed, gives a side that comes anywhere between
/// the two: no one figure is the size, and the user measures the piece.
const fn settled_by(row: &SizeRow) -> Dimension {
    match row.most {
        Some(most) => Dimension::Range {
            least: row.length,
            most,
        },
        None => Dimension::Fixed(row.length),
    }
}

/// The key a stock entry writes where a size belongs.
///
/// The value must be the key of a row. A number is refused, and so is text
/// that reads as a size, because either would be a size with no source.
fn row_key(value: Value, stock: &str, field: &'static str) -> Result<String, CatalogError> {
    match value {
        Value::String(key) if key.trim().is_empty() => Err(CatalogError::Missing {
            entry: Entry::Stock(stock.to_owned()),
            field,
        }),
        Value::String(key) if printed::read(&key).is_err() => Ok(key),
        size_or_other => Err(CatalogError::NotARowKey {
            stock: stock.to_owned(),
            field,
            found: size_or_other.to_string(),
        }),
    }
}

/// The row a stock's `rough_thickness` names: a thickness row that gives a
/// rough thickness, as one size.
///
/// Hardwood is sold and its board feet counted by the thickness it had as
/// sawn. A row of another kind named here, such as the surfaced row, would
/// count every board short, so the row must say what it measures.
fn rough_thickness(value: Value, stock: &str, tables: &Tables) -> Result<SizeRow, CatalogError> {
    let field = "rough_thickness";
    let row = size_named(
        row_key(value, stock, field)?,
        stock,
        field,
        Extent::Thickness,
        tables,
    )?;
    let out_of_order = |fault| CatalogError::NotInOrder {
        entry: Entry::Stock(stock.to_owned()),
        fault,
    };
    if row.measures != Measure::StandardRough {
        return Err(out_of_order(
            "`rough_thickness` names a row that does not measure \"standard thickness, rough\"",
        ));
    }
    if row.most.is_some() {
        return Err(out_of_order(
            "`rough_thickness` names a row with a least and a most, and a rough thickness is one \
             size",
        ));
    }
    Ok(row)
}

/// The size row with this key, which must measure what the field that
/// names it needs.
fn size_named(
    key: String,
    stock: &str,
    field: &'static str,
    wanted: Extent,
    tables: &Tables,
) -> Result<SizeRow, CatalogError> {
    let Some(row) = tables.sizes.get(&key) else {
        return Err(CatalogError::UnknownSize {
            stock: stock.to_owned(),
            field,
            key,
        });
    };
    if row.extent != wanted {
        return Err(CatalogError::WrongSide {
            stock: stock.to_owned(),
            field,
            key,
            found: row.extent,
            wanted,
        });
    }
    Ok(row.clone())
}

/// A species, checked. `position` counts from 1 and names an entry that
/// has no key.
fn species_entry(raw: RawSpecies, position: usize) -> Result<Species, CatalogError> {
    let unnamed = Entry::Unnamed {
        list: "species",
        position,
    };
    let key = named(raw.key, &unnamed, "key")?;
    let entry = Entry::Species(key.clone());
    let name = named(raw.name, &entry, "name")?;
    let kind = one_of(
        raw.kind,
        &entry,
        "kind",
        [
            ("softwood", SpeciesKind::Softwood),
            ("hardwood", SpeciesKind::Hardwood),
            ("panel", SpeciesKind::Panel),
        ],
    )?;
    let written = raw.colour.ok_or_else(|| CatalogError::Missing {
        entry: entry.clone(),
        field: "colour",
    })?;
    // Red, green and blue, and nothing else: three whole numbers that each
    // fit in a byte.
    let amounts: Option<Vec<u8>> = written.as_array().and_then(|amounts| {
        amounts
            .iter()
            .map(|amount| {
                amount
                    .as_integer()
                    .and_then(|amount| u8::try_from(amount).ok())
            })
            .collect()
    });
    let Some(&[red, green, blue]) = amounts.as_deref() else {
        return Err(CatalogError::NotAColour {
            species: key,
            found: written.to_string(),
        });
    };
    Ok(Species {
        id: SpeciesId::new(key),
        name,
        kind,
        colour: Colour::new(red, green, blue),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_listed_as_a_sentence_reads() {
        assert_eq!(listed(&[]), "");
        assert_eq!(listed(&["inch"]), "\"inch\"");
        assert_eq!(listed(&["inch", "mm"]), "\"inch\" or \"mm\"");
        assert_eq!(
            listed(&["thickness", "width", "length"]),
            "\"thickness\", \"width\" or \"length\""
        );
    }

    /// An entry runs from its header to the next. The text below has its
    /// headers at known places, and each asked-for place is on the line
    /// the comment names.
    #[test]
    fn the_entry_at_a_place_is_the_one_whose_header_came_last() {
        let text = "schema = 3\n\
                    [[size]]\nkey = \"a\"\nside = \"width\"\n\
                    [[size]]\nside = \"width\"\n\
                    [new_part]\nlength = \"24 in\"\n\
                    [[stock]]\nid = \"2x4\"\nwidth = \"a\"\n";
        let at = |needle: &str| {
            let offset = text.find(needle).unwrap();
            entry_at(text, offset)
        };
        // The first line is above every entry.
        assert_eq!(at("schema"), None);
        // Inside the first row, which has a key.
        assert_eq!(at("key = \"a\""), Some(Entry::Size("a".to_owned())));
        // The second row has no key, so it is counted.
        let second_side = text.rfind("side = \"width\"").unwrap();
        assert_eq!(
            entry_at(text, second_side),
            Some(Entry::Unnamed {
                list: "size",
                position: 2
            })
        );
        assert_eq!(at("length = "), Some(Entry::NewPart));
        assert_eq!(at("width = \"a\""), Some(Entry::Stock("2x4".to_owned())));
    }

    /// A header Kerf does not know ends the entry before it. A fault under
    /// `[[stocks]]` is not a fault in the size row above.
    #[test]
    fn a_header_kerf_does_not_know_opens_no_entry() {
        let text = "schema = 3\n\
                    [[size]]\nkey = \"a\"\n\
                    [[stocks]]\nid = \"2x4\"\n\
                    [extra]\nword = 1\n";
        let at = |needle: &str| entry_at(text, text.find(needle).unwrap());
        assert_eq!(at("key = \"a\""), Some(Entry::Size("a".to_owned())));
        assert_eq!(at("[[stocks]]"), None);
        assert_eq!(at("id = \"2x4\""), None);
        assert_eq!(at("word = 1"), None);
    }

    // -----------------------------------------------------------------------
    // Several files as one catalogue
    //
    // `Catalog::from_toml_str` reads one file, and the built-in files are
    // fixed, so what `merge` refuses can only be shown from in here. The
    // files below are made up: their sizes are whole inches and their
    // source does not exist.
    // -----------------------------------------------------------------------

    /// A file of species, with the one a project starts with.
    const SPECIES: &str = r#"
schema = 3
default_species = "deal"

[[species]]
key = "deal"
name = "Deal"
kind = "softwood"
colour = [230, 200, 150]
"#;

    /// A file with one source, a thickness row of 1 in, a width row of
    /// 2 in, and one stock that names them and is sold in a species the
    /// file does not hold.
    fn lumber(id: &str, category: &str) -> String {
        format!(
            r#"
schema = 3

[new_part]
length = "10 in"

[[source]]
designation = "TEST 1"
title = "A made-up table of sizes"
publisher = "Nobody"
edition = "First"
date = "June 2000"
address = "https://example.invalid/test-1"
retrieved = 2000-06-01
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
pages = 9

[[size]]
key = "thick"
side = "thickness"
measures = "minimum dressed size, dry"
inch = "1 in"
mm = "25.4 mm"
record = "inch"
cite.source = "TEST 1"
cite.table = "Table A"
cite.page = 3
cite.row = "first row"

[[size]]
key = "wide"
side = "width"
measures = "minimum dressed size, dry"
inch = "2 in"
mm = "50.8 mm"
record = "inch"
cite.source = "TEST 1"
cite.table = "Table A"
cite.page = 3
cite.row = "second row"

[[stock]]
id = "{id}"
name = "{id}"
category = "{category}"
grain = "along length"
thickness = "thick"
width = "wide"
species = ["deal"]
"#
        )
    }

    fn merged(texts: &[&str]) -> Result<Catalog, CatalogError> {
        merge(
            texts
                .iter()
                .map(|text| file(text))
                .collect::<Result<Vec<_>, _>>()?,
        )
    }

    fn ids(catalog: &Catalog) -> Vec<&str> {
        catalog
            .all_stock()
            .iter()
            .map(|stock| stock.id.as_str())
            .collect()
    }

    #[test]
    fn a_stock_may_be_sold_in_a_species_another_file_holds() {
        let stick = lumber("stick", "dimension");
        let catalog = merged(&[&stick, SPECIES]).unwrap();
        assert_eq!(ids(&catalog), ["stick"]);
        assert_eq!(catalog.default_species().id.as_str(), "deal");
        assert_eq!(catalog.all_species().len(), 1);

        // On its own the file names a species nobody holds.
        assert_eq!(
            merged(&[&stick]).unwrap_err(),
            CatalogError::UnknownSpecies {
                stock: "stick".to_owned(),
                key: "deal".to_owned(),
            }
        );
    }

    /// Each file records the sources it cites. Two files that cite one
    /// document both record it, and the catalogue holds it once. Their row
    /// keys are their own: both files have a row `thick`.
    #[test]
    fn a_source_recorded_in_two_files_is_one_source() {
        let stick = lumber("stick", "dimension");
        let slat = lumber("slat", "board");
        let catalog = merged(&[&stick, &slat, SPECIES]).unwrap();
        assert_eq!(catalog.sources().len(), 1);
        assert_eq!(ids(&catalog), ["slat", "stick"]);
    }

    /// Two records of one source that differ mean one of the files was read
    /// from another document, or its record was mistyped.
    #[test]
    fn two_records_of_one_source_must_be_the_same() {
        let stick = lumber("stick", "dimension");
        for (old, new) in [
            ("pages = 9", "pages = 10"),
            ("retrieved = 2000-06-01", "retrieved = 2000-06-02"),
            ("edition = \"First\"", "edition = \"Second\""),
        ] {
            let slat = lumber("slat", "board");
            assert!(slat.contains(old));
            let slat = slat.replacen(old, new, 1);
            assert_eq!(
                merged(&[&stick, &slat, SPECIES]).unwrap_err(),
                CatalogError::SourcesDisagree {
                    designation: "TEST 1".to_owned()
                },
                "{new}"
            );
        }
    }

    #[test]
    fn a_stock_key_and_a_species_key_are_used_once_across_files() {
        let stick = lumber("stick", "dimension");
        let another_stick = lumber("stick", "board");
        assert_eq!(
            merged(&[&stick, &another_stick, SPECIES]).unwrap_err(),
            CatalogError::Duplicate {
                entry: Entry::Stock("stick".to_owned())
            }
        );

        let more_species = SPECIES.replacen("default_species = \"deal\"\n", "", 1);
        assert_ne!(more_species, SPECIES);
        assert_eq!(
            merged(&[&stick, SPECIES, &more_species]).unwrap_err(),
            CatalogError::Duplicate {
                entry: Entry::Species("deal".to_owned())
            }
        );
    }

    /// A project starts with one species, so exactly one file names it.
    #[test]
    fn exactly_one_file_names_the_species_a_project_starts_with() {
        let stick = lumber("stick", "dimension");
        let none = SPECIES.replacen("default_species = \"deal\"\n", "", 1);
        assert_eq!(
            merged(&[&stick, &none]).unwrap_err(),
            CatalogError::NoDefaultSpecies
        );

        let second = SPECIES
            .replacen("default_species = \"deal\"", "default_species = \"ply\"", 1)
            .replacen("key = \"deal\"", "key = \"ply\"", 1);
        assert_eq!(
            merged(&[&stick, SPECIES, &second]).unwrap_err(),
            CatalogError::DefaultSpeciesTwice
        );
    }

    /// The library order runs over the whole catalogue, whichever file an
    /// entry came from: boards, then dimension lumber, then timbers.
    #[test]
    fn stock_from_every_file_stands_in_one_library_order() {
        let post = lumber("post", "timber");
        let slat = lumber("slat", "board");
        let stick = lumber("stick", "dimension");
        let catalog = merged(&[&post, SPECIES, &stick, &slat]).unwrap();
        assert_eq!(ids(&catalog), ["slat", "stick", "post"]);
    }
}
