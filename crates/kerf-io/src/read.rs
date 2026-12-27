// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Reading the text of a project file into a document.
//!
//! A project file is user input: it may have been edited by hand, merged,
//! cut short, or written by a Kerf that does not exist yet. So the text
//! goes through four gates, and each refuses with a [`Fault`] that says
//! where and what:
//!
//! 1. The TOML reader takes the text apart. Text that is not TOML, and a
//!    key written twice, stop here.
//! 2. The `kerf` line is read before anything else. A newer format is
//!    refused for being newer, which is the true reason, and not for the
//!    first key this Kerf does not know. An older one is brought up to date
//!    a step at a time ([`STEPS`]).
//! 3. Serde reads the tables into the `Raw` structs below, which are the
//!    layout of the file and refuse any key they do not name. Every value
//!    is kept as it was written together with its place in the text, so
//!    that the functions that follow can turn each into a `kerf-core` value
//!    and say, in the user's words and with the line, why one does not
//!    read.
//! 4. `Document::new` checks the document's own rules, so a file that names
//!    a stock it does not hold is refused with the same words as a command
//!    that would do so.

use std::borrow::Cow;
use std::fmt;

use kerf_core::{
    Colour, Contents, Dimension, Document, Layer, LayerId, Length, Orientation, ParseLengthError,
    Part, PartId, Placement, Point3, Sizing, Species, SpeciesId, Square, Stock, StockId, Turn,
};
use serde::Deserialize;
use serde::de::{self, IgnoredAny, Visitor};
use toml::de::{DeTable, DeValue, Deserializer};
use toml::{Spanned, Value};

use crate::spelling::{
    DIRECTIONS, axis, category, grain, read_colour, read_degrees, read_direction, species_kind,
    units, visibility,
};
use crate::{FORMAT, Fault, Place, ProjectError};

/// The document that the text of a project file holds.
///
/// # Errors
///
/// [`ProjectError::Unreadable`], with the first fault in the text. No part
/// of a text with a fault in it is opened.
pub fn from_text(text: &str) -> Result<Document, ProjectError> {
    document(text).map_err(|fault| ProjectError::Unreadable { file: None, fault })
}

fn document(text: &str) -> Result<Document, Fault> {
    if text.trim().is_empty() {
        return Err(Fault::Empty);
    }
    let source = Source(text);
    let file = DeTable::parse(text).map_err(|error| source.toml(&error, 0))?;
    let written_in = format_of(&file, &source)?;
    let file = up_to_date(file, written_in, &STEPS, &source)?;
    let raw =
        RawFile::deserialize(Deserializer::from(file)).map_err(|error| source.toml(&error, 0))?;
    Ok(Document::new(contents(raw, &source)?)?)
}

// ---------------------------------------------------------------------------
// The format's number, and bringing an older file up to date
// ---------------------------------------------------------------------------

/// The number of the format the file says it is written in: [`FORMAT`] or
/// an older one.
fn format_of(file: &Spanned<DeTable<'_>>, source: &Source<'_>) -> Result<u32, Fault> {
    let Some(kerf) = file.get_ref().get("kerf") else {
        return Err(Fault::NoFormat);
    };
    let DeValue::Integer(number) = kerf.get_ref() else {
        return Err(Fault::FormatNotANumber {
            line: source.line(kerf.span().start),
            found: kind_of(kerf.get_ref()).to_owned(),
        });
    };
    match u32::from_str_radix(number.as_str(), number.radix()) {
        Ok(format) if format <= FORMAT => Ok(format),
        Ok(format) => Err(Fault::Newer {
            found: format.to_string(),
        }),
        // A number below zero is no format at all. Any other number that
        // does not fit is larger than every format there will ever be.
        Err(_) if number.as_str().starts_with('-') => Err(Fault::NoSuchFormat {
            found: short(&number.to_string()),
        }),
        Err(_) => Err(Fault::Newer {
            found: short(&number.to_string()),
        }),
    }
}

/// One step that brings an older file up to date. It takes the tables of a
/// file in one format, as the TOML reader gives them, and returns the
/// tables of the same project in the next format. It is given the text as
/// well, so that a step which finds the old file not in order can name the
/// line.
type Step = for<'text> fn(DeTable<'text>, &Source<'_>) -> Result<DeTable<'text>, Fault>;

