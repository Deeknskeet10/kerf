// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The pictures that are looked at by eye.
//!
//! Each test here brings the window to a state worth looking at, by the
//! same clicks and keys as the flows in [`super::shell`], and keeps a
//! picture of the whole window if `KERF_TEST_IMAGE_DIR` names a folder. No
//! picture is compared with anything: what each test asserts is that the
//! window got to the state, so that the picture is of what its name says.

use eframe::egui;
use kerf_core::{Units, units};

use super::{Bench, keep};
use crate::app::Dialog;
use crate::dialogs::{DISCARD, UNSAVED_HEADING};
use crate::fields::NOT_CHANGED;
use crate::files::in_app::{OPEN_HEADING, SAVE_HEADING};
use crate::panels::{layers, menu, properties};

const CTRL: egui::Modifiers = egui::Modifiers::COMMAND;

/// Keeps a picture of the whole window as it now is.
fn picture(bench: &mut Bench, name: &str) {
    bench.harness.run();
    let window = bench.window();
    assert_eq!((window.width, window.height), (1280, 800));
    if let Some(path) = keep(&format!("window-{name}"), &window) {
        println!("kerf-app picture: {}", path.display());
    }
}

/// The window as it opens: an empty project.
#[test]
fn the_window_on_an_empty_project() {
    let mut bench = Bench::new("gallery-empty");
    assert!(bench.parts().is_empty());
    assert!(bench.says(properties::NOTHING_SELECTED));
    picture(&mut bench, "1-empty-project");
}

/// Three parts of different stock, one of them selected, with its
/// properties on show; and then all three selected.
#[test]
fn the_window_with_three_parts_and_one_selected() {
    let mut bench = Bench::new("gallery-three-parts");
    for key in ["2x4", "plywood-3/4", "4x4"] {
        bench.add(key);
    }
    let parts = bench.parts();
    assert_eq!(parts.len(), 3);
    // The first part, by the keyboard's way round them.
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    assert_eq!(bench.selected(), [parts[0].get()]);
    picture(&mut bench, "2-three-parts-one-selected");

    // The pointer over another part marks it.
    let over = bench.place_of(parts[2]);
    bench.harness.hover_at(over);
    bench.harness.run();
    assert_eq!(bench.app().view().hovered(), Some(parts[2]));
    picture(&mut bench, "2b-the-pointer-over-another-part");
    bench.harness.remove_cursor();

    bench.press_with(CTRL, egui::Key::A);
    assert_eq!(bench.selected().len(), 3);
    picture(&mut bench, "2c-three-parts-all-selected");

    // The same project in millimetres.
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    bench.choose("View", &menu::units_entry(Units::Millimetres));
    picture(&mut bench, "2d-in-millimetres");

    // The View menu, open.
    bench.click("View");
    picture(&mut bench, "2e-the-view-menu");
    bench.close_menu();
    bench.click("Edit");
    picture(&mut bench, "2f-the-edit-menu");
}

/// Three layers, each with a part: one shown, one a ghost and one hidden.
#[test]
fn the_window_with_a_hidden_and_a_ghosted_layer() {
    let mut bench = Bench::new("gallery-layers");
    bench.add("2x4");
    bench.click(layers::ADD);
    bench.add("plywood-3/4");
    bench.click(layers::ADD);
    bench.add("4x4");
    let all = bench.session().document().layers().to_vec();
    assert_eq!(all.len(), 3);

    bench.click_in_list(&layers::way_choice(&all[1], "Ghost"));
    bench.click_in_list(&layers::way_choice(&all[2], "Hidden"));
    bench.click_in_list(&layers::lock(&all[0]));
    let parts = bench.parts();
    assert_eq!(bench.parts_on_show(), [parts[0].get(), parts[1].get()]);
    let ghost = bench
        .scene()
        .items
        .iter()
        .find(|item| item.id == parts[1].get())
        .expect("the ghost is in the scene");
    assert!(!ghost.pickable);
    bench.press(egui::Key::PageDown);
    assert_eq!(bench.selected(), [parts[0].get()]);
    picture(&mut bench, "3-a-ghost-and-a-hidden-layer");
}

