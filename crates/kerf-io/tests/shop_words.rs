// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the lists of the reference project say, word for word, in each of
//! the three unit settings. The numbers are the hand arithmetic of
//! `docs/milestone-3-plan.md`, turned into each unit by hand: an inch is
//! 25.4 mm, so 58 in is 1473.2 mm, 3 3/4 in is 95.25 mm, 168 in is
//! 4267.2 mm. The plywood's 18.65 mm is 0.73425... in, which is 47/64 to
//! the nearest sixty-fourth (46.99... of them) and 0.7343 to four places,
//! neither exact.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Command, Document, Saw, Units};
use kerf_io::from_text;
use kerf_io::shop::{Plan, ShoppingList, cut_list, plan, shopping_list, words};
use kerf_joints::{Registry, derive};

const SAMPLE: &str = include_str!("../../../samples/reference-bench.kerf");

fn bench(units: Units, allow_kerf: bool) -> Document {
    let mut document = from_text(SAMPLE).unwrap();
    document.apply(Command::SetUnits(units)).unwrap();
    let saw = Saw {
        allow_kerf,
        ..document.saw()
    };
    document.apply(Command::SetSaw(saw)).unwrap();
    document
}

fn lists(document: &Document) -> (kerf_io::shop::CutList, Plan, ShoppingList) {
    let derived = derive(document, &Registry::builtin());
    let list = cut_list(document, &derived, &kerf_io::shop::Scope::Project);
    let made = plan(document, &derived, &kerf_io::shop::Scope::Project);
    let buy = shopping_list(document, &made);
    (list, made, buy)
}

const FRACTIONAL: Units = Units::FractionalInches;
const DECIMAL: Units = Units::DecimalInches;
const MM: Units = Units::Millimetres;

#[test]
fn a_lines_names_layers_and_sizes() {
    for (units, sizes, plywood, shoulders) in [
        (
            FRACTIONAL,
            ["1 1/2\"", "3 1/2\"", "58\""],
            "~47/64\"",
            "53\"",
        ),
        (DECIMAL, ["1.5\"", "3.5\"", "58\""], "~0.7343\"", "53\""),
        (
            MM,
            ["38.1 mm", "88.9 mm", "1473.2 mm"],
            "18.65 mm",
            "1346.2 mm",
        ),
    ] {
        let document = bench(units, true);
        let (list, _, _) = lists(&document);
        let first = &list.lines[0];
        assert_eq!(words::names(first), "Long apron (2), Long stretcher (2)");
        assert_eq!(words::names(&list.lines[1]), "Leg");
        assert_eq!(words::layers(&document, first), "Base");
        assert_eq!(words::size(units, first.to_cut), sizes);
        assert_eq!(
            words::between_shoulders(units, first).as_deref(),
            Some(shoulders)
        );
        assert_eq!(words::between_shoulders(units, &list.lines[1]), None);
        assert_eq!(words::size(units, list.lines[2].to_cut)[0], plywood);
        assert!(words::notes(units, first).is_empty());
    }
}