/// The steps, oldest first: the step at place 0 takes a file from format 1
/// to format 2, the one at place 1 from 2 to 3, and so on. They run before
/// the layout below reads anything, so the layout only ever knows the
/// newest format (`docs/adr/0010-the-project-file.md`).
///
/// Format 1 is the first, so there is no step yet. The list's length is
/// tied to [`FORMAT`]: raising the number without adding the step here does
/// not compile. A new step comes with a file of the old format kept under
/// `tests/files/` and a test that opens it.
///
/// A step that adds or moves a value should keep the places the reader
/// gave the values it leaves alone, so that a fault found later still names
/// the right line.
const STEPS: [Step; (FORMAT - 1) as usize] = [];

/// The file's tables in the newest format, given the format they were
/// written in. `steps` is [`STEPS`]. It is passed in so that the tests can
/// run made-up steps through this function before the first real one
/// exists.
fn up_to_date<'text>(
    file: Spanned<DeTable<'text>>,
    written_in: u32,
    steps: &[Step],
    source: &Source<'_>,
) -> Result<Spanned<DeTable<'text>>, Fault> {
    // Format n is brought to n + 1 by the step at place n - 1, and every
    // step after it follows. No step starts from a number below 1, and the
    // newest format, one past the last step, needs none.
    let still_to_run = written_in
        .checked_sub(1)
        .and_then(|place| usize::try_from(place).ok())
        .and_then(|place| steps.get(place..))
        .ok_or_else(|| Fault::NoSuchFormat {
            found: written_in.to_string(),
        })?;
    let span = file.span();
    let mut tables = file.into_inner();
    for step in still_to_run {
        tables = step(tables, source)?;
    }
    Ok(Spanned::new(span, tables))
}

// ---------------------------------------------------------------------------
// The layout of the file
// ---------------------------------------------------------------------------

/// A value as the file writes it, with its place in the text. What kind of
/// value belongs there is checked by the functions below, so that a wrong
/// one is reported in Kerf's words.
type Leaf = Spanned<Value>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    /// [`format_of`] has read this before the struct is filled. It is named
    /// here only so that `deny_unknown_fields` lets it through.
    #[serde(rename = "kerf")]
    _kerf: IgnoredAny,
    units: Option<Leaf>,
    default_species: Option<Leaf>,
    #[serde(default)]
    species: Vec<Spanned<RawSpecies>>,
    #[serde(default)]
    stock: Vec<Spanned<RawStock>>,
    #[serde(default)]
    layer: Vec<Spanned<RawLayer>>,
    #[serde(default)]
    part: Vec<Spanned<RawPart>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSpecies {
    key: Option<Leaf>,
    name: Option<Leaf>,
    kind: Option<Leaf>,
    colour: Option<Leaf>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStock {
    key: Option<Leaf>,
    name: Option<Leaf>,
    category: Option<Leaf>,
    /// A length, or a [`RawSide`] table.
    width: Option<Leaf>,
    thickness: Option<Leaf>,
    suggested_length: Option<Leaf>,
    lengths: Option<Leaf>,
    grain: Option<Leaf>,
    species: Option<Leaf>,
    source: Option<Leaf>,
}

/// A side of a stock's section that is written as a small table. There are
/// two kinds, told apart by the key only one of them has: `suggested` for a
/// side the stock leaves to the part, with `most` where the stock limits
/// it, and `least` for a side the stock comes at within a range, always
/// with `most`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSide {
    suggested: Option<Value>,
    least: Option<Value>,
    most: Option<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLayer {
    id: Option<Spanned<Number>>,
    name: Option<Leaf>,
    visibility: Option<Leaf>,
    locked: Option<Leaf>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPart {
    id: Option<Spanned<Number>>,
    name: Option<Leaf>,
    stock: Option<Leaf>,
    species: Option<Leaf>,
    layer: Option<Spanned<Number>>,
    length: Option<Leaf>,
    width: Option<Leaf>,
    thickness: Option<Leaf>,
    at: Option<Leaf>,
    facing: Option<Leaf>,
    turns: Option<Vec<Spanned<RawTurn>>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTurn {
    about: Option<Leaf>,
    degrees: Option<Leaf>,
}

/// The number of a part or a layer: a whole number, 0 or more.
///
/// It has a reader of its own because a part's number may be anything 64
/// bits hold, and the TOML reader's own value type stops at half of that.
/// A number past that half is not TOML by the letter of its standard, but
/// the reader here takes it, and so a document with such a number can still
/// be saved and opened again.
struct Number(u64);

impl<'de> Deserialize<'de> for Number {
    fn deserialize<D: de::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct WholeNumber;

        impl Visitor<'_> for WholeNumber {
            type Value = Number;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a whole number, 0 or more")
            }

            fn visit_u64<E: de::Error>(self, number: u64) -> Result<Number, E> {
                Ok(Number(number))
            }

            fn visit_i64<E: de::Error>(self, number: i64) -> Result<Number, E> {
                u64::try_from(number).map(Number).map_err(|_| {
                    E::custom(format_args!(
                        "{number} is below zero, and a number here is 0 or more"
                    ))
                })
            }
        }

        deserializer.deserialize_any(WholeNumber)
    }
}

