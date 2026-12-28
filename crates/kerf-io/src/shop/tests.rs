// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The board rule, the strip rule, the order of the lists, the flag and
//! the notes, each held to arithmetic done by hand in the comments.
//!
//! Every stock here is made up and says so in its source; none is a size a
//! mill sells by (`AGENTS.md`).

use kerf_core::{
    Category, Colour, Contents, Dimension, Document, Grain, Layer, LayerId, Length, MAX_SIZE,
    Orientation, Part, PartId, Placement, Point3, Saw, SizeNote, Sizing, Species, SpeciesId,
    SpeciesKind, Stock, StockId, Units,
};
use kerf_joints::made_up::{self, inches_64};
use kerf_joints::{Derived, MortiseAndTenon, Registry, derive};

use super::{Board, Piece, Scope, cut_list, lay_out, plan, words};
use crate::shop::count_sheets;

/// `whole` inches and `sixty_fourths` of one.
const fn inch(whole: i64, sixty_fourths: i64) -> Length {
    inches_64(whole * 64 + sixty_fourths)
}

const EIGHTH: Length = inch(0, 8);

fn piece(part: u64, length: Length) -> Piece {
    Piece {
        part: PartId::new(part),
        length,
    }
}

fn board(length: Length, pieces: Vec<Piece>, left_over: Length) -> Board {
    Board {
        length,
        pieces,
        left_over,
    }
}

// ---------------------------------------------------------------- boards

/// Four parts of 24 on a stock sold only in 96.
///
/// Blade left out: 24 x 4 = 96, which a board of 96 holds; left over
/// 96 - 96 = 0.
///
/// Blade 1/8 allowed for: four parts need 96 + 3/8, more than 96. Three
/// take 72 + 2/8 = 72 1/4, so the fourth starts a second board. Left over
/// on the first 96 - 72 1/4 - 1/8 = 23 5/8, on the second 96 - 24 - 1/8 =
/// 71 7/8.
#[test]
fn four_parts_of_24_on_a_board_of_96_with_the_blade_left_out_and_allowed_for() {
    let pieces: Vec<Piece> = (1..=4).map(|part| piece(part, inch(24, 0))).collect();
    let lengths = [inch(96, 0)];
    let (boards, too_long) = lay_out(&pieces, &lengths, Length::ZERO);
    assert!(too_long.is_empty());
    assert_eq!(boards, [board(inch(96, 0), pieces.clone(), Length::ZERO)]);

    let (boards, too_long) = lay_out(&pieces, &lengths, EIGHTH);
    assert!(too_long.is_empty());
    assert_eq!(
        boards,
        [
            board(inch(96, 0), pieces[..3].to_vec(), inch(23, 40)),
            board(inch(96, 0), pieces[3..].to_vec(), inch(71, 56)),
        ]
    );
}

/// Parts that fill a board exactly with the blade allowed for: 47 15/16
/// twice and one cut, 95 56/64 + 8/64 = 96. The board holds them, and what
/// is left, 96 - 96 - 1/8, is less than nothing, so it is nothing.
#[test]
fn parts_that_fill_a_board_exactly_leave_nothing() {
    let pieces = [piece(1, inch(47, 60)), piece(2, inch(47, 60))];
    let (boards, _) = lay_out(&pieces, &[inch(96, 0)], EIGHTH);
    assert_eq!(boards, [board(inch(96, 0), pieces.to_vec(), Length::ZERO)]);
}

/// Left over less than one blade width is nothing: one part of 95 15/16 on
/// a board of 96 leaves 96 - 95 15/16 - 1/8 = -1/16, so nothing. One of
/// 95 3/4 leaves 96 - 95 3/4 - 1/8 = 1/8.
#[test]
fn less_than_a_blade_width_left_over_is_nothing() {
    let (boards, _) = lay_out(&[piece(1, inch(95, 60))], &[inch(96, 0)], EIGHTH);
    assert_eq!(boards[0].left_over, Length::ZERO);
    let (boards, _) = lay_out(&[piece(1, inch(95, 48))], &[inch(96, 0)], EIGHTH);
    assert_eq!(boards[0].left_over, EIGHTH);
}

/// A blade of no width with the switch on allows nothing, so four parts of
/// 24 fit a board of 96 as with the switch off.
#[test]
fn a_kerf_of_nothing_with_the_switch_on_allows_nothing() {
    let saw = Saw {
        kerf: Length::ZERO,
        allow_kerf: true,
    };
    assert_eq!(saw.allowance(), Length::ZERO);
    let pieces: Vec<Piece> = (1..=4).map(|part| piece(part, inch(24, 0))).collect();
    let (boards, _) = lay_out(&pieces, &[inch(96, 0)], saw.allowance());
    assert_eq!(boards.len(), 1);
    assert_eq!(boards[0].left_over, Length::ZERO);
}

