// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Why a project could not be opened or saved.
//!
//! A project file is something the user may have edited by hand, merged in
//! git or copied from another machine, so every fault in one is an error
//! with a message and never a panic (`AGENTS.md`). The messages are for the
//! user: they name the file, the line, and what to write instead.

use std::borrow::Cow;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use kerf_core::{Arrangement, JointId, ModelError, ParseLengthError, StockId};

use crate::FORMAT;
use crate::spelling::ENDS;

/// Why a project could not be opened, saved, or kept as a copy.
#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    /// The file, or the folder, could not be read.
    #[error("cannot open {}: {source}", .file.display())]
    Read {
        /// What was to be read.
        file: PathBuf,
        /// What the system said.
        source: io::Error,
    },

    /// The file holds bytes that are not text, so it is something other
    /// than a project.
    #[error("cannot open {}: it is not text, so it is not a Kerf project", .file.display())]
    NotText {
        /// The file.
        file: PathBuf,
    },

    /// The file is text, and the text is not a project this Kerf can open.
    #[error("cannot open {}: {fault}", named(.file.as_deref()))]
    Unreadable {
        /// The file, or `None` for text that came from somewhere else.
        file: Option<PathBuf>,
        /// What is wrong with the text. It is boxed so that the error stays
        /// small enough to hand back from every function: a fault names
        /// its place and holds its texts, and is the largest thing here.
        fault: Box<Fault>,
    },

    /// The file could not be written. The file that was there before is as
    /// it was.
    #[error("cannot write {}: {source}", .file.display())]
    Write {
        /// The file that was to be written.
        file: PathBuf,
        /// What the system said.
        source: io::Error,
    },

    /// A copy of unsaved work could not be removed.
    #[error("cannot remove {}: {source}", .file.display())]
    Remove {
        /// The file that was to be removed.
        file: PathBuf,
        /// What the system said.
        source: io::Error,
    },

    /// A file was to be discarded as a copy of unsaved work, and it is not
    /// in the folder those copies are kept in. Nothing was removed: this
    /// keeps a slip in the caller from deleting a project.
    #[error(
        "{} was not removed: it is not a copy of unsaved work in {}",
        .file.display(),
        .folder.display()
    )]
    NotACopy {
        /// The file that was to be removed.
        file: PathBuf,
        /// The folder copies are kept in.
        folder: PathBuf,
    },
}

impl ProjectError {
    /// The same error, naming `file` if it is a fault in a text that had no
    /// file yet.
    pub(crate) fn in_file(self, file: &Path) -> Self {
        match self {
            Self::Unreadable { file: None, fault } => Self::Unreadable {
                file: Some(file.to_owned()),
                fault,
            },
            other => other,
        }
    }
}

/// The file as a message names it.
fn named(file: Option<&Path>) -> String {
    file.map_or_else(
        || "the project".to_owned(),
        |file| file.display().to_string(),
    )
}

/// Where in a project file a value is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The line, counted from 1. For a value that is there, the line it
    /// starts on. For one that is missing, the line its table starts on.
    pub line: usize,
    /// The list the value's table is in: `part` for a value of a
    /// `[[part]]`. `None` for a value at the top of the file.
    pub list: Option<&'static str>,
    /// The key, as the file writes it. A key of a small table inside a
    /// value is written with a dot, such as `width.most`. So is a setting
    /// of a joint, whose key is the file's own text and not one that Kerf
    /// names: `set.length`.
    pub key: Cow<'static, str>,
}

impl Place {
    /// The place of `key` in the small table that is the value here:
    /// `most` inside `width` is `width.most`. A small table stands on one
    /// line or little more, so the line of the table serves for its keys.
    pub(crate) fn inside(&self, key: &str) -> Self {
        Self {
            line: self.line,
            list: self.list,
            key: format!("{}.{key}", self.key).into(),
        }
    }
}

impl fmt::Display for Place {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "line {}: `{}`", self.line, self.key)?;
        match self.list {
            Some(list) => write!(formatter, " of a [[{list}]]"),
            None => Ok(()),
        }
    }
}

