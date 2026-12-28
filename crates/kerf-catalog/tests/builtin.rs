// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The built-in catalogue: the sizes Kerf ships, checked against sums done
//! by hand.
//!
//! The data files hold each size as its source prints it, as text. This
//! file holds each size a second time, in nanometres, worked out by hand
//! from the printed value with the arithmetic shown. Nothing here was
//! copied from what the loader gave. A size that is wrong in a data file,
//! or read from the wrong column, or given to the wrong stock, fails here.
//!
//! The arithmetic all rests on these, each exact:
//!
//!   1 in    = 25,400,000 nm
//!   1/2 in  = 12,700,000 nm
//!   1/4 in  =  6,350,000 nm
//!   3/4 in  = 19,050,000 nm
//!   1/16 in =  1,587,500 nm
//!   1 ft    = 12 x 25,400,000 = 304,800,000 nm
//!   1 mm    =  1,000,000 nm
//!
//! The rules a data file must meet are tested in `schema.rs`, on a made-up
//! file.

// The helpers below are not `#[test]` functions, so clippy.toml's exemption
// for tests does not reach them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_catalog::{Catalog, Extent, Measure};
use kerf_core::{
    Category, Contents, Dimension, Document, Grain, Layer, LayerId, Length, Part, PartId,
    Placement, Side, SizeNote, Sizing, SpeciesId, SpeciesKind, Stock, StockId, Units, size_notes,
};

fn builtin() -> Catalog {
    Catalog::builtin().unwrap()
}

fn stock<'a>(catalog: &'a Catalog, id: &str) -> &'a Stock {
    catalog
        .stock(&StockId::new(id))
        .unwrap_or_else(|| panic!("the catalogue has no stock `{id}`"))
}

fn nm(length: Length) -> i64 {
    length.nm()
}

/// A thickness as the table below holds it, in nanometres.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Thick {
    /// The stock comes at this thickness.
    At(i64),
    /// The stock comes anywhere from the first to the second, and the user
    /// measures the piece.
    From(i64, i64),
}

use Thick::{At, From};

/// Every stock in the catalogue, in library order: its key, its thickness,
/// and its width where the stock settles one.
///
/// Softwood, from the inch columns of PS 20-25 Table 3:
///
///   3/4 in    = 19,050,000
///   1 1/2 in  = 25,400,000 + 12,700,000 = 38,100,000
///   2 1/2 in  = 50,800,000 + 12,700,000 = 63,500,000
///   3 1/2 in  = 76,200,000 + 12,700,000 = 88,900,000
///   5 1/2 in  = 127,000,000 + 12,700,000 = 139,700,000
///   7 1/4 in  = 177,800,000 + 6,350,000 = 184,150,000
///   9 1/4 in  = 228,600,000 + 6,350,000 = 234,950,000
///   11 1/4 in = 279,400,000 + 6,350,000 = 285,750,000
///
/// The 6x6, by the table's rule for timbers, 1/2 in off the nominal size:
///
///   6 in - 1/2 in = 152,400,000 - 12,700,000 = 139,700,000
///
/// Hardwood, from the inch values of the handbook's Table 6-4, surfaced:
///
///   13/16 in  = 13 x 1,587,500 = 20,637,500
///   1 1/16 in = 25,400,000 + 1,587,500 = 26,987,500
///   1 5/16 in = 25,400,000 + 5 x 1,587,500 = 25,400,000 + 7,937,500 = 33,337,500
///   1 3/4 in  = 25,400,000 + 19,050,000 = 44,450,000
///   2 1/4 in  = 50,800,000 + 6,350,000 = 57,150,000
///   2 3/4 in  = 50,800,000 + 19,050,000 = 69,850,000
///   3 3/4 in  = 76,200,000 + 19,050,000 = 95,250,000
///
/// Plywood, from the millimetre values of PS 1-22 Table 10, the two columns
/// for sanded grades, minimum and maximum: each is the printed figure times
/// 1,000,000, so 18.65 mm = 18,650,000 and 19.45 mm = 19,450,000. A sheet
/// comes anywhere from the one to the other, so the table holds both ends.
/// (The most of one category is the least of the next where the table lists
/// both: 9.13, 12.30, 15.48 and 18.65 each stand twice.)
const EVERY_STOCK: [(&str, Thick, Option<i64>); 33] = [
    ("1x2", At(19_050_000), Some(38_100_000)),
    ("1x3", At(19_050_000), Some(63_500_000)),
    ("1x4", At(19_050_000), Some(88_900_000)),
    ("1x6", At(19_050_000), Some(139_700_000)),
    ("1x8", At(19_050_000), Some(184_150_000)),
    ("1x10", At(19_050_000), Some(234_950_000)),
    ("1x12", At(19_050_000), Some(285_750_000)),
    ("2x2", At(38_100_000), Some(38_100_000)),
    ("2x3", At(38_100_000), Some(63_500_000)),
    ("2x4", At(38_100_000), Some(88_900_000)),
    ("2x6", At(38_100_000), Some(139_700_000)),
    ("2x8", At(38_100_000), Some(184_150_000)),
    ("2x10", At(38_100_000), Some(234_950_000)),
    ("2x12", At(38_100_000), Some(285_750_000)),
    ("4x4", At(88_900_000), Some(88_900_000)),
    ("4x6", At(88_900_000), Some(139_700_000)),
    ("6x6", At(139_700_000), Some(139_700_000)),
    ("hardwood-4/4", At(20_637_500), None),
    ("hardwood-5/4", At(26_987_500), None),
    ("hardwood-6/4", At(33_337_500), None),
    ("hardwood-8/4", At(44_450_000), None),
    ("hardwood-10/4", At(57_150_000), None),
    ("hardwood-12/4", At(69_850_000), None),
    ("hardwood-16/4", At(95_250_000), None),
    ("plywood-1/4", From(5_950_000, 6_750_000), None),
    ("plywood-11/32", From(8_330_000, 9_130_000), None),
    ("plywood-3/8", From(9_130_000, 9_920_000), None),
    ("plywood-15/32", From(11_510_000, 12_300_000), None),
    ("plywood-1/2", From(12_300_000, 13_100_000), None),
    ("plywood-19/32", From(14_680_000, 15_480_000), None),
    ("plywood-5/8", From(15_480_000, 16_270_000), None),
    ("plywood-23/32", From(17_860_000, 18_650_000), None),
    ("plywood-3/4", From(18_650_000, 19_450_000), None),
];

// ---------------------------------------------------------------------------
// The whole catalogue
// ---------------------------------------------------------------------------

/// Loading runs every rule of `schema.rs` over the four data files, so this
/// one line is the schema test of the real data.
#[test]
fn the_built_in_catalogue_meets_every_rule() {
    builtin();
}