/// The dialog that asks where to save, and the question before a file is
/// replaced, and the question about unsaved changes.
#[test]
fn the_window_with_the_save_dialog() {
    let mut bench = Bench::with_parts("gallery-save", &["2x4", "1x6"]);
    std::fs::create_dir(bench.folder.path().join("Garden bench")).expect("the test's folder");
    bench.add("4x4");

    bench.press_with(CTRL.plus(egui::Modifiers::SHIFT), egui::Key::S);
    assert!(bench.says(SAVE_HEADING));
    picture(&mut bench, "4-the-save-dialog");

    bench.click("Save");
    assert_eq!(*bench.dialog(), Dialog::SaveFile { then: None });
    assert!(bench.mentions("is already in this folder"));
    picture(&mut bench, "4b-the-question-before-replacing");
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::Escape);
    assert_eq!(*bench.dialog(), Dialog::None);

    bench.press_with(CTRL, egui::Key::N);
    assert!(bench.says(UNSAVED_HEADING));
    picture(&mut bench, "4c-the-question-about-unsaved-changes");
    bench.press(egui::Key::Escape);

    // Open asks the same question first, and then where the project is.
    bench.press_with(CTRL, egui::Key::O);
    assert!(bench.says(UNSAVED_HEADING));
    bench.click(DISCARD);
    assert_eq!(*bench.dialog(), Dialog::OpenFile);
    assert!(bench.says(OPEN_HEADING));
    picture(&mut bench, "4d-the-open-dialog");
}

/// A length that was refused, with the reader's message beside the field.
#[test]
fn the_window_with_a_refused_length() {
    let mut bench = Bench::with_parts("gallery-refused", &["2x4", "1x6"]);
    bench.press(egui::Key::PageDown);
    bench.enter(properties::LENGTH, "3-1/2");
    assert!(bench.mentions(NOT_CHANGED));
    picture(&mut bench, "5-a-refused-length");
}

/// A length that the project's units cannot write exactly, which is shown
/// with a `~`; a message with curved quotation marks and a degree sign in
/// it; and a refusal in the status line.
#[test]
fn the_window_with_an_inexact_length_and_curved_quotation_marks() {
    let mut bench = Bench::with_parts("gallery-inexact", &["2x4", "1x6"]);
    let id = bench.parts()[0];
    bench.press(egui::Key::PageDown);

    // 100 mm is 3.937 inches: no sixty-fourth is exactly that.
    bench.enter(properties::LENGTH, "100 mm");
    let length = bench
        .session()
        .document()
        .part(id)
        .expect("the part")
        .length;
    assert_eq!(length.nm(), 100_000_000);
    let shown = units::show(length, Units::FractionalInches);
    assert!(!shown.exact);
    assert_eq!(bench.shown_in(properties::LENGTH), shown.to_string());
    assert!(shown.to_string().contains('~'), "{shown}");

    // A sign no length has, quoted back in curved quotation marks.
    let (_, y_field) = properties::POSITION[1];
    bench.enter(y_field, "45\u{b0}");
    let why = units::read("45\u{b0}", Units::FractionalInches)
        .expect_err("degrees are no length")
        .to_string();
    assert!(why.contains('\u{201c}') && why.contains('\u{b0}'), "{why}");
    assert!(bench.says(&format!("{NOT_CHANGED} {why}")));
    picture(&mut bench, "6-an-inexact-length-and-curved-quotation-marks");

    // A refusal in the status line: a locked layer takes no part.
    bench.press(egui::Key::Escape);
    let layer = bench.session().document().layers()[0].clone();
    bench.click(&layers::lock(&layer));
    bench.add("4x4");
    assert!(bench.app().status().is_refusal());
    picture(&mut bench, "6b-a-refusal-in-the-status-line");
}

/// The offer of work that an earlier run left unsaved.
#[test]
fn the_window_with_the_offer_of_a_copy() {
    let mut bench = Bench::with_parts("gallery-recovery", &["2x4"]);
    bench.add("1x6");
    assert_eq!(bench.copies().len(), 1);
    let Bench {
        harness, folder, ..
    } = bench;
    drop(harness);

    let session = super::session_in(&folder);
    let mut bench = Bench::start(folder, session, super::Setup::default());
    assert_eq!(*bench.dialog(), Dialog::Recovery);
    picture(&mut bench, "7-the-offer-of-a-copy");
}

/// The window at the smallest size it may be given.
#[test]
fn the_window_at_its_smallest() {
    let mut bench = Bench::with_parts("gallery-small", &["2x4", "plywood-3/4"]);
    bench.press(egui::Key::PageDown);
    bench
        .harness
        .set_size(egui::Vec2::from(crate::SMALLEST_SIZE));
    bench.harness.run();
    let window = bench.window();
    if let Some(path) = keep("window-8-at-its-smallest", &window) {
        println!("kerf-app picture: {}", path.display());
    }
}
