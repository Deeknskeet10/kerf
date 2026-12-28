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
//! The made-up file stands for no real stock. Its sizes are chosen for the
//! arithmetic, and its source does not exist. The sizes read from real
//! sources are in the `data` folder, and `builtin.rs` tests those.
//!
//! What only several files together can break is tested beside the code
//! that puts files together, in `src/load.rs`.

// The helpers below are not `#[test]` functions, so clippy.toml's exemption
// for tests does not reach them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_catalog::{Catalog, CatalogError, Disagreement, Entry, Extent, Measure};
use kerf_core::{
    Category, Colour, Dimension, Grain, Length, ModelError, ParseLengthError, SpeciesId,
    SpeciesKind, StockId, TextFault,
};

/// A sound file with one of everything a file can hold.
///
/// - `stick`: a thickness and a width as printed, inches counting, and a
///   range of lengths.
/// - `panel`: a thickness printed as a least and a most, millimetres
///   counting; a width that is the part's own, up to the panel's; and the
///   panel's one length.
/// - `post`: both sizes worked out by a rule, so much off the nominal size.
/// - `plank`: a width that is the part's own, with no most, and a rough
///   thickness it is sold and counted by.
///
/// The printed pairs, each within its rounding:
///
///   1 in = 25.4 mm and 2 in = 50.8 mm, both exact
///   12.5 mm = 12,500,000 nm; 0.492 in = 0.492 x 25,400,000 = 12,496,800 nm;
///     3,200 apart, and three places of an inch allow 12,700
///   14.0 mm = 14,000,000 nm; 0.551 in = 13,995,400 nm; 4,600 apart
///   40 in = 1016 mm, printed 1020: 4 mm apart, rounded to 10 mm
///   80 in = 2032 mm, printed 2030: 2 mm apart, rounded to 10 mm
///   1/2 in = 12.7 mm, exact
///   1 1/4 in = 1.25 x 25.4 = 31.75 mm, exact
///   4 ft = 1.2192 m, printed 1.2; 8 ft = 2.4384 m, printed 2.4;
///     2 ft = 0.6096 m, printed 0.6: each within 0.05 m
const SOUND: &str = r#"
schema = 3
default_species = "deal"

[new_part]
length = "10 in"
free_width = "4 in"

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
record = "inch"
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
record = "inch"
cite.source = "TEST 1"
cite.table = "Table B"
cite.page = 9
cite.row = "second row"

[[size]]
key = "panel-thick"
side = "thickness"
measures = "minimum thickness, sanded panel"
mm = "12.5 mm"
inch = "0.492 in"
most.mm = "14.0 mm"
most.inch = "0.551 in"
record = "mm"
cite.source = "TEST 1"
cite.table = "Table C"
cite.page = 4
cite.row = "third row"

[[size]]
key = "panel-wide"
side = "width"
measures = "panel size the grades are written for"
inch = "40 in"
mm = "1020 mm"
record = "inch"
check_rounded_to = "10 mm"
cite.source = "TEST 1"
cite.table = "Section D"
cite.page = 5
cite.row = "fourth row"

[[size]]
key = "panel-long"
side = "length"
measures = "panel size the grades are written for"
inch = "80 in"
mm = "2030 mm"
record = "inch"
check_rounded_to = "10 mm"
cite.source = "TEST 1"
cite.table = "Section D"
cite.page = 5
cite.row = "fifth row"

[[size]]
key = "post-thick"
side = "thickness"
measures = "minimum dressed size, the same green or dry"
nominal = "6 in"
off.inch = "1/2 in"
off.mm = "12.7 mm"
off.from = "5 in"
off.to = "7 in"
record = "inch"
cite.source = "TEST 1"
cite.table = "Table E"
cite.page = 6
cite.row = "sixth row"

[[size]]
key = "post-wide"
side = "width"
measures = "minimum dressed size, the same green or dry"
nominal = "7 in"
off.inch = "1/2 in"
off.mm = "12.7 mm"
off.from = "5 in"
off.to = "7 in"
record = "inch"
cite.source = "TEST 1"
cite.table = "Table E"
cite.page = 6
cite.row = "seventh row"

[[size]]
key = "plank-rough"
side = "thickness"
measures = "standard thickness, rough"
inch = "1 1/4 in"
mm = "31.75 mm"
record = "inch"
cite.source = "TEST 1"
cite.table = "Table A"
cite.page = 3
cite.row = "ninth row"

[[lengths]]
key = "stick-lengths"
measures = "lengths often found in retail yards"
feet.from = "4 ft"
feet.to = "8 ft"
feet.step = "2 ft"
metric.from = "1.2 m"
metric.to = "2.4 m"
metric.step = "0.6 m"
cite.source = "TEST 1"
cite.table = "Section F"
cite.page = 7
cite.row = "eighth row"

[[stock]]
id = "stick"
name = "Stick"
category = "dimension"
grain = "along length"
thickness = "stick-thick"
width = "stick-wide"
lengths = "stick-lengths"
species = ["deal"]

[[stock]]
id = "panel"
name = "Panel"
category = "sheet"
grain = "none"
thickness = "panel-thick"
width = { free = true, most = "panel-wide" }
lengths = "panel-long"
species = ["ply", "deal"]

[[stock]]
id = "post"
name = "Post"
category = "timber"
grain = "along length"
thickness = "post-thick"
width = "post-wide"

[[stock]]
id = "plank"
name = "Plank"
category = "hardwood"
grain = "along length"
thickness = "stick-thick"
rough_thickness = "plank-rough"
width = { free = true }

[[species]]
key = "deal"
name = "Deal"
kind = "softwood"
colour = [230, 200, 150]

[[species]]
key = "ply"
name = "Ply"
kind = "panel"
colour = [220, 180, 120]
"#;

/// `SOUND` with `old` replaced by `new`, once, at its first place after the
/// text `after`. Fails if `old` is not there, so a test cannot pass because
/// its fault was never planted.
fn changed(after: &str, old: &str, new: &str) -> String {
    changed_in(SOUND, after, old, new)
}

