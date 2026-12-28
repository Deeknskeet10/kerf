// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What format 3 added: the saw, and the rough thickness of a stock
//! (`docs/adr/0010-the-project-file.md`, 2026-12-27).
//!
//! - The settings hold `saw_kerf` and `allow_saw_kerf`, always, straight
//!   after `default_species`.
//! - A `[[stock]]` holds `rough_thickness` straight after `thickness`, and
//!   only where the stock has one.
//! - A file of format 2 has neither. It opens with the saw a new project
//!   starts with, and its stock has no rough thickness. A file of format 2
//!   that holds one of the new keys was not written by any Kerf, and is
//!   refused for it.
//!
//! The kept file of format 2, the sample workbench, is opened in
//! `joints.rs`, beside the one of format 1.

use kerf_core::{
    Category, Command, Dimension, Document, Grain, Length, ModelError, ParseLengthError, Saw,
    SpeciesId, Stock, StockId, Units,
};
use kerf_io::{Fault, Place, from_text, to_text};

use super::refused::{fault, in_a, message};
use super::{DEFAULT_SAW, GOLDEN, golden_document, in_format, mm, oak, pine, plank};

fn at_the_top(line: usize, key: &'static str) -> Place {
    Place {
        line,
        list: None,
        key: key.into(),
    }
}

/// [`GOLDEN`] with `from`, which it holds exactly once, replaced by `to`.
fn golden_with(from: &str, to: &str) -> String {
    assert_eq!(GOLDEN.matches(from).count(), 1, "{from:?}");
    GOLDEN.replacen(from, to, 1)
}

// ---------------------------------------------------------------------------
// The saw
// ---------------------------------------------------------------------------

/// 1/8 in is 25,400,000 / 8 = 3,175,000 nm, on the 1/64 in grid, so it is
/// written in inches.
#[test]
fn a_new_project_writes_its_saw_straight_after_the_default_species() {
    let lines: Vec<&str> = GOLDEN.lines().collect();
    assert_eq!(lines[0], "kerf = 4");
    assert_eq!(lines[2], "default_species = \"pine\"");
    assert_eq!(lines[3], "saw_kerf = \"1/8 in\"");
    assert_eq!(lines[4], "allow_saw_kerf = true");
    let document = golden_document();
    assert_eq!(
        document.saw(),
        Saw {
            kerf: Length::from_nm(3_175_000),
            allow_kerf: true,
        }
    );
    assert_eq!(to_text(&document), GOLDEN);
}

/// A saw set by its command is written as these two lines, and read back
/// as itself. 3 mm is 3,000,000 nm, which is not on the 1/64 in grid
/// (396,875 nm), so it is written in millimetres; and the switch is off.
#[test]
fn a_metric_kerf_that_is_not_allowed_for_is_kept_as_it_is() {
    let mut document = golden_document();
    let saw = Saw {
        kerf: mm(3),
        allow_kerf: false,
    };
    document.apply(Command::SetSaw(saw)).unwrap();
    let text = golden_with(DEFAULT_SAW, "saw_kerf = \"3 mm\"\nallow_saw_kerf = false\n");

    assert_eq!(to_text(&document), text);
    let opened = from_text(&text).unwrap();
    assert_eq!(opened.saw(), saw);
    assert_eq!(opened, document);
    assert_eq!(to_text(&opened), text);
}

/// The two ends of what a kerf may be, nothing and 1 in, both open.
#[test]
fn a_kerf_of_nothing_and_of_one_inch_open() {
    for (written, kerf) in [("0 in", Length::ZERO), ("1 in", Saw::WIDEST)] {
        let text = golden_with(
            "saw_kerf = \"1/8 in\"",
            &format!("saw_kerf = \"{written}\""),
        );
        let opened = from_text(&text).unwrap();
        assert_eq!(opened.saw().kerf, kerf, "{written}");
        assert_eq!(to_text(&opened), text, "{written}");
    }
}

