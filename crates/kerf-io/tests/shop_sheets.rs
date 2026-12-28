// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the cut list says of a sheet's thickness.
//!
//! A sheet is sold by a name, and PS 1-22, Table 10, lets a sanded 3/4
//! panel come anywhere from 18.65 mm to 19.45 mm. Every sheet stock in the
//! catalogue comes within such a range (`sheet.toml`), and a part that
//! takes its sheet as it comes is drawn and listed at the least of it until
//! the user gives what the sheet measures. A dado sized from the list can
//! then be too tight. So a cut list that holds a part cut from sheet stock
//! says, once, that sheets vary and to measure yours and cut the joints
//! that take it to fit. Where some sheet part is listed at the least of its
//! stock's range, it says that too. The cut list is where a thickness is
//! read; the shopping list and the layout do not say it.
//!
//! The sentence names no size, so it is the same in every unit setting. It
//! stands after what the list says of hardwood and before what `~` means.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Command, Document, Length, PartId, Side, Sizing, Units};
use kerf_io::from_text;
use kerf_io::shop::table::{self, Layout, Table};
use kerf_io::shop::{Scope, cut_list, plan, shopping_list, words};
use kerf_joints::{Registry, derive};

const SAMPLE: &str = include_str!("../../../samples/reference-bench.kerf");

/// The reference bench's Top and Shelf, cut from its 3/4 plywood.
const PLYWOOD_PARTS: [u64; 2] = [15, 16];

fn bench(units: Units) -> Document {
    let mut document = from_text(SAMPLE).unwrap();
    document.apply(Command::SetUnits(units)).unwrap();
    document
}

fn tables(document: &Document, scope: &Scope) -> (Table, Table, Layout) {
    let derived = derive(document, &Registry::builtin());
    let list = cut_list(document, &derived, scope);
    let made = plan(document, &derived, scope);
    let buy = shopping_list(document, &made);
    (
        table::cut_list(document, &list),
        table::shopping_list(document, &made, &buy),
        table::layout(document, &made, &buy),
    )
}

/// The two sentences, written out by hand.
#[test]
fn what_the_cut_list_says_of_a_sheets_thickness() {
    assert_eq!(
        words::SHEETS_AT_THE_LEAST,
        "Sheets vary in thickness: a sheet part you have not measured is listed at the \
         thinnest its sheet may come. Measure your sheet and cut dados, grooves and rabbets \
         to fit it."
    );
    assert_eq!(
        words::SHEETS_VARY,
        "Sheets vary in thickness. Measure your sheet and cut dados, grooves and rabbets to \
         fit it."
    );
}

/// The bench's Top and Shelf take the 3/4 plywood as it comes, 18.65 mm to
/// 19.45 mm, so each is listed at 18.65 mm: `~47/64"`, `~0.7343"` and
/// `18.65 mm`. In each setting the cut list's notes are, in this order,
/// what it says of its hardwood, of its sheets, and of `~` (the plywood in
/// inches and the hardwood's 20.6375 mm in millimetres are not exact).
/// The shopping list and the layout do not say it.
#[test]
fn the_bench_says_its_sheets_vary_after_its_hardwood_and_before_the_mark() {
    for (units, shown) in [
        (Units::FractionalInches, "~47/64\""),
        (Units::DecimalInches, "~0.7343\""),
        (Units::Millimetres, "18.65 mm"),
    ] {
        let (cut, buy, laid) = tables(&bench(units), &Scope::Project);
        let printed = table::plain_text(&cut);
        assert!(printed.contains(shown), "{printed}");
        assert_eq!(
            cut.notes,
            [
                words::FINISHED_SIZES.to_owned(),
                words::SHEETS_AT_THE_LEAST.to_owned(),
                words::rounded_sizes(units),
            ],
            "{units:?}"
        );
        for said in [words::SHEETS_AT_THE_LEAST, words::SHEETS_VARY] {
            assert!(!buy.notes.iter().any(|note| note == said), "{units:?}");
            assert!(!laid.notes.iter().any(|note| note == said), "{units:?}");
        }
    }
}

/// The four legs alone: 4x4, no sheet part, so no word of sheets, and no
/// hardwood and no size with `~` either (3 1/2" and 35 1/4" are exact).
/// The layer Base holds the Shelf, a sheet part, and does say it.
#[test]
fn a_cut_list_with_no_sheet_part_does_not_say_it() {
    let legs = Scope::Parts((1..=4).map(PartId::new).collect());
    let (cut, _, _) = tables(&bench(Units::FractionalInches), &legs);
    assert!(cut.notes.is_empty(), "{:?}", cut.notes);

    let base = Scope::Layers(vec![kerf_core::LayerId::new(1)]);
    let (cut, _, _) = tables(&bench(Units::FractionalInches), &base);
    assert!(table::plain_text(&cut).contains("Shelf"));
    assert!(
        cut.notes
            .iter()
            .any(|note| note == words::SHEETS_AT_THE_LEAST),
        "{:?}",
        cut.notes
    );
}

/// Both plywood parts measured at 19 mm, inside the range: no sheet part
/// is listed at the least, so the list says only that sheets vary and to
/// measure. 19 mm is 47.87... sixty-fourths, `~3/4"`.
#[test]
fn measured_sheets_are_not_said_to_be_at_the_least() {
    let mut document = bench(Units::FractionalInches);
    for part in PLYWOOD_PARTS {
        document
            .apply(Command::SetSizing {
                part: PartId::new(part),
                side: Side::Thickness,
                sizing: Sizing::Own(Length::from_nm(19_000_000)),
            })
            .unwrap();
    }
    let (cut, _, _) = tables(&document, &Scope::Project);
    assert!(table::plain_text(&cut).contains("~3/4\""));
    assert_eq!(
        cut.notes,
        [
            words::FINISHED_SIZES.to_owned(),
            words::SHEETS_VARY.to_owned(),
            words::rounded_sizes(Units::FractionalInches),
        ]
    );

    // One of the two measured: the other is still at the least.
    let mut one = bench(Units::FractionalInches);
    one.apply(Command::SetSizing {
        part: PartId::new(PLYWOOD_PARTS[0]),
        side: Side::Thickness,
        sizing: Sizing::Own(Length::from_nm(19_000_000)),
    })
    .unwrap();
    let (cut, _, _) = tables(&one, &Scope::Project);
    assert_eq!(cut.notes[1], words::SHEETS_AT_THE_LEAST);
}
