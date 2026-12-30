// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The lists as CSV for a spreadsheet
//! (`docs/adr/0016-files-for-other-programs.md`, "CSV").
//!
//! RFC 4180 with CRLF line ends, in UTF-8 with a byte order mark. In
//! decimal inches and in millimetres a length is a bare number with its
//! unit in the column's heading. In fractional inches it is written as
//! Kerf shows it, with the inch mark and its `~` where it is not exact, and
//! the same sizes come again as decimal inches at the end of the row. A
//! cell that a spreadsheet would run as a formula gets an apostrophe in
//! front.

use kerf_core::units::show;
use kerf_core::{Document, Length, Units};

use super::words;
use super::{Accessories, Buy, CutList, ShoppingList, Size};

/// The byte order mark that makes Excel read the file as UTF-8.
const BYTE_ORDER_MARK: &str = "\u{feff}";

/// One cell, made safe: an apostrophe in front of what a spreadsheet would
/// take for a formula, and quotes round a cell with a comma, a quote, a
/// carriage return or a line feed, its own quotes doubled.
#[must_use]
pub fn cell(text: &str) -> String {
    let guarded = if text.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{text}")
    } else {
        text.to_owned()
    };
    if guarded.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

/// The text of a file: the mark, then each row's cells joined by commas,
/// each row ended by CRLF.
fn file(rows: &[Vec<String>]) -> String {
    let mut text = BYTE_ORDER_MARK.to_owned();
    for row in rows {
        let cells: Vec<String> = row.iter().map(|each| cell(each)).collect();
        text.push_str(&cells.join(","));
        text.push_str("\r\n");
    }
    text
}

/// A length as a bare number in the units' own unit: decimal inches in
/// both inch settings, millimetres in millimetres. Rounded as the app
/// rounds it; whether it was is the second value.
fn number(units: Units, length: Length) -> (String, bool) {
    let decimal = match units {
        Units::FractionalInches | Units::DecimalInches => Units::DecimalInches,
        Units::Millimetres => Units::Millimetres,
    };
    let shown = show(length, decimal);
    let bare = shown
        .text
        .trim_end_matches(" mm")
        .trim_end_matches('"')
        .to_owned();
    (bare, shown.exact)
}

/// A length's main cell: as shown in fractional inches, a bare number in
/// the others. Whether it was rounded is the second value.
fn main_cell(units: Units, length: Length) -> (String, bool) {
    match units {
        Units::FractionalInches => {
            let shown = show(length, units);
            (shown.to_string(), shown.exact)
        }
        Units::DecimalInches | Units::Millimetres => number(units, length),
    }
}

/// The heading of a length column: with its unit, except in fractional
/// inches, where the cells carry the inch mark.
fn heading(units: Units, name: &str) -> String {
    match units {
        Units::FractionalInches => name.to_owned(),
        Units::DecimalInches => format!("{name} (in)"),
        Units::Millimetres => format!("{name} (mm)"),
    }
}

/// The cut list as CSV: Species, Stock, Quantity, Names, Layers,
/// Thickness, Width, Length to cut, Between shoulders, Notes; in fractional
/// inches then the four sizes again in decimal inches.
///
/// After the parts, a row for each thing the joints bring with them to be
/// made ([`super::CutList::also_make`]), in the same columns so that a
/// spreadsheet can sort and filter the file as one table: no species,
/// `Also make` for the stock, the layers of the parts it sits in, and its
/// sizes as a blank to cut. Where one is to trim, a row with nothing but
/// its Notes cell says once what that means ([`words::TO_TRIM`]).
#[must_use]
pub fn cut_list_csv(document: &Document, list: &CutList) -> String {
    let units = document.units();
    let sizes = ["Thickness", "Width", "Length to cut", "Between shoulders"];
    let mut head: Vec<String> = ["Species", "Stock", "Quantity", "Names", "Layers"]
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    head.extend(sizes.iter().map(|name| heading(units, name)));
    head.push("Notes".to_owned());
    if units == Units::FractionalInches {
        head.extend(sizes.iter().map(|name| format!("{name} (in)")));
    }
    let mut rows = vec![head];
    for line in &list.lines {
        let shoulders = (line.stored.length != line.to_cut.length).then_some(line.stored.length);
        let lengths = [
            Some(line.to_cut.thickness),
            Some(line.to_cut.width),
            Some(line.to_cut.length),
            shoulders,
        ];
        let mut exact = true;
        let mut main = Vec::new();
        let mut extra = Vec::new();
        for size in lengths {
            match size {
                Some(size) => {
                    let (text, is_exact) = main_cell(units, size);
                    exact &= is_exact;
                    main.push(text);
                    extra.push(number(units, size).0);
                }
                None => {
                    main.push(String::new());
                    extra.push(String::new());
                }
            }
        }
        let mut notes = words::notes(units, line);
        // In fractional inches the `~` says a size was rounded; a bare
        // number has no room for it, so the notes say it.
        if !exact && units != Units::FractionalInches {
            notes.push(words::rounded(units).to_owned());
        }
        let mut row = vec![
            words::species(document, &line.species),
            words::stock(document, &line.stock),
            line.quantity().to_string(),
            words::names(line),
            words::layers(document, line),
        ];
        row.extend(main);
        row.push(words::join_notes(&notes));
        if units == Units::FractionalInches {
            row.extend(extra);
        }
        rows.push(row);
    }
    rows.extend(also_make_rows(document, &list.also_make));
    say_what_to_trim(&mut rows, &list.also_make, 9);
    if !list.misfits.is_empty() {
        rows.push(said_once(rows[0].len(), 9, words::BRINGS_NOTHING_MADE));
    }
    file(&rows)
}

