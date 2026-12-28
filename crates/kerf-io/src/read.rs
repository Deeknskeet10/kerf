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
//!    that would do so. Where it is a joint that breaks the rule, the
//!    message also names the joint's line, and the setting's where the
//!    fault is in one ([`joint_at_fault`]).
//!
//! One table takes any key: what a joint sets (`[joint.set]`). Its keys are
//! chosen by the kind of joint, and this crate knows no kind. A joint of a
//! kind this Kerf has never heard of is read, kept and written back as it
//! was (`docs/adr/0012-joints-in-the-document.md`).

use std::borrow::Cow;
use std::fmt;

use kerf_core::{
    Arrangement, Colour, Contents, Dimension, Document, Face, GroupId, Joint, JointId, Layer,
    LayerId, Length, Meeting, Member, ModelError, Orientation, ParseLengthError, Part, PartId,
    Placement, Point3, Saw, Setting, Sizing, Species, SpeciesId, Square, Stock, StockId, Turn,
};
use serde::Deserialize;
use serde::de::{self, IgnoredAny, MapAccess, Visitor};
use toml::de::{DeTable, DeValue, Deserializer};
use toml::{Spanned, Table, Value};

use crate::spelling::{
    DIRECTIONS, ENDS, FACES, MEETINGS, axis, category, grain, key as written_key, read_colour,
    read_degrees, read_direction, species_kind, units, visibility,
};
use crate::{FORMAT, Fault, JointRule, Place, ProjectError};

/// The document that the text of a project file holds.
///
/// # Errors
///
/// [`ProjectError::Unreadable`], with the first fault in the text. No part
/// of a text with a fault in it is opened.
pub fn from_text(text: &str) -> Result<Document, ProjectError> {
    document(text).map_err(|fault| ProjectError::Unreadable {
        file: None,
        fault: Box::new(fault),
    })
}

fn document(text: &str) -> Result<Document, Fault> {
    if text.trim().is_empty() {
        return Err(Fault::Empty);
    }
    let source = Source(text);
    let file = DeTable::parse(text).map_err(|error| source.toml(&error, 0))?;
    let written_in = format_of(&file, &source)?;
    let file = up_to_date(file, written_in, &STEPS, &source)?;
    lists_and_numbers(file.get_ref(), &source)?;
    let raw =
        RawFile::deserialize(Deserializer::from(file)).map_err(|error| source.toml(&error, 0))?;
    let (contents, places) = contents(raw, &source)?;
    // The contents are kept for the case where the document refuses them,
    // so that a value at fault can be found and named with its line.
    Document::new(contents.clone()).map_err(|rule| match rule {
        // The rule is about the kerf alone, and the kerf has one place.
        ModelError::BadKerf(_) => Fault::Rule {
            place: places.saw_kerf,
            rule,
        },
        rule => rough_at_fault(&contents, &places.rough, &rule)
            .or_else(|| joint_at_fault(&contents, &places.joints))
            .unwrap_or(Fault::Model(rule)),
    })
}

/// Where the values are in the text that a rule of the document can refuse
/// and a message names by their place.
struct Places {
    /// Where each joint is, in the file's order.
    joints: Vec<JointAt>,
    /// The saw's kerf.
    saw_kerf: Place,
    /// Each stock that has a rough thickness, with the place of it.
    rough: Vec<(StockId, Place)>,
}

/// The stock whose rough thickness breaks `rule`, with its place, or `None`
/// if none does.
///
/// The rules of a rough thickness are that it is a size and that it is no
/// less than the stock's thickness. The first names no stock, so the
/// stock is found by asking the document, as a joint is: the contents with
/// one stock's rough thickness taken away are refused otherwise, or not at
/// all, only where that rough thickness is the one at fault.
fn rough_at_fault(
    contents: &Contents,
    places: &[(StockId, Place)],
    rule: &ModelError,
) -> Option<Fault> {
    let (stock, place) = places.iter().find(|(stock, _)| {
        let mut without = contents.clone();
        without
            .stock
            .iter_mut()
            .filter(|each| each.id == *stock)
            .for_each(|each| each.rough_thickness = None);
        Document::new(without).err().as_ref() != Some(rule)
    })?;
    Some(match rule {
        // This rule names its stock.
        ModelError::BadStock { .. } => Fault::Rule {
            place: place.clone(),
            rule: rule.clone(),
        },
        rule => Fault::StockRule {
            place: place.clone(),
            stock: stock.clone(),
            rule: rule.clone(),
        },
    })
}

/// Where a joint is in the text: the line of its `[[joint]]`, and the
/// place of each of its settings, at the line of the setting's key.
struct JointAt {
    line: usize,
    settings: Vec<Place>,
}

