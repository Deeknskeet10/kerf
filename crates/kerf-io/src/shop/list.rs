// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The cut list (ADR 0015, "The cut list").

use std::cmp::{Ordering, Reverse};

use kerf_core::{Document, LayerId, Length, Part, PartSize, SizeNote, SpeciesId, size_notes};
use kerf_joints::Derived;

use super::order::by_wood;
use super::{CutLine, CutList, Scope, Source, accessories, misfits};

/// A part as the lists see it: its sizes to cut and stored, its notes and
/// its flag.
#[derive(Debug, Clone)]
pub(super) struct Cut<'a> {
    pub(super) part: &'a Part,
    pub(super) to_cut: PartSize,
    pub(super) stored: PartSize,
    pub(super) notes: Vec<SizeNote>,
    pub(super) unsure: bool,
}

/// Every part in `scope`, in the document's order, at its size to cut.
pub(super) fn cuts<'a>(document: &'a Document, derived: &Derived, scope: &Scope) -> Vec<Cut<'a>> {
    document
        .parts()
        .iter()
        .filter(|part| scope.covers(part))
        .map(|part| {
            // A sound document holds the stock of every part it holds
            // (`Contents`), so the size is always there; were it not, the
            // blank stands in for it, and nothing at all for a part that
            // has neither.
            let stock = document.stock(&part.stock);
            let shaped = derived.parts.get(&part.id);
            let stored = stock.map(|stock| part.size(stock));
            let nothing = PartSize {
                width: Length::ZERO,
                thickness: Length::ZERO,
                length: part.length,
            };
            match shaped {
                Some(shaped) => Cut {
                    part,
                    to_cut: shaped.blank,
                    stored: stored.unwrap_or(shaped.blank),
                    notes: shaped.notes.clone(),
                    unsure: shaped.unsure,
                },
                // Not worked out, which should not happen: the part is
                // listed at its stored size. A part with a joint is then
                // missing whatever its joints add, so it is flagged.
                None => Cut {
                    part,
                    to_cut: stored.unwrap_or(nothing),
                    stored: stored.unwrap_or(nothing),
                    notes: stock
                        .map(|stock| size_notes(part, stock))
                        .unwrap_or_default(),
                    unsure: document.joints_of(part.id).next().is_some(),
                },
            }
        })
        .collect()
}

/// The cut list of the parts in `scope`: every part at its size to cut,
/// the parts that are the same piece of wood on one line, in the order of
/// ADR 0015.
#[must_use]
pub fn cut_list(document: &Document, derived: &Derived, scope: &Scope) -> CutList {
    let mut lines: Vec<CutLine> = Vec::new();
    for cut in cuts(document, derived, scope) {
        let part = cut.part;
        let same = lines.iter_mut().find(|line| {
            line.species == part.species
                && line.stock == part.stock
                && line.to_cut == cut.to_cut
                && line.stored == cut.stored
                && line.notes == cut.notes
                && line.unsure == cut.unsure
        });
        let line = match same {
            Some(line) => line,
            None => {
                lines.push(CutLine {
                    species: part.species.clone(),
                    stock: part.stock.clone(),
                    parts: Vec::new(),
                    names: Vec::new(),
                    layers: Vec::new(),
                    to_cut: cut.to_cut,
                    stored: cut.stored,
                    notes: cut.notes,
                    unsure: cut.unsure,
                });
                let last = lines.len() - 1;
                &mut lines[last]
            }
        };
        line.parts.push(part.id);
        match line.names.iter_mut().find(|(name, _)| *name == part.name) {
            Some((_, count)) => *count += 1,
            None => line.names.push((part.name.clone(), 1)),
        }
        if !line.layers.contains(&part.layer) {
            line.layers.push(part.layer);
        }
    }
    for line in &mut lines {
        line.layers = in_layer_order(document, &line.layers);
    }
    lines.sort_by(|one, other| by_line(document, one, other));
    CutList {
        lines,
        also_make: accessories(document, derived, scope, Source::Made),
        misfits: misfits(document, derived, scope),
    }
}

/// `layers` in the document's order of layers. A layer the document does
/// not hold, which a sound one never has, comes last.
fn in_layer_order(document: &Document, layers: &[LayerId]) -> Vec<LayerId> {
    let mut ordered: Vec<LayerId> = document
        .layers()
        .iter()
        .map(|layer| layer.id)
        .filter(|id| layers.contains(id))
        .collect();
    let strays: Vec<LayerId> = layers
        .iter()
        .copied()
        .filter(|id| !ordered.contains(id))
        .collect();
    ordered.extend(strays);
    ordered
}

/// The cut list's order: the wood, then longest, widest and thickest
/// first, then the lowest part number on the line.
fn by_line(document: &Document, one: &CutLine, other: &CutLine) -> Ordering {
    let sizes =
        |line: &CutLine| Reverse((line.to_cut.length, line.to_cut.width, line.to_cut.thickness));
    let lowest = |line: &CutLine| line.parts.iter().min().copied();
    by_wood(
        document,
        (&one.species, &one.stock),
        (&other.species, &other.stock),
    )
    .then_with(|| sizes(one).cmp(&sizes(other)))
    .then_with(|| lowest(one).cmp(&lowest(other)))
}

impl CutLine {
    /// How many parts are on the line.
    #[must_use]
    pub fn quantity(&self) -> usize {
        self.parts.len()
    }
}

impl CutList {
    /// How many parts the list holds in all.
    #[must_use]
    pub fn quantity(&self) -> usize {
        self.lines.iter().map(CutLine::quantity).sum()
    }

    /// The number of parts of each species, in the list's order of species.
    #[must_use]
    pub fn species_totals(&self) -> Vec<(SpeciesId, usize)> {
        let mut totals: Vec<(SpeciesId, usize)> = Vec::new();
        for line in &self.lines {
            match totals
                .iter_mut()
                .find(|(species, _)| *species == line.species)
            {
                Some((_, count)) => *count += line.quantity(),
                None => totals.push((line.species.clone(), line.quantity())),
            }
        }
        totals
    }
}