/// The shopping list as CSV: Species, Stock, Quantity, Unit, Size, Notes;
/// in fractional inches then the size again in decimal inches.
///
/// Boards take one row for each length. Parts not sure of their size are
/// said on a row of their own under their line, with nothing to buy on it. The quantity is a bare number:
/// boards, sheets, or board feet or cubic metres in the parts as the Unit
/// cell says (a volume under the least figure shown is written as that
/// figure, and its notes say "under"), and
/// for a stock that lists no lengths the total length, in inches or
/// millimetres as the Unit cell says.
///
/// After the wood, a row for each kind and size of hardware
/// ([`super::ShoppingList::hardware`]), in the same columns: no species,
/// `Hardware` for the stock, the count, and what it is for the unit. Where
/// one is to trim, a row with nothing but its Notes cell says once what
/// that means ([`words::TO_TRIM`]), as under the cut list's.
#[must_use]
pub fn shopping_list_csv(document: &Document, list: &ShoppingList) -> String {
    let units = document.units();
    let mut head: Vec<String> = ["Species", "Stock", "Quantity", "Unit"]
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    head.push(heading(units, "Size"));
    head.push("Notes".to_owned());
    if units == Units::FractionalInches {
        head.push("Size (in)".to_owned());
    }
    let mut rows = vec![head];
    for line in &list.lines {
        let species = words::species(document, &line.species);
        let stock = words::stock(document, &line.stock);
        let unsure = words::unsure_parts(document, &line.unsure);
        // Each row: quantity, unit, size, size in decimal inches, and what
        // to say where a bare number in it was rounded. In fractional
        // inches a size cell carries its own `~`.
        let rounded = |exact: bool| {
            (!exact && units != Units::FractionalInches).then(|| words::rounded(units))
        };
        let mut each: Vec<(String, String, String, String, Option<&str>)> = Vec::new();
        // First in the notes: for hardwood under the least figure shown,
        // `under 0.01 board feet in the parts`; for stock with no lengths,
        // what its pieces take with the cuts between them.
        let mut under_note: Option<String> = None;
        match &line.buy {
            Buy::Boards(counts) if counts.is_empty() => {
                each.push((
                    "0".to_owned(),
                    "boards".to_owned(),
                    String::new(),
                    String::new(),
                    None,
                ));
            }
            Buy::Boards(counts) => {
                for (board, count) in counts {
                    let (size, exact) = main_cell(units, *board);
                    each.push((
                        count.to_string(),
                        "boards".to_owned(),
                        size,
                        number(units, *board).0,
                        rounded(exact),
                    ));
                }
            }
            Buy::InAll {
                total,
                pieces,
                with_cuts,
                ..
            } => {
                under_note = words::with_the_cuts(units, *pieces, *total, *with_cuts);
                let (quantity, exact) = number(units, *total);
                // The quantity is a bare number in every setting, so in
                // fractional inches too only the notes can say it was
                // rounded.
                let note = (!exact).then(|| {
                    words::rounded(match units {
                        Units::Millimetres => Units::Millimetres,
                        Units::FractionalInches | Units::DecimalInches => Units::DecimalInches,
                    })
                });
                let unit = match units {
                    Units::FractionalInches | Units::DecimalInches => "inches in all",
                    Units::Millimetres => "mm in all",
                };
                each.push((
                    quantity,
                    unit.to_owned(),
                    String::new(),
                    String::new(),
                    note,
                ));
            }
            Buy::Sheets {
                count,
                width,
                length,
            } => {
                let (across, exact_across) = main_cell(units, *width);
                let (along, exact_along) = main_cell(units, *length);
                let decimal = format!("{} x {}", number(units, *width).0, number(units, *length).0);
                each.push((
                    count.to_string(),
                    "sheets".to_owned(),
                    format!("{across} x {along}"),
                    decimal,
                    rounded(exact_across && exact_along),
                ));
            }
            Buy::Hardwood { volume, .. } => {
                // A volume that shows as nothing is written as the least
                // figure, and its notes say it is under that.
                let (quantity, under) = if words::under_least(units, *volume) {
                    (
                        words::least_volume(units).to_owned(),
                        Some(words::in_the_parts(units, *volume)),
                    )
                } else {
                    (words::volume_number(units, *volume), None)
                };
                under_note = under;
                each.push((
                    quantity,
                    words::in_the_parts_unit(units).to_owned(),
                    String::new(),
                    String::new(),
                    None,
                ));
            }
        }
        for (place, (quantity, unit, size, decimal, note)) in each.into_iter().enumerate() {
            // The notes are the line's, said once, on its first row.
            let mut notes: Vec<String> = if place == 0 {
                under_note
                    .take()
                    .into_iter()
                    .chain(
                        words::shopping_notes(document, line)
                            .into_iter()
                            .filter(|said| Some(said) != unsure.as_ref()),
                    )
                    .collect()
            } else {
                Vec::new()
            };
            notes.extend(note.map(str::to_owned));
            let mut row = vec![species.clone(), stock.clone(), quantity, unit, size];
            row.push(words::join_notes(&notes));
            if units == Units::FractionalInches {
                row.push(decimal);
            }
            rows.push(row);
        }
        // The parts not sure of their size start a sentence, so they take
        // a row of their own under the line, with nothing to buy on it.
        if let Some(said) = unsure {
            let mut row = vec![species.clone(), stock.clone(), String::new(), String::new()];
            row.push(String::new());
            row.push(said);
            if units == Units::FractionalInches {
                row.push(String::new());
            }
            rows.push(row);
        }
    }
    rows.extend(hardware_rows(document, &list.hardware));
    say_what_to_trim(&mut rows, &list.hardware, 5);
    if !list.misfits.is_empty() {
        rows.push(said_once(rows[0].len(), 5, words::BRINGS_NOTHING_BOUGHT));
    }
    file(&rows)
}

