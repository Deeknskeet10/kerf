// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The reference project, held to arithmetic done by hand.
//!
//! `samples/reference-bench.kerf` is the sample workbench in mixed woods:
//! 22 parts and 20 mortise-and-tenon joints, each with its tenon length set
//! in the file. `docs/milestone-3-plan.md` works its cut list, its boards,
//! its sheets, its hardwood and its shopping list out with a pencil, with
//! the saw's blade allowed for and with it left out. Every number expected
//! below is from those tables, with the sum beside it. None was read off
//! the code (`AGENTS.md`: "The expected number comes from hand arithmetic
//! shown in the test, not from running the code").
//!
//! All sizes in the comments are inches unless marked. The blade is 1/8.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Command, Document, LayerId, Length, PartId, PartSize, Saw, SpeciesId, StockId};
use kerf_io::from_text;
use kerf_io::shop::{
    Board, Buy, CutLine, Piece, Scope, Sheets, Volume, cut_list, plan, shopping_list,
};
use kerf_joints::{Registry, derive};

const SAMPLE: &str = include_str!("../../../samples/reference-bench.kerf");

/// `whole` and `over`/`under` inches. An inch is 25,400,000 nm, which
/// divides by 64, so every size here is a whole number of nanometres.
fn inch(whole: i64, over: i64, under: i64) -> Length {
    assert!(64 % under == 0 && over < under);
    Length::from_nm((whole * under + over) * (Length::NM_PER_INCH / under))
}

/// 18.65 mm, the least a 3/4 plywood sheet is made at, which is what a
/// part is drawn at until the sheet is measured.
fn plywood() -> Length {
    Length::from_nm(18_650_000)
}

fn size(thickness: Length, width: Length, length: Length) -> PartSize {
    PartSize {
        width,
        thickness,
        length,
    }
}

fn parts(numbers: &[u64]) -> Vec<PartId> {
    numbers.iter().copied().map(PartId::new).collect()
}

fn piece(part: u64, length: Length) -> Piece {
    Piece {
        part: PartId::new(part),
        length,
    }
}

fn names(named: &[(&str, usize)]) -> Vec<(String, usize)> {
    named
        .iter()
        .map(|(name, count)| ((*name).to_owned(), *count))
        .collect()
}

const BASE: LayerId = LayerId::new(1);
const TOP: LayerId = LayerId::new(2);

/// The reference project, with the blade allowed for or left out.
fn bench(allow_kerf: bool) -> Document {
    let mut document = from_text(SAMPLE).expect("the sample opens");
    // The file holds a blade 1/8 wide, allowed for.
    assert_eq!(
        document.saw(),
        Saw {
            kerf: inch(0, 1, 8),
            allow_kerf: true
        }
    );
    document
        .apply(Command::SetSaw(Saw {
            kerf: inch(0, 1, 8),
            allow_kerf,
        }))
        .expect("the saw is set");
    document
}

/// One line of the cut list as the plan's table gives it.
fn line(
    species: &str,
    stock: &str,
    numbers: &[u64],
    named: &[(&str, usize)],
    layers: &[LayerId],
    to_cut: PartSize,
    between_shoulders: Length,
) -> CutLine {
    CutLine {
        species: SpeciesId::new(species),
        stock: StockId::new(stock),
        parts: parts(numbers),
        names: names(named),
        layers: layers.to_vec(),
        to_cut,
        stored: PartSize {
            length: between_shoulders,
            ..to_cut
        },
        notes: Vec::new(),
        unsure: false,
    }
}

