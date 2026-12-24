// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The schema test: the rules every stock data file must meet
//! (`docs/adr/0006-stock-data-sources.md`).
//!
//! Each rule is shown to catch its fault. A test takes a small made-up file
//! that is sound, changes one thing in it, and requires the one error that
//! names that fault. A rule with no such test could be broken and nobody
//! would see.
//!
//! The made-up file stands for no real stock. Its sizes are whole inches
//! chosen for the arithmetic, and its source does not exist. The only sizes
//! read from a standard are in `data/softwood.toml`, and the tests at the
//! end of this file read them from there.

// The helpers below are not `#[test]` functions, so clippy.toml's exemption
// for tests does not reach them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_catalog::{Catalog, CatalogError, Entry, Measure, Side};
use kerf_core::{Length, ParseLengthError};

/// A sound file: one source, a thickness row, a width row, and one stock
/// entry that names them.
///
/// 1 in is 25.4 mm and 2 in is 50.8 mm, both exact, so the two printed
/// values of each row agree with nothing to spare.
const SOUND: &str = r#"
schema = 1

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
key = "stick-thick"
side = "thickness"
measures = "minimum dressed size, dry"
inch = "1 in"
mm = "25.4 mm"
cite.source = "TEST 1"
cite.table = "Table A"
cite.page = 3
cite.row = "first row"

[[size]]
key = "stick-wide"
side = "width"
measures = "minimum dressed size, dry"
inch = "2 in"
mm = "50.8 mm"
cite.source = "TEST 1"
cite.table = "Table B"
cite.page = 9
cite.row = "second row"

[[stock]]
name = "stick"
thickness = "stick-thick"
width = "stick-wide"
"#;

/// `SOUND` with `old` replaced by `new`, once, at its first place after the
/// text `after`. Fails if `old` is not there, so a test cannot pass because
/// its fault was never planted.
fn changed(after: &str, old: &str, new: &str) -> String {
    let start = SOUND
        .find(after)
        .unwrap_or_else(|| panic!("the sound file does not hold {after:?}"));
    let (head, tail) = SOUND.split_at(start);
    assert!(
        tail.contains(old),
        "the sound file does not hold {old:?} after {after:?}"
    );
    format!("{head}{}", tail.replacen(old, new, 1))
}

/// The error for `SOUND` with one line changed.
fn fault(after: &str, old: &str, new: &str) -> CatalogError {
    error(&changed(after, old, new))
}

/// The error for `SOUND` with one whole line taken out.
fn fault_without(after: &str, line: &str) -> CatalogError {
    fault(after, &format!("{line}\n"), "")
}

fn error(text: &str) -> CatalogError {
    Catalog::from_toml_str(text).unwrap_err()
}

fn size(key: &str) -> Entry {
    Entry::Size(key.to_owned())
}

fn source(designation: &str) -> Entry {
    Entry::Source(designation.to_owned())
}

fn stock(name: &str) -> Entry {
    Entry::Stock(name.to_owned())
}

/// Where the two rows start, for `fault`.
const THICK: &str = "key = \"stick-thick\"";
const WIDE: &str = "key = \"stick-wide\"";

// ---------------------------------------------------------------------------
// The sound file
// ---------------------------------------------------------------------------