/// The first joint of the file that breaks a rule of the document, with the
/// rule and the joint's place, or `None` if the contents break a rule with
/// no joint in them at all.
///
/// The document says what rule is broken and names a joint by its number
/// at most: an empty key does not say whose it is, and a number taken twice
/// does not say which of the two is the later. So the joint is found by
/// asking the document itself, rather than by reading its words: the
/// contents with only the first so many joints, and a joint with only its
/// first so many settings. The document checks its joints in their order,
/// each against the ones before it, and a joint's settings in theirs, so a
/// first part that breaks a rule breaks it with anything after it as well.
/// That lets the first joint at fault be found by halving.
fn joint_at_fault(contents: &Contents, places: &[JointAt]) -> Option<Fault> {
    let refused = |joints: &[Joint]| {
        Document::new(Contents {
            joints: joints.to_vec(),
            ..contents.clone()
        })
        .err()
    };
    let joints = &contents.joints;
    if refused(&[]).is_some() {
        return None;
    }
    // The fewest first joints that are refused: `fine` of them are not, and
    // `faulty` of them are.
    let (mut fine, mut faulty) = (0, joints.len());
    refused(joints)?;
    while faulty - fine > 1 {
        let half = fine + (faulty - fine) / 2;
        if refused(&joints[..half]).is_some() {
            faulty = half;
        } else {
            fine = half;
        }
    }
    let at = faulty - 1;
    let joint = &joints[at];
    let place = places.get(at)?;
    // The joint with only its first `count` settings, after the joints
    // before it.
    let refused_with = |count: usize| {
        let mut first = joints[..at].to_vec();
        let mut cut = joint.clone();
        cut.settings.truncate(count);
        first.push(cut);
        refused(&first)
    };
    let (setting, rule) = match refused_with(0) {
        Some(rule) => (None, rule),
        None => {
            let (mut fine, mut faulty) = (0, joint.settings.len());
            let rule = refused_with(faulty)?;
            while faulty - fine > 1 {
                let half = fine + (faulty - fine) / 2;
                if refused_with(half).is_some() {
                    faulty = half;
                } else {
                    fine = half;
                }
            }
            let rule = refused_with(faulty).unwrap_or(rule);
            (place.settings.get(faulty - 1).cloned(), rule)
        }
    };
    Some(Fault::JointRule(Box::new(JointRule {
        line: place.line,
        joint: joint.id,
        setting,
        rule,
    })))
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
/// The list's length is tied to [`FORMAT`]: raising the number without
/// adding the step here does not compile. A new step comes with a file of
/// the old format kept under `tests/files/` and a test that opens it.
///
/// A step that adds or moves a value should keep the places the reader
/// gave the values it leaves alone, so that a fault found later still names
/// the right line.
const STEPS: [Step; (FORMAT - 1) as usize] = [
    joints_came_with_format_2,
    saw_came_with_format_3,
    groups_came_with_format_4,
];

/// The step from format 1 to format 2.
///
/// Format 2 added joints, one `[[joint]]` table each, and changed nothing
/// that format 1 holds (`docs/adr/0012-joints-in-the-document.md`). So a
/// file of format 1 is already a file of format 2 that has no joints, and
/// what this step changes is the number alone: the tables go on as they
/// came, and the layout below reads them as format 2. The `kerf` line is
/// not written over, because [`format_of`] has read it and nothing reads it
/// again.
///
/// What the step does do is hold a file of format 1 to format 1. No Kerf
/// wrote a file of that format with a joint in it, so such a file was put
/// together by hand or by a merge, and its first line does not say
/// truthfully how the rest is to be read. It is refused with a message that
/// says joints came with format 2, and is not opened as if it had said
/// `kerf = 2`.
fn joints_came_with_format_2<'text>(
    tables: DeTable<'text>,
    source: &Source<'_>,
) -> Result<DeTable<'text>, Fault> {
    match tables.get_key_value("joint") {
        Some((key, _)) => Err(Fault::JointInFormat1 {
            line: source.line(key.span().start),
        }),
        None => Ok(tables),
    }
}

/// The keys that came with format 3: the saw at the top of the file, and
/// the rough thickness of a `[[stock]]`.
const SAW_KERF: &str = "saw_kerf";
const ALLOW_SAW_KERF: &str = "allow_saw_kerf";
const ROUGH_THICKNESS: &str = "rough_thickness";