/// The ten lines of the plan's cut list, in its order: by the species'
/// name, then the stock, then longest first.
///
/// A tenon adds its length to its end. Long aprons and long stretchers:
/// 53 + 2 1/2 + 2 1/2 = 58. Short aprons and short stretchers:
/// 17 + 2 1/2 + 2 1/2 = 22. Cross rails: 21 + 1 1/8 + 1 1/8 = 23 1/4.
/// Nothing else in the project changes a size.
fn the_cut_list() -> Vec<CutLine> {
    let two_by_four = |length| size(inch(1, 1, 2), inch(3, 1, 2), length);
    vec![
        // Long aprons (5, 6) and long stretchers (9, 10) are the same piece
        // of wood: one line of four.
        line(
            "douglas-fir",
            "2x4",
            &[5, 6, 9, 10],
            &[("Long apron", 2), ("Long stretcher", 2)],
            &[BASE],
            two_by_four(inch(58, 0, 1)),
            inch(53, 0, 1),
        ),
        line(
            "douglas-fir",
            "4x4",
            &[1, 2, 3, 4],
            &[("Leg", 4)],
            &[BASE],
            size(inch(3, 1, 2), inch(3, 1, 2), inch(35, 1, 4)),
            inch(35, 1, 4),
        ),
        line(
            "fir-plywood",
            "plywood-3/4",
            &[15],
            &[("Top", 1)],
            &[TOP],
            size(plywood(), inch(24, 0, 1), inch(60, 0, 1)),
            inch(60, 0, 1),
        ),
        line(
            "fir-plywood",
            "plywood-3/4",
            &[16],
            &[("Shelf", 1)],
            &[BASE],
            size(plywood(), inch(24, 0, 1), inch(53, 0, 1)),
            inch(53, 0, 1),
        ),
        line(
            "hard-maple",
            "hardwood-4/4",
            &[17, 18],
            &[("Long edging", 2)],
            &[TOP],
            size(inch(0, 13, 16), inch(1, 1, 2), inch(60, 0, 1)),
            inch(60, 0, 1),
        ),
        line(
            "hard-maple",
            "hardwood-4/4",
            &[19, 20],
            &[("Short edging", 2)],
            &[TOP],
            size(inch(0, 13, 16), inch(1, 1, 2), inch(25, 5, 8)),
            inch(25, 5, 8),
        ),
        line(
            "spf",
            "2x4",
            &[13, 14],
            &[("Cross rail", 2)],
            &[BASE],
            two_by_four(inch(23, 1, 4)),
            inch(21, 0, 1),
        ),
        line(
            "spf",
            "2x4",
            &[7, 8, 11, 12],
            &[("Short apron", 2), ("Short stretcher", 2)],
            &[BASE],
            two_by_four(inch(22, 0, 1)),
            inch(17, 0, 1),
        ),
        line(
            "spf",
            "2x4",
            &[22],
            &[("Vise block", 1)],
            &[BASE],
            two_by_four(inch(9, 1, 2)),
            inch(9, 1, 2),
        ),
        line(
            "walnut",
            "hardwood-8/4",
            &[21],
            &[("Vise jaw", 1)],
            &[TOP],
            size(inch(1, 3, 4), inch(5, 0, 1), inch(18, 0, 1)),
            inch(18, 0, 1),
        ),
    ]
}

#[test]
fn the_cut_list_is_the_ten_lines_worked_out_by_hand() {
    let document = bench(true);
    let derived = derive(&document, &Registry::builtin());
    let list = cut_list(&document, &derived, &Scope::Project);
    let expected = the_cut_list();
    assert_eq!(list.lines.len(), 10);
    for (place, (got, wanted)) in list.lines.iter().zip(&expected).enumerate() {
        assert_eq!(got, wanted, "line {} of the cut list", place + 1);
    }
    // Parts for each species: 4 + 4, 1 + 1, 2 + 2, 2 + 4 + 1, 1. In all 22.
    assert_eq!(
        list.species_totals(),
        vec![
            (SpeciesId::new("douglas-fir"), 8),
            (SpeciesId::new("fir-plywood"), 2),
            (SpeciesId::new("hard-maple"), 4),
            (SpeciesId::new("spf"), 7),
            (SpeciesId::new("walnut"), 1),
        ]
    );
    assert_eq!(list.quantity(), 22);
}

/// "The setting never changes a part's finished size": the cut list with
/// the blade left out is the same list.
#[test]
fn the_saw_changes_no_line_of_the_cut_list() {
    let registry = Registry::builtin();
    let (on, off) = (bench(true), bench(false));
    assert_eq!(
        cut_list(&on, &derive(&on, &registry), &Scope::Project),
        cut_list(&off, &derive(&off, &registry), &Scope::Project)
    );
}

/// A list for chosen layers holds their parts alone. The layer "Top" holds
/// the top, the four pieces of edging and the vise jaw.
#[test]
fn a_list_for_one_layer_holds_that_layers_parts() {
    let document = bench(true);
    let derived = derive(&document, &Registry::builtin());
    let list = cut_list(&document, &derived, &Scope::Layers(vec![TOP]));
    let expected: Vec<CutLine> = the_cut_list()
        .into_iter()
        .filter(|line| line.layers == [TOP])
        .collect();
    assert_eq!(expected.len(), 4);
    assert_eq!(list.lines, expected);
    // And a list for chosen parts: two of the four long 2x4s.
    let list = cut_list(&document, &derived, &Scope::Parts(parts(&[6, 9])));
    assert_eq!(list.lines.len(), 1);
    assert_eq!(list.lines[0].parts, parts(&[6, 9]));
    assert_eq!(
        list.lines[0].names,
        names(&[("Long apron", 1), ("Long stretcher", 1)])
    );
}