/// Every test below changes one thing in `SOUND`. That only proves a rule if
/// `SOUND` itself passes them all.
///
/// 1 in = 25,400,000 nm; 2 in = 2 x 25,400,000 = 50,800,000 nm.
#[test]
fn the_made_up_file_is_sound() {
    let catalog = Catalog::from_toml_str(SOUND).unwrap();

    let stick = catalog.stock("stick").unwrap();
    assert_eq!(stick.name(), "stick");
    assert_eq!(stick.thickness(), Length::from_nm(25_400_000));
    assert_eq!(stick.width(), Length::from_nm(50_800_000));

    let thickness = stick.thickness_row();
    assert_eq!(thickness.key(), "stick-thick");
    assert_eq!(thickness.side(), Side::Thickness);
    assert_eq!(thickness.measures(), Measure::MinimumDressedDry);
    assert_eq!(thickness.length(), stick.thickness());
    assert_eq!(thickness.citation().source(), "TEST 1");
    assert_eq!(thickness.citation().table(), "Table A");
    assert_eq!(thickness.citation().page(), 3);
    assert_eq!(thickness.citation().row(), "first row");

    let width = stick.width_row();
    assert_eq!(width.key(), "stick-wide");
    assert_eq!(width.side(), Side::Width);
    assert_eq!(width.length(), stick.width());
    assert_eq!(width.citation().table(), "Table B");
    assert_eq!(width.citation().page(), 9);

    assert_eq!(catalog.sources().len(), 1);
    let cited = catalog.source(thickness.citation().source()).unwrap();
    assert_eq!(cited.designation(), "TEST 1");
    assert_eq!(cited.title(), "A made-up table of sizes");
    assert_eq!(cited.publisher(), "Nobody");
    assert_eq!(cited.edition(), "First");
    assert_eq!(cited.date(), "June 2000");
    assert_eq!(cited.address(), "https://example.invalid/test-1");
    assert_eq!(cited.retrieved(), "2000-06-01");
    assert_eq!(
        cited.sha256(),
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
    );
    assert_eq!(cited.pages(), 9);

    assert!(catalog.stock("plank").is_none());
    assert!(catalog.source("TEST 2").is_none());
}

// ---------------------------------------------------------------------------
// Citations
// ---------------------------------------------------------------------------

/// The rule the crate exists for: no size without a place it was read from.
#[test]
fn a_size_with_no_citation_is_refused() {
    let four_lines = "cite.source = \"TEST 1\"\ncite.table = \"Table A\"\ncite.page = 3\ncite.row = \"first row\"\n";
    // With the citation left out, and with one that is there and says
    // nothing.
    for instead in ["", "cite = {}\n"] {
        assert_eq!(
            fault(THICK, four_lines, instead),
            CatalogError::NoCitation {
                size: "stick-thick".to_owned()
            },
            "{instead:?}"
        );
    }
}

#[test]
fn a_citation_must_name_a_source_that_is_in_the_file() {
    assert_eq!(
        fault(WIDE, "cite.source = \"TEST 1\"", "cite.source = \"TEST 2\""),
        CatalogError::UnknownSource {
            size: "stick-wide".to_owned(),
            designation: "TEST 2".to_owned(),
        }
    );
}

/// The source has 9 pages, so page 9 is the last one that can be cited
/// (`SOUND` does), and pages 10 and 0 do not exist.
#[test]
fn a_cited_page_must_be_one_the_source_has() {
    for page in [10, 0] {
        assert_eq!(
            fault(WIDE, "cite.page = 9", &format!("cite.page = {page}")),
            CatalogError::NoSuchPage {
                size: "stick-wide".to_owned(),
                designation: "TEST 1".to_owned(),
                page,
                pages: 9,
            }
        );
    }
}

#[test]
fn a_citation_needs_a_table() {
    let missing = CatalogError::Missing {
        entry: size("stick-thick"),
        field: "cite.table",
    };
    assert_eq!(fault_without(THICK, "cite.table = \"Table A\""), missing);
    // An empty one is no better.
    assert_eq!(
        fault(THICK, "cite.table = \"Table A\"", "cite.table = \" \""),
        missing
    );
}

#[test]
fn a_citation_needs_a_source_a_page_and_a_row() {
    for (line, field) in [
        ("cite.source = \"TEST 1\"", "cite.source"),
        ("cite.page = 3", "cite.page"),
        ("cite.row = \"first row\"", "cite.row"),
    ] {
        assert_eq!(
            fault_without(THICK, line),
            CatalogError::Missing {
                entry: size("stick-thick"),
                field,
            },
            "{line}"
        );
    }
}

// ---------------------------------------------------------------------------
// Sources
// ---------------------------------------------------------------------------

