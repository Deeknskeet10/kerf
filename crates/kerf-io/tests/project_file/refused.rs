// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Files that must not open, and what the user is told about each.
//!
//! A project file may have been edited by hand, merged, cut short, or
//! written by a Kerf that does not exist yet. Each fault is an error with a
//! message, never a panic and never a file that half opens.
//!
//! Most tests here take the golden text of `main.rs`, change one thing in
//! it, and read the message. The messages that are Kerf's own are written
//! out in full, so that each has been read for plain words. Where the words
//! are the TOML reader's or `kerf-core`'s, the test pins the kind of fault
//! and its line, and one message of each kind is written out.

use kerf_core::{
    Axis, Dimension, Direction, LayerId, Length, ModelError, ParseLengthError, PartId, Side,
    SpeciesId, Square, StockId,
};
use kerf_io::{Fault, Place, ProjectError, from_text, to_text};

use super::{GOLDEN, golden_document};

/// The fault in a text that must not open.
pub(super) fn fault(text: &str) -> Fault {
    match from_text(text) {
        Err(ProjectError::Unreadable { file: None, fault }) => *fault,
        other => panic!("expected a fault in the text, and got {other:?}"),
    }
}

/// What the user is told about a text that must not open.
pub(super) fn message(text: &str) -> String {
    from_text(text).unwrap_err().to_string()
}

/// [`GOLDEN`] with `from`, which it holds exactly once, replaced by `to`.
///
/// The line numbers in the tests below are counted in [`GOLDEN`] by eye:
///
/// - `kerf` is line 1 and `units` line 2. The saw is on lines 4 and 5.
/// - The `[[species]]` starts on line 7, with `kind` on 10 and `colour` on 11.
/// - The `[[stock]]` starts on line 13, with `category` on 16, `width` on
///   17, `thickness` on 18, `lengths` on 20 and `grain` on 21.
/// - The `[[layer]]` starts on line 25, with `visibility` on 28 and `locked`
///   on 29.
/// - The Leg starts on line 31, with `name` on 33, `length` on 37, `at` on
///   38 and `facing` on 39.
/// - The Rail starts on line 41, with `id` on 42, `name` on 43, `layer` on
///   46, `width` on 48 and `turns` on 51.
fn golden_with(from: &str, to: &str) -> String {
    assert_eq!(
        GOLDEN.matches(from).count(),
        1,
        "{from:?} must be in the golden text exactly once"
    );
    GOLDEN.replacen(from, to, 1)
}

fn at_the_top(line: usize, key: &'static str) -> Place {
    Place {
        line,
        list: None,
        key: key.into(),
    }
}

pub(super) fn in_a(list: &'static str, line: usize, key: &'static str) -> Place {
    Place {
        line,
        list: Some(list),
        key: key.into(),
    }
}

/// The line numbers above, checked against the text, so that a change to
/// the golden text cannot leave the tests below reading the wrong lines.
#[test]
fn the_lines_of_the_golden_text_are_where_the_tests_say() {
    let lines: Vec<&str> = GOLDEN.lines().collect();
    // Line n of the file is at place n - 1 of the list.
    let line = |number: usize| lines[number - 1];
    assert_eq!(line(1), "kerf = 4");
    assert_eq!(line(4), "saw_kerf = \"1/8 in\"");
    assert_eq!(line(5), "allow_saw_kerf = true");
    assert_eq!(line(2), "units = \"fractional-inches\"");
    assert_eq!(line(7), "[[species]]");
    assert_eq!(line(10), "kind = \"softwood\"");
    assert_eq!(line(11), "colour = \"#c8aa78\"");
    assert_eq!(line(13), "[[stock]]");
    assert_eq!(line(16), "category = \"dimension\"");
    assert_eq!(line(17), "width = \"90 mm\"");
    assert_eq!(line(18), "thickness = \"30 mm\"");
    assert_eq!(line(20), "lengths = [\"2400 mm\", \"3000 mm\"]");
    assert_eq!(line(21), "grain = \"along-length\"");
    assert_eq!(line(25), "[[layer]]");
    assert_eq!(line(28), "visibility = \"shown\"");
    assert_eq!(line(29), "locked = false");
    assert_eq!(line(31), "[[part]]");
    assert_eq!(line(33), "name = \"Leg\"");
    assert_eq!(line(37), "length = \"28 1/2 in\"");
    assert_eq!(line(38), "at = [\"0 in\", \"0 in\", \"0 in\"]");
    assert_eq!(line(39), "facing = [\"+x\", \"+y\"]");
    assert_eq!(line(41), "[[part]]");
    assert_eq!(line(42), "id = 2");
    assert_eq!(line(43), "name = \"Rail\"");
    assert_eq!(line(46), "layer = 1");
    assert_eq!(line(48), "width = \"70 mm\"");
    assert_eq!(line(51), "turns = [{ about = \"z\", degrees = \"22.5\" }]");
    assert_eq!(lines.len(), 51);
}

// ---------------------------------------------------------------------------
// Not a project, or not one this Kerf reads
// ---------------------------------------------------------------------------

#[test]
fn an_empty_file_is_refused_as_empty() {
    for text in ["", "\n", "   \n\t\n", "\r\n\r\n"] {
        assert_eq!(fault(text), Fault::Empty, "{text:?}");
    }
    assert_eq!(message(""), "cannot open the project: the file is empty");
}

#[test]
fn a_file_with_no_kerf_line_is_not_a_project() {
    for text in [
        "# only a comment\n",
        "units = \"millimetres\"\n",
        "[package]\nname = \"something-else\"\n",
    ] {
        assert_eq!(fault(text), Fault::NoFormat, "{text:?}");
    }
    assert_eq!(
        message("title = \"notes\"\n"),
        "cannot open the project: there is no `kerf` line, so this is not a Kerf project: a \
         project file starts with `kerf = 4`"
    );
}

#[test]
fn a_kerf_line_that_is_not_a_whole_number_is_refused() {
    assert_eq!(
        message(&golden_with("kerf = 4\n", "kerf = \"4\"\n")),
        "cannot open the project: line 1: `kerf` is text, where the number of the file's \
         format belongs, as in `kerf = 4`"
    );
    assert_eq!(
        fault(&golden_with("kerf = 4\n", "kerf = 4.0\n")),
        Fault::FormatNotANumber {
            line: 1,
            found: "a number with a decimal point".to_owned(),
        }
    );
    assert_eq!(
        fault("# a note\n\nkerf = [1]\n"),
        Fault::FormatNotANumber {
            line: 3,
            found: "a list".to_owned(),
        }
    );
}