/// The whole list at once: which stock there is, in which order, and every
/// size. A stock added, lost, moved or resized shows here, and so does a
/// thickness that comes within a range read as one size, or the other way
/// round.
///
/// The order is the library's: boards, dimension lumber, the timber,
/// hardwood, sheets, and within each from thin to thick and then from
/// narrow to wide. So the 4x4 comes after every 2x, and 11/32 plywood
/// between 1/4 and 3/8. A sheet stands by the least it comes at.
#[test]
fn every_stock_has_the_size_worked_out_by_hand_and_stands_in_library_order() {
    let catalog = builtin();
    let loaded: Vec<(&str, Thick, Option<i64>)> = catalog
        .all_stock()
        .iter()
        .map(|stock| {
            let thickness = match stock.thickness {
                Dimension::Fixed(size) => At(nm(size)),
                Dimension::Range { least, most } => From(nm(least), nm(most)),
                Dimension::Free { .. } => panic!("{} settles no thickness", stock.id),
            };
            // No stock in the catalogue comes within a range of widths.
            let width = match stock.width {
                Dimension::Fixed(size) => Some(nm(size)),
                Dimension::Free { .. } => None,
                Dimension::Range { .. } => panic!("{} has a range of widths", stock.id),
            };
            (stock.id.as_str(), thickness, width)
        })
        .collect();
    assert_eq!(loaded, EVERY_STOCK);
}

/// The 2x4 that milestone 0 shipped is still 1 1/2 in by 3 1/2 in.
///
///   thickness  1 1/2 in = 25,400,000 + 12,700,000 = 38,100,000 nm
///   width      3 1/2 in = 76,200,000 + 12,700,000 = 88,900,000 nm
#[test]
fn the_2x4_is_38_100_000_nm_thick_and_88_900_000_nm_wide() {
    let catalog = builtin();
    let two_by_four = stock(&catalog, "2x4");
    assert_eq!(
        two_by_four.thickness,
        Dimension::Fixed(Length::from_nm(38_100_000))
    );
    assert_eq!(
        two_by_four.width,
        Dimension::Fixed(Length::from_nm(88_900_000))
    );
    assert_eq!(two_by_four.name, "2x4");
    assert_eq!(two_by_four.category, Category::Dimension);
}

/// Sample sizes of each softwood group, one by one, so that a failure names
/// the stock.
///
///   1x6  3/4 in by 5 1/2 in    = 19,050,000 by 139,700,000
///   2x8  1 1/2 in by 7 1/4 in  = 38,100,000 by 184,150,000
///   4x4  3 1/2 in each way     = 88,900,000 by 88,900,000
///   6x6  5 1/2 in each way     = 139,700,000 by 139,700,000
#[test]
fn sample_softwood_sizes() {
    let catalog = builtin();
    for (id, thickness, width) in [
        ("1x6", 19_050_000, 139_700_000),
        ("2x8", 38_100_000, 184_150_000),
        ("4x4", 88_900_000, 88_900_000),
        ("6x6", 139_700_000, 139_700_000),
    ] {
        let found = stock(&catalog, id);
        assert_eq!(found.thickness.fixed().map(nm), Some(thickness), "{id}");
        assert_eq!(found.width.fixed().map(nm), Some(width), "{id}");
    }
}

// ---------------------------------------------------------------------------
// Which printed column a size came from
// ---------------------------------------------------------------------------

/// Softwood sizes come from the inch column. PS 20-25 says its inch values
/// are the ones that count and rounds its millimetres to 0.1 mm, so the two
/// columns give different nanometres wherever the inch value does not come
/// out to a tenth of a millimetre. Each line below is such a size: the
/// first number is the inch value, the second what the millimetre column
/// would have given.
///
///   3/4 in    = 19,050,000    the table prints 19.1 mm  = 19,100,000
///   7 1/4 in  = 184,150,000   the table prints 184.2 mm = 184,200,000
///   9 1/4 in  = 234,950,000   the table prints 235.0 mm = 235,000,000
///   11 1/4 in = 285,750,000   the table prints 285.8 mm = 285,800,000
#[test]
fn softwood_sizes_are_the_inch_values_and_not_the_rounded_millimetres() {
    let catalog = builtin();
    let width = |id: &str| stock(&catalog, id).width.fixed().map(nm).unwrap();
    let thickness = |id: &str| stock(&catalog, id).thickness.fixed().map(nm).unwrap();

    for (id, from_inches, from_millimetres) in [
        ("1x8", 184_150_000, 184_200_000),
        ("2x8", 184_150_000, 184_200_000),
        ("1x10", 234_950_000, 235_000_000),
        ("2x10", 234_950_000, 235_000_000),
        ("1x12", 285_750_000, 285_800_000),
        ("2x12", 285_750_000, 285_800_000),
    ] {
        assert_eq!(width(id), from_inches, "{id}");
        assert_ne!(width(id), from_millimetres, "{id}");
    }
    assert_eq!(thickness("1x6"), 19_050_000);
    assert_ne!(thickness("1x6"), 19_100_000);

    // Every softwood size is a whole number of 1/64 in, which a size from
    // the millimetre column would not be. 1/64 in = 396,875 nm.
    for found in catalog.all_stock() {
        if matches!(
            found.category,
            Category::Board | Category::Dimension | Category::Timber
        ) {
            for side in [found.thickness, found.width] {
                assert_eq!(nm(side.fixed().unwrap()) % 396_875, 0, "{}", found.id);
            }
        }
    }
}

/// Plywood is the other way round: PS 1-22 says its millimetres count, and
/// gives inches to three places for information. Both ends of a sheet's
/// thickness are the millimetre figures.
///
/// The least:
///
///   18.65 mm = 18,650,000   the table prints 0.734 in
///                           = 0.734 x 25,400,000 = 18,643,600
///   12.30 mm = 12,300,000   the table prints 0.484 in
///                           = 0.484 x 25,400,000 = 12,293,600
///   5.95 mm  = 5,950,000    the table prints 0.234 in
///                           = 0.234 x 25,400,000 = 5,943,600
///
/// The most:
///
///   19.45 mm = 19,450,000   the table prints 0.766 in
///                           = 0.766 x 25,400,000 = 19,456,400
///   13.10 mm = 13,100,000   the table prints 0.516 in
///                           = 0.516 x 25,400,000 = 13,106,400
///   6.75 mm  = 6,750,000    the table prints 0.266 in
///                           = 0.266 x 25,400,000 = 6,756,400
#[test]
fn plywood_thicknesses_are_the_millimetre_values_and_not_the_rounded_inches() {
    let catalog = builtin();
    for (id, least, most) in [
        (
            "plywood-3/4",
            (18_650_000, 18_643_600),
            (19_450_000, 19_456_400),
        ),
        (
            "plywood-1/2",
            (12_300_000, 12_293_600),
            (13_100_000, 13_106_400),
        ),
        (
            "plywood-1/4",
            (5_950_000, 5_943_600),
            (6_750_000, 6_756_400),
        ),
    ] {
        let Dimension::Range {
            least: thinnest,
            most: thickest,
        } = stock(&catalog, id).thickness
        else {
            panic!("{id} does not come within a range of thickness");
        };
        for (loaded, (from_millimetres, from_inches)) in [(thinnest, least), (thickest, most)] {
            assert_eq!(nm(loaded), from_millimetres, "{id}");
            assert_ne!(nm(loaded), from_inches, "{id}");
        }
    }
}