/// Equal length bought: fewer boards wins. Two parts of 48, sold in 48
/// and 96, blade left out. From 48: two boards of 48, 96 bought. From 96:
/// both on one board of 96, 96 bought. Equal, and one board is fewer.
#[test]
fn among_equal_lengths_bought_the_fewer_boards_win() {
    let pieces = [piece(1, inch(48, 0)), piece(2, inch(48, 0))];
    let (boards, _) = lay_out(&pieces, &[inch(48, 0), inch(96, 0)], Length::ZERO);
    assert_eq!(boards, [board(inch(96, 0), pieces.to_vec(), Length::ZERO)]);
}

/// Equal length and equal boards: the try from the shorter length wins.
/// Parts 60 (1), 40 (2), 40 (3), 20 (4), sold in 60, 80, 100 and 120,
/// blade left out.
///
/// - From 60: 60 | 40, 20 | 40. Cut down: 60, 60, 60. 180 bought.
/// - From 80: 60, then 40 does not fit (100) and starts a board, 40 fits
///   the second (80), 20 fits the first (80). 80 and 80: 160, two boards.
/// - From 100: 60, 40 (100) | 40, 20 (60). Cut down: 100 and 60: 160, two
///   boards.
/// - From 120: 60, 40, 20 (120) | 40. 120 and 60: 180.
///
/// 80 and 100 tie on 160 and two boards; 80 is the shorter.
#[test]
fn among_equal_plans_the_one_from_the_shorter_length_wins() {
    let pieces = [
        piece(1, inch(60, 0)),
        piece(2, inch(40, 0)),
        piece(3, inch(40, 0)),
        piece(4, inch(20, 0)),
    ];
    let lengths = [inch(60, 0), inch(80, 0), inch(100, 0), inch(120, 0)];
    let (boards, _) = lay_out(&pieces, &lengths, Length::ZERO);
    assert_eq!(
        boards,
        [
            board(inch(80, 0), vec![pieces[0], pieces[3]], Length::ZERO),
            board(inch(80, 0), vec![pieces[1], pieces[2]], Length::ZERO),
        ]
    );
}

/// A part of 100 on a stock sold in 96 alone is listed apart, and the rest
/// go on: the part of 50 takes one board of 96, with 96 - 50 - 1/8 =
/// 45 7/8 left.
#[test]
fn a_part_longer_than_every_length_is_listed_apart() {
    let pieces = [piece(1, inch(100, 0)), piece(2, inch(50, 0))];
    let (boards, too_long) = lay_out(&pieces, &[inch(96, 0)], EIGHTH);
    assert_eq!(too_long, [pieces[0]]);
    assert_eq!(boards, [board(inch(96, 0), vec![pieces[1]], inch(45, 56))]);
}

/// No parts, no boards. No lengths: every part is too long for any.
#[test]
fn no_parts_and_no_lengths() {
    assert_eq!(
        lay_out(&[], &[inch(96, 0)], EIGHTH),
        (Vec::new(), Vec::new())
    );
    let pieces = [piece(1, inch(10, 0))];
    assert_eq!(lay_out(&pieces, &[], EIGHTH), (Vec::new(), pieces.to_vec()));
}

/// Longest first, and the lower part number first among equals, whatever
/// order they are given in.
#[test]
fn pieces_go_on_longest_first_and_by_number_among_equals() {
    let pieces = [
        piece(9, inch(10, 0)),
        piece(3, inch(30, 0)),
        piece(5, inch(10, 0)),
    ];
    let (boards, _) = lay_out(&pieces, &[inch(96, 0)], Length::ZERO);
    let order: Vec<u64> = boards[0].pieces.iter().map(|on| on.part.get()).collect();
    assert_eq!(order, [3, 5, 9]);
}

/// No more than a board for each part (ADR 0015, as amended). Parts of 20
/// (1), 9 (2) and 1 1/2 (3), sold in 2, 10 and 20, blade left out.
///
/// - From 2: the 20 starts a board of 20, the shortest that holds it; the
///   9 does not fit beside it (29) and starts a board of 10; the 1 1/2
///   fits neither (21 and 10 1/2) and starts a board of 2. 32, three
///   boards.
/// - From 10: boards of 20 and 10, and the 1 1/2 starts a board of 10 that
///   is cut down to 2. 32, three boards: equal, so the try from 2 is kept.
/// - From 20: 20, then 9 and 1 1/2 on a second 20 (10 1/2, which only 20
///   holds). 40.
///
/// One board each would be 20 + 10 + 2 = 32, and that is what is bought.
#[test]
fn a_try_from_a_length_shorter_than_the_longest_part_buys_a_board_for_each() {
    let pieces = [
        piece(1, inch(20, 0)),
        piece(2, inch(9, 0)),
        piece(3, inch(1, 32)),
    ];
    let lengths = [inch(2, 0), inch(10, 0), inch(20, 0)];
    let (boards, too_long) = lay_out(&pieces, &lengths, Length::ZERO);
    assert!(too_long.is_empty());
    assert_eq!(
        boards,
        [
            board(inch(20, 0), vec![pieces[0]], Length::ZERO),
            board(inch(10, 0), vec![pieces[1]], inch(1, 0)),
            board(inch(2, 0), vec![pieces[2]], inch(0, 32)),
        ]
    );
}

