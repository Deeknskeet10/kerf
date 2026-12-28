// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The order the lists come in (ADR 0015, "The cut list", Order): by the
//! species' name, then by the stock's name with its numbers compared by
//! value, so that a 2x4 comes before a 2x10 and 4/4 before 10/4.

use std::cmp::Ordering;

use kerf_core::{Document, SpeciesId, StockId};

/// Two names compared the way a person reads a list: runs of digits by
/// their value, everything else without regard to case. Where that finds
/// them equal, as `2X4` and `2x4` or `02` and `2`, the names as written
/// decide, so that the order is the same on every run.
pub(super) fn by_name(one: &str, other: &str) -> Ordering {
    let (mut left, mut right) = (runs(one), runs(other));
    loop {
        match (left.next(), right.next()) {
            (None, None) => return one.cmp(other),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(a), Some(b)) => {
                let found = match (a, b) {
                    (Run::Digits(a), Run::Digits(b)) => by_value(a, b),
                    // A number comes before words, as `2` before `x` in
                    // the character table.
                    (Run::Digits(_), Run::Text(_)) => Ordering::Less,
                    (Run::Text(_), Run::Digits(_)) => Ordering::Greater,
                    (Run::Text(a), Run::Text(b)) => a.to_lowercase().cmp(&b.to_lowercase()),
                };
                if found != Ordering::Equal {
                    return found;
                }
            }
        }
    }
}

/// Two runs of ASCII digits by the number they write, however long: the
/// leading zeros dropped, the one with more digits left is larger.
fn by_value(one: &str, other: &str) -> Ordering {
    let (one, other) = (one.trim_start_matches('0'), other.trim_start_matches('0'));
    one.len().cmp(&other.len()).then_with(|| one.cmp(other))
}

#[derive(Debug, Clone, Copy)]
enum Run<'a> {
    Digits(&'a str),
    Text(&'a str),
}

/// A name cut into runs of ASCII digits and runs of anything else.
fn runs(name: &str) -> impl Iterator<Item = Run<'_>> {
    let mut rest = name;
    std::iter::from_fn(move || {
        let first = rest.chars().next()?;
        let digits = first.is_ascii_digit();
        let end = rest
            .char_indices()
            .find(|(_, letter)| letter.is_ascii_digit() != digits)
            .map_or(rest.len(), |(at, _)| at);
        let (run, after) = rest.split_at(end);
        rest = after;
        Some(if digits {
            Run::Digits(run)
        } else {
            Run::Text(run)
        })
    })
}

/// The name a species is shown by, or its key where the project has no
/// copy of it, which a sound document never lacks.
pub(super) fn species_name<'a>(document: &'a Document, species: &'a SpeciesId) -> &'a str {
    document
        .species(species)
        .map_or(species.as_str(), |found| found.name.as_str())
}

/// The name a stock is shown by, or its key.
pub(super) fn stock_name<'a>(document: &'a Document, stock: &'a StockId) -> &'a str {
    document
        .stock(stock)
        .map_or(stock.as_str(), |found| found.name.as_str())
}

/// Species and stock in the lists' order: the species' name without
/// regard to case and then its key, then the stock's name as [`by_name`]
/// reads it and then its key. The keys keep two species or two stocks
/// that share a name apart, and each one's lines together.
pub(super) fn by_wood(
    document: &Document,
    one: (&SpeciesId, &StockId),
    other: (&SpeciesId, &StockId),
) -> Ordering {
    let species = |id| species_name(document, id).to_lowercase();
    species(one.0)
        .cmp(&species(other.0))
        .then_with(|| one.0.cmp(other.0))
        .then_with(|| by_name(stock_name(document, one.1), stock_name(document, other.1)))
        .then_with(|| one.1.cmp(other.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_a_name_are_compared_by_value() {
        assert_eq!(by_name("2x4", "2x10"), Ordering::Less);
        assert_eq!(by_name("2x10", "2x4"), Ordering::Greater);
        assert_eq!(by_name("4/4 hardwood", "10/4 hardwood"), Ordering::Less);
        assert_eq!(by_name("2x4", "4x4"), Ordering::Less);
        assert_eq!(by_name("1x12", "2x2"), Ordering::Less);
        assert_eq!(by_name("3/4 plywood", "3/4 Plywood"), Ordering::Greater);
        assert_eq!(by_name("a", "B"), Ordering::Less);
        assert_eq!(by_name("2x4", "2x4"), Ordering::Equal);
        assert_eq!(by_name("2", "02"), Ordering::Greater);
        assert_eq!(by_name("", "2"), Ordering::Less);
        assert_eq!(
            by_name("99999999999999999999999x1", "100000000000000000000000x1"),
            Ordering::Less
        );
        let mut names = vec!["2x10", "4x4", "2x4", "1x6", "2x6", "10/4", "4/4", "8/4"];
        names.sort_by(|a, b| by_name(a, b));
        assert_eq!(
            names,
            ["1x6", "2x4", "2x6", "2x10", "4/4", "4x4", "8/4", "10/4"]
        );
    }
}
