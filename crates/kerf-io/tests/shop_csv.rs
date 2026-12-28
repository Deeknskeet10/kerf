// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The reference project's lists as CSV, byte for byte, in each of the
//! three unit settings (`docs/adr/0016-files-for-other-programs.md`,
//! "CSV"). Every row is written out by hand from the plan's tables: an
//! inch is 25.4 mm, so 58 in is 1473.2 mm and 13/16 in is 20.6375 mm,
//! which is 20.638 to the third place and not exact. The plywood's
//! 18.65 mm is 0.734252 in: ~47/64 and 0.7343, neither exact.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Command, Document, Point3, Units};
use kerf_io::from_text;
use kerf_io::shop::csv::{cell, cut_list_csv, shopping_list_csv};
use kerf_io::shop::{Scope, cut_list, plan, shopping_list};
use kerf_joints::made_up::{self, inches_64};
use kerf_joints::{Registry, derive};

const SAMPLE: &str = include_str!("../../../samples/reference-bench.kerf");

fn bench(units: Units) -> Document {
    let mut document = from_text(SAMPLE).unwrap();
    document.apply(Command::SetUnits(units)).unwrap();
    document
}

/// The file the rows make: the byte order mark, and each row ended by CRLF.
fn file(rows: &[&str]) -> String {
    let mut text = "\u{feff}".to_owned();
    for row in rows {
        text.push_str(row);
        text.push_str("\r\n");
    }
    text
}

fn cut_csv(document: &Document) -> String {
    let derived = derive(document, &Registry::builtin());
    cut_list_csv(document, &cut_list(document, &derived, &Scope::Project))
}

fn shopping_csv(document: &Document) -> String {
    let derived = derive(document, &Registry::builtin());
    let made = plan(document, &derived, &Scope::Project);
    shopping_list_csv(document, &shopping_list(document, &made))
}

#[test]
fn the_cut_list_in_fractional_inches() {
    let expected = file(&[
        "Species,Stock,Quantity,Names,Layers,Thickness,Width,Length to cut,Between shoulders,\
         Notes,Thickness (in),Width (in),Length to cut (in),Between shoulders (in)",
        "Douglas fir,2x4,4,\"Long apron (2), Long stretcher (2)\",Base,\"1 1/2\"\"\",\
         \"3 1/2\"\"\",\"58\"\"\",\"53\"\"\",,1.5,3.5,58,53",
        "Douglas fir,4x4,4,Leg,Base,\"3 1/2\"\"\",\"3 1/2\"\"\",\"35 1/4\"\"\",,,3.5,3.5,35.25,",
        "Fir plywood,3/4 plywood,1,Top,Top,\"~47/64\"\"\",\"24\"\"\",\"60\"\"\",,,0.7343,24,60,",
        "Fir plywood,3/4 plywood,1,Shelf,Base,\"~47/64\"\"\",\"24\"\"\",\"53\"\"\",,,0.7343,24,53,",
        "Hard maple,4/4 hardwood,2,Long edging,Top,\"13/16\"\"\",\"1 1/2\"\"\",\"60\"\"\",,,\
         0.8125,1.5,60,",
        "Hard maple,4/4 hardwood,2,Short edging,Top,\"13/16\"\"\",\"1 1/2\"\"\",\"25 5/8\"\"\",,,\
         0.8125,1.5,25.625,",
        "Spruce-pine-fir (SPF),2x4,2,Cross rail,Base,\"1 1/2\"\"\",\"3 1/2\"\"\",\"23 1/4\"\"\",\
         \"21\"\"\",,1.5,3.5,23.25,21",
        "Spruce-pine-fir (SPF),2x4,4,\"Short apron (2), Short stretcher (2)\",Base,\
         \"1 1/2\"\"\",\"3 1/2\"\"\",\"22\"\"\",\"17\"\"\",,1.5,3.5,22,17",
        "Spruce-pine-fir (SPF),2x4,1,Vise block,Base,\"1 1/2\"\"\",\"3 1/2\"\"\",\"9 1/2\"\"\",,,\
         1.5,3.5,9.5,",
        "Walnut,8/4 hardwood,1,Vise jaw,Top,\"1 3/4\"\"\",\"5\"\"\",\"18\"\"\",,,1.75,5,18,",
    ]);
    assert_eq!(cut_csv(&bench(Units::FractionalInches)), expected);
}