/// A try from a shorter length wins outright, and a later part goes into
/// the room on the board the long part started. Parts of 25 (1), 6 (2),
/// 6 (3) and 5 (4), sold in 10 and 30, blade left out.
///
/// - From 10: the 25 starts a board of 30; the first 6 does not fit beside
///   it (31) and starts a board of 10; the second 6 fits neither (31 and
///   12) and starts another 10; the 5 fits on the first board, 25 + 5 = 30.
///   30 + 10 + 10 = 50, three boards.
/// - From 30: the 25 on a board of 30, both 6s on a second (12), the 5
///   beside the 25 (30). The second board holds 12, so it stays 30: 60.
///
/// 50 is less than 60: three boards, 30 holding parts 1 and 4 with nothing
/// left, and two of 10 each holding a 6 with 10 - 6 = 4 left.
#[test]
fn a_later_part_goes_on_the_board_a_longer_part_started() {
    let pieces = [
        piece(1, inch(25, 0)),
        piece(2, inch(6, 0)),
        piece(3, inch(6, 0)),
        piece(4, inch(5, 0)),
    ];
    let (boards, _) = lay_out(&pieces, &[inch(10, 0), inch(30, 0)], Length::ZERO);
    assert_eq!(
        boards,
        [
            board(inch(30, 0), vec![pieces[0], pieces[3]], Length::ZERO),
            board(inch(10, 0), vec![pieces[1]], inch(4, 0)),
            board(inch(10, 0), vec![pieces[2]], inch(4, 0)),
        ]
    );
}

/// A kerf as wide as the widest a project holds, 1, between parts of 1/16
/// on a board of 2: two take 1/16 + 1 + 1/16 = 1 1/8, three 2 3/16. So two
/// on the first board and one on a second, and nothing panics.
#[test]
fn a_kerf_wider_than_a_part() {
    let pieces: Vec<Piece> = (1..=3).map(|part| piece(part, inch(0, 4))).collect();
    let (boards, _) = lay_out(&pieces, &[inch(2, 0)], Saw::WIDEST);
    assert_eq!(boards.len(), 2);
    assert_eq!(boards[0].pieces.len(), 2);
    // 2 - 1 1/8 - 1 = less than nothing.
    assert_eq!(boards[0].left_over, Length::ZERO);
}

/// Lengths at the most a document holds, many of them: no sum overflows.
#[test]
fn the_largest_lengths_do_not_overflow() {
    let pieces: Vec<Piece> = (1..=1000).map(|part| piece(part, MAX_SIZE)).collect();
    let (boards, too_long) = lay_out(&pieces, &[MAX_SIZE], Saw::WIDEST);
    assert!(too_long.is_empty());
    assert_eq!(boards.len(), 1000);
    // A length below nothing is no board, and a kerf below nothing none.
    let (boards, too_long) = lay_out(
        &pieces[..2],
        &[Length::from_nm(-1), Length::ZERO],
        Length::from_nm(-5),
    );
    assert!(boards.is_empty());
    assert_eq!(too_long.len(), 2);
}

// ---------------------------------------------------------------- strips

fn wide(part: u64, width: Length, length: Length) -> (Piece, Length) {
    (piece(part, length), width)
}

/// A part exactly as wide and as long as a sheet of 48 by 96 takes it all.
#[test]
fn a_part_the_size_of_the_sheet_takes_one_sheet() {
    let (sheets, too_big) = count_sheets(
        &[wide(1, inch(48, 0), inch(96, 0))],
        inch(48, 0),
        inch(96, 0),
        EIGHTH,
    );
    assert!(too_big.is_empty());
    assert_eq!(sheets.len(), 1);
    assert_eq!(sheets[0].strips.len(), 1);
    assert_eq!(sheets[0].strips[0].width, inch(48, 0));
}