/// A kerf below nothing or above 1 in is refused by the model's own rule,
/// in its words, with the line of the kerf. -1 mm is read as a length here,
/// sign and all, so that the user is told what a kerf may be and not only
/// that a size is never below zero.
#[test]
fn a_kerf_the_model_refuses_is_refused_with_its_line() {
    for (written, kerf) in [
        ("-1 mm", Length::from_nm(-1_000_000)),
        ("2 in", Length::from_nm(50_800_000)),
    ] {
        let text = golden_with(
            "saw_kerf = \"1/8 in\"",
            &format!("saw_kerf = \"{written}\""),
        );
        assert_eq!(
            fault(&text),
            Fault::Rule {
                place: at_the_top(4, "saw_kerf"),
                rule: ModelError::BadKerf(kerf),
            },
            "{written}"
        );
    }
    assert_eq!(
        message(&golden_with(
            "saw_kerf = \"1/8 in\"",
            "saw_kerf = \"-1 mm\""
        )),
        "cannot open the project: line 4: `saw_kerf`: a saw's kerf must be nothing or more and \
         at most 1 in, and -1 mm is not"
    );
}

#[test]
fn a_kerf_must_be_a_length_and_the_switch_true_or_false() {
    assert_eq!(
        fault(&golden_with("saw_kerf = \"1/8 in\"", "saw_kerf = 3")),
        Fault::WrongKind {
            place: at_the_top(4, "saw_kerf"),
            found: "the number 3".to_owned(),
            wanted: "a length in double quotes such as \"28 1/2 in\"",
        }
    );
    assert_eq!(
        fault(&golden_with("saw_kerf = \"1/8 in\"", "saw_kerf = \"thin\"")),
        Fault::BadLength {
            place: at_the_top(4, "saw_kerf"),
            error: ParseLengthError::MissingUnit("thin".to_owned()),
        }
    );
    assert_eq!(
        fault(&golden_with(
            "allow_saw_kerf = true",
            "allow_saw_kerf = \"yes\""
        )),
        Fault::WrongKind {
            place: at_the_top(5, "allow_saw_kerf"),
            found: "the text \"yes\"".to_owned(),
            wanted: "true or false",
        }
    );
}

/// A file of format 3 always holds both lines, so one that lacks either
/// is not taken to mean the saw a new project starts with.
#[test]
fn a_file_of_format_3_without_its_saw_is_refused() {
    for (line, key) in [
        ("saw_kerf = \"1/8 in\"\n", "saw_kerf"),
        ("allow_saw_kerf = true\n", "allow_saw_kerf"),
    ] {
        assert_eq!(
            fault(&golden_with(line, "")),
            Fault::Missing {
                place: at_the_top(1, key),
            },
            "{key}"
        );
    }
}

// ---------------------------------------------------------------------------
// The rough thickness of a stock
// ---------------------------------------------------------------------------

/// A made-up board in the manner of hardwood: drawn 13/16 in thick, sold
/// and counted 1 in thick, its width the part's own. The sizes are made up
/// for the test and are no catalogue's.
///
/// 13/16 in = 13 x 1,587,500 = 20,637,500 nm and 1 in = 25,400,000 nm, both
/// on the 1/64 in grid; 6 in = 152,400,000 nm.
fn board() -> Stock {
    Stock {
        id: StockId::new("board"),
        name: "Board".to_owned(),
        category: Category::Hardwood,
        width: Dimension::Free {
            suggested: Length::from_nm(152_400_000),
            most: None,
        },
        thickness: Dimension::Fixed(Length::from_nm(20_637_500)),
        suggested_length: mm(600),
        lengths: Vec::new(),
        grain: Grain::AlongLength,
        species: vec![SpeciesId::new("oak")],
        source: "made up for the tests".to_owned(),
        rough_thickness: Some(Length::from_nm(25_400_000)),
    }
}

/// The board, as its `[[stock]]` must be written: `rough_thickness` straight
/// after `thickness`.
const BOARD: &str = r#"
[[stock]]
key = "board"
name = "Board"
category = "hardwood"
width = { suggested = "6 in" }
thickness = "13/16 in"
rough_thickness = "1 in"
suggested_length = "600 mm"
lengths = []
grain = "along-length"
species = ["oak"]
source = "made up for the tests"
"#;