#[test]
fn what_to_buy() {
    let expected = [
        (
            FRACTIONAL,
            [
                "2 of 120\" (10 ft)",
                "4 pieces, 141\" in all (141 3/8\" with the 3 cuts between them)",
                "2 sheets of 48\" x 96\"",
                "1.78 board feet in the parts",
                "1 of 168\" (14 ft)",
                "1.25 board feet in the parts",
            ],
            "the parts alone, at a rough thickness of 1\": boards are sold whole, so buy more, \
             allowing for ripping, jointing, end trim and defects. The longest part is 60\", \
             the widest 1 1/2\".",
        ),
        (
            DECIMAL,
            [
                "2 of 120\" (10 ft)",
                "4 pieces, 141\" in all (141.375\" with the 3 cuts between them)",
                "2 sheets of 48\" x 96\"",
                "1.78 board feet in the parts",
                "1 of 168\" (14 ft)",
                "1.25 board feet in the parts",
            ],
            "the parts alone, at a rough thickness of 1\": boards are sold whole, so buy more, \
             allowing for ripping, jointing, end trim and defects. The longest part is 60\", \
             the widest 1.5\".",
        ),
        (
            MM,
            [
                "2 of 3048 mm",
                "4 pieces, 3581.4 mm in all (3590.925 mm with the 3 cuts between them)",
                "2 sheets of 1219.2 mm x 2438.4 mm",
                "0.0042 m³ in the parts",
                "1 of 4267.2 mm",
                "0.0029 m³ in the parts",
            ],
            "the parts alone, at a rough thickness of 25.4 mm: boards are sold whole, so buy \
             more, allowing for ripping, jointing, end trim and defects. The longest part is \
             1524 mm, the widest 38.1 mm.",
        ),
    ];
    for (units, buys, maple) in expected {
        let document = bench(units, true);
        let (_, _, list) = lists(&document);
        let said: Vec<String> = list
            .lines
            .iter()
            .map(|line| words::buy(&document, line))
            .collect();
        assert_eq!(said, buys);
        // The 4x4's longest part, four legs of 35 1/4" (895.35 mm), is said
        // once: in its note, not in what to buy.
        let longest = match units {
            Units::FractionalInches => "35 1/4\"",
            Units::DecimalInches => "35.25\"",
            Units::Millimetres => "895.35 mm",
        };
        assert_eq!(
            words::shopping_notes(&document, &list.lines[1]),
            [format!(
                "the longest part is {longest}; no lengths are listed for this stock, so it is not \
                 laid out"
            )]
        );
        assert_eq!(
            words::counted_on(&document, &list.lines[3]).as_deref(),
            Some(maple)
        );
        assert_eq!(words::counted_on(&document, &list.lines[0]), None);
        assert!(
            list.lines
                .iter()
                .all(|line| words::left_out(&document, line).is_none())
        );
    }
    // One sheet with the blade left out.
    let document = bench(FRACTIONAL, false);
    let (_, _, list) = lists(&document);
    assert_eq!(
        words::buy(&document, &list.lines[2]),
        "1 sheet of 48\" x 96\""
    );
    assert_eq!(words::buy(&document, &list.lines[4]), "1 of 144\" (12 ft)");
}

#[test]
fn a_boards_length_is_in_feet_too_when_it_is_whole_feet() {
    let inches = |whole: i64| kerf_core::Length::from_nm(whole * kerf_core::Length::NM_PER_INCH);
    assert_eq!(
        words::board_length(FRACTIONAL, inches(120)),
        "120\" (10 ft)"
    );
    assert_eq!(words::board_length(DECIMAL, inches(96)), "96\" (8 ft)");
    assert_eq!(words::board_length(FRACTIONAL, inches(100)), "100\"");
    assert_eq!(words::board_length(MM, inches(120)), "3048 mm");
}

