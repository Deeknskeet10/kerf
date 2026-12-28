// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The app round the view: the library, the fields, the layers, the menus,
//! the files and the copies of unsaved work.
//!
//! Each flow is driven as a hand would drive it: a widget is found by the
//! name a screen reader would say, and is clicked, typed into or given the
//! keyboard. What came of it is read from the project.
//!
//! No size of any stock is written here. A size is read from the catalogue,
//! and a length the test types is one of the test's own.

use std::path::Path;
use std::time::Duration;

use eframe::egui;
use egui_kittest::kittest::Queryable as _;
use kerf_core::{
    Axis, Length, Part, PartId, Sizing, Stock, StockId, Units, Visibility, size_notes, units,
};
use kerf_geom::{Extent, extent, overlaps};
use kerf_io::Autosave;

use super::{Bench, Setup, copies_in, session_in};
use crate::app::{CHANGED_MARK, Dialog, KerfApp, Options};
use crate::dialogs::{self, Intent};
use crate::fields::NOT_CHANGED;
use crate::files::in_app::{FOLDER_FIELD, NAME_FIELD, OPEN_HEADING, SAVE_HEADING};
use crate::panels::status::NOT_DONE;
use crate::panels::{layers, library, menu, properties};
use crate::session::UNTITLED;
use crate::test_folder::TestFolder;

const CTRL: egui::Modifiers = egui::Modifiers::COMMAND;
const CTRL_SHIFT: egui::Modifiers = egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT);

/// A stock as the catalogue holds it.
fn stock(bench: &Bench, key: &str) -> Stock {
    bench
        .session()
        .catalog()
        .stock(&StockId::new(key))
        .unwrap_or_else(|| panic!("the catalogue has {key}"))
        .clone()
}

/// What a stock's row in the library says.
fn row(bench: &Bench, key: &str) -> String {
    library::row_text(&stock(bench, key), bench.session().document().units())
}

fn part(bench: &Bench, id: PartId) -> Part {
    bench
        .session()
        .document()
        .part(id)
        .unwrap_or_else(|| panic!("{id} is in the project"))
        .clone()
}

/// The box a part takes up.
fn box_of(bench: &Bench, id: PartId) -> Extent {
    let document = bench.session().document();
    let size = document.size_of(id).expect("the part has a size");
    extent(size, &part(bench, id).placement).expect("the part stands square")
}

/// The project as its file would hold it.
fn text(bench: &Bench) -> String {
    kerf_io::to_text(bench.session().document())
}

/// A length of so many sixty-fourths of an inch.
const fn sixty_fourths(count: i64) -> Length {
    Length::from_nm(count * Length::SIXTY_FOURTH_INCH.nm())
}

/// Required test a. A row of the library is given the keyboard and Enter is
/// pressed: one part of that stock, with the catalogue's section, in the
/// layer new parts go to, resting on the ground, and selected. Enter again
/// adds another that does not overlap the first.
#[test]
fn a_stock_is_added_from_the_library_by_keyboard_and_lands_clear_of_the_last() {
    let mut bench = Bench::new("shell-add");
    let two_by_four = stock(&bench, "2x4");
    assert!(bench.parts().is_empty());

    let name = row(&bench, "2x4");
    bench.harness.get_by_label(&name).focus();
    bench.harness.run();
    bench.press(egui::Key::Enter);

    let parts = bench.parts();
    assert_eq!(parts.len(), 1, "one Enter adds one part");
    let first = parts[0];
    let added = part(&bench, first);
    assert_eq!(added.stock, two_by_four.id);
    assert_eq!(added.layer, bench.session().current_layer());
    let size = bench
        .session()
        .document()
        .size_of(first)
        .expect("the part has a size");
    assert_eq!(Some(size.width), two_by_four.width.fixed());
    assert_eq!(Some(size.thickness), two_by_four.thickness.fixed());
    let taken = box_of(&bench, first);
    assert_eq!(taken.min.z, Length::ZERO, "the part rests on the ground");
    // It lies on its wide face: its thickness is its height.
    assert_eq!(taken.max.z, size.thickness);
    assert_eq!(bench.selected(), [first.get()]);
    assert_eq!(bench.parts_on_show(), [first.get()]);
    let layer = bench
        .session()
        .document()
        .layer(added.layer)
        .expect("the part's layer")
        .name
        .clone();
    assert_eq!(bench.status(), format!("Added {} to {layer}.", added.name));

    // The keyboard is still on the row.
    bench.press(egui::Key::Enter);
    let parts = bench.parts();
    assert_eq!(parts.len(), 2);
    let second = parts[1];
    assert!(
        !overlaps(box_of(&bench, first), box_of(&bench, second)),
        "the second part stands in the first"
    );
    assert_eq!(box_of(&bench, second).min.z, Length::ZERO);
    assert_eq!(bench.selected(), [second.get()]);
    assert_eq!(bench.parts_on_show(), [first.get(), second.get()]);
}

/// The pointer's ways to add a part: the row's Add button, and a double
/// click on the row. One click on a row adds nothing and says what would.
/// The search field narrows the list.
#[test]
fn a_stock_is_added_by_its_button_or_a_double_click_and_the_search_narrows_the_list() {
    // A twentieth of a second to the frame. The harness gives each press
    // and each release a frame of its own, and at its usual quarter of a
    // second two clicks would be too far apart to be a double click.
    let mut bench = Bench::with(
        "shell-add-pointer",
        Setup {
            seconds_a_frame: 0.05,
            max_steps: 40,
            ..Setup::default()
        },
    );
    let (two_by_four, plywood) = (row(&bench, "2x4"), row(&bench, "plywood-3/4"));

    bench.click(&two_by_four);
    assert!(bench.parts().is_empty(), "one click adds nothing");
    assert!(
        bench.status().contains("double-click"),
        "the status line says how to add it: {}",
        bench.status()
    );

    bench.add("2x4");
    assert_eq!(bench.parts().len(), 1);

    // The sheet goods are past the end of the panel: the list is scrolled
    // to the row, and then it is clicked twice, 0.15 seconds apart.
    bench.harness.get_by_label(&plywood).scroll_to_me();
    bench.harness.run();
    bench.harness.get_by_label(&plywood).click();
    bench.harness.step();
    assert_eq!(bench.parts().len(), 1, "the first click adds nothing");
    bench.harness.get_by_label(&plywood).click();
    bench.harness.remove_cursor();
    bench.harness.run();
    assert_eq!(bench.parts().len(), 2, "a double click adds one part");
    let sheet = part(&bench, bench.parts()[1]);
    assert_eq!(sheet.stock, StockId::new("plywood-3/4"));

    bench.type_into(library::SEARCH_FIELD, "ply");
    assert!(bench.says(&plywood));
    assert!(!bench.says(&two_by_four), "the search leaves the 2x4 out");
    bench.type_into(library::SEARCH_FIELD, "no such stock");
    assert!(bench.mentions("No stock matches"));
    assert_eq!(bench.parts().len(), 2, "typing in the search adds nothing");
}