/// A file from a newer Kerf is refused for being newer, and that is said
/// before anything about the keys this Kerf does not know: the second text
/// has two, either of which would otherwise be the fault. This Kerf reads
/// up to format 4, so the first number it does not know is 5.
#[test]
fn a_file_from_a_newer_kerf_is_refused_as_newer() {
    assert_eq!(
        message(&golden_with("kerf = 4\n", "kerf = 5\n")),
        "cannot open the project: a newer Kerf wrote this file: it says `kerf = 5`, and this \
         Kerf reads project files up to `kerf = 4`. Open it with a newer Kerf"
    );
    assert_eq!(
        fault("kerf = 5\nclearance = \"0 in\"\n[[panel]]\nkind = \"raised\"\n"),
        Fault::Newer {
            found: "5".to_owned()
        }
    );
    // One past what 32 bits hold, and a number too long for any number
    // type: newer still, and no panic.
    for number in [
        "4294967296",
        "99999999999999999999999999999999999999999999999999",
    ] {
        assert_eq!(
            fault(&format!("kerf = {number}\n")),
            Fault::Newer {
                found: number.to_owned()
            }
        );
    }
}

/// The seam for bringing an old file up to date: a number below the newest
/// goes to the step that starts from it. Format 1 is the first, so no step
/// starts from 0 or from below it, and such a file is refused in plain
/// words. As with a newer file, that is said before the layout is read: the
/// second text has a key that no format knows.
#[test]
fn a_file_of_a_format_no_kerf_wrote_is_refused() {
    assert_eq!(
        message(&golden_with("kerf = 4\n", "kerf = 0\n")),
        "cannot open the project: the file says `kerf = 0`, and no Kerf writes such a file: \
         the first format is `kerf = 1`"
    );
    assert_eq!(
        fault("kerf = 0\nno_such_key = true\n"),
        Fault::NoSuchFormat {
            found: "0".to_owned()
        }
    );
    assert_eq!(
        fault("kerf = -1\n"),
        Fault::NoSuchFormat {
            found: "-1".to_owned()
        }
    );
}

// ---------------------------------------------------------------------------
// Not laid out as a project is
// ---------------------------------------------------------------------------

/// The line and the words of a fault that the TOML reader found.
pub(super) fn toml_fault(text: &str) -> (usize, String) {
    match fault(text) {
        Fault::Toml { line, message, .. } => (line, message),
        other => panic!("expected the TOML reader to refuse the text, and got {other:?}"),
    }
}

#[test]
fn text_that_is_not_toml_is_refused_with_its_line() {
    // A merge that left its markers in the file. The first is on line 2.
    let merged = golden_with(
        "units = \"fractional-inches\"\n",
        "<<<<<<< HEAD\nunits = \"fractional-inches\"\n=======\nunits = \"millimetres\"\n>>>>>>> \
         theirs\n",
    );
    assert_eq!(toml_fault(&merged).0, 2);

    // A name with no closing quote, on line 43.
    assert_eq!(
        toml_fault(&golden_with("name = \"Rail\"\n", "name = \"Rail\n")).0,
        43
    );

    // A line with a key and no value.
    assert_eq!(
        message(&golden_with("id = 2\n", "id\n")),
        "cannot open the project: line 42, column 3: key with no value, expected `=`"
    );

    // Not a project at all.
    assert_eq!(toml_fault("{\"kerf\": 1}\n").0, 1);
    assert_eq!(toml_fault("\0\0\0\0").0, 1);
    assert_eq!(toml_fault("kerf = 1\n\n\u{1fa9a} = 2\n").0, 3);
}

#[test]
fn a_key_written_twice_is_refused() {
    let twice = golden_with("id = 2\n", "id = 2\nid = 3\n");
    assert_eq!(
        fault(&twice),
        Fault::Toml {
            line: 43,
            column: 1,
            message: "duplicate key".to_owned(),
        }
    );
    assert_eq!(
        message(&twice),
        "cannot open the project: line 43, column 1: duplicate key"
    );
    // The format's own line too.
    assert_eq!(
        toml_fault(&golden_with("kerf = 4\n", "kerf = 4\nkerf = 4\n")),
        (2, "duplicate key".to_owned())
    );
}

/// A misspelt key is refused, not skipped: `lenght` must not open as a part
/// with no length. Every table of the layout refuses what it does not name.
#[test]
fn a_key_kerf_does_not_know_is_refused_in_every_table() {
    let cases = [
        // At the top of the file.
        (
            golden_with("units = ", "unit = \"mm\"\nunits = "),
            2,
            "unit",
        ),
        // In a species.
        (
            golden_with(
                "kind = \"softwood\"\n",
                "kind = \"softwood\"\ndensity = 500\n",
            ),
            11,
            "density",
        ),
        // In a stock.
        (
            golden_with(
                "grain = \"along-length\"\n",
                "grian = \"none\"\ngrain = \"along-length\"\n",
            ),
            21,
            "grian",
        ),
        // In a layer.
        (
            golden_with("locked = false\n", "locked = false\ncolour = \"#ffffff\"\n"),
            30,
            "colour",
        ),
        // In a part.
        (
            golden_with(
                "length = \"28 1/2 in\"\n",
                "length = \"28 1/2 in\"\nlenght = \"30 in\"\n",
            ),
            38,
            "lenght",
        ),
        // In a turn.
        (
            golden_with(
                "degrees = \"22.5\" }",
                "degrees = \"22.5\", around = \"z\" }",
            ),
            51,
            "around",
        ),
        // In the small table of a side that the stock leaves free.
        (
            golden_with(
                "width = \"90 mm\"\n",
                "width = { suggested = \"90 mm\", mots = \"120 mm\" }\n",
            ),
            17,
            "mots",
        ),
    ];
    for (text, expected_line, key) in cases {
        let (line, message) = toml_fault(&text);
        assert_eq!(line, expected_line, "`{key}`");
        assert!(
            message.starts_with(&format!("unknown field `{key}`, expected ")),
            "{message}"
        );
    }
    assert_eq!(
        message(&golden_with(
            "length = \"28 1/2 in\"\n",
            "length = \"28 1/2 in\"\nlenght = \"30 in\"\n"
        )),
        "cannot open the project: line 38, column 1: unknown field `lenght`, expected one of \
         `id`, `name`, `stock`, `species`, `layer`, `group`, `length`, `width`, `thickness`, \
         `at`, `facing`, `turns`"
    );
}

