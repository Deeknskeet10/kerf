// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The shopping list, read off a plan (ADR 0015, "How each kind of stock
//! is bought").

use kerf_core::{Document, Length};

use super::order::by_wood;
use super::{Buy, Plan, ShoppingLine, ShoppingList};

/// So many boards of each length, shortest length first.
fn counted(lengths: impl Iterator<Item = Length>) -> Vec<(Length, usize)> {
    let mut counts: Vec<(Length, usize)> = Vec::new();
    for length in lengths {
        match counts.iter_mut().find(|(each, _)| *each == length) {
            Some((_, count)) => *count += 1,
            None => counts.push((length, 1)),
        }
    }
    counts.sort_by_key(|(length, _)| *length);
    counts
}

/// What to buy for `plan`: one line for each species and stock, in the cut
/// list's order of them.
#[must_use]
pub fn shopping_list(document: &Document, plan: &Plan) -> ShoppingList {
    let mut lines: Vec<ShoppingLine> = Vec::new();
    for boards in &plan.boards {
        lines.push(ShoppingLine {
            species: boards.species.clone(),
            stock: boards.stock.clone(),
            buy: Buy::Boards(counted(boards.boards.iter().map(|board| board.length))),
            left_out: boards.too_long.iter().map(|piece| piece.part).collect(),
            unsure: Vec::new(),
        });
    }
    for unlisted in &plan.unlisted {
        lines.push(ShoppingLine {
            species: unlisted.species.clone(),
            stock: unlisted.stock.clone(),
            buy: Buy::InAll {
                total: unlisted.total,
                longest: unlisted.longest,
            },
            left_out: Vec::new(),
            unsure: Vec::new(),
        });
    }
    for sheets in &plan.sheets {
        lines.push(ShoppingLine {
            species: sheets.species.clone(),
            stock: sheets.stock.clone(),
            buy: Buy::Sheets {
                count: sheets.sheets.len(),
                width: sheets.width,
                length: sheets.length,
            },
            left_out: sheets.too_big.clone(),
            unsure: Vec::new(),
        });
    }
    for hardwood in &plan.hardwood {
        lines.push(ShoppingLine {
            species: hardwood.species.clone(),
            stock: hardwood.stock.clone(),
            buy: Buy::Hardwood {
                volume: hardwood.volume,
                rough_thickness: hardwood.rough_thickness,
            },
            left_out: Vec::new(),
            unsure: Vec::new(),
        });
    }
    // The parts not sure of their size, each on the line of its own wood,
    // in the document's order as the plan holds them. A part the document
    // lacks, which a plan made from it never names, is on no line.
    for id in &plan.unsure {
        let Some(part) = document.part(*id) else {
            continue;
        };
        if let Some(line) = lines
            .iter_mut()
            .find(|line| line.species == part.species && line.stock == part.stock)
        {
            line.unsure.push(*id);
        }
    }
    // Each species and stock is in one entry of a plan, so the order is
    // total.
    lines.sort_by(|one, other| {
        by_wood(
            document,
            (&one.species, &one.stock),
            (&other.species, &other.stock),
        )
    });
    ShoppingList { lines }
}
