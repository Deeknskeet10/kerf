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
                "141\" in all",
                "2 sheets of 48\" x 96\"",
                "1.78 board feet",
                "1 of 168\" (14 ft)",
                "1.25 board feet",
            ],
            "counted net on its rough thickness of 1\": nothing is added for waste, defects \
             or boards wider than the parts, and a yard will sell more",
        ),
        (
            DECIMAL,
            [
                "2 of 120\" (10 ft)",
                "141\" in all",
                "2 sheets of 48\" x 96\"",
                "1.78 board feet",
                "1 of 168\" (14 ft)",
                "1.25 board feet",
            ],
            "counted net on its rough thickness of 1\": nothing is added for waste, defects \
             or boards wider than the parts, and a yard will sell more",
        ),
        (
            MM,
            [
                "2 of 3048 mm",
                "3581.4 mm in all",
                "2 sheets of 1219.2 mm x 2438.4 mm",
                "0.0042 m³",
                "1 of 4267.2 mm",
                "0.0029 m³",
            ],
            "counted net on its rough thickness of 25.4 mm: nothing is added for waste, \
             defects or boards wider than the parts, and a yard will sell more",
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
                "the longest part is {longest}; no lengths are listed for this stock"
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
    assert_eq!(words::saw(FRACTIONAL, off), "blade 1/8\" wide, left out");
    assert_eq!(words::saw(DECIMAL, on), "blade 0.125\" wide, allowed for");
    assert_eq!(words::saw(MM, off), "blade 3.175 mm wide, left out");
    assert_eq!(
        words::SHEETS_COUNTED,
        "Sheets are counted by ripping strips the length of the sheet, widest parts first, \
         and fitting the strips across it. A tighter layout may need fewer."
    );
    assert_eq!(
        words::BOARD_ENDS,
        "The ends of each board are taken as square and sound. If yours need trimming, buy \
         longer."
    );
}