/// The boards of one species and stock in `plan`.
fn boards<'a>(plan: &'a kerf_io::shop::Plan, species: &str, stock: &str) -> &'a [Board] {
    let found: Vec<_> = plan
        .boards
        .iter()
        .filter(|boards| boards.species.as_str() == species && boards.stock.as_str() == stock)
        .collect();
    assert_eq!(found.len(), 1, "one entry for {species} {stock}");
    assert!(found[0].too_long.is_empty());
    &found[0].boards
}

/// A 2x4 is listed in 96, 120, 144, 168, 192 and 216.
///
/// Douglas fir, four parts of 58, blade allowed for. Two take
/// 58 + 1/8 + 58 = 116 1/8 and three take 174 1/4. Started from 96: one on
/// each of four boards, 384 bought. From 120, 144 and 168: two on each of
/// two boards, each cut down to 120, 240 bought. From 192 and 216: three
/// and one, cut down to 192 and 96, 288 bought. Least is 240, first from
/// 120. Left over on each: 120 - 116 1/8 - 1/8 = 3 3/4.
///
/// SPF, 23 1/4, 23 1/4, 22, 22, 22, 22 and 9 1/2, which come to 144. With
/// six cuts between them they need 144 3/4. From 96: 96 and 96, 192
/// bought. From 120: 120 and 96, 216. From 144: six parts take 135 1/8
/// and the seventh does not fit, 144 and 96, 240. From 168: all seven on
/// one board, 168 bought, and the same from 192 and 216 once cut down.
/// Least is 168. Left over: 168 - 144 3/4 - 1/8 = 23 1/8.
#[test]
fn the_boards_with_the_blade_allowed_for() {
    let document = bench(true);
    let derived = derive(&document, &Registry::builtin());
    let plan = plan(&document, &derived, &Scope::Project);
    assert_eq!(plan.saw, document.saw());
    assert_eq!(plan.boards.len(), 2);
    assert!(plan.unsure.is_empty());

    let long = inch(58, 0, 1);
    assert_eq!(
        boards(&plan, "douglas-fir", "2x4"),
        [
            Board {
                length: inch(120, 0, 1),
                pieces: vec![piece(5, long), piece(6, long)],
                left_over: inch(3, 3, 4),
            },
            Board {
                length: inch(120, 0, 1),
                pieces: vec![piece(9, long), piece(10, long)],
                left_over: inch(3, 3, 4),
            },
        ]
    );
    assert_eq!(
        boards(&plan, "spf", "2x4"),
        [Board {
            length: inch(168, 0, 1),
            pieces: vec![
                piece(13, inch(23, 1, 4)),
                piece(14, inch(23, 1, 4)),
                piece(7, inch(22, 0, 1)),
                piece(8, inch(22, 0, 1)),
                piece(11, inch(22, 0, 1)),
                piece(12, inch(22, 0, 1)),
                piece(22, inch(9, 1, 2)),
            ],
            left_over: inch(23, 1, 8),
        }]
    );
}

/// The same with the blade left out. Douglas fir: two take 116 and three
/// 174, still more than 168, so two boards of 120 again, and each has
/// 120 - 116 = 4 left. SPF: the seven parts come to exactly 144, so from
/// 144 they all go on one board with nothing left; from 96 it is 96 and
/// 96, and from 120 it is 120 and 96.
#[test]
fn the_boards_with_the_blade_left_out() {
    let document = bench(false);
    let derived = derive(&document, &Registry::builtin());
    let plan = plan(&document, &derived, &Scope::Project);
    let long = inch(58, 0, 1);
    assert_eq!(
        boards(&plan, "douglas-fir", "2x4"),
        [
            Board {
                length: inch(120, 0, 1),
                pieces: vec![piece(5, long), piece(6, long)],
                left_over: inch(4, 0, 1),
            },
            Board {
                length: inch(120, 0, 1),
                pieces: vec![piece(9, long), piece(10, long)],
                left_over: inch(4, 0, 1),
            },
        ]
    );
    let spf = boards(&plan, "spf", "2x4");
    assert_eq!(spf.len(), 1);
    assert_eq!(spf[0].length, inch(144, 0, 1));
    assert_eq!(spf[0].pieces.len(), 7);
    assert_eq!(spf[0].left_over, Length::ZERO);
}