#[test]
fn the_cut_list_in_decimal_inches() {
    let expected = file(&[
        "Species,Stock,Quantity,Names,Layers,Thickness (in),Width (in),Length to cut (in),\
         Between shoulders (in),Notes",
        "Douglas fir,2x4,4,\"Long apron (2), Long stretcher (2)\",Base,1.5,3.5,58,53,",
        "Douglas fir,4x4,4,Leg,Base,3.5,3.5,35.25,,",
        "Fir plywood,3/4 plywood,1,Top,Top,0.7343,24,60,,rounded to the nearest 0.0001 in",
        "Fir plywood,3/4 plywood,1,Shelf,Base,0.7343,24,53,,rounded to the nearest 0.0001 in",
        "Hard maple,4/4 hardwood,2,Long edging,Top,0.8125,1.5,60,,",
        "Hard maple,4/4 hardwood,2,Short edging,Top,0.8125,1.5,25.625,,",
        "Spruce-pine-fir (SPF),2x4,2,Cross rail,Base,1.5,3.5,23.25,21,",
        "Spruce-pine-fir (SPF),2x4,4,\"Short apron (2), Short stretcher (2)\",Base,1.5,3.5,22,17,",
        "Spruce-pine-fir (SPF),2x4,1,Vise block,Base,1.5,3.5,9.5,,",
        "Walnut,8/4 hardwood,1,Vise jaw,Top,1.75,5,18,,",
    ]);
    assert_eq!(cut_csv(&bench(Units::DecimalInches)), expected);
}

#[test]
fn the_cut_list_in_millimetres() {
    let expected = file(&[
        "Species,Stock,Quantity,Names,Layers,Thickness (mm),Width (mm),Length to cut (mm),\
         Between shoulders (mm),Notes",
        "Douglas fir,2x4,4,\"Long apron (2), Long stretcher (2)\",Base,38.1,88.9,1473.2,1346.2,",
        "Douglas fir,4x4,4,Leg,Base,88.9,88.9,895.35,,",
        "Fir plywood,3/4 plywood,1,Top,Top,18.65,609.6,1524,,",
        "Fir plywood,3/4 plywood,1,Shelf,Base,18.65,609.6,1346.2,,",
        "Hard maple,4/4 hardwood,2,Long edging,Top,20.638,38.1,1524,,\
         rounded to the nearest 0.001 mm",
        "Hard maple,4/4 hardwood,2,Short edging,Top,20.638,38.1,650.875,,\
         rounded to the nearest 0.001 mm",
        "Spruce-pine-fir (SPF),2x4,2,Cross rail,Base,38.1,88.9,590.55,533.4,",
        "Spruce-pine-fir (SPF),2x4,4,\"Short apron (2), Short stretcher (2)\",Base,\
         38.1,88.9,558.8,431.8,",
        "Spruce-pine-fir (SPF),2x4,1,Vise block,Base,38.1,88.9,241.3,,",
        "Walnut,8/4 hardwood,1,Vise jaw,Top,44.45,127,457.2,,",
    ]);
    assert_eq!(cut_csv(&bench(Units::Millimetres)), expected);
}

/// What the hardwood rows say after the thickness.
const BUY_MORE: &str = "boards are sold whole, so buy more, allowing for ripping, jointing, \
                        end trim and defects.";

#[test]
fn the_shopping_list_in_fractional_inches() {
    // Maple: longest 60, widest 1 1/2; walnut: 18 and 5.
    let maple = format!(
        "\"the parts alone, at a rough thickness of 1\"\": {BUY_MORE} The longest part is \
         60\"\", the widest 1 1/2\"\".\""
    );
    let walnut = format!(
        "\"the parts alone, at a rough thickness of 2\"\": {BUY_MORE} The longest part is \
         18\"\", the widest 5\"\".\""
    );
    let expected = file(&[
        "Species,Stock,Quantity,Unit,Size,Notes,Size (in)",
        "Douglas fir,2x4,2,boards,\"120\"\"\",,120",
        "Douglas fir,4x4,141,inches in all,,\
         \"141 3/8\"\" with the 3 cuts between them; the longest part is 35 1/4\"\"; no lengths are listed for this stock, so it is not laid out\",",
        "Fir plywood,3/4 plywood,2,sheets,\"48\"\" x 96\"\"\",,48 x 96",
        &format!("Hard maple,4/4 hardwood,1.78,board feet in the parts,,{maple},"),
        "Spruce-pine-fir (SPF),2x4,1,boards,\"168\"\"\",,168",
        &format!("Walnut,8/4 hardwood,1.25,board feet in the parts,,{walnut},"),
    ]);
    assert_eq!(shopping_csv(&bench(Units::FractionalInches)), expected);
}