/// What is wrong with the text of a project file.
///
/// The text is refused whole on its first fault: no part of a file with a
/// fault in it is opened.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    /// The text has nothing in it.
    #[error("the file is empty")]
    Empty,

    /// The text is not TOML, or its tables are not laid out as a project's
    /// are. A key Kerf does not know, a key written twice, and a merge that
    /// left its markers in the file all land here.
    #[error("line {line}, column {column}: {message}")]
    Toml {
        /// The line, counted from 1.
        line: usize,
        /// The character in the line, counted from 1.
        column: usize,
        /// What the TOML reader said.
        message: String,
    },

    /// The text does not say which format it is written in, so it is
    /// probably not a project.
    #[error(
        "there is no `kerf` line, so this is not a Kerf project: a project file starts with \
         `kerf = {FORMAT}`"
    )]
    NoFormat,

    /// The format's number is not a whole number.
    #[error(
        "line {line}: `kerf` is {found}, where the number of the file's format belongs, as in \
         `kerf = {FORMAT}`"
    )]
    FormatNotANumber {
        /// The line, counted from 1.
        line: usize,
        /// What the file holds there, in words.
        found: String,
    },

    /// The file is in a format this Kerf does not know yet.
    #[error(
        "a newer Kerf wrote this file: it says `kerf = {found}`, and this Kerf reads project \
         files up to `kerf = {FORMAT}`. Open it with a newer Kerf"
    )]
    Newer {
        /// The number the file gives.
        found: String,
    },

    /// The file names a format that no Kerf has written, and that none of
    /// the steps that bring an old file up to date starts from.
    #[error(
        "the file says `kerf = {found}`, and no Kerf writes such a file: the first format is \
         `kerf = 1`"
    )]
    NoSuchFormat {
        /// The number the file gives.
        found: String,
    },

    /// A value that must be there is not.
    #[error("{}", missing(.place))]
    Missing {
        /// The key that is missing, and the table it is missing from.
        place: Place,
    },

    /// A value is of the wrong kind: a number where text belongs, a table
    /// where a length belongs.
    #[error("{place} is {found}, where {wanted} belongs")]
    WrongKind {
        /// The value.
        place: Place,
        /// What the file holds there, in words.
        found: String,
        /// What belongs there, in words.
        wanted: &'static str,
    },

    /// A value that takes a word from a short list holds something else.
    #[error("{place} is {found:?}, which Kerf does not know: write {}", one_of(.allowed))]
    NotOneOf {
        /// The value.
        place: Place,
        /// What the file holds there.
        found: String,
        /// The words the value takes.
        allowed: &'static [&'static str],
    },

    /// A value is not a length the exact form reads.
    #[error("{place} is not a length: {error}")]
    BadLength {
        /// The value.
        place: Place,
        /// The length reader's reason, which shows the text back.
        error: ParseLengthError,
    },

    /// A value is not an angle.
    #[error(
        "{place} is {found:?}, which is not an angle: write degrees from -360 to 360 with at \
         most six decimal places, such as \"22.5\""
    )]
    BadAngle {
        /// The value.
        place: Place,
        /// What the file holds there.
        found: String,
    },

    /// A value is not a colour.
    #[error(
        "{place} is {found:?}, which is not a colour: write # and six digits, each 0 to 9 or a \
         to f, such as \"#d9b98a\""
    )]
    BadColour {
        /// The value.
        place: Place,
        /// What the file holds there.
        found: String,
    },

    /// A list holds the wrong number of values.
    #[error("{place} holds {found} {things}, and it takes {wanted}")]
    WrongCount {
        /// The list.
        place: Place,
        /// What the list holds, in the plural: `lengths`.
        things: &'static str,
        /// How many it holds.
        found: usize,
        /// How many it takes.
        wanted: usize,
    },

    /// The two directions of a part's facing run along one axis, so they
    /// do not say which way the part is turned.
    #[error(
        "{place} is [{x:?}, {y:?}], and the part's own X and Y cannot both run along one axis \
         of the world: write two directions along different axes, such as [\"+x\", \"+y\"]"
    )]
    BadFacing {
        /// The value.
        place: Place,
        /// The direction given for the part's X.
        x: String,
        /// The direction given for the part's Y.
        y: String,
    },

    /// A file of format 1 holds a joint. No Kerf wrote such a file: joints
    /// came into the file with format 2
    /// (`docs/adr/0012-joints-in-the-document.md`).
    #[error(
        "line {line}: the file says `kerf = 1`, and it holds a joint: joints came with format 2, \
         so a file with joints starts with `kerf = 2`"
    )]
    JointInFormat1 {
        /// The line the first joint starts on, counted from 1.
        line: usize,
    },

    /// A file of an older format holds a key that came into the file with
    /// a later one, such as the saw, which came with format 3. No Kerf wrote
    /// such a file, so its first line does not say truthfully how the rest
    /// is to be read.
    #[error(
        "{place} came with format {format}, and the file's `kerf` line says it is older: a file \
         that holds it starts with `kerf = {format}`"
    )]
    CameLater {
        /// The key, where the file has it.
        place: Place,
        /// The format the key came with.
        format: u32,
    },

    /// A value reads, and breaks one of the document's rules that is about
    /// that value alone, such as a saw's kerf of more than 1 in. The rule is
    /// said in the document's words, after the value's place.
    #[error("{place}: {rule}")]
    Rule {
        /// The value.
        place: Place,
        /// The rule, in the document's words.
        rule: ModelError,
    },

    /// A value of a stock breaks one of the document's rules that does
    /// not say whose value it is, such as a rough thickness of nothing.
    /// The stock is named after the value's place, then the rule.
    #[error("{place}, the stock \"{stock}\": {rule}")]
    StockRule {
        /// The value.
        place: Place,
        /// The stock it is a value of.
        stock: StockId,
        /// The rule, in the document's words.
        rule: ModelError,
    },

    /// A joint whose parts meet at a corner does not say which end of the
    /// part that receives is at the joint.
    #[error(
        "line {}: this [[joint]] has no `end`: its `meeting` is \"corner\", and a corner says \
         which end of its second part is at the joint, {}",
        .place.line,
        one_of(ENDS)
    )]
    CornerWithoutEnd {
        /// The key that is missing, and the joint it is missing from.
        place: Place,
    },

    /// A joint names an end, and its parts do not meet at a corner.
    #[error(
        "{place} is written, and this joint's `meeting` is \"{meeting}\": only a \"corner\" has \
         an `end`"
    )]
    EndWithoutCorner {
        /// The value.
        place: Place,
        /// How the joint says its parts meet.
        meeting: Arrangement,
    },

    /// A whole number is below zero or past what a count holds: the number
    /// of a kind's rules, a count a joint sets, or the rise or the run of a
    /// slope.
    #[error(
        "{place} is {found}, and a count here is a whole number from 0 to {}",
        u32::MAX
    )]
    BadCount {
        /// The value.
        place: Place,
        /// The number the file holds there.
        found: String,
    },

    /// The number of a joint's rules is 0, or past what a count holds. A
    /// kind's first rules are numbered 1, and no Kerf wrote rules 0.
    #[error(
        "{place} is {found}, and a joint's rules are numbered with a whole number from 1 to {}",
        u32::MAX
    )]
    BadRules {
        /// The value.
        place: Place,
        /// The number the file holds there.
        found: String,
    },

    /// The number of a part, a layer or a joint, or of a part a joint
    /// names, is below zero or past what 64 bits hold. The TOML reader's own
    /// words for this say nothing of what to write.
    #[error(
        "{place} is {found}, and a number here is a whole number from 0 to {}",
        u64::MAX
    )]
    BadNumber {
        /// The value.
        place: Place,
        /// The number the file holds there.
        found: String,
    },

    /// One of the file's lists of tables, such as the parts, is written as
    /// something else: `[part]` where `[[part]]` is meant, a `[joint.set]`
    /// with no `[[joint]]` before it, or a plain value.
    #[error("line {line}: `{list}` is {found}, and {}", list_of_tables(.list))]
    NotAList {
        /// The line the list's key is on, counted from 1.
        line: usize,
        /// The list's key: `part`.
        list: &'static str,
        /// What the file holds there, in words: `a single table`.
        found: &'static str,
    },

    /// Text in a joint's setting is not a length. Text there is always a
    /// length: a value says what it is by its form, so that a joint of a
    /// kind this Kerf does not know still reads, and a choice is a small
    /// table. Whoever wrote the text may have meant a choice, so the
    /// message says how one is written.
    #[error(
        "{place} is not a length: {error}. Text in a setting is a length, and a choice is \
         written as a small table such as {{ choice = \"upper\" }}"
    )]
    SettingNotALength {
        /// The value.
        place: Place,
        /// The length reader's reason, which shows the text back.
        error: ParseLengthError,
    },

    /// Every value reads, and together they break one of the document's
    /// rules: a part names a stock the file does not hold, two layers share
    /// a number.
    #[error("{0}")]
    Model(#[from] ModelError),

    /// Every value reads, and a joint breaks one of the document's rules:
    /// it names a part the file does not hold, takes the number of a joint
    /// before it, or sets a key that is empty. The document's words name
    /// the joint by its number at most, so the line is said here. It is
    /// boxed so that a fault stays as small as it was before joints came.
    #[error("{0}")]
    JointRule(Box<JointRule>),
}