/// The catalogue lists no lengths for a 4x4, so the legs are on no board:
/// four of 35 1/4 come to 141, and the longest is 35 1/4. The blade does
/// not come into a total.
#[test]
fn stock_that_lists_no_lengths_gives_a_total() {
    for allow_kerf in [true, false] {
        let document = bench(allow_kerf);
        let derived = derive(&document, &Registry::builtin());
        let plan = plan(&document, &derived, &Scope::Project);
        assert_eq!(plan.unlisted.len(), 1);
        let legs = &plan.unlisted[0];
        assert_eq!(legs.species, SpeciesId::new("douglas-fir"));
        assert_eq!(legs.stock, StockId::new("4x4"));
        let leg = inch(35, 1, 4);
        assert_eq!(
            legs.pieces,
            vec![piece(1, leg), piece(2, leg), piece(3, leg), piece(4, leg)]
        );
        assert_eq!(legs.total, inch(141, 0, 1));
        assert_eq!(legs.longest, leg);
    }
}

fn plywood_sheets(plan: &kerf_io::shop::Plan) -> &Sheets {
    assert_eq!(plan.sheets.len(), 1);
    let sheets = &plan.sheets[0];
    assert_eq!(sheets.species, SpeciesId::new("fir-plywood"));
    assert_eq!(sheets.stock, StockId::new("plywood-3/4"));
    // A sheet is 48 by 96.
    assert_eq!(sheets.width, inch(48, 0, 1));
    assert_eq!(sheets.length, inch(96, 0, 1));
    assert!(sheets.too_big.is_empty());
    sheets
}

/// The top is 24 by 60 and the shelf 24 by 53. The top starts a strip 24
/// wide. The shelf is as wide, but 60 and 53 are more than 96, so it
/// starts a second strip. With the blade left out the strips take
/// 24 + 24 = 48 of the sheet's 48: one sheet. With it allowed for they
/// take 24 + 1/8 + 24 = 48 1/8: two sheets.
#[test]
fn two_strips_24_wide_take_one_sheet_or_two() {
    let registry = Registry::builtin();
    let (top, shelf) = (piece(15, inch(60, 0, 1)), piece(16, inch(53, 0, 1)));
    let wide = inch(24, 0, 1);

    let document = bench(false);
    let off = plan(&document, &derive(&document, &registry), &Scope::Project);
    let sheets = plywood_sheets(&off);
    assert_eq!(sheets.sheets.len(), 1);
    let strips = &sheets.sheets[0].strips;
    assert_eq!(strips.len(), 2);
    assert_eq!((strips[0].width, &strips[0].pieces[..]), (wide, &[top][..]));
    assert_eq!(
        (strips[1].width, &strips[1].pieces[..]),
        (wide, &[shelf][..])
    );

    let document = bench(true);
    let on = plan(&document, &derive(&document, &registry), &Scope::Project);
    let sheets = plywood_sheets(&on);
    assert_eq!(sheets.sheets.len(), 2);
    assert_eq!(sheets.sheets[0].strips.len(), 1);
    assert_eq!(sheets.sheets[0].strips[0].pieces, vec![top]);
    assert_eq!(sheets.sheets[1].strips.len(), 1);
    assert_eq!(sheets.sheets[1].strips[0].pieces, vec![shelf]);
}

/// One cubic inch: 25,400,000 nm three times over.
const CUBIC_INCH: u128 = 25_400_000 * 25_400_000 * 25_400_000;