// ---------------------------------------------------------------------------
// From the layout to the document's values
// ---------------------------------------------------------------------------

/// What a message says belongs where a name or a key is.
const TEXT: &str = "text in double quotes";

/// What a message says belongs where a word from a short list is.
const WORD: &str = "a word in double quotes";

/// What a message says belongs where a length is.
const LENGTH: &str = "a length in double quotes such as \"28 1/2 in\"";

/// What a message says belongs where one side of a stock's section is. The
/// sizes in it are round ones that show the spelling, and no stock's own.
const SIDE: &str = "a length in double quotes, or a table such as \
                    { suggested = \"24 in\", most = \"48 in\" } or \
                    { least = \"17 mm\", most = \"19 mm\" }";

/// The keys of one side of a stock's section.
struct SideKeys {
    side: &'static str,
    suggested: &'static str,
    least: &'static str,
    most: &'static str,
}

const WIDTH: SideKeys = SideKeys {
    side: "width",
    suggested: "width.suggested",
    least: "width.least",
    most: "width.most",
};

const THICKNESS: SideKeys = SideKeys {
    side: "thickness",
    suggested: "thickness.suggested",
    least: "thickness.least",
    most: "thickness.most",
};

fn contents(raw: RawFile, source: &Source<'_>) -> Result<Contents, Fault> {
    let top = Entry {
        source,
        list: None,
        starts: 0,
    };
    Ok(Contents {
        units: top.word("units", raw.units, units::read, units::WORDS)?,
        default_species: SpeciesId::new(top.text("default_species", raw.default_species, TEXT)?.0),
        species: raw
            .species
            .into_iter()
            .map(|raw| species(raw, source))
            .collect::<Result<_, _>>()?,
        stock: raw
            .stock
            .into_iter()
            .map(|raw| stock(raw, source))
            .collect::<Result<_, _>>()?,
        layers: raw
            .layer
            .into_iter()
            .map(|raw| layer(raw, source))
            .collect::<Result<_, _>>()?,
        parts: raw
            .part
            .into_iter()
            .map(|raw| part(raw, source))
            .collect::<Result<_, _>>()?,
        // Joints come into the file with format 2 (ADR 0012). Until this
        // reader and the writer hold them, a file has none.
        joints: Vec::new(),
    })
}

fn species(raw: Spanned<RawSpecies>, source: &Source<'_>) -> Result<Species, Fault> {
    let entry = Entry::of(source, "species", &raw);
    let raw = raw.into_inner();
    Ok(Species {
        id: SpeciesId::new(entry.text("key", raw.key, TEXT)?.0),
        name: entry.text("name", raw.name, TEXT)?.0,
        kind: entry.word("kind", raw.kind, species_kind::read, species_kind::WORDS)?,
        colour: entry.colour("colour", raw.colour)?,
    })
}