/// Required test b. In a project in fractional inches, `28 1/2` typed into
/// the length field is 28.5 x 25,400,000 = 723,900,000 nm exactly. Junk
/// is refused in the reader's words and changes nothing. `3-1/2` is refused
/// with the message about the hyphen. Escape puts the old value back.
#[test]
fn a_length_is_typed_as_it_is_written_and_a_bad_one_changes_nothing() {
    let mut bench = Bench::with_parts("shell-length", &["2x4"]);
    let id = bench.parts()[0];
    bench.press(egui::Key::PageDown);
    assert_eq!(bench.selected(), [id.get()]);
    assert_eq!(bench.session().document().units(), Units::FractionalInches);

    bench.enter(properties::LENGTH, "28 1/2");
    assert_eq!(part(&bench, id).length.nm(), 723_900_000);
    assert_eq!(bench.shown_in(properties::LENGTH), "28 1/2\"");
    assert_eq!(bench.session().undo_label(), Some("Set length"));
    assert!(!bench.mentions(NOT_CHANGED));
    let typed = bench.session().revision();

    // Junk: the field keeps it to be put right, with the keyboard in it.
    bench.enter(properties::LENGTH, "junk");
    let why = units::read("junk", Units::FractionalInches)
        .expect_err("junk is no length")
        .to_string();
    assert!(
        bench.says(&format!("{NOT_CHANGED} {why}")),
        "the window does not say {why:?}"
    );
    assert_eq!(part(&bench, id).length.nm(), 723_900_000);
    assert_eq!(bench.session().revision(), typed, "nothing changed");
    assert_eq!(bench.shown_in(properties::LENGTH), "junk");
    assert!(bench.field(properties::LENGTH).is_focused());

    // Three and a half, or three less a half? The reader asks.
    bench.enter(properties::LENGTH, "3-1/2");
    let hyphen =
        units::read("3-1/2", Units::FractionalInches).expect_err("the hyphen is not guessed at");
    assert!(
        matches!(hyphen, units::EntryError::AmbiguousHyphen { .. }),
        "{hyphen:?}"
    );
    assert!(
        bench.says(&format!("{NOT_CHANGED} {hyphen}")),
        "the window does not say {hyphen}"
    );
    assert!(!bench.says(&format!("{NOT_CHANGED} {why}")));
    assert_eq!(bench.session().revision(), typed, "nothing changed");

    // Escape puts the old value back, and is the field's alone: the part
    // stays selected.
    bench.press(egui::Key::Escape);
    assert_eq!(bench.shown_in(properties::LENGTH), "28 1/2\"");
    assert!(!bench.mentions(NOT_CHANGED));
    assert_eq!(bench.selected(), [id.get()]);
    assert_eq!(bench.session().revision(), typed);

    // Leaving the field enters what was typed, as Enter does. A sum is
    // read too: 30 + 1/2 inches is 30.5 x 25,400,000 = 774,700,000 nm.
    bench.type_into(properties::LENGTH, "30 + 1/2");
    bench.press(egui::Key::Tab);
    assert_eq!(part(&bench, id).length.nm(), 774_700_000);
    assert_eq!(bench.shown_in(properties::LENGTH), "30 1/2\"");
}

/// A side the stock settles can be given a size of the part's own, and
/// the way back to the stock's size is one button. The note about a size
/// that differs is the model's, shown as it writes it. A position is typed
/// like any other length.
#[test]
fn a_side_takes_a_size_of_its_own_and_goes_back_to_the_stocks() {
    let mut bench = Bench::with_parts("shell-own-size", &["2x4"]);
    let id = bench.parts()[0];
    let two_by_four = stock(&bench, "2x4");
    let stock_width = two_by_four.width.fixed().expect("a 2x4 has a width");
    bench.press(egui::Key::PageDown);
    assert_eq!(part(&bench, id).width, Sizing::Stock);
    let back = properties::stock_size_button(kerf_core::Side::Width);
    assert!(!bench.says(&back), "there is no way back to offer yet");

    // Three inches: 3 x 64 sixty-fourths. Narrower than any 2x4 the test
    // could meet would be a guess, so the test checks that it is.
    let three_inches = sixty_fourths(192);
    assert!(three_inches < stock_width);
    bench.enter(properties::WIDTH, "3");
    assert_eq!(part(&bench, id).width, Sizing::Own(three_inches));
    let notes = size_notes(&part(&bench, id), &two_by_four);
    assert_eq!(notes.len(), 1, "{notes:?}");
    let note = notes[0].describe(Units::FractionalInches);
    assert!(bench.says(&note), "the window does not say {note:?}");

    bench.click(&back);
    assert_eq!(part(&bench, id).width, Sizing::Stock);
    assert!(!bench.says(&note));
    assert_eq!(
        bench.shown_in(properties::WIDTH),
        units::show(stock_width, Units::FractionalInches).to_string()
    );

    // Ten inches along X: the low corner of the part's box goes there.
    let (_, x_field) = properties::POSITION[0];
    assert_eq!(properties::POSITION[0].0, Axis::X);
    bench.enter(x_field, "10");
    assert_eq!(box_of(&bench, id).min.x, sixty_fourths(640));
    assert_eq!(box_of(&bench, id).min.z, Length::ZERO);
    assert_eq!(bench.session().undo_label(), Some("Move part"));
}

/// Required test c, from the menu. One switch of units changes only the
/// `units =` line of the project's file, and switching back leaves the file
/// as it was. The fields are written the new way at once.
#[test]
fn switching_units_from_the_menu_changes_only_the_units_line() {
    let mut bench = Bench::with_parts("shell-units", &["2x4", "plywood-3/4"]);
    let id = bench.parts()[0];
    bench.press(egui::Key::PageDown);
    bench.enter(properties::LENGTH, "28 1/2");
    let inches = text(&bench);

    bench.choose("View", &menu::units_entry(Units::Millimetres));
    assert_eq!(bench.session().document().units(), Units::Millimetres);
    let millimetres = text(&bench);
    let changed: Vec<(&str, &str)> = inches
        .lines()
        .zip(millimetres.lines())
        .filter(|(before, after)| before != after)
        .collect();
    assert_eq!(inches.lines().count(), millimetres.lines().count());
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(
        changed[0].0.starts_with("units =") && changed[0].1.starts_with("units ="),
        "{changed:?}"
    );
    // 723,900,000 nm is 723.9 mm.
    assert_eq!(part(&bench, id).length.nm(), 723_900_000);
    assert_eq!(bench.shown_in(properties::LENGTH), "723.9 mm");

    bench.choose("View", &menu::units_entry(Units::FractionalInches));
    assert_eq!(text(&bench), inches);
    assert_eq!(bench.shown_in(properties::LENGTH), "28 1/2\"");
}

