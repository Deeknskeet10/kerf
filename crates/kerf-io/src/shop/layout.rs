// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The cutting layout (ADR 0015, "The saw's kerf", "Choosing boards" and
//! "Counting sheets by strips").
//!
//! Sums of lengths are worked in `i128`: a list may hold any number of
//! parts, and a sum of them in `i64` could overflow where a single length
//! cannot.

use std::cmp::Reverse;

use kerf_core::{Category, Document, Length, PartId};
use kerf_joints::Derived;

use super::list::{Cut, cuts};
use super::order::by_wood;
use super::{
    Board, Boards, Hardwood, Piece, Plan, Scope, Sheet, Sheets, Source, Strip, Unlisted, Volume,
    accessories, misfits,
};

/// What pieces laid end to end take, with one `allowance` between each
/// two neighbours: the board rule's sum.
fn taken(pieces: &[Piece], allowance: Length) -> i128 {
    let lengths: i128 = pieces
        .iter()
        .map(|piece| i128::from(piece.length.nm()))
        .sum();
    let cuts = i128::try_from(pieces.len().saturating_sub(1)).unwrap_or(i128::MAX);
    lengths.saturating_add(cuts.saturating_mul(i128::from(allowance.nm())))
}

/// Whether something that already takes `used` of `room`, `count` things
/// so far, still has space for one more `size` across one more cut.
fn holds(room: Length, used: i128, count: usize, size: Length, allowance: Length) -> bool {
    let cut = if count == 0 {
        0
    } else {
        i128::from(allowance.nm())
    };
    used + cut + i128::from(size.nm()) <= i128::from(room.nm())
}

/// What a board of `length` has left over: the board less its parts and
/// the cuts between them, less one more cut to free the last part, and
/// never less than nothing.
fn left_over(length: Length, pieces: &[Piece], allowance: Length) -> Length {
    let left = i128::from(length.nm()) - taken(pieces, allowance) - i128::from(allowance.nm());
    // What is left is at most the board's own length, so it fits an `i64`.
    Length::from_nm(i64::try_from(left.max(0)).unwrap_or(0))
}

/// The pieces longest first, the lower part number first among equals.
fn longest_first(pieces: &mut [Piece]) {
    pieces.sort_by_key(|piece| (Reverse(piece.length), piece.part));
}

/// One try of the board rule from `start`: every piece on the first board
/// that still holds it, in the order the boards were started. A piece no
/// board holds starts a board of `start`, or, where it is longer than
/// `start`, of the shortest listed length that holds it. Each board is then
/// cut down to the shortest listed length that still holds what is on it.
/// `lengths` are positive and shortest first; `pieces` are in order and
/// none is longer than the longest of `lengths`.
fn first_fit(pieces: &[Piece], lengths: &[Length], start: Length, allowance: Length) -> Vec<Board> {
    // Each board: the length it was started at, what it holds and what
    // that takes.
    let mut boards: Vec<(Length, Vec<Piece>, i128)> = Vec::new();
    for piece in pieces {
        let found = boards
            .iter_mut()
            .find(|(length, on, used)| holds(*length, *used, on.len(), piece.length, allowance));
        match found {
            Some((_, on, used)) => {
                *used += i128::from(allowance.nm()) + i128::from(piece.length.nm());
                on.push(*piece);
            }
            None => {
                let length = if piece.length <= start {
                    start
                } else {
                    // Step 1 kept out every piece longer than the longest
                    // length, so one holds it; were none to, the piece's
                    // own length stands in and the cut-down below finds
                    // the board a listed length.
                    lengths
                        .iter()
                        .copied()
                        .find(|length| *length >= piece.length)
                        .unwrap_or(piece.length)
                };
                boards.push((length, vec![*piece], i128::from(piece.length.nm())));
            }
        }
    }
    boards
        .into_iter()
        .map(|(started, on, used)| {
            let length = lengths
                .iter()
                .copied()
                .find(|length| i128::from(length.nm()) >= used)
                .unwrap_or(started);
            Board {
                length,
                left_over: left_over(length, &on, allowance),
                pieces: on,
            }
        })
        .collect()
}