#[test]
fn a_value_that_is_missing_is_named_with_its_table() {
    assert_eq!(
        message(&golden_with("units = \"fractional-inches\"\n", "")),
        "cannot open the project: there is no `units` line"
    );
    assert_eq!(
        message(&golden_with("default_species = \"pine\"\n", "")),
        "cannot open the project: there is no `default_species` line"
    );
    // The Rail starts on line 41.
    let no_id = golden_with("id = 2\n", "");
    assert_eq!(
        fault(&no_id),
        Fault::Missing {
            place: in_a("part", 41, "id"),
        }
    );
    assert_eq!(
        message(&no_id),
        "cannot open the project: line 41: this [[part]] has no `id`"
    );
    assert_eq!(
        message(&golden_with("colour = \"#c8aa78\"\n", "")),
        "cannot open the project: line 7: this [[species]] has no `colour`"
    );
    assert_eq!(
        message(&golden_with("source = \"made up for the tests\"\n", "")),
        "cannot open the project: line 13: this [[stock]] has no `source`"
    );
    assert_eq!(
        message(&golden_with("locked = false\n", "")),
        "cannot open the project: line 25: this [[layer]] has no `locked`"
    );
    // A side that comes within a range has both of its ends: with the
    // least alone it is refused for the most. (With the most alone it is
    // not known which kind of side was meant, and that is refused as
    // neither kind: `a_side_written_as_a_table_is_one_kind_or_the_other`.)
    assert_eq!(
        message(&golden_with(
            "thickness = \"30 mm\"\n",
            "thickness = { least = \"30 mm\" }\n"
        )),
        "cannot open the project: line 13: this [[stock]] has no `thickness.most`"
    );
    assert_eq!(
        fault(&golden_with(
            "width = \"90 mm\"\n",
            "width = { least = \"90 mm\" }\n"
        )),
        Fault::Missing {
            place: in_a("stock", 13, "width.most"),
        }
    );
    // A turn says about which axis and how far.
    assert_eq!(
        message(&golden_with(
            "{ about = \"z\", degrees = \"22.5\" }",
            "{ about = \"z\" }"
        )),
        "cannot open the project: line 51: this [[part]] has no `turns.degrees`"
    );
}

/// Every key of every table must be there, apart from a part's `width`,
/// `thickness` and `turns`: the golden text with any other line of a table
/// taken out does not open. (The lines of the `[[species]]` and so on are
/// taken out too, which leaves the table's keys in the one before: a key
/// written twice, or one the table before does not know.)
#[test]
fn the_golden_text_with_any_one_line_taken_out_does_not_open() {
    let lines: Vec<&str> = GOLDEN.lines().collect();
    let mut opened = Vec::new();
    for taken_out in 0..lines.len() {
        let mut text = String::new();
        for (number, line) in lines.iter().enumerate() {
            if number != taken_out {
                text.push_str(line);
                text.push('\n');
            }
        }
        if from_text(&text).is_ok() {
            opened.push(lines[taken_out]);
        }
    }
    // What may be left out: a blank line, the Rail's own width (it then
    // takes the plank's), and its turn (it then stands square).
    assert_eq!(
        opened,
        [
            "",
            "",
            "",
            "",
            "",
            "width = \"70 mm\"",
            "turns = [{ about = \"z\", degrees = \"22.5\" }]",
        ]
    );
}

/// A number, a table or a list where text belongs, and text where a flag
/// belongs. Each is named by what the file holds and what belongs there.
#[test]
fn a_value_of_the_wrong_kind_is_named_in_plain_words() {
    // The likeliest slip by hand: a length with no quotes and no unit.
    let bare = golden_with("length = \"28 1/2 in\"\n", "length = 28.5\n");
    assert_eq!(
        fault(&bare),
        Fault::WrongKind {
            place: in_a("part", 37, "length"),
            found: "the number 28.5".to_owned(),
            wanted: "a length in double quotes such as \"28 1/2 in\"",
        }
    );
    assert_eq!(
        message(&bare),
        "cannot open the project: line 37: `length` of a [[part]] is the number 28.5, where a \
         length in double quotes such as \"28 1/2 in\" belongs"
    );
    // A table where a string belongs: a part's width is one length.
    assert_eq!(
        message(&golden_with(
            "width = \"70 mm\"\n",
            "width = { suggested = \"70 mm\" }\n"
        )),
        "cannot open the project: line 48: `width` of a [[part]] is a table, where a length in \
         double quotes such as \"28 1/2 in\" belongs"
    );
    assert_eq!(
        message(&golden_with("name = \"Leg\"\n", "name = 5\n")),
        "cannot open the project: line 33: `name` of a [[part]] is the number 5, where text in \
         double quotes belongs"
    );
    assert_eq!(
        message(&golden_with("name = \"Leg\"\n", "name = 2026-12-26\n")),
        "cannot open the project: line 33: `name` of a [[part]] is the date or time \
         2026-12-26, where text in double quotes belongs"
    );
    assert_eq!(
        message(&golden_with("locked = false\n", "locked = \"no\"\n")),
        "cannot open the project: line 29: `locked` of a [[layer]] is the text \"no\", where \
         true or false belongs"
    );
    assert_eq!(
        message(&golden_with(
            "units = \"fractional-inches\"\n",
            "units = [\"millimetres\"]\n"
        )),
        "cannot open the project: line 2: `units` is a list, where a word in double quotes \
         belongs"
    );
    assert_eq!(
        message(&golden_with(
            "at = [\"0 in\", \"0 in\", \"0 in\"]\n",
            "at = \"0 in\"\n"
        )),
        "cannot open the project: line 38: `at` of a [[part]] is the text \"0 in\", where a \
         list of three lengths in double quotes belongs"
    );
    assert_eq!(
        message(&golden_with(
            "lengths = [\"2400 mm\", \"3000 mm\"]\n",
            "lengths = [2400, 3000]\n"
        )),
        "cannot open the project: line 20: `lengths` of a [[stock]] is a list that holds the \
         number 2400, where a list of lengths in double quotes belongs"
    );
    assert_eq!(
        message(&golden_with("width = \"90 mm\"\n", "width = true\n")),
        "cannot open the project: line 17: `width` of a [[stock]] is true, where a length in \
         double quotes, or a table such as { suggested = \"24 in\", most = \"48 in\" } or { \
         least = \"17 mm\", most = \"19 mm\" } belongs"
    );
    // The two ends of a range are lengths in double quotes like any other.
    assert_eq!(
        message(&golden_with(
            "thickness = \"30 mm\"\n",
            "thickness = { least = 30, most = \"31 mm\" }\n"
        )),
        "cannot open the project: line 18: `thickness.least` of a [[stock]] is the number 30, \
         where a length in double quotes such as \"28 1/2 in\" belongs"
    );
    assert_eq!(
        fault(&golden_with(
            "thickness = \"30 mm\"\n",
            "thickness = { least = \"30 mm\", most = [\"31 mm\"] }\n"
        )),
        Fault::WrongKind {
            place: in_a("stock", 18, "thickness.most"),
            found: "a list".to_owned(),
            wanted: "a length in double quotes such as \"28 1/2 in\"",
        }
    );
    assert_eq!(
        message(&golden_with("degrees = \"22.5\" }", "degrees = 22.5 }")),
        "cannot open the project: line 51: `turns.degrees` of a [[part]] is the number 22.5, \
         where an angle in double quotes such as \"22.5\" belongs"
    );
    assert_eq!(
        message(&golden_with(
            "colour = \"#c8aa78\"\n",
            "colour = 0xc8aa78\n"
        )),
        "cannot open the project: line 11: `colour` of a [[species]] is the number 13150840, \
         where a colour in double quotes such as \"#d9b98a\" belongs"
    );
}