/// A part 12 by 30 goes on the strip that a part 24 by 60 started: 24 is
/// at least 12, and along it 60 + 1/8 + 30 = 90 1/8 is within 96.
#[test]
fn a_narrower_part_shares_a_wider_parts_strip() {
    let (sheets, _) = count_sheets(
        &[
            wide(2, inch(12, 0), inch(30, 0)),
            wide(1, inch(24, 0), inch(60, 0)),
        ],
        inch(48, 0),
        inch(96, 0),
        EIGHTH,
    );
    assert_eq!(sheets.len(), 1);
    let strips = &sheets[0].strips;
    assert_eq!(strips.len(), 1);
    assert_eq!(strips[0].width, inch(24, 0));
    assert_eq!(
        strips[0].pieces,
        [piece(1, inch(60, 0)), piece(2, inch(30, 0))]
    );
}

/// A part 49 wide or 97 long does not come out of a sheet 48 by 96, and is
/// listed apart; the part that does fit takes one sheet.
#[test]
fn a_part_too_wide_or_too_long_for_the_sheet_is_listed_apart() {
    let (sheets, too_big) = count_sheets(
        &[
            wide(1, inch(49, 0), inch(10, 0)),
            wide(2, inch(10, 0), inch(97, 0)),
            wide(3, inch(10, 0), inch(10, 0)),
        ],
        inch(48, 0),
        inch(96, 0),
        EIGHTH,
    );
    assert_eq!(too_big, [PartId::new(1), PartId::new(2)]);
    assert_eq!(sheets.len(), 1);
}

/// Three strips of 16 across a sheet of 48: 16 x 3 + 2 x 1/8 = 48 1/4 with
/// the blade, so two on the first sheet and one on a second; without it,
/// exactly 48 and one sheet. Each strip holds one part 16 by 90, because
/// two would need 180.
#[test]
fn strips_fill_a_sheet_across_by_the_board_rule() {
    let parts: Vec<(Piece, Length)> = (1..=3)
        .map(|part| wide(part, inch(16, 0), inch(90, 0)))
        .collect();
    let (sheets, _) = count_sheets(&parts, inch(48, 0), inch(96, 0), EIGHTH);
    assert_eq!(sheets.len(), 2);
    assert_eq!(sheets[0].strips.len(), 2);
    let (sheets, _) = count_sheets(&parts, inch(48, 0), inch(96, 0), Length::ZERO);
    assert_eq!(sheets.len(), 1);
}

// ------------------------------------------------------- made-up projects

const MADE_UP: &str = "Made up for Kerf's list tests. Not a size any mill sells by.";

fn species(key: &str, name: &str) -> Species {
    Species {
        id: SpeciesId::new(key),
        name: name.to_owned(),
        kind: SpeciesKind::Softwood,
        colour: Colour::new(200, 160, 120),
    }
}

fn boards_of(key: &str, name: &str, lengths: Vec<Length>) -> Stock {
    Stock {
        id: StockId::new(key),
        name: name.to_owned(),
        category: Category::Dimension,
        width: Dimension::Fixed(inch(3, 32)),
        thickness: Dimension::Fixed(inch(1, 32)),
        suggested_length: inch(24, 0),
        lengths,
        grain: Grain::AlongLength,
        species: Vec::new(),
        source: MADE_UP.to_owned(),
        rough_thickness: None,
    }
}

fn a_part(id: u64, name: &str, stock: &Stock, species: &str, length: Length) -> Part {
    let mut part = Part::of_stock(
        PartId::new(id),
        name,
        stock,
        SpeciesId::new(species),
        LayerId::new(1),
        Placement {
            origin: Point3::default(),
            orientation: Orientation::default(),
        },
    );
    part.length = length;
    part
}

fn project(stock: Vec<Stock>, species: Vec<Species>, parts: Vec<Part>) -> Document {
    Document::new(Contents {
        units: Units::FractionalInches,
        default_species: species[0].id.clone(),
        stock,
        species,
        layers: vec![Layer::new(LayerId::new(1), "Parts")],
        parts,
        joints: Vec::new(),
        saw: Saw::default(),
    })
    .unwrap()
}