/// A source is recorded with all nine of its fields, so that a later edition
/// or a replaced file is noticed.
#[test]
fn a_source_needs_every_one_of_its_fields() {
    for (line, field) in [
        ("title = \"A made-up table of sizes\"", "title"),
        ("publisher = \"Nobody\"", "publisher"),
        ("edition = \"First\"", "edition"),
        ("date = \"June 2000\"", "date"),
        ("address = \"https://example.invalid/test-1\"", "address"),
        ("retrieved = 2000-06-01", "retrieved"),
        (
            "sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"",
            "sha256",
        ),
        ("pages = 9", "pages"),
    ] {
        assert_eq!(
            fault_without("", line),
            CatalogError::Missing {
                entry: source("TEST 1"),
                field,
            },
            "{line}"
        );
    }

    // Without its designation a source has no name to report, so the error
    // says which one it is by counting.
    assert_eq!(
        fault_without("", "designation = \"TEST 1\""),
        CatalogError::Missing {
            entry: Entry::Unnamed {
                list: "source",
                position: 1,
            },
            field: "designation",
        }
    );

    // A field that is there and empty is missing too.
    assert_eq!(
        fault("", "edition = \"First\"", "edition = \"\""),
        CatalogError::Missing {
            entry: source("TEST 1"),
            field: "edition",
        }
    );
}

/// SHA-256 printed in hex is 64 digits. One short, one long, one with a
/// letter that is not a hex digit, one that is not a checksum at all, and
/// one in capitals: `sha256sum` prints small letters, and a checksum with
/// two spellings would one day be compared and found different.
#[test]
fn a_checksum_is_64_hex_digits() {
    let sound = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    assert_eq!(sound.len(), 64);
    let faulty = [
        sound[..63].to_owned(),
        format!("{sound}0"),
        sound.replacen('f', "g", 1),
        "see the download page".to_owned(),
        sound.to_uppercase(),
    ];
    for bad in faulty {
        assert_eq!(
            fault("", sound, &bad),
            CatalogError::BadChecksum {
                designation: "TEST 1".to_owned(),
                found: bad,
            }
        );
    }
}

/// The day a source was retrieved is a TOML date: no quotes, no time.
#[test]
fn the_day_retrieved_is_a_date() {
    for (written, found) in [
        ("\"2000-06-01\"", "\"2000-06-01\""),
        ("\"last June\"", "\"last June\""),
        ("2000-06-01T12:00:00", "2000-06-01T12:00:00"),
        ("12:00:00", "12:00:00"),
        ("2000", "2000"),
    ] {
        assert_eq!(
            fault(
                "",
                "retrieved = 2000-06-01",
                &format!("retrieved = {written}")
            ),
            CatalogError::NotADay {
                designation: "TEST 1".to_owned(),
                found: found.to_owned(),
            },
            "{written}"
        );
    }
}

/// A page count of zero would let no page be cited at all.
#[test]
fn a_source_has_at_least_one_page() {
    assert_eq!(
        fault("", "pages = 9", "pages = 0"),
        CatalogError::NoPages {
            designation: "TEST 1".to_owned()
        }
    );
}

// ---------------------------------------------------------------------------
// Sizes
// ---------------------------------------------------------------------------

/// Sizes are read by `kerf-core`'s parser and by nothing else, so what it
/// refuses, the catalogue refuses, with the parser's own reason.
#[test]
fn a_size_the_length_parser_rejects_is_refused() {
    let refused = |text: &str, reason: ParseLengthError| {
        assert_eq!(
            fault(THICK, "inch = \"1 in\"", &format!("inch = \"{text}\"")),
            CatalogError::BadLength {
                size: "stick-thick".to_owned(),
                field: "inch",
                error: reason,
            },
            "{text}"
        );
    };
    // No unit.
    refused("1", ParseLengthError::MissingUnit("1".to_owned()));
    // The printed table's hyphen is not Kerf's syntax: `1-1/2` is written
    // `1 1/2 in`.
    refused(
        "1-1/2 in",
        ParseLengthError::BadNumber("1-1/2 in".to_owned()),
    );
    // 25,400,000 / 3 nm is not a whole number.
    refused(
        "1/3 in",
        ParseLengthError::NotWholeNanometres("1/3 in".to_owned()),
    );
    refused("1 ft", ParseLengthError::UnknownUnit("1 ft".to_owned()));

    // The millimetre value goes through the same parser.
    assert_eq!(
        fault(THICK, "mm = \"25.4 mm\"", "mm = \"25,4 mm\""),
        CatalogError::BadLength {
            size: "stick-thick".to_owned(),
            field: "mm",
            error: ParseLengthError::BadNumber("25,4 mm".to_owned()),
        }
    );
}