/// Hardwood thicknesses are the inch values. The handbook's millimetres are
/// whole numbers: 13/16 in is 20.6375 mm and it prints 21.
///
///   13/16 in = 20,637,500   and not 21 mm = 21,000,000
///   1 3/4 in = 44,450,000   and not 44 mm = 44,000,000
#[test]
fn hardwood_thicknesses_are_the_inch_values_and_not_the_whole_millimetres() {
    let catalog = builtin();
    for (id, from_inches, from_millimetres) in [
        ("hardwood-4/4", 20_637_500, 21_000_000),
        ("hardwood-8/4", 44_450_000, 44_000_000),
    ] {
        let thickness = stock(&catalog, id).thickness.fixed().map(nm);
        assert_eq!(thickness, Some(from_inches), "{id}");
        assert_ne!(thickness, Some(from_millimetres), "{id}");
    }
}

// ---------------------------------------------------------------------------
// Timber
// ---------------------------------------------------------------------------

/// The 6x6 is the one stock whose size is worked out and not copied: Table 3
/// prints no size for a timber, only "1/2 off" for nominal 5 and 6. The row
/// keeps the two parts of the sum, and this test does the sum again.
///
///   nominal  6 in   = 6 x 25,400,000 = 152,400,000
///   off      1/2 in = 12,700,000
///   size     152,400,000 - 12,700,000 = 139,700,000, which is 5 1/2 in
#[test]
fn the_6x6_is_its_nominal_size_less_what_the_cited_row_takes_off() {
    let catalog = builtin();
    let id = StockId::new("6x6");
    let six_by_six = stock(&catalog, "6x6");
    let rows = catalog.rows_of(&id).unwrap();

    for (row, side) in [
        (rows.thickness(), six_by_six.thickness),
        (rows.width().unwrap(), six_by_six.width),
    ] {
        let rule = row.rule().expect("a timber row is a rule");
        assert_eq!(nm(rule.nominal()), 152_400_000);
        assert_eq!(nm(rule.off()), 12_700_000);
        assert_eq!(nm(row.length()), 152_400_000 - 12_700_000);
        assert_eq!(nm(row.length()), 139_700_000);
        assert_eq!(side, Dimension::Fixed(row.length()));
        assert_eq!(row.citation().table(), "Table 3");
        assert_eq!(row.citation().page(), 15);
    }
    assert_eq!(
        rows.thickness().citation().row(),
        "Timbers, 5 and 6 thick, minimum dressed, dry and green"
    );
    assert_eq!(
        rows.width().unwrap().citation().row(),
        "Timbers, 5 and 6 wide, minimum dressed, dry and green"
    );
    assert_eq!(six_by_six.category, Category::Timber);

    // No other stock is worked out.
    for found in catalog.all_stock() {
        let rows = catalog.rows_of(&found.id).unwrap();
        let worked_out = rows.thickness().rule().is_some();
        assert_eq!(worked_out, found.id == id, "{}", found.id);
    }
}

/// A timber is not called dry. PS 20-25 defines dry lumber only for less
/// than nominal 5 in thick (section 2.7), and its note there says that
/// timbers are often manufactured and sold without drying. For nominal 5
/// and 6, Table 3 takes the same 1/2 in off in its dry and its green
/// columns, so the size is the same either way and the catalogue says that.
///
/// So every timber's rows measure "the same green or dry", no other stock's
/// do, and the line a timber carries has no "dry" that stands alone and
/// ends by saying how timbers are sold. "Often" is the standard's word.
#[test]
fn a_timber_is_the_same_size_green_or_dry_and_is_not_called_dry() {
    let catalog = builtin();
    let mut timbers = 0;
    for found in catalog.all_stock() {
        let rows = catalog.rows_of(&found.id).unwrap();
        let is_timber = found.category == Category::Timber;
        for row in [Some(rows.thickness()), rows.width()].into_iter().flatten() {
            assert_eq!(
                row.measures() == Measure::MinimumDressedGreenOrDry,
                is_timber,
                "{}",
                found.id
            );
        }
        let says_often_green = found.source.ends_with(" Timbers are often sold green.");
        assert_eq!(
            says_often_green, is_timber,
            "{}: {}",
            found.id, found.source
        );
        if is_timber {
            timbers += 1;
            assert!(
                found.source.contains("the same green or dry"),
                "{}",
                found.source
            );
            assert!(!found.source.contains("size, dry"), "{}", found.source);
            assert!(!found.source.contains("usually"), "{}", found.source);
        }
    }
    // The 6x6 is the one timber listed.
    assert_eq!(timbers, 1);
    assert_eq!(
        Measure::MinimumDressedGreenOrDry.as_str(),
        "minimum dressed size, the same green or dry"
    );
}

// ---------------------------------------------------------------------------
// Sheets
// ---------------------------------------------------------------------------

/// A plywood row prints a least and a most, and the sheet comes anywhere
/// from the one to the other: its thickness is that range, both ends from
/// the row, and never one fixed size. Both are the millimetre figures of
/// Table 10's columns for sanded grades, times 1,000,000.
#[test]
fn each_plywood_sheet_comes_between_the_least_and_the_most_of_its_row() {
    let catalog = builtin();
    for (id, least, most) in [
        ("plywood-1/4", 5_950_000, 6_750_000),
        ("plywood-11/32", 8_330_000, 9_130_000),
        ("plywood-3/8", 9_130_000, 9_920_000),
        ("plywood-15/32", 11_510_000, 12_300_000),
        ("plywood-1/2", 12_300_000, 13_100_000),
        ("plywood-19/32", 14_680_000, 15_480_000),
        ("plywood-5/8", 15_480_000, 16_270_000),
        ("plywood-23/32", 17_860_000, 18_650_000),
        ("plywood-3/4", 18_650_000, 19_450_000),
    ] {
        let rows = catalog.rows_of(&StockId::new(id)).unwrap();
        let row = rows.thickness();
        assert_eq!(nm(row.length()), least, "{id}");
        assert_eq!(row.most().map(nm), Some(most), "{id}");
        assert_eq!(row.measures(), Measure::MinimumSandedPanel, "{id}");
        assert_eq!(row.citation().source(), "PS 1-22", "{id}");
        assert_eq!(row.citation().table(), "Table 10", "{id}");
        assert_eq!(row.citation().page(), 44, "{id}");

        let sheet = stock(&catalog, id);
        assert_eq!(
            sheet.thickness,
            Dimension::Range {
                least: Length::from_nm(least),
                most: Length::from_nm(most),
            },
            "{id}"
        );
        // What the stock comes at until it is measured is the least, and
        // the most it gives is the row's most.
        assert_eq!(sheet.thickness.fixed().map(nm), Some(least), "{id}");
        assert_eq!(sheet.thickness.starting().nm(), least, "{id}");
        assert_eq!(sheet.thickness.most().map(nm), Some(most), "{id}");
    }

    // Only a sheet comes within a range. Lumber comes at one thickness.
    for found in catalog.all_stock() {
        let ranged = matches!(found.thickness, Dimension::Range { .. });
        assert_eq!(ranged, found.category == Category::Sheet, "{}", found.id);
        assert!(
            !matches!(found.width, Dimension::Range { .. }),
            "{}",
            found.id
        );
    }
}