#[test]
fn a_board_and_a_sheet_in_the_layout() {
    for (units, fir, spf, sheet) in [
        (
            FRACTIONAL,
            "Board 1, 120\" (10 ft): Long apron 58\", Long apron 58\"; 3 3/4\" left over",
            "Board 1, 168\" (14 ft): Cross rail 23 1/4\", Cross rail 23 1/4\", Short apron 22\", \
             Short apron 22\", Short stretcher 22\", Short stretcher 22\", Vise block 9 1/2\"; \
             23 1/8\" left over",
            "Sheet 1: a strip 24\" wide for Top 60\"",
        ),
        (
            DECIMAL,
            "Board 1, 120\" (10 ft): Long apron 58\", Long apron 58\"; 3.75\" left over",
            "Board 1, 168\" (14 ft): Cross rail 23.25\", Cross rail 23.25\", Short apron 22\", \
             Short apron 22\", Short stretcher 22\", Short stretcher 22\", Vise block 9.5\"; \
             23.125\" left over",
            "Sheet 1: a strip 24\" wide for Top 60\"",
        ),
        (
            MM,
            "Board 1, 3048 mm: Long apron 1473.2 mm, Long apron 1473.2 mm; 95.25 mm left over",
            "Board 1, 4267.2 mm: Cross rail 590.55 mm, Cross rail 590.55 mm, Short apron \
             558.8 mm, Short apron 558.8 mm, Short stretcher 558.8 mm, Short stretcher \
             558.8 mm, Vise block 241.3 mm; 587.375 mm left over",
            "Sheet 1: a strip 609.6 mm wide for Top 1524 mm",
        ),
    ] {
        let document = bench(units, true);
        let (_, made, _) = lists(&document);
        assert_eq!(words::board(&document, 1, &made.boards[0].boards[0]), fir);
        assert_eq!(words::board(&document, 1, &made.boards[1].boards[0]), spf);
        assert_eq!(words::sheet(&document, 1, &made.sheets[0].sheets[0]), sheet);
        assert_eq!(words::unsure(&document, &made), None);
    }
    // With the blade left out the SPF board of 144 has nothing left, and
    // both strips are on one sheet.
    let document = bench(FRACTIONAL, false);
    let (_, made, _) = lists(&document);
    assert!(words::board(&document, 1, &made.boards[1].boards[0]).ends_with("; nothing left over"));
    assert_eq!(
        words::sheet(&document, 1, &made.sheets[0].sheets[0]),
        "Sheet 1: a strip 24\" wide for Top 60\"; a strip 24\" wide for Shelf 53\""
    );
}

#[test]
fn the_saw_and_what_the_layout_takes_for_granted() {
    let blade = kerf_core::Length::from_nm(kerf_core::Length::NM_PER_INCH / 8);
    let on = Saw {
        kerf: blade,
        allow_kerf: true,
    };
    let off = Saw {
        allow_kerf: false,
        ..on
    };
    assert_eq!(words::saw(FRACTIONAL, on), "blade 1/8\" wide, allowed for");
    assert_eq!(
        words::saw(FRACTIONAL, off),
        "blade 1/8\" wide, not allowed for"
    );
    assert_eq!(words::saw(DECIMAL, on), "blade 0.125\" wide, allowed for");
    assert_eq!(words::saw(MM, off), "blade 3.175 mm wide, not allowed for");
    assert_eq!(
        words::laid_out_for(FRACTIONAL, on),
        "Laid out for the saw: blade 1/8\" wide, allowed for."
    );
    assert_eq!(
        words::laid_out_for(FRACTIONAL, off),
        "Laid out for the saw: blade 1/8\" wide, not allowed for. Each cut between two parts \
         still takes that much from its board."
    );
    assert_eq!(
        words::SHEETS_COUNTED,
        "Sheets are counted by ripping each sheet lengthwise into strips, each as wide as its \
         widest part, and crosscutting the parts from each strip. No part is turned. A better \
         layout may need fewer sheets."
    );
    assert_eq!(
        words::BOARD_ENDS,
        "No end trim is allowed for. If a board's end is split or out of square, cut it off \
         first and check that the board still holds its parts, or buy the next length up."
    );
    assert_eq!(
        words::FINISHED_SIZES,
        "Sizes are finished sizes. From rough lumber, cut each part long and wide first, then \
         bring it to these sizes."
    );
    assert_eq!(
        words::NOT_SURE,
        "size not sure: a joint of this part does not fit, so this size leaves out anything \
         that joint would add. Do not cut this part until the joint fits."
    );
}