/// A size typed as a bare number is not a length at all. TOML's own reader
/// refuses it, and the message shows the line.
#[test]
fn a_size_typed_as_a_bare_number_is_refused() {
    let CatalogError::Toml { message } = fault(THICK, "inch = \"1 in\"", "inch = 1.0") else {
        panic!("expected the file to be refused as it is read");
    };
    assert!(message.contains("inch = 1.0"), "{message}");
    assert!(message.contains("expected a string"), "{message}");
}

/// Each of the two printed values is in its own unit. The parser reads both
/// units, so without this rule the millimetre figure could be typed twice
/// and the inch value never looked at.
#[test]
fn each_printed_size_is_in_its_own_unit() {
    assert_eq!(
        fault(THICK, "inch = \"1 in\"", "inch = \"25.4 mm\""),
        CatalogError::WrongUnit {
            size: "stick-thick".to_owned(),
            field: "inch",
            found: "25.4 mm".to_owned(),
        }
    );
    assert_eq!(
        fault(THICK, "mm = \"25.4 mm\"", "mm = \"1 in\""),
        CatalogError::WrongUnit {
            size: "stick-thick".to_owned(),
            field: "mm",
            found: "1 in".to_owned(),
        }
    );
}

/// One 1/64 in is 25,400,000 / 64 = 396,875 nm.
///
/// 1/10 in is 2,540,000 nm, which the parser accepts, and
/// 2,540,000 / 396,875 = 6.4: not on the grid. The millimetre figure is the
/// one a table would print for it (2.54 rounds to 2.5), so the grid is the
/// only rule broken.
#[test]
fn an_inch_size_must_be_a_whole_number_of_sixty_fourths() {
    let off_grid = changed(THICK, "inch = \"1 in\"", "inch = \"1/10 in\"").replacen(
        "mm = \"25.4 mm\"",
        "mm = \"2.5 mm\"",
        1,
    );
    assert_eq!(
        error(&off_grid),
        CatalogError::OffInchGrid {
            size: "stick-thick".to_owned(),
            found: "1/10 in".to_owned(),
        }
    );

    // 1/64 in itself, and 63/64 in, are on it. 0.396875 mm prints as 0.4,
    // and 63 x 0.396875 = 25.003125 mm prints as 25.0.
    for (inch, mm) in [("1/64 in", "0.4 mm"), ("63/64 in", "25.0 mm")] {
        let on_grid = changed(THICK, "inch = \"1 in\"", &format!("inch = \"{inch}\"")).replacen(
            "mm = \"25.4 mm\"",
            &format!("mm = \"{mm}\""),
            1,
        );
        assert!(Catalog::from_toml_str(&on_grid).is_ok(), "{inch}");
    }
}

/// The inch value and the millimetre value are typed separately, so a slip
/// in either shows as a disagreement. The table rounds millimetres to
/// 0.1 mm, which moves a value by at most 0.05 mm = 50,000 nm.
#[test]
fn the_two_printed_sizes_must_agree_within_the_tables_rounding() {
    // A mistyped fraction: 1 1/4 in where the table says 1 in.
    // 1 1/4 in = 31,750,000 nm; 25.4 mm = 25,400,000 nm; 6,350,000 apart.
    assert_eq!(
        fault(THICK, "inch = \"1 in\"", "inch = \"1 1/4 in\""),
        CatalogError::PrintedSizesDisagree {
            size: "stick-thick".to_owned(),
            inch: "1 1/4 in".to_owned(),
            mm: "25.4 mm".to_owned(),
            apart: Length::from_nm(6_350_000),
        }
    );
    // A mistyped millimetre figure: 52.8 for 50.8.
    // 2 in = 50,800,000 nm; 52.8 mm = 52,800,000 nm; 2,000,000 apart.
    assert_eq!(
        fault(WIDE, "mm = \"50.8 mm\"", "mm = \"52.8 mm\""),
        CatalogError::PrintedSizesDisagree {
            size: "stick-wide".to_owned(),
            inch: "2 in".to_owned(),
            mm: "52.8 mm".to_owned(),
            apart: Length::from_nm(2_000_000),
        }
    );

    // The edge of the rule. 1/4 in = 6,350,000 nm = 6.35 mm, which lies
    // exactly half way between 6.3 and 6.4. Either may be printed, and both
    // are 50,000 nm away. One nanometre more is too far.
    let quarter = |mm: &str| {
        let text = changed(THICK, "inch = \"1 in\"", "inch = \"1/4 in\"").replacen(
            "mm = \"25.4 mm\"",
            &format!("mm = \"{mm}\""),
            1,
        );
        Catalog::from_toml_str(&text)
    };
    assert!(quarter("6.3 mm").is_ok());
    assert!(quarter("6.4 mm").is_ok());
    assert!(quarter("6.35 mm").is_ok());
    assert_eq!(
        quarter("6.400001 mm").unwrap_err(),
        CatalogError::PrintedSizesDisagree {
            size: "stick-thick".to_owned(),
            inch: "1/4 in".to_owned(),
            mm: "6.400001 mm".to_owned(),
            apart: Length::from_nm(50_001),
        }
    );
    assert_eq!(
        quarter("6.299999 mm").unwrap_err(),
        CatalogError::PrintedSizesDisagree {
            size: "stick-thick".to_owned(),
            inch: "1/4 in".to_owned(),
            mm: "6.299999 mm".to_owned(),
            apart: Length::from_nm(50_001),
        }
    );
}