/// A project of two parts, each in a layer of its own, with where each is
/// seen in the window.
struct TwoLayers {
    bench: Bench,
    /// The part in the first layer, and where it is seen.
    below: (PartId, egui::Pos2),
    /// The part in the second layer, and where it is seen.
    above: (PartId, egui::Pos2),
}

fn two_layers(test: &str) -> TwoLayers {
    let mut bench = Bench::with_parts(test, &["2x4"]);
    bench.click(layers::ADD);
    bench.add("1x6");
    let parts = bench.parts();
    let (below, above) = (parts[0], parts[1]);
    let layers = bench.session().document().layers();
    assert_eq!(layers.len(), 2);
    assert_eq!(part(&bench, below).layer, layers[0].id);
    assert_eq!(part(&bench, above).layer, layers[1].id);
    let seen = (bench.place_of(below), bench.place_of(above));
    TwoLayers {
        bench,
        below: (below, seen.0),
        above: (above, seen.1),
    }
}

/// The name of the choice that makes the project's layer at `place` be
/// seen in the way called `word`.
fn way(bench: &Bench, place: usize, word: &str) -> String {
    layers::way_choice(&bench.session().document().layers()[place], word)
}

/// Required test d. A hidden layer's parts are not in the scene, leave the
/// selection, and cannot be clicked. A ghosted layer's parts are in the
/// scene and cannot be clicked. Shown again, they can.
#[test]
fn a_hidden_layer_leaves_the_scene_and_the_selection_and_a_ghost_cannot_be_picked() {
    let TwoLayers {
        mut bench,
        below: (below, at_below),
        above: (above, at_above),
    } = two_layers("shell-hide");
    let none = egui::Modifiers::NONE;

    // Both can be clicked to begin with, each where it is seen.
    bench.click_at(at_below, none);
    assert_eq!(bench.selected(), [below.get()]);
    bench.click_at(at_above, CTRL);
    assert_eq!(bench.selected(), [below.get(), above.get()]);
    assert_eq!(bench.parts_on_show(), [below.get(), above.get()]);

    bench.click(&way(&bench, 1, "Hidden"));
    assert_eq!(
        bench.session().document().layers()[1].visibility,
        Visibility::Hidden
    );
    assert_eq!(
        bench.parts_on_show(),
        [below.get()],
        "the scene holds the other layer's part and no more"
    );
    assert_eq!(
        bench.selected(),
        [below.get()],
        "the hidden part leaves the selection"
    );
    bench.click_at(at_above, none);
    assert_eq!(
        bench.selected(),
        Vec::<u64>::new(),
        "a click where the hidden part stood is a click on nothing"
    );
    // The part is still in the project: a layer is for showing only.
    assert_eq!(bench.parts(), [below, above]);

    bench.click(&way(&bench, 1, "Ghost"));
    assert_eq!(bench.parts_on_show(), [below.get(), above.get()]);
    let ghost = bench
        .scene()
        .items
        .iter()
        .find(|item| item.id == above.get())
        .expect("the ghost is in the scene");
    assert!(!ghost.pickable, "a ghost is seen and is not picked");
    bench.harness.hover_at(at_above);
    bench.harness.run();
    assert_eq!(bench.app().view().hovered(), None, "a ghost is not marked");
    bench.click_at(at_above, none);
    assert_eq!(bench.selected(), Vec::<u64>::new());
    bench.press_with(CTRL, egui::Key::A);
    assert_eq!(
        bench.selected(),
        [below.get()],
        "Select all leaves a ghost out"
    );

    bench.click(&way(&bench, 1, "Shown"));
    bench.click_at(at_above, none);
    assert_eq!(bench.selected(), [above.get()]);
}

/// Required test e. A click where a part is seen selects it, Ctrl-click
/// and Shift-click add and take away, and a click on nothing clears. The
/// part under the pointer is marked before any click, and Escape clears
/// the selection.
#[test]
fn a_click_selects_a_part_and_ctrl_click_adds_one_and_a_click_on_nothing_clears() {
    let mut bench = Bench::with_parts("shell-click", &["2x4", "1x6"]);
    let parts = bench.parts();
    let (one, two) = (parts[0], parts[1]);
    let (at_one, at_two) = (bench.place_of(one), bench.place_of(two));
    let none = egui::Modifiers::NONE;
    assert!(bench.says(properties::NOTHING_SELECTED));

    // The pointer over a part marks it, and selects nothing.
    bench.harness.hover_at(at_one);
    bench.harness.run();
    assert_eq!(bench.app().view().hovered(), Some(one));
    assert_eq!(bench.selected(), Vec::<u64>::new());

    bench.click_at(at_one, none);
    assert_eq!(bench.selected(), [one.get()]);
    assert_eq!(
        bench.status(),
        format!("{} is selected.", part(&bench, one).name)
    );
    // The properties are that part's.
    assert_eq!(bench.shown_in(properties::NAME), part(&bench, one).name);

    bench.click_at(at_two, CTRL);
    assert_eq!(bench.selected(), [one.get(), two.get()]);
    assert!(bench.says(&properties::count_heading(2)));

    bench.click_at(at_one, CTRL);
    assert_eq!(bench.selected(), [two.get()], "Ctrl-click takes one away");
    bench.click_at(at_one, egui::Modifiers::SHIFT);
    assert_eq!(bench.selected(), [one.get(), two.get()], "Shift-click adds");

    // A plain click on one of several selects that one alone.
    bench.click_at(at_two, none);
    assert_eq!(bench.selected(), [two.get()]);

    // A click on nothing with Ctrl held was a miss: the selection stays.
    let nothing = bench.empty_place();
    bench.click_at(nothing, CTRL);
    assert_eq!(bench.selected(), [two.get()]);
    bench.click_at(nothing, none);
    assert_eq!(bench.selected(), Vec::<u64>::new());
    assert!(bench.says(properties::NOTHING_SELECTED));

    bench.click_at(at_one, none);
    bench.press(egui::Key::Escape);
    assert_eq!(bench.selected(), Vec::<u64>::new(), "Escape clears");

    // The keyboard's way round the parts.
    bench.press(egui::Key::PageDown);
    assert_eq!(bench.selected(), [one.get()]);
    bench.press(egui::Key::PageDown);
    assert_eq!(bench.selected(), [two.get()]);
    bench.press(egui::Key::PageUp);
    assert_eq!(bench.selected(), [one.get()]);
    // With Shift the next part joins the selection, as a Shift-click adds.
    bench.press_with(egui::Modifiers::SHIFT, egui::Key::PageDown);
    assert_eq!(bench.selected(), [one.get(), two.get()]);
    assert_eq!(bench.status(), "2 parts are selected.");
}