/// A project of oak with the board in it, and the text it is written as.
///
/// The `[[stock]]` of the board starts on line 13: lines 1 to 5 are the
/// settings, line 6 is blank, the oak's `[[species]]` is lines 7 to 11,
/// line 12 is blank. Its `key` is on line 14, `name` on 15, `category` on
/// 16, `width` on 17, `thickness` on 18 and `rough_thickness` on 19.
fn with_board(stock: &Stock) -> (Document, String) {
    let mut document = Document::empty(Units::FractionalInches, oak(), "Layer 1").unwrap();
    document
        .apply(Command::AddStock {
            stock: stock.clone(),
            at: 0,
        })
        .unwrap();
    let text = to_text(&document);
    (document, text)
}

#[test]
fn a_rough_thickness_is_written_straight_after_the_thickness_and_read_back() {
    let (document, text) = with_board(&board());
    assert!(text.contains(BOARD), "{text}");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[12], "[[stock]]");
    // Line n is at place n - 1.
    assert_eq!(lines[17], "thickness = \"13/16 in\"");
    assert_eq!(lines[18], "rough_thickness = \"1 in\"");

    let opened = from_text(&text).unwrap();
    assert_eq!(opened, document);
    assert_eq!(
        opened
            .stock(&StockId::new("board"))
            .unwrap()
            .rough_thickness,
        Some(Length::from_nm(25_400_000))
    );
    assert_eq!(to_text(&opened), text);
}

/// A stock with no rough thickness has no such line: the plank of the
/// golden text has none.
#[test]
fn a_stock_without_a_rough_thickness_has_no_line_for_it() {
    assert_eq!(plank(&["pine"]).rough_thickness, None);
    assert!(!GOLDEN.contains("rough_thickness"));
    let (_, text) = with_board(&Stock {
        rough_thickness: None,
        ..board()
    });
    assert!(!text.contains("rough_thickness"), "{text}");
    assert_eq!(pine().id, SpeciesId::new("pine"));
}

/// `kerf-core`'s rule: a stock is not thinner before it is surfaced than
/// after. 3/4 in = 19,050,000 nm and 1/2 in = 12,700,000 nm are both less
/// than 13/16 in = 20,637,500 nm. The refusal names the line of
/// `rough_thickness`, 19 (see [`with_board`]), and the rule names the
/// stock.
#[test]
fn a_rough_thickness_thinner_than_the_stock_is_refused() {
    let (_, text) = with_board(&board());
    for thinner in ["3/4 in", "1/2 in"] {
        let changed = text.replacen(
            "rough_thickness = \"1 in\"",
            &format!("rough_thickness = \"{thinner}\""),
            1,
        );
        let refused = fault(&changed);
        assert_eq!(
            refused,
            Fault::Rule {
                place: in_a("stock", 19, "rough_thickness"),
                rule: ModelError::BadStock {
                    stock: StockId::new("board"),
                    fault: "its rough thickness is less than the thickness it comes at",
                },
            },
            "{thinner}"
        );
        assert_eq!(
            refused.to_string(),
            "line 19: `rough_thickness` of a [[stock]]: the stock \"board\" is not in order: \
             its rough thickness is less than the thickness it comes at"
        );
    }
}

/// A rough thickness of nothing breaks the rule that every size is more
/// than nothing. The rule does not say whose size it is, so the refusal
/// names the stock with the line, 19.
#[test]
fn a_rough_thickness_of_nothing_is_refused_with_its_line_and_stock() {
    let (_, text) = with_board(&board());
    let changed = text.replacen(
        "rough_thickness = \"1 in\"",
        "rough_thickness = \"0 in\"",
        1,
    );
    let refused = fault(&changed);
    assert_eq!(
        refused,
        Fault::StockRule {
            place: in_a("stock", 19, "rough_thickness"),
            stock: StockId::new("board"),
            rule: ModelError::BadSize {
                what: "a stock's rough thickness",
                size: Length::ZERO,
            },
        }
    );
    let said = refused.to_string();
    assert!(
        said.starts_with(
            "line 19: `rough_thickness` of a [[stock]], the stock \"board\": a stock's rough \
             thickness must be more than nothing"
        ),
        "{said}"
    );
}