#[test]
fn a_size_of_zero_is_refused() {
    let nothing = changed(THICK, "inch = \"1 in\"", "inch = \"0 in\"").replacen(
        "mm = \"25.4 mm\"",
        "mm = \"0.0 mm\"",
        1,
    );
    assert_eq!(
        error(&nothing),
        CatalogError::ZeroSize {
            size: "stick-thick".to_owned()
        }
    );
}

/// A row says which side it measures and what kind of size it is, in words
/// from a short list.
#[test]
fn a_row_says_what_it_measures_in_known_words() {
    assert_eq!(
        fault(THICK, "side = \"thickness\"", "side = \"depth\""),
        CatalogError::NotOneOf {
            entry: size("stick-thick"),
            field: "side",
            found: "depth".to_owned(),
            allowed: "\"thickness\" or \"width\"",
        }
    );
    assert_eq!(
        fault(
            THICK,
            "measures = \"minimum dressed size, dry\"",
            "measures = \"actual\""
        ),
        CatalogError::NotOneOf {
            entry: size("stick-thick"),
            field: "measures",
            found: "actual".to_owned(),
            allowed: "\"minimum dressed size, dry\"",
        }
    );
}

#[test]
fn a_size_row_needs_every_one_of_its_fields() {
    for (line, field) in [
        ("side = \"thickness\"", "side"),
        ("measures = \"minimum dressed size, dry\"", "measures"),
        ("inch = \"1 in\"", "inch"),
        ("mm = \"25.4 mm\"", "mm"),
    ] {
        assert_eq!(
            fault_without(THICK, line),
            CatalogError::Missing {
                entry: size("stick-thick"),
                field,
            },
            "{line}"
        );
    }
    // The second row in the file has no key to be named by.
    assert_eq!(
        fault_without("", "key = \"stick-wide\""),
        CatalogError::Missing {
            entry: Entry::Unnamed {
                list: "size",
                position: 2,
            },
            field: "key",
        }
    );
}

// ---------------------------------------------------------------------------
// Stock
// ---------------------------------------------------------------------------

#[test]
fn a_stock_entry_must_name_rows_that_exist() {
    assert_eq!(
        fault(
            "",
            "thickness = \"stick-thick\"",
            "thickness = \"stick-thin\""
        ),
        CatalogError::UnknownSize {
            stock: "stick".to_owned(),
            side: Side::Thickness,
            key: "stick-thin".to_owned(),
        }
    );
    assert_eq!(
        fault("", "width = \"stick-wide\"", "width = \"\""),
        CatalogError::Missing {
            entry: stock("stick"),
            field: "width",
        }
    );
}