/// A stock's side that is written as a small table is one of two kinds,
/// told apart by the key only one of them has: `suggested` for a size each
/// part chooses, `least` for stock that comes within a range. A table with
/// both keys, or with neither, is refused and is not read as the kind it
/// is nearest to: `{ most = "90 mm" }` might be a range with its least
/// forgotten or a free side with its starting size forgotten, and guessing
/// would open a different stock from the one that was meant.
#[test]
fn a_side_written_as_a_table_is_one_kind_or_the_other() {
    let wanted = "a length in double quotes, or a table such as { suggested = \"24 in\", most \
                  = \"48 in\" } or { least = \"17 mm\", most = \"19 mm\" }";
    for (written, found) in [
        (
            "{ most = \"90 mm\" }",
            "a table with neither `suggested` nor `least`",
        ),
        ("{}", "a table with neither `suggested` nor `least`"),
        (
            "{ suggested = \"60 mm\", least = \"50 mm\", most = \"90 mm\" }",
            "a table with both `suggested` and `least`",
        ),
        (
            "{ least = \"50 mm\", suggested = \"60 mm\" }",
            "a table with both `suggested` and `least`",
        ),
    ] {
        assert_eq!(
            fault(&golden_with(
                "width = \"90 mm\"\n",
                &format!("width = {written}\n")
            )),
            Fault::WrongKind {
                place: in_a("stock", 17, "width"),
                found: found.to_owned(),
                wanted,
            },
            "{written}"
        );
    }
    assert_eq!(
        message(&golden_with(
            "thickness = \"30 mm\"\n",
            "thickness = { most = \"30 mm\" }\n"
        )),
        "cannot open the project: line 18: `thickness` of a [[stock]] is a table with neither \
         `suggested` nor `least`, where a length in double quotes, or a table such as { \
         suggested = \"24 in\", most = \"48 in\" } or { least = \"17 mm\", most = \"19 mm\" } \
         belongs"
    );
}

/// Where the layout wants a list of tables or a whole number, the TOML
/// reader's own words are passed on with the line.
#[test]
fn a_table_or_a_number_of_the_wrong_kind_is_refused_with_its_line() {
    let cases = [
        (golden_with("id = 2\n", "id = \"two\"\n"), 42),
        (golden_with("id = 2\n", "id = 2.5\n"), 42),
        (
            golden_with(
                "layer = 1\nlength = \"724 mm\"",
                "layer = true\nlength = \"724 mm\"",
            ),
            46,
        ),
        (
            golden_with(
                "turns = [{ about = \"z\", degrees = \"22.5\" }]",
                "turns = \"z\"",
            ),
            51,
        ),
    ];
    for (text, expected_line) in cases {
        let (line, message) = toml_fault(&text);
        assert_eq!(line, expected_line, "{message}");
        assert!(message.starts_with("invalid type: "), "{message}");
    }
    assert_eq!(
        message(&golden_with("id = 2\n", "id = \"two\"\n")),
        "cannot open the project: line 42, column 6: invalid type: string \"two\", expected a \
         whole number, 0 or more"
    );
    assert_eq!(
        message(&golden_with("id = 2\n", "id = -4\n")),
        "cannot open the project: line 42, column 6: -4 is below zero, and a number here is 0 \
         or more"
    );
}

/// The species, the stock, the layers and the parts are lists of tables,
/// one `[[part]]` each. A single `[part]` makes the parts one table, which
/// the TOML reader would refuse in its own words ("invalid type: map,
/// expected a sequence"). It is refused in Kerf's, with what to write.
#[test]
fn a_list_written_as_one_table_is_refused_with_what_to_write() {
    let layer = golden_with("[[layer]]", "[layer]");
    assert_eq!(
        fault(&layer),
        Fault::NotAList {
            line: 25,
            list: "layer",
            found: "a single table",
        }
    );
    assert_eq!(
        message(&layer),
        "cannot open the project: line 25: `layer` is a single table, and a project's layers are \
         a list of tables: write [[layer]] for each layer"
    );
    assert_eq!(
        message(&golden_with("[[species]]", "[species]")),
        "cannot open the project: line 7: `species` is a single table, and a project's species \
         are a list of tables: write [[species]] for each species"
    );
    assert_eq!(
        message(&golden_with("[[stock]]", "[stock]")),
        "cannot open the project: line 13: `stock` is a single table, and a project's kinds of \
         stock are a list of tables: write [[stock]] for each kind of stock"
    );
    // A file with one part, the Leg, written as a single table.
    let rail = GOLDEN.find("\n[[part]]\nid = 2").unwrap();
    let leg = GOLDEN[..=rail].replace("[[part]]", "[part]");
    assert_eq!(
        message(&leg),
        "cannot open the project: line 31: `part` is a single table, and a project's parts are a \
         list of tables: write [[part]] for each part"
    );
    // A value of another kind where the list belongs, in the file with no
    // parts.
    let parts = GOLDEN.find("\n[[part]]").unwrap();
    assert_eq!(
        fault(&GOLDEN[..=parts].replace(
            "default_species = \"pine\"\n",
            "default_species = \"pine\"\npart = \"Leg\"\n"
        )),
        Fault::NotAList {
            line: 4,
            list: "part",
            found: "text",
        }
    );
}

/// Numbers with more digits than any number type holds: each is an error
/// with a line, and none is a panic.
#[test]
fn very_long_numbers_are_refused_and_do_not_panic() {
    let fifty_nines = "9".repeat(50);
    // A part's number one past what 64 bits hold (2^64 is
    // 18,446,744,073,709,551,616), and far past, refused with the range a
    // number there takes. So are a part's layer and a layer's number.
    for number in ["18446744073709551616", fifty_nines.as_str()] {
        let text = golden_with("id = 2\n", &format!("id = {number}\n"));
        assert_eq!(
            fault(&text),
            Fault::BadNumber {
                place: in_a("part", 42, "id"),
                found: number.to_owned(),
            }
        );
        let text = golden_with(
            "layer = 1\nlength = \"724 mm\"",
            &format!("layer = {number}\nlength = \"724 mm\""),
        );
        assert_eq!(
            fault(&text),
            Fault::BadNumber {
                place: in_a("part", 46, "layer"),
                found: number.to_owned(),
            }
        );
        let text = golden_with(
            "id = 1\nname = \"Frame\"",
            &format!("id = {number}\nname = \"Frame\""),
        );
        assert_eq!(
            fault(&text),
            Fault::BadNumber {
                place: in_a("layer", 26, "id"),
                found: number.to_owned(),
            }
        );
    }
    assert_eq!(
        message(&golden_with("id = 2\n", "id = 18446744073709551616\n")),
        "cannot open the project: line 42: `id` of a [[part]] is 18446744073709551616, and a \
         number here is a whole number from 0 to 18446744073709551615"
    );
    // Such a number where a name belongs.
    let text = golden_with("name = \"Leg\"\n", &format!("name = {fifty_nines}\n"));
    assert_eq!(toml_fault(&text).0, 33);

    // A length too large for 64 bits of nanometres is the length reader's
    // to refuse, with its own words.
    let too_large = golden_with(
        "length = \"28 1/2 in\"\n",
        "length = \"99999999999999999999 mm\"\n",
    );
    assert_eq!(
        fault(&too_large),
        Fault::BadLength {
            place: in_a("part", 37, "length"),
            error: ParseLengthError::TooLarge("99999999999999999999 mm".to_owned()),
        }
    );
    assert_eq!(
        message(&too_large),
        "cannot open the project: line 37: `length` of a [[part]] is not a length: \
         \"99999999999999999999 mm\" is too large"
    );

    // A page of digits is not shown back whole: 60 characters and a mark
    // that there was more.
    let page = format!("{} mm", "1".repeat(5000));
    let text = golden_with(
        "length = \"28 1/2 in\"\n",
        &format!("length = \"{page}\"\n"),
    );
    assert_eq!(
        fault(&text),
        Fault::BadLength {
            place: in_a("part", 37, "length"),
            error: ParseLengthError::BadNumber(format!("{}\u{2026}", "1".repeat(60))),
        }
    );
    // The same for a word and for a colour.
    let text = golden_with(
        "kind = \"softwood\"\n",
        &format!("kind = \"{}\"\n", "w".repeat(5000)),
    );
    assert_eq!(
        fault(&text),
        Fault::NotOneOf {
            place: in_a("species", 10, "kind"),
            found: format!("{}\u{2026}", "w".repeat(60)),
            allowed: &["softwood", "hardwood", "panel"],
        }
    );

    // An angle with too many digits, before and after the point.
    for angle in [fifty_nines.clone(), format!("0.{fifty_nines}")] {
        let text = golden_with("degrees = \"22.5\"", &format!("degrees = \"{angle}\""));
        assert_eq!(
            fault(&text),
            Fault::BadAngle {
                place: in_a("part", 51, "turns.degrees"),
                found: angle,
            }
        );
    }

    // A name of a megabyte is the document's to refuse.
    let text = golden_with(
        "name = \"Leg\"\n",
        &format!("name = \"{}\"\n", "a".repeat(1 << 20)),
    );
    assert!(
        matches!(fault(&text), Fault::Model(ModelError::BadText { .. })),
        "{}",
        message(&text)
    );
}