/// A rule of the document that one joint of the file breaks, and where
/// that joint is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JointRule {
    /// The line the joint's `[[joint]]` is on, counted from 1.
    pub line: usize,
    /// The joint's number, as the file gives it.
    pub joint: JointId,
    /// The setting at fault, with the line its key is on, when the fault is
    /// in one of the joint's settings and not in the joint as a whole.
    pub setting: Option<Place>,
    /// The rule, in the document's words.
    pub rule: ModelError,
}

impl fmt::Display for JointRule {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            line,
            joint,
            setting,
            rule,
        } = self;
        match setting {
            None => write!(formatter, "line {line}: in this [[joint]], {joint}: {rule}"),
            Some(setting) => write!(
                formatter,
                "line {}: `{}` of the [[joint]] on line {line}, {joint}: {rule}",
                setting.line, setting.key
            ),
        }
    }
}

/// The message for a value that is not there.
fn missing(place: &Place) -> String {
    match place.list {
        Some(list) => format!(
            "line {}: this [[{list}]] has no `{}`",
            place.line, place.key
        ),
        None => format!("there is no `{}` line", place.key),
    }
}

/// What one of the file's lists of tables is, and how to write it.
fn list_of_tables(list: &str) -> String {
    let (things, each, after) = match list {
        "species" => ("species", "species", ""),
        "stock" => ("kinds of stock", "kind of stock", ""),
        "layer" => ("layers", "layer", ""),
        "part" => ("parts", "part", ""),
        "joint" => ("joints", "joint", ", and its [joint.set] after it"),
        _ => ("tables", "one", ""),
    };
    format!("a project's {things} are a list of tables: write [[{list}]] for each {each}{after}")
}

