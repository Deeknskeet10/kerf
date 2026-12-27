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
use eframe::egui::accesskit::Toggled;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use kerf_core::{Species, SpeciesId, Stock};

use super::Bench;
use super::sheet::picture;
use super::turning::{CTRL, part, stock, with_one_selected};
use crate::panels::{layers, library, menu, properties};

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

/// Whether a wood is the one marked in the Project menu, which must be
/// open.
fn is_marked(bench: &Bench, wood: &Species) -> bool {
    bench
        .harness
        .get_by_label(&menu::default_wood_entry(&wood.name))
        .accesskit_node()
        .toggled()
        == Some(Toggled::True)
}

/// The wood a new part gets is chosen in the Project menu, where the one
/// in use is marked. The choice is one step, a new part of a stock that is
/// sold in the wood gets it, and the parts that were there keep theirs.
///
/// By hand, from the catalogue's lists: the wood chosen is the second a
/// 2x4 lists, which is not the wood the project starts with.
#[test]
fn the_wood_for_new_parts_is_chosen_in_the_project_menu() {
    let mut bench = Bench::with_parts("woods-default", &["2x4"]);
    let old = bench.parts()[0];
    let stud = stock(&bench, "2x4");
    let began = bench.session().document().default_species().clone();
    let began = wood(&bench, began.as_str());
    let chosen = wood(&bench, stud.species[1].as_str());
    assert_ne!(chosen.id, began.id);
    assert_eq!(part(&bench, old).species, began.id);
    let before = bench.session().document().clone();

    bench.click(menu::PROJECT);
    assert!(bench.says(menu::DEFAULT_WOOD));
    assert!(bench.says(menu::DEFAULT_WOOD_RULE));
    assert!(is_marked(&bench, &began), "the wood in use is marked");
    assert!(bench.says(&format!("Now: {}", began.name)), "and named");
    assert!(!is_marked(&bench, &chosen));
    picture(&mut bench, "7-the-wood-for-new-parts-in-the-project-menu");

    bench
        .harness
        .get_by_label(&menu::default_wood_entry(&chosen.name))
        .click();
    bench.harness.remove_cursor();
    bench.harness.run();
    assert_eq!(bench.session().document().default_species(), &chosen.id);
    assert_eq!(
        bench.status(),
        format!(
            "New parts are {}, where their stock is sold in it.",
            chosen.name
        )
    );
    assert_eq!(
        bench.session().undo_label(),
        Some("Set the wood for new parts")
    );
    assert!(!bench.says(menu::DEFAULT_WOOD), "the menu shut");
    assert_eq!(
        part(&bench, old).species,
        began.id,
        "a part that was there keeps its wood"
    );

    bench.add("2x4");
    let new = *bench.parts().last().expect("the new part");
    assert_eq!(part(&bench, new).species, chosen.id);

    bench.click(menu::PROJECT);
    assert!(is_marked(&bench, &chosen), "the mark moved");
    assert!(bench.says(&format!("Now: {}", chosen.name)));
    assert!(!is_marked(&bench, &began));
    picture(&mut bench, "7b-the-project-menu-after-the-choice");
    bench.close_menu();

    // The new part, and then the choice: one step each.
    bench.press_with(CTRL, egui::Key::Z);
    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(*bench.session().document(), before);
    assert_eq!(bench.status(), "Undid: Set the wood for new parts.");
}

/// A layer's block has a button that selects its parts and no others. The
/// wood chosen then is the wood of every part of the layer, in one step.
///
/// By hand: the sample workbench holds 15 parts. Its base is 4 legs, 2
/// long and 2 short aprons, 2 long and 2 short stretchers and 2 cross
/// rails: 4 + 2 + 2 + 2 + 2 + 2 = 14 parts in the layer Base. The top is
/// the one part in the layer Top.
#[test]
fn a_layers_parts_are_selected_from_its_block_and_given_a_wood_together() {
    let mut bench = Bench::with_workbench("woods-layer");
    let before = bench.session().document().clone();
    let all = before.layers().to_vec();
    let [base, top] = &all[..] else {
        panic!("the workbench has two layers");
    };
    assert_eq!((base.name.as_str(), top.name.as_str()), ("Base", "Top"));
    let in_base: Vec<u64> = before.parts_in(base.id).map(|part| part.id.get()).collect();
    assert_eq!(in_base.len(), 14);

    bench.click_in_list(&layers::button(base, layers::SELECT_PARTS));
    assert_eq!(bench.selected(), in_base);
    assert_eq!(bench.status(), "The 14 parts of Base are selected.");
    assert!(bench.says(&properties::count_heading(14)));

    // A wood every one of them is sold in, which none of them has yet.
    let had: Vec<SpeciesId> = before
        .parts_in(base.id)
        .map(|part| part.species.clone())
        .collect();
    let chosen = (*bench
        .session()
        .woods_for_selection()
        .iter()
        .find(|wood| !had.contains(&wood.id))
        .expect("the base's two stocks share another wood"))
    .clone();
    bench.harness.get_by_label(properties::WOOD).click();
    bench.harness.run();
    bench.click_in_list(&chosen.name);
    for held in bench.session().document().parts() {
        if held.layer == base.id {
            assert_eq!(held.species, chosen.id, "{}", held.name);
        } else {
            assert_eq!(
                Some(held),
                before.part(held.id),
                "the top is left as it was"
            );
        }
    }
    picture(&mut bench, "8-a-layers-parts-selected-and-given-a-wood");
    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(
        *bench.session().document(),
        before,
        "one step for the layer"
    );

    bench.click_in_list(&layers::button(top, layers::SELECT_PARTS));
    assert_eq!(bench.selected().len(), 1);
    assert_eq!(bench.status(), "The 1 part of Top is selected.");

    // The parts of a hidden layer cannot be picked: the button is not
    // offered, and the selection is left alone.
    bench.click_in_list(&layers::way_choice(base, "Hidden"));
    let button = layers::button(base, layers::SELECT_PARTS);
    assert!(
        bench
            .harness
            .get_by_label(&button)
            .accesskit_node()
            .is_disabled(),
        "nothing of a hidden layer can be picked"
    );
    assert_eq!(bench.selected().len(), 1);
}