// ---------------------------------------------------------------------------
// Values that do not read
// ---------------------------------------------------------------------------

#[test]
fn a_word_kerf_does_not_know_is_refused_with_the_words_it_takes() {
    let inches = golden_with("units = \"fractional-inches\"\n", "units = \"inches\"\n");
    assert_eq!(
        fault(&inches),
        Fault::NotOneOf {
            place: at_the_top(2, "units"),
            found: "inches".to_owned(),
            allowed: &["fractional-inches", "decimal-inches", "millimetres"],
        }
    );
    assert_eq!(
        message(&inches),
        "cannot open the project: line 2: `units` is \"inches\", which Kerf does not know: \
         write \"fractional-inches\", \"decimal-inches\" or \"millimetres\""
    );
    assert_eq!(
        message(&golden_with(
            "kind = \"softwood\"\n",
            "kind = \"conifer\"\n"
        )),
        "cannot open the project: line 10: `kind` of a [[species]] is \"conifer\", which Kerf \
         does not know: write \"softwood\", \"hardwood\" or \"panel\""
    );
    assert_eq!(
        message(&golden_with(
            "category = \"dimension\"\n",
            "category = \"lumber\"\n"
        )),
        "cannot open the project: line 16: `category` of a [[stock]] is \"lumber\", which Kerf \
         does not know: write \"board\", \"dimension\", \"timber\", \"hardwood\", \"sheet\" or \
         \"other\""
    );
    assert_eq!(
        message(&golden_with(
            "grain = \"along-length\"\n",
            "grain = \"across\"\n"
        )),
        "cannot open the project: line 21: `grain` of a [[stock]] is \"across\", which Kerf \
         does not know: write \"along-length\" or \"none\""
    );
    // A word is taken as it is written: no capitals.
    assert_eq!(
        message(&golden_with(
            "visibility = \"shown\"\n",
            "visibility = \"Shown\"\n"
        )),
        "cannot open the project: line 28: `visibility` of a [[layer]] is \"Shown\", which \
         Kerf does not know: write \"shown\", \"ghosted\" or \"hidden\""
    );
    assert_eq!(
        message(&golden_with("about = \"z\"", "about = \"up\"")),
        "cannot open the project: line 51: `turns.about` of a [[part]] is \"up\", which Kerf \
         does not know: write \"x\", \"y\" or \"z\""
    );
    assert_eq!(
        message(&golden_with(
            "facing = [\"+x\", \"+y\"]\n",
            "facing = [\"+x\", \"up\"]\n"
        )),
        "cannot open the project: line 39: `facing` of a [[part]] is \"up\", which Kerf does \
         not know: write \"+x\", \"-x\", \"+y\", \"-y\", \"+z\" or \"-z\""
    );
    // A word with a line break in it is shown on one line.
    assert_eq!(
        message(&golden_with(
            "units = \"fractional-inches\"\n",
            "units = \"milli\\nmetres\"\n"
        )),
        "cannot open the project: line 2: `units` is \"milli\\nmetres\", which Kerf does not \
         know: write \"fractional-inches\", \"decimal-inches\" or \"millimetres\""
    );
}

/// The fault in the golden text once its Leg's `length` is `written`.
fn length_fault(written: &str) -> Fault {
    fault(&golden_with(
        "length = \"28 1/2 in\"\n",
        &format!("length = \"{written}\"\n"),
    ))
}