/// The board rule and the choice of boards (ADR 0015, "Choosing boards")
/// for the pieces of one species and one stock, on boards of the listed
/// `lengths`, with `allowance` for each cut.
///
/// Gives the boards, in the order they were started, and the pieces longer
/// than every listed length, which are on no board. A length that is not
/// positive is no board and is passed over.
#[must_use]
pub fn lay_out(
    pieces: &[Piece],
    lengths: &[Length],
    allowance: Length,
) -> (Vec<Board>, Vec<Piece>) {
    // A kerf below nothing would let parts overlap; it counts as nothing.
    let allowance = allowance.max(Length::ZERO);
    let mut lengths: Vec<Length> = lengths
        .iter()
        .copied()
        .filter(|length| length.is_positive())
        .collect();
    lengths.sort_unstable();
    lengths.dedup();
    let mut pieces = pieces.to_vec();
    longest_first(&mut pieces);
    let longest_listed = lengths.last().copied();
    // Step 1: a part longer than the longest listed length is listed apart.
    let (too_long, rest): (Vec<Piece>, Vec<Piece>) = pieces
        .into_iter()
        .partition(|piece| longest_listed.is_none_or(|longest| piece.length > longest));
    if rest.is_empty() {
        return (Vec::new(), too_long);
    }
    // Steps 2 to 4: one try from each listed length, shortest first;
    // the least length bought, then the fewest boards, then the try from
    // the shorter length, which is the earlier one.
    let mut best: Option<(i128, usize, Vec<Board>)> = None;
    for start in lengths.iter().copied() {
        let boards = first_fit(&rest, &lengths, start, allowance);
        let bought: i128 = boards
            .iter()
            .map(|board| i128::from(board.length.nm()))
            .sum();
        let better = best
            .as_ref()
            .is_none_or(|(least, fewest, _)| (bought, boards.len()) < (*least, *fewest));
        if better {
            best = Some((bought, boards.len(), boards));
        }
    }
    (
        best.map(|(_, _, boards)| boards).unwrap_or_default(),
        too_long,
    )
}

/// The strip rule (ADR 0015, "Counting sheets by strips") for the parts of
/// one species and one sheet stock, each given as its piece along the
/// grain and its width to cut, on sheets `width` by `length`, with
/// `allowance` for each cut.
///
/// Gives the sheets, in the order they were started, and the parts wider
/// or longer than a sheet, which are on none.
#[must_use]
pub fn count_sheets(
    parts: &[(Piece, Length)],
    width: Length,
    length: Length,
    allowance: Length,
) -> (Vec<Sheet>, Vec<PartId>) {
    let allowance = allowance.max(Length::ZERO);
    let mut parts = parts.to_vec();
    // Widest first, then longest first, then the lower part number.
    parts.sort_by_key(|(piece, across)| (Reverse(*across), Reverse(piece.length), piece.part));
    // Step 1: no part is turned, and one wider or longer than the sheet is
    // listed apart.
    let (too_big, rest): (Vec<_>, Vec<_>) = parts
        .into_iter()
        .partition(|(piece, across)| *across > width || piece.length > length);
    // Step 2: rip strips. Each strip: its width, what it holds, and what
    // that takes along it.
    let mut strips: Vec<(Length, Vec<Piece>, i128)> = Vec::new();
    for (piece, across) in rest {
        let found = strips.iter_mut().find(|(strip, on, used)| {
            *strip >= across && holds(length, *used, on.len(), piece.length, allowance)
        });
        match found {
            Some((_, on, used)) => {
                *used += i128::from(allowance.nm()) + i128::from(piece.length.nm());
                on.push(piece);
            }
            None => strips.push((across, vec![piece], i128::from(piece.length.nm()))),
        }
    }
    // Step 3: fill sheets with the strips in the order they were started,
    // by the board rule across the sheet's width.
    let mut sheets: Vec<(Vec<Strip>, i128)> = Vec::new();
    for (across, pieces, _) in strips {
        let strip = Strip {
            width: across,
            pieces,
        };
        let found = sheets
            .iter_mut()
            .find(|(on, used)| holds(width, *used, on.len(), across, allowance));
        match found {
            Some((on, used)) => {
                *used += i128::from(allowance.nm()) + i128::from(across.nm());
                on.push(strip);
            }
            None => sheets.push((vec![strip], i128::from(across.nm()))),
        }
    }
    (
        sheets
            .into_iter()
            .map(|(strips, _)| Sheet { strips })
            .collect(),
        too_big.into_iter().map(|(piece, _)| piece.part).collect(),
    )
}