/// A short list of words for a message: `"a", "b" or "c"`.
fn one_of(words: &[&str]) -> String {
    let mut listed = String::new();
    for (index, word) in words.iter().enumerate() {
        if index > 0 {
            listed.push_str(if index + 1 == words.len() {
                " or "
            } else {
                ", "
            });
        }
        listed.push_str(&format!("{word:?}"));
    }
    listed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Clippy refuses a function whose error is 128 bytes or more
    /// (`result_large_err`), and Windows is where that bites: a path is 8
    /// bytes larger there than on Linux, and an error holds at most two.
    /// Milestone 2 found this on the Windows build only, when a fault's
    /// place grew by one word. So the size is held here, on every system,
    /// with the two paths' difference added.
    #[test]
    fn an_error_is_small_enough_to_hand_back_on_every_system() {
        let paths_are_larger_by = 2 * 8;
        assert!(
            size_of::<ProjectError>() + paths_are_larger_by < 128,
            "{} bytes",
            size_of::<ProjectError>()
        );
    }

    #[test]
    fn a_short_list_is_written_as_people_write_one() {
        assert_eq!(one_of(&["shown"]), "\"shown\"");
        assert_eq!(one_of(&["x", "y"]), "\"x\" or \"y\"");
        assert_eq!(
            one_of(&["shown", "ghosted", "hidden"]),
            "\"shown\", \"ghosted\" or \"hidden\""
        );
    }

    #[test]
    fn a_place_names_the_line_the_key_and_the_table() {
        let top = Place {
            line: 2,
            list: None,
            key: "units".into(),
        };
        assert_eq!(top.to_string(), "line 2: `units`");
        let inside = Place {
            line: 31,
            list: Some("part"),
            key: "length".into(),
        };
        assert_eq!(inside.to_string(), "line 31: `length` of a [[part]]");
    }

    #[test]
    fn a_fault_in_a_text_names_the_file_once_it_has_one() {
        let from_text = ProjectError::Unreadable {
            file: None,
            fault: Box::new(Fault::Empty),
        };
        assert_eq!(
            from_text.to_string(),
            "cannot open the project: the file is empty"
        );
        let from_file = from_text.in_file(Path::new("bench.kerf"));
        assert_eq!(
            from_file.to_string(),
            "cannot open bench.kerf: the file is empty"
        );
    }
}