/// Hardwood is counted on its rough thickness: 1 for 4/4 and 2 for 8/4.
///
/// Hard maple: 2 x (1 x 1 1/2 x 60) + 2 x (1 x 1 1/2 x 25 5/8)
/// = 180 + 76 7/8 = 256 7/8 cubic inches, which is 2055/8. Over 144 that is
/// 1.7838..., 1.78 board feet. In cubic millimetres, at 16,387.064 to the
/// cubic inch: 4,209,427.065, which is 0.0042 cubic metres.
///
/// Walnut: 2 x 5 x 18 = 180 cubic inches, 1.25 board feet exactly, and
/// 2,949,671.52 cubic millimetres, 0.0029 cubic metres.
#[test]
fn hardwood_is_counted_on_its_rough_thickness() {
    for allow_kerf in [true, false] {
        let document = bench(allow_kerf);
        let derived = derive(&document, &Registry::builtin());
        let plan = plan(&document, &derived, &Scope::Project);
        assert_eq!(plan.hardwood.len(), 2);

        let maple = &plan.hardwood[0];
        assert_eq!(maple.species, SpeciesId::new("hard-maple"));
        assert_eq!(maple.stock, StockId::new("hardwood-4/4"));
        assert_eq!(maple.parts, parts(&[17, 18, 19, 20]));
        assert_eq!(maple.rough_thickness, Some(inch(1, 0, 1)));
        assert_eq!(
            maple.volume,
            Volume {
                cubic_nm: CUBIC_INCH * 2055 / 8
            }
        );
        assert_eq!(maple.volume.cubic_nm, 4_209_427_065 * 10u128.pow(15));
        assert_eq!(maple.volume.board_feet_hundredths(), 178);
        assert_eq!(maple.volume.cubic_metres_ten_thousandths(), 42);

        let walnut = &plan.hardwood[1];
        assert_eq!(walnut.species, SpeciesId::new("walnut"));
        assert_eq!(walnut.stock, StockId::new("hardwood-8/4"));
        assert_eq!(walnut.parts, parts(&[21]));
        assert_eq!(walnut.rough_thickness, Some(inch(2, 0, 1)));
        assert_eq!(
            walnut.volume,
            Volume {
                cubic_nm: CUBIC_INCH * 180
            }
        );
        assert_eq!(walnut.volume.cubic_nm, 2_949_671_520 * 10u128.pow(15));
        assert_eq!(walnut.volume.board_feet_hundredths(), 125);
        assert_eq!(walnut.volume.cubic_metres_ten_thousandths(), 29);
    }
}

/// The plan's last table: what to buy, with the blade allowed for and with
/// it left out. Three lines differ: the SPF 2x4 (one of 168 against one of
/// 144), the plywood (two sheets against one), and nothing else.
#[test]
fn the_shopping_list_with_the_blade_allowed_for_and_left_out() {
    let registry = Registry::builtin();
    for allow_kerf in [true, false] {
        let document = bench(allow_kerf);
        let derived = derive(&document, &registry);
        let plan = plan(&document, &derived, &Scope::Project);
        let list = shopping_list(&document, &plan);
        let bought: Vec<(&str, &str, &Buy)> = list
            .lines
            .iter()
            .map(|line| {
                assert!(line.left_out.is_empty());
                (line.species.as_str(), line.stock.as_str(), &line.buy)
            })
            .collect();
        let maple = Volume {
            cubic_nm: CUBIC_INCH * 2055 / 8,
        };
        let walnut = Volume {
            cubic_nm: CUBIC_INCH * 180,
        };
        let expected = [
            (
                "douglas-fir",
                "2x4",
                Buy::Boards(vec![(inch(120, 0, 1), 2)]),
            ),
            (
                "douglas-fir",
                "4x4",
                Buy::InAll {
                    total: inch(141, 0, 1),
                    longest: inch(35, 1, 4),
                    // Four legs; 141 + 3 x 1/8 = 141 3/8 with the three
                    // cuts between them, or 141 with the blade left out.
                    pieces: 4,
                    with_cuts: if allow_kerf {
                        inch(141, 3, 8)
                    } else {
                        inch(141, 0, 1)
                    },
                },
            ),
            (
                "fir-plywood",
                "plywood-3/4",
                Buy::Sheets {
                    count: if allow_kerf { 2 } else { 1 },
                    width: inch(48, 0, 1),
                    length: inch(96, 0, 1),
                },
            ),
            (
                "hard-maple",
                "hardwood-4/4",
                Buy::Hardwood {
                    volume: maple,
                    rough_thickness: Some(inch(1, 0, 1)),
                    // See `hardwood_names_its_longest_and_widest_part`.
                    longest: inch(60, 0, 1),
                    widest: inch(1, 1, 2),
                },
            ),
            (
                "spf",
                "2x4",
                Buy::Boards(vec![(
                    if allow_kerf {
                        inch(168, 0, 1)
                    } else {
                        inch(144, 0, 1)
                    },
                    1,
                )]),
            ),
            (
                "walnut",
                "hardwood-8/4",
                Buy::Hardwood {
                    volume: walnut,
                    rough_thickness: Some(inch(2, 0, 1)),
                    longest: inch(18, 0, 1),
                    widest: inch(5, 0, 1),
                },
            ),
        ];
        assert_eq!(bought.len(), expected.len());
        for (got, (species, stock, buy)) in bought.iter().zip(&expected) {
            assert_eq!(
                *got,
                (*species, *stock, buy),
                "blade allowed for: {allow_kerf}"
            );
        }
    }
}

