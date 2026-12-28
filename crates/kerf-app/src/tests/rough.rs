// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The plan's rough spots in the window: the joint's parts folded away, the
//! woods the project uses first, a sheet's Stock line whole, a part of the
//! wood searched for, and a tight board drawn so.

use eframe::egui;
use egui_kittest::kittest::Queryable as _;
use kerf_core::{Category, Length, PartId, Saw, SpeciesId, Stock};

use super::Bench;
use super::shop::reference_bench;
use crate::offers::Offer;
use crate::panels::{library, lists, menu, properties};
use crate::shop::Page;

/// Keeps a picture of the window, named for this file.
fn keep(bench: &mut Bench, name: &str) {
    bench.harness.run();
    let window = bench.window();
    if let Some(path) = super::keep(&format!("rough-{name}"), &window) {
        println!("kerf-app picture: {}", path.display());
    }
}

/// C1. With a joint current, its two parts' own sections fold away under
/// the joint's, closed, and one click opens them.
#[test]
fn with_a_joint_current_the_parts_fold_away_under_it() {
    let mut bench = reference_bench("rough-joint-current");
    let joint = bench.session().document().joints()[0].id;
    bench
        .harness
        .state_mut()
        .session_mut()
        .select_joint(joint)
        .expect("the joint is picked");
    bench.harness.run();
    assert!(bench.says(properties::JOINTS_PARTS));
    // The Turn section's rows are the parts': not drawn while folded.
    assert!(bench.harness.query_by_label("Quarter turn").is_none());
    keep(&mut bench, "1a-properties-with-a-joint-current");
    // The fold is below the joint's values: scrolled to, as a hand would.
    bench
        .harness
        .get_by_label(properties::JOINTS_PARTS)
        .scroll_to_me();
    bench.harness.run();
    keep(&mut bench, "1b-the-parts-folded-under-the-joint");
    bench.click(properties::JOINTS_PARTS);
    assert!(bench.harness.query_by_label("Quarter turn").is_some());
}

/// C3. The Project menu lists the woods the project uses (its parts' and
/// the wood new parts get) before every other, though the library lists
/// some of the others first.
#[test]
fn the_project_menu_lists_the_woods_in_use_first() {
    let mut bench = Bench::with_parts("rough-woods", &["2x4", "1x6"]);
    // One part of the last wood the library lists.
    {
        let session = bench.harness.state_mut().session_mut();
        let last = session.all_woods().last().expect("a wood").id.clone();
        let first = session.document().parts()[0].id;
        session.select_only(first);
        session.set_species(&last).expect("the wood");
        session.clear_selection();
    }
    bench.harness.run();
    let (all, used): (Vec<SpeciesId>, Vec<SpeciesId>) = {
        let session = bench.session();
        let document = session.document();
        let all: Vec<SpeciesId> = session
            .all_woods()
            .iter()
            .map(|wood| wood.id.clone())
            .collect();
        let used = all
            .iter()
            .filter(|wood| {
                *wood == document.default_species()
                    || document.parts().iter().any(|part| part.species == **wood)
            })
            .cloned()
            .collect();
        (all, used)
    };
    // The test means something only if the library puts a wood not in use
    // before one in use.
    let first_used = all
        .iter()
        .position(|wood| used.contains(wood))
        .expect("a wood in use");
    let last_used = all
        .iter()
        .rposition(|wood| used.contains(wood))
        .expect("a wood in use");
    assert!(
        (first_used..last_used).any(|at| !used.contains(&all[at])),
        "the library lists a wood not in use among those in use"
    );

    bench.click("Project");
    let now = bench.app().now();
    let top = |bench: &Bench, wood: &SpeciesId| {
        let words = Offer::DefaultWood(wood.clone()).entry(&now).words;
        bench
            .harness
            .get_by_label(&menu::default_wood_entry(&words))
            .rect()
            .top()
    };
    let lowest_used = used
        .iter()
        .map(|wood| top(&bench, wood))
        .fold(f32::MIN, f32::max);
    for wood in all.iter().filter(|wood| !used.contains(wood)) {
        assert!(
            top(&bench, wood) > lowest_used,
            "{wood} is below the woods in use"
        );
    }
    assert!(bench.says(menu::WOODS_IN_USE));
    assert!(bench.says(menu::OTHER_WOODS));
    keep(&mut bench, "2-the-woods-in-use-first");
}

