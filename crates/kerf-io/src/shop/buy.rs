// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The shopping list, read off a plan (ADR 0015, "How each kind of stock
//! is bought").

use kerf_core::{Document, Length, Saw, SpeciesId};

use super::order::by_wood;
use super::{Buy, BuyTotals, Plan, ShoppingLine, ShoppingList};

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
            tight: boards
                .boards
                .iter()
                .filter(|board| board.short_by(plan.saw).is_some())
                .count(),
        });
    }
    for unlisted in &plan.unlisted {
        lines.push(ShoppingLine {
            species: unlisted.species.clone(),
            stock: unlisted.stock.clone(),
            buy: Buy::InAll {
                total: unlisted.total,
                longest: unlisted.longest,
                pieces: unlisted.pieces.len(),
                with_cuts: with_cuts(unlisted.total, unlisted.pieces.len(), plan.saw),
            },
            left_out: Vec::new(),
            unsure: Vec::new(),
            tight: 0,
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
            tight: sheets
                .sheets
                .iter()
                .filter(|sheet| sheets.marks(sheet, plan.saw).any())
                .count(),
        });
    }
    for hardwood in &plan.hardwood {
        lines.push(ShoppingLine {
            species: hardwood.species.clone(),
            stock: hardwood.stock.clone(),
            buy: Buy::Hardwood {
                volume: hardwood.volume,
                rough_thickness: hardwood.rough_thickness,
                longest: hardwood.longest,
                widest: hardwood.widest,
            },
            left_out: Vec::new(),
            unsure: Vec::new(),
            tight: 0,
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
    ShoppingList {
        lines,
        hardware: plan.hardware.clone(),
        misfits: plan.misfits.clone(),
    }
}

/// `total` with the saw's allowance for each cut between `pieces` pieces,
/// stopping at the most a length holds.
fn with_cuts(total: Length, pieces: usize, saw: Saw) -> Length {
    let cuts = i128::try_from(pieces.saturating_sub(1)).unwrap_or(i128::MAX);
    let sum = i128::from(total.nm())
        .saturating_add(cuts.saturating_mul(i128::from(saw.allowance().nm().max(0))));
    Length::from_nm(i64::try_from(sum).unwrap_or(i64::MAX))
}

/// `one` and `other` added, stopping at the most a length holds.
fn plus(one: Length, other: Length) -> Length {
    one.checked_add(other)
        .unwrap_or_else(|| Length::from_nm(i64::MAX))
}

impl ShoppingList {
    /// What each species comes to, for each way it is bought, in the
    /// list's order of species.
    #[must_use]
    pub fn species_totals(&self) -> Vec<(SpeciesId, BuyTotals)> {
        let mut totals: Vec<(SpeciesId, BuyTotals)> = Vec::new();
        for line in &self.lines {
            let at = match totals.iter().position(|(each, _)| *each == line.species) {
                Some(at) => at,
                None => {
                    totals.push((line.species.clone(), BuyTotals::default()));
                    totals.len() - 1
                }
            };
            let total = &mut totals[at].1;
            match &line.buy {
                Buy::Boards(counts) => {
                    total.boards += counts.iter().map(|(_, count)| count).sum::<usize>();
                }
                Buy::InAll { total: length, .. } => {
                    match total
                        .in_all
                        .iter_mut()
                        .find(|(stock, _)| *stock == line.stock)
                    {
                        Some((_, sum)) => *sum = plus(*sum, *length),
                        None => total.in_all.push((line.stock.clone(), *length)),
                    }
                }
                Buy::Sheets { count, .. } => total.sheets += count,
                Buy::Hardwood { volume, .. } => {
                    total.volume = Some(total.volume.unwrap_or_default().plus(*volume));
                }
            }
        }
        totals
    }
}
