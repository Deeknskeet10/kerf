// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The wood of a part: set once for the project, chosen for a selection or
//! for the parts of a layer, and looked for by name in the library.
//!
//! Which woods a stock is sold in is read from the catalogue or from the
//! project and never written here: a wood the test names is checked against
//! those lists first.

use eframe::egui;
use egui_kittest::kittest::Queryable as _;
use kerf_core::{Species, SpeciesId, Stock};

use super::Bench;
use super::sheet::picture;
use super::turning::{CTRL, part, stock, with_one_selected};
use crate::panels::{library, properties};

/// A wood the library holds, by its key.
fn wood(bench: &Bench, key: &str) -> Species {
    bench
        .session()
        .wood(&SpeciesId::new(key))
        .unwrap_or_else(|| panic!("the library has {key}"))
        .clone()
}

/// Where a widget with exactly these words is, from the top of the window.
/// The lowest one, where the same words stand in two places: a choice shows
/// the wood in use at its head and again in its list.
fn top_of(bench: &Bench, words: &str) -> f32 {
    bench
        .harness
        .query_all_by_label(words)
        .map(|node| node.rect().top())
        .reduce(f32::max)
        .unwrap_or_else(|| panic!("\u{201c}{words}\u{201d} is in the window"))
}

/// The search field's own hint offers "oak". Typed there, it lists the
/// stock that is sold in an oak, says under the field which woods it took
/// the word for, and leaves out the stock that is sold in none.
///
/// By hand, from the catalogue's lists, which the test reads: a 4/4
/// hardwood board lists red oak and a 2x4 lists no wood with oak in its
/// name. The woods named under the field are the ones with "oak" in their
/// name that some listed stock is sold in, in the library's order.
#[test]
fn a_search_for_a_wood_lists_the_stock_that_is_sold_in_it() {
    let mut bench = Bench::new("woods-search");
    let units = bench.session().document().units();
    let row = |stock: &Stock| library::row_text(stock, units);
    let (board, stud) = (stock(&bench, "hardwood-4/4"), stock(&bench, "2x4"));
    let named_oak = |bench: &Bench, stock: &Stock| {
        bench
            .session()
            .woods_sold(stock)
            .iter()
            .any(|wood| wood.name.to_lowercase().contains("oak"))
    };
    assert!(named_oak(&bench, &board) && !named_oak(&bench, &stud));
    assert!(bench.says(&row(&board)) && bench.says(&row(&stud)));
    assert!(!bench.mentions("Includes stock sold in"));

    bench.type_into(library::SEARCH_FIELD, "oak");
    assert!(bench.says(&row(&board)), "the board sold in oak is listed");
    assert!(!bench.says(&row(&stud)), "the 2x4 is not");
    assert!(!bench.mentions("No stock matches"));
    let session = bench.session();
    let oaks: Vec<&str> = session
        .all_woods()
        .into_iter()
        .filter(|wood| wood.name.to_lowercase().contains("oak"))
        .filter(|wood| {
            session.catalog().all_stock().iter().any(|stock| {
                session
                    .woods_sold(stock)
                    .iter()
                    .any(|sold| sold.id == wood.id)
            })
        })
        .map(|wood| wood.name.as_str())
        .collect();
    assert!(oaks.contains(&"Red oak") && oaks.contains(&"White oak"));
    let note = library::woods_note(&oaks).expect("some oak is sold");
    assert!(bench.says(&note), "{note}");
    picture(&mut bench, "4-a-search-for-oak");

    // The other woods a woodworker would type find something too.
    for word in ["pine", "walnut", "cedar", "Walnut 4/4"] {
        bench.type_into(library::SEARCH_FIELD, word);
        assert!(!bench.mentions("No stock matches"), "{word} finds nothing");
        assert!(bench.mentions("Includes stock sold in"), "{word}");
    }
    assert!(bench.says(&row(&board)), "walnut in 4/4 is the board");
    assert!(!bench.says(&row(&stock(&bench, "hardwood-8/4"))));

    // Every sheet is found by its own name: nothing is said about woods.
    bench.type_into(library::SEARCH_FIELD, "plywood");
    assert!(bench.says(&row(&stock(&bench, "plywood-3/4"))));
    assert!(!bench.mentions("Includes stock sold in"));

    // And a wood nobody sells still finds nothing, and says so.
    bench.type_into(library::SEARCH_FIELD, "zebrawood");
    assert!(bench.mentions("No stock matches"));
    assert!(!bench.mentions("Includes stock sold in"));

    // A stock found by its wood is added like any other.
    bench.type_into(library::SEARCH_FIELD, "walnut 4/4");
    bench.add("hardwood-4/4");
    let added = bench.parts();
    assert_eq!(added.len(), 1);
    assert_eq!(part(&bench, added[0]).stock, board.id);
}

/// The choice of a part's wood offers the woods its stock is sold in first
/// and every other wood under a heading, so a 1x4 can be red oak.
///
/// By hand, from the catalogue's lists: a 1x4 does not list red oak, so red
/// oak stands under the heading and the woods a 1x4 does list stand over
/// it. Choosing red oak is one step.
#[test]
fn a_part_is_made_of_a_wood_its_stock_is_not_sold_in_from_the_other_woods() {
    let (mut bench, id) = with_one_selected("woods-other", &["1x4"]);
    let board = stock(&bench, "1x4");
    let red_oak = wood(&bench, "red-oak");
    assert!(!board.species.contains(&red_oak.id));
    let began = part(&bench, id).species;
    let before = bench.session().document().clone();
    assert!(!bench.says(properties::OTHER_WOODS), "the choice is shut");

    bench.harness.get_by_label(properties::WOOD).click();
    bench.harness.run();
    assert!(bench.says(properties::OTHER_WOODS));
    let heading = top_of(&bench, properties::OTHER_WOODS);
    for usual in &board.species {
        let name = &bench.session().wood(usual).expect("a wood").name;
        assert!(
            top_of(&bench, name) < heading,
            "{name}, which a 1x4 is sold in, stands over the heading"
        );
    }
    assert!(
        top_of(&bench, &red_oak.name) > heading,
        "red oak stands under it"
    );
    picture(&mut bench, "5-the-wood-choice-open-with-other-woods");

    bench.click_in_list(&red_oak.name);
    assert_eq!(part(&bench, id).species, red_oak.id);
    assert_eq!(bench.status(), "Changed the wood.");
    assert_eq!(bench.session().undo_label(), Some("Change wood"));
    assert!(!bench.says(properties::OTHER_WOODS), "the choice shut");
    picture(&mut bench, "5b-a-1x4-in-red-oak");

    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(part(&bench, id).species, began);
    assert_eq!(*bench.session().document(), before, "one step");
}