/// Tight boards and sheets (ADR 0015, "Amended after the woodworking
/// review"). With the blade left out the SPF board of 144 holds its seven
/// parts, 144 in all, with nothing left: its 6 cuts take 6 x 1/8 = 3/4
/// that the board does not have, so it is short by 3/4. Each Douglas fir
/// board of 120 holds two parts of 58 with 4 left: its 1 cut takes 1/8,
/// and 4 is more, so it is not tight. The one sheet holds two strips of 24
/// across 48: its 1 rip takes 1/8 against nothing left, so it is tight by
/// 1/8 and also uses the full width. Along the strips, the Top is 60 and
/// the Shelf 53 of 96, one part on each, so no crosscut and no full
/// length.
///
/// With the blade allowed for nothing is tight, and no sheet is full: each
/// of the two sheets holds one strip of 24 across 48.
#[test]
fn tight_boards_and_sheets() {
    use kerf_io::shop::StripMarks;

    let registry = Registry::builtin();
    let eighth = inch(0, 1, 8);

    let document = bench(false);
    let saw = document.saw();
    assert_eq!(saw.kerf, eighth);
    let off = plan(&document, &derive(&document, &registry), &Scope::Project);
    let spf = boards(&off, "spf", "2x4");
    assert_eq!(spf[0].cuts(), 6);
    assert_eq!(spf[0].short_by(saw), Some(inch(0, 3, 4)));
    for board in boards(&off, "douglas-fir", "2x4") {
        assert_eq!(board.cuts(), 1);
        assert_eq!(board.short_by(saw), None);
    }
    let sheets = plywood_sheets(&off);
    let marks = sheets.marks(&sheets.sheets[0], saw);
    assert_eq!(marks.rips, 1);
    assert_eq!(marks.spare, Length::ZERO);
    assert_eq!(marks.short_by, Some(eighth));
    assert!(marks.full_width);
    // 96 - 60 = 36 and 96 - 53 = 43 left along the two strips.
    assert_eq!(
        marks.strips,
        [
            StripMarks {
                width: inch(24, 0, 1),
                cuts: 0,
                spare: inch(36, 0, 1),
                short_by: None,
                full_length: false,
            },
            StripMarks {
                width: inch(24, 0, 1),
                cuts: 0,
                spare: inch(43, 0, 1),
                short_by: None,
                full_length: false,
            },
        ]
    );
    let list = shopping_list(&document, &off);
    let tight: Vec<(&str, &str, usize)> = list
        .lines
        .iter()
        .map(|line| (line.species.as_str(), line.stock.as_str(), line.tight))
        .collect();
    assert_eq!(
        tight,
        [
            ("douglas-fir", "2x4", 0),
            ("douglas-fir", "4x4", 0),
            ("fir-plywood", "plywood-3/4", 1),
            ("hard-maple", "hardwood-4/4", 0),
            ("spf", "2x4", 1),
            ("walnut", "hardwood-8/4", 0),
        ]
    );

    let document = bench(true);
    let saw = document.saw();
    let on = plan(&document, &derive(&document, &registry), &Scope::Project);
    for board in boards(&on, "spf", "2x4")
        .iter()
        .chain(boards(&on, "douglas-fir", "2x4"))
    {
        assert_eq!(board.short_by(saw), None);
    }
    let sheets = plywood_sheets(&on);
    for sheet in &sheets.sheets {
        // One strip of 24 across 48: 24 left, no rip.
        let marks = sheets.marks(sheet, saw);
        assert_eq!((marks.rips, marks.spare), (0, inch(24, 0, 1)));
        assert!(!marks.any());
    }
    let list = shopping_list(&document, &on);
    assert!(list.lines.iter().all(|line| line.tight == 0));
}