/// The order of lines: species by name and not by key (the key `a` is
/// Walnut, the key `z` Alder, so Alder comes first), then stock by name
/// with numbers by value: 2x4 before 2x10, 4/4 before 10/4.
#[test]
fn lines_come_by_species_name_then_stock_name_with_numbers_by_value() {
    let stock = vec![
        boards_of("s-2x10", "2x10", Vec::new()),
        boards_of("s-2x4", "2x4", Vec::new()),
        boards_of("s-10/4", "10/4", Vec::new()),
        boards_of("s-4/4", "4/4", Vec::new()),
    ];
    let woods = vec![species("a", "Walnut"), species("z", "alder")];
    let parts = vec![
        a_part(1, "One", &stock[0], "a", inch(10, 0)),
        a_part(2, "Two", &stock[1], "a", inch(10, 0)),
        a_part(3, "Three", &stock[2], "z", inch(10, 0)),
        a_part(4, "Four", &stock[3], "z", inch(10, 0)),
    ];
    let document = project(stock, woods, parts);
    let list = cut_list(&document, &Derived::default(), &Scope::Project);
    let order: Vec<(&str, &str)> = list
        .lines
        .iter()
        .map(|line| (line.species.as_str(), line.stock.as_str()))
        .collect();
    assert_eq!(
        order,
        [
            ("z", "s-4/4"),
            ("z", "s-10/4"),
            ("a", "s-2x4"),
            ("a", "s-2x10")
        ]
    );
    // The same order in the plan and the shopping list.
    let made = plan(&document, &Derived::default(), &Scope::Project);
    let laid: Vec<&str> = made
        .unlisted
        .iter()
        .map(|each| each.stock.as_str())
        .collect();
    assert_eq!(laid, ["s-4/4", "s-10/4", "s-2x4", "s-2x10"]);
}

/// Within a stock: longest first, then widest, thickest, and the lowest
/// part number. Parts 3 and 1 are 10 long, 2 is 20; 4 is 10 long but
/// ripped narrower, so it comes after 1 and 3, which share a line.
#[test]
fn within_a_stock_longest_widest_thickest_then_lowest_number() {
    let stock = vec![boards_of("b", "Board", Vec::new())];
    let mut ripped = a_part(4, "Ripped", &stock[0], "w", inch(10, 0));
    ripped.width = Sizing::Own(inch(2, 0));
    let parts = vec![
        a_part(3, "Short", &stock[0], "w", inch(10, 0)),
        a_part(2, "Long", &stock[0], "w", inch(20, 0)),
        ripped,
        a_part(1, "Short", &stock[0], "w", inch(10, 0)),
    ];
    let document = project(stock, vec![species("w", "Wood")], parts);
    let derived = derive(&document, &Registry::builtin());
    let list = cut_list(&document, &derived, &Scope::Project);
    let lines: Vec<Vec<u64>> = list
        .lines
        .iter()
        .map(|line| line.parts.iter().map(|id| id.get()).collect())
        .collect();
    assert_eq!(lines, [vec![2], vec![3, 1], vec![4]]);
    assert_eq!(list.lines[1].names, [("Short".to_owned(), 2)]);
}

/// A part ripped from 3 1/2 to 2 carries the note to its line, and the
/// words say it.
#[test]
fn a_size_note_reaches_the_line() {
    let stock = vec![boards_of("b", "Board", Vec::new())];
    let mut ripped = a_part(1, "Ripped", &stock[0], "w", inch(10, 0));
    ripped.width = Sizing::Own(inch(2, 0));
    let document = project(stock, vec![species("w", "Wood")], vec![ripped]);
    let derived = derive(&document, &Registry::builtin());
    let list = cut_list(&document, &derived, &Scope::Project);
    let line = &list.lines[0];
    assert_eq!(
        line.notes,
        [SizeNote::Ripped {
            from: inch(3, 32),
            to: inch(2, 0)
        }]
    );
    assert_eq!(line.to_cut.width, inch(2, 0));
    assert_eq!(
        words::notes(Units::FractionalInches, line),
        ["ripped from 3 1/2\" to 2\" wide"]
    );
    assert_eq!(
        words::notes(Units::Millimetres, line),
        ["ripped from 88.9 mm to 50.8 mm wide"]
    );
}