fn stock(raw: Spanned<RawStock>, source: &Source<'_>) -> Result<Stock, Fault> {
    let entry = Entry::of(source, "stock", &raw);
    let raw = raw.into_inner();
    Ok(Stock {
        id: StockId::new(entry.text("key", raw.key, TEXT)?.0),
        name: entry.text("name", raw.name, TEXT)?.0,
        category: entry.word("category", raw.category, category::read, category::WORDS)?,
        width: entry.side(&WIDTH, raw.width)?,
        thickness: entry.side(&THICKNESS, raw.thickness)?,
        suggested_length: entry.size("suggested_length", raw.suggested_length)?,
        lengths: entry.sizes("lengths", raw.lengths)?,
        grain: entry.word("grain", raw.grain, grain::read, grain::WORDS)?,
        species: entry
            .texts(
                "species",
                raw.species,
                "a list of species keys in double quotes",
            )?
            .0
            .into_iter()
            .map(SpeciesId::new)
            .collect(),
        source: entry.text("source", raw.source, TEXT)?.0,
    })
}

fn layer(raw: Spanned<RawLayer>, source: &Source<'_>) -> Result<Layer, Fault> {
    let entry = Entry::of(source, "layer", &raw);
    let raw = raw.into_inner();
    Ok(Layer {
        id: LayerId::new(entry.number("id", raw.id)?),
        name: entry.text("name", raw.name, TEXT)?.0,
        visibility: entry.word(
            "visibility",
            raw.visibility,
            visibility::read,
            visibility::WORDS,
        )?,
        locked: entry.flag("locked", raw.locked)?,
    })
}

fn part(raw: Spanned<RawPart>, source: &Source<'_>) -> Result<Part, Fault> {
    let entry = Entry::of(source, "part", &raw);
    let raw = raw.into_inner();
    // A side with no key takes the stock's size. `Document::new` refuses
    // that where the stock leaves the side free.
    let own = |key, leaf: Option<Leaf>| match leaf {
        None => Ok(Sizing::Stock),
        written => entry.size(key, written).map(Sizing::Own),
    };
    Ok(Part {
        id: PartId::new(entry.number("id", raw.id)?),
        name: entry.text("name", raw.name, TEXT)?.0,
        stock: StockId::new(entry.text("stock", raw.stock, TEXT)?.0),
        species: SpeciesId::new(entry.text("species", raw.species, TEXT)?.0),
        layer: LayerId::new(entry.number("layer", raw.layer)?),
        length: entry.size("length", raw.length)?,
        width: own("width", raw.width)?,
        thickness: own("thickness", raw.thickness)?,
        placement: Placement {
            origin: entry.origin(raw.at)?,
            // `Orientation::new` folds a quarter turn into the facing and
            // adds up turns about one axis, so a hand-written list that is
            // not in the one form the writer uses still reads.
            orientation: Orientation::new(entry.facing(raw.facing)?, entry.turns(raw.turns)?),
        },
    })
}

/// One table of the file, for reading its values and saying where a fault
/// is.
struct Entry<'a> {
    source: &'a Source<'a>,
    /// The list the table is in, or `None` for the top of the file.
    list: Option<&'static str>,
    /// Where in the text the table starts.
    starts: usize,
}

impl<'a> Entry<'a> {
    fn of<T>(source: &'a Source<'a>, list: &'static str, table: &Spanned<T>) -> Self {
        Self {
            source,
            list: Some(list),
            starts: table.span().start,
        }
    }

    fn place(&self, key: impl Into<Cow<'static, str>>, offset: usize) -> Place {
        Place {
            line: self.source.line(offset),
            list: self.list,
            key: key.into(),
        }
    }

    /// The value under `key`, which must be there, and its place.
    fn required<T>(
        &self,
        key: &'static str,
        value: Option<Spanned<T>>,
    ) -> Result<(T, Place), Fault> {
        match value {
            Some(value) => {
                let place = self.place(key, value.span().start);
                Ok((value.into_inner(), place))
            }
            None => Err(Fault::Missing {
                place: self.place(key, self.starts),
            }),
        }
    }

    fn text(
        &self,
        key: &'static str,
        leaf: Option<Leaf>,
        wanted: &'static str,
    ) -> Result<(String, Place), Fault> {
        match self.required(key, leaf)? {
            (Value::String(text), place) => Ok((text, place)),
            (other, place) => Err(Fault::WrongKind {
                place,
                found: described(&other),
                wanted,
            }),
        }
    }