/// Where any of `counted` is to trim, a row after them with nothing in it
/// but [`words::TO_TRIM`] in the Notes column, `at`: the one rule for both
/// lists, as the printed lists say it once under "Also make" or
/// "Hardware", whichever holds a row to trim.
fn say_what_to_trim(rows: &mut Vec<Vec<String>>, counted: &[Accessories], at: usize) {
    if counted.iter().any(|each| each.trimmed) {
        let width = rows.first().map_or(0, Vec::len);
        rows.push(said_once(width, at, words::TO_TRIM));
    }
}

/// A row of `width` cells with nothing in it but `sentence` in the Notes
/// column, `at`: what the file says once, at its end, as the printed list
/// says it once at its foot, and not on every row it is true of.
fn said_once(width: usize, at: usize, sentence: &str) -> Vec<String> {
    let mut row = vec![String::new(); width];
    if let Some(notes) = row.get_mut(at) {
        sentence.clone_into(notes);
    }
    row
}

/// An accessory's lengths as the cut list's columns take them: thickness,
/// width and length. A flat piece fills all three; a round one is made
/// from a square blank as wide and thick as it is across, so its diameter
/// is both its thickness and its width; a screw has its length alone and a
/// trade name none.
fn blank(size: Size) -> [Option<Length>; 3] {
    match size {
        Size::Named(_) => [None, None, None],
        Size::Round { diameter, length } => [Some(diameter), Some(diameter), Some(length)],
        Size::Flat {
            width,
            thickness,
            length,
        } => [Some(thickness), Some(width), Some(length)],
        Size::Long { length } => [None, None, Some(length)],
    }
}

