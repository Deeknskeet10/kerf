// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The PDF of the lists. What the pages say, read back by another program,
//! is checked by `nix/check-lists.sh`; here, what can be seen from inside:
//! the bytes repeat, the paper follows the units, a table that runs onto a
//! second page heads it again, and no name stops the export.

use kerf_core::{Command, Part, PartId, Units};
use kerf_joints::{Registry, derive};

use super::*;
use crate::from_text;
use crate::shop::{self, Scope};

const SAMPLE: &str = include_str!("../../../../../samples/reference-bench.kerf");

fn bench(units: Units) -> Document {
    let mut document = from_text(SAMPLE).unwrap();
    document.apply(Command::SetUnits(units)).unwrap();
    document
}

fn lists(document: &Document) -> (CutList, Plan, ShoppingList) {
    let derived = derive(document, &Registry::builtin());
    let list = shop::cut_list(document, &derived, &Scope::Project);
    let plan = shop::plan(document, &derived, &Scope::Project);
    let shopping = shop::shopping_list(document, &plan);
    (list, plan, shopping)
}

fn pdf(document: &Document) -> Vec<u8> {
    let (list, plan, shopping) = lists(document);
    lists_pdf(document, "reference-bench", &list, &plan, &shopping).unwrap()
}

fn set_out(document: &Document) -> Vec<Page> {
    let fonts = Fonts::new().unwrap();
    let (list, plan, shopping) = lists(document);
    pages(&fonts, document, &list, &plan, &shopping).1
}

