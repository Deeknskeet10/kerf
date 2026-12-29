// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A kind's parameter label, its help and its choices' labels may hold
//! `{first}` and `{second}` for the names of the joint's two parts, which
//! `kerf_joints::naming` fills in. None of `kerf-io`'s lists prints such a
//! text: the cut list, the shopping list, the cutting layout and its plan's
//! notes, and both CSVs say what a joint brings and what does not fit,
//! never a parameter by its label (searched on 2026-12-28: no use of
//! `Param::label`, `Param::help` or `Choice` in `crates/kerf-io/src`).
//!
//! So what this holds is that it stays so: over every case and every
//! refusal of every kind in the registry, the lists hold neither word.
//! A list that came to print a label raw would fail here, and should fill
//! it in through `kerf_joints::naming`. The PDF's pages are drawn from the
//! same tables (`kerf_io::shop::table`), so it is covered by them.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::Document;
use kerf_io::shop::{Scope, csv, cut_list, plan, shopping_list, table};
use kerf_joints::{FIRST_PART, Registry, SECOND_PART, derive};

/// Every text the lists make of `document`.
fn every_list(document: &Document, registry: &Registry) -> Vec<String> {
    let derived = derive(document, registry);
    let list = cut_list(document, &derived, &Scope::Project);
    let made = plan(document, &derived, &Scope::Project);
    let shopping = shopping_list(document, &made);
    vec![
        table::plain_text(&table::cut_list(document, &list)),
        table::plain_text(&table::shopping_list(document, &made, &shopping)),
        table::layout_text(&table::layout(document, &made, &shopping)),
        csv::cut_list_csv(document, &list),
        csv::shopping_list_csv(document, &shopping),
    ]
}

#[test]
fn no_list_prints_a_word_that_stands_for_a_part() {
    let registry = Registry::builtin();
    let mut looked = 0;
    for kind in registry.kinds() {
        let documents = kind
            .cases()
            .into_iter()
            .map(|case| (case.name, case.document))
            .chain(
                kind.refusals()
                    .into_iter()
                    .map(|refusal| (refusal.case.name, refusal.case.document)),
            );
        for (name, document) in documents {
            for text in every_list(&document, &registry) {
                looked += 1;
                assert!(
                    !text.contains(FIRST_PART) && !text.contains(SECOND_PART),
                    "{}, \"{name}\": {text}",
                    kind.key()
                );
            }
        }
    }
    // Two kinds name their parts in a choice (bridle, tongue and groove),
    // so the walk must at least have reached them.
    assert!(looked >= 2 * 5, "looked at {looked} lists");
}