/// A rail with a mortise and tenon into a post, and then the post moved
/// 10 in away, so that the joint no longer fits: both parts are flagged,
/// the rail is cut at its stored 53 with no tenon, and a loose rail of the
/// same size (part 3) is on a line of its own.
#[test]
fn a_joint_that_does_not_fit_flags_its_parts_on_lines_of_their_own() {
    let rail = made_up::stock("rail", inch(3, 32), inch(1, 32));
    let post = made_up::stock("post", inch(3, 32), inch(3, 32));
    let parts = made_up::rail_and_post(&rail, &post, inch(53, 0), inch(30, 0), inch(28, 0), false);
    let joined = made_up::joined(
        &MortiseAndTenon,
        vec![rail.clone(), post.clone()],
        parts,
        Vec::new(),
    )
    .unwrap();
    // Joined, the rail grows past its 53 at both ends.
    let sound = derive(&joined, &Registry::builtin());
    assert!(sound.parts[&PartId::new(1)].blank.length > inch(53, 0));
    assert!(!sound.parts[&PartId::new(1)].unsure);

    let mut contents = joined.contents().clone();
    let away = &mut contents.parts[1].placement.origin.x;
    *away = Length::from_nm(away.nm() - inch(10, 0).nm());
    contents.parts.push(made_up::part(
        3,
        "Rail",
        &rail,
        inch(53, 0),
        made_up::STANDING,
        Point3::new(inch(200, 0), Length::ZERO, Length::ZERO),
    ));
    let document = Document::new(contents).unwrap();
    let derived = derive(&document, &Registry::builtin());
    let list = cut_list(&document, &derived, &Scope::Project);
    // "Made-up post" before "Made-up rail"; the flagged rail is part 1.
    let lines: Vec<(Vec<u64>, bool, Length)> = list
        .lines
        .iter()
        .map(|line| {
            (
                line.parts.iter().map(|id| id.get()).collect(),
                line.unsure,
                line.to_cut.length,
            )
        })
        .collect();
    assert_eq!(
        lines,
        [
            (vec![2], true, inch(30, 0)),
            (vec![1], true, inch(53, 0)),
            (vec![3], false, inch(53, 0)),
        ]
    );
    assert_eq!(
        words::notes(Units::FractionalInches, &list.lines[1]),
        [words::NOT_SURE]
    );
    // Shown as text, an unsure line's length to cut carries a mark; the
    // sound rail's does not.
    let cut_table = super::table::cut_list(&document, &list);
    let lengths: Vec<&str> = cut_table
        .groups
        .iter()
        .flat_map(|group| &group.rows)
        .map(|row| row[5].as_str())
        .collect();
    assert_eq!(lengths, ["30\" ?", "53\" ?", "53\""]);
    assert_eq!(words::unsure_length("55 1/2\""), "55 1/2\" ?");
    let made = plan(&document, &derived, &Scope::Project);
    assert_eq!(made.unsure, [PartId::new(1), PartId::new(2)]);
    assert_eq!(
        words::unsure(&document, &made).as_deref(),
        Some(
            "Size not sure, because a joint does not fit: Rail (part 1), Post (part 2). \
             Each is laid out without anything that joint would add."
        )
    );
    // The flagged parts are in the plan like any other: the made-up stock
    // lists no lengths, so all three are in its totals.
    let counted: usize = made.unlisted.iter().map(|each| each.pieces.len()).sum();
    assert_eq!(counted, 3);
    // The shopping list carries the flag on each wood's own line: the post
    // (30 in all) and the rail (53 + 53 = 106 in all, part 3 sound).
    let list = super::shopping_list(&document, &made);
    let flagged: Vec<(&str, Vec<u64>)> = list
        .lines
        .iter()
        .map(|line| {
            (
                line.stock.as_str(),
                line.unsure.iter().map(|id| id.get()).collect(),
            )
        })
        .collect();
    assert_eq!(flagged, [("post", vec![2]), ("rail", vec![1])]);
    assert_eq!(
        super::csv::shopping_list_csv(&document, &list),
        "\u{feff}Species,Stock,Quantity,Unit,Size,Notes,Size (in)\r\n\
         Made-up wood,Made-up post,30,inches in all,,\"the longest part is 30\"\"; no lengths \
         are listed for this stock, so it is not laid out\",\r\n\
         Made-up wood,Made-up post,,,,\"Size not sure, because a joint does not fit: Post (part \
         2). Each is counted without anything that joint would add. A joint that does not fit brings \
         nothing to these lists: any dowels, screws, pegs or other pieces it needs are left out \
         until it fits.\",\r\n\
         Made-up wood,Made-up rail,106,inches in all,,\"106 1/8\"\" with the cut between them; the longest part is 53\"\"; no lengths \
         are listed for this stock, so it is not laid out\",\r\n\
         Made-up wood,Made-up rail,,,,\"Size not sure, because a joint does not fit: Rail (part \
         1). Each is counted without anything that joint would add. A joint that does not fit brings \
         nothing to these lists: any dowels, screws, pegs or other pieces it needs are left out \
         until it fits.\",\r\n"
    );
    // In the shopping table the sentence takes a row of its own, so that it
    // never follows a semicolon.
    let bought = super::table::shopping_list(&document, &made, &list);
    let rows = &bought.groups[0].rows;
    assert_eq!(rows.len(), 4);
    assert_eq!(
        rows[0][2],
        "the longest part is 30\"; no lengths are listed for this stock, so it is not laid out"
    );
    assert_eq!(
        rows[1],
        [
            String::new(),
            String::new(),
            "Size not sure, because a joint does not fit: Post (part 2). Each is counted \
             without anything that joint would add."
                .to_owned()
        ]
    );
}