fn texts(page: &Page) -> Vec<&str> {
    page.ops
        .iter()
        .filter_map(|op| match op {
            Op::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_same_project_gives_the_same_bytes() {
    let document = bench(Units::FractionalInches);
    let one = pdf(&document);
    assert!(one.starts_with(b"%PDF-"));
    assert_eq!(one, pdf(&document));
}

/// The file holds no time: krilla writes one only when given one, and the
/// words a PDF dates itself with are not in it.
#[test]
fn the_file_holds_no_time() {
    let bytes = pdf(&bench(Units::FractionalInches));
    let text = String::from_utf8_lossy(&bytes);
    for date in ["CreationDate", "ModDate", "CreateDate", "ModifyDate"] {
        assert!(!text.contains(date), "{date}");
    }
}

/// Letter is 612 x 792 points, 8 1/2 x 11 in at 72 to the inch; A4 is
/// 210 x 297 mm, 595.2756 x 841.8898 points.
#[test]
fn the_paper_follows_the_units() {
    for (units, paper) in [
        (Units::FractionalInches, LETTER),
        (Units::DecimalInches, LETTER),
        (Units::Millimetres, A4),
    ] {
        assert_eq!(super::paper(units), paper);
    }
    let letter = String::from_utf8_lossy(&pdf(&bench(Units::FractionalInches))).into_owned();
    assert!(letter.contains("/MediaBox[0 0 612 792]"), "Letter");
    let a4 = String::from_utf8_lossy(&pdf(&bench(Units::Millimetres))).into_owned();
    assert!(a4.contains("/MediaBox[0 0 595.2756 841.8898]"), "A4");
}

/// The lists in their order, each from a new page.
#[test]
fn the_lists_come_in_order_each_on_its_own_pages() {
    let pages = set_out(&bench(Units::FractionalInches));
    let lists: Vec<&str> = pages.iter().map(|page| page.list).collect();
    assert_eq!(
        lists,
        [words::CUT_LIST, words::SHOPPING_LIST, words::CUTTING_LAYOUT]
    );
    let cut = texts(&pages[0]);
    assert!(cut.contains(&"Douglas fir: 8 parts"), "{cut:?}");
    assert!(cut.contains(&"In all: 22 parts"), "{cut:?}");
    let layout = texts(&pages[2]);
    assert!(layout.contains(&"Long apron 58\""), "{layout:?}");
    assert!(layout.contains(&"3 3/4\" left over"), "{layout:?}");
    assert!(layout.contains(&"120\" (10 ft)"), "{layout:?}");
}

/// The reference bench with 60 more vise blocks, each 1/64 in longer than
/// the last, so that each is a line of its own: 70 lines of the cut list
/// cannot fit on one page of 10-point lines and 8-point rows, and the
/// second page starts again with the heading row.
#[test]
fn a_table_on_a_second_page_has_its_heading_row_again() {
    let mut document = bench(Units::FractionalInches);
    let block = document.part(PartId::new(22)).unwrap().clone();
    for extra in 1..=60 {
        let part = Part {
            id: PartId::new(100 + extra),
            length: Length::from_nm(block.length.nm() + i64::try_from(extra).unwrap() * 396_875),
            ..block.clone()
        };
        let at = document.parts().len();
        document.apply(Command::AddPart { part, at }).unwrap();
    }
    let pages = set_out(&document);
    let cut: Vec<&Page> = pages
        .iter()
        .filter(|page| page.list == words::CUT_LIST)
        .collect();
    assert!(cut.len() >= 2, "{}", cut.len());
    // The heading row is the first thing on each page: the same texts
    // as on the first, which begin with the first column's heading.
    let first = texts(cut[0]);
    let heading: Vec<&str> = first
        .iter()
        .take_while(|text| **text != "Douglas fir")
        .copied()
        .collect();
    assert_eq!(heading.first(), Some(&"Stock"));
    assert!(heading.contains(&"Notes"), "{heading:?}");
    // Every page that holds rows of the table; a page may hold only the
    // total and the notes after the last row.
    let mut with_rows = 0;
    for page in &cut[1..] {
        let said = texts(page);
        if said.len() > heading.len() {
            with_rows += 1;
            assert_eq!(&said[..heading.len()], &heading[..]);
        }
    }
    assert!(with_rows >= 1);
    // No row is lost: every one of the 70 lines' quantities and the 60
    // new lengths are on some page, each once.
    let all: Vec<&str> = cut.iter().flat_map(|page| texts(page)).collect();
    assert_eq!(all.iter().filter(|text| **text == "Vise block").count(), 61);
    // The bottom of every page's body holds nothing.
    let paper = super::paper(document.units());
    for page in &pages {
        for op in &page.ops {
            if let Op::Text { y, .. } = op {
                assert!(*y < paper.height - MARGIN - 10.0, "{y}");
            }
        }
    }
}

/// A name in Greek, one with an emoji, one with a character no font has,
/// and one long enough to wrap many times all export.
#[test]
fn any_name_exports() {
    let mut document = bench(Units::Millimetres);
    for (part, name) in [
        (1, "Πόδι τραπεζιού".to_owned()),
        (5, "Apron 🌲🪚".to_owned()),
        (9, "Stretcher \u{10fffd}".to_owned()),
        (22, "W".repeat(kerf_core::MAX_NAME_CHARS)),
    ] {
        document
            .apply(Command::SetPartName {
                part: PartId::new(part),
                name,
            })
            .unwrap();
    }
    let bytes = pdf(&document);
    assert!(bytes.starts_with(b"%PDF-"));
    let all: Vec<String> = set_out(&document)
        .iter()
        .flat_map(|page| {
            texts(page)
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(all.iter().any(|text| text.contains("Πόδι")), "{all:?}");
    assert!(all.iter().any(|text| text.contains('🌲')), "{all:?}");
}

/// A name of 200 characters with no space does not squeeze the sizes:
/// only the columns that wrap give way, so every size cell and every
/// heading word of the cut list stays on one line, and the name is broken
/// inside its own column. The vise block (part 22) is 1 1/2 x 3 1/2 x
/// 9 1/2, 38.1 x 88.9 x 241.3 mm.
#[test]
fn a_long_name_without_a_space_leaves_the_sizes_whole() {
    for (units, sizes) in [
        (
            Units::FractionalInches,
            [
                "1 1/2\"", "3 1/2\"", "9 1/2\"", "35 1/4\"", "~47/64\"", "25 5/8\"",
            ],
        ),
        (
            Units::Millimetres,
            [
                "38.1 mm",
                "88.9 mm",
                "241.3 mm",
                "895.35 mm",
                "~20.638 mm",
                "650.875 mm",
            ],
        ),
    ] {
        let mut document = bench(units);
        let name = "W".repeat(kerf_core::MAX_NAME_CHARS);
        document
            .apply(Command::SetPartName {
                part: PartId::new(22),
                name: name.clone(),
            })
            .unwrap();
        let pages = set_out(&document);
        let cut: Vec<&str> = pages
            .iter()
            .filter(|page| page.list == words::CUT_LIST)
            .flat_map(texts)
            .collect();
        for size in sizes {
            assert!(cut.contains(&size), "{size} is not one line: {cut:?}");
        }
        let words_seen: Vec<&str> = cut.iter().flat_map(|text| text.split(' ')).collect();
        for heading in [
            "Stock",
            "Quantity",
            "Names",
            "Thickness",
            "Width",
            "Length",
            "to",
            "cut",
            "Between",
            "shoulders",
            "Layers",
            "Notes",
        ] {
            assert!(
                words_seen.contains(&heading),
                "the heading word {heading} is broken: {cut:?}"
            );
        }
        // The name is all there, in pieces, each piece only W's.
        let pieces: String = cut
            .iter()
            .filter(|text| !text.is_empty() && text.chars().all(|letter| letter == 'W'))
            .copied()
            .collect();
        assert_eq!(pieces, name);
    }
}

#[test]
fn a_word_wider_than_its_column_is_cut_between_characters() {
    let fonts = Fonts::new().unwrap();
    let lines = wrap(&fonts, "a Longwordwithoutanyspaces b", 30.0, TEXT);
    assert!(lines.len() > 2, "{lines:?}");
    assert_eq!(
        lines.concat().replace(' ', ""),
        "aLongwordwithoutanyspacesb"
    );
    for line in &lines {
        assert!(
            fonts.width(line, TEXT) <= 30.0 || line.chars().count() == 1,
            "{line}"
        );
    }
    assert_eq!(wrap(&fonts, "", 30.0, TEXT), [""]);
}

/// The spline's size from the millimetre PDF, where "22.225 / mm" was
/// broken across two lines, and a board's length in feet, which could
/// break between `(10` and `ft)`: at every width from the widest piece
/// down, the PDF breaks only where [`words::unbroken`] lets it, so no line
/// ends with a number whose unit or fraction starts the next, nor starts
/// with an `x`. What may stay on one line is tested in `words` itself.
#[test]
fn no_width_breaks_a_length_from_its_unit() {
    let fonts = Fonts::new().unwrap();
    for text in [
        "3.175 mm x 101.6 mm x 22.225 mm",
        "1/4\" x 1 1/2\" x 2 7/16\"",
        "3 pieces, 609.6 mm in all (615.95 mm with the 2 cuts between them)",
        "2 of 120\" (10 ft), 1 of 96\" (8 ft)",
    ] {
        let pieces = words::unbroken(text);
        let narrowest = pieces
            .iter()
            .map(|piece| fonts.width(piece, TEXT))
            .fold(0.0, Pt::max);
        let whole = fonts.width(text, TEXT);
        let mut width = narrowest;
        while width <= whole {
            let lines = wrap(&fonts, text, width, TEXT);
            assert_eq!(lines.join(" "), text, "at {width}");
            // Each line is whole pieces: the pieces, in order, split
            // between the lines and nowhere inside one.
            let mut left = pieces.iter();
            for line in &lines {
                let mut joined = String::new();
                for piece in left.by_ref() {
                    if !joined.is_empty() {
                        joined.push(' ');
                    }
                    joined.push_str(piece);
                    if joined.len() >= line.len() {
                        break;
                    }
                }
                assert_eq!(&joined, line, "{width}: {lines:?}");
            }
            for pair in lines.windows(2) {
                let starts = pair[1].split(' ').next().unwrap();
                assert!(
                    !(starts == "mm" || starts == "ft)," || starts == "ft)" || starts == "x"),
                    "{width}: {lines:?}"
                );
            }
            width += 0.5;
        }
    }
}

/// A length along a bar: the longest board spans it all, half of it half,
/// and nothing nothing, in whole thousandths of a point.
#[test]
fn a_length_along_a_bar_is_to_scale() {
    let longest = Length::from_nm(168 * Length::NM_PER_INCH);
    assert_eq!(along(longest, longest, 400.0), 400.0);
    assert_eq!(
        along(Length::from_nm(84 * Length::NM_PER_INCH), longest, 400.0),
        200.0
    );
    assert_eq!(along(Length::ZERO, longest, 400.0), 0.0);
    // 1/8 of 168 is 1/1344 of the bar: 400 / 1344 = 0.29761..., 0.297
    // in whole thousandths.
    assert_eq!(
        along(Length::from_nm(Length::NM_PER_INCH / 8), longest, 400.0),
        0.297
    );
}

/// A part's label on its bar: its name and length inside it where they
/// fit; else its length alone inside it; else its name and length under
/// the bar. On a 144" board across a Letter page's 504 points, 60" is 210
/// points, 8" is 28 and 1/2" is 1.75.
#[test]
fn a_label_too_long_for_its_part_shortens_before_it_goes_under() {
    let document = bench(Units::FractionalInches);
    let fonts = Fonts::new().unwrap();
    let pager = Pager {
        fonts: &fonts,
        paper: LETTER,
        pages: Vec::new(),
        y: Pager::top(),
    };
    assert_eq!(pager.wide(), 504.0);
    let inch = |count: i64| Length::from_nm(count * Length::NM_PER_INCH);
    let stretcher = PartId::new(11);
    let piece = |length| shop::Piece {
        part: stretcher,
        length,
    };
    let board = shop::Board {
        length: inch(144),
        pieces: vec![
            piece(inch(60)),
            piece(inch(8)),
            piece(Length::from_nm(Length::NM_PER_INCH / 2)),
        ],
        left_over: Length::ZERO,
    };
    let layout = table::Layout {
        sections: Vec::new(),
        cut: Length::ZERO,
        notes: Vec::new(),
    };
    // What the three cases rest on, measured: the name and length fit in
    // 210 points and not in 28, the length alone fits in 28, and nothing
    // fits in 1.75.
    let named = fonts.width("Short stretcher 8\"", LABEL);
    assert!(named + 4.0 <= 210.0 && named + 4.0 > 28.0, "{named}");
    assert!(fonts.width("8\"", LABEL) + 4.0 <= 28.0);
    assert!(fonts.width("1/2\"", LABEL) + 4.0 > 1.75);

    let (labels, under) = labels(&pager, &document, &layout, &board, inch(144), 504.0);
    let said: Vec<(&str, Option<usize>)> = labels
        .iter()
        .map(|label| (label.text.as_str(), label.under))
        .collect();
    assert_eq!(
        said,
        [
            ("Short stretcher 60\"", None),
            ("8\"", None),
            ("Short stretcher 1/2\"", Some(0)),
        ]
    );
    assert_eq!(under, 1);
}

/// 150 more vise blocks of one size, each named for its number with a
/// long name: one line of the cut list whose names run past a page. The
/// row is split across pages, and every name is on one of them.
#[test]
fn a_row_taller_than_a_page_is_split_and_loses_nothing() {
    let mut document = bench(Units::FractionalInches);
    let block = document.part(PartId::new(22)).unwrap().clone();
    for extra in 1..=150 {
        let part = Part {
            id: PartId::new(100 + extra),
            name: format!("Block number {extra} of the long row of vise blocks"),
            ..block.clone()
        };
        let at = document.parts().len();
        document.apply(Command::AddPart { part, at }).unwrap();
    }
    let pages = set_out(&document);
    let cut: Vec<&Page> = pages
        .iter()
        .filter(|page| page.list == words::CUT_LIST)
        .collect();
    assert!(cut.len() >= 2, "{}", cut.len());
    // The names column's lines, page after page: they start where its
    // heading starts.
    let names_at = cut[0]
        .ops
        .iter()
        .find_map(|op| match op {
            Op::Text { x, text, .. } if text == "Names" => Some(*x),
            _ => None,
        })
        .unwrap();
    let all = cut
        .iter()
        .flat_map(|page| &page.ops)
        .filter_map(|op| match op {
            // The heading row, drawn again on each page, is not a name.
            Op::Text { x, text, .. } if (*x - names_at).abs() < 0.01 && text != "Names" => {
                Some(text.as_str())
            }
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" ");
    for extra in 1..=150 {
        assert!(
            all.contains(&format!("Block number {extra} of the long row")),
            "{extra}"
        );
    }
    assert!(pdf(&document).starts_with(b"%PDF-"));
}

/// What the made-up joints bring with them is set out on the pages of its
/// list: "Also make" under the cut list with its rows and notes, and
/// "Hardware" under the shopping list, in the words the command line uses.
#[test]
fn what_the_joints_bring_is_on_its_lists_pages() {
    let document = crate::shop::fixings::project();
    let derived = derive(&document, &crate::shop::fixings::registry());
    let list = shop::cut_list(&document, &derived, &Scope::Project);
    let plan = shop::plan(&document, &derived, &Scope::Project);
    let shopping = shop::shopping_list(&document, &plan);
    let fonts = Fonts::new().unwrap();
    let pages = pages(&fonts, &document, &list, &plan, &shopping).1;
    let on = |list: &str| -> Vec<&str> {
        pages
            .iter()
            .filter(|page| page.list == list)
            .flat_map(texts)
            .collect()
    };
    let cut = on(words::CUT_LIST);
    for said in [
        "Also make",
        "Sits in",
        "Loose tenons",
        "1/4\" x 1 1/2\" x 2\"",
        "Pegs",
        "1/4\" diameter, 1 3/4\" long",
    ] {
        assert!(cut.contains(&said), "{said} not on the cut list: {cut:?}");
    }
    let bought = on(words::SHOPPING_LIST);
    for said in [
        "Hardware",
        "Biscuits",
        "#20",
        "Dowels",
        "3/8\" diameter, 2\" long",
        "Screws",
        "1 1/4\" long",
    ] {
        assert!(
            bought.contains(&said),
            "{said} not on the shopping list: {bought:?}"
        );
    }
    // "Also make" comes after the parts' total; "Hardware" is on no page
    // of the cut list, nor "Also make" on the shopping list's.
    let total = cut
        .iter()
        .position(|text| *text == "In all: 6 parts")
        .unwrap();
    let also = cut.iter().position(|text| *text == "Also make").unwrap();
    assert!(total < also);
    assert!(!cut.contains(&"Hardware"));
    assert!(!bought.contains(&"Also make"));
}

/// A piece cut long to be trimmed is named so on the cut list's pages, as
/// the command line names it ("Peg, to trim", "Wedges, to trim", beside
/// "Peg", the same size cut to it), and the line on what to do with it is
/// under "Also make" once, its words in order wherever its lines break.
#[test]
fn a_piece_to_trim_says_so_on_the_pages() {
    let document = crate::shop::fixings::trims_project();
    let derived = derive(&document, &crate::shop::fixings::registry());
    let list = shop::cut_list(&document, &derived, &Scope::Project);
    let plan = shop::plan(&document, &derived, &Scope::Project);
    let shopping = shop::shopping_list(&document, &plan);
    let fonts = Fonts::new().unwrap();
    let pages = pages(&fonts, &document, &list, &plan, &shopping).1;
    let cut: Vec<&str> = pages
        .iter()
        .filter(|page| page.list == words::CUT_LIST)
        .flat_map(texts)
        .collect();
    for said in ["Peg", "Peg, to trim", "Wedges, to trim"] {
        assert!(cut.contains(&said), "{said} not on the cut list: {cut:?}");
    }
    let all = cut.join(" ");
    assert_eq!(all.matches(words::TO_TRIM).count(), 1, "{all}");
    let bought: Vec<&str> = pages
        .iter()
        .filter(|page| page.list == words::SHOPPING_LIST)
        .flat_map(texts)
        .collect();
    assert!(!bought.join(" ").contains("trim"), "{bought:?}");
}