/// The same for any text, so that a test can change two things.
fn changed_in(text: &str, after: &str, old: &str, new: &str) -> String {
    let start = text
        .find(after)
        .unwrap_or_else(|| panic!("the file does not hold {after:?}"));
    let (head, tail) = text.split_at(start);
    assert!(
        tail.contains(old),
        "the file does not hold {old:?} after {after:?}"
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

fn loaded(text: &str) -> Catalog {
    Catalog::from_toml_str(text).unwrap()
}

fn size(key: &str) -> Entry {
    Entry::Size(key.to_owned())
}

fn lengths(key: &str) -> Entry {
    Entry::Lengths(key.to_owned())
}

fn source(designation: &str) -> Entry {
    Entry::Source(designation.to_owned())
}

fn stock(id: &str) -> Entry {
    Entry::Stock(id.to_owned())
}

fn species(key: &str) -> Entry {
    Entry::Species(key.to_owned())
}

fn nm(length: Length) -> i64 {
    length.nm()
}

/// The entry and the wording of a refusal for values that are each sound
/// and do not fit together.
fn out_of_order(error: CatalogError) -> (Entry, &'static str) {
    match error {
        CatalogError::NotInOrder { entry, fault } => (entry, fault),
        other => panic!("expected values that do not fit together, found {other:?}"),
    }
}

/// The details of a refusal for two printed values that do not agree.
fn disagreement(error: CatalogError) -> Disagreement {
    match error {
        CatalogError::PrintedSizesDisagree(found) => *found,
        other => panic!("expected two printed sizes that disagree, found {other:?}"),
    }
}

/// The entry and the reader's message of a refusal by the TOML reader.
fn unread(error: CatalogError) -> (Option<Entry>, String) {
    match error {
        CatalogError::Toml { entry, message } => (entry, message),
        other => panic!("expected the file to be refused as it is read, found {other:?}"),
    }
}

/// Where each entry starts, for `fault`.
const THICK: &str = "key = \"stick-thick\"";
const WIDE: &str = "key = \"stick-wide\"";
const PANEL_THICK: &str = "key = \"panel-thick\"";
const PANEL_WIDE: &str = "key = \"panel-wide\"";
const POST_THICK: &str = "key = \"post-thick\"";
const RUN: &str = "key = \"stick-lengths\"";
const STICK: &str = "id = \"stick\"";
const PANEL: &str = "id = \"panel\"";
const PLANK: &str = "id = \"plank\"";
const DEAL: &str = "key = \"deal\"";

// ---------------------------------------------------------------------------
// The sound file
// ---------------------------------------------------------------------------

/// Every test below changes one thing in `SOUND`. That only proves a rule if
/// `SOUND` itself passes them all.
///
/// The stick, from its inch values:
///   1 in = 25,400,000 nm; 2 in = 2 x 25,400,000 = 50,800,000 nm
///   lengths 4, 6 and 8 ft, at 304,800,000 nm a foot:
///     1,219,200,000; 1,828,800,000; 2,438,400,000
///   a new part starts 10 in long: 254,000,000 nm
#[test]
fn the_made_up_file_is_sound_and_the_stick_is_as_printed() {
    let catalog = loaded(SOUND);
    let id = StockId::new("stick");
    let stick = catalog.stock(&id).unwrap();

    assert_eq!(stick.name, "Stick");
    assert_eq!(stick.category, Category::Dimension);
    assert_eq!(stick.grain, Grain::AlongLength);
    assert_eq!(
        stick.thickness,
        Dimension::Fixed(Length::from_nm(25_400_000))
    );
    assert_eq!(stick.width, Dimension::Fixed(Length::from_nm(50_800_000)));
    assert_eq!(nm(stick.suggested_length), 254_000_000);
    assert_eq!(
        stick.lengths.iter().copied().map(nm).collect::<Vec<_>>(),
        [1_219_200_000, 1_828_800_000, 2_438_400_000]
    );
    assert_eq!(stick.species, [SpeciesId::new("deal")]);
    assert_eq!(
        stick.source,
        "TEST 1, Table A, page 3: minimum dressed size, dry. TEST 1, Table B, page 9: minimum \
         dressed size, dry. TEST 1, Section F, page 7: lengths often found in retail yards."
    );

    let rows = catalog.rows_of(&id).unwrap();
    let thickness = rows.thickness();
    assert_eq!(thickness.key(), "stick-thick");
    assert_eq!(thickness.extent(), Extent::Thickness);
    assert_eq!(thickness.measures(), Measure::MinimumDressedDry);
    assert_eq!(nm(thickness.length()), 25_400_000);
    assert_eq!(thickness.most(), None);
    assert_eq!(thickness.rule(), None);
    assert_eq!(thickness.citation().source(), "TEST 1");
    assert_eq!(thickness.citation().table(), "Table A");
    assert_eq!(thickness.citation().page(), 3);
    assert_eq!(thickness.citation().row(), "first row");

    let width = rows.width().unwrap();
    assert_eq!(width.key(), "stick-wide");
    assert_eq!(width.extent(), Extent::Width);
    assert_eq!(nm(width.length()), 50_800_000);
    assert_eq!(width.citation().table(), "Table B");
    assert_eq!(width.citation().page(), 9);

    assert!(rows.length().is_none());
    let run = rows.lengths().unwrap();
    assert_eq!(run.key(), "stick-lengths");
    assert_eq!(run.measures(), Measure::RetailYardLengths);
    assert_eq!(nm(run.from()), 1_219_200_000);
    assert_eq!(nm(run.to()), 2_438_400_000);
    // 2 ft = 2 x 304,800,000.
    assert_eq!(nm(run.step()), 609_600_000);
    assert_eq!(run.citation().table(), "Section F");
    assert_eq!(run.citation().row(), "eighth row");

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

    assert!(catalog.stock(&StockId::new("slat")).is_none());
    assert!(catalog.rows_of(&StockId::new("slat")).is_none());
    assert!(catalog.source("TEST 2").is_none());
}

/// The panel: its millimetres count, it comes within a range of thickness,
/// its width is the part's own up to the panel's, and it has the one
/// length.
///
///   thickness  the row prints a least and a most, so the panel comes
///              anywhere from 12.5 mm = 12,500,000 nm to 14.0 mm =
///              14,000,000 nm, and is not one fixed size
///   width      a new part starts 4 in wide = 101,600,000 nm; the panel is
///              40 in = 40 x 25,400,000 = 1,016,000,000 nm
///   length     80 in = 80 x 25,400,000 = 2,032,000,000 nm
///
/// What it says of itself is a citation in a woodworker's words: that the
/// thickness lies between two limits and is to be measured, with no figure,
/// and the size of the sheet. 40 in and 80 in are not whole feet (40 / 12
/// and 80 / 12 leave 4 and 8 over), so they are said in inches.
#[test]
fn the_made_up_panel_leaves_its_width_to_the_part() {
    let catalog = loaded(SOUND);
    let id = StockId::new("panel");
    let panel = catalog.stock(&id).unwrap();

    assert_eq!(panel.category, Category::Sheet);
    assert_eq!(panel.grain, Grain::None);
    assert_eq!(
        panel.thickness,
        Dimension::Range {
            least: Length::from_nm(12_500_000),
            most: Length::from_nm(14_000_000),
        }
    );
    assert_eq!(
        panel.width,
        Dimension::Free {
            suggested: Length::from_nm(101_600_000),
            most: Some(Length::from_nm(1_016_000_000)),
        }
    );
    assert_eq!(panel.lengths, [Length::from_nm(2_032_000_000)]);
    assert_eq!(
        panel.species,
        [SpeciesId::new("ply"), SpeciesId::new("deal")]
    );
    assert_eq!(
        panel.source,
        "TEST 1, Table C, page 4: the thinnest and the thickest a sanded panel may be, so \
         measure your sheet. TEST 1, Section D, page 5: a 40 in by 80 in sheet."
    );

    let rows = catalog.rows_of(&id).unwrap();
    assert_eq!(rows.thickness().most().map(nm), Some(14_000_000));
    assert_eq!(rows.width().unwrap().key(), "panel-wide");
    assert_eq!(rows.length().unwrap().key(), "panel-long");
    assert_eq!(rows.length().unwrap().extent(), Extent::Length);
    assert!(rows.lengths().is_none());

    // The plank's width is the part's own with no most, and no row stands
    // behind it. It has no lengths and lists no species.
    let id = StockId::new("plank");
    let plank = catalog.stock(&id).unwrap();
    assert_eq!(
        plank.width,
        Dimension::Free {
            suggested: Length::from_nm(101_600_000),
            most: None,
        }
    );
    assert!(plank.lengths.is_empty());
    assert!(plank.species.is_empty());
    assert!(catalog.rows_of(&id).unwrap().width().is_none());
}

/// The post: each size is its nominal size less what the row takes off.
///
///   thickness  6 in - 1/2 in = 152,400,000 - 12,700,000 = 139,700,000 nm
///   width      7 in - 1/2 in = 177,800,000 - 12,700,000 = 165,100,000 nm
///
/// Its rows measure a timber, whose size is the same green or dry. The line
/// says so for each row, never calls the post "dry", and ends with what a
/// buyer of timbers should know, said once though two rows give rise to it.
#[test]
fn the_made_up_post_is_worked_out_by_its_rows_rule() {
    let catalog = loaded(SOUND);
    let id = StockId::new("post");
    let post = catalog.stock(&id).unwrap();
    assert_eq!(
        post.thickness,
        Dimension::Fixed(Length::from_nm(139_700_000))
    );
    assert_eq!(post.width, Dimension::Fixed(Length::from_nm(165_100_000)));
    assert_eq!(
        post.source,
        "TEST 1, Table E, page 6: minimum dressed size, the same green or dry (nominal 6 in less \
         1/2 in). TEST 1, Table E, page 6: minimum dressed size, the same green or dry (nominal \
         7 in less 1/2 in). Timbers are often sold green."
    );

    let rows = catalog.rows_of(&id).unwrap();
    let rule = rows.thickness().rule().unwrap();
    assert_eq!(nm(rule.nominal()), 152_400_000);
    assert_eq!(nm(rule.off()), 12_700_000);
    let rule = rows.width().unwrap().rule().unwrap();
    assert_eq!(nm(rule.nominal()), 177_800_000);
    assert_eq!(nm(rule.off()), 12_700_000);
}

/// The species, and the one a project starts with.
#[test]
fn the_made_up_file_has_two_species_and_starts_with_deal() {
    let catalog = loaded(SOUND);
    let [deal, ply] = catalog.all_species() else {
        panic!("expected two species");
    };
    assert_eq!(deal.id.as_str(), "deal");
    assert_eq!(deal.name, "Deal");
    assert_eq!(deal.kind, SpeciesKind::Softwood);
    assert_eq!(deal.colour, Colour::new(230, 200, 150));
    assert_eq!(ply.id.as_str(), "ply");
    assert_eq!(ply.kind, SpeciesKind::Panel);
    assert_eq!(ply.colour, Colour::new(220, 180, 120));

    assert_eq!(catalog.default_species(), deal);
    assert_eq!(catalog.species(&SpeciesId::new("ply")), Some(ply));
    assert!(catalog.species(&SpeciesId::new("oak")).is_none());
}

/// The library lists stock by group, and within a group from thin to thick
/// and then from narrow to wide, whatever order the file is in.
///
/// `SOUND` holds stick, panel, post, plank in that order: one each of
/// dimension, sheet, timber and hardwood. Three more are added at the end,
/// built from rows the file has:
///
///   beam  dimension  5 1/2 in thick (the post's row), 2 in wide
///   stub  dimension  1 in thick, 6 1/2 in wide (the post's row)
///   slat  board      1 in thick, 2 in wide
///
/// Boards come first, so the slat leads. Of the dimension lumber the stick
/// and the stub are both 1 in thick and the stick is narrower. The beam is
/// thicker than both, though narrower than the stub. Then the timber, the
/// hardwood and the sheet.
#[test]
fn stock_is_listed_by_group_then_thickness_then_width() {
    let more = format!(
        "{SOUND}\n\
         [[stock]]\nid = \"beam\"\nname = \"Beam\"\ncategory = \"dimension\"\n\
         grain = \"along length\"\nthickness = \"post-thick\"\nwidth = \"stick-wide\"\n\n\
         [[stock]]\nid = \"stub\"\nname = \"Stub\"\ncategory = \"dimension\"\n\
         grain = \"along length\"\nthickness = \"stick-thick\"\nwidth = \"post-wide\"\n\n\
         [[stock]]\nid = \"slat\"\nname = \"Slat\"\ncategory = \"board\"\n\
         grain = \"along length\"\nthickness = \"stick-thick\"\nwidth = \"stick-wide\"\n"
    );
    let catalog = loaded(&more);
    let order: Vec<&str> = catalog
        .all_stock()
        .iter()
        .map(|stock| stock.id.as_str())
        .collect();
    assert_eq!(
        order,
        ["slat", "stick", "stub", "beam", "post", "plank", "panel"]
    );
    // The rows stay with their stock when the list is put in order.
    for found in catalog.all_stock() {
        let rows = catalog.rows_of(&found.id).unwrap();
        assert_eq!(found.thickness.fixed(), Some(rows.thickness().length()));
        assert_eq!(found.source, rows.in_words());
    }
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
                entry: size("stick-thick")
            },
            "{instead:?}"
        );
    }
}

/// A range of lengths is a size too, and needs its citation as much.
#[test]
fn a_range_of_lengths_with_no_citation_is_refused() {
    let four_lines = "cite.source = \"TEST 1\"\ncite.table = \"Section F\"\ncite.page = 7\ncite.row = \"eighth row\"\n";
    assert_eq!(
        fault(RUN, four_lines, ""),
        CatalogError::NoCitation {
            entry: lengths("stick-lengths")
        }
    );
    assert_eq!(
        fault(RUN, "cite.source = \"TEST 1\"", "cite.source = \"TEST 2\""),
        CatalogError::UnknownSource {
            entry: lengths("stick-lengths"),
            designation: "TEST 2".to_owned(),
        }
    );
    assert_eq!(
        fault(RUN, "cite.page = 7", "cite.page = 10"),
        CatalogError::NoSuchPage {
            entry: lengths("stick-lengths"),
            designation: "TEST 1".to_owned(),
            page: 10,
            pages: 9,
        }
    );
}