/// Required test f. Undo and Redo, from the Edit menu and by their keys,
/// say what they will undo and do again, and the state's number comes back
/// with an undo.
#[test]
fn undo_and_redo_from_the_menu_and_the_keys_say_what_they_will_do() {
    let mut bench = Bench::new("shell-undo");
    let empty = bench.session().revision();

    bench.click("Edit");
    assert_eq!(bench.entry_is_offered(menu::UNDO), Some(false));
    assert_eq!(bench.entry_is_offered(menu::REDO), Some(false));
    bench.close_menu();

    let label = format!("Add {}", stock(&bench, "2x4").name);
    bench.add("2x4");
    let added = bench.session().revision();
    assert_ne!(added, empty);
    assert_eq!(bench.parts().len(), 1);

    let (undo, redo) = (menu::undo_entry(&label), menu::redo_entry(&label));
    bench.click("Edit");
    assert_eq!(bench.entry_is_offered(&undo), Some(true), "{undo}");
    assert_eq!(bench.entry_is_offered(menu::REDO), Some(false));
    bench.close_menu();

    bench.choose("Edit", &undo);
    assert!(bench.parts().is_empty());
    assert_eq!(bench.session().revision(), empty, "the state comes back");
    assert_eq!(bench.status(), format!("Undid: {label}."));
    assert!(bench.parts_on_show().is_empty());

    bench.click("Edit");
    assert_eq!(bench.entry_is_offered(menu::UNDO), Some(false));
    assert_eq!(bench.entry_is_offered(&redo), Some(true), "{redo}");
    bench.close_menu();

    bench.choose("Edit", &redo);
    assert_eq!(bench.parts().len(), 1);
    assert_eq!(bench.session().revision(), added);
    assert_eq!(bench.status(), format!("Did again: {label}."));

    // The keys.
    bench.press_with(CTRL, egui::Key::Z);
    assert!(bench.parts().is_empty());
    assert_eq!(bench.session().revision(), empty);
    bench.press_with(CTRL_SHIFT, egui::Key::Z);
    assert_eq!(bench.parts().len(), 1);
    assert_eq!(bench.session().revision(), added);
    bench.press_with(CTRL, egui::Key::Z);
    assert!(bench.parts().is_empty());
    bench.press_with(CTRL, egui::Key::Y);
    assert_eq!(bench.parts().len(), 1);
    assert_eq!(bench.session().revision(), added);

    // With nothing left to undo the key says so and changes nothing: Undo
    // is greyed out, and its key refuses with the greyed entry's reason.
    bench.press_with(CTRL, egui::Key::Z);
    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(bench.session().revision(), empty);
    assert_eq!(
        bench.status(),
        format!("{NOT_DONE} There is nothing to undo.")
    );
}

/// Required test g. Save through the dialog, then open through the
/// dialog: the document is the one that was saved, and saving again writes
/// the same bytes. A name that is taken is asked about first.
#[test]
fn a_project_is_saved_and_opened_through_the_dialog_and_saves_to_the_same_bytes() {
    let mut bench = Bench::new("shell-save-open");
    bench.add("2x4");
    bench.add("plywood-3/4");
    assert_eq!(
        KerfApp::window_title(bench.session()),
        format!("{UNTITLED}{CHANGED_MARK} \u{2014} Kerf")
    );

    bench.press_with(CTRL, egui::Key::S);
    assert_eq!(*bench.dialog(), Dialog::SaveFile { then: None });
    assert!(bench.says(SAVE_HEADING));
    // The dialog opens on the test's folder, with the keyboard in the name
    // and a name to start from, which typing replaces.
    assert_eq!(
        bench.shown_in(FOLDER_FIELD),
        bench.folder.path().display().to_string()
    );
    assert!(bench.field(NAME_FIELD).is_focused());
    assert_eq!(bench.shown_in(NAME_FIELD), format!("{UNTITLED}.kerf"));
    bench.field(NAME_FIELD).type_text("shelf");
    bench.harness.run();
    assert_eq!(bench.shown_in(NAME_FIELD), "shelf");
    bench.press(egui::Key::Enter);

    let file = bench.folder.path().join("shelf.kerf");
    assert_eq!(*bench.dialog(), Dialog::None);
    assert!(file.is_file(), "the dialog adds .kerf to the name");
    assert_eq!(bench.session().path(), Some(file.as_path()));
    assert!(!bench.session().is_changed());
    assert_eq!(bench.status(), "Saved shelf.kerf.");
    assert_eq!(
        KerfApp::window_title(bench.session()),
        "shelf.kerf \u{2014} Kerf"
    );
    let saved = std::fs::read(&file).expect("the file");
    assert_eq!(saved, text(&bench).into_bytes());
    let document = bench.session().document().clone();

    // Saving again asks nothing and writes the same bytes.
    bench.press_with(CTRL, egui::Key::S);
    assert_eq!(*bench.dialog(), Dialog::None);
    assert_eq!(std::fs::read(&file).expect("the file"), saved);

    // A new project, with nothing to ask about, and then the file again.
    bench.choose("File", "New");
    assert!(bench.parts().is_empty());
    assert_eq!(bench.session().path(), None);
    assert_eq!(bench.status(), "Started a new project.");

    bench.choose("File", "Open\u{2026}");
    assert_eq!(*bench.dialog(), Dialog::OpenFile);
    assert!(bench.says(OPEN_HEADING));
    bench.click("shelf.kerf");
    assert_eq!(bench.shown_in(NAME_FIELD), "shelf.kerf");
    bench.click("Open");
    assert_eq!(*bench.dialog(), Dialog::None);
    assert_eq!(*bench.session().document(), document);
    assert_eq!(bench.session().path(), Some(file.as_path()));
    assert!(!bench.session().is_changed());
    assert_eq!(bench.status(), "Opened shelf.kerf.");
    assert_eq!(bench.parts_on_show().len(), 2);

    // Save As offers the project's own name, which is taken: the dialog
    // asks before it replaces the file, and "Keep it" goes back.
    bench.press_with(CTRL_SHIFT, egui::Key::S);
    assert_eq!(bench.shown_in(NAME_FIELD), "shelf.kerf");
    bench.click("Save");
    assert_eq!(*bench.dialog(), Dialog::SaveFile { then: None });
    assert!(bench.mentions("is already in this folder"));
    bench.click("Keep it");
    assert_eq!(*bench.dialog(), Dialog::SaveFile { then: None });
    assert!(!bench.mentions("is already in this folder"));
    bench.click("Save");
    bench.click("Replace");
    assert_eq!(*bench.dialog(), Dialog::None);
    assert_eq!(std::fs::read(&file).expect("the file"), saved);

    // Escape gives the dialog up and saves nothing.
    bench.press_with(CTRL_SHIFT, egui::Key::S);
    bench.field(NAME_FIELD).type_text("another");
    bench.harness.run();
    bench.press(egui::Key::Escape);
    assert_eq!(*bench.dialog(), Dialog::None);
    assert!(!bench.folder.path().join("another.kerf").exists());
    assert_eq!(bench.session().path(), Some(file.as_path()));
}