/// An accessory's lengths in the order its words give them: a round
/// piece's diameter and length, a flat one's thickness, width and length,
/// a screw's length, and a trade name none.
fn lengths(size: Size) -> Vec<Length> {
    match size {
        Size::Named(_) => Vec::new(),
        Size::Round { diameter, length } => vec![diameter, length],
        Size::Flat {
            width,
            thickness,
            length,
        } => vec![thickness, width, length],
        Size::Long { length } => vec![length],
    }
}

/// The cut list's rows for what to make besides the parts, after the
/// parts: no species, `Also make` for the stock, the count, what it is
/// for the names as [`words::listed`] names it (`Pegs, to trim` for a
/// blank cut long), the layers of the parts it sits in (a list of chosen
/// layers takes it by those parts), and its thickness, width and length to
/// cut as [`blank`] gives them. The notes say its size in words, that it is made
/// from offcuts, and the parts it sits in.
fn also_make_rows(document: &Document, counted: &[Accessories]) -> Vec<Vec<String>> {
    let units = document.units();
    counted
        .iter()
        .map(|each| {
            let mut exact = true;
            let mut main = Vec::new();
            let mut extra = Vec::new();
            for size in blank(each.size) {
                match size {
                    Some(size) => {
                        let (text, is_exact) = main_cell(units, size);
                        exact &= is_exact;
                        main.push(text);
                        extra.push(number(units, size).0);
                    }
                    None => {
                        main.push(String::new());
                        extra.push(String::new());
                    }
                }
            }
            // Nothing is cut between shoulders.
            main.push(String::new());
            extra.push(String::new());
            let mut notes = vec![
                words::accessory_size(units, each.size),
                "made from offcuts".to_owned(),
                format!("sits in {}", words::sits_in(document, each)),
            ];
            if !exact && units != Units::FractionalInches {
                notes.push(words::rounded(units).to_owned());
            }
            let mut row = vec![
                String::new(),
                words::ALSO_MAKE.to_owned(),
                each.count.to_string(),
                words::listed(each),
                words::accessory_layers(document, each),
            ];
            row.extend(main);
            row.push(words::join_notes(&notes));
            if units == Units::FractionalInches {
                row.extend(extra);
            }
            row
        })
        .collect()
}

/// The shopping list's rows for the hardware, after the wood: no species,
/// `Hardware` for the stock, the count, and what it is for the unit, as
/// [`words::listed`] names it beside its count. The size is its words in
/// fractional inches (`3/8" diameter, 2"
/// long`, `#20`), and its lengths as bare numbers joined by ` x `, in the
/// order the words give them, in the other settings and in the last
/// column. In those settings the notes say the size in words, since bare
/// numbers do not say which size is which; the notes always name the
/// parts it sits in.
fn hardware_rows(document: &Document, counted: &[Accessories]) -> Vec<Vec<String>> {
    let units = document.units();
    counted
        .iter()
        .map(|each| {
            let all = lengths(each.size);
            let bare = |units: Units| -> Vec<(String, bool)> {
                all.iter().map(|size| number(units, *size)).collect()
            };
            let joined = |numbers: &[(String, bool)]| {
                numbers
                    .iter()
                    .map(|(text, _)| text.as_str())
                    .collect::<Vec<_>>()
                    .join(" x ")
            };
            let numbers = bare(units);
            let mut notes = Vec::new();
            let size = if units == Units::FractionalInches {
                words::accessory_size(units, each.size)
            } else {
                notes.push(words::accessory_size(units, each.size));
                joined(&numbers)
            };
            notes.push(format!("sits in {}", words::sits_in(document, each)));
            if units != Units::FractionalInches && numbers.iter().any(|(_, exact)| !exact) {
                notes.push(words::rounded(units).to_owned());
            }
            let mut row = vec![
                String::new(),
                words::HARDWARE.to_owned(),
                each.count.to_string(),
                words::listed(each),
                size,
                words::join_notes(&notes),
            ];
            if units == Units::FractionalInches {
                row.push(joined(&bare(Units::DecimalInches)));
            }
            row
        })
        .collect()
}