#[test]
fn the_shopping_list_in_decimal_inches_with_the_blade_left_out() {
    let mut document = bench(Units::DecimalInches);
    let saw = kerf_core::Saw {
        allow_kerf: false,
        ..document.saw()
    };
    document.apply(Command::SetSaw(saw)).unwrap();
    let maple = format!(
        "\"the parts alone, at a rough thickness of 1\"\": {BUY_MORE} The longest part is \
         60\"\", the widest 1.5\"\".\""
    );
    let walnut = format!(
        "\"the parts alone, at a rough thickness of 2\"\": {BUY_MORE} The longest part is \
         18\"\", the widest 5\"\".\""
    );
    // One sheet, and the SPF on one board of 144. Both are tight: the
    // sheet's one rip and the board's six cuts have nothing to spare.
    let expected = file(&[
        "Species,Stock,Quantity,Unit,Size (in),Notes",
        "Douglas fir,2x4,2,boards,120,",
        "Douglas fir,4x4,141,inches in all,,\
         \"the longest part is 35.25\"\"; no lengths are listed for this stock, so it is not laid out\"",
        "Fir plywood,3/4 plywood,1,sheets,48 x 96,1 sheet is tight: see the cutting layout",
        &format!("Hard maple,4/4 hardwood,1.78,board feet in the parts,,{maple}"),
        "Spruce-pine-fir (SPF),2x4,1,boards,144,1 board is tight: see the cutting layout",
        &format!("Walnut,8/4 hardwood,1.25,board feet in the parts,,{walnut}"),
    ]);
    assert_eq!(shopping_csv(&document), expected);
}

#[test]
fn the_shopping_list_in_millimetres() {
    let expected = file(&[
        "Species,Stock,Quantity,Unit,Size (mm),Notes",
        "Douglas fir,2x4,2,boards,3048,",
        "Douglas fir,4x4,3581.4,mm in all,,\
         \"3590.925 mm with the 3 cuts between them; the longest part is 895.35 mm; no lengths are listed for this stock, so it is \
         not laid out\"",
        "Fir plywood,3/4 plywood,2,sheets,1219.2 x 2438.4,",
        &format!(
            "Hard maple,4/4 hardwood,0.0042,m³ in the parts,,\
             \"the parts alone, at a rough thickness of 25.4 mm: {BUY_MORE} The longest \
             part is 1524 mm, the widest 38.1 mm.\""
        ),
        "Spruce-pine-fir (SPF),2x4,1,boards,4267.2,",
        &format!(
            "Walnut,8/4 hardwood,0.0029,m³ in the parts,,\
             \"the parts alone, at a rough thickness of 50.8 mm: {BUY_MORE} The longest \
             part is 457.2 mm, the widest 127 mm.\""
        ),
    ]);
    assert_eq!(shopping_csv(&bench(Units::Millimetres)), expected);
}

/// A name a spreadsheet would run as a formula gets an apostrophe in front,
/// and a name with a comma or a quote is quoted, its quotes doubled.
#[test]
fn a_name_is_never_run_as_a_formula() {
    let board = made_up::stock("board", inches_64(224), inches_64(48));
    let named = |id: u64, name: &str, length: i64| {
        made_up::part(
            id,
            name,
            &board,
            inches_64(length * 64),
            made_up::STANDING,
            Point3::default(),
        )
    };
    let document = made_up::document(
        vec![board.clone()],
        vec![
            named(1, "=HYPERLINK(\"http://example.invalid\",\"x\")", 30),
            named(2, "-leg", 20),
            named(3, "a, \"b\"", 10),
        ],
        Vec::new(),
    )
    .unwrap();
    let expected = file(&[
        "Species,Stock,Quantity,Names,Layers,Thickness,Width,Length to cut,Between shoulders,\
         Notes,Thickness (in),Width (in),Length to cut (in),Between shoulders (in)",
        "Made-up wood,Made-up board,1,\"'=HYPERLINK(\"\"http://example.invalid\"\",\"\"x\"\")\",\
         Parts,\"3/4\"\"\",\"3 1/2\"\"\",\"30\"\"\",,,0.75,3.5,30,",
        "Made-up wood,Made-up board,1,'-leg,Parts,\"3/4\"\"\",\"3 1/2\"\"\",\"20\"\"\",,,\
         0.75,3.5,20,",
        "Made-up wood,Made-up board,1,\"a, \"\"b\"\"\",Parts,\"3/4\"\"\",\"3 1/2\"\"\",\
         \"10\"\"\",,,0.75,3.5,10,",
    ]);
    assert_eq!(cut_csv(&document), expected);
}

/// A document refuses a name with a line break in it, so the cell is
/// tested alone: a line break, a carriage return, a comma and a quote
/// are each quoted, and each mark a formula starts with gets an
/// apostrophe.
#[test]
fn a_cell_is_quoted_and_guarded() {
    assert_eq!(cell("Leg"), "Leg");
    assert_eq!(cell("a, \"b\"\nc"), "\"a, \"\"b\"\"\nc\"");
    assert_eq!(cell("one\r\ntwo"), "\"one\r\ntwo\"");
    assert_eq!(cell("=1+1"), "'=1+1");
    assert_eq!(cell("+1"), "'+1");
    assert_eq!(cell("-1"), "'-1");
    assert_eq!(cell("@SUM(A1)"), "'@SUM(A1)");
    assert_eq!(cell("\tx"), "'\tx");
    assert_eq!(cell("\rx"), "\"'\rx\"");
    assert_eq!(cell("a=b"), "a=b");
    assert_eq!(cell(""), "");
}