/// What the parts in `scope` are cut from, laid out for the document's saw.
///
/// Each species and stock is laid out on its own, so no board, strip or
/// sheet holds two species or two stocks. The entries come in the cut
/// list's order of species and stock.
#[must_use]
pub fn plan(document: &Document, derived: &Derived, scope: &Scope) -> Plan {
    let saw = document.saw();
    let allowance = saw.allowance();
    let all = cuts(document, derived, scope);
    let unsure = all
        .iter()
        .filter(|cut| cut.unsure)
        .map(|cut| cut.part.id)
        .collect();
    // The wood of each group, in the lists' order, each once.
    let mut woods: Vec<(&kerf_core::SpeciesId, &kerf_core::StockId)> = Vec::new();
    for cut in &all {
        let wood = (&cut.part.species, &cut.part.stock);
        if !woods.contains(&wood) {
            woods.push(wood);
        }
    }
    woods.sort_by(|one, other| by_wood(document, *one, *other));

    let mut plan = Plan {
        saw,
        boards: Vec::new(),
        unlisted: Vec::new(),
        sheets: Vec::new(),
        hardwood: Vec::new(),
        unsure,
        hardware: accessories(document, derived, scope, Source::Bought),
        misfits: misfits(document, derived, scope),
    };
    for (species, stock_id) in woods {
        let group: Vec<&Cut<'_>> = all
            .iter()
            .filter(|cut| cut.part.species == *species && cut.part.stock == *stock_id)
            .collect();
        let pieces: Vec<Piece> = group
            .iter()
            .map(|cut| Piece {
                part: cut.part.id,
                length: cut.to_cut.length,
            })
            .collect();
        let (species, stock_id) = (species.clone(), stock_id.clone());
        // A sound document holds every part's stock. Were one missing, its
        // parts are stock with no lengths listed, so none is lost.
        let stock = document.stock(&stock_id);
        let category = stock.map_or(Category::Other, |stock| stock.category);
        let lengths = stock.map(|stock| stock.lengths.clone()).unwrap_or_default();
        let sheet = stock.and_then(|stock| Some((stock.width.most()?, stock.longest()?)));
        match (category, sheet) {
            (Category::Hardwood, _) => {
                let rough_thickness = stock.and_then(|stock| stock.rough_thickness);
                let volume = group.iter().fold(Volume::default(), |sum, cut| {
                    let thickness = rough_thickness.unwrap_or(cut.to_cut.thickness);
                    sum.plus(Volume::of(thickness, cut.to_cut.width, cut.to_cut.length))
                });
                plan.hardwood.push(Hardwood {
                    species,
                    stock: stock_id,
                    parts: group.iter().map(|cut| cut.part.id).collect(),
                    rough_thickness,
                    volume,
                    longest: group
                        .iter()
                        .map(|cut| cut.to_cut.length)
                        .max()
                        .unwrap_or(Length::ZERO),
                    widest: group
                        .iter()
                        .map(|cut| cut.to_cut.width)
                        .max()
                        .unwrap_or(Length::ZERO),
                });
            }
            (Category::Sheet, Some((width, length))) => {
                let parts: Vec<(Piece, Length)> = group
                    .iter()
                    .zip(&pieces)
                    .map(|(cut, piece)| (*piece, cut.to_cut.width))
                    .collect();
                let (sheets, too_big) = count_sheets(&parts, width, length, allowance);
                plan.sheets.push(Sheets {
                    species,
                    stock: stock_id,
                    width,
                    length,
                    sheets,
                    too_big,
                });
            }
            _ if lengths.is_empty() || category == Category::Sheet => {
                let mut pieces = pieces;
                longest_first(&mut pieces);
                let total: i128 = pieces
                    .iter()
                    .map(|piece| i128::from(piece.length.nm()))
                    .sum();
                plan.unlisted.push(Unlisted {
                    species,
                    stock: stock_id,
                    total: Length::from_nm(i64::try_from(total).unwrap_or(i64::MAX)),
                    longest: pieces.first().map_or(Length::ZERO, |piece| piece.length),
                    pieces,
                });
            }
            _ => {
                let (boards, too_long) = lay_out(&pieces, &lengths, allowance);
                plan.boards.push(Boards {
                    species,
                    stock: stock_id,
                    boards,
                    too_long,
                });
            }
        }
    }
    plan
}