/// C4. A sheet's Stock line in the Properties panel is shown whole, on
/// more than one line, where it was cut short on one.
#[test]
fn a_sheets_stock_line_is_shown_whole() {
    let mut bench = Bench::new("rough-sheet-stock");
    let sheet: Stock = bench
        .session()
        .catalog()
        .all_stock()
        .iter()
        .find(|stock| stock.category == Category::Sheet)
        .expect("the library has a sheet")
        .clone();
    bench.add(sheet.id.as_str());
    let units = bench.session().document().units();
    let line = format!("{}, {}", sheet.name, library::section(&sheet, units));
    let shown = bench.harness.get_by_label(&line).rect();
    // One line: the row's own name stands on one.
    let row = bench
        .harness
        .get_by_role_and_label(egui::Role::Label, "Stock")
        .rect()
        .height();
    assert!(
        shown.height() > row + 4.0,
        "the line {line:?} runs onto a second line: {} against a row of {row}",
        shown.height()
    );
    keep(&mut bench, "3-a-sheets-stock-line-whole");
}

/// C5. A part added from a search for a wood that its stock is sold in is
/// of that wood, by the Add button and by a drag into the view. A search
/// that names no wood leaves the stock's usual wood.
#[test]
fn a_part_added_from_a_search_for_a_wood_is_of_that_wood() {
    let mut bench = Bench::new("rough-searched-wood");
    let (stock, walnut, usual) = {
        let session = bench.session();
        let walnut = session
            .all_woods()
            .into_iter()
            .find(|wood| wood.name == "Walnut")
            .expect("the library has walnut")
            .id
            .clone();
        let stock = session
            .catalog()
            .all_stock()
            .iter()
            .find(|stock| {
                stock.species.contains(&walnut) && session.document().species_for(stock) != walnut
            })
            .expect("a stock sold in walnut, of another wood by default")
            .clone();
        let usual = session.document().species_for(&stock);
        (stock, walnut, usual)
    };
    let wood_of = |bench: &Bench, part: PartId| {
        bench
            .session()
            .document()
            .part(part)
            .expect("the part")
            .species
            .clone()
    };

    bench.type_into(library::SEARCH_FIELD, "walnut");
    bench.click(&library::add_button_name(&stock));
    let added = *bench.parts().last().expect("a part");
    assert_eq!(wood_of(&bench, added), walnut, "added by its button");

    let to = bench.empty_place();
    bench.carry_from_library(stock.id.as_str(), to);
    bench.let_go(to);
    let carried = *bench.parts().last().expect("a part");
    assert_ne!(carried, added, "a second part is put down");
    assert_eq!(wood_of(&bench, carried), walnut, "carried into the view");

    // Into the field, and what is there replaced.
    bench.type_into(library::SEARCH_FIELD, "");
    bench.type_into(library::SEARCH_FIELD, "hardwood");
    bench.click(&library::add_button_name(&stock));
    let plain = *bench.parts().last().expect("a part");
    assert_eq!(wood_of(&bench, plain), usual, "no wood was searched for");
}

/// C6. A board whose cuts take more than it has to spare, where the blade
/// is not allowed for, is outlined in dashes and named so; a board with
/// room is not.
///
/// By hand: a board of the first length the 2x4 is sold in, `L`, holds
/// two parts `L / 2` long with nothing left over. With the blade not
/// allowed for, the one cut between them takes 1/8 in that the board does
/// not have, so it is tight. With the blade allowed for, nothing is.
#[test]
fn a_tight_board_is_outlined_and_not_only_coloured() {
    let mut bench = Bench::with_parts("rough-tight-board", &["2x4", "2x4"]);
    let length = {
        let session = bench.session();
        let stock = session
            .document()
            .stock(&kerf_core::StockId::new("2x4"))
            .expect("the 2x4");
        *stock.lengths.first().expect("the 2x4 is sold in lengths")
    };
    let half = Length::from_nm(length.nm() / 2);
    let set_saw = |bench: &mut Bench, allow_kerf: bool| {
        let session = bench.harness.state_mut().session_mut();
        session
            .set_saw(Saw {
                kerf: Saw::USUAL_KERF,
                allow_kerf,
            })
            .expect("the saw");
        bench.harness.run();
    };
    {
        let session = bench.harness.state_mut().session_mut();
        let parts: Vec<PartId> = session
            .document()
            .parts()
            .iter()
            .map(|part| part.id)
            .collect();
        for part in parts {
            session.set_length(part, half).expect("the length");
        }
    }
    set_saw(&mut bench, true);
    bench.show_page(Page::Layout);
    assert!(
        bench.harness.query_by_label(lists::TIGHT_BOARD).is_none(),
        "with the blade allowed for, no board is tight"
    );
    set_saw(&mut bench, false);
    assert!(bench.harness.query_by_label(lists::TIGHT_BOARD).is_some());
    assert!(bench.reads_in("tight:"));
    keep(&mut bench, "4-the-cutting-layout-with-a-tight-board");
}