/// Required test h, for New. With changes that are not saved, New asks.
/// Cancel keeps everything, Discard drops the changes, and Save saves
/// first: here through the dialog, since the project has no file.
#[test]
fn new_asks_about_unsaved_changes_and_cancel_discard_and_save_do_as_they_say() {
    let mut bench = Bench::new("shell-unsaved-new");
    bench.add("2x4");
    let changed = text(&bench);
    let question = Dialog::Unsaved { then: Intent::New };

    bench.press_with(CTRL, egui::Key::N);
    assert_eq!(*bench.dialog(), question);
    assert!(bench.says(dialogs::UNSAVED_HEADING));
    assert!(bench.says(&dialogs::unsaved_warning(UNTITLED, Intent::New)));
    bench.click(dialogs::CANCEL);
    assert_eq!(*bench.dialog(), Dialog::None);
    assert_eq!(text(&bench), changed, "Cancel keeps the project");
    assert!(bench.session().is_changed());

    // Escape is Cancel.
    bench.press_with(CTRL, egui::Key::N);
    assert_eq!(*bench.dialog(), question);
    bench.press(egui::Key::Escape);
    assert_eq!(*bench.dialog(), Dialog::None);
    assert_eq!(text(&bench), changed);
    assert_eq!(bench.selected().len(), 1, "and clears nothing");

    bench.press_with(CTRL, egui::Key::N);
    bench.click(dialogs::DISCARD);
    assert_eq!(*bench.dialog(), Dialog::None);
    assert!(bench.parts().is_empty(), "Discard drops the changes");
    assert!(!bench.session().is_changed());
    assert_eq!(bench.session().path(), None);
    assert!(bench.copies().is_empty(), "and the copy of them");

    // Save: the project has no file, so the dialog asks where.
    bench.add("1x6");
    let changed = text(&bench);
    bench.press_with(CTRL, egui::Key::N);
    bench.click(dialogs::SAVE);
    assert_eq!(
        *bench.dialog(),
        Dialog::SaveFile {
            then: Some(Intent::New)
        }
    );
    bench.field(NAME_FIELD).type_text("kept");
    bench.harness.run();
    bench.click("Save");
    let file = bench.folder.path().join("kept.kerf");
    assert_eq!(
        std::fs::read_to_string(&file).expect("Save saved first"),
        changed
    );
    assert_eq!(*bench.dialog(), Dialog::None);
    assert!(bench.parts().is_empty(), "and then the new project began");
    assert_eq!(bench.session().path(), None);
    assert_eq!(bench.status(), "Started a new project.");

    // Giving the save up gives New up too: the changes stay.
    bench.add("1x6");
    let changed = text(&bench);
    bench.press_with(CTRL, egui::Key::N);
    bench.click(dialogs::SAVE);
    bench.click(dialogs::CANCEL);
    assert_eq!(*bench.dialog(), Dialog::None);
    assert_eq!(text(&bench), changed);
    assert!(bench.session().is_changed());
}

/// Required test h, for Open and for a project that has a file. Open asks
/// first, and Save writes the project's own file without asking where.
#[test]
fn open_asks_about_unsaved_changes_and_save_writes_the_projects_own_file() {
    let mut bench = Bench::with_parts("shell-unsaved-open", &["2x4"]);
    let file = bench.folder.path().join("bench.kerf");
    let saved = std::fs::read_to_string(&file).expect("the bench's file");
    assert_eq!(bench.session().path(), Some(file.as_path()));

    // Nothing unsaved: Open goes straight to the dialog.
    bench.press_with(CTRL, egui::Key::O);
    assert_eq!(*bench.dialog(), Dialog::OpenFile);
    bench.click(dialogs::CANCEL);

    bench.add("1x6");
    let changed = text(&bench);
    assert_ne!(changed, saved);
    bench.press_with(CTRL, egui::Key::O);
    assert_eq!(*bench.dialog(), Dialog::Unsaved { then: Intent::Open });
    assert!(bench.says(&dialogs::unsaved_warning("bench.kerf", Intent::Open)));
    bench.click(dialogs::SAVE);
    assert_eq!(
        std::fs::read_to_string(&file).expect("the file"),
        changed,
        "Save wrote the project's own file"
    );
    assert_eq!(*bench.dialog(), Dialog::OpenFile, "and Open went on");
    bench.click(dialogs::CANCEL);
    assert_eq!(text(&bench), changed);
    assert!(!bench.session().is_changed());
}

/// Required test h, for closing the window. With changes that are not
/// saved the close is put off and the question is asked. Cancel keeps the
/// window, and Discard closes it and drops the copy of the changes. With
/// nothing unsaved the window just closes.
#[test]
fn closing_the_window_asks_about_unsaved_changes() {
    let mut bench = Bench::new("shell-unsaved-close");

    // Nothing to lose: the close is not put off.
    bench.ask_to_close();
    assert!(!bench.put_the_close_off());
    assert_eq!(*bench.dialog(), Dialog::None);

    bench.add("2x4");
    let changed = text(&bench);
    assert_eq!(bench.copies().len(), 1, "a copy of the changes is kept");

    bench.ask_to_close();
    assert!(bench.put_the_close_off(), "the window stays open");
    assert!(!bench.asked_to_close());
    assert_eq!(*bench.dialog(), Dialog::Unsaved { then: Intent::Quit });
    bench.harness.run();
    assert!(bench.says(&dialogs::unsaved_warning(UNTITLED, Intent::Quit)));
    bench.click(dialogs::CANCEL);
    assert_eq!(*bench.dialog(), Dialog::None);
    assert_eq!(text(&bench), changed);
    assert_eq!(bench.copies().len(), 1);

    // Quit from the menu asks the same question.
    bench.choose("File", "Quit");
    assert_eq!(*bench.dialog(), Dialog::Unsaved { then: Intent::Quit });
    bench.harness.get_by_label(dialogs::DISCARD).click();
    // The frame that hears the answer asks the window to close.
    let mut closed = false;
    for _ in 0..4 {
        bench.harness.step();
        closed |= bench.asked_to_close();
    }
    assert!(closed, "Discard closes the window");
    assert!(
        bench.copies().is_empty(),
        "the changes were not wanted, and nor is the copy of them"
    );
    // The close that follows is not put off again.
    bench.ask_to_close();
    assert!(!bench.put_the_close_off());
}