/// A part the derived project does not hold is listed at its stored size.
/// A scope naming a layer or a part that is not there lists nothing.
#[test]
fn odd_scopes_and_a_missing_part_give_lists_not_panics() {
    let stock = vec![boards_of("b", "Board", vec![inch(96, 0)])];
    let parts = vec![a_part(1, "One", &stock[0], "w", inch(10, 0))];
    let document = project(stock, vec![species("w", "Wood")], parts);
    let list = cut_list(&document, &Derived::default(), &Scope::Project);
    assert_eq!(list.lines[0].to_cut.length, inch(10, 0));
    assert!(!list.lines[0].unsure);
    for scope in [
        Scope::Layers(vec![LayerId::new(9)]),
        Scope::Parts(vec![PartId::new(9)]),
        Scope::Parts(Vec::new()),
    ] {
        assert!(
            cut_list(&document, &Derived::default(), &scope)
                .lines
                .is_empty()
        );
        let made = plan(&document, &Derived::default(), &scope);
        assert!(made.boards.is_empty() && made.unlisted.is_empty());
        assert!(super::shopping_list(&document, &made).lines.is_empty());
    }
}

/// A sheet stock with no most width cannot be counted in sheets: its parts
/// are totalled as stock with no lengths, and the words say why.
#[test]
fn a_sheet_with_no_size_is_totalled() {
    let mut sheet = boards_of("panel", "Panel", vec![inch(96, 0)]);
    sheet.category = Category::Sheet;
    sheet.width = Dimension::Free {
        suggested: inch(24, 0),
        most: None,
    };
    let parts = vec![a_part(1, "Door", &sheet, "w", inch(30, 0))];
    let document = project(vec![sheet], vec![species("w", "Wood")], parts);
    let made = plan(&document, &Derived::default(), &Scope::Project);
    assert!(made.sheets.is_empty());
    assert_eq!(made.unlisted.len(), 1);
    let list = super::shopping_list(&document, &made);
    assert_eq!(words::buy(&document, &list.lines[0]), "1 piece, 30\"");
    assert_eq!(
        words::shopping_notes(&document, &list.lines[0]),
        ["the longest part is 30\"; no sheet size is listed for this stock, so it is not laid out"]
    );
}

/// Hardwood with no rough thickness is counted on the parts' own: 1 x 6 x
/// 24 = 144 cubic inches, one board foot. The one part is the longest and
/// the widest.
#[test]
fn hardwood_with_no_rough_thickness_is_counted_on_the_parts_own() {
    let mut hardwood = boards_of("hw", "Hardwood", Vec::new());
    hardwood.category = Category::Hardwood;
    hardwood.thickness = Dimension::Fixed(inch(1, 0));
    hardwood.width = Dimension::Free {
        suggested: inch(6, 0),
        most: None,
    };
    let parts = vec![a_part(1, "Rail", &hardwood, "w", inch(24, 0))];
    let document = project(vec![hardwood], vec![species("w", "Wood")], parts);
    let made = plan(&document, &Derived::default(), &Scope::Project);
    assert_eq!(made.hardwood[0].rough_thickness, None);
    assert_eq!(made.hardwood[0].volume.board_feet_hundredths(), 100);
    let list = super::shopping_list(&document, &made);
    assert_eq!(
        words::counted_on(&document, &list.lines[0]).as_deref(),
        Some(
            "the parts alone, at their own thickness, as this stock lists no rough \
             thickness: boards are sold whole, so buy more, allowing for ripping, jointing, \
             end trim and defects. The longest part is 24\", the widest 6\"."
        )
    );
}

/// Parts too long for a board are named in the shopping list.
#[test]
fn parts_left_out_are_named() {
    let stock = vec![boards_of("b", "Board", vec![inch(96, 0)])];
    let parts = vec![
        a_part(1, "Beam", &stock[0], "w", inch(100, 0)),
        a_part(2, "Rail", &stock[0], "w", inch(50, 0)),
    ];
    let document = project(stock, vec![species("w", "Wood")], parts);
    let made = plan(&document, &Derived::default(), &Scope::Project);
    let list = super::shopping_list(&document, &made);
    assert_eq!(list.lines[0].left_out, [PartId::new(1)]);
    assert_eq!(
        words::left_out(&document, &list.lines[0]).as_deref(),
        Some("not laid out, longer than any length listed: Beam (part 1). Buy it separately.")
    );
    assert_eq!(words::buy(&document, &list.lines[0]), "1 of 96\" (8 ft)");
}