/// A stock entry holds no numbers. A size written where a row key belongs
/// would be a size with no source.
#[test]
fn a_stock_entry_holds_row_keys_and_never_a_number() {
    for written in [
        "1.0",
        "1",
        // A length in quotes is still a size, not the key of a row.
        "\"1 in\"",
        "\"25.4 mm\"",
        // Nothing else that is not text is a key either.
        "true",
    ] {
        assert_eq!(
            fault(
                "",
                "thickness = \"stick-thick\"",
                &format!("thickness = {written}")
            ),
            CatalogError::NotARowKey {
                stock: "stick".to_owned(),
                side: Side::Thickness,
                found: written.to_owned(),
            },
            "{written}"
        );
    }
    assert_eq!(
        fault("", "width = \"stick-wide\"", "width = 2"),
        CatalogError::NotARowKey {
            stock: "stick".to_owned(),
            side: Side::Width,
            found: "2".to_owned(),
        }
    );

    // A row whose key reads as a size cannot be named, so giving a row such
    // a key is no way round the rule.
    let key_like_a_size = changed("", "key = \"stick-thick\"", "key = \"1 in\"").replacen(
        "thickness = \"stick-thick\"",
        "thickness = \"1 in\"",
        1,
    );
    assert_eq!(
        error(&key_like_a_size),
        CatalogError::NotARowKey {
            stock: "stick".to_owned(),
            side: Side::Thickness,
            found: "\"1 in\"".to_owned(),
        }
    );
}

/// Thickness and width swapped is the mistake that would turn every part
/// cut from the stock on its side.
#[test]
fn a_thickness_cannot_name_a_width_row_or_the_other_way_round() {
    assert_eq!(
        fault(
            "",
            "thickness = \"stick-thick\"",
            "thickness = \"stick-wide\""
        ),
        CatalogError::WrongSide {
            stock: "stick".to_owned(),
            side: Side::Thickness,
            key: "stick-wide".to_owned(),
        }
    );
    assert_eq!(
        fault("", "width = \"stick-wide\"", "width = \"stick-thick\""),
        CatalogError::WrongSide {
            stock: "stick".to_owned(),
            side: Side::Width,
            key: "stick-thick".to_owned(),
        }
    );
}

#[test]
fn a_stock_entry_needs_a_name_a_thickness_and_a_width() {
    assert_eq!(
        fault_without("", "thickness = \"stick-thick\""),
        CatalogError::Missing {
            entry: stock("stick"),
            field: "thickness",
        }
    );
    assert_eq!(
        fault_without("", "width = \"stick-wide\""),
        CatalogError::Missing {
            entry: stock("stick"),
            field: "width",
        }
    );
    assert_eq!(
        fault_without("", "name = \"stick\""),
        CatalogError::Missing {
            entry: Entry::Unnamed {
                list: "stock",
                position: 1,
            },
            field: "name",
        }
    );
}

// ---------------------------------------------------------------------------
// Duplicates
// ---------------------------------------------------------------------------

#[test]
fn a_row_key_is_used_once() {
    assert_eq!(
        fault("", "key = \"stick-wide\"", "key = \"stick-thick\""),
        CatalogError::Duplicate {
            entry: size("stick-thick")
        }
    );
}

#[test]
fn a_stock_name_is_used_once() {
    let twice = format!(
        "{SOUND}\n[[stock]]\nname = \"stick\"\nthickness = \"stick-thick\"\nwidth = \"stick-wide\"\n"
    );
    assert_eq!(
        error(&twice),
        CatalogError::Duplicate {
            entry: stock("stick")
        }
    );
}

#[test]
fn a_source_designation_is_used_once() {
    let twice = format!(
        "{SOUND}\n[[source]]\ndesignation = \"TEST 1\"\ntitle = \"Another\"\n\
         publisher = \"Nobody\"\nedition = \"Second\"\ndate = \"July 2001\"\n\
         address = \"https://example.invalid/test-1b\"\nretrieved = 2001-07-01\n\
         sha256 = \"fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210\"\npages = 4\n"
    );
    assert_eq!(
        error(&twice),
        CatalogError::Duplicate {
            entry: source("TEST 1")
        }
    );
}

// ---------------------------------------------------------------------------
// The schema version and unknown fields
// ---------------------------------------------------------------------------

#[test]
fn an_unknown_schema_version_is_refused() {
    assert_eq!(
        fault("", "schema = 1", "schema = 2"),
        CatalogError::UnknownSchema {
            found: "2".to_owned()
        }
    );
    assert_eq!(
        fault("", "schema = 1", "schema = 0"),
        CatalogError::UnknownSchema {
            found: "0".to_owned()
        }
    );
    // The version is a whole number, not text.
    assert_eq!(
        fault("", "schema = 1", "schema = \"1\""),
        CatalogError::UnknownSchema {
            found: "\"1\"".to_owned()
        }
    );
    assert_eq!(fault_without("", "schema = 1"), CatalogError::NoSchema);
}