/// What the woodworking review of milestone 1 found, on the catalogue's own
/// 3/4 plywood. PS 1-22 Table 10 lets a sanded 3/4 panel measure from
/// 18.65 mm to 19.45 mm, which is 18,650,000 nm to 19,450,000 nm.
///
/// - A user measures a sheet at 3/4 in and types it. 3/4 in = 19,050,000 nm
///   lies inside the row, so there is nothing to say: it is not "thicker
///   than its stock".
/// - The two ends themselves, and a nanometre inside each, say nothing.
/// - A user types 23/32 in. 1/32 in = 793,750 nm, so 23/32 in = 23 x 793,750
///   = 18,256,250 nm, which is 393,750 nm under the least. No 3/4 sheet is
///   made that thin, and nobody planes plywood: the note says the stock is
///   not made so, and not "planed". (23/32 is the next category down, which
///   tops out at this one's least.)
/// - 25/32 in = 25 x 793,750 = 19,843,750 nm is 393,750 nm over the most:
///   thicker than the stock, said against the most.
///
/// In fractional inches the two ends are shown as the nearest 64th, marked
/// as rounded. One 64th is 396,875 nm. 47 of them are 18,653,125, which is
/// 3,125 over the least; 49 are 19,446,875, which is 3,125 under the most.
#[test]
fn a_measured_plywood_thickness_inside_the_row_is_the_sheet_as_it_comes() {
    let catalog = builtin();
    let sheet = stock(&catalog, "plywood-3/4");
    let mut top = Part::of_stock(
        PartId::new(1),
        "Top",
        sheet,
        sheet.species[0].clone(),
        LayerId::new(1),
        Placement::default(),
    );
    // As the stock comes: drawn at the least, with nothing to say.
    assert_eq!(top.thickness, Sizing::Stock);
    assert_eq!(nm(top.size(sheet).thickness), 18_650_000);
    assert_eq!(size_notes(&top, sheet), []);

    for within in [19_050_000, 18_650_000, 18_650_001, 19_449_999, 19_450_000] {
        top.thickness = Sizing::Own(Length::from_nm(within));
        assert_eq!(size_notes(&top, sheet), [], "{within} nm");
        assert_eq!(nm(top.size(sheet).thickness), within);
    }

    top.thickness = Sizing::Own(Length::from_nm(18_256_250));
    let notes = size_notes(&top, sheet);
    assert_eq!(
        notes,
        [SizeNote::SmallerThanStock {
            side: Side::Thickness,
            least: Length::from_nm(18_650_000),
            part: Length::from_nm(18_256_250),
        }]
    );
    assert_eq!(
        notes[0].describe(Units::FractionalInches),
        "thinner than the stock is made: 23/32\" against at least ~47/64\""
    );
    assert_eq!(
        notes[0].describe(Units::Millimetres),
        // 18,256,250 nm is 18.25625 mm, and three places write 18.256.
        "thinner than the stock is made: ~18.256 mm against at least 18.65 mm"
    );

    top.thickness = Sizing::Own(Length::from_nm(19_843_750));
    let notes = size_notes(&top, sheet);
    assert_eq!(
        notes,
        [SizeNote::LargerThanStock {
            side: Side::Thickness,
            stock: Length::from_nm(19_450_000),
            part: Length::from_nm(19_843_750),
        }]
    );
    assert_eq!(
        notes[0].describe(Units::FractionalInches),
        "thicker than its stock: 25/32\" against ~49/64\""
    );
}

/// A sheet comes within a range of thickness and leaves the width to the
/// part, up to the width of the sheet. Its one length is the sheet's.
///
///   48 in = 48 x 25,400,000 = 1,219,200,000   (the standard's 1220 mm
///           would be 1,220,000,000, which is 0.8 mm more than the sheet)
///   96 in = 96 x 25,400,000 = 2,438,400,000   (and not 2,440,000,000)
///   24 in = 24 x 25,400,000 = 609,600,000, where a new part starts
#[test]
fn a_plywood_sheet_is_48_in_by_96_in_and_its_width_is_the_parts_own() {
    let catalog = builtin();
    let sheets: Vec<&Stock> = catalog
        .all_stock()
        .iter()
        .filter(|stock| stock.category == Category::Sheet)
        .collect();
    assert_eq!(sheets.len(), 9);
    for sheet in sheets {
        assert_eq!(
            sheet.width,
            Dimension::Free {
                suggested: Length::from_nm(609_600_000),
                most: Some(Length::from_nm(1_219_200_000)),
            },
            "{}",
            sheet.id
        );
        assert_eq!(
            sheet.lengths,
            [Length::from_nm(2_438_400_000)],
            "{}",
            sheet.id
        );
        // The face grain runs along the sheet's length.
        assert_eq!(sheet.grain, Grain::AlongLength, "{}", sheet.id);

        let rows = catalog.rows_of(&sheet.id).unwrap();
        let width = rows.width().unwrap();
        let length = rows.length().unwrap();
        assert_eq!(width.extent(), Extent::Width);
        assert_eq!(length.extent(), Extent::Length);
        for row in [width, length] {
            assert_eq!(row.measures(), Measure::GradedPanelSize);
            assert_eq!(row.citation().source(), "PS 1-22");
            assert_eq!(row.citation().table(), "Section 5.4");
            assert_eq!(row.citation().page(), 16);
        }
        assert!(rows.lengths().is_none());
    }
}

// ---------------------------------------------------------------------------
// Hardwood
// ---------------------------------------------------------------------------

/// Hardwood comes in random widths, so the width is the part's own with no
/// most, and a new part starts 6 in wide.
///
///   6 in = 6 x 25,400,000 = 152,400,000
#[test]
fn hardwood_settles_a_thickness_and_leaves_the_width_free() {
    let catalog = builtin();
    let boards: Vec<&Stock> = catalog
        .all_stock()
        .iter()
        .filter(|stock| stock.category == Category::Hardwood)
        .collect();
    assert_eq!(boards.len(), 7);
    for board in boards {
        assert_eq!(
            board.width,
            Dimension::Free {
                suggested: Length::from_nm(152_400_000),
                most: None,
            },
            "{}",
            board.id
        );
        let rows = catalog.rows_of(&board.id).unwrap();
        assert!(rows.width().is_none(), "{}", board.id);
        assert_eq!(rows.thickness().measures(), Measure::StandardSurfaced);
    }
}