/// A volume too small to show says it is under the least figure. One part
/// 1 x 6 x 1/16 is 3/8 cubic inch: 0.375 / 144 = 0.0026 board feet, which
/// is 0.00 to two places; and 0.375 x 16,387.064 = 6145.149 mm³, which is
/// 0.0000 m³ to four places. The CSV writes the least figure and says
/// "under" in the notes.
#[test]
fn a_volume_too_small_to_show_is_under_the_least_figure() {
    let mut hardwood = boards_of("hw", "Hardwood", Vec::new());
    hardwood.category = Category::Hardwood;
    hardwood.thickness = Dimension::Fixed(inch(1, 0));
    hardwood.width = Dimension::Free {
        suggested: inch(6, 0),
        most: None,
    };
    let parts = vec![a_part(
        1,
        "Peg",
        &hardwood,
        "w",
        Length::from_nm(Length::NM_PER_INCH / 16),
    )];
    let mut document = project(vec![hardwood], vec![species("w", "Wood")], parts);
    let made = plan(&document, &Derived::default(), &Scope::Project);
    assert_eq!(made.hardwood[0].volume.board_feet_hundredths(), 0);
    assert_eq!(made.hardwood[0].volume.cubic_metres_ten_thousandths(), 0);
    let list = super::shopping_list(&document, &made);
    assert_eq!(
        words::buy(&document, &list.lines[0]),
        "under 0.01 board feet in the parts"
    );
    let csv = super::csv::shopping_list_csv(&document, &list);
    assert!(
        csv.contains(
            "Wood,Hardwood,0.01,board feet in the parts,,\"under 0.01 board feet in the parts; \
             the parts alone"
        ),
        "{csv}"
    );
    document
        .apply(kerf_core::Command::SetUnits(Units::Millimetres))
        .unwrap();
    assert_eq!(
        words::buy(&document, &list.lines[0]),
        "under 0.0001 m³ in the parts"
    );
    let csv = super::csv::shopping_list_csv(&document, &list);
    assert!(
        csv.contains("Wood,Hardwood,0.0001,m³ in the parts,,\"under 0.0001 m³ in the parts; "),
        "{csv}"
    );
}

/// Two species may share a name. Each is a group of its own, with its own
/// lines and its own total, looked up by its key. Species `a` and `b` are
/// both "Maple". Two rails of `a`, 30 each, go on one board of 96 with the
/// blade allowed for: 30 + 1/8 + 30 = 60 1/8. Two posts of `b`, 60 each,
/// need 60 + 1/8 + 60 = 120 1/8, more than 96, so two boards. The cut
/// list says `Maple: 2 parts` under each; the shopping list `1 board` under
/// the first and `2 boards` under the second.
#[test]
fn two_species_of_one_name_are_two_groups_with_their_own_totals() {
    let stock = vec![boards_of("b", "Board", vec![inch(96, 0)])];
    let parts = vec![
        a_part(1, "Rail", &stock[0], "a", inch(30, 0)),
        a_part(2, "Rail", &stock[0], "a", inch(30, 0)),
        a_part(3, "Post", &stock[0], "b", inch(60, 0)),
        a_part(4, "Post", &stock[0], "b", inch(60, 0)),
    ];
    let document = project(
        stock,
        vec![species("a", "Maple"), species("b", "Maple")],
        parts,
    );
    let derived = Derived::default();
    let list = cut_list(&document, &derived, &Scope::Project);
    let table = super::table::cut_list(&document, &list);
    // Each group: its heading, each row's quantity, names and length to
    // cut, and its total.
    type Seen<'a> = (&'a str, Vec<(&'a str, &'a str, &'a str)>, &'a str);
    let groups: Vec<Seen<'_>> = table
        .groups
        .iter()
        .map(|group| {
            (
                group.heading.as_str(),
                group
                    .rows
                    .iter()
                    .map(|row| (row[1].as_str(), row[2].as_str(), row[5].as_str()))
                    .collect(),
                group.total.as_str(),
            )
        })
        .collect();
    assert_eq!(
        groups,
        [
            ("Maple", vec![("2", "Rail", "30\"")], "Maple: 2 parts"),
            ("Maple", vec![("2", "Post", "60\"")], "Maple: 2 parts"),
        ]
    );

    let made = plan(&document, &derived, &Scope::Project);
    let bought = super::shopping_list(&document, &made);
    let table = super::table::shopping_list(&document, &made, &bought);
    let groups: Vec<(&str, Vec<&str>, &str)> = table
        .groups
        .iter()
        .map(|group| {
            (
                group.heading.as_str(),
                group.rows.iter().map(|row| row[1].as_str()).collect(),
                group.total.as_str(),
            )
        })
        .collect();
    assert_eq!(
        groups,
        [
            ("Maple", vec!["1 of 96\" (8 ft)"], "Maple in all: 1 board"),
            ("Maple", vec!["2 of 96\" (8 ft)"], "Maple in all: 2 boards"),
        ]
    );

    // The layout has a section for each line, so each species is its own
    // there too.
    let layout = super::table::layout(&document, &made, &bought);
    let sections: Vec<(&str, usize)> = layout
        .sections
        .iter()
        .map(|section| (section.heading.as_str(), section.items.len()))
        .collect();
    assert_eq!(sections, [("Maple, Board", 1), ("Maple, Board", 2)]);
}