/// Closing with Save: the project is saved to its file, and then the
/// window closes.
#[test]
fn closing_the_window_with_save_saves_first() {
    let mut bench = Bench::with_parts("shell-close-save", &["2x4"]);
    let file = bench.folder.path().join("bench.kerf");
    bench.add("1x6");
    let changed = text(&bench);

    bench.ask_to_close();
    assert!(bench.put_the_close_off());
    bench.harness.run();
    bench.harness.get_by_label(dialogs::SAVE).click();
    let mut closed = false;
    for _ in 0..4 {
        bench.harness.step();
        closed |= bench.asked_to_close();
    }
    assert!(closed, "Save closes the window once the file is written");
    assert_eq!(std::fs::read_to_string(&file).expect("the file"), changed);
    assert!(bench.copies().is_empty());
}

/// Required test i. A changed project is copied to the folder for copies
/// as soon as it has changed. A start that finds the copy offers it, and
/// opening it gives the document, still to be saved.
#[test]
fn unsaved_work_is_copied_and_a_later_start_offers_the_copy() {
    let mut bench = Bench::new("shell-copies");
    assert!(bench.copies().is_empty(), "nothing has changed yet");
    assert_eq!(
        bench.repaint_delay(),
        Duration::MAX,
        "with nothing to copy the app sleeps"
    );

    // The first copy of a run is written as soon as there is a change. The
    // ones after it are a minute apart, which the session's own tests try
    // with a clock they can set.
    bench.add("2x4");
    assert_eq!(bench.copies().len(), 1, "the changed project is copied");
    let copied = bench.session().document().clone();
    let without_notes = |text: &str| -> Vec<String> {
        text.lines()
            .filter(|line| !line.starts_with('#'))
            .map(str::to_owned)
            .collect()
    };
    let on_disk = |bench: &Bench| {
        without_notes(&std::fs::read_to_string(&bench.copies()[0]).expect("the copy"))
    };
    assert_eq!(
        on_disk(&bench),
        without_notes(&text(&bench)),
        "the copy is the project, under a note or two"
    );
    assert_eq!(
        bench.repaint_delay(),
        Duration::MAX,
        "the copy holds all there is, so the app sleeps"
    );

    // A second change within the minute is not copied yet, and the app
    // asks to be woken when its copy is due.
    bench.add("1x6");
    assert_eq!(bench.copies().len(), 1);
    assert_eq!(
        on_disk(&bench),
        without_notes(&kerf_io::to_text(&copied)),
        "the copy is still the first one"
    );
    let nap = bench.repaint_delay();
    assert!(
        nap > Duration::ZERO && nap <= Duration::from_secs(60),
        "the app sleeps for {nap:?}"
    );

    // The app goes without closing: the window's process is killed, say.
    // The copy stays behind.
    let Bench {
        harness, folder, ..
    } = bench;
    drop(harness);
    assert_eq!(copies_in(&folder).len(), 1);

    // A later start, on the same folder for copies.
    let session = session_in(&folder);
    let mut bench = Bench::start(folder, session, Setup::default());
    assert_eq!(*bench.dialog(), Dialog::Recovery);
    assert!(bench.says(dialogs::RECOVERY_HEADING));
    assert!(bench.parts().is_empty(), "nothing is opened unasked");
    let found = bench.session().left_behind().expect("the folder is read");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].project, None, "the work had never been saved");

    bench.click(&dialogs::open_button(&found[0]));
    assert_eq!(*bench.dialog(), Dialog::None);
    assert_eq!(
        *bench.session().document(),
        copied,
        "the project as it was when it was copied"
    );
    assert!(
        bench.session().is_changed(),
        "work from a copy is still to be saved"
    );
    assert_eq!(bench.session().path(), None);
    assert_eq!(bench.parts_on_show().len(), 1);

    // Saved, it needs no copy.
    bench.press_with(CTRL, egui::Key::S);
    bench.field(NAME_FIELD).type_text("recovered");
    bench.harness.run();
    bench.press(egui::Key::Enter);
    assert!(bench.folder.path().join("recovered.kerf").is_file());
    assert!(bench.copies().is_empty(), "{:?}", bench.copies());
}

/// The other two answers to the offer of a copy. Left for later, it is
/// offered again at the next start. Discarded, it is gone.
#[test]
fn a_copy_that_is_found_can_be_left_for_later_or_discarded() {
    let mut bench = Bench::new("shell-copies-leave");
    bench.add("2x4");
    assert_eq!(bench.copies().len(), 1);
    let Bench {
        harness, folder, ..
    } = bench;
    drop(harness);

    let session = session_in(&folder);
    let mut bench = Bench::start(folder, session, Setup::default());
    assert_eq!(*bench.dialog(), Dialog::Recovery);
    bench.click(dialogs::LEAVE);
    assert_eq!(*bench.dialog(), Dialog::None);
    assert!(bench.parts().is_empty());
    assert_eq!(bench.copies().len(), 1, "the copy is left where it is");
    let Bench {
        harness, folder, ..
    } = bench;
    drop(harness);

    let session = session_in(&folder);
    let mut bench = Bench::start(folder, session, Setup::default());
    assert_eq!(*bench.dialog(), Dialog::Recovery, "it is offered again");
    let found = bench.session().left_behind().expect("the folder is read");
    bench.click(&dialogs::discard_button(&found[0]));
    assert_eq!(*bench.dialog(), Dialog::None);
    assert!(bench.copies().is_empty(), "discarded, it is gone");
    assert_eq!(bench.status(), "Discarded the copy.");
    assert!(bench.parts().is_empty());
}

/// Writes a file that is not a project.
fn write_a_broken_file(folder: &Path) -> std::path::PathBuf {
    let file = folder.join("broken.kerf");
    std::fs::write(&file, "this is not a Kerf project\n").expect("the test's folder");
    file
}