/// A file from a later Kerf will hold fields this one does not know. The
/// answer must be "this is schema 2", not a complaint about the first new
/// field.
#[test]
fn a_newer_file_is_refused_for_its_version_not_for_its_new_fields() {
    let newer = changed("", "schema = 1", "schema = 2").replacen(
        "name = \"stick\"",
        "name = \"stick\"\nspecies = [\"pine\"]",
        1,
    );
    assert_eq!(
        error(&newer),
        CatalogError::UnknownSchema {
            found: "2".to_owned()
        }
    );
}

/// A misspelt field must not be skipped in silence: the value its author
/// meant to give would be missing, or worse, a default would stand in.
#[test]
fn an_unknown_field_is_refused() {
    let unknown = |after: &str, old: &str, new: &str, word: &str| {
        let CatalogError::Toml { message } = fault(after, old, new) else {
            panic!("expected {word:?} to be refused as the file is read");
        };
        assert!(
            message.contains(&format!("unknown field `{word}`")),
            "{message}"
        );
    };
    // In a source, a size row, a citation, a stock entry, and at the top.
    unknown("", "edition = \"First\"", "editon = \"First\"", "editon");
    unknown(THICK, "inch = \"1 in\"", "inches = \"1 in\"", "inches");
    unknown(THICK, "cite.page = 3", "cite.pg = 3", "pg");
    unknown(
        "",
        "width = \"stick-wide\"",
        "width = \"stick-wide\"\nlength = \"stick-long\"",
        "length",
    );
    unknown("", "[[stock]]", "[[stocks]]", "stocks");
    // The field nobody may add: the size in nanometres, typed a second time.
    unknown(
        THICK,
        "inch = \"1 in\"",
        "inch = \"1 in\"\nnm = 25400000",
        "nm",
    );
}

#[test]
fn text_that_is_not_toml_is_refused() {
    for text in ["", "schema = ", "[[size]", "schema = 1\nschema = 1\n"] {
        match Catalog::from_toml_str(text) {
            Err(CatalogError::Toml { .. } | CatalogError::NoSchema) => {}
            other => panic!("{text:?} gave {other:?}"),
        }
    }
}

// ---------------------------------------------------------------------------
// What an error says
// ---------------------------------------------------------------------------

/// Each message names the entry and says what to do about it.
#[test]
fn a_message_names_the_entry_and_the_fault() {
    assert_eq!(
        CatalogError::NoCitation {
            size: "stick-thick".to_owned()
        }
        .to_string(),
        "size row `stick-thick` has no citation: every size needs `cite.source`, `cite.table`, \
         `cite.page` and `cite.row`, which say where it was read"
    );
    assert_eq!(
        CatalogError::Missing {
            entry: source("TEST 1"),
            field: "edition",
        }
        .to_string(),
        "source `TEST 1` has no `edition`, or it is empty"
    );
    assert_eq!(
        CatalogError::Missing {
            entry: Entry::Unnamed {
                list: "size",
                position: 2,
            },
            field: "key",
        }
        .to_string(),
        "[[size]] entry number 2 has no `key`, or it is empty"
    );
    assert_eq!(
        fault(WIDE, "cite.page = 9", "cite.page = 10").to_string(),
        "size row `stick-wide` cites page 10 of `TEST 1`, which has pages 1 to 9"
    );
    assert_eq!(
        fault(THICK, "inch = \"1 in\"", "inch = \"1 1/4 in\"").to_string(),
        "size row `stick-thick`: `inch` is \"1 1/4 in\" and `mm` is \"25.4 mm\", which are \
         6350000 nm apart. The printed table rounds to 0.1 mm, so they may differ by \
         50000 nm at most: one of the two was mistyped"
    );
    assert_eq!(
        fault(
            "",
            "thickness = \"stick-thick\"",
            "thickness = \"stick-wide\""
        )
        .to_string(),
        "stock `stick`: `thickness` names the size row `stick-wide`, which measures a width. \
         Thickness and width may have been swapped"
    );
    assert_eq!(
        fault("", "thickness = \"stick-thick\"", "thickness = 1.5").to_string(),
        "stock `stick`: `thickness` is 1.5, where the key of a size row belongs. A stock \
         entry holds no sizes of its own: put the size in a [[size]] row with its citation, \
         and write that row's key here"
    );
    assert_eq!(
        fault(THICK, "inch = \"1 in\"", "inch = \"1-1/4 in\"").to_string(),
        "size row `stick-thick`: `inch` is not a length: \"1-1/4 in\" is not a number Kerf can \
         read: write it like 24, 3/4, 1 1/2 or 38.1"
    );
    assert_eq!(
        fault("", "schema = 1", "schema = 2").to_string(),
        "the stock data file says `schema = 2`, and this version of Kerf reads only `schema = 1`"
    );
}