/// The step from format 2 to format 3.
///
/// Format 3 added the saw, two lines in the settings that a file of format
/// 3 always holds, and the rough thickness of a stock, which a stock holds
/// only where it has one (`docs/adr/0010-the-project-file.md`, 2026-12-27).
/// A file of format 2 has no saw, so this step gives it the saw a new
/// project starts with, [`Saw::default`], written as format 3 writes it.
/// Its stock is the project's own copy and stays as it was, with no rough
/// thickness.
///
/// As with the step before it, a file of format 2 is held to format 2: one
/// that holds a key of format 3 was put together by hand or by a merge, and
/// is refused for that key rather than read as if it had said `kerf = 3`.
/// The values the step adds have no place in the text. They are always in
/// order, so no message ever names their line.
fn saw_came_with_format_3<'text>(
    mut tables: DeTable<'text>,
    source: &Source<'_>,
) -> Result<DeTable<'text>, Fault> {
    let came_later =
        |list: Option<&'static str>, key: &'static str, offset: usize| Fault::CameLater {
            place: Place {
                line: source.line(offset),
                list,
                key: key.into(),
            },
            format: 3,
        };
    // The first of the keys in the text, so that the user is told about
    // the one nearest the top.
    let mut first: Option<(Option<&'static str>, &'static str, usize)> = None;
    let mut found = |list, key, offset: usize| {
        if first.is_none_or(|(_, _, known)| offset < known) {
            first = Some((list, key, offset));
        }
    };
    for key in [SAW_KERF, ALLOW_SAW_KERF] {
        if let Some((written, _)) = tables.get_key_value(key) {
            found(None, key, written.span().start);
        }
    }
    if let Some(DeValue::Array(stock)) = tables.get("stock").map(Spanned::get_ref) {
        for table in stock.iter() {
            if let DeValue::Table(table) = table.get_ref()
                && let Some((written, _)) = table.get_key_value(ROUGH_THICKNESS)
            {
                found(Some("stock"), ROUGH_THICKNESS, written.span().start);
            }
        }
    }
    if let Some((list, key, offset)) = first {
        return Err(came_later(list, key, offset));
    }

    let saw = Saw::default();
    let nowhere = || 0..0;
    tables.insert(
        Spanned::new(nowhere(), Cow::Borrowed(SAW_KERF)),
        Spanned::new(nowhere(), DeValue::String(Cow::Owned(saw.kerf.to_string()))),
    );
    tables.insert(
        Spanned::new(nowhere(), Cow::Borrowed(ALLOW_SAW_KERF)),
        Spanned::new(nowhere(), DeValue::Boolean(saw.allow_kerf)),
    );
    Ok(tables)
}

/// The key that came with format 4: the group a `[[part]]` is in.
const GROUP: &str = "group";

/// The step from format 3 to format 4.
///
/// Format 4 added a part's group, a number a `[[part]]` holds only where
/// the part is in one (`docs/adr/0018-groups-and-what-the-view-leaves-out.md`).
/// A file of format 3 has no group, so it is already a file of format 4 in
/// which no part is in a group, and what this step changes is the number
/// alone, as the step from format 1 did.
///
/// As with the steps before it, a file of an older format is held to its
/// format: one that holds a `group` was put together by hand or by a
/// merge, and is refused for the first one in the text rather than read
/// as if it had said `kerf = 4`. This step runs on a file of format 1 or 2
/// as well, after the steps before it, so it holds those to their format
/// in the same way.
fn groups_came_with_format_4<'text>(
    tables: DeTable<'text>,
    source: &Source<'_>,
) -> Result<DeTable<'text>, Fault> {
    if let Some(DeValue::Array(parts)) = tables.get("part").map(Spanned::get_ref) {
        // The parts are in the order of the text, so the first found is
        // the one nearest the top.
        let first = parts.iter().find_map(|table| match table.get_ref() {
            DeValue::Table(table) => table.get_key_value(GROUP).map(|(key, _)| key.span().start),
            _ => None,
        });
        if let Some(offset) = first {
            return Err(Fault::CameLater {
                place: Place {
                    line: source.line(offset),
                    list: Some("part"),
                    key: GROUP.into(),
                },
                format: 4,
            });
        }
    }
    Ok(tables)
}

/// The file's tables in the newest format, given the format they were
/// written in. `steps` is [`STEPS`]. It is passed in so that the tests can
/// run made-up steps through this function: steps that move a value, which
/// the one real step so far does not do.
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
// What the layout below would refuse in the TOML reader's words
// ---------------------------------------------------------------------------

/// The keys of the file's lists of tables, one `[[part]]` each.
const LISTS: [&str; 5] = ["species", "stock", "layer", "part", "joint"];

/// The keys whose values are the numbers of parts, layers and joints, in
/// each list: whole numbers from 0 to what 64 bits hold.
const NUMBERS: [(&str, &[&str]); 3] = [
    ("layer", &["id"]),
    ("part", &["id", "layer"]),
    ("joint", &["id", "parts"]),
];

/// Refuses, in Kerf's words, two faults that the layout below would refuse
/// in the TOML reader's: a list of tables written as something else ("invalid
/// type: map, expected a sequence"), and a whole number too long for the
/// kind of number that belongs where it is ("u64 value was too large",
/// "integer number overflowed", "… as i128, expected any valid TOML value").
///
/// The TOML reader keeps a whole number as its text until it is asked for
/// it, so a number of any length can be looked at here. A number that 64
/// bits hold with a sign is left for the layout to read, and so is any
/// value that is not a whole number at all: what is wrong with those is
/// said where they are read, as before. Only the places that take a whole
/// number are looked at: the numbers of parts, layers and joints, a part's
/// group, a joint's `rules`, and what a joint sets.
fn lists_and_numbers(file: &DeTable<'_>, source: &Source<'_>) -> Result<(), Fault> {
    for (key, value) in file {
        let Some(&list) = LISTS.iter().find(|list| **list == key.get_ref().as_ref()) else {
            continue;
        };
        let DeValue::Array(tables) = value.get_ref() else {
            return Err(Fault::NotAList {
                line: source.line(key.span().start),
                list,
                found: match value.get_ref() {
                    DeValue::Table(_) => "a single table",
                    other => kind_of(other),
                },
            });
        };
        let numbers = NUMBERS
            .iter()
            .find(|(of, _)| *of == list)
            .map_or(&[][..], |(_, keys)| *keys);
        for table in tables.iter() {
            let DeValue::Table(table) = table.get_ref() else {
                continue;
            };
            numbers_in(table, list, numbers, source)?;
        }
    }
    Ok(())
}