/// A board's cuts and how short it is, by hand. A blade 1/8 wide, not
/// allowed for: three parts have 2 cuts, which take 1/4. With 1/8 left
/// over the board is short by 1/8; with 1/4 it is not. Allowed for, or of
/// no width, the blade never makes a board short. A board of no parts has
/// no cut.
#[test]
fn a_board_is_short_by_what_its_cuts_take_beyond_its_left_over() {
    let off = Saw {
        kerf: inch(0, 1, 8),
        allow_kerf: false,
    };
    let three = Board {
        length: inch(96, 0, 1),
        pieces: vec![
            piece(1, inch(30, 0, 1)),
            piece(2, inch(30, 0, 1)),
            piece(3, inch(35, 7, 8)),
        ],
        left_over: inch(0, 1, 8),
    };
    assert_eq!(three.cuts(), 2);
    assert_eq!(three.short_by(off), Some(inch(0, 1, 8)));
    let roomy = Board {
        left_over: inch(0, 1, 4),
        ..three.clone()
    };
    assert_eq!(roomy.short_by(off), None);
    let on = Saw {
        allow_kerf: true,
        ..off
    };
    assert_eq!(three.short_by(on), None);
    let thin = Saw {
        kerf: Length::ZERO,
        ..off
    };
    assert_eq!(three.short_by(thin), None);
    let empty = Board {
        length: inch(96, 0, 1),
        pieces: Vec::new(),
        left_over: inch(96, 0, 1),
    };
    assert_eq!(empty.cuts(), 0);
    assert_eq!(empty.short_by(off), None);
}

/// Hardwood is chosen board by board, so its line names its longest and
/// widest part. Hard maple: the two rails 1 1/2 x 60 and the two of
/// 1 1/2 x 25 5/8, so 60 long and 1 1/2 wide at most. Walnut: the one vise
/// jaw, 5 x 18.
#[test]
fn hardwood_names_its_longest_and_widest_part() {
    for allow_kerf in [true, false] {
        let document = bench(allow_kerf);
        let derived = derive(&document, &Registry::builtin());
        let plan = plan(&document, &derived, &Scope::Project);
        let maple = &plan.hardwood[0];
        assert_eq!(
            (maple.longest, maple.widest),
            (inch(60, 0, 1), inch(1, 1, 2))
        );
        let walnut = &plan.hardwood[1];
        assert_eq!(
            (walnut.longest, walnut.widest),
            (inch(18, 0, 1), inch(5, 0, 1))
        );
    }
}

/// What each species comes to. Douglas fir: the two boards of 2x4 are
/// counted, not their lengths added, and the legs' 4 x 35 1/4 = 141 of 4x4
/// is named with its stock. Fir plywood: 2 sheets with the blade, 1
/// without. Hard maple and walnut: their volumes in the parts. SPF: one
/// board.
#[test]
fn each_species_totals_its_boards_by_count_and_its_lengths_by_stock() {
    use kerf_io::shop::BuyTotals;
    let registry = Registry::builtin();
    for allow_kerf in [true, false] {
        let document = bench(allow_kerf);
        let plan = plan(&document, &derive(&document, &registry), &Scope::Project);
        let list = shopping_list(&document, &plan);
        let totals: Vec<(String, BuyTotals)> = list
            .species_totals()
            .into_iter()
            .map(|(species, totals)| (species.as_str().to_owned(), totals))
            .collect();
        let none = BuyTotals::default();
        assert_eq!(
            totals,
            [
                (
                    "douglas-fir".to_owned(),
                    BuyTotals {
                        boards: 2,
                        in_all: vec![(StockId::new("4x4"), inch(141, 0, 1))],
                        ..none.clone()
                    }
                ),
                (
                    "fir-plywood".to_owned(),
                    BuyTotals {
                        sheets: if allow_kerf { 2 } else { 1 },
                        ..none.clone()
                    }
                ),
                (
                    "hard-maple".to_owned(),
                    BuyTotals {
                        volume: Some(Volume {
                            cubic_nm: CUBIC_INCH * 2055 / 8
                        }),
                        ..none.clone()
                    }
                ),
                (
                    "spf".to_owned(),
                    BuyTotals {
                        boards: 1,
                        ..none.clone()
                    }
                ),
                (
                    "walnut".to_owned(),
                    BuyTotals {
                        volume: Some(Volume {
                            cubic_nm: CUBIC_INCH * 180
                        }),
                        ..none.clone()
                    }
                ),
            ]
        );
    }
}