/// A length is read by `kerf-core`'s exact reader, and its reason is passed
/// on with the line.
#[test]
fn text_that_is_not_a_length_is_refused_with_the_reason() {
    let wrong = |error: ParseLengthError| Fault::BadLength {
        place: in_a("part", 37, "length"),
        error,
    };
    assert_eq!(
        length_fault("28 1/2"),
        wrong(ParseLengthError::MissingUnit("28 1/2".to_owned()))
    );
    assert_eq!(
        length_fault("30mm"),
        wrong(ParseLengthError::MissingUnit("30mm".to_owned()))
    );
    assert_eq!(
        length_fault("3 m"),
        wrong(ParseLengthError::UnknownUnit("3 m".to_owned()))
    );
    assert_eq!(
        length_fault("long"),
        wrong(ParseLengthError::MissingUnit("long".to_owned()))
    );
    // 1/3 in is 25,400,000 / 3 nm, which is 8,466,666 and two thirds:
    // between two nanometres.
    assert_eq!(
        length_fault("1/3 in"),
        wrong(ParseLengthError::NotWholeNanometres("1/3 in".to_owned()))
    );
    assert_eq!(
        length_fault("1/0 in"),
        wrong(ParseLengthError::ZeroDenominator("1/0 in".to_owned()))
    );
    // A space at an end, and nothing at all.
    assert!(matches!(length_fault(" 30 mm"), Fault::BadLength { .. }));
    assert!(matches!(length_fault(""), Fault::BadLength { .. }));

    // The message, read once in full.
    assert_eq!(
        message(&golden_with(
            "length = \"28 1/2 in\"\n",
            "length = \"28 1/2\"\n"
        )),
        "cannot open the project: line 37: `length` of a [[part]] is not a length: \"28 1/2\" \
         has no unit: write a number, one space, then \"in\" or \"mm\""
    );

    // Each place a length stands is read the same way.
    assert_eq!(
        fault(&golden_with("width = \"70 mm\"\n", "width = \"70\"\n")),
        Fault::BadLength {
            place: in_a("part", 48, "width"),
            error: ParseLengthError::MissingUnit("70".to_owned()),
        }
    );
    assert_eq!(
        fault(&golden_with(
            "thickness = \"30 mm\"\n",
            "thickness = \"30mm\"\n"
        )),
        Fault::BadLength {
            place: in_a("stock", 18, "thickness"),
            error: ParseLengthError::MissingUnit("30mm".to_owned()),
        }
    );
    assert_eq!(
        fault(&golden_with(
            "lengths = [\"2400 mm\", \"3000 mm\"]\n",
            "lengths = [\"2400 mm\", \"3 m\"]\n"
        )),
        Fault::BadLength {
            place: in_a("stock", 20, "lengths"),
            error: ParseLengthError::UnknownUnit("3 m".to_owned()),
        }
    );
    assert_eq!(
        fault(&golden_with(
            "width = \"90 mm\"\n",
            "width = { suggested = \"90\", most = \"120 mm\" }\n"
        )),
        Fault::BadLength {
            place: in_a("stock", 17, "width.suggested"),
            error: ParseLengthError::MissingUnit("90".to_owned()),
        }
    );
    assert_eq!(
        fault(&golden_with(
            "width = \"90 mm\"\n",
            "width = { suggested = \"90 mm\", most = \"wide\" }\n"
        )),
        Fault::BadLength {
            place: in_a("stock", 17, "width.most"),
            error: ParseLengthError::MissingUnit("wide".to_owned()),
        }
    );
    assert_eq!(
        fault(&golden_with(
            "at = [\"0 in\", \"0 in\", \"0 in\"]\n",
            "at = [\"0 in\", \"left\", \"0 in\"]\n"
        )),
        Fault::BadLength {
            place: in_a("part", 38, "at"),
            error: ParseLengthError::MissingUnit("left".to_owned()),
        }
    );
    // The two ends of a range, each named by its own key.
    assert_eq!(
        fault(&golden_with(
            "thickness = \"30 mm\"\n",
            "thickness = { least = \"thin\", most = \"31 mm\" }\n"
        )),
        Fault::BadLength {
            place: in_a("stock", 18, "thickness.least"),
            error: ParseLengthError::MissingUnit("thin".to_owned()),
        }
    );
    assert_eq!(
        fault(&golden_with(
            "thickness = \"30 mm\"\n",
            "thickness = { least = \"30 mm\", most = \"31\" }\n"
        )),
        Fault::BadLength {
            place: in_a("stock", 18, "thickness.most"),
            error: ParseLengthError::MissingUnit("31".to_owned()),
        }
    );
}

/// A size is never below zero, so a `-` in front of one is refused where it
/// is read, with the line. A place may be on either side of the origin, so
/// the same text reads there.
#[test]
fn a_size_takes_no_sign_and_a_place_does() {
    for (from, to, place) in [
        (
            "length = \"28 1/2 in\"\n",
            "length = \"-28 1/2 in\"\n",
            in_a("part", 37, "length"),
        ),
        (
            "width = \"70 mm\"\n",
            "width = \"-70 mm\"\n",
            in_a("part", 48, "width"),
        ),
        (
            "width = \"90 mm\"\n",
            "width = \"-90 mm\"\n",
            in_a("stock", 17, "width"),
        ),
        (
            "suggested_length = \"600 mm\"\n",
            "suggested_length = \"-600 mm\"\n",
            in_a("stock", 19, "suggested_length"),
        ),
        (
            "lengths = [\"2400 mm\", \"3000 mm\"]\n",
            "lengths = [\"2400 mm\", \"-3000 mm\"]\n",
            in_a("stock", 20, "lengths"),
        ),
        (
            "thickness = \"30 mm\"\n",
            "thickness = { least = \"-30 mm\", most = \"31 mm\" }\n",
            in_a("stock", 18, "thickness.least"),
        ),
        (
            "thickness = \"30 mm\"\n",
            "thickness = { least = \"30 mm\", most = \"-31 mm\" }\n",
            in_a("stock", 18, "thickness.most"),
        ),
    ] {
        let Fault::BadLength { place: found, .. } = fault(&golden_with(from, to)) else {
            panic!("{to:?} was not refused as a length");
        };
        assert_eq!(found, place);
    }
    assert_eq!(
        message(&golden_with(
            "length = \"28 1/2 in\"\n",
            "length = \"-28 1/2 in\"\n"
        )),
        "cannot open the project: line 37: `length` of a [[part]] is not a length: \"-28 1/2 \
         in\" is not a number Kerf can read: write it like 24, 3/4, 1 1/2 or 38.1"
    );

    // -28 1/2 in is -723,900,000 nm.
    let below = from_text(&golden_with(
        "at = [\"0 in\", \"0 in\", \"0 in\"]\n",
        "at = [\"0 in\", \"-28 1/2 in\", \"0 in\"]\n",
    ))
    .unwrap();
    assert_eq!(
        below.part(PartId::new(1)).unwrap().placement.origin.y.nm(),
        -723_900_000
    );
}

#[test]
fn text_that_is_not_a_colour_or_an_angle_is_refused() {
    let red = golden_with("colour = \"#c8aa78\"\n", "colour = \"red\"\n");
    assert_eq!(
        fault(&red),
        Fault::BadColour {
            place: in_a("species", 11, "colour"),
            found: "red".to_owned(),
        }
    );
    assert_eq!(
        message(&red),
        "cannot open the project: line 11: `colour` of a [[species]] is \"red\", which is not a \
         colour: write # and six digits, each 0 to 9 or a to f, such as \"#d9b98a\""
    );
    for colour in ["c8aa78", "#c8aa7", "#c8aa788", "#c8aa7g", "#c8 a78", ""] {
        let text = golden_with(
            "colour = \"#c8aa78\"\n",
            &format!("colour = \"{colour}\"\n"),
        );
        assert!(
            matches!(fault(&text), Fault::BadColour { .. }),
            "{colour:?}"
        );
    }

    let comma = golden_with("degrees = \"22.5\"", "degrees = \"22,5\"");
    assert_eq!(
        fault(&comma),
        Fault::BadAngle {
            place: in_a("part", 51, "turns.degrees"),
            found: "22,5".to_owned(),
        }
    );
    assert_eq!(
        message(&comma),
        "cannot open the project: line 51: `turns.degrees` of a [[part]] is \"22,5\", which is \
         not an angle: write degrees from -360 to 360 with at most six decimal places, such as \
         \"22.5\""
    );
    // Past a whole turn, a seventh decimal place, nothing, a unit, a sign
    // that is not a minus, and a number in another form.
    for angle in [
        "400",
        "360.000001",
        "0.0000001",
        "",
        "22.5 deg",
        "+22.5",
        "2.25e1",
        ".5",
        "22.",
    ] {
        let text = golden_with("degrees = \"22.5\"", &format!("degrees = \"{angle}\""));
        assert!(matches!(fault(&text), Fault::BadAngle { .. }), "{angle:?}");
    }
}