    /// A list of texts, such as the lengths a stock is sold in.
    fn texts(
        &self,
        key: &'static str,
        leaf: Option<Leaf>,
        wanted: &'static str,
    ) -> Result<(Vec<String>, Place), Fault> {
        let (values, place) = match self.required(key, leaf)? {
            (Value::Array(values), place) => (values, place),
            (other, place) => {
                return Err(Fault::WrongKind {
                    place,
                    found: described(&other),
                    wanted,
                });
            }
        };
        let mut texts = Vec::with_capacity(values.len());
        for value in values {
            match value {
                Value::String(text) => texts.push(text),
                other => {
                    return Err(Fault::WrongKind {
                        place,
                        found: format!("a list that holds {}", described(&other)),
                        wanted,
                    });
                }
            }
        }
        Ok((texts, place))
    }

    fn word<T>(
        &self,
        key: &'static str,
        leaf: Option<Leaf>,
        read: fn(&str) -> Option<T>,
        allowed: &'static [&'static str],
    ) -> Result<T, Fault> {
        let (word, place) = self.text(key, leaf, WORD)?;
        read(&word).ok_or_else(|| Fault::NotOneOf {
            place,
            found: short(&word),
            allowed,
        })
    }

    fn flag(&self, key: &'static str, leaf: Option<Leaf>) -> Result<bool, Fault> {
        match self.required(key, leaf)? {
            (Value::Boolean(flag), _) => Ok(flag),
            (other, place) => Err(Fault::WrongKind {
                place,
                found: described(&other),
                wanted: "true or false",
            }),
        }
    }

    fn number(&self, key: &'static str, number: Option<Spanned<Number>>) -> Result<u64, Fault> {
        Ok(self.required(key, number)?.0.0)
    }

    fn colour(&self, key: &'static str, leaf: Option<Leaf>) -> Result<Colour, Fault> {
        let (text, place) =
            self.text(key, leaf, "a colour in double quotes such as \"#d9b98a\"")?;
        read_colour(&text).ok_or_else(|| Fault::BadColour {
            place,
            found: short(&text),
        })
    }

    /// A size: a length that is never below zero.
    fn size(&self, key: &'static str, leaf: Option<Leaf>) -> Result<Length, Fault> {
        let (text, place) = self.text(key, leaf, LENGTH)?;
        length(&text, Sign::Refused, place)
    }

    fn sizes(&self, key: &'static str, leaf: Option<Leaf>) -> Result<Vec<Length>, Fault> {
        let (texts, place) = self.texts(key, leaf, "a list of lengths in double quotes")?;
        texts
            .iter()
            .map(|text| length(text, Sign::Refused, place.clone()))
            .collect()
    }

    /// One side of a stock's section: a length where the stock settles the
    /// size, a small table with `least` and `most` where the stock comes
    /// within a range, and a small table with `suggested` where it leaves
    /// the size to the part.
    fn side(&self, keys: &SideKeys, leaf: Option<Leaf>) -> Result<Dimension, Fault> {
        let span = leaf.as_ref().map_or(0..0, Spanned::span);
        match self.required(keys.side, leaf)? {
            (Value::String(text), place) => {
                Ok(Dimension::Fixed(length(&text, Sign::Refused, place)?))
            }
            (table @ Value::Table(_), place) => {
                let side: RawSide = table
                    .try_into()
                    .map_err(|error| self.source.toml(&error, span.start))?;
                // The lengths sit on the table's line or just after it, so
                // the table's place serves for each of them.
                let within =
                    |value: Option<Value>| value.map(|value| Spanned::new(span.clone(), value));
                // The key that only one kind of table has says which kind
                // this is. A table with both, or with neither, is not a
                // side: it is not read as the kind it is nearest to.
                let not_a_side = |found: &str| Fault::WrongKind {
                    place,
                    found: found.to_owned(),
                    wanted: SIDE,
                };
                match (side.suggested, side.least) {
                    (Some(suggested), None) => Ok(Dimension::Free {
                        suggested: self.size(keys.suggested, within(Some(suggested)))?,
                        most: match within(side.most) {
                            None => None,
                            most => Some(self.size(keys.most, most)?),
                        },
                    }),
                    // A range has both of its ends: with no `most` it is
                    // refused for the key that is missing.
                    (None, Some(least)) => Ok(Dimension::Range {
                        least: self.size(keys.least, within(Some(least)))?,
                        most: self.size(keys.most, within(side.most))?,
                    }),
                    (Some(_), Some(_)) => {
                        Err(not_a_side("a table with both `suggested` and `least`"))
                    }
                    (None, None) => Err(not_a_side("a table with neither `suggested` nor `least`")),
                }
            }
            (other, place) => Err(Fault::WrongKind {
                place,
                found: described(&other),
                wanted: SIDE,
            }),
        }
    }

    /// Where a part's own origin is: three distances, each of which may be
    /// below zero.
    fn origin(&self, leaf: Option<Leaf>) -> Result<Point3, Fault> {
        let (texts, place) = self.texts("at", leaf, "a list of three lengths in double quotes")?;
        let [x, y, z] = <[String; 3]>::try_from(texts).map_err(|texts| Fault::WrongCount {
            place: place.clone(),
            things: "lengths",
            found: texts.len(),
            wanted: 3,
        })?;
        Ok(Point3::new(
            length(&x, Sign::Allowed, place.clone())?,
            length(&y, Sign::Allowed, place.clone())?,
            length(&z, Sign::Allowed, place)?,
        ))
    }

    /// The square part of how a part is turned: the world directions of its
    /// own X and Y.
    fn facing(&self, leaf: Option<Leaf>) -> Result<Square, Fault> {
        let (words, place) =
            self.texts("facing", leaf, "a list of two directions in double quotes")?;
        let [x, y] = <[String; 2]>::try_from(words).map_err(|words| Fault::WrongCount {
            place: place.clone(),
            things: "directions",
            found: words.len(),
            wanted: 2,
        })?;
        let direction = |word: &str| {
            read_direction(word).ok_or_else(|| Fault::NotOneOf {
                place: place.clone(),
                found: short(word),
                allowed: DIRECTIONS,
            })
        };
        Square::new(direction(&x)?, direction(&y)?).ok_or(Fault::BadFacing { place, x, y })
    }

    /// The free turns that follow a part's facing. A part that stands
    /// square has no `turns` key at all.
    fn turns(&self, turns: Option<Vec<Spanned<RawTurn>>>) -> Result<Vec<Turn>, Fault> {
        turns
            .unwrap_or_default()
            .into_iter()
            .map(|raw| {
                // A turn is a small table in the part's list, so a key it
                // lacks is reported at the turn, and named with the list.
                let turn = Entry {
                    source: self.source,
                    list: self.list,
                    starts: raw.span().start,
                };
                let raw = raw.into_inner();
                let axis = turn.word("turns.about", raw.about, axis::read, axis::WORDS)?;
                let (degrees, place) = turn.text(
                    "turns.degrees",
                    raw.degrees,
                    "an angle in double quotes such as \"22.5\"",
                )?;
                let angle = read_degrees(&degrees).ok_or_else(|| Fault::BadAngle {
                    place,
                    found: short(&degrees),
                })?;
                Ok(Turn { axis, angle })
            })
            .collect()
    }
}