/// A hardwood board is named by its rough thickness in quarters of an inch,
/// and the row it names must be the one for that rough thickness. Each row
/// is cited by its rough size, so the two can be held together:
///
///   4/4 = 1 in, 5/4 = 1 1/4 in, 6/4 = 1 1/2 in, 8/4 = 2 in,
///   10/4 = 2 1/2 in, 12/4 = 3 in, 16/4 = 4 in
#[test]
fn each_hardwood_thickness_is_the_row_of_its_own_rough_size() {
    let catalog = builtin();
    for (id, name, row) in [
        ("hardwood-4/4", "4/4 hardwood", "Rough 1 in, surfaced"),
        ("hardwood-5/4", "5/4 hardwood", "Rough 1 1/4 in, surfaced"),
        ("hardwood-6/4", "6/4 hardwood", "Rough 1 1/2 in, surfaced"),
        ("hardwood-8/4", "8/4 hardwood", "Rough 2 in, surfaced"),
        ("hardwood-10/4", "10/4 hardwood", "Rough 2 1/2 in, surfaced"),
        ("hardwood-12/4", "12/4 hardwood", "Rough 3 in, surfaced"),
        ("hardwood-16/4", "16/4 hardwood", "Rough 4 in, surfaced"),
    ] {
        assert_eq!(stock(&catalog, id).name, name);
        let rows = catalog.rows_of(&StockId::new(id)).unwrap();
        let citation = rows.thickness().citation();
        assert_eq!(citation.row(), row, "{id}");
        assert_eq!(citation.source(), "FPL-GTR-282 chapter 6", "{id}");
        assert_eq!(citation.table(), "Table 6-4", "{id}");
        assert_eq!(citation.page(), 6, "{id}");
    }
}

/// Hardwood is sold and its board feet counted by its rough thickness, the
/// one the quarters name, and each stock has the rough figure of its own row
/// of FPL-GTR-282 chapter 6, Table 6-4, page 6, rough column. The inch value
/// counts; the whole millimetres beside it only check it.
///
///   row "Rough 1 in"       printed 25 (1)        1 in       =  25,400,000
///   row "Rough 1 1/4 in"   printed 32 (1-1/4)    1 1/4 in   =  31,750,000
///   row "Rough 1 1/2 in"   printed 38 (1-1/2)    1 1/2 in   =  38,100,000
///   row "Rough 2 in"       printed 51 (2)        2 in       =  50,800,000
///   row "Rough 2 1/2 in"   printed 63 (2-1/2)    2 1/2 in   =  63,500,000
///   row "Rough 3 in"       printed 76 (3)        3 in       =  76,200,000
///   row "Rough 4 in"       printed 102 (4)       4 in       = 101,600,000
///
/// So 4/4 is counted 1 in thick and not 25 mm = 25,000,000 nm. No stock
/// other than hardwood has a rough thickness.
#[test]
fn each_hardwood_stock_is_counted_by_the_rough_thickness_of_its_row() {
    let catalog = builtin();
    for (id, rough, row) in [
        ("hardwood-4/4", 25_400_000, "Rough 1 in"),
        ("hardwood-5/4", 31_750_000, "Rough 1 1/4 in"),
        ("hardwood-6/4", 38_100_000, "Rough 1 1/2 in"),
        ("hardwood-8/4", 50_800_000, "Rough 2 in"),
        ("hardwood-10/4", 63_500_000, "Rough 2 1/2 in"),
        ("hardwood-12/4", 76_200_000, "Rough 3 in"),
        ("hardwood-16/4", 101_600_000, "Rough 4 in"),
    ] {
        assert_eq!(
            stock(&catalog, id).rough_thickness.map(nm),
            Some(rough),
            "{id}"
        );
        let rows = catalog.rows_of(&StockId::new(id)).unwrap();
        let found = rows.rough_thickness().unwrap();
        assert_eq!(found.measures(), Measure::StandardRough, "{id}");
        let citation = found.citation();
        assert_eq!(citation.row(), row, "{id}");
        assert_eq!(citation.source(), "FPL-GTR-282 chapter 6", "{id}");
        assert_eq!(citation.table(), "Table 6-4", "{id}");
        assert_eq!(citation.page(), 6, "{id}");
    }
    assert_ne!(
        stock(&catalog, "hardwood-4/4").rough_thickness.map(nm),
        Some(25_000_000)
    );
    for found in catalog.all_stock() {
        assert_eq!(
            found.rough_thickness.is_some(),
            found.category == Category::Hardwood,
            "{}",
            found.id
        );
    }
}

// ---------------------------------------------------------------------------
// Which row each stock names
// ---------------------------------------------------------------------------

/// A softwood stock is named by its nominal sizes, and each printed row is
/// cited by its nominal size. So a 2x8 must name the row for nominal 2 thick
/// and the row for nominal 8 wide, of the right group, and this test holds
/// every name against the rows named. A 2x8 pointed at the 2x6's width row
/// would have a sound size, the wrong one, and fail here.
#[test]
fn each_softwood_stock_names_the_rows_of_its_own_nominal_sizes() {
    let catalog = builtin();
    let mut checked = 0;
    for found in catalog.all_stock() {
        let group = match found.category {
            Category::Board => "Boards",
            Category::Dimension => "Dimension",
            _ => continue,
        };
        // Softwood is listed under the name it is sold by, which is its key.
        assert_eq!(found.name, found.id.as_str());
        let (thick, wide) = found.id.as_str().split_once('x').unwrap();
        let rows = catalog.rows_of(&found.id).unwrap();

        let thickness = rows.thickness();
        assert_eq!(
            thickness.citation().row(),
            format!("{group}, thicknesses, nominal {thick}, minimum dressed, dry"),
            "{}",
            found.id
        );
        let width = rows.width().unwrap();
        assert_eq!(
            width.citation().row(),
            format!("{group}, widths, nominal {wide}, minimum dressed, dry"),
            "{}",
            found.id
        );
        for row in [thickness, width] {
            assert_eq!(row.measures(), Measure::MinimumDressedDry);
            assert_eq!(row.citation().source(), "PS 20-25");
            assert_eq!(row.citation().table(), "Table 3");
            assert_eq!(row.citation().page(), 15);
            assert!(row.most().is_none());
            assert!(row.rule().is_none());
        }
        // Its group is the one the standard puts that thickness in: boards
        // are less than nominal 2 thick, dimension lumber nominal 2 to 4.
        let nominal_thickness: u32 = thick.parse().unwrap();
        assert_eq!(
            found.category,
            if nominal_thickness < 2 {
                Category::Board
            } else {
                Category::Dimension
            },
            "{}",
            found.id
        );
        checked += 1;
    }
    // 7 boards and 9 pieces of dimension lumber.
    assert_eq!(checked, 16);
}

/// The same for plywood: the sheet named 23/32 names the row of the 23/32
/// performance category.
#[test]
fn each_plywood_sheet_names_the_row_of_its_own_performance_category() {
    let catalog = builtin();
    let mut checked = 0;
    for found in catalog.all_stock() {
        let Some(category) = found.id.as_str().strip_prefix("plywood-") else {
            continue;
        };
        assert_eq!(found.name, format!("{category} plywood"));
        let rows = catalog.rows_of(&found.id).unwrap();
        assert_eq!(
            rows.thickness().citation().row(),
            format!("{category} performance category, sanded grades"),
            "{}",
            found.id
        );
        checked += 1;
    }
    assert_eq!(checked, 9);
}