#[test]
fn a_place_takes_three_lengths_and_a_facing_two_directions() {
    let two = golden_with(
        "at = [\"0 in\", \"0 in\", \"0 in\"]\n",
        "at = [\"0 in\", \"0 in\"]\n",
    );
    assert_eq!(
        fault(&two),
        Fault::WrongCount {
            place: in_a("part", 38, "at"),
            things: "lengths",
            found: 2,
            wanted: 3,
        }
    );
    assert_eq!(
        message(&two),
        "cannot open the project: line 38: `at` of a [[part]] holds 2 lengths, and it takes 3"
    );
    assert_eq!(
        message(&golden_with(
            "facing = [\"+x\", \"+y\"]\n",
            "facing = [\"+x\", \"+y\", \"+z\"]\n"
        )),
        "cannot open the project: line 39: `facing` of a [[part]] holds 3 directions, and it \
         takes 2"
    );
    assert_eq!(
        fault(&golden_with("facing = [\"+x\", \"+y\"]\n", "facing = []\n")),
        Fault::WrongCount {
            place: in_a("part", 39, "facing"),
            things: "directions",
            found: 0,
            wanted: 2,
        }
    );
}

/// The part's own X and Y are square to each other, so they cannot both
/// run along the world's x.
#[test]
fn a_facing_along_one_axis_twice_is_refused() {
    let flat = golden_with("facing = [\"+x\", \"+y\"]\n", "facing = [\"+x\", \"-x\"]\n");
    assert_eq!(
        fault(&flat),
        Fault::BadFacing {
            place: in_a("part", 39, "facing"),
            x: "+x".to_owned(),
            y: "-x".to_owned(),
        }
    );
    assert_eq!(
        message(&flat),
        "cannot open the project: line 39: `facing` of a [[part]] is [\"+x\", \"-x\"], and the \
         part's own X and Y cannot both run along one axis of the world: write two directions \
         along different axes, such as [\"+x\", \"+y\"]"
    );
}

// ---------------------------------------------------------------------------
// Values that read, and a document that is not in order
// ---------------------------------------------------------------------------

/// The rule of the document that a text breaks.
pub(super) fn rule_broken(text: &str) -> ModelError {
    match fault(text) {
        Fault::Model(rule) => {
            // The user is told the rule in the document's own words.
            assert_eq!(message(text), format!("cannot open the project: {rule}"));
            rule
        }
        other => panic!("expected a rule of the document to refuse the text, and got {other:?}"),
    }
}