/// The whole numbers of one table of a list, as [`lists_and_numbers`]
/// says.
fn numbers_in(
    table: &DeTable<'_>,
    list: &'static str,
    numbers: &[&'static str],
    source: &Source<'_>,
) -> Result<(), Fault> {
    let place = |key: Cow<'static, str>, offset: usize| Place {
        line: source.line(offset),
        list: Some(list),
        key,
    };
    for (key, value) in table {
        let name = key.get_ref().as_ref();
        let offset = value.span().start;
        if let Some(&number) = numbers.iter().find(|number| **number == name) {
            // A number, or a list of them such as a joint's `parts`.
            let mut each = vec![value];
            if let DeValue::Array(values) = value.get_ref() {
                each = values.iter().collect();
            }
            for value in each {
                if let Some(found) = past(value.get_ref(), u64::try_from) {
                    return Err(Fault::BadNumber {
                        place: place(number.into(), offset),
                        found,
                    });
                }
            }
        } else if list == "part" && name == GROUP {
            // A group's number is read by [`RawGroup`], which takes what 64
            // bits hold and no more.
            if let Some(found) = past(value.get_ref(), u64::try_from) {
                return Err(Fault::BadNumber {
                    place: place(GROUP.into(), offset),
                    found,
                });
            }
        } else if list == "joint" && name == "rules" {
            if let Some(found) = past(value.get_ref(), i64::try_from) {
                return Err(Fault::BadRules {
                    place: place("rules".into(), offset),
                    found,
                });
            }
        } else if list == "joint" && name == "set" {
            let DeValue::Table(settings) = value.get_ref() else {
                continue;
            };
            for (key, value) in settings {
                let setting = format!("set.{}", written_key(&short(key.get_ref())));
                let offset = value.span().start;
                if let Some(found) = past(value.get_ref(), i64::try_from) {
                    return Err(Fault::BadCount {
                        place: place(setting.into(), offset),
                        found,
                    });
                }
                // The rise and the run of a slope.
                if let DeValue::Table(slope) = value.get_ref() {
                    for (inner, value) in slope {
                        let inner = inner.get_ref().as_ref();
                        if !matches!(inner, "rise" | "run") {
                            continue;
                        }
                        if let Some(found) = past(value.get_ref(), i64::try_from) {
                            return Err(Fault::BadCount {
                                place: place(format!("{setting}.{inner}").into(), offset),
                                found,
                            });
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

/// The text of `value` if it is a whole number that neither 64 bits with a
/// sign nor `fits` hold, and `None` for any other value. A number that 64
/// bits hold with a sign is the layout's to read, below zero or not.
fn past<T>(
    value: &DeValue<'_>,
    fits: fn(i128) -> Result<T, std::num::TryFromIntError>,
) -> Option<String> {
    let DeValue::Integer(number) = value else {
        return None;
    };
    let read = i128::from_str_radix(number.as_str(), number.radix()).ok();
    let held = read.is_some_and(|read| i64::try_from(read).is_ok() || fits(read).is_ok());
    (!held).then(|| short(&number.to_string()))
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
    saw_kerf: Option<Leaf>,
    allow_saw_kerf: Option<Leaf>,
    #[serde(default)]
    species: Vec<Spanned<RawSpecies>>,
    #[serde(default)]
    stock: Vec<Spanned<RawStock>>,
    #[serde(default)]
    layer: Vec<Spanned<RawLayer>>,
    #[serde(default)]
    part: Vec<Spanned<RawPart>>,
    #[serde(default)]
    joint: Vec<Spanned<RawJoint>>,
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
    rough_thickness: Option<Leaf>,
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
    group: Option<Spanned<RawGroup>>,
    length: Option<Leaf>,
    width: Option<Leaf>,
    thickness: Option<Leaf>,
    at: Option<Leaf>,
    facing: Option<Leaf>,
    turns: Option<Vec<Spanned<RawTurn>>>,
}

/// What a file holds where the number of a part's group belongs, of any
/// kind, so that a value that is not a group's number is refused in Kerf's
/// words and not the TOML reader's ([`Entry::group`]).
///
/// It has a reader of its own for the reason [`Number`] has: a group's
/// number may be anything 64 bits hold, and the TOML reader's own value
/// type stops at half of that. A number past what 64 bits hold is refused
/// before this is read ([`lists_and_numbers`]).
enum RawGroup {
    /// A whole number, 0 or more.
    Number(u64),
    /// A whole number below zero.
    Below(i64),
    /// Any other value, in words, as [`described`] says it.
    Other(String),
}

/// The key under which the TOML reader hands a date or a time over as a
/// table of one key, with the date's text as its value.
const DATETIME_KEY: &str = "$__toml_private_datetime";

impl<'de> Deserialize<'de> for RawGroup {
    fn deserialize<D: de::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct AnyValue;

        impl<'de> Visitor<'de> for AnyValue {
            type Value = RawGroup;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("any value")
            }

            fn visit_u64<E: de::Error>(self, number: u64) -> Result<RawGroup, E> {
                Ok(RawGroup::Number(number))
            }

            fn visit_i64<E: de::Error>(self, number: i64) -> Result<RawGroup, E> {
                Ok(u64::try_from(number).map_or(RawGroup::Below(number), RawGroup::Number))
            }

            // The signature stays on one line, so that its note for the
            // workspace's rule on floats stays on the line that names one.
            #[rustfmt::skip]
            fn visit_f64<E: de::Error>(self, number: f64) -> Result<RawGroup, E> { // not a length: a number written where a group belongs, shown back in a message
                Ok(RawGroup::Other(format!("the number {number:?}")))
            }

            fn visit_bool<E: de::Error>(self, flag: bool) -> Result<RawGroup, E> {
                Ok(RawGroup::Other(flag.to_string()))
            }

            fn visit_str<E: de::Error>(self, text: &str) -> Result<RawGroup, E> {
                Ok(RawGroup::Other(format!("the text {:?}", short(text))))
            }

            fn visit_seq<A: de::SeqAccess<'de>>(self, mut list: A) -> Result<RawGroup, A::Error> {
                while list.next_element::<IgnoredAny>()?.is_some() {}
                Ok(RawGroup::Other("a list".to_owned()))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut table: A) -> Result<RawGroup, A::Error> {
                let mut said = "a table".to_owned();
                if let Some(key) = table.next_key::<String>()? {
                    if key == DATETIME_KEY {
                        let when = table.next_value::<String>()?;
                        said = format!("the date or time {when}");
                    } else {
                        table.next_value::<IgnoredAny>()?;
                    }
                }
                while table.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(RawGroup::Other(said))
            }
        }

        deserializer.deserialize_any(AnyValue)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTurn {
    about: Option<Leaf>,
    degrees: Option<Leaf>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawJoint {
    id: Option<Spanned<Number>>,
    kind: Option<Leaf>,
    /// A whole number from 1, read by [`Entry::rules`] so that 0 and a
    /// number below it are refused with the range.
    rules: Option<Leaf>,
    meeting: Option<Leaf>,
    /// The numbers of the two parts. How many there are is counted by
    /// [`joint`], so that a list of one or of three is refused in Kerf's
    /// words.
    parts: Option<Spanned<Vec<Number>>>,
    faces: Option<Leaf>,
    end: Option<Leaf>,
    set: Option<RawSettings>,
}

/// What a joint sets: the keys and the values of its `set` table, in the
/// order the file has them.
///
/// The keys are not Kerf's to name. A kind of joint chooses them, and a
/// file may hold a joint of a kind this Kerf does not know, so any key is
/// taken here and none is refused as unknown.
struct RawSettings(Vec<(Spanned<String>, Leaf)>);

impl<'de> Deserialize<'de> for RawSettings {
    fn deserialize<D: de::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Settings;

        impl<'de> Visitor<'de> for Settings {
            type Value = RawSettings;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a table of settings")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut table: A) -> Result<RawSettings, A::Error> {
                let mut settings = Vec::new();
                while let Some(setting) = table.next_entry::<Spanned<String>, Leaf>()? {
                    settings.push(setting);
                }
                // The TOML reader hands a table's keys over in the order of
                // the alphabet. A document keeps a joint's settings in the
                // order they were made, and the file is written in that
                // order, so they are put back in the order of their places
                // in the text.
                settings.sort_by_key(|(key, _)| key.span().start);
                Ok(RawSettings(settings))
            }
        }

        deserializer.deserialize_map(Settings)
    }
}

/// The number of a part, a layer or a joint: a whole number, 0 or more.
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

/// What a message says belongs where the number of a joint's rules is.
const RULES: &str = "a whole number from 1 to 4294967295";

/// What a message says belongs where the number of a part's group is. The
/// largest is `u64::MAX`, which a test holds this text to.
const GROUP_NUMBER: &str = "a whole number from 0 to 18446744073709551615";

/// What a message says belongs where a length is.
const LENGTH: &str = "a length in double quotes such as \"28 1/2 in\"";

/// What a message says belongs where one side of a stock's section is. The
/// sizes in it are round ones that show the spelling, and no stock's own.
const SIDE: &str = "a length in double quotes, or a table such as \
                    { suggested = \"24 in\", most = \"48 in\" } or \
                    { least = \"17 mm\", most = \"19 mm\" }";

/// What a message says belongs where a joint sets a value: the five forms,
/// one for each kind of value. The values in it show the spelling and are
/// no joint's own.
const SETTING: &str = "a length in double quotes such as \"2 1/2 in\", a whole number, true or \
                       false, a choice such as { choice = \"upper\" } or a slope such as { rise \
                       = 1, run = 6 }";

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

/// The contents of the file, and where each of its joints is.
fn contents(raw: RawFile, source: &Source<'_>) -> Result<(Contents, Places), Fault> {
    let top = Entry {
        source,
        list: None,
        starts: 0,
    };
    // The values are read in the order the file writes them, so that the
    // first fault in the text is the one the user is told.
    let units = top.word("units", raw.units, units::read, units::WORDS)?;
    let default_species = SpeciesId::new(top.text("default_species", raw.default_species, TEXT)?.0);
    // A kerf is read sign and all. Whether it is one a saw can have is the
    // document's rule, and the document says so in its words.
    let (kerf, saw_kerf) = top.text(SAW_KERF, raw.saw_kerf, LENGTH)?;
    let saw = Saw {
        kerf: length(&kerf, Sign::Allowed, saw_kerf.clone())?,
        allow_kerf: top.flag(ALLOW_SAW_KERF, raw.allow_saw_kerf)?,
    };
    let species = raw
        .species
        .into_iter()
        .map(|raw| species(raw, source))
        .collect::<Result<_, _>>()?;
    let mut stocks = Vec::with_capacity(raw.stock.len());
    let mut rough = Vec::new();
    for raw in raw.stock {
        let (stock, place) = stock(raw, source)?;
        if let Some(place) = place {
            rough.push((stock.id.clone(), place));
        }
        stocks.push(stock);
    }
    let mut contents = Contents {
        units,
        default_species,
        species,
        stock: stocks,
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
        joints: Vec::new(),
        saw,
    };
    // The joints are read last, as they come last in the file, so that the
    // first fault in the text is the one the user is told.
    let mut joints = Vec::with_capacity(raw.joint.len());
    for raw in raw.joint {
        let (joint, place) = joint(raw, source)?;
        contents.joints.push(joint);
        joints.push(place);
    }
    Ok((
        contents,
        Places {
            joints,
            saw_kerf,
            rough,
        },
    ))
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

/// A stock, and the place of its rough thickness where it has one.
fn stock(raw: Spanned<RawStock>, source: &Source<'_>) -> Result<(Stock, Option<Place>), Fault> {
    let entry = Entry::of(source, "stock", &raw);
    let raw = raw.into_inner();
    let rough_place = raw
        .rough_thickness
        .as_ref()
        .map(|leaf| entry.place(ROUGH_THICKNESS, leaf.span().start));
    let stock = Stock {
        id: StockId::new(entry.text("key", raw.key, TEXT)?.0),
        name: entry.text("name", raw.name, TEXT)?.0,
        category: entry.word("category", raw.category, category::read, category::WORDS)?,
        width: entry.side(&WIDTH, raw.width)?,
        thickness: entry.side(&THICKNESS, raw.thickness)?,
        rough_thickness: raw
            .rough_thickness
            .map(|leaf| entry.size(ROUGH_THICKNESS, Some(leaf)))
            .transpose()?,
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
    };
    Ok((stock, rough_place))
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
        group: entry.group(raw.group)?,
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

/// One joint, as `docs/adr/0012-joints-in-the-document.md` stores it.
///
/// What is checked here is what the file must hold for there to be a joint
/// at all: its keys, two parts, two faces by their names, an `end` for a
/// corner and for nothing else, and settings in one of the five forms.
/// Whether the parts exist, the faces suit the meeting and the settings are
/// within bounds is the document's to say (`Document::new`), in its own
/// words. Whether the kind exists and its settings mean anything is nobody's
/// to say here: a joint of a kind this Kerf does not know is kept as it is.
fn joint(raw: Spanned<RawJoint>, source: &Source<'_>) -> Result<(Joint, JointAt), Fault> {
    let entry = Entry::of(source, "joint", &raw);
    let raw = raw.into_inner();
    let id = JointId::new(entry.number("id", raw.id)?);
    let kind = entry.text("kind", raw.kind, TEXT)?.0;
    let rules = entry.rules(raw.rules)?;
    let arrangement = entry.word("meeting", raw.meeting, Arrangement::from_word, MEETINGS)?;

    let (parts, place) = entry.required("parts", raw.parts)?;
    let [first, second] = <[Number; 2]>::try_from(parts).map_err(|parts| Fault::WrongCount {
        place,
        things: "parts",
        found: parts.len(),
        wanted: 2,
    })?;
    let [first_face, second_face] = entry.faces(raw.faces)?;
    // The two members, in the order `Meeting::members` gives them and the
    // writer writes them.
    let one = Member::new(PartId::new(first.0), first_face);
    let other = Member::new(PartId::new(second.0), second_face);

    // There is no catch-all arm for a way of meeting: one that is added to
    // `kerf-core` does not compile until it is read here.
    let meeting = match (arrangement, raw.end) {
        // Any face's word reads here, and the document then refuses a side
        // as it refuses any face that does not suit its meeting. A word
        // that is no face is answered with the two that can stand here.
        (Arrangement::Corner, Some(end)) => Meeting::Corner {
            meets: one,
            receives: other,
            end: entry.word("end", Some(end), Face::from_word, ENDS)?,
        },
        (Arrangement::Corner, None) => {
            return Err(Fault::CornerWithoutEnd {
                place: entry.place("end", entry.starts),
            });
        }
        (
            Arrangement::Butt | Arrangement::Cross | Arrangement::Splice | Arrangement::EdgeToEdge,
            Some(end),
        ) => {
            return Err(Fault::EndWithoutCorner {
                place: entry.place("end", end.span().start),
                meeting: arrangement,
            });
        }
        (Arrangement::Butt, None) => Meeting::Butt {
            meets: one,
            receives: other,
        },
        (Arrangement::Cross, None) => Meeting::Cross { one, other },
        (Arrangement::Splice, None) => Meeting::Splice { one, other },
        (Arrangement::EdgeToEdge, None) => Meeting::EdgeToEdge { one, other },
    };

    let (settings, places) = entry.settings(raw.set)?.into_iter().unzip();
    let joint = Joint {
        id,
        kind,
        rules,
        meeting,
        settings,
    };
    let at = JointAt {
        line: source.line(entry.starts),
        settings: places,
    };
    Ok((joint, at))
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

    /// The group a part is in, or `None` where the part has no `group`. A
    /// group's number is a whole number that 64 bits hold, as a part's
    /// own is, 0 among them: `kerf-core` takes any number for a group
    /// (`Command::SetGroup`), so the file takes any that a document can
    /// hold, and a document with a group of 0 can be saved and opened
    /// again.
    fn group(&self, group: Option<Spanned<RawGroup>>) -> Result<Option<GroupId>, Fault> {
        let Some(group) = group else {
            return Ok(None);
        };
        let place = self.place(GROUP, group.span().start);
        match group.into_inner() {
            RawGroup::Number(number) => Ok(Some(GroupId::new(number))),
            RawGroup::Below(number) => Err(Fault::BadNumber {
                place,
                found: number.to_string(),
            }),
            RawGroup::Other(found) => Err(Fault::WrongKind {
                place,
                found,
                wanted: GROUP_NUMBER,
            }),
        }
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

    /// The number of a kind's rules that a joint was made under: a whole
    /// number from 1 that 32 bits hold. A kind's first rules are numbered
    /// 1, and no Kerf wrote 0, so 0 is refused and not read as the kind's
    /// rules of today. A number too long for 64 bits is refused before this
    /// ([`lists_and_numbers`]).
    fn rules(&self, leaf: Option<Leaf>) -> Result<u32, Fault> {
        match self.required("rules", leaf)? {
            (Value::Integer(number), place) => u32::try_from(number)
                .ok()
                .filter(|rules| *rules >= 1)
                .ok_or_else(|| Fault::BadRules {
                    place,
                    found: number.to_string(),
                }),
            (other, place) => Err(Fault::WrongKind {
                place,
                found: described(&other),
                wanted: RULES,
            }),
        }
    }

    /// The faces of a joint's two members, by their names.
    fn faces(&self, leaf: Option<Leaf>) -> Result<[Face; 2], Fault> {
        let (words, place) = self.texts("faces", leaf, "a list of two faces in double quotes")?;
        let [first, second] =
            <[String; 2]>::try_from(words).map_err(|words| Fault::WrongCount {
                place: place.clone(),
                things: "faces",
                found: words.len(),
                wanted: 2,
            })?;
        let face = |word: &str| {
            Face::from_word(word).ok_or_else(|| Fault::NotOneOf {
                place: place.clone(),
                found: short(word),
                allowed: FACES,
            })
        };
        Ok([face(&first)?, face(&second)?])
    }

    /// What a joint sets, in the file's order. A joint with no `set` table
    /// sets nothing. A setting's place is named with a dot, as the key of
    /// any small table is: `set.length`. Each setting comes with its place
    /// at the line of its key, for a rule of the document it breaks.
    fn settings(&self, set: Option<RawSettings>) -> Result<Vec<(Setting, Place)>, Fault> {
        set.map_or_else(Vec::new, |RawSettings(settings)| settings)
            .into_iter()
            .map(|(key, leaf)| {
                let key_starts = key.span().start;
                let key = key.into_inner();
                // The key is the file's own text and may be of any length,
                // so it is cut short for a message, and then written as the
                // file would write it.
                let place = self.place(
                    format!("set.{}", written_key(&short(&key))),
                    leaf.span().start,
                );
                let at_key = Place {
                    line: self.source.line(key_starts),
                    ..place.clone()
                };
                let setting = Setting {
                    key,
                    value: set_value(leaf.into_inner(), place)?,
                };
                Ok((setting, at_key))
            })
            .collect()
    }
}

/// The value a joint sets a parameter to.
///
/// The form of what is written says which of the five kinds of value it
/// is, and nothing else does: this reader does not know what the kind of
/// joint declares, and it must keep a joint of a kind it has never heard
/// of. Text is a length, a whole number is a count, `true` or `false` is a
/// toggle, and a small table is a choice or a slope.
fn set_value(written: Value, place: Place) -> Result<kerf_core::Value, Fault> {
    match written {
        // A length a joint sets may be below zero, where it is an offset.
        Value::String(text) => read_length(&text, Sign::Allowed)
            .map(kerf_core::Value::Length)
            .map_err(|error| Fault::SettingNotALength { place, error }),
        Value::Integer(number) => whole(number, place).map(kerf_core::Value::Count),
        Value::Boolean(on) => Ok(kerf_core::Value::Toggle(on)),
        Value::Table(table) => choice_or_slope(table, place),
        other @ (Value::Float(_) | Value::Datetime(_) | Value::Array(_)) => Err(Fault::WrongKind {
            place,
            found: described(&other),
            wanted: SETTING,
        }),
    }
}

/// A choice, `{ choice = "…" }`, or a slope, `{ rise = 1, run = 6 }`. A
/// table with any other set of keys is neither, and is not read as the one
/// it is nearest to.
fn choice_or_slope(mut table: Table, place: Place) -> Result<kerf_core::Value, Fault> {
    match (
        table.len(),
        table.remove("choice"),
        table.remove("rise"),
        table.remove("run"),
    ) {
        (1, Some(Value::String(choice)), None, None) => Ok(kerf_core::Value::Choice(choice)),
        (1, Some(other), None, None) => Err(Fault::WrongKind {
            place: place.inside("choice"),
            found: described(&other),
            wanted: TEXT,
        }),
        (2, None, Some(rise), Some(run)) => {
            let part = |written: Value, key: &str| match written {
                Value::Integer(number) => whole(number, place.inside(key)),
                other => Err(Fault::WrongKind {
                    place: place.inside(key),
                    found: described(&other),
                    wanted: "a whole number",
                }),
            };
            Ok(kerf_core::Value::Slope {
                rise: part(rise, "rise")?,
                run: part(run, "run")?,
            })
        }
        _ => Err(Fault::WrongKind {
            place,
            found: "a table that is neither a choice nor a slope".to_owned(),
            wanted: SETTING,
        }),
    }
}

/// A whole number that a count, a rise or a run can be: 0 or more, and no
/// more than 32 bits hold.
fn whole(number: i64, place: Place) -> Result<u32, Fault> {
    u32::try_from(number).map_err(|_| Fault::BadCount {
        place,
        found: number.to_string(),
    })
}

/// Whether a length may be written with a `-` in front.
#[derive(Clone, Copy)]
enum Sign {
    /// A place in the world, which may be on either side of the origin, or
    /// a length a joint sets, which may be an offset either way.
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
    read_length(text, sign).map_err(|error| Fault::BadLength { place, error })
}

/// A length in the exact form `kerf_core::Length` writes, or the length
/// reader's reason why the text is not one.
fn read_length(text: &str, sign: Sign) -> Result<Length, ParseLengthError> {
    if text.len() > LONGEST_LENGTH {
        return Err(ParseLengthError::BadNumber(short(text)));
    }
    match sign {
        Sign::Allowed => Length::parse_signed(text),
        Sign::Refused => text.parse(),
    }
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
    // `tests/project_file/`, and so are the tests of the one real step,
    // from format 1 to format 2. Here are the pieces those cannot reach:
    // how any list of steps is run, shown with made-up steps, and the
    // counting of lines.

    fn rename(tables: &mut DeTable<'_>, from: &str, to: &'static str) {
        if let Some(value) = tables.remove(from) {
            tables.insert(Spanned::new(0..0, Cow::Borrowed(to)), value);
        }
    }

    /// A made-up step from a first format to a second: the key `old`
    /// becomes `mid`.
    fn old_to_mid<'text>(
        mut tables: DeTable<'text>,
        _: &Source<'_>,
    ) -> Result<DeTable<'text>, Fault> {
        rename(&mut tables, "old", "mid");
        Ok(tables)
    }

    /// A made-up step from the second format to a third: `mid` becomes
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
        // With no steps, format 1 is the newest and needs none.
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

    /// The largest number a group's number can be, as a message says it,
    /// is the largest that 64 bits hold.
    #[test]
    fn a_groups_number_goes_up_to_what_64_bits_hold() {
        assert_eq!(
            GROUP_NUMBER,
            format!("a whole number from 0 to {}", u64::MAX)
        );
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