/// What `rows_of` gives is what the stock was built from: each size of a
/// stock is the size of its row, each row measures the side it stands for,
/// and each citation leads to a page of a source the catalogue records.
#[test]
fn every_size_leads_back_to_a_cited_row() {
    let catalog = builtin();
    for found in catalog.all_stock() {
        let rows = catalog
            .rows_of(&found.id)
            .unwrap_or_else(|| panic!("{} has no rows", found.id));

        assert_eq!(rows.thickness().extent(), Extent::Thickness, "{}", found.id);
        // A row that prints a least and a most gives a range, both ends
        // from the row. A row that prints one size gives that size.
        let thickness = rows.thickness();
        let from_the_row = match thickness.most() {
            Some(most) => Dimension::Range {
                least: thickness.length(),
                most,
            },
            None => Dimension::Fixed(thickness.length()),
        };
        assert_eq!(found.thickness, from_the_row, "{}", found.id);
        match found.width {
            Dimension::Fixed(width) => {
                let row = rows.width().unwrap();
                assert_eq!((row.length(), row.most()), (width, None));
            }
            Dimension::Range { least, most } => {
                let row = rows.width().unwrap();
                assert_eq!((row.length(), row.most()), (least, Some(most)));
            }
            Dimension::Free { most, .. } => {
                assert_eq!(rows.width().map(|row| row.length()), most);
            }
        }
        if let Some(width) = rows.width() {
            assert_eq!(width.extent(), Extent::Width, "{}", found.id);
        }
        match (rows.length(), rows.lengths()) {
            (Some(row), None) => {
                assert_eq!(row.extent(), Extent::Length);
                assert_eq!(found.lengths, [row.length()]);
            }
            (None, Some(run)) => assert_eq!(found.lengths, run.lengths()),
            (None, None) => assert!(found.lengths.is_empty(), "{}", found.id),
            (Some(_), Some(_)) => panic!("{} has a length and a range", found.id),
        }

        // A rough thickness is a thickness, and the stock holds the size of
        // its row.
        if let Some(rough) = rows.rough_thickness() {
            assert_eq!(rough.extent(), Extent::Thickness, "{}", found.id);
            assert_eq!(rough.measures(), Measure::StandardRough, "{}", found.id);
        }
        assert_eq!(
            found.rough_thickness,
            rows.rough_thickness().map(|row| row.length()),
            "{}",
            found.id
        );

        let citations = [
            Some(rows.thickness()),
            rows.rough_thickness(),
            rows.width(),
            rows.length(),
        ]
        .into_iter()
        .flatten()
        .map(|row| row.citation())
        .chain(rows.lengths().map(|run| run.citation()));
        for citation in citations {
            let cited = catalog
                .source(citation.source())
                .unwrap_or_else(|| panic!("{} cites an unknown source", found.id));
            assert!((1..=cited.pages()).contains(&citation.page()));
            assert!(!citation.table().is_empty());
            assert!(!citation.row().is_empty());
        }

        // The words a user is shown for the stock are made from its rows.
        assert_eq!(found.source, rows.in_words(), "{}", found.id);
    }
    assert!(catalog.rows_of(&StockId::new("2x5")).is_none());
}

/// Every row and every range in the data files is used by some stock, so
/// each is covered by the hand-typed sizes above. A row that no stock names
/// would be a size nobody has checked.
///
/// Counted in the files by their headers: softwood has 1 board thickness,
/// 7 board widths, 2 dimension thicknesses, 7 dimension widths and 2 timber
/// rows, 19 in all, and 1 range. Hardwood has 7 rows and 1 range. Sheets
/// have 9 thicknesses, a width and a length, 11 in all.
#[test]
fn no_row_in_the_data_files_goes_unused() {
    let files = [
        (include_str!("../data/softwood.toml"), 19, 1),
        (include_str!("../data/hardwood.toml"), 14, 1),
        (include_str!("../data/sheet.toml"), 11, 0),
        (include_str!("../data/species.toml"), 0, 0),
    ];
    let headers = |text: &str, header: &str| {
        text.lines()
            .filter(|line| line.trim_end() == header)
            .count()
    };
    for (text, rows, ranges) in files {
        assert_eq!(headers(text, "[[size]]"), rows);
        assert_eq!(headers(text, "[[lengths]]"), ranges);
    }

    let catalog = builtin();
    let mut rows_used: Vec<&str> = Vec::new();
    let mut ranges_used: Vec<&str> = Vec::new();
    for found in catalog.all_stock() {
        let rows = catalog.rows_of(&found.id).unwrap();
        rows_used.extend(
            [
                Some(rows.thickness()),
                rows.rough_thickness(),
                rows.width(),
                rows.length(),
            ]
            .into_iter()
            .flatten()
            .map(|row| row.key()),
        );
        ranges_used.extend(rows.lengths().map(|run| run.key()));
    }
    rows_used.sort_unstable();
    rows_used.dedup();
    ranges_used.sort_unstable();
    ranges_used.dedup();
    assert_eq!(rows_used.len(), 19 + 14 + 11);
    assert_eq!(ranges_used.len(), 2);
}

// ---------------------------------------------------------------------------
// Lengths
// ---------------------------------------------------------------------------

/// The handbook says retail yards often hold dimension lumber in nominal 2,
/// 4, 6, 8, 10 and 12 in widths and in lengths of 8 to 18 ft by 2 ft. The
/// feet are used, each a whole number of 304,800,000 nm:
///
///    8 ft = 2,438,400,000     14 ft = 4,267,200,000
///   10 ft = 3,048,000,000     16 ft = 4,876,800,000
///   12 ft = 3,657,600,000     18 ft = 5,486,400,000
///
/// It says this of lumber that is nominal 2 thick, in those widths. So the
/// 2x3 has no lengths, and neither do the boards, the 4x4, the 4x6 or the
/// 6x6: no source that was read gives any.
#[test]
fn dimension_lumber_comes_in_the_lengths_the_handbook_names() {
    let catalog = builtin();
    let lengths = [
        2_438_400_000_i64,
        3_048_000_000,
        3_657_600_000,
        4_267_200_000,
        4_876_800_000,
        5_486_400_000,
    ];
    let with_lengths = ["2x2", "2x4", "2x6", "2x8", "2x10", "2x12"];
    for id in with_lengths {
        let found = stock(&catalog, id);
        assert_eq!(
            found.lengths.iter().copied().map(nm).collect::<Vec<_>>(),
            lengths,
            "{id}"
        );
        assert_eq!(found.longest().map(nm), Some(5_486_400_000), "{id}");

        let rows = catalog.rows_of(&found.id).unwrap();
        let run = rows.lengths().unwrap();
        assert_eq!(run.measures(), Measure::RetailYardLengths);
        assert_eq!(nm(run.from()), 2_438_400_000);
        assert_eq!(nm(run.to()), 5_486_400_000);
        // 2 ft = 2 x 304,800,000.
        assert_eq!(nm(run.step()), 609_600_000);
        assert_eq!(run.citation().source(), "FPL-GTR-282 chapter 6");
        assert_eq!(run.citation().table(), "Retail Yard Inventory");
        assert_eq!(run.citation().page(), 16);
    }
    for found in catalog.all_stock() {
        let softwood = matches!(
            found.category,
            Category::Board | Category::Dimension | Category::Timber
        );
        if softwood && !with_lengths.contains(&found.id.as_str()) {
            assert!(found.lengths.is_empty(), "{}", found.id);
        }
    }
}