/// A file whose every value reads may still break a rule of the document.
/// It is refused by `Document::new`, with the rule's own words.
#[test]
fn a_file_that_breaks_a_rule_of_the_document_is_refused_with_that_rule() {
    // A part cut from a stock the file does not hold.
    let no_stock = golden_with(
        "name = \"Rail\"\nstock = \"plank\"\n",
        "name = \"Rail\"\nstock = \"beam\"\n",
    );
    assert_eq!(
        rule_broken(&no_stock),
        ModelError::NoSuchStock(StockId::new("beam"))
    );
    assert_eq!(
        message(&no_stock),
        "cannot open the project: the stock \"beam\" is not in the project"
    );

    // Two parts with one number.
    assert_eq!(
        rule_broken(&golden_with("id = 2\n", "id = 1\n")),
        ModelError::DuplicatePart(PartId::new(1))
    );
    // A length of nothing.
    assert!(matches!(
        rule_broken(&golden_with(
            "length = \"28 1/2 in\"\n",
            "length = \"0 in\"\n"
        )),
        ModelError::BadSize { .. }
    ));
    // A usual species that is not in the file.
    assert_eq!(
        rule_broken(&golden_with(
            "default_species = \"pine\"\n",
            "default_species = \"oak\"\n"
        )),
        ModelError::NoSuchSpecies(SpeciesId::new("oak"))
    );
    // A part in a layer that is not there.
    assert_eq!(
        rule_broken(&golden_with(
            "layer = 1\nlength = \"724 mm\"",
            "layer = 9\nlength = \"724 mm\""
        )),
        ModelError::NoSuchLayer(LayerId::new(9))
    );
    // No layer at all.
    assert_eq!(
        rule_broken(concat!(
            "kerf = 2\n",
            "units = \"millimetres\"\n",
            "default_species = \"pine\"\n",
            "\n",
            "[[species]]\n",
            "key = \"pine\"\n",
            "name = \"Pine\"\n",
            "kind = \"softwood\"\n",
            "colour = \"#c8aa78\"\n",
        )),
        ModelError::NoLayers
    );
    // The Leg takes its width from the plank, and the plank no longer
    // settles one.
    assert_eq!(
        rule_broken(&golden_with(
            "width = \"90 mm\"\n",
            "width = { suggested = \"90 mm\" }\n"
        )),
        ModelError::NeedsOwnSize {
            part: PartId::new(1),
            side: Side::Width,
        }
    );
    // A plank that comes from 31 mm down to 30 mm thick: the two ends of
    // its range are the wrong way round.
    let ends_swapped = golden_with(
        "thickness = \"30 mm\"\n",
        "thickness = { least = \"31 mm\", most = \"30 mm\" }\n",
    );
    assert_eq!(
        rule_broken(&ends_swapped),
        ModelError::BadStock {
            stock: StockId::new("plank"),
            fault: "the least it comes at is more than the most",
        }
    );
    assert_eq!(
        message(&ends_swapped),
        "cannot open the project: the stock \"plank\" is not in order: the least it comes at \
         is more than the most"
    );
    // An end of nothing is no size.
    assert!(matches!(
        rule_broken(&golden_with(
            "thickness = \"30 mm\"\n",
            "thickness = { least = \"0 mm\", most = \"30 mm\" }\n"
        )),
        ModelError::BadSize {
            what: "a stock's thickness",
            ..
        }
    ));
    // A name with a space at its end, and one with a line break in it.
    for name in ["Leg ", "Le\\ng"] {
        let text = golden_with("name = \"Leg\"\n", &format!("name = \"{name}\"\n"));
        assert!(
            matches!(rule_broken(&text), ModelError::BadText { .. }),
            "{name:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// Written by hand
// ---------------------------------------------------------------------------

/// What a person may write by hand and Kerf would write otherwise: other
/// line endings, comments, keys and tables in another order, a table on one
/// line, a list over several, the same length in its other spelling, a
/// colour in capitals, an angle the long way round. It all reads, and is
/// written back in Kerf's one form.
#[test]
fn a_file_written_by_hand_in_another_form_reads_and_is_written_in_kerfs() {
    let by_hand = concat!(
        "\u{feff}# My bench.\r\n",
        "units = \"fractional-inches\"   # as the tape reads\r\n",
        "kerf = 2\r\n",
        "default_species = 'pine'\r\n",
        "\r\n",
        "layer = [{ locked = false, visibility = \"shown\", name = \"Frame\", id = 1 }]\r\n",
        "\r\n",
        "[[part]]\r\n",
        "name = \"Leg\"\r\n",
        "id = 1\r\n",
        "layer = 1\r\n",
        "stock = \"plank\"\r\n",
        "species = \"pine\"\r\n",
        // 28.5 x 25.4 = 723.9, so 723.9 mm is 28 1/2 in.
        "length = \"723.9 mm\"\r\n",
        "facing = [\"+x\", \"+y\"]\r\n",
        "at = [\r\n  \"0 in\",\r\n  \"0 mm\",\r\n  \"0.0 in\",\r\n]\r\n",
        "\r\n",
        "[[part]]\r\n",
        "id = 2\r\n",
        "name = \"Rail\"\r\n",
        "stock = \"plank\"\r\n",
        "species = \"pine\"\r\n",
        "layer = 1\r\n",
        "length = \"724.000 mm\"\r\n",
        "width = \"70 mm\"\r\n",
        // 1.5 x 25.4 = 38.1.
        "at = [\"-38.1 mm\", \"100.5 mm\", \"28.5 in\"]\r\n",
        "facing = [\"+z\", \"+x\"]\r\n",
        // 22.5 degrees the long way round: 22.5 - 360 = -337.5.
        "turns = [{ about = \"z\", degrees = \"-337.5\" }]\r\n",
        "\r\n",
        "[[stock]]\r\n",
        "source = \"made up for the tests\"\r\n",
        "species = [\"pine\"]\r\n",
        "grain = \"along-length\"\r\n",
        "lengths = [\"2400 mm\", \"3000 mm\"]\r\n",
        "suggested_length = \"600 mm\"\r\n",
        "thickness = \"30.0 mm\"\r\n",
        "width = \"90 mm\"\r\n",
        "category = \"dimension\"\r\n",
        "name = \"Plank\"\r\n",
        "key = \"plank\"\r\n",
        "\r\n",
        "[[species]]\r\n",
        "colour = \"#C8AA78\"\r\n",
        "kind = \"softwood\"\r\n",
        "name = \"Pine\"\r\n",
        "key = \"pine\"\r\n",
    );
    let document = from_text(by_hand).unwrap();
    assert_eq!(document, golden_document());
    assert_eq!(to_text(&document), GOLDEN);
}

/// A side that comes within a range, written as Kerf writes it, reads as
/// that range and is written back the same. Written by hand with the most
/// first, with a length in its other spelling, or with dotted keys, it
/// reads as the same stock and is written back in Kerf's one form.
///
/// The plank here comes from 30 mm to 31 mm thick. The Leg takes it as it
/// comes, and until the plank is measured that is the least: 30 mm =
/// 30,000,000 nm.
#[test]
fn a_range_written_by_hand_in_another_form_reads_and_is_written_in_kerfs() {
    let kerfs = golden_with(
        "thickness = \"30 mm\"\n",
        "thickness = { least = \"30 mm\", most = \"31 mm\" }\n",
    );
    let document = from_text(&kerfs).unwrap();
    assert_eq!(
        document.stock(&StockId::new("plank")).unwrap().thickness,
        Dimension::Range {
            least: Length::from_nm(30_000_000),
            most: Length::from_nm(31_000_000),
        }
    );
    assert_eq!(
        document.size_of(PartId::new(1)).unwrap().thickness.nm(),
        30_000_000
    );
    assert_eq!(to_text(&document), kerfs);

    for by_hand in [
        "thickness = { most = \"31.0 mm\", least = \"30 mm\" }\n",
        "thickness = {most=\"31 mm\",least=\"30.000 mm\"}\n",
        "thickness.least = \"30 mm\"\nthickness.most = \"31 mm\"\n",
    ] {
        let read = from_text(&golden_with("thickness = \"30 mm\"\n", by_hand)).unwrap();
        assert_eq!(read, document, "{by_hand}");
        assert_eq!(to_text(&read), kerfs, "{by_hand}");
    }
}

/// A turn that is a whole number of quarter turns is folded into the
/// facing, as `kerf-core` keeps it, so the file is written without it. A
/// quarter turn about Z sends the part's X from +x to +y and its Y from +y
/// to -x.
#[test]
fn a_quarter_turn_written_as_a_turn_is_folded_into_the_facing() {
    let text = golden_with(
        "facing = [\"+x\", \"+y\"]\n",
        "facing = [\"+x\", \"+y\"]\nturns = [{ about = \"z\", degrees = \"90\" }]\n",
    );
    let document = from_text(&text).unwrap();
    let leg = document.part(PartId::new(1)).unwrap();
    assert_eq!(
        leg.placement.orientation.as_square(),
        Some(Square::new(Direction::plus(Axis::Y), Direction::minus(Axis::X)).unwrap())
    );
    assert_eq!(
        to_text(&document),
        golden_with("facing = [\"+x\", \"+y\"]\n", "facing = [\"+y\", \"-x\"]\n")
    );
}

// ---------------------------------------------------------------------------
// Damage
// ---------------------------------------------------------------------------

/// Whatever is thrown at the reader, it answers with a document or an error
/// and does not panic: the golden text cut short at every byte, and with
/// every byte in turn replaced by one that is likely to hurt.
#[test]
fn a_damaged_file_is_refused_and_never_panics() {
    // The golden text is ASCII, so every byte is a place it can be cut.
    assert!(GOLDEN.is_ascii());
    let mut opened = Vec::new();
    for cut in 0..GOLDEN.len() {
        if from_text(&GOLDEN[..cut]).is_ok() {
            opened.push(cut);
        }
    }
    // A file cut short between two tables is a smaller project, and it
    // opens: after the layer (no parts yet), after the Leg, and after the
    // Rail's `facing` (the Rail then stands square). Each of those opens
    // with or without the line break before the cut, and the first two with
    // the blank line as well. The last cut loses only the line break that
    // ends the file. Nothing else opens.
    let after = |line: &str| GOLDEN.find(line).unwrap() + line.len();
    let layer = after("locked = false");
    let leg = after("facing = [\"+x\", \"+y\"]");
    let rail = after("facing = [\"+z\", \"+x\"]");
    assert_eq!(
        opened,
        [
            layer,
            layer + 1,
            layer + 2,
            leg,
            leg + 1,
            leg + 2,
            rail,
            rail + 1,
            GOLDEN.len() - 1
        ]
    );

    for at in 0..GOLDEN.len() {
        for byte in [
            "\"", "\\", "[", "}", "=", "\n", "9", "-", "#", "\u{0}", "\u{e9}",
        ] {
            let mut damaged = String::with_capacity(GOLDEN.len() + 2);
            damaged.push_str(&GOLDEN[..at]);
            damaged.push_str(byte);
            damaged.push_str(&GOLDEN[at + 1..]);
            // Either answer is fine. A panic is not.
            let _ = from_text(&damaged);
        }
    }
}