#[test]
fn a_citation_must_name_a_source_that_is_in_the_file() {
    assert_eq!(
        fault(WIDE, "cite.source = \"TEST 1\"", "cite.source = \"TEST 2\""),
        CatalogError::UnknownSource {
            entry: size("stick-wide"),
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
                entry: size("stick-wide"),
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
/// letter that is not a hex digit, one that is not a checksum at all, one
/// in capitals, and one with a space after it: `sha256sum` prints small
/// letters, and a checksum with two spellings would one day be compared
/// and found different.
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
        format!("{sound} "),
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
    for written in [
        "\"2000-06-01\"",
        "\"last June\"",
        "2000-06-01T12:00:00",
        "12:00:00",
        "2000",
    ] {
        assert_eq!(
            fault(
                "",
                "retrieved = 2000-06-01",
                &format!("retrieved = {written}")
            ),
            CatalogError::NotADay {
                designation: "TEST 1".to_owned(),
                found: written.to_owned(),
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
// Sizes as printed
// ---------------------------------------------------------------------------

/// Sizes are read by `kerf-core`'s parser and by nothing else, so what it
/// refuses, the catalogue refuses, with the parser's own reason.
#[test]
fn a_size_the_length_parser_rejects_is_refused() {
    let refused = |text: &str, reason: ParseLengthError| {
        assert_eq!(
            fault(THICK, "inch = \"1 in\"", &format!("inch = \"{text}\"")),
            CatalogError::BadLength {
                entry: size("stick-thick"),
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
    refused("1 yd", ParseLengthError::UnknownUnit("1 yd".to_owned()));
    // Two spaces where the syntax has one.
    refused("1  in", ParseLengthError::BadNumber("1  in".to_owned()));

    // The millimetre value goes through the same parser.
    assert_eq!(
        fault(THICK, "mm = \"25.4 mm\"", "mm = \"25,4 mm\""),
        CatalogError::BadLength {
            entry: size("stick-thick"),
            field: "mm",
            error: ParseLengthError::BadNumber("25,4 mm".to_owned()),
        }
    );
}

/// A size typed as a bare number is not a length at all. TOML's own reader
/// refuses it, and the message shows the line.
#[test]
fn a_size_typed_as_a_bare_number_is_refused() {
    let (entry, message) = unread(fault(THICK, "inch = \"1 in\"", "inch = 1.0"));
    assert_eq!(entry, Some(size("stick-thick")));
    assert!(message.contains("inch = 1.0"), "{message}");
    assert!(message.contains("expected a string"), "{message}");
}

/// Each of the two printed values is in its own unit. The reader knows
/// every unit, so without this rule the millimetre figure could be typed
/// twice and the inch value never looked at.
#[test]
fn each_printed_size_is_in_its_own_unit() {
    for (written, field, wanted) in [
        ("inch = \"25.4 mm\"", "inch", "\" in\""),
        ("inch = \"1 ft\"", "inch", "\" in\""),
        ("inch = \"0.0254 m\"", "inch", "\" in\""),
    ] {
        assert_eq!(
            fault(THICK, "inch = \"1 in\"", written),
            CatalogError::WrongUnit {
                entry: size("stick-thick"),
                field,
                found: written
                    .trim_start_matches("inch = ")
                    .trim_matches('"')
                    .to_owned(),
                wanted: wanted.to_owned(),
            },
            "{written}"
        );
    }
    for written in ["1 in", "0.0254 m"] {
        assert_eq!(
            fault(THICK, "mm = \"25.4 mm\"", &format!("mm = \"{written}\"")),
            CatalogError::WrongUnit {
                entry: size("stick-thick"),
                field: "mm",
                found: written.to_owned(),
                wanted: "\" mm\"".to_owned(),
            },
            "{written}"
        );
    }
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
            entry: size("stick-thick"),
            field: "inch",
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

    // The grid is for the value Kerf uses. Where a row's millimetres count,
    // its inch value only checks them and is off the grid as a matter of
    // course: the sound file's panel is 0.492 in.
    assert_ne!((492 * 25_400) % 396_875, 0);
}

/// The inch value and the millimetre value are typed separately, so a slip
/// in either shows as a disagreement. A table that prints millimetres to
/// 0.1 mm has moved each by at most 0.05 mm = 50,000 nm.
#[test]
fn the_two_printed_sizes_must_agree_within_the_tables_rounding() {
    // A mistyped fraction: 1 1/4 in where the table says 1 in.
    // 1 1/4 in = 31,750,000 nm; 25.4 mm = 25,400,000 nm; 6,350,000 apart.
    assert_eq!(
        disagreement(fault(THICK, "inch = \"1 in\"", "inch = \"1 1/4 in\"")),
        Disagreement {
            entry: size("stick-thick"),
            counts: "inch",
            counted: "1 1/4 in".to_owned(),
            checks: "mm",
            checked: "25.4 mm".to_owned(),
            apart: Length::from_nm(6_350_000),
            allowed: Length::from_nm(50_000),
        }
    );
    // A mistyped millimetre figure: 52.8 for 50.8.
    // 2 in = 50,800,000 nm; 52.8 mm = 52,800,000 nm; 2,000,000 apart.
    assert_eq!(
        disagreement(fault(WIDE, "mm = \"50.8 mm\"", "mm = \"52.8 mm\"")),
        Disagreement {
            entry: size("stick-wide"),
            counts: "inch",
            counted: "2 in".to_owned(),
            checks: "mm",
            checked: "52.8 mm".to_owned(),
            apart: Length::from_nm(2_000_000),
            allowed: Length::from_nm(50_000),
        }
    );

    let with = |inch: &str, mm: &str| {
        let text = changed(THICK, "inch = \"1 in\"", &format!("inch = \"{inch}\"")).replacen(
            "mm = \"25.4 mm\"",
            &format!("mm = \"{mm}\""),
            1,
        );
        Catalog::from_toml_str(&text)
    };

    // The edge of the rule. 1/4 in = 6,350,000 nm = 6.35 mm, which lies
    // exactly half way between 6.3 and 6.4. Either may be printed, and both
    // are 50,000 nm away, which is allowed.
    assert!(with("1/4 in", "6.3 mm").is_ok());
    assert!(with("1/4 in", "6.4 mm").is_ok());

    // Just past the edge. 7/32 in = 7 x 793,750 = 5,556,250 nm. 5.6 mm is
    // 43,750 nm from it and is what a table would print. 5.5 mm is
    // 56,250 nm from it, 6,250 more than rounding can account for.
    assert!(with("7/32 in", "5.6 mm").is_ok());
    let too_far = disagreement(with("7/32 in", "5.5 mm").unwrap_err());
    assert_eq!(too_far.apart, Length::from_nm(56_250));
    assert_eq!(too_far.allowed, Length::from_nm(50_000));
}

/// How far the two may differ follows from how finely the checking value is
/// printed: half of its last place.
///
///   25 mm     a whole number: half of 1 mm = 500,000 nm.
///             1 in = 25.4 mm is 400,000 nm from 25 mm, and 600,000 from 26.
///   25.40 mm  two places: half of 0.01 mm = 5,000 nm.
///             25.41 mm is 10,000 nm from 1 in.
#[test]
fn the_allowance_is_half_of_the_last_place_the_checking_value_is_printed_to() {
    let with = |mm: &str| {
        Catalog::from_toml_str(&changed(
            THICK,
            "mm = \"25.4 mm\"",
            &format!("mm = \"{mm}\""),
        ))
    };
    assert!(with("25 mm").is_ok());
    let whole = disagreement(with("26 mm").unwrap_err());
    assert_eq!(whole.apart, Length::from_nm(600_000));
    assert_eq!(whole.allowed, Length::from_nm(500_000));

    assert!(with("25.40 mm").is_ok());
    let two_places = disagreement(with("25.41 mm").unwrap_err());
    assert_eq!(two_places.apart, Length::from_nm(10_000));
    assert_eq!(two_places.allowed, Length::from_nm(5_000));
}

/// Where the source rounded its checking value further than its digits
/// show, the row says so, and the allowance is half of that.
///
/// The panel is 40 in = 1,016,000,000 nm wide and the made-up source prints
/// 1020 mm: 4,000,000 nm apart. As a whole number that allows 500,000.
/// Said to be rounded to 10 mm it allows 5,000,000, and 1030 mm, which is
/// 14,000,000 away, is still caught.
#[test]
fn a_row_may_say_its_checking_value_was_rounded_further() {
    let unsaid = disagreement(fault_without(PANEL_WIDE, "check_rounded_to = \"10 mm\""));
    assert_eq!(unsaid.entry, size("panel-wide"));
    assert_eq!(unsaid.apart, Length::from_nm(4_000_000));
    assert_eq!(unsaid.allowed, Length::from_nm(500_000));

    let too_far = disagreement(fault(PANEL_WIDE, "mm = \"1020 mm\"", "mm = \"1030 mm\""));
    assert_eq!(too_far.apart, Length::from_nm(14_000_000));
    assert_eq!(too_far.allowed, Length::from_nm(5_000_000));

    assert_eq!(
        fault(
            PANEL_WIDE,
            "check_rounded_to = \"10 mm\"",
            "check_rounded_to = \"0 mm\""
        ),
        CatalogError::ZeroSize {
            entry: size("panel-wide"),
            field: "check_rounded_to",
        }
    );
    assert_eq!(
        fault(
            PANEL_WIDE,
            "check_rounded_to = \"10 mm\"",
            "check_rounded_to = \"ten\""
        ),
        CatalogError::BadLength {
            entry: size("panel-wide"),
            field: "check_rounded_to",
            error: ParseLengthError::MissingUnit("ten".to_owned()),
        }
    );
}

/// The milestone 0 review asked for this one: a test that fails if a size
/// is taken from the wrong one of a row's two printed values.
///
/// The row is given two values that agree within rounding and are not the
/// same length: 1/4 in = 6,350,000 nm, and 6.4 mm = 6,400,000 nm. Which of
/// the two the stock gets is decided by `record` and by nothing else.
#[test]
fn a_size_is_the_printed_value_the_row_says_counts() {
    let quarter = changed(THICK, "inch = \"1 in\"", "inch = \"1/4 in\"").replacen(
        "mm = \"25.4 mm\"",
        "mm = \"6.4 mm\"",
        1,
    );
    let thickness = |text: &str| {
        let catalog = loaded(text);
        let stick = catalog.stock(&StockId::new("stick")).unwrap();
        stick.thickness.fixed().map(nm)
    };

    assert_eq!(thickness(&quarter), Some(6_350_000));

    let millimetres_count = changed_in(&quarter, THICK, "record = \"inch\"", "record = \"mm\"");
    assert_eq!(thickness(&millimetres_count), Some(6_400_000));
}

/// When the millimetres count, the inch value is the check, and a slip in
/// it is caught the same way.
///
/// 12.5 mm = 12,500,000 nm. Mistyped as 0.482 in, the inch value is
/// 0.482 x 25,400,000 = 12,242,800 nm: 257,200 apart, where three places of
/// an inch allow half of 0.001 in = 12,700 nm.
#[test]
fn where_millimetres_count_the_inch_value_checks_them() {
    assert_eq!(
        disagreement(fault(
            PANEL_THICK,
            "inch = \"0.492 in\"",
            "inch = \"0.482 in\""
        )),
        Disagreement {
            entry: size("panel-thick"),
            counts: "mm",
            counted: "12.5 mm".to_owned(),
            checks: "inch",
            checked: "0.482 in".to_owned(),
            apart: Length::from_nm(257_200),
            allowed: Length::from_nm(12_700),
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
            entry: size("stick-thick"),
            field: "inch",
        }
    );
}

/// A row says which way it measures, what kind of size it is and which
/// printed value counts, each in words from a short list. The message
/// lists the words.
#[test]
fn a_row_says_what_it_measures_in_known_words() {
    assert_eq!(
        fault(THICK, "side = \"thickness\"", "side = \"depth\""),
        CatalogError::NotOneOf {
            entry: size("stick-thick"),
            field: "side",
            found: "depth".to_owned(),
            allowed: "\"thickness\", \"width\" or \"length\"".to_owned(),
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
            allowed: "\"minimum dressed size, dry\", \"minimum dressed size, the same green or \
                      dry\", \"minimum thickness, sanded panel\", \"panel size the grades are \
                      written for\", \"standard thickness, surfaced two sides\", \"standard \
                      thickness, rough\", \"lengths often found in retail yards\" or \"standard \
                      lengths\""
                .to_owned(),
        }
    );
    assert_eq!(
        fault(THICK, "record = \"inch\"", "record = \"metric\""),
        CatalogError::NotOneOf {
            entry: size("stick-thick"),
            field: "record",
            found: "metric".to_owned(),
            allowed: "\"inch\" or \"mm\"".to_owned(),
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
        ("record = \"inch\"", "record"),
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
    // A row with neither printed value has no size at all.
    assert_eq!(
        fault(THICK, "inch = \"1 in\"\nmm = \"25.4 mm\"\n", ""),
        CatalogError::Missing {
            entry: size("stick-thick"),
            field: "inch",
        }
    );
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
// Rows that print a least and a most
// ---------------------------------------------------------------------------

/// A stock side is a range exactly where its row prints a least and a most,
/// and one size where the row prints one.
///
/// - The panel's thickness row prints 12.5 mm and 14.0 mm, so the panel
///   comes from 12,500,000 nm to 14,000,000 nm. With the two `most` lines
///   taken out, the same row prints one size and the panel comes at it.
/// - The stick's width row prints 2 in. Given a most of 3 in = 76.2 mm =
///   3 x 25,400,000 = 76,200,000 nm, the stick comes from 2 in to 3 in
///   wide. No real lumber does: the file is made up.
///
/// A side that comes within a range says so to the user, with no figure.
#[test]
fn a_row_with_a_least_and_a_most_gives_a_range_and_a_row_with_one_size_that_size() {
    let panel = StockId::new("panel");
    let stick = StockId::new("stick");

    let one_size = changed(PANEL_THICK, "most.mm = \"14.0 mm\"\n", "");
    let one_size = changed_in(&one_size, PANEL_THICK, "most.inch = \"0.551 in\"\n", "");
    let catalog = loaded(&one_size);
    let found = catalog.stock(&panel).unwrap();
    assert_eq!(
        found.thickness,
        Dimension::Fixed(Length::from_nm(12_500_000))
    );
    assert_eq!(
        found.source,
        "TEST 1, Table C, page 4: minimum thickness, sanded panel. TEST 1, Section D, page 5: \
         a 40 in by 80 in sheet."
    );

    let wide_range = changed(
        WIDE,
        "mm = \"50.8 mm\"\n",
        "mm = \"50.8 mm\"\nmost.inch = \"3 in\"\nmost.mm = \"76.2 mm\"\n",
    );
    let catalog = loaded(&wide_range);
    let found = catalog.stock(&stick).unwrap();
    assert_eq!(
        found.width,
        Dimension::Range {
            least: Length::from_nm(50_800_000),
            most: Length::from_nm(76_200_000),
        }
    );
    // Its thickness row still prints one size.
    assert_eq!(
        found.thickness,
        Dimension::Fixed(Length::from_nm(25_400_000))
    );
    assert_eq!(
        found.source,
        "TEST 1, Table A, page 3: minimum dressed size, dry. TEST 1, Table B, page 9: minimum \
         dressed size, dry, which is the least it may be, so measure your stock. TEST 1, \
         Section F, page 7: lengths often found in retail yards."
    );
    let rows = catalog.rows_of(&stick).unwrap();
    assert_eq!(rows.width().unwrap().most().map(nm), Some(76_200_000));

    // In the sound file the panel is the one stock with a range, and on
    // its thickness alone.
    let catalog = loaded(SOUND);
    for found in catalog.all_stock() {
        assert_eq!(
            matches!(found.thickness, Dimension::Range { .. }),
            found.id == panel,
            "{}",
            found.id
        );
        assert!(
            !matches!(found.width, Dimension::Range { .. }),
            "{}",
            found.id
        );
    }
}

/// A sheet is told to the user by its size, as a yard names it: in whole
/// feet where each side is a whole number of feet, and otherwise as the
/// length writes itself.
///
/// - 36 in by 72 in: 36 / 12 = 3 ft and 72 / 12 = 6 ft. (Their millimetres,
///   914.4 and 1828.8, are printed to the nearest 10 as 910 and 1830.)
/// - 36 in by 80 in: 80 / 12 leaves 8 over, so that side stays in inches.
///
/// The width and the length are one sentence only where they were read at
/// one place. Cited on different pages, each is said for itself.
#[test]
fn a_sheet_says_its_size_in_feet_where_its_sides_are_whole_feet() {
    let said = |text: &str| {
        loaded(text)
            .stock(&StockId::new("panel"))
            .unwrap()
            .source
            .clone()
    };
    let thickness = "TEST 1, Table C, page 4: the thinnest and the thickest a sanded panel may \
                     be, so measure your sheet.";
    const PANEL_LONG: &str = "key = \"panel-long\"";

    let three_feet_wide = changed(PANEL_WIDE, "inch = \"40 in\"", "inch = \"36 in\"");
    let three_feet_wide = changed_in(
        &three_feet_wide,
        PANEL_WIDE,
        "mm = \"1020 mm\"",
        "mm = \"910 mm\"",
    );
    assert_eq!(
        said(&three_feet_wide),
        format!("{thickness} TEST 1, Section D, page 5: a 3 ft by 80 in sheet.")
    );

    let by_six_feet = changed_in(
        &three_feet_wide,
        PANEL_LONG,
        "inch = \"80 in\"",
        "inch = \"72 in\"",
    );
    let by_six_feet = changed_in(
        &by_six_feet,
        PANEL_LONG,
        "mm = \"2030 mm\"",
        "mm = \"1830 mm\"",
    );
    assert_eq!(
        said(&by_six_feet),
        format!("{thickness} TEST 1, Section D, page 5: a 3 ft by 6 ft sheet.")
    );

    let on_two_pages = changed(PANEL_WIDE, "cite.page = 5", "cite.page = 6");
    assert_eq!(
        said(&on_two_pages),
        format!(
            "{thickness} TEST 1, Section D, page 6: panel size the grades are written for. \
             TEST 1, Section D, page 5: panel size the grades are written for."
        )
    );
}

/// The most is printed twice as well, and checked the same way.
///
/// 14.0 mm = 14,000,000 nm. Mistyped as 0.651 in, the inch value is
/// 0.651 x 25,400,000 = 16,535,400 nm: 2,535,400 apart.
#[test]
fn the_most_of_a_row_is_checked_like_its_least() {
    assert_eq!(
        disagreement(fault(
            PANEL_THICK,
            "most.inch = \"0.551 in\"",
            "most.inch = \"0.651 in\""
        )),
        Disagreement {
            entry: size("panel-thick"),
            counts: "most.mm",
            counted: "14.0 mm".to_owned(),
            checks: "most.inch",
            checked: "0.651 in".to_owned(),
            apart: Length::from_nm(2_535_400),
            allowed: Length::from_nm(12_700),
        }
    );
    for (line, field) in [
        ("most.mm = \"14.0 mm\"", "most.mm"),
        ("most.inch = \"0.551 in\"", "most.inch"),
    ] {
        assert_eq!(
            fault_without(PANEL_THICK, line),
            CatalogError::Missing {
                entry: size("panel-thick"),
                field,
            },
            "{line}"
        );
    }
}

/// A most that is not more than the least is the two columns swapped, or
/// one of them typed in the other's place.
#[test]
fn the_most_of_a_row_is_more_than_its_least() {
    // The same as the least: 12.5 mm and 0.492 in.
    let same = changed(
        PANEL_THICK,
        "most.mm = \"14.0 mm\"",
        "most.mm = \"12.5 mm\"",
    )
    .replacen("most.inch = \"0.551 in\"", "most.inch = \"0.492 in\"", 1);
    // Less than the least: 11.0 mm = 0.433 in (0.433 x 25.4 = 10.9982 mm).
    let less = changed(
        PANEL_THICK,
        "most.mm = \"14.0 mm\"",
        "most.mm = \"11.0 mm\"",
    )
    .replacen("most.inch = \"0.551 in\"", "most.inch = \"0.433 in\"", 1);
    for text in [same, less] {
        let (entry, fault) = out_of_order(error(&text));
        assert_eq!(entry, size("panel-thick"));
        assert!(fault.contains("`most` is not more than"), "{fault}");
    }
}

// ---------------------------------------------------------------------------
// Rows that give a rule
// ---------------------------------------------------------------------------

/// A row is read one way or the other: a printed size, or a rule.
#[test]
fn a_row_cannot_hold_a_printed_size_and_a_rule() {
    for extra in [
        "inch = \"5 1/2 in\"",
        "mm = \"139.7 mm\"",
        "most.inch = \"6 in\"",
        "check_rounded_to = \"10 mm\"",
    ] {
        assert_eq!(
            fault(
                POST_THICK,
                "nominal = \"6 in\"",
                &format!("nominal = \"6 in\"\n{extra}")
            ),
            CatalogError::TwoForms {
                size: "post-thick".to_owned()
            },
            "{extra}"
        );
    }
}

/// The printed row covers a range of nominal sizes, and the rule may only
/// be applied to a size in it. The made-up row covers 5 in to 7 in.
#[test]
fn a_rule_is_applied_only_to_a_nominal_size_its_row_covers() {
    for nominal in ["4 in", "8 in"] {
        let (entry, fault) = out_of_order(fault(
            POST_THICK,
            "nominal = \"6 in\"",
            &format!("nominal = \"{nominal}\""),
        ));
        assert_eq!(entry, size("post-thick"));
        assert!(
            fault.contains("`nominal` is not one of the nominal sizes"),
            "{fault}"
        );
    }
    // The ends of the range are in it: 5 in and 7 in.
    for nominal in ["5 in", "7 in"] {
        let text = changed(
            POST_THICK,
            "nominal = \"6 in\"",
            &format!("nominal = \"{nominal}\""),
        );
        assert!(Catalog::from_toml_str(&text).is_ok(), "{nominal}");
    }

    let (entry, fault) = out_of_order(fault(POST_THICK, "off.to = \"7 in\"", "off.to = \"4 in\""));
    assert_eq!(entry, size("post-thick"));
    assert!(
        fault.contains("`off.to` is less than `off.from`"),
        "{fault}"
    );
}

/// A row that covers every size from its first up has no last size.
///
///   20 in - 1/2 in = 508,000,000 - 12,700,000 = 495,300,000 nm
#[test]
fn a_rule_with_no_last_size_covers_every_size_from_its_first() {
    let open = changed(POST_THICK, "off.to = \"7 in\"\n", "");
    let open = changed_in(
        &open,
        POST_THICK,
        "nominal = \"6 in\"",
        "nominal = \"20 in\"",
    );
    let catalog = loaded(&open);
    let post = catalog.stock(&StockId::new("post")).unwrap();
    assert_eq!(post.thickness.fixed().map(nm), Some(495_300_000));

    // Below its first size it still does not apply.
    let below = changed_in(
        &open,
        POST_THICK,
        "nominal = \"20 in\"",
        "nominal = \"4 in\"",
    );
    let (entry, _) = out_of_order(error(&below));
    assert_eq!(entry, size("post-thick"));
}

/// What comes off is printed twice, like any size, and the two must agree.
///
/// 1/2 in = 12,700,000 nm; 12.0 mm = 12,000,000 nm; 700,000 apart.
#[test]
fn what_a_rule_takes_off_is_checked_like_any_printed_size() {
    assert_eq!(
        disagreement(fault(
            POST_THICK,
            "off.mm = \"12.7 mm\"",
            "off.mm = \"12.0 mm\""
        )),
        Disagreement {
            entry: size("post-thick"),
            counts: "off.inch",
            counted: "1/2 in".to_owned(),
            checks: "off.mm",
            checked: "12.0 mm".to_owned(),
            apart: Length::from_nm(700_000),
            allowed: Length::from_nm(50_000),
        }
    );

    // 6 in = 152.4 mm off a nominal 6 in leaves nothing.
    let all_of_it = changed(POST_THICK, "off.inch = \"1/2 in\"", "off.inch = \"6 in\"");
    let all_of_it = changed_in(
        &all_of_it,
        POST_THICK,
        "off.mm = \"12.7 mm\"",
        "off.mm = \"152.4 mm\"",
    );
    let (entry, fault) = out_of_order(error(&all_of_it));
    assert_eq!(entry, size("post-thick"));
    assert!(fault.contains("as much as the `nominal` size"), "{fault}");
}

#[test]
fn a_rule_needs_every_one_of_its_parts() {
    for (line, field) in [
        ("nominal = \"6 in\"", "nominal"),
        ("off.inch = \"1/2 in\"", "off.inch"),
        ("off.mm = \"12.7 mm\"", "off.mm"),
        ("off.from = \"5 in\"", "off.from"),
    ] {
        assert_eq!(
            fault_without(POST_THICK, line),
            CatalogError::Missing {
                entry: size("post-thick"),
                field,
            },
            "{line}"
        );
    }
    // A nominal size with nothing to take off it.
    assert_eq!(
        fault(
            POST_THICK,
            "off.inch = \"1/2 in\"\noff.mm = \"12.7 mm\"\noff.from = \"5 in\"\noff.to = \"7 in\"\n",
            ""
        ),
        CatalogError::Missing {
            entry: size("post-thick"),
            field: "off",
        }
    );
    // Nominal sizes are inches.
    assert_eq!(
        fault(POST_THICK, "nominal = \"6 in\"", "nominal = \"152.4 mm\""),
        CatalogError::WrongUnit {
            entry: size("post-thick"),
            field: "nominal",
            found: "152.4 mm".to_owned(),
            wanted: "\" in\"".to_owned(),
        }
    );
}

// ---------------------------------------------------------------------------
// Ranges of lengths
// ---------------------------------------------------------------------------

/// The feet are what Kerf uses, and the metres check them.
///
/// 8 ft = 2,438,400,000 nm; 2.5 m = 2,500,000,000 nm; 61,600,000 apart,
/// where one place of a metre allows half of 0.1 m = 50,000,000 nm.
#[test]
fn the_feet_and_the_metres_of_a_range_must_agree() {
    assert_eq!(
        disagreement(fault(RUN, "metric.to = \"2.4 m\"", "metric.to = \"2.5 m\"")),
        Disagreement {
            entry: lengths("stick-lengths"),
            counts: "feet.to",
            counted: "8 ft".to_owned(),
            checks: "metric.to",
            checked: "2.5 m".to_owned(),
            apart: Length::from_nm(61_600_000),
            allowed: Length::from_nm(50_000_000),
        }
    );

    // A step may be printed in millimetres: 2 ft = 609.6 mm, printed 610,
    // which is 400,000 nm away where a whole millimetre allows 500,000.
    let in_millimetres = changed(RUN, "metric.step = \"0.6 m\"", "metric.step = \"610 mm\"");
    let catalog = loaded(&in_millimetres);
    let stick = catalog.stock(&StockId::new("stick")).unwrap();
    assert_eq!(stick.lengths.len(), 3);
}

#[test]
fn each_end_of_a_range_is_in_its_own_unit() {
    assert_eq!(
        fault(RUN, "feet.from = \"4 ft\"", "feet.from = \"48 in\""),
        CatalogError::WrongUnit {
            entry: lengths("stick-lengths"),
            field: "feet.from",
            found: "48 in".to_owned(),
            wanted: "\" ft\"".to_owned(),
        }
    );
    assert_eq!(
        fault(RUN, "metric.from = \"1.2 m\"", "metric.from = \"4 ft\""),
        CatalogError::WrongUnit {
            entry: lengths("stick-lengths"),
            field: "metric.from",
            found: "4 ft".to_owned(),
            wanted: "\" m\" or \" mm\"".to_owned(),
        }
    );
    assert_eq!(
        fault(RUN, "feet.to = \"8 ft\"", "feet.to = \"eight ft\""),
        CatalogError::BadLength {
            entry: lengths("stick-lengths"),
            field: "feet.to",
            error: ParseLengthError::BadNumber("eight ft".to_owned()),
        }
    );
}

/// A range that cannot be walked: a step of nothing, an end before the
/// start, an end that is not a whole number of steps away, and an end past
/// what any part can be.
#[test]
fn a_range_of_lengths_must_be_one_that_can_be_walked() {
    let nothing = changed(RUN, "feet.step = \"2 ft\"", "feet.step = \"0 ft\"");
    let nothing = changed_in(
        &nothing,
        RUN,
        "metric.step = \"0.6 m\"",
        "metric.step = \"0.0 m\"",
    );
    assert_eq!(
        error(&nothing),
        CatalogError::ZeroSize {
            entry: lengths("stick-lengths"),
            field: "feet.step",
        }
    );

    let range = |to_feet: &str, to_metres: &str| {
        let text = changed(
            RUN,
            "feet.to = \"8 ft\"",
            &format!("feet.to = \"{to_feet}\""),
        );
        let text = changed_in(
            &text,
            RUN,
            "metric.to = \"2.4 m\"",
            &format!("metric.to = \"{to_metres}\""),
        );
        out_of_order(error(&text))
    };

    // 2 ft = 0.6096 m, before the 4 ft the range starts at.
    let (entry, fault) = range("2 ft", "0.6 m");
    assert_eq!(entry, lengths("stick-lengths"));
    assert!(
        fault.contains("`feet.to` is less than `feet.from`"),
        "{fault}"
    );

    // 7 ft = 2.1336 m. From 4 ft that is 3 ft, and the step is 2 ft.
    let (_, fault) = range("7 ft", "2.1 m");
    assert!(fault.contains("not a whole number of steps"), "{fault}");

    // 400 ft = 121.92 m. No part can be longer than 2^36 nm, about 68.7 m.
    let (_, fault) = range("400 ft", "121.9 m");
    assert!(fault.contains("longer than any part can be"), "{fault}");
}

/// A range of one length is a range: 4 ft to 4 ft.
#[test]
fn a_range_may_hold_one_length() {
    let one = changed(RUN, "feet.to = \"8 ft\"", "feet.to = \"4 ft\"");
    let one = changed_in(&one, RUN, "metric.to = \"2.4 m\"", "metric.to = \"1.2 m\"");
    let catalog = loaded(&one);
    let stick = catalog.stock(&StockId::new("stick")).unwrap();
    assert_eq!(stick.lengths, [Length::from_nm(1_219_200_000)]);
}

/// Lengths in feet are kept on the 1/64 in grid like every inch size.
/// 1/5 ft = 304,800,000 / 5 = 60,960,000 nm, and
/// 60,960,000 / 396,875 = 153.6.
#[test]
fn a_length_in_feet_must_be_a_whole_number_of_sixty_fourths_of_an_inch() {
    assert_eq!(
        fault(RUN, "feet.step = \"2 ft\"", "feet.step = \"1/5 ft\""),
        CatalogError::OffInchGrid {
            entry: lengths("stick-lengths"),
            field: "feet.step",
            found: "1/5 ft".to_owned(),
        }
    );
}

#[test]
fn a_range_of_lengths_needs_every_one_of_its_fields() {
    for (line, field) in [
        (
            "measures = \"lengths often found in retail yards\"",
            "measures",
        ),
        ("feet.from = \"4 ft\"", "feet.from"),
        ("feet.to = \"8 ft\"", "feet.to"),
        ("feet.step = \"2 ft\"", "feet.step"),
        ("metric.from = \"1.2 m\"", "metric.from"),
        ("metric.to = \"2.4 m\"", "metric.to"),
        ("metric.step = \"0.6 m\"", "metric.step"),
    ] {
        assert_eq!(
            fault_without(RUN, line),
            CatalogError::Missing {
                entry: lengths("stick-lengths"),
                field,
            },
            "{line}"
        );
    }
    assert_eq!(
        fault_without("", "key = \"stick-lengths\""),
        CatalogError::Missing {
            entry: Entry::Unnamed {
                list: "lengths",
                position: 1,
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
            STICK,
            "thickness = \"stick-thick\"",
            "thickness = \"stick-thin\""
        ),
        CatalogError::UnknownSize {
            stock: "stick".to_owned(),
            field: "thickness",
            key: "stick-thin".to_owned(),
        }
    );
    assert_eq!(
        fault(STICK, "width = \"stick-wide\"", "width = \"stick-broad\""),
        CatalogError::UnknownSize {
            stock: "stick".to_owned(),
            field: "width",
            key: "stick-broad".to_owned(),
        }
    );
    assert_eq!(
        fault(PANEL, "most = \"panel-wide\"", "most = \"panel-broad\""),
        CatalogError::UnknownSize {
            stock: "panel".to_owned(),
            field: "width.most",
            key: "panel-broad".to_owned(),
        }
    );
    assert_eq!(
        fault(
            STICK,
            "lengths = \"stick-lengths\"",
            "lengths = \"stick-long\""
        ),
        CatalogError::UnknownSize {
            stock: "stick".to_owned(),
            field: "lengths",
            key: "stick-long".to_owned(),
        }
    );
    // A range of lengths is not a size row, so a thickness cannot name one.
    assert_eq!(
        fault(
            STICK,
            "thickness = \"stick-thick\"",
            "thickness = \"stick-lengths\""
        ),
        CatalogError::UnknownSize {
            stock: "stick".to_owned(),
            field: "thickness",
            key: "stick-lengths".to_owned(),
        }
    );
    assert_eq!(
        fault(STICK, "width = \"stick-wide\"", "width = \"\""),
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
        "\"8 ft\"",
        "\"2.4 m\"",
        // Nothing else that is not text is a key either.
        "true",
    ] {
        assert_eq!(
            fault(
                STICK,
                "thickness = \"stick-thick\"",
                &format!("thickness = {written}")
            ),
            CatalogError::NotARowKey {
                stock: "stick".to_owned(),
                field: "thickness",
                found: written.to_owned(),
            },
            "{written}"
        );
    }
    assert_eq!(
        fault(STICK, "width = \"stick-wide\"", "width = 2"),
        CatalogError::NotARowKey {
            stock: "stick".to_owned(),
            field: "width",
            found: "2".to_owned(),
        }
    );
    // The most of a free width and the lengths are held to the same rule.
    assert_eq!(
        fault(PANEL, "most = \"panel-wide\"", "most = \"40 in\""),
        CatalogError::NotARowKey {
            stock: "panel".to_owned(),
            field: "width.most",
            found: "\"40 in\"".to_owned(),
        }
    );
    for written in ["96", "\"8 ft\"", "[\"8 ft\", \"10 ft\"]"] {
        assert_eq!(
            fault(
                STICK,
                "lengths = \"stick-lengths\"",
                &format!("lengths = {written}")
            ),
            CatalogError::NotARowKey {
                stock: "stick".to_owned(),
                field: "lengths",
                found: written.to_owned(),
            },
            "{written}"
        );
    }

    // A row whose key reads as a size cannot be named, so giving a row such
    // a key is no way round the rule.
    let key_like_a_size = changed("", "key = \"stick-thick\"", "key = \"1 in\"")
        .replace("thickness = \"stick-thick\"", "thickness = \"1 in\"");
    assert_eq!(
        error(&key_like_a_size),
        CatalogError::NotARowKey {
            stock: "stick".to_owned(),
            field: "thickness",
            found: "\"1 in\"".to_owned(),
        }
    );
}

/// Thickness and width swapped is the mistake that would turn every part
/// cut from the stock on its side. Each field takes a row that measures
/// what the field stands for.
#[test]
fn a_field_cannot_name_a_row_that_measures_something_else() {
    let wrong_side = |after: &str, old: &str, new: &str| match fault(after, old, new) {
        CatalogError::WrongSide {
            stock,
            field,
            key,
            found,
            wanted,
        } => (stock, field, key, found, wanted),
        other => panic!("expected a row of the wrong side, found {other:?}"),
    };
    assert_eq!(
        wrong_side(
            STICK,
            "thickness = \"stick-thick\"",
            "thickness = \"stick-wide\""
        ),
        (
            "stick".to_owned(),
            "thickness",
            "stick-wide".to_owned(),
            Extent::Width,
            Extent::Thickness
        )
    );
    assert_eq!(
        wrong_side(STICK, "width = \"stick-wide\"", "width = \"stick-thick\""),
        (
            "stick".to_owned(),
            "width",
            "stick-thick".to_owned(),
            Extent::Thickness,
            Extent::Width
        )
    );
    // A sheet's length is not a thickness, and its width is not a length.
    assert_eq!(
        wrong_side(
            PANEL,
            "thickness = \"panel-thick\"",
            "thickness = \"panel-long\""
        ),
        (
            "panel".to_owned(),
            "thickness",
            "panel-long".to_owned(),
            Extent::Length,
            Extent::Thickness
        )
    );
    assert_eq!(
        wrong_side(
            PANEL,
            "lengths = \"panel-long\"",
            "lengths = \"panel-wide\""
        ),
        (
            "panel".to_owned(),
            "lengths",
            "panel-wide".to_owned(),
            Extent::Width,
            Extent::Length
        )
    );
    assert_eq!(
        wrong_side(PANEL, "most = \"panel-wide\"", "most = \"panel-long\""),
        (
            "panel".to_owned(),
            "width.most",
            "panel-long".to_owned(),
            Extent::Length,
            Extent::Width
        )
    );
}

#[test]
fn a_stock_entry_needs_every_one_of_its_fields() {
    for (line, field) in [
        ("name = \"Stick\"", "name"),
        ("category = \"dimension\"", "category"),
        ("grain = \"along length\"", "grain"),
        ("thickness = \"stick-thick\"", "thickness"),
        ("width = \"stick-wide\"", "width"),
    ] {
        assert_eq!(
            fault_without(STICK, line),
            CatalogError::Missing {
                entry: stock("stick"),
                field,
            },
            "{line}"
        );
    }
    assert_eq!(
        fault_without("", "id = \"stick\""),
        CatalogError::Missing {
            entry: Entry::Unnamed {
                list: "stock",
                position: 1,
            },
            field: "id",
        }
    );
    // Lengths and species may be left out: the post has neither.
    let catalog = loaded(SOUND);
    let post = catalog.stock(&StockId::new("post")).unwrap();
    assert!(post.lengths.is_empty());
    assert!(post.species.is_empty());
}

#[test]
fn a_stock_says_its_group_and_its_grain_in_known_words() {
    assert_eq!(
        fault(STICK, "category = \"dimension\"", "category = \"lumber\""),
        CatalogError::NotOneOf {
            entry: stock("stick"),
            field: "category",
            found: "lumber".to_owned(),
            allowed: "\"board\", \"dimension\", \"timber\", \"hardwood\", \"sheet\" or \"other\""
                .to_owned(),
        }
    );
    assert_eq!(
        fault(STICK, "grain = \"along length\"", "grain = \"across\""),
        CatalogError::NotOneOf {
            entry: stock("stick"),
            field: "grain",
            found: "across".to_owned(),
            allowed: "\"along length\" or \"none\"".to_owned(),
        }
    );
}

/// A width the stock does not settle is written `{ free = true }`, and in
/// no other way.
#[test]
fn a_free_width_is_said_in_so_many_words() {
    for written in ["{ free = false }", "{}", "{ most = \"panel-wide\" }"] {
        let (entry, fault) = out_of_order(fault(
            PLANK,
            "width = { free = true }",
            &format!("width = {written}"),
        ));
        assert_eq!(entry, stock("plank"), "{written}");
        assert!(fault.contains("does not say `free = true`"), "{fault}");
    }

    // A word the table does not take is refused, with the entry's name.
    let (entry, message) = unread(fault(
        PLANK,
        "width = { free = true }",
        "width = { free = true, least = \"stick-wide\" }",
    ));
    assert_eq!(entry, Some(stock("plank")));
    assert!(message.contains("unknown field `least`"), "{message}");
}

// ---------------------------------------------------------------------------
// Where a new part starts
// ---------------------------------------------------------------------------

/// The sizes a new part starts with are not stock sizes. They are held in
/// their own table, and a file with stock in it must have them.
#[test]
fn a_file_with_stock_says_where_a_new_part_starts() {
    assert_eq!(
        fault_without("", "length = \"10 in\""),
        CatalogError::Missing {
            entry: Entry::NewPart,
            field: "length",
        }
    );
    // The panel and the plank leave their width to the part.
    assert_eq!(
        fault_without("", "free_width = \"4 in\""),
        CatalogError::Missing {
            entry: Entry::NewPart,
            field: "free_width",
        }
    );
    assert_eq!(
        fault(
            "",
            "[new_part]\nlength = \"10 in\"\nfree_width = \"4 in\"\n",
            ""
        ),
        CatalogError::Missing {
            entry: Entry::NewPart,
            field: "length",
        }
    );
}

#[test]
fn where_a_new_part_starts_is_a_length_and_more_than_nothing() {
    assert_eq!(
        fault("", "length = \"10 in\"", "length = \"ten\""),
        CatalogError::BadLength {
            entry: Entry::NewPart,
            field: "length",
            error: ParseLengthError::MissingUnit("ten".to_owned()),
        }
    );
    assert_eq!(
        fault("", "length = \"10 in\"", "length = \"0 in\""),
        CatalogError::ZeroSize {
            entry: Entry::NewPart,
            field: "length",
        }
    );
    assert_eq!(
        fault("", "free_width = \"4 in\"", "free_width = \"0 mm\""),
        CatalogError::ZeroSize {
            entry: Entry::NewPart,
            field: "free_width",
        }
    );
}

/// The panel is 40 in wide, so a part cut from it cannot start 50 in wide.
#[test]
fn a_new_part_cannot_start_wider_than_its_stock() {
    let (entry, fault) = out_of_order(fault("", "free_width = \"4 in\"", "free_width = \"50 in\""));
    assert_eq!(entry, stock("panel"));
    assert!(fault.contains("more than the stock gives"), "{fault}");

    // As wide as the panel is allowed.
    let whole = changed("", "free_width = \"4 in\"", "free_width = \"40 in\"");
    assert!(Catalog::from_toml_str(&whole).is_ok());
}

/// `kerf-core` has the last word on what a project may hold, and its rules
/// are run on every catalogue. A part cannot be longer than 2^36 nm, about
/// 68.7 m, so a new part cannot start 3000 in (76.2 m) long. This crate has
/// no rule of its own about that, and the file is refused all the same.
///
///   3000 in = 3000 x 25,400,000 = 76,200,000,000 nm
#[test]
fn what_a_project_would_refuse_a_catalogue_does_not_offer() {
    assert_eq!(
        fault("", "length = \"10 in\"", "length = \"3000 in\""),
        CatalogError::Model(ModelError::BadSize {
            what: "a stock's suggested length",
            size: Length::from_nm(76_200_000_000),
        })
    );
}

// ---------------------------------------------------------------------------
// A rough thickness
// ---------------------------------------------------------------------------

const PLANK_ROUGH: &str = "key = \"plank-rough\"";

/// The plank is sold and counted by a rough thickness, read from its own
/// row: 1 1/4 in = 1.25 x 25,400,000 = 31,750,000 nm. It is drawn at the
/// thickness of its other row, 1 in = 25,400,000 nm. The rough row is cited
/// at the same table and page as the thickness, so the line says both in
/// one sentence. No other stock of the file has a rough thickness.
#[test]
fn the_made_up_plank_is_counted_by_its_rough_thickness() {
    let catalog = loaded(SOUND);
    let id = StockId::new("plank");
    let plank = catalog.stock(&id).unwrap();
    assert_eq!(
        plank.thickness,
        Dimension::Fixed(Length::from_nm(25_400_000))
    );
    assert_eq!(plank.rough_thickness, Some(Length::from_nm(31_750_000)));
    assert_eq!(
        plank.source,
        "TEST 1, Table A, page 3: minimum dressed size, dry, and the rough thickness it is sold \
         and counted by."
    );

    let rows = catalog.rows_of(&id).unwrap();
    let rough = rows.rough_thickness().unwrap();
    assert_eq!(rough.key(), "plank-rough");
    assert_eq!(rough.extent(), Extent::Thickness);
    assert_eq!(rough.measures(), Measure::StandardRough);
    assert_eq!(nm(rough.length()), 31_750_000);
    assert_eq!(rough.citation().row(), "ninth row");
    assert_eq!(plank.source, rows.in_words());

    for other in ["stick", "panel", "post"] {
        let id = StockId::new(other);
        assert_eq!(catalog.stock(&id).unwrap().rough_thickness, None, "{other}");
        assert!(
            catalog.rows_of(&id).unwrap().rough_thickness().is_none(),
            "{other}"
        );
    }
}

/// A rough row read at another place than the thickness is a sentence of
/// its own.
#[test]
fn a_rough_thickness_read_elsewhere_is_said_on_its_own() {
    let elsewhere = changed(PLANK_ROUGH, "cite.page = 3", "cite.page = 8");
    let catalog = loaded(&elsewhere);
    assert_eq!(
        catalog.stock(&StockId::new("plank")).unwrap().source,
        "TEST 1, Table A, page 3: minimum dressed size, dry. TEST 1, Table A, page 8: the rough \
         thickness it is sold and counted by."
    );
}

/// `rough_thickness` names a row as `thickness` does: a key, never a size,
/// of a row that exists and measures a thickness.
#[test]
fn a_rough_thickness_names_a_thickness_row_by_its_key() {
    let line = "rough_thickness = \"plank-rough\"";
    assert_eq!(
        fault(PLANK, line, "rough_thickness = \"plank-raw\""),
        CatalogError::UnknownSize {
            stock: "plank".to_owned(),
            field: "rough_thickness",
            key: "plank-raw".to_owned(),
        }
    );
    for written in ["1", "\"1 1/4 in\"", "true"] {
        assert_eq!(
            fault(PLANK, line, &format!("rough_thickness = {written}")),
            CatalogError::NotARowKey {
                stock: "plank".to_owned(),
                field: "rough_thickness",
                found: written.to_owned(),
            },
            "{written}"
        );
    }
    assert_eq!(
        fault(PLANK, line, "rough_thickness = \"stick-wide\""),
        CatalogError::WrongSide {
            stock: "plank".to_owned(),
            field: "rough_thickness",
            key: "stick-wide".to_owned(),
            found: Extent::Width,
            wanted: Extent::Thickness,
        }
    );
    // Left out, the plank has none.
    let catalog = error_free_without(PLANK, line);
    assert_eq!(
        catalog
            .stock(&StockId::new("plank"))
            .unwrap()
            .rough_thickness,
        None
    );
}

fn error_free_without(after: &str, line: &str) -> Catalog {
    loaded(&changed(after, &format!("{line}\n"), ""))
}

/// The row a rough thickness names says it is one, and gives one size. A
/// surfaced or dressed row named there would count every board foot on
/// the thickness a part is drawn at.
#[test]
fn a_rough_thickness_is_a_row_of_rough_thickness_with_one_size() {
    let line = "rough_thickness = \"plank-rough\"";
    assert_eq!(
        out_of_order(fault(PLANK, line, "rough_thickness = \"stick-thick\"")),
        (
            stock("plank"),
            "`rough_thickness` names a row that does not measure \"standard thickness, rough\""
        )
    );
    // 1 1/2 in = 38.1 mm, both exact.
    let with_most = changed(
        PLANK_ROUGH,
        "mm = \"31.75 mm\"\n",
        "mm = \"31.75 mm\"\nmost.inch = \"1 1/2 in\"\nmost.mm = \"38.1 mm\"\n",
    );
    assert_eq!(
        out_of_order(error(&with_most)),
        (
            stock("plank"),
            "`rough_thickness` names a row with a least and a most, and a rough thickness is one \
             size"
        )
    );
}

/// `kerf-core`'s rule: a stock is not thinner before it is surfaced than
/// after. A rough row of 3/4 in = 19.05 mm under a plank drawn 1 in thick
/// is refused by it, as the catalogue is run through the model's rules.
#[test]
fn a_rough_thickness_thinner_than_the_stock_is_refused() {
    let thinner = changed(PLANK_ROUGH, "inch = \"1 1/4 in\"", "inch = \"3/4 in\"").replacen(
        "mm = \"31.75 mm\"",
        "mm = \"19.05 mm\"",
        1,
    );
    assert_eq!(
        error(&thinner),
        CatalogError::Model(ModelError::BadStock {
            stock: StockId::new("plank"),
            fault: "its rough thickness is less than the thickness it comes at",
        })
    );
    // As thick as the stock is allowed: 1 in = 25.4 mm.
    let same = changed(PLANK_ROUGH, "inch = \"1 1/4 in\"", "inch = \"1 in\"").replacen(
        "mm = \"31.75 mm\"",
        "mm = \"25.4 mm\"",
        1,
    );
    assert_eq!(
        loaded(&same)
            .stock(&StockId::new("plank"))
            .unwrap()
            .rough_thickness,
        Some(Length::from_nm(25_400_000))
    );
}

// ---------------------------------------------------------------------------
// Species
// ---------------------------------------------------------------------------

#[test]
fn a_species_needs_every_one_of_its_fields() {
    for (line, field) in [
        ("name = \"Deal\"", "name"),
        ("kind = \"softwood\"", "kind"),
        ("colour = [230, 200, 150]", "colour"),
    ] {
        assert_eq!(
            fault_without(DEAL, line),
            CatalogError::Missing {
                entry: species("deal"),
                field,
            },
            "{line}"
        );
    }
    assert_eq!(
        fault_without("", "key = \"deal\""),
        CatalogError::Missing {
            entry: Entry::Unnamed {
                list: "species",
                position: 1,
            },
            field: "key",
        }
    );
    assert_eq!(
        fault(DEAL, "kind = \"softwood\"", "kind = \"tree\""),
        CatalogError::NotOneOf {
            entry: species("deal"),
            field: "kind",
            found: "tree".to_owned(),
            allowed: "\"softwood\", \"hardwood\" or \"panel\"".to_owned(),
        }
    );
}

/// A colour is three whole numbers from 0 to 255: red, green and blue. Two
/// numbers are not one, and neither are four: a fourth would be dropped in
/// silence if it were let through.
#[test]
fn a_colour_is_three_numbers_from_0_to_255() {
    for written in [
        "[230, 200]",
        "[230, 200, 150, 255]",
        "[230, 200, 256]",
        "[230, 200, -1]",
        "[0.9, 0.8, 0.6]",
        "[\"230\", \"200\", \"150\"]",
        "[]",
        "\"tan\"",
        "230",
    ] {
        assert_eq!(
            fault(
                DEAL,
                "colour = [230, 200, 150]",
                &format!("colour = {written}")
            ),
            CatalogError::NotAColour {
                species: "deal".to_owned(),
                found: written.to_owned(),
            },
            "{written}"
        );
    }
    // The ends of the range are colours.
    let black = changed(DEAL, "colour = [230, 200, 150]", "colour = [0, 0, 255]");
    let catalog = loaded(&black);
    assert_eq!(catalog.default_species().colour, Colour::new(0, 0, 255));
}

/// A catalogue names the species a new project starts with, and it is one
/// the catalogue holds.
#[test]
fn a_catalogue_names_the_species_a_project_starts_with() {
    assert_eq!(
        fault_without("", "default_species = \"deal\""),
        CatalogError::NoDefaultSpecies
    );
    assert_eq!(
        fault(
            "",
            "default_species = \"deal\"",
            "default_species = \"oak\""
        ),
        CatalogError::UnknownDefaultSpecies {
            key: "oak".to_owned()
        }
    );
}

/// Every species a stock is sold in is one the catalogue holds, each listed
/// once.
#[test]
fn a_stock_is_sold_in_species_the_catalogue_holds() {
    assert_eq!(
        fault(STICK, "species = [\"deal\"]", "species = [\"oak\"]"),
        CatalogError::UnknownSpecies {
            stock: "stick".to_owned(),
            key: "oak".to_owned(),
        }
    );
    let (entry, fault_text) = out_of_order(fault(
        STICK,
        "species = [\"deal\"]",
        "species = [\"deal\", \"deal\"]",
    ));
    assert_eq!(entry, stock("stick"));
    assert!(fault_text.contains("lists a species twice"), "{fault_text}");

    for (written, text_fault) in [
        ("[\" deal\"]", TextFault::SpaceAtAnEnd),
        ("[\"deal \"]", TextFault::SpaceAtAnEnd),
        ("[\"\"]", TextFault::Empty),
    ] {
        assert_eq!(
            fault(
                STICK,
                "species = [\"deal\"]",
                &format!("species = {written}")
            ),
            CatalogError::BadText {
                entry: stock("stick"),
                field: "species",
                fault: text_fault,
            },
            "{written}"
        );
    }
}

// ---------------------------------------------------------------------------
// Names and keys
// ---------------------------------------------------------------------------

/// The milestone 0 review asked for this one. A name or a key with a space
/// at either end looks the same as one without and is a different key, so
/// it is refused wherever it is written. An entry whose own key is the
/// faulty one is named by its place, since its key cannot be trusted.
#[test]
fn a_name_or_a_key_with_a_space_at_either_end_is_refused() {
    let unnamed = |list: &'static str, position: usize| Entry::Unnamed { list, position };
    let cases: [(&str, &str, &str, Entry, &'static str); 14] = [
        (
            "",
            "designation = \"TEST 1\"",
            "designation = \" TEST 1\"",
            unnamed("source", 1),
            "designation",
        ),
        (
            "",
            "designation = \"TEST 1\"",
            "designation = \"TEST 1 \"",
            unnamed("source", 1),
            "designation",
        ),
        (
            "",
            "key = \"stick-thick\"",
            "key = \" stick-thick\"",
            unnamed("size", 1),
            "key",
        ),
        (
            "",
            "key = \"stick-wide\"",
            "key = \"stick-wide \"",
            unnamed("size", 2),
            "key",
        ),
        (
            "",
            "key = \"stick-lengths\"",
            "key = \"stick-lengths \"",
            unnamed("lengths", 1),
            "key",
        ),
        (
            "",
            "id = \"stick\"",
            "id = \" stick\"",
            unnamed("stock", 1),
            "id",
        ),
        (
            "",
            "id = \"panel\"",
            "id = \"panel \"",
            unnamed("stock", 2),
            "id",
        ),
        (
            STICK,
            "name = \"Stick\"",
            "name = \" Stick\"",
            stock("stick"),
            "name",
        ),
        (
            STICK,
            "name = \"Stick\"",
            "name = \"Stick \"",
            stock("stick"),
            "name",
        ),
        (
            "",
            "key = \"deal\"",
            "key = \"deal \"",
            unnamed("species", 1),
            "key",
        ),
        (
            DEAL,
            "name = \"Deal\"",
            "name = \" Deal\"",
            species("deal"),
            "name",
        ),
        // The same for the other text of a file: a citation is shown to the
        // user as it is written.
        (
            THICK,
            "cite.row = \"first row\"",
            "cite.row = \"first row \"",
            size("stick-thick"),
            "cite.row",
        ),
        (
            THICK,
            "cite.table = \"Table A\"",
            "cite.table = \" Table A\"",
            size("stick-thick"),
            "cite.table",
        ),
        (
            "",
            "title = \"A made-up table of sizes\"",
            "title = \"A made-up table of sizes \"",
            source("TEST 1"),
            "title",
        ),
    ];
    for (after, old, new, entry, field) in cases {
        assert_eq!(
            fault(after, old, new),
            CatalogError::BadText {
                entry,
                field,
                fault: TextFault::SpaceAtAnEnd,
            },
            "{new}"
        );
    }
}

/// A line break or a tab inside a name would break the line it is shown on.
/// TOML writes a tab as `\t`.
#[test]
fn a_name_with_a_tab_or_a_line_break_in_it_is_refused() {
    for (after, old, new, entry, field) in [
        (
            STICK,
            "name = \"Stick\"",
            "name = \"St\\tick\"",
            stock("stick"),
            "name",
        ),
        (
            DEAL,
            "name = \"Deal\"",
            "name = \"De\\nal\"",
            species("deal"),
            "name",
        ),
        (
            THICK,
            "cite.row = \"first row\"",
            "cite.row = \"first\\nrow\"",
            size("stick-thick"),
            "cite.row",
        ),
    ] {
        assert_eq!(
            fault(after, old, new),
            CatalogError::BadText {
                entry,
                field,
                fault: TextFault::ControlCharacter,
            },
            "{new}"
        );
    }
}

/// A name is at most 200 characters, as in a project.
#[test]
fn a_name_is_at_most_200_characters() {
    let long = "n".repeat(200);
    let as_long_as_may_be = changed(STICK, "name = \"Stick\"", &format!("name = \"{long}\""));
    assert!(Catalog::from_toml_str(&as_long_as_may_be).is_ok());

    assert_eq!(
        fault(STICK, "name = \"Stick\"", &format!("name = \"{long}n\"")),
        CatalogError::BadText {
            entry: stock("stick"),
            field: "name",
            fault: TextFault::TooLong,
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

/// A stock's `lengths` names a range or a size row by its key, so the two
/// kinds share one set of keys.
#[test]
fn a_range_key_is_used_once_and_by_no_size_row() {
    assert_eq!(
        fault("", "key = \"stick-lengths\"", "key = \"stick-wide\""),
        CatalogError::SharedKey {
            key: "stick-wide".to_owned()
        }
    );

    let twice = changed(
        "",
        "[[stock]]",
        "[[lengths]]\nkey = \"stick-lengths\"\n\
         measures = \"standard lengths\"\n\
         feet.from = \"4 ft\"\nfeet.to = \"8 ft\"\nfeet.step = \"2 ft\"\n\
         metric.from = \"1.2 m\"\nmetric.to = \"2.4 m\"\nmetric.step = \"0.6 m\"\n\
         cite.source = \"TEST 1\"\ncite.table = \"Section F\"\ncite.page = 7\n\
         cite.row = \"ninth row\"\n\n[[stock]]",
    );
    assert_eq!(
        error(&twice),
        CatalogError::Duplicate {
            entry: lengths("stick-lengths")
        }
    );
}

#[test]
fn a_stock_key_is_used_once() {
    let twice = format!(
        "{SOUND}\n[[stock]]\nid = \"stick\"\nname = \"Another stick\"\n\
         category = \"board\"\ngrain = \"along length\"\n\
         thickness = \"stick-thick\"\nwidth = \"stick-wide\"\n"
    );
    assert_eq!(
        error(&twice),
        CatalogError::Duplicate {
            entry: stock("stick")
        }
    );
}

#[test]
fn a_species_key_is_used_once() {
    assert_eq!(
        fault("", "key = \"ply\"", "key = \"deal\""),
        CatalogError::Duplicate {
            entry: species("deal")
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
    for (written, found) in [
        ("4", "4"),
        ("2", "2"),
        ("1", "1"),
        ("0", "0"),
        ("\"3\"", "\"3\""),
    ] {
        assert_eq!(
            fault("", "schema = 3", &format!("schema = {written}")),
            CatalogError::UnknownSchema {
                found: found.to_owned()
            },
            "{written}"
        );
    }
    assert_eq!(fault_without("", "schema = 3"), CatalogError::NoSchema);
}

/// The file milestone 0 shipped, as it was: schema 1, a stock entry named
/// by `name`, no `record`. This Kerf does not read it, and says so by its
/// version, not by the first field it would stumble on.
#[test]
fn a_schema_1_file_is_refused_for_its_version() {
    let milestone_0 = r#"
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
    assert_eq!(
        error(milestone_0),
        CatalogError::UnknownSchema {
            found: "1".to_owned()
        }
    );
}

/// A file from a later Kerf will hold fields this one does not know. The
/// answer must be "this is schema 4", not a complaint about the first new
/// field.
#[test]
fn a_newer_file_is_refused_for_its_version_not_for_its_new_fields() {
    let newer = changed("", "schema = 3", "schema = 4").replacen(
        "name = \"Stick\"",
        "name = \"Stick\"\nedge_radius = \"stick-edge\"",
        1,
    );
    assert_eq!(
        error(&newer),
        CatalogError::UnknownSchema {
            found: "4".to_owned()
        }
    );
}

/// A misspelt field must not be skipped in silence: the value its author
/// meant to give would be missing, or worse, a default would stand in.
#[test]
fn an_unknown_field_is_refused() {
    let unknown = |after: &str, old: &str, new: &str, word: &str, inside: Option<Entry>| {
        let (entry, message) = unread(fault(after, old, new));
        assert!(
            message.contains(&format!("unknown field `{word}`")),
            "{message}"
        );
        assert_eq!(entry, inside, "{word}");
    };
    // In a source, a size row, a citation, a range, a stock entry, a
    // species, the new-part table, and at the top.
    unknown(
        "",
        "edition = \"First\"",
        "editon = \"First\"",
        "editon",
        Some(source("TEST 1")),
    );
    unknown(
        THICK,
        "inch = \"1 in\"",
        "inches = \"1 in\"",
        "inches",
        Some(size("stick-thick")),
    );
    unknown(
        THICK,
        "cite.page = 3",
        "cite.pg = 3",
        "pg",
        Some(size("stick-thick")),
    );
    unknown(
        RUN,
        "feet.step = \"2 ft\"",
        "feet.every = \"2 ft\"",
        "every",
        Some(lengths("stick-lengths")),
    );
    unknown(
        STICK,
        "width = \"stick-wide\"",
        "width = \"stick-wide\"\nlength = \"stick-long\"",
        "length",
        Some(stock("stick")),
    );
    unknown(
        DEAL,
        "kind = \"softwood\"",
        "kind = \"softwood\"\ndensity = 450",
        "density",
        Some(species("deal")),
    );
    unknown(
        "",
        "free_width = \"4 in\"",
        "free_thickness = \"4 in\"",
        "free_thickness",
        Some(Entry::NewPart),
    );
    // A list Kerf does not know is no entry of any kind.
    unknown("", "[[stock]]", "[[stocks]]", "stocks", None);
    // The field nobody may add: the size in nanometres, typed a second time.
    unknown(
        THICK,
        "inch = \"1 in\"",
        "inch = \"1 in\"\nnm = 25400000",
        "nm",
        Some(size("stick-thick")),
    );
}

#[test]
fn text_that_is_not_toml_is_refused() {
    for text in ["", "schema = ", "[[size]", "schema = 3\nschema = 3\n"] {
        match Catalog::from_toml_str(text) {
            Err(CatalogError::Toml { .. } | CatalogError::NoSchema) => {}
            other => panic!("{text:?} gave {other:?}"),
        }
    }
}

// ---------------------------------------------------------------------------
// What an error says
// ---------------------------------------------------------------------------

/// The milestone 0 review asked for this one. The TOML reader says where in
/// the text a fault is, by line. The catalogue adds which entry that is, so
/// the person adding a size is told "size row `stick-wide`" and not only
/// "line 31".
#[test]
fn a_refusal_from_the_toml_reader_names_the_entry() {
    // A value of the wrong type, in the second size row.
    let (entry, message) = unread(fault(WIDE, "cite.page = 9", "cite.page = \"nine\""));
    assert_eq!(entry, Some(size("stick-wide")));
    assert!(message.contains("cite.page = \"nine\""), "{message}");

    // The same in every other kind of entry.
    for (after, old, new, inside) in [
        ("", "pages = 9", "pages = \"nine\"", source("TEST 1")),
        (
            RUN,
            "feet.step = \"2 ft\"",
            "feet.step = 2",
            lengths("stick-lengths"),
        ),
        (PANEL, "name = \"Panel\"", "name = 7", stock("panel")),
        (DEAL, "name = \"Deal\"", "name = 7", species("deal")),
        ("", "length = \"10 in\"", "length = 10", Entry::NewPart),
    ] {
        let (entry, _) = unread(fault(after, old, new));
        assert_eq!(entry, Some(inside), "{new}");
    }

    // A slip that leaves the text no longer TOML at all: a word with its
    // quotes left off. The entry above the slip is still named.
    let (entry, message) = unread(fault(PANEL, "grain = \"none\"", "grain = none"));
    assert_eq!(entry, Some(stock("panel")));
    assert!(message.contains("grain = none"), "{message}");

    // An entry with no name of its own is named by its place: the second
    // size row, with its key taken out.
    let keyless = changed("", "key = \"stick-wide\"\n", "");
    let keyless = changed_in(&keyless, "Table B", "cite.page = 9", "cite.page = \"nine\"");
    let (entry, _) = unread(error(&keyless));
    assert_eq!(
        entry,
        Some(Entry::Unnamed {
            list: "size",
            position: 2,
        })
    );

    // A fault in the lines at the top is in no entry.
    let (entry, _) = unread(fault(
        "",
        "default_species = \"deal\"",
        "default_species = 3",
    ));
    assert_eq!(entry, None);
}

/// What the reader's refusal says: the entry or the file, and then the
/// reader's own message with the line.
#[test]
fn a_refusal_from_the_toml_reader_starts_with_what_could_not_be_read() {
    let in_an_entry = fault(WIDE, "cite.page = 9", "cite.page = \"nine\"").to_string();
    assert!(
        in_an_entry.starts_with("size row `stick-wide` cannot be read.\n"),
        "{in_an_entry}"
    );

    let in_no_entry = error("schema = \n\tnot toml").to_string();
    assert!(
        in_no_entry.starts_with("the stock data file cannot be read.\n"),
        "{in_no_entry}"
    );
    assert!(in_no_entry.lines().count() > 1, "{in_no_entry}");
}

/// Each message names the entry and says what to do about it.
#[test]
fn a_message_names_the_entry_and_the_fault() {
    assert_eq!(
        CatalogError::NoCitation {
            entry: size("stick-thick")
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
        CatalogError::Missing {
            entry: Entry::NewPart,
            field: "free_width",
        }
        .to_string(),
        "the [new_part] table has no `free_width`, or it is empty"
    );
    assert_eq!(
        fault(WIDE, "cite.page = 9", "cite.page = 10").to_string(),
        "size row `stick-wide` cites page 10 of `TEST 1`, which has pages 1 to 9"
    );
    assert_eq!(
        fault(THICK, "inch = \"1 in\"", "inch = \"1 1/4 in\"").to_string(),
        "size row `stick-thick`: `inch` is \"1 1/4 in\" and `mm` is \"25.4 mm\", which are \
         6350000 nm apart. Going by the last place the source prints, they may differ by \
         50000 nm at most: one of the two was mistyped"
    );
    assert_eq!(
        fault(RUN, "metric.to = \"2.4 m\"", "metric.to = \"2.5 m\"").to_string(),
        "lengths entry `stick-lengths`: `feet.to` is \"8 ft\" and `metric.to` is \"2.5 m\", \
         which are 61600000 nm apart. Going by the last place the source prints, they may \
         differ by 50000000 nm at most: one of the two was mistyped"
    );
    assert_eq!(
        fault(
            STICK,
            "thickness = \"stick-thick\"",
            "thickness = \"stick-wide\""
        )
        .to_string(),
        "stock `stick`: `thickness` names the size row `stick-wide`, which measures a width \
         where a thickness belongs"
    );
    assert_eq!(
        fault(STICK, "thickness = \"stick-thick\"", "thickness = 1.5").to_string(),
        "stock `stick`: `thickness` is 1.5, where the key of a size row belongs. A stock \
         entry holds no sizes of its own: put the size in a [[size]] row with its citation, \
         and write that row's key here"
    );
    assert_eq!(
        fault(
            STICK,
            "thickness = \"stick-thick\"",
            "thickness = \"stick-thin\""
        )
        .to_string(),
        "stock `stick`: `thickness` names `stick-thin`, and the file has no [[size]] row with \
         that key"
    );
    assert_eq!(
        fault(
            STICK,
            "lengths = \"stick-lengths\"",
            "lengths = \"stick-long\""
        )
        .to_string(),
        "stock `stick`: `lengths` names `stick-long`, and the file has no [[lengths]] entry or \
         [[size]] row with that key"
    );
    assert_eq!(
        fault(THICK, "inch = \"1 in\"", "inch = \"1-1/4 in\"").to_string(),
        "size row `stick-thick`: `inch` is not a length: \"1-1/4 in\" is not a number Kerf can \
         read: write it like 24, 3/4, 1 1/2 or 38.1"
    );
    assert_eq!(
        fault(THICK, "inch = \"1 in\"", "inch = \"25.4 mm\"").to_string(),
        "size row `stick-thick`: `inch` is \"25.4 mm\", which is in the wrong unit: this field \
         holds the size as the source prints it in that unit, and ends in \" in\""
    );
    assert_eq!(
        fault(STICK, "name = \"Stick\"", "name = \"Stick \"").to_string(),
        "stock `stick`: `name` cannot start or end with a space"
    );
    assert_eq!(
        fault(STICK, "species = [\"deal\"]", "species = [\"oak\"]").to_string(),
        "stock `stick` is sold in the species `oak`, and no data file has a [[species]] with \
         that key"
    );
    assert_eq!(
        fault(POST_THICK, "nominal = \"6 in\"", "nominal = \"8 in\"").to_string(),
        "size row `post-thick`: `nominal` is not one of the nominal sizes the cited row covers, \
         which run from `off.from` to `off.to`"
    );
    assert_eq!(
        fault("", "schema = 3", "schema = 1").to_string(),
        "the stock data file says `schema = 1`, and this version of Kerf reads only `schema = 3`"
    );
    assert_eq!(
        fault("", "length = \"10 in\"", "length = \"3000 in\"").to_string(),
        "a project could not hold this catalogue: a stock's suggested length must be more than \
         nothing and at most 68719.476736 mm, and 3000 in is not"
    );
    // A fault in a built-in file says which file.
    assert_eq!(
        CatalogError::InFile {
            file: "softwood.toml",
            error: Box::new(CatalogError::NoPages {
                designation: "PS 20-25".to_owned()
            }),
        }
        .to_string(),
        "softwood.toml: source `PS 20-25`: `pages` is 0: write how many pages the file has, so \
         that each cited page can be checked against it"
    );
}