/// The handbook gives standard hardwood lengths as 4 to 16 ft by 1 ft:
/// thirteen lengths, each a whole number of 304,800,000 nm.
///
///    4 ft = 1,219,200,000      9 ft = 2,743,200,000     14 ft = 4,267,200,000
///    5 ft = 1,524,000,000     10 ft = 3,048,000,000     15 ft = 4,572,000,000
///    6 ft = 1,828,800,000     11 ft = 3,352,800,000     16 ft = 4,876,800,000
///    7 ft = 2,133,600,000     12 ft = 3,657,600,000
///    8 ft = 2,438,400,000     13 ft = 3,962,400,000
#[test]
fn hardwood_comes_in_every_foot_from_4_ft_to_16_ft() {
    let catalog = builtin();
    let lengths = [
        1_219_200_000_i64,
        1_524_000_000,
        1_828_800_000,
        2_133_600_000,
        2_438_400_000,
        2_743_200_000,
        3_048_000_000,
        3_352_800_000,
        3_657_600_000,
        3_962_400_000,
        4_267_200_000,
        4_572_000_000,
        4_876_800_000,
    ];
    for found in catalog.all_stock() {
        if found.category != Category::Hardwood {
            continue;
        }
        assert_eq!(
            found.lengths.iter().copied().map(nm).collect::<Vec<_>>(),
            lengths,
            "{}",
            found.id
        );
        let rows = catalog.rows_of(&found.id).unwrap();
        let run = rows.lengths().unwrap();
        assert_eq!(run.measures(), Measure::StandardLengths);
        assert_eq!(run.citation().source(), "FPL-GTR-282 chapter 6");
        assert_eq!(run.citation().table(), "Standard Dimensions");
        assert_eq!(run.citation().page(), 3);
    }
}

/// Where a new part starts is not a stock size and has no source: 24 in
/// long for every stock.
///
///   24 in = 24 x 25,400,000 = 609,600,000
#[test]
fn a_new_part_starts_24_in_long() {
    let catalog = builtin();
    for found in catalog.all_stock() {
        assert_eq!(nm(found.suggested_length), 609_600_000, "{}", found.id);
        // Lumber of every kind has its grain along its length.
        assert_eq!(found.grain, Grain::AlongLength, "{}", found.id);
    }
}

// ---------------------------------------------------------------------------
// What the user is told
// ---------------------------------------------------------------------------

/// The line a stock carries about where its sizes come from: one sentence
/// for each place cited, with what the size stands for.
#[test]
fn a_stock_says_where_its_sizes_were_read_and_what_they_measure() {
    let catalog = builtin();
    let said = |id: &str| stock(&catalog, id).source.as_str();

    // Thickness and width come from one table and are said once.
    assert_eq!(
        said("1x6"),
        "PS 20-25, Table 3, page 15: minimum dressed size, dry."
    );
    assert_eq!(
        said("2x4"),
        "PS 20-25, Table 3, page 15: minimum dressed size, dry. FPL-GTR-282 chapter 6, Retail \
         Yard Inventory, page 16: lengths often found in retail yards."
    );
    // A size that was worked out says so, with the sum. A timber is not
    // called dry: its size is the same green or dry, and the line ends with
    // what the standard says of how timbers are sold.
    assert_eq!(
        said("6x6"),
        "PS 20-25, Table 3, page 15: minimum dressed size, the same green or dry (nominal 6 in \
         less 1/2 in). Timbers are often sold green."
    );
    // A sheet says that its thickness lies between two limits and is to be
    // measured, in a woodworker's words and with no figure: the stock holds
    // both ends, and the app shows them in the project's units. And it says
    // what size the sheet is by the name it is sold under. A sheet is 48 in
    // by 96 in, and 12 in make a foot: 48 / 12 = 4 ft and 96 / 12 = 8 ft.
    assert_eq!(
        said("plywood-3/4"),
        "PS 1-22, Table 10, page 44: the thinnest and the thickest a sanded panel may be, so \
         measure your sheet. PS 1-22, Section 5.4, page 16: a 4 ft by 8 ft sheet."
    );
    // The line is a citation, the same in every project: no sheet's line
    // holds a thickness, and none uses the data file's own words.
    for found in catalog.all_stock() {
        if found.category == Category::Sheet {
            assert_eq!(found.source, said("plywood-3/4"), "{}", found.id);
        }
        for phrase in ["the row allows", "the grades are written for", " mm"] {
            assert!(
                !found.source.contains(phrase),
                "{}: {}",
                found.id,
                found.source
            );
        }
    }
    assert_eq!(
        said("hardwood-4/4"),
        "FPL-GTR-282 chapter 6, Table 6-4, page 6: standard thickness, surfaced two sides, and \
         the rough thickness it is sold and counted by. FPL-GTR-282 chapter 6, Standard \
         Dimensions, page 3: standard lengths."
    );
}

// ---------------------------------------------------------------------------
// Sources
// ---------------------------------------------------------------------------

/// Each source's record, typed here a second time so that a slip in a data
/// file's copy shows. A checksum is the one `sha256sum` printed for the
/// file that was read, and a page count the one `pdfinfo` printed.
#[test]
fn the_built_in_catalogue_records_its_three_sources() {
    let catalog = builtin();
    let recorded: Vec<[String; 9]> = catalog
        .sources()
        .iter()
        .map(|source| {
            [
                source.designation().to_owned(),
                source.title().to_owned(),
                source.publisher().to_owned(),
                source.edition().to_owned(),
                source.date().to_owned(),
                source.address().to_owned(),
                source.retrieved().to_owned(),
                source.sha256().to_owned(),
                source.pages().to_string(),
            ]
        })
        .collect();
    let expected = [
        [
            "PS 20-25",
            "American Softwood Lumber Standard",
            "U.S. Department of Commerce, National Institute of Standards and Technology",
            "PS 20-25",
            "January 2025",
            "https://www.nist.gov/document/ps-20-25-final",
            "2026-12-23",
            "8868066272130bf7a6621b7fda6f9539bf2e26e57975f2c6c00489b6613f51ca",
            "44",
        ],
        [
            "FPL-GTR-282 chapter 6",
            "Wood Handbook: Wood as an Engineering Material. Chapter 6: Commercial Lumber, \
             Round Timbers, and Ties",
            "U.S. Department of Agriculture, Forest Service, Forest Products Laboratory",
            "General Technical Report FPL-GTR-282",
            "March 2021",
            "https://research.fs.usda.gov/download/treesearch/62245.pdf",
            "2026-12-26",
            "494758ab3004ed565a5b85f9ed5c443388ebbd4892b77e2af78b7703579a5ff0",
            "28",
        ],
        [
            "PS 1-22",
            "Structural Plywood",
            "U.S. Department of Commerce, National Institute of Standards and Technology",
            "PS 1-22",
            "October 2023",
            "https://www.nist.gov/document/ps-1-22-final-clean-10-02-2023",
            "2026-12-26",
            "9081197f83a768203338c568b7a2a06745ba503dc996f0fab9a728131fbe1555",
            "71",
        ],
    ];
    assert_eq!(recorded, expected);

    // The handbook is recorded in two files, softwood and hardwood, and is
    // one source in the catalogue.
    assert_eq!(catalog.sources().len(), 3);
    assert!(catalog.source("PS 2-25").is_none());
}

