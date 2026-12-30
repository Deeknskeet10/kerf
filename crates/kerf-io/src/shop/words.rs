// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the lists say, in words: the one place that turns them into text,
//! so that the app, the command line, the CSV and the PDF say a thing the
//! same way.
//!
//! Every length goes through `kerf_core::units::show` with the project's
//! units, and keeps its `~` where the units cannot show it exactly.
//!
//! Where those words wrap, [`unbroken`] says what stays on one line.

mod lines;

pub use lines::{kept_whole, unbroken};

use kerf_core::units::show;
use kerf_core::{Document, Length, PartId, PartSize, Saw, SpeciesId, StockId, Units};

use super::order::{species_name, stock_name};
use super::{
    Accessories, Board, Buy, CutLine, Piece, Plan, Sheet, SheetMarks, ShoppingLine, Size, Volume,
};

/// A length as the units show it, with its `~` where it is not exact.
#[must_use]
pub fn length(units: Units, length: Length) -> String {
    show(length, units).to_string()
}

/// The name a species is shown by.
#[must_use]
pub fn species(document: &Document, species: &SpeciesId) -> String {
    species_name(document, species).to_owned()
}

/// The name a stock is shown by.
#[must_use]
pub fn stock(document: &Document, stock: &StockId) -> String {
    stock_name(document, stock).to_owned()
}

/// A part by its name and number: `Leg (part 1)`.
#[must_use]
pub fn part(document: &Document, part: PartId) -> String {
    match document.part(part) {
        Some(found) => format!("{} (part {})", found.name, part.get()),
        None => format!("part {}", part.get()),
    }
}