// ---------------------------------------------------------------------------
// The built-in catalogue
// ---------------------------------------------------------------------------

/// Loading runs every rule above over `data/softwood.toml`, so this one
/// line is the schema test of the real data.
#[test]
fn the_built_in_catalogue_meets_every_rule() {
    Catalog::builtin().unwrap();
}

/// The sizes of a 2x4, worked out by hand from the inch values of its two
/// rows. One inch is 25,400,000 nm, so half an inch is 12,700,000 nm.
///
///   thickness  1 1/2 in x 25,400,000 nm
///              = 25,400,000 + 12,700,000 = 38,100,000 nm
///   width      3 1/2 in x 25,400,000 nm
///              = 76,200,000 + 12,700,000 = 88,900,000 nm
///
/// In this crate the two numbers are written in this test and nowhere else:
/// not in the data file, which holds what the table prints, and not in the
/// loader.
#[test]
fn the_2x4_is_38_100_000_nm_thick_and_88_900_000_nm_wide() {
    let catalog = Catalog::builtin().unwrap();
    let two_by_four = catalog.stock("2x4").unwrap();

    assert_eq!(two_by_four.thickness(), Length::from_nm(38_100_000));
    assert_eq!(two_by_four.width(), Length::from_nm(88_900_000));
    // Each size is the length of the row it came from.
    assert_eq!(
        two_by_four.thickness_row().length(),
        two_by_four.thickness()
    );
    assert_eq!(two_by_four.width_row().length(), two_by_four.width());
}

/// Each size of the 2x4 leads back to a row of a table on a page of a
/// source that the file records.
#[test]
fn the_2x4s_sizes_lead_back_to_the_printed_table() {
    let catalog = Catalog::builtin().unwrap();
    let two_by_four = catalog.stock("2x4").unwrap();

    for (row, side) in [
        (two_by_four.thickness_row(), Side::Thickness),
        (two_by_four.width_row(), Side::Width),
    ] {
        assert_eq!(row.side(), side);
        assert_eq!(row.measures(), Measure::MinimumDressedDry);

        let citation = row.citation();
        assert_eq!(citation.source(), "PS 20-25");
        assert_eq!(citation.table(), "Table 3");
        assert_eq!(citation.page(), 15);
        assert!(!citation.row().is_empty());

        let cited = catalog.source(citation.source()).unwrap();
        assert_eq!(cited.title(), "American Softwood Lumber Standard");
        assert!(citation.page() <= cited.pages());
    }
    assert_ne!(
        two_by_four.thickness_row().key(),
        two_by_four.width_row().key()
    );
}

/// Milestone 0 holds one source. Its record is typed here a second time, so
/// that a slip in the data file's copy shows. The checksum is the one
/// `sha256sum` printed for the file that was read, and the page count the
/// one `pdfinfo` printed.
#[test]
fn the_built_in_catalogue_holds_one_source() {
    let catalog = Catalog::builtin().unwrap();
    let [only] = catalog.sources() else {
        panic!("expected one source, found {}", catalog.sources().len());
    };
    assert_eq!(only.designation(), "PS 20-25");
    assert_eq!(only.title(), "American Softwood Lumber Standard");
    assert_eq!(
        only.publisher(),
        "U.S. Department of Commerce, National Institute of Standards and Technology"
    );
    assert_eq!(only.edition(), "PS 20-25");
    assert_eq!(only.date(), "January 2025");
    assert_eq!(
        only.address(),
        "https://www.nist.gov/document/ps-20-25-final"
    );
    assert_eq!(only.retrieved(), "2026-12-23");
    assert_eq!(
        only.sha256(),
        "8868066272130bf7a6621b7fda6f9539bf2e26e57975f2c6c00489b6613f51ca"
    );
    assert_eq!(only.pages(), 44);
}