// ---------------------------------------------------------------------------
// Species
// ---------------------------------------------------------------------------

/// The species, in the order a list shows them: softwoods, hardwoods, panel
/// faces. A key never changes once shipped, because saved projects hold it.
#[test]
fn the_species_are_listed_by_kind_and_spf_starts_a_project() {
    let catalog = builtin();
    let listed: Vec<(&str, &str, SpeciesKind)> = catalog
        .all_species()
        .iter()
        .map(|species| (species.id.as_str(), species.name.as_str(), species.kind))
        .collect();
    let softwood = SpeciesKind::Softwood;
    let hardwood = SpeciesKind::Hardwood;
    let panel = SpeciesKind::Panel;
    assert_eq!(
        listed,
        [
            ("spf", "Spruce-pine-fir (SPF)", softwood),
            ("douglas-fir", "Douglas fir", softwood),
            ("southern-pine", "Southern yellow pine", softwood),
            ("hem-fir", "Hem-fir", softwood),
            ("white-pine", "Eastern white pine", softwood),
            ("western-red-cedar", "Western red cedar", softwood),
            ("redwood", "Redwood", softwood),
            ("red-oak", "Red oak", hardwood),
            ("white-oak", "White oak", hardwood),
            ("hard-maple", "Hard maple", hardwood),
            ("soft-maple", "Soft maple", hardwood),
            ("cherry", "Cherry", hardwood),
            ("walnut", "Walnut", hardwood),
            ("ash", "Ash", hardwood),
            ("poplar", "Poplar", hardwood),
            ("birch", "Birch", hardwood),
            ("hickory", "Hickory", hardwood),
            ("beech", "Beech", hardwood),
            ("alder", "Alder", hardwood),
            ("fir-plywood", "Fir plywood", panel),
            ("pine-plywood", "Pine plywood", panel),
            ("birch-plywood", "Birch plywood", panel),
            ("maple-plywood", "Maple plywood", panel),
            ("red-oak-plywood", "Red oak plywood", panel),
        ]
    );

    let default = catalog.default_species();
    assert_eq!(default.id.as_str(), "spf");
    assert_eq!(catalog.species(&default.id), Some(default));
    assert!(catalog.species(&SpeciesId::new("teak")).is_none());
}

/// The colours are a design choice, not a measurement, and the one thing
/// asked of them here is that two woods can be told apart on screen. The
/// measure is plain: the three differences of red, green and blue, added
/// up, are at least 16 of 765 for every pair.
#[test]
fn no_two_species_are_drawn_in_colours_that_look_the_same() {
    let catalog = builtin();
    let species = catalog.all_species();
    for (index, one) in species.iter().enumerate() {
        for other in &species[index + 1..] {
            let apart = u32::from(one.colour.red.abs_diff(other.colour.red))
                + u32::from(one.colour.green.abs_diff(other.colour.green))
                + u32::from(one.colour.blue.abs_diff(other.colour.blue));
            assert!(apart >= 16, "{} and {} are {apart} apart", one.id, other.id);
        }
    }
}

/// Each stock lists the species it is usually sold in, and each is a wood
/// of the right kind: softwood lumber in softwoods, hardwood in hardwoods,
/// sheets in panel faces. Every one is in the catalogue.
#[test]
fn each_stock_is_sold_in_species_of_its_own_kind() {
    let catalog = builtin();
    for found in catalog.all_stock() {
        let kind = match found.category {
            Category::Board | Category::Dimension | Category::Timber => SpeciesKind::Softwood,
            Category::Hardwood => SpeciesKind::Hardwood,
            Category::Sheet => SpeciesKind::Panel,
            Category::Other => panic!("{} is in no group", found.id),
        };
        assert!(!found.species.is_empty(), "{} lists no species", found.id);
        for id in &found.species {
            let species = catalog
                .species(id)
                .unwrap_or_else(|| panic!("{} lists the unknown species {id}", found.id));
            assert_eq!(species.kind, kind, "{} lists {id}", found.id);
        }
    }

    // Construction lumber starts as SPF, and a 6x6, which is not sold in
    // SPF, as its own first species.
    assert_eq!(stock(&catalog, "2x4").species[0].as_str(), "spf");
    assert_eq!(stock(&catalog, "6x6").species[0].as_str(), "douglas-fir");
    assert_eq!(
        stock(&catalog, "hardwood-4/4").species[0].as_str(),
        "red-oak"
    );
    assert_eq!(
        stock(&catalog, "plywood-3/4").species[0].as_str(),
        "fir-plywood"
    );

    // PS 20-25 gives redwood and the cedars green widths of their own
    // (section 6.2.5, Table 5): 5 9/16 in for nominal 6, where the timber
    // rule gives 5 1/2 in. The 6x6 is the rule's size, so it is not listed
    // in those woods.
    let six_by_six = stock(&catalog, "6x6");
    for wood in ["western-red-cedar", "redwood"] {
        assert!(
            !six_by_six.species.iter().any(|id| id.as_str() == wood),
            "the 6x6 lists {wood}"
        );
    }
}

// ---------------------------------------------------------------------------
// A project can hold all of it
// ---------------------------------------------------------------------------

/// `kerf-core` decides what a project may hold. A project holding every
/// stock and every species of the catalogue is sound, and gives each stock
/// a species the catalogue has.
#[test]
fn a_project_can_hold_every_stock_and_every_species() {
    let catalog = builtin();
    let document = Document::new(Contents {
        units: Units::FractionalInches,
        default_species: catalog.default_species().id.clone(),
        stock: catalog.all_stock().to_vec(),
        species: catalog.all_species().to_vec(),
        layers: vec![Layer::new(LayerId::new(1), "Layer 1")],
        parts: Vec::new(),
        joints: Vec::new(),
        saw: kerf_core::Saw::default(),
    })
    .unwrap();

    assert_eq!(document.all_stock().len(), 33);
    assert_eq!(document.all_species().len(), 24);
    for found in catalog.all_stock() {
        assert_eq!(document.stock(&found.id), Some(found));
        let species = document.species_for(found);
        assert!(
            catalog.species(&species).is_some(),
            "{} would be made of the unknown species {species}",
            found.id
        );
        // The project's usual species where the stock is sold in it, and
        // the stock's own first species otherwise.
        let expected = if found.species.contains(&catalog.default_species().id) {
            &catalog.default_species().id
        } else {
            &found.species[0]
        };
        assert_eq!(&species, expected, "{}", found.id);
    }
}