/// The names on a line: one name alone when every part has it (`Leg`),
/// and otherwise each with its count (`Long apron (2), Long stretcher
/// (2)`).
#[must_use]
pub fn names(line: &CutLine) -> String {
    match line.names.as_slice() {
        [(name, _)] => name.clone(),
        named => named
            .iter()
            .map(|(name, count)| format!("{name} ({count})"))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

/// The layers a line's parts are in, by name, in the document's order.
#[must_use]
pub fn layers(document: &Document, line: &CutLine) -> String {
    line.layers
        .iter()
        .map(|id| {
            document
                .layer(*id)
                .map_or_else(|| format!("layer {}", id.get()), |layer| layer.name.clone())
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// A size to cut as three cells: thickness, width and length.
#[must_use]
pub fn size(units: Units, size: PartSize) -> [String; 3] {
    [
        length(units, size.thickness),
        length(units, size.width),
        length(units, size.length),
    ]
}

/// The length between shoulders: the stored length, where a joint makes
/// the length to cut longer. `None` where the two are the same.
#[must_use]
pub fn between_shoulders(units: Units, line: &CutLine) -> Option<String> {
    (line.stored.length != line.to_cut.length).then(|| length(units, line.stored.length))
}

/// What the flag on a line means, in plain words.
pub const NOT_SURE: &str = "size not sure: a joint of this part does not fit, so this size \
     leaves out anything that joint would add. Do not cut this part until the joint fits.";

/// A length to cut that is not sure, marked so wherever it is shown as
/// text: `55 1/2" ?`.
#[must_use]
pub fn unsure_length(text: &str) -> String {
    format!("{text} ?")
}

/// What the cut list says at its foot where it holds hardwood, which is
/// milled from rough boards cut long and wide first.
pub const FINISHED_SIZES: &str = "Sizes are finished sizes. From rough lumber, cut each part long \
     and wide first, then bring it to these sizes.";

/// What the cut list says at its foot where a part on it is cut from sheet
/// stock and listed at the least its stock's range of thickness allows:
/// that sheets vary, and to measure and cut the joints that take the sheet
/// to fit it. A sheet sold as 3/4 may come from 18.65 mm to 19.45 mm (PS
/// 1-22, Table 10), and every sheet in the catalogue is listed at the
/// least of such a range until the user gives what it measures.
pub const SHEETS_AT_THE_LEAST: &str = "Sheets vary in thickness: a sheet part you have not \
     measured is listed at the thinnest its sheet may come. Measure your sheet and cut dados, \
     grooves and rabbets to fit it.";

/// What the cut list says at its foot where it holds a part cut from sheet
/// stock and none is listed at the least of a range: every such part was
/// measured, or its stock gives one thickness.
pub const SHEETS_VARY: &str = "Sheets vary in thickness. Measure your sheet and cut dados, \
     grooves and rabbets to fit it.";

/// What `~` in front of a size means, as a sentence at the foot of a list
/// that shows one: `A size marked ~ is rounded to the nearest 1/64".`
///
/// The step is the one `kerf_core::units::show` rounds to in each
/// setting, written as the setting writes a length: 1/64 in in fractional
/// inches, 0.0001 in in decimal inches (its fourth and last decimal
/// place) and 0.001 mm in millimetres (its third). Each of those is shown
/// exactly, with no `~` of its own.
#[must_use]
pub fn rounded_sizes(units: Units) -> String {
    let step = match units {
        Units::FractionalInches => Length::SIXTY_FOURTH_INCH,
        // 25,400,000 / 10,000 = 2,540 nm, with nothing left over.
        Units::DecimalInches => Length::from_nm(Length::NM_PER_INCH / 10_000),
        // 1,000,000 / 1,000 = 1,000 nm.
        Units::Millimetres => Length::from_nm(Length::NM_PER_MM / 1_000),
    };
    format!(
        "A size marked ~ is rounded to the nearest {}.",
        length(units, step)
    )
}

/// Notes as one cell: each after a semicolon, or after a space where the
/// note before ends a sentence.
#[must_use]
pub fn join_notes(notes: &[String]) -> String {
    let mut joined = String::new();
    for note in notes {
        if !joined.is_empty() {
            joined.push_str(if joined.ends_with('.') { " " } else { "; " });
        }
        joined.push_str(note);
    }
    joined
}

/// What to say about a line: its size notes, the width or thickness it is
/// drawn at where a joint makes the blank larger, and the flag.
#[must_use]
pub fn notes(units: Units, line: &CutLine) -> Vec<String> {
    let mut said: Vec<String> = line.notes.iter().map(|note| note.describe(units)).collect();
    if line.stored.width != line.to_cut.width {
        said.push(format!(
            "drawn {} wide, cut {} wide for its joints",
            length(units, line.stored.width),
            length(units, line.to_cut.width)
        ));
    }
    if line.stored.thickness != line.to_cut.thickness {
        said.push(format!(
            "drawn {} thick, cut {} thick for its joints",
            length(units, line.stored.thickness),
            length(units, line.to_cut.thickness)
        ));
    }
    if line.unsure {
        said.push(NOT_SURE.to_owned());
    }
    said
}

/// A board's length for buying: as the units show it, and in inches also
/// in feet where it is a whole number of feet: `120" (10 ft)`.
#[must_use]
pub fn board_length(units: Units, board: Length) -> String {
    let shown = length(units, board);
    let foot = 12 * Length::NM_PER_INCH;
    match units {
        Units::FractionalInches | Units::DecimalInches
            if board.is_positive() && board.nm() % foot == 0 =>
        {
            format!("{shown} ({} ft)", board.nm() / foot)
        }
        _ => shown,
    }
}

/// The smallest volume the units show: 0.01 board feet in inches, 0.0001
/// m³ in millimetres, as a bare number.
#[must_use]
pub const fn least_volume(units: Units) -> &'static str {
    match units {
        Units::FractionalInches | Units::DecimalInches => "0.01",
        Units::Millimetres => "0.0001",
    }
}

/// Whether a volume is something but shows as nothing in the units.
#[must_use]
pub fn under_least(units: Units, amount: Volume) -> bool {
    let shown = match units {
        Units::FractionalInches | Units::DecimalInches => amount.board_feet_hundredths(),
        Units::Millimetres => amount.cubic_metres_ten_thousandths(),
    };
    amount.cubic_nm > 0 && shown == 0
}

/// The unit of hardwood's volume, said to be the parts': `board feet in
/// the parts`, `m³ in the parts`.
#[must_use]
pub const fn in_the_parts_unit(units: Units) -> &'static str {
    match units {
        Units::FractionalInches | Units::DecimalInches => "board feet in the parts",
        Units::Millimetres => "m³ in the parts",
    }
}

/// Hardwood's volume as what is in the parts, which is not what a yard
/// sells: `1.78 board feet in the parts`, `0.0042 m³ in the parts`. A
/// volume that shows as nothing but is not nothing: `under 0.01 board feet
/// in the parts`.
#[must_use]
pub fn in_the_parts(units: Units, amount: Volume) -> String {
    if under_least(units, amount) {
        format!("under {} {}", least_volume(units), in_the_parts_unit(units))
    } else {
        format!(
            "{} {}",
            volume_number(units, amount),
            in_the_parts_unit(units)
        )
    }
}

/// A volume as a bare number: board feet to two places in inches, cubic
/// metres to four in millimetres.
#[must_use]
pub fn volume_number(units: Units, volume: Volume) -> String {
    match units {
        Units::FractionalInches | Units::DecimalInches => {
            let hundredths = volume.board_feet_hundredths();
            format!("{}.{:02}", hundredths / 100, hundredths % 100)
        }
        Units::Millimetres => {
            let parts = volume.cubic_metres_ten_thousandths();
            format!("{}.{:04}", parts / 10_000, parts % 10_000)
        }
    }
}

/// So many sheets of a size: `2 sheets of 48" x 96"`.
fn sheets(units: Units, count: usize, width: Length, long: Length) -> String {
    let sheet = if count == 1 { "sheet" } else { "sheets" };
    format!(
        "{count} {sheet} of {} x {}",
        length(units, width),
        length(units, long)
    )
}

/// Stock with no lengths listed, by its pieces: `4 pieces, 141" in all`,
/// and where the blade's allowance makes it more, ` (141 3/8" with the 3
/// cuts between them)`; one piece, `1 piece, 35 1/4"`.
fn in_all(units: Units, pieces: usize, total: Length, with_cuts: Length) -> String {
    if pieces == 1 {
        return format!("1 piece, {}", length(units, total));
    }
    let mut said = format!("{pieces} pieces, {} in all", length(units, total));
    if let Some(cuts) = with_the_cuts(units, pieces, total, with_cuts) {
        said.push_str(&format!(" ({cuts})"));
    }
    said
}

/// Stock with no lengths listed, what its pieces take with the blade's
/// allowance between them: `141 3/8" with the 3 cuts between them`, or
/// `None` where that is no more than the pieces alone.
#[must_use]
pub fn with_the_cuts(
    units: Units,
    pieces: usize,
    total: Length,
    with_cuts: Length,
) -> Option<String> {
    if with_cuts <= total {
        return None;
    }
    let cuts = pieces.saturating_sub(1);
    let between = if cuts == 1 {
        "the cut between them".to_owned()
    } else {
        format!("the {cuts} cuts between them")
    };
    Some(format!("{} with {between}", length(units, with_cuts)))
}

/// Why a stock has no layout: no lengths, or for a sheet no sheet size.
fn nothing_listed(document: &Document, stock: &StockId) -> &'static str {
    match document.stock(stock).map(|stock| stock.category) {
        Some(kerf_core::Category::Sheet) => "no sheet size is listed for this stock",
        _ => "no lengths are listed for this stock",
    }
}

/// What to buy: `2 of 120" (10 ft)`; `4 pieces, 141" in all (141 3/8" with
/// the 3 cuts between them)`; `2 sheets of 48" x 96"`; `1.78 board feet in
/// the parts`. For a stock that lists no lengths the
/// longest part is a note, [`longest_part`], and not said here.
#[must_use]
pub fn buy(document: &Document, line: &ShoppingLine) -> String {
    let units = document.units();
    match &line.buy {
        Buy::Boards(counts) if counts.is_empty() => "no boards".to_owned(),
        Buy::Boards(counts) => counts
            .iter()
            .map(|(each, count)| format!("{count} of {}", board_length(units, *each)))
            .collect::<Vec<_>>()
            .join(", "),
        Buy::InAll {
            total,
            pieces,
            with_cuts,
            ..
        } => in_all(units, *pieces, *total, *with_cuts),
        Buy::Sheets {
            count,
            width,
            length,
        } => sheets(units, *count, *width, *length),
        Buy::Hardwood { volume: amount, .. } => in_the_parts(units, *amount),
    }
}

/// The longest part of a stock with no layout, and why there is none:
/// `the longest part is 35 1/4"; no lengths are listed for this stock, so
/// it is not laid out`.
#[must_use]
pub fn longest_part(document: &Document, stock: &StockId, longest: Length) -> String {
    format!(
        "the longest part is {}; {}, so it is not laid out",
        length(document.units(), longest),
        nothing_listed(document, stock)
    )
}

/// What a line of hardwood is counted on, that it is the parts alone and
/// more must be bought, and its longest and widest part: `the parts alone,
/// at a rough thickness of 1": boards are sold whole, so buy more,
/// allowing for ripping, jointing, end trim and defects. The longest part
/// is 60", the widest 1 1/2".` `None` for any other line.
#[must_use]
pub fn counted_on(document: &Document, line: &ShoppingLine) -> Option<String> {
    let Buy::Hardwood {
        rough_thickness,
        longest,
        widest,
        ..
    } = &line.buy
    else {
        return None;
    };
    let units = document.units();
    let on = match rough_thickness {
        Some(rough) => format!("at a rough thickness of {}", length(units, *rough)),
        None => "at their own thickness, as this stock lists no rough thickness".to_owned(),
    };
    Some(format!(
        "the parts alone, {on}: boards are sold whole, so buy more, allowing for ripping, \
         jointing, end trim and defects. The longest part is {}, the widest {}.",
        length(units, *longest),
        length(units, *widest)
    ))
}

/// The parts a line leaves out, named: `not laid out, longer than any
/// length listed: Rail (part 1). Buy it separately.` `None` where it leaves none out.
#[must_use]
pub fn left_out(document: &Document, line: &ShoppingLine) -> Option<String> {
    if line.left_out.is_empty() {
        return None;
    }
    let why = match line.buy {
        Buy::Sheets { .. } => "larger than a sheet",
        _ => "longer than any length listed",
    };
    Some(format!(
        "not laid out, {why}: {}. Buy it separately.",
        parts(document, &line.left_out)
    ))
}

/// Parts by name and number, in the order given.
fn parts(document: &Document, ids: &[PartId]) -> String {
    ids.iter()
        .map(|id| part(document, *id))
        .collect::<Vec<_>>()
        .join(", ")
}

/// What to say of one line of the shopping list besides what to buy:
/// how hardwood is counted, a stock with no layout, the parts left out,
/// and the parts not sure of their size.
#[must_use]
pub fn shopping_notes(document: &Document, line: &ShoppingLine) -> Vec<String> {
    let mut said = Vec::new();
    if let Buy::InAll { longest, .. } = line.buy {
        said.push(longest_part(document, &line.stock, longest));
    }
    said.extend(counted_on(document, line));
    said.extend(left_out(document, line));
    said.extend(tight_count(line));
    said.extend(unsure_parts(document, &line.unsure));
    said
}

/// A part on a board or a strip, by its name and length: `Long apron 58"`.
#[must_use]
pub fn piece(document: &Document, piece: &Piece) -> String {
    format!(
        "{} {}",
        name(document, piece.part),
        length(document.units(), piece.length)
    )
}

/// A board in the layout: its number, its length, each part's name and
/// length in order, and what is left over: `Board 1, 120" (10 ft): Long
/// apron 58", Long apron 58"; 3 3/4" left over`.
#[must_use]
pub fn board(document: &Document, number: usize, board: &Board) -> String {
    let units = document.units();
    let pieces = board
        .pieces
        .iter()
        .map(|each| piece(document, each))
        .collect::<Vec<_>>()
        .join(", ");
    let left = left_over(units, board);
    format!(
        "Board {number}, {}: {pieces}; {left}",
        board_length(units, board.length)
    )
}

/// A sheet in the layout: its number, and each strip with its width and
/// its parts: `Sheet 1: a strip 24" wide for Top 60"; a strip 24" wide for
/// Shelf 53"`.
#[must_use]
pub fn sheet(document: &Document, number: usize, sheet: &Sheet) -> String {
    let units = document.units();
    let strips = sheet
        .strips
        .iter()
        .map(|strip| {
            let pieces = strip
                .pieces
                .iter()
                .map(|each| piece(document, each))
                .collect::<Vec<_>>()
                .join(", ");
            format!("a strip {} wide for {pieces}", length(units, strip.width))
        })
        .collect::<Vec<_>>()
        .join("; ");
    format!("Sheet {number}: {strips}")
}

/// Cuts that take more than is spare for them: `tight: the 6 cuts between
/// these parts take 3/4" with a 1/8" blade, and this board has nothing to
/// spare`. `named` names them in the singular and the plural: `cut between
/// these parts`, `cuts between these parts`.
fn tight(
    units: Units,
    cuts: usize,
    named: (&str, &str),
    saw: Saw,
    spare: Length,
    holder: &str,
) -> String {
    let take = Length::from_nm(
        i64::try_from(cuts)
            .unwrap_or(i64::MAX)
            .saturating_mul(saw.kerf.nm()),
    );
    let taking = if cuts == 1 {
        format!("the {} takes {}", named.0, length(units, take))
    } else {
        format!("the {cuts} {} take {}", named.1, length(units, take))
    };
    let spared = if spare.is_positive() {
        format!("has only {} to spare", length(units, spare))
    } else {
        "has nothing to spare".to_owned()
    };
    format!(
        "tight: {taking} with a {} blade, and this {holder} {spared}",
        length(units, saw.kerf)
    )
}

/// A board whose cuts between parts take more than it has left over,
/// where the blade was not allowed for: `tight: the 6 cuts between these
/// parts take 3/4" with a 1/8" blade, and this board has nothing to
/// spare`. `None` for a board that is not tight.
#[must_use]
pub fn tight_board(units: Units, board: &Board, saw: Saw) -> Option<String> {
    board.short_by(saw)?;
    Some(tight(
        units,
        board.cuts(),
        ("cut between these parts", "cuts between these parts"),
        saw,
        board.left_over,
        "board",
    ))
}

/// What a sheet stated as so wide or long may be under.
const MEASURE: &str = "a sheet may be a little under its stated size, so measure yours";

/// What to say of a sheet's marks, each a line of its own: tight across
/// it (`tight: the rip between these strips takes 1/8" with a 1/8" blade,
/// and this sheet has nothing to spare`), used to its full width (`uses
/// the sheet's full width: a sheet may be a little under its stated size,
/// so measure yours`), and for each strip, tight along it (`tight: the 2
/// cuts along the 24" strip take 1/4" …, and this strip has only 1/2" to
/// spare`) or used to its full length (`the 24" strip uses the sheet's
/// full length: …`).
#[must_use]
pub fn sheet_marks(units: Units, marks: &SheetMarks, saw: Saw) -> Vec<String> {
    let mut said = Vec::new();
    if marks.short_by.is_some() {
        said.push(tight(
            units,
            marks.rips,
            ("rip between these strips", "rips between these strips"),
            saw,
            marks.spare,
            "sheet",
        ));
    }
    if marks.full_width {
        said.push(format!("uses the sheet's full width: {MEASURE}"));
    }
    for strip in &marks.strips {
        let width = length(units, strip.width);
        if strip.short_by.is_some() {
            said.push(tight(
                units,
                strip.cuts,
                (
                    &format!("cut along the {width} strip"),
                    &format!("cuts along the {width} strip"),
                ),
                saw,
                strip.spare,
                "strip",
            ));
        }
        if strip.full_length {
            said.push(format!(
                "the {width} strip uses the sheet's full length: {MEASURE}"
            ));
        }
    }
    said
}

/// On a shopping line, how many of its boards or sheets the layout marks:
/// `1 board is tight: see the cutting layout`, `2 sheets are tight: see the
/// cutting layout`. `None` where none is.
#[must_use]
pub fn tight_count(line: &ShoppingLine) -> Option<String> {
    if line.tight == 0 {
        return None;
    }
    let (one, many) = match line.buy {
        Buy::Sheets { .. } => ("sheet", "sheets"),
        _ => ("board", "boards"),
    };
    Some(if line.tight == 1 {
        format!("1 {one} is tight: see the cutting layout")
    } else {
        format!("{} {many} are tight: see the cutting layout", line.tight)
    })
}

/// A part's name alone, or its number where the document lacks it.
fn name(document: &Document, id: PartId) -> String {
    document
        .part(id)
        .map_or_else(|| format!("part {}", id.get()), |found| found.name.clone())
}

/// How the sheets were counted.
pub const SHEETS_COUNTED: &str = "Sheets are counted by ripping each sheet lengthwise into strips, \
     each as wide as its widest part, and crosscutting the parts from each strip. No part is \
     turned. A better layout may need fewer sheets.";

/// That the layout allows no end trim, and what to do about a bad end.
pub const BOARD_ENDS: &str = "No end trim is allowed for. If a board's end is split or out of \
     square, cut it off first and check that the board still holds its parts, or buy the next \
     length up.";

/// The saw the layout is for: `blade 1/8" wide, allowed for` or `blade
/// 1/8" wide, not allowed for`.
#[must_use]
pub fn saw(units: Units, saw: Saw) -> String {
    let allowed = if saw.allow_kerf {
        "allowed for"
    } else {
        "not allowed for"
    };
    format!("blade {} wide, {allowed}", length(units, saw.kerf))
}

/// The saw a plan is for, as a sentence at the foot of a list: `Laid out
/// for the saw: blade 1/8" wide, allowed for.`
#[must_use]
pub fn laid_out_for(units: Units, chosen: Saw) -> String {
    let mut said = format!("Laid out for the saw: {}.", saw(units, chosen));
    if !chosen.allow_kerf {
        said.push_str(" Each cut between two parts still takes that much from its board.");
    }
    said
}

/// The parts of a plan whose size to cut is not sure. `None` where every
/// part's is.
#[must_use]
pub fn unsure(document: &Document, plan: &Plan) -> Option<String> {
    unsure_as(document, &plan.unsure, "laid out")
}

/// These parts of one shopping line, said to be not sure of their size:
/// `Size not sure, because a joint does not fit: Rail (part 2). Each is
/// counted without anything that joint would add.` `None` for no parts.
/// It starts a sentence, so it never follows a semicolon: a table gives
/// it a line of its own.
#[must_use]
pub fn unsure_parts(document: &Document, unsure: &[PartId]) -> Option<String> {
    unsure_as(document, unsure, "counted")
}

/// These parts, not sure of their size, and what was done without the
/// joint: `laid out` in the layout, `counted` on a shopping line.
fn unsure_as(document: &Document, unsure: &[PartId], done: &str) -> Option<String> {
    (!unsure.is_empty()).then(|| {
        format!(
            "Size not sure, because a joint does not fit: {}. Each is {done} without \
             anything that joint would add.",
            parts(document, unsure)
        )
    })
}

/// The names of the three lists, as a page or a command heads them.
pub const CUT_LIST: &str = "Cut list";
/// See [`CUT_LIST`].
pub const SHOPPING_LIST: &str = "Shopping list";
/// See [`CUT_LIST`].
pub const CUTTING_LAYOUT: &str = "Cutting layout";

/// So many parts: `1 part`, `8 parts`.
#[must_use]
pub fn parts_count(count: usize) -> String {
    if count == 1 {
        "1 part".to_owned()
    } else {
        format!("{count} parts")
    }
}

/// A species' total on the cut list: `Douglas fir: 8 parts`.
#[must_use]
pub fn species_parts(document: &Document, species_id: &SpeciesId, count: usize) -> String {
    format!("{}: {}", species(document, species_id), parts_count(count))
}

/// The cut list's total: `In all: 22 parts`. Parts of different woods are
/// counted together here and nowhere else: a count of pieces to cut is
/// the same whatever they are cut from.
#[must_use]
pub fn all_parts(count: usize) -> String {
    format!("In all: {}", parts_count(count))
}

/// A wood and the stock it is cut from: `Douglas fir, 2x4`.
#[must_use]
pub fn wood(document: &Document, species_id: &SpeciesId, stock_id: &StockId) -> String {
    format!(
        "{}, {}",
        species(document, species_id),
        stock(document, stock_id)
    )
}

/// What is left of a board: `3 3/4" left over`, or `nothing left over`.
#[must_use]
pub fn left_over(units: Units, board: &Board) -> String {
    if board.left_over.is_positive() {
        format!("{} left over", length(units, board.left_over))
    } else {
        "nothing left over".to_owned()
    }
}

/// A species' totals on the shopping list, one for each way it is bought,
/// or `None` for a species the list does not hold: `Douglas fir in all: 2
/// boards; 141" of 4x4`. Boards are counted, not their lengths added up
/// across stocks; stock bought by total length is named with its length.
#[must_use]
pub fn species_buys(
    document: &Document,
    species_id: &SpeciesId,
    list: &super::ShoppingList,
) -> Option<String> {
    let units = document.units();
    let (_, totals) = list
        .species_totals()
        .into_iter()
        .find(|(each, _)| each == species_id)?;
    let mut said = Vec::new();
    if totals.boards > 0 {
        let boards = if totals.boards == 1 {
            "board"
        } else {
            "boards"
        };
        said.push(format!("{} {boards}", totals.boards));
    }
    for (stock_id, total) in &totals.in_all {
        said.push(format!(
            "{} of {}",
            length(units, *total),
            stock(document, stock_id)
        ));
    }
    if totals.sheets > 0 {
        let sheets = if totals.sheets == 1 {
            "sheet"
        } else {
            "sheets"
        };
        said.push(format!("{} {sheets}", totals.sheets));
    }
    if let Some(amount) = totals.volume {
        said.push(in_the_parts(units, amount));
    }
    if said.is_empty() {
        said.push("nothing to buy".to_owned());
    }
    Some(format!(
        "{} in all: {}",
        species(document, species_id),
        said.join("; ")
    ))
}

/// Where a page is in a file: `page 2 of 5`.
#[must_use]
pub fn page(number: usize, of: usize) -> String {
    format!("page {number} of {of}")
}

/// What a CSV says of a row whose numbers the units rounded.
#[must_use]
pub const fn rounded(units: Units) -> &'static str {
    match units {
        Units::FractionalInches => "rounded to the nearest 1/64 in",
        Units::DecimalInches => "rounded to the nearest 0.0001 in",
        Units::Millimetres => "rounded to the nearest 0.001 mm",
    }
}

/// What the cut list says, once, where a joint of its parts does not fit:
/// such a joint brings nothing with it (ADR 0020), so what it would need
/// made is missing from "Also make", as its wood is from the sizes. It
/// names no accessory: a list of some would read as the whole of them,
/// and a new kind would have to be added to it.
pub const BRINGS_NOTHING_MADE: &str = "A joint that does not fit brings nothing to this list: \
     anything it would need made is left out until it fits.";

/// What the shopping list says, once, where a joint of its parts does not
/// fit: what it would need bought is missing from "Hardware". It names no
/// accessory, as [`BRINGS_NOTHING_MADE`] names none.
pub const BRINGS_NOTHING_BOUGHT: &str = "A joint that does not fit brings nothing to this list: \
     anything it would need bought is left out until it fits.";

/// The heading of what the cut list says to make besides the parts.
pub const ALSO_MAKE: &str = "Also make";

/// The heading of what the shopping list says to buy besides the wood.
pub const HARDWARE: &str = "Hardware";

/// What the cut list says under "Also make": where they come from, and
/// that the layout and the wood to buy leave them out (ADR 0020). A key
/// or a peg may want a harder wood than the parts it sits in, as the
/// keyed scarf's own note says, so the offcuts are not the only source.
pub const FROM_OFFCUTS: &str = "Make these from offcuts, or from a harder wood where the \
     joint's notes ask for one. They are not on the cutting layout, and the wood to buy does \
     not count them.";

/// What the lists add to the name of a piece cut larger than the room it
/// fills and trimmed once driven home, after a comma so that the plural
/// stays on the name: `Pegs, to trim` ([`listed`]).
pub const TRIMMED: &str = "to trim";

/// What a list says once under its "Also make" where a row is
/// [`TRIMMED`]: why a peg is longer than its post is thick, and what to do
/// with what stands out.
pub const TO_TRIM: &str = "A piece to trim is listed as the blank to cut, larger than the room \
     it fills: drive it home, then saw it off flush.";

/// What a list says where it gives a flat piece's size, which has no
/// columns of its own to say which size is which.
pub const FLAT_SIZE: &str = "A flat piece's size is its thickness x width x length, the grain \
     along its length.";

/// What an accessory is, as a list names it: its label with a capital
/// letter, `Loose tenon`.
#[must_use]
pub fn accessory(label: &str) -> String {
    let mut letters = label.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// An accessory's size in the project's units: a trade name as it is
/// (`#20`); a round piece by its diameter and length (`3/8" diameter, 2"
/// long`); a flat piece by thickness, width and length, the order of the
/// cut list's columns (`1/4" x 1 1/2" x 2"`); and a screw by its length
/// (`1 1/4" long`).
#[must_use]
pub fn accessory_size(units: Units, size: Size) -> String {
    match size {
        Size::Named(name) => name.to_owned(),
        Size::Round {
            diameter,
            length: long,
        } => format!(
            "{} diameter, {} long",
            length(units, diameter),
            length(units, long)
        ),
        Size::Flat {
            width,
            thickness,
            length: long,
        } => format!(
            "{} x {} x {}",
            length(units, thickness),
            length(units, width),
            length(units, long)
        ),
        Size::Long { length: long } => format!("{} long", length(units, long)),
    }
}

/// The layers of the parts some accessories sit in, by name, each once, in
/// the document's order of layers: the layers a list of chosen layers
/// takes them by.
#[must_use]
pub fn accessory_layers(document: &Document, accessories: &Accessories) -> String {
    document
        .layers()
        .iter()
        .filter(|layer| {
            accessories
                .parts
                .iter()
                .filter_map(|id| document.part(*id))
                .any(|part| part.layer == layer.id)
        })
        .map(|layer| layer.name.clone())
        .collect::<Vec<_>>()
        .join(", ")
}

/// More than one of what an accessory's `label` names: `dowels`, `loose
/// tenons`. A label of several parts puts the thing's name first and what
/// describes it after a comma (ADR 0020: the word says which box to buy),
/// so only the name is made plural: `pocket screws, #8 coarse thread,
/// Maxi-Loc head`. A list beside a count names it by [`named`].
#[must_use]
pub fn plural(label: &str) -> String {
    match label.split_once(", ") {
        Some((name, rest)) => format!("{}, {rest}", plural_word(name)),
        None => plural_word(label),
    }
}

/// More than one of `name`, a name without a comma.
fn plural_word(label: &str) -> String {
    if label.ends_with(['s', 'x']) || label.ends_with("sh") || label.ends_with("ch") {
        format!("{label}es")
    } else {
        format!("{label}s")
    }
}

/// So many accessories of one label and size, in one phrase, as anything
/// that says what a joint brings with it should word it, so that it reads
/// as the lists do: `2 dowels, 3/8" diameter, 2" long`; `1 biscuit, #20`;
/// `1 loose tenon, 1/4" x 1 1/2" x 2"`. The size is [`accessory_size`]'s.
#[must_use]
pub fn counted(units: Units, label: &str, count: usize, size: Size) -> String {
    format!(
        "{count} {}, {}",
        agreeing(label, count),
        accessory_size(units, size)
    )
}

/// What `count` accessories of `label` are called, with nothing else: the
/// label as it is for one, [`plural`] for any other count, none too.
fn agreeing(label: &str, count: usize) -> String {
    if count == 1 {
        label.to_owned()
    } else {
        plural(label)
    }
}

/// What a list names `count` accessories of one `label` in the cell beside
/// their count: one rule for the window's tables, the PDF and both CSVs.
/// Singular for one and plural otherwise, the plural on the name before
/// the first comma as [`plural`] makes it, with a capital letter as
/// [`accessory`] gives it: `Loose tenon` beside 1, `Dowels` beside 4,
/// `Pocket screws, #7 fine thread, Maxi-Loc head` beside 2.
#[must_use]
pub fn named(label: &str, count: usize) -> String {
    accessory(&agreeing(label, count))
}

/// What a list names a row of accessories beside its count: [`named`],
/// and for those cut long and trimmed, [`TRIMMED`] after a comma at the
/// end, so that the plural is still on the name: `Pegs, to trim`, `Wedge,
/// to trim`. The one rule for the window's tables, the PDF, the text and
/// both CSVs.
#[must_use]
pub fn listed(accessories: &Accessories) -> String {
    let name = named(accessories.label, accessories.count);
    if accessories.trimmed {
        format!("{name}, {TRIMMED}")
    } else {
        name
    }
}

/// The parts some accessories sit in, by name and number: `Rail (part 1),
/// Post (part 2)`.
#[must_use]
pub fn sits_in(document: &Document, accessories: &Accessories) -> String {
    parts(document, &accessories.parts)
}