/// Whether a length may be written with a `-` in front.
#[derive(Clone, Copy)]
enum Sign {
    /// A place in the world, which may be on either side of the origin.
    Allowed,
    /// A size, which is never below zero.
    Refused,
}

/// More characters than the longest length there is has. Longer text is
/// refused before it is read, so that a message does not carry a page of
/// digits.
const LONGEST_LENGTH: usize = 64;

/// A length in the exact form `kerf_core::Length` writes.
fn length(text: &str, sign: Sign, place: Place) -> Result<Length, Fault> {
    let read = if text.len() > LONGEST_LENGTH {
        Err(ParseLengthError::BadNumber(short(text)))
    } else {
        match sign {
            Sign::Allowed => Length::parse_signed(text),
            Sign::Refused => text.parse(),
        }
    };
    read.map_err(|error| Fault::BadLength { place, error })
}

// ---------------------------------------------------------------------------
// Words for what the file holds, and where
// ---------------------------------------------------------------------------

/// The text of the file, for turning a place in it into a line.
struct Source<'text>(&'text str);

impl Source<'_> {
    /// The line and the column of the byte at `offset`, both counted from 1.
    fn line_and_column(&self, offset: usize) -> (usize, usize) {
        let before = &self.0[..self.0.floor_char_boundary(offset)];
        let line = before.matches('\n').count() + 1;
        let column = before
            .rsplit('\n')
            .next()
            .map_or(0, |since_the_break| since_the_break.chars().count())
            + 1;
        (line, column)
    }

    fn line(&self, offset: usize) -> usize {
        self.line_and_column(offset).0
    }

    /// What the TOML reader refused, with the line it points at. `otherwise`
    /// is where the fault is if the reader does not say.
    fn toml(&self, error: &toml::de::Error, otherwise: usize) -> Fault {
        let offset = error.span().map_or(otherwise, |span| span.start);
        let (line, column) = self.line_and_column(offset);
        Fault::Toml {
            line,
            column,
            message: error.message().to_owned(),
        }
    }
}