/// Required test j. A file that is not a project is refused in the
/// reader's own words, in the status line, and the project that was open
/// stays open.
#[test]
fn a_broken_file_is_refused_in_the_readers_words_and_the_project_stays() {
    let mut bench = Bench::with_parts("shell-broken", &["2x4"]);
    let broken = write_a_broken_file(bench.folder.path());
    let why = kerf_io::load(&broken)
        .expect_err("the file is not a project")
        .to_string();
    let (before, path) = (text(&bench), bench.session().path().map(Path::to_owned));

    bench.press_with(CTRL, egui::Key::O);
    bench.click("broken.kerf");
    bench.click("Open");

    assert_eq!(*bench.dialog(), Dialog::None);
    assert_eq!(bench.status(), format!("{NOT_DONE} {why}"));
    assert!(bench.app().status().is_refusal());
    assert!(
        bench.says(&format!("{NOT_DONE} {why}")),
        "the window shows the reader's words"
    );
    assert_eq!(text(&bench), before, "the project stays");
    assert_eq!(bench.session().path().map(Path::to_owned), path);
    assert_eq!(bench.parts_on_show().len(), 1);

    // A name that is not in the folder is refused in the dialog, which
    // stays open.
    bench.press_with(CTRL, egui::Key::O);
    bench.field(NAME_FIELD).type_text("nowhere");
    bench.harness.run();
    bench.click("Open");
    assert_eq!(*bench.dialog(), Dialog::OpenFile);
    assert!(bench.mentions("There is no project called"));
    bench.press(egui::Key::Escape);
    assert_eq!(*bench.dialog(), Dialog::None);
}

/// `kerf FILE` with a file that will not open: the app starts on an empty
/// project and shows the reader's words. With a file that opens, it starts
/// on that project.
#[test]
fn a_file_named_at_the_start_is_opened_and_a_broken_one_is_said_to_be() {
    let folder = TestFolder::new("shell-start-file");
    let copies = || Some(Autosave::in_folder(folder.path().join("copies")));
    let broken = write_a_broken_file(folder.path());
    let why = kerf_io::load(&broken)
        .expect_err("the file is not a project")
        .to_string();

    let (session, not_opened) =
        crate::open_session(Some(&broken), copies()).expect("the app still starts");
    assert_eq!(not_opened.as_deref(), Some(why.as_str()));
    assert!(session.document().parts().is_empty());
    assert_eq!(session.path(), None);
    let bench = Bench::start(
        folder,
        session,
        Setup {
            options: Options {
                not_opened,
                ..Options::default()
            },
            ..Setup::default()
        },
    );
    assert_eq!(bench.status(), format!("{NOT_DONE} {why}"));
    assert!(bench.says(&format!("{NOT_DONE} {why}")));

    // A file that opens.
    let good = Bench::with_parts("shell-start-file-good", &["2x4", "1x6"]);
    let file = good.folder.path().join("bench.kerf");
    let (session, not_opened) = crate::open_session(
        Some(&file),
        Some(Autosave::in_folder(good.folder.path().join("more copies"))),
    )
    .expect("the app starts");
    assert_eq!(not_opened, None);
    assert_eq!(session.document(), good.session().document());
    assert_eq!(session.path(), Some(file.as_path()));
    assert!(!session.is_changed());

    // No file at all: an empty project in fractional inches, with one
    // layer and the catalogue's own wood.
    let (session, not_opened) = crate::open_session(None, None).expect("the app starts");
    assert_eq!(not_opened, None);
    let document = session.document();
    assert!(document.parts().is_empty());
    assert_eq!(document.units(), Units::FractionalInches);
    assert_eq!(document.layers().len(), 1);
    assert_eq!(
        document.default_species(),
        &session.catalog().default_species().id
    );
}

/// Required test k. Delete and Ctrl+A typed in a text field are the
/// field's: the part is not deleted and the selection does not change.
/// The same keys with no field in use act on the project.
#[test]
fn delete_and_select_all_typed_in_a_field_do_not_touch_the_project() {
    let mut bench = Bench::with_parts("shell-keys-in-fields", &["2x4", "1x6"]);
    let parts = bench.parts();
    bench.press(egui::Key::PageDown);
    assert_eq!(bench.selected(), [parts[0].get()]);
    let before = bench.session().revision();

    bench.type_into(properties::NAME, "Leg");
    assert!(bench.field(properties::NAME).is_focused());
    for (modifiers, key) in [
        (egui::Modifiers::NONE, egui::Key::Delete),
        (CTRL, egui::Key::A),
        (CTRL, egui::Key::Z),
        (CTRL, egui::Key::N),
        (egui::Modifiers::NONE, egui::Key::Home),
        (egui::Modifiers::NONE, egui::Key::PageDown),
    ] {
        bench.press_with(modifiers, key);
        assert_eq!(
            bench.parts(),
            parts,
            "{key:?} in a field changed the project's parts"
        );
        assert_eq!(
            bench.selected(),
            [parts[0].get()],
            "{key:?} in a field changed the selection"
        );
        assert_eq!(bench.session().revision(), before, "{key:?}");
        assert_eq!(*bench.dialog(), Dialog::None, "{key:?}");
    }
    // The same in the library's search field, which is no part's.
    bench.type_into(library::SEARCH_FIELD, "x");
    bench.press(egui::Key::Delete);
    bench.press_with(CTRL, egui::Key::A);
    assert_eq!(bench.parts(), parts);
    assert_eq!(bench.selected(), [parts[0].get()]);

    // The name is entered when the field is left with Enter.
    bench.enter(properties::NAME, "Leg");
    assert_eq!(part(&bench, parts[0]).name, "Leg");
    assert_eq!(bench.session().undo_label(), Some("Rename part"));

    // Out of the field, the keys are the project's.
    assert!(!bench.field(properties::NAME).is_focused());
    bench.press_with(CTRL, egui::Key::A);
    assert_eq!(bench.selected(), [parts[0].get(), parts[1].get()]);
    bench.press(egui::Key::Delete);
    assert!(bench.parts().is_empty());
    assert_eq!(bench.status(), "Deleted 2 parts.");
    assert_eq!(bench.session().undo_label(), Some("Delete 2 parts"));

    // One step brings both back.
    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(bench.parts(), parts);
}