/// The tight board and sheet of the blade left out, in words: the SPF
/// board's 6 cuts take 6 x 1/8 = 3/4 (19.05 mm with a 3.175 mm blade) and
/// it has nothing left; the sheet's 1 rip takes 1/8 against nothing left
/// across its 48, which its two strips of 24 fill.
#[test]
fn a_tight_board_and_a_tight_full_sheet() {
    let measure = "a sheet may be a little under its stated size, so measure yours";
    for (units, board, rip) in [
        (
            FRACTIONAL,
            "tight: the 6 cuts between these parts take 3/4\" with a 1/8\" blade, and this \
             board has nothing to spare",
            "tight: the rip between these strips takes 1/8\" with a 1/8\" blade, and this \
             sheet has nothing to spare",
        ),
        (
            MM,
            "tight: the 6 cuts between these parts take 19.05 mm with a 3.175 mm blade, and \
             this board has nothing to spare",
            "tight: the rip between these strips takes 3.175 mm with a 3.175 mm blade, and \
             this sheet has nothing to spare",
        ),
    ] {
        let document = bench(units, false);
        let (_, made, list) = lists(&document);
        let saw = made.saw;
        assert_eq!(
            words::tight_board(units, &made.boards[1].boards[0], saw).as_deref(),
            Some(board)
        );
        assert_eq!(
            words::tight_board(units, &made.boards[0].boards[0], saw),
            None
        );
        let sheets = &made.sheets[0];
        let marks = sheets.marks(&sheets.sheets[0], saw);
        assert_eq!(
            words::sheet_marks(units, &marks, saw),
            [
                rip.to_owned(),
                format!("uses the sheet's full width: {measure}")
            ]
        );
        assert_eq!(
            words::tight_count(&list.lines[2]).as_deref(),
            Some("1 sheet is tight: see the cutting layout")
        );
        assert_eq!(
            words::tight_count(&list.lines[4]).as_deref(),
            Some("1 board is tight: see the cutting layout")
        );
        assert_eq!(words::tight_count(&list.lines[0]), None);
    }
}

/// The other forms by hand, with a 1/8 blade left out: one cut with 1/16
/// spare reads `the cut … takes 1/8"` and `has only 1/16" to spare`; a
/// strip of 3 parts has 2 crosscuts, which take 1/4; a strip with nothing
/// left along it uses the full length; two boards are `2 boards are tight`.
#[test]
fn the_other_forms_of_tight() {
    use kerf_core::{Length, PartId};
    use kerf_io::shop::{Board, Buy, Piece, SheetMarks, ShoppingLine, StripMarks};
    let inch = |sixteenths: i64| Length::from_nm(sixteenths * Length::NM_PER_INCH / 16);
    let saw = Saw {
        kerf: inch(2),
        allow_kerf: false,
    };
    let piece = |part: u64, length: Length| Piece {
        part: PartId::new(part),
        length,
    };
    let board = Board {
        length: inch(16 * 96),
        pieces: vec![piece(1, inch(16 * 48)), piece(2, inch(16 * 48 - 1))],
        left_over: inch(1),
    };
    assert_eq!(
        words::tight_board(FRACTIONAL, &board, saw).as_deref(),
        Some(
            "tight: the cut between these parts takes 1/8\" with a 1/8\" blade, and this board \
             has only 1/16\" to spare"
        )
    );
    let marks = SheetMarks {
        rips: 0,
        spare: inch(16 * 24),
        short_by: None,
        full_width: false,
        strips: vec![StripMarks {
            width: inch(16 * 24),
            cuts: 2,
            spare: Length::ZERO,
            short_by: Some(inch(4)),
            full_length: true,
        }],
    };
    assert_eq!(
        words::sheet_marks(FRACTIONAL, &marks, saw),
        [
            "tight: the 2 cuts along the 24\" strip take 1/4\" with a 1/8\" blade, and this \
             strip has nothing to spare",
            "the 24\" strip uses the sheet's full length: a sheet may be a little under its \
             stated size, so measure yours",
        ]
    );
    let line = ShoppingLine {
        species: kerf_core::SpeciesId::new("spf"),
        stock: kerf_core::StockId::new("2x4"),
        buy: Buy::Boards(vec![(inch(16 * 96), 2)]),
        left_out: Vec::new(),
        unsure: Vec::new(),
        tight: 2,
    };
    assert_eq!(
        words::tight_count(&line).as_deref(),
        Some("2 boards are tight: see the cutting layout")
    );
}