#[test]
fn a_rough_thickness_must_be_a_length() {
    let (_, text) = with_board(&board());
    for (written, error) in [
        (
            "\"thick\"",
            Fault::BadLength {
                place: in_a("stock", 19, "rough_thickness"),
                error: ParseLengthError::MissingUnit("thick".to_owned()),
            },
        ),
        (
            "1",
            Fault::WrongKind {
                place: in_a("stock", 19, "rough_thickness"),
                found: "the number 1".to_owned(),
                wanted: "a length in double quotes such as \"28 1/2 in\"",
            },
        ),
    ] {
        let changed = text.replacen(
            "rough_thickness = \"1 in\"",
            &format!("rough_thickness = {written}"),
            1,
        );
        assert_eq!(fault(&changed), error, "{written}");
    }
}

// ---------------------------------------------------------------------------
// A file of format 2
// ---------------------------------------------------------------------------

/// A file of format 2 has no saw, and opens with the one a new project
/// starts with. Nothing else it holds changed: written again, it is the
/// file of format 3 with the saw's two lines.
#[test]
fn a_file_of_format_2_opens_with_the_saw_a_new_project_starts_with() {
    let opened = from_text(&in_format(GOLDEN, 2)).unwrap();
    assert_eq!(opened.saw(), Saw::default());
    assert_eq!(opened, golden_document());
    assert_eq!(to_text(&opened), GOLDEN);
}

/// The stock of a file of format 2 is the project's own copy, and has no
/// rough thickness, though a catalogue of today would give hardwood one.
#[test]
fn the_stock_of_a_file_of_format_2_keeps_no_rough_thickness() {
    let (_, text) = with_board(&Stock {
        rough_thickness: None,
        ..board()
    });
    let old = text
        .replacen(DEFAULT_SAW, "", 1)
        .replacen("kerf = 4\n", "kerf = 2\n", 1);
    let opened = from_text(&old).unwrap();
    assert_eq!(
        opened
            .stock(&StockId::new("board"))
            .unwrap()
            .rough_thickness,
        None
    );
}

/// No Kerf of format 2 wrote a saw or a rough thickness, so a file that
/// says it is of format 2 and holds one was put together by hand or by a
/// merge. It is refused for the key, which names the format it came with,
/// and is not opened as if its first line had said `kerf = 3`. The same
/// holds for a file of format 1.
#[test]
fn a_file_of_an_older_format_with_a_key_of_format_3_is_refused() {
    for number in ["kerf = 2\n", "kerf = 1\n"] {
        let old =
            golden_with(DEFAULT_SAW, "allow_saw_kerf = true\n").replacen("kerf = 4\n", number, 1);
        assert_eq!(
            fault(&old),
            Fault::CameLater {
                place: at_the_top(4, "allow_saw_kerf"),
                format: 3,
            },
            "{number}"
        );
    }
    let old =
        golden_with(DEFAULT_SAW, "saw_kerf = \"1/8 in\"\n").replacen("kerf = 4\n", "kerf = 2\n", 1);
    assert_eq!(
        message(&old),
        "cannot open the project: line 4: `saw_kerf` came with format 3, and the file's `kerf` \
         line says it is older: a file that holds it starts with `kerf = 3`"
    );

    let (_, text) = with_board(&board());
    let old = text
        .replacen(DEFAULT_SAW, "", 1)
        .replacen("kerf = 4\n", "kerf = 2\n", 1);
    // Two lines fewer above it: the rough thickness is on line 17.
    assert_eq!(
        fault(&old),
        Fault::CameLater {
            place: in_a("stock", 17, "rough_thickness"),
            format: 3,
        }
    );
    assert_eq!(
        message(&old),
        "cannot open the project: line 17: `rough_thickness` of a [[stock]] came with format 3, \
         and the file's `kerf` line says it is older: a file that holds it starts with `kerf = 3`"
    );
}