/// The most characters of the file's own text that a message shows back.
const SHOWN: usize = 60;

/// `text`, cut short if it is long, for showing back in a message.
fn short(text: &str) -> String {
    match text.char_indices().nth(SHOWN) {
        Some((cut, _)) => format!("{}\u{2026}", &text[..cut]),
        None => text.to_owned(),
    }
}

/// A value of the wrong kind, in words, for a message.
fn described(value: &Value) -> String {
    match value {
        Value::String(text) => format!("the text {:?}", short(text)),
        Value::Integer(_) | Value::Float(_) => format!("the number {value}"),
        Value::Boolean(flag) => flag.to_string(),
        Value::Datetime(when) => format!("the date or time {when}"),
        Value::Array(_) => "a list".to_owned(),
        Value::Table(_) => "a table".to_owned(),
    }
}

/// The kind of a value as the TOML reader first gives it, in words.
fn kind_of(value: &DeValue<'_>) -> &'static str {
    match value {
        DeValue::String(_) => "text",
        DeValue::Integer(_) => "a whole number",
        DeValue::Float(_) => "a number with a decimal point",
        DeValue::Boolean(_) => "true or false",
        DeValue::Datetime(_) => "a date or a time",
        DeValue::Array(_) => "a list",
        DeValue::Table(_) => "a table",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The tests of what a file must hold, and of every message, are in
    // `tests/project_file/`. Here are the pieces those cannot reach: the
    // steps that bring an old file up to date, of which there is no real
    // one yet, and the counting of lines.

    fn rename(tables: &mut DeTable<'_>, from: &str, to: &'static str) {
        if let Some(value) = tables.remove(from) {
            tables.insert(Spanned::new(0..0, Cow::Borrowed(to)), value);
        }
    }

    /// A made-up step, as a format 2 might bring: the key `old` becomes
    /// `mid`.
    fn old_to_mid<'text>(
        mut tables: DeTable<'text>,
        _: &Source<'_>,
    ) -> Result<DeTable<'text>, Fault> {
        rename(&mut tables, "old", "mid");
        Ok(tables)
    }

    /// A second made-up step, as a format 3 might bring: `mid` becomes
    /// `new`.
    fn mid_to_new<'text>(
        mut tables: DeTable<'text>,
        _: &Source<'_>,
    ) -> Result<DeTable<'text>, Fault> {
        rename(&mut tables, "mid", "new");
        Ok(tables)
    }

    /// A made-up step that finds the old file not in order.
    fn refuses<'text>(_: DeTable<'text>, _: &Source<'_>) -> Result<DeTable<'text>, Fault> {
        Err(Fault::NoFormat)
    }

    /// Which of the keys `old`, `mid` and `new` the text holds once `steps`
    /// have brought it up to date from the format `written_in`.
    fn keys_after(text: &str, written_in: u32, steps: &[Step]) -> Result<Vec<&'static str>, Fault> {
        let file = up_to_date(
            DeTable::parse(text).unwrap(),
            written_in,
            steps,
            &Source(text),
        )?;
        Ok(["old", "mid", "new"]
            .into_iter()
            .filter(|key| file.get_ref().contains_key(*key))
            .collect())
    }

    /// With two steps the newest format is 3. A file of format 1 runs both
    /// steps, a file of format 2 only the second, and a file of format 3
    /// none.
    #[test]
    fn an_older_file_runs_every_step_from_its_own_format_on() {
        let steps: [Step; 2] = [old_to_mid, mid_to_new];
        assert_eq!(
            keys_after("kerf = 1\nold = 5\n", 1, &steps),
            Ok(vec!["new"])
        );
        assert_eq!(
            keys_after("kerf = 2\nmid = 5\n", 2, &steps),
            Ok(vec!["new"])
        );
        assert_eq!(
            keys_after("kerf = 3\nnew = 5\n", 3, &steps),
            Ok(vec!["new"])
        );
        // A step that is not the file's to run is not run: `old` in a file
        // of format 2 stays, for the layout to refuse as a key it does not
        // know.
        assert_eq!(
            keys_after("kerf = 2\nold = 5\n", 2, &steps),
            Ok(vec!["old"])
        );
        assert_eq!(
            keys_after("kerf = 3\nmid = 5\n", 3, &steps),
            Ok(vec!["mid"])
        );
    }

    #[test]
    fn a_step_moves_a_value_and_keeps_it() {
        let steps: [Step; 2] = [old_to_mid, mid_to_new];
        let text = "kerf = 1\nold = 5\n";
        let file = up_to_date(DeTable::parse(text).unwrap(), 1, &steps, &Source(text)).unwrap();
        let Some(DeValue::Integer(moved)) = file.get_ref().get("new").map(Spanned::get_ref) else {
            panic!("`new` is not a whole number");
        };
        assert_eq!(moved.as_str(), "5");
    }

    #[test]
    fn a_number_that_no_step_starts_from_is_no_format() {
        let steps: [Step; 2] = [old_to_mid, mid_to_new];
        assert_eq!(
            keys_after("kerf = 0\nold = 5\n", 0, &steps),
            Err(Fault::NoSuchFormat {
                found: "0".to_owned()
            })
        );
        // With no steps, as now, format 1 is the newest and needs none.
        assert_eq!(keys_after("kerf = 1\nold = 5\n", 1, &[]), Ok(vec!["old"]));
        assert_eq!(
            keys_after("kerf = 0\n", 0, &[]),
            Err(Fault::NoSuchFormat {
                found: "0".to_owned()
            })
        );
    }

    /// A step may find that the old file is not in order. Its fault is what
    /// the user is told, and no later step runs.
    #[test]
    fn a_fault_that_a_step_finds_stops_the_reading() {
        let steps: [Step; 2] = [refuses, mid_to_new];
        assert_eq!(
            keys_after("kerf = 1\nold = 5\n", 1, &steps),
            Err(Fault::NoFormat)
        );
        // A file of format 2 does not run the step that refuses.
        assert_eq!(
            keys_after("kerf = 2\nmid = 5\n", 2, &steps),
            Ok(vec!["new"])
        );
    }

    /// "ab", a line break, "cd", a line break: byte 0 is line 1 column 1,
    /// byte 3 (the `c`) is line 2 column 1, and the end is line 3 column 1.
    #[test]
    fn a_place_in_the_text_is_counted_in_lines_and_characters() {
        let source = Source("ab\ncd\n");
        assert_eq!(source.line_and_column(0), (1, 1));
        assert_eq!(source.line_and_column(1), (1, 2));
        assert_eq!(source.line_and_column(2), (1, 3));
        assert_eq!(source.line_and_column(3), (2, 1));
        assert_eq!(source.line_and_column(4), (2, 2));
        assert_eq!(source.line_and_column(6), (3, 1));
        // A place past the end counts as the end.
        assert_eq!(source.line_and_column(600), (3, 1));

        // A column is counted in characters: `é` is two bytes and one
        // character, so the `=` at byte 3 is the third character. A place
        // inside the `é` counts as its start.
        let accented = Source("\u{e9} = 1");
        assert_eq!(accented.line_and_column(3), (1, 3));
        assert_eq!(accented.line_and_column(1), (1, 1));

        // The line break of another system is one line break.
        assert_eq!(Source("a\r\nb").line_and_column(3), (2, 1));
    }

    /// 60 characters are shown back as they are. Of 61, the first 60 are,
    /// with a mark that there was more. Characters are counted, not bytes.
    #[test]
    fn long_text_is_cut_short_for_a_message() {
        assert_eq!(short(""), "");
        assert_eq!(short(&"a".repeat(60)), "a".repeat(60));
        assert_eq!(
            short(&"a".repeat(61)),
            format!("{}\u{2026}", "a".repeat(60))
        );
        assert_eq!(short(&"\u{e9}".repeat(60)), "\u{e9}".repeat(60));
        assert_eq!(
            short(&"\u{e9}".repeat(100)),
            format!("{}\u{2026}", "\u{e9}".repeat(60))
        );
    }
}