/// Several parts selected: the panel says how many, and a wood chosen
/// there or the Delete button acts on all of them as one step.
#[test]
fn several_parts_are_changed_and_deleted_as_one_step() {
    let mut bench = Bench::with_parts("shell-several", &["2x4", "1x6", "4x4"]);
    let parts = bench.parts();
    bench.press_with(CTRL, egui::Key::A);
    assert!(bench.says(&properties::count_heading(3)));
    let before = bench.session().revision();
    let woods: Vec<_> = parts.iter().map(|id| part(&bench, *id).species).collect();

    // A wood that all three stocks are sold in and none of the parts has
    // yet. The choice offers it first. A wood that one of the stocks is not
    // sold in, a hardwood, say, is offered too, further down under "Other
    // woods": the spec lets the user override what a stock is sold in.
    // (Until the review of milestone 1 this test asserted that no such
    // wood was offered at all.)
    let other = (*bench
        .session()
        .woods_for_selection()
        .iter()
        .find(|species| !woods.contains(&species.id))
        .expect("the three stocks share another wood"))
    .clone();
    let hardwood = stock(&bench, "hardwood-4/4").species[0].clone();
    let hardwood = bench
        .session()
        .wood(&hardwood)
        .expect("the catalogue has the wood")
        .name
        .clone();
    bench.harness.get_by_label(properties::WOOD).click();
    bench.harness.run();
    assert!(bench.says(&other.name));
    let top_of = |words: &str| bench.harness.get_by_label(words).rect().top();
    let heading = top_of(properties::OTHER_WOODS);
    assert!(
        top_of(&other.name) < heading,
        "a wood all three are sold in stands over the heading"
    );
    assert!(
        top_of(&hardwood) > heading,
        "{hardwood} is offered for softwood stock only among the other woods"
    );
    bench.click(&other.name);
    for id in &parts {
        assert_eq!(part(&bench, *id).species, other.id);
    }
    assert_eq!(bench.session().undo_label(), Some("Change wood"));
    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(bench.session().revision(), before, "one step for all three");
    for (id, wood) in parts.iter().zip(&woods) {
        assert_eq!(part(&bench, *id).species, *wood);
    }

    bench.press_with(CTRL, egui::Key::A);
    bench.click(&properties::delete_button(3));
    assert!(bench.parts().is_empty());
    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(bench.parts(), parts);
    assert_eq!(bench.session().revision(), before);
}

/// The layers panel: a layer is added and becomes the one new parts go
/// to, is named in its field, is locked, moved and removed. What the model
/// refuses is said in the model's words.
#[test]
fn layers_are_added_named_locked_moved_and_removed_from_their_panel() {
    let mut bench = Bench::with_parts("shell-layers", &["2x4"]);
    let layer = |bench: &Bench, place: usize| bench.session().document().layers()[place].clone();
    let first = layer(&bench, 0);
    assert_eq!(bench.session().current_layer(), first.id);

    bench.click(layers::ADD);
    assert_eq!(bench.session().document().layers().len(), 2);
    let second = layer(&bench, 1);
    assert_eq!(
        bench.session().current_layer(),
        second.id,
        "new parts go to the new layer"
    );

    // Its name is a field.
    bench.enter(&layers::name_field(&second), "Top");
    assert_eq!(layer(&bench, 1).name, "Top");
    let second = layer(&bench, 1);

    // Locked, it takes no new part, and the model says why.
    bench.click(&layers::lock(&second));
    assert!(layer(&bench, 1).locked);
    bench.add("1x6");
    assert_eq!(bench.parts().len(), 1, "a locked layer takes no part");
    let refusal = kerf_core::ModelError::LayerLocked {
        layer: second.id,
        name: second.name.clone(),
    }
    .to_string();
    assert_eq!(bench.status(), format!("{NOT_DONE} {refusal}"));
    bench.click(&layers::lock(&second));
    assert!(!layer(&bench, 1).locked);
    bench.add("1x6");
    assert_eq!(bench.parts().len(), 2);
    assert_eq!(part(&bench, bench.parts()[1]).layer, second.id);

    // A layer that holds parts is not removed.
    bench.click(&layers::button(&second, "Remove"));
    assert_eq!(bench.session().document().layers().len(), 2);
    let refusal = kerf_core::ModelError::LayerInUse {
        layer: second.id,
        name: second.name.clone(),
    }
    .to_string();
    assert_eq!(bench.status(), format!("{NOT_DONE} {refusal}"));

    // Up: the second layer is now the first.
    bench.click(&layers::button(&second, "Up"));
    assert_eq!(layer(&bench, 0).id, second.id);
    assert_eq!(layer(&bench, 1).id, first.id);

    // New parts go to the first layer again, by its mark.
    bench.click(&layers::current_mark(&first));
    assert_eq!(bench.session().current_layer(), first.id);

    // The part in the layer is moved out through its Layer choice, and
    // then the layer goes.
    bench.press(egui::Key::PageDown);
    bench.press(egui::Key::PageDown);
    assert_eq!(bench.selected(), [bench.parts()[1].get()]);
    bench.harness.get_by_label(properties::LAYER).click();
    bench.harness.run();
    bench
        .harness
        .get_by_role_and_label(egui::Role::Button, &first.name)
        .click();
    bench.harness.remove_cursor();
    bench.harness.run();
    assert_eq!(part(&bench, bench.parts()[1]).layer, first.id);
    bench.click(&layers::button(&second, "Remove"));
    assert_eq!(bench.session().document().layers().len(), 1);
    assert_eq!(bench.status(), "Removed the layer.");
}

/// The window's title is the project's name, with a mark while it has
/// changes that are not saved, and the window is told when it changes.
#[test]
fn the_title_names_the_project_and_marks_unsaved_changes() {
    let mut bench = Bench::new("shell-title");
    let plain = format!("{UNTITLED} \u{2014} Kerf");
    let marked = format!("{UNTITLED}{CHANGED_MARK} \u{2014} Kerf");
    assert_eq!(KerfApp::window_title(bench.session()), plain);

    bench
        .harness
        .state_mut()
        .session_mut()
        .add_from_library(&StockId::new("2x4"))
        .expect("a part is added");
    bench.harness.step();
    assert_eq!(KerfApp::window_title(bench.session()), marked);
    assert!(
        bench
            .root_output()
            .commands
            .contains(&egui::ViewportCommand::Title(marked.clone())),
        "the window is given its new title: {:?}",
        bench.root_output().commands
    );
    // And is not given it again on every frame.
    bench.harness.step();
    assert!(
        !bench
            .root_output()
            .commands
            .iter()
            .any(|command| matches!(command, egui::ViewportCommand::Title(_)))
    );
}

/// Every sign the app writes is in the font: the curved quotation marks
/// of the reader's messages, the sign of a length that is not exact, the
/// degree sign, the multiplication sign of a section, the dash of the
/// title and the dots of a menu entry.
#[test]
fn the_font_has_every_sign_the_app_writes() {
    let bench = Bench::new("shell-font");
    let font = egui::FontId::default();
    for sign in "\u{201c}\u{201d}\u{2018}\u{2019}~\u{b0}\u{d7}\u{2014}\u{2026}\"'/".chars() {
        let has_it = bench
            .harness
            .ctx
            .fonts_mut(|fonts| fonts.has_glyph(&font, sign));
        assert!(has_it, "the font has no {sign:?}");
    }
}
