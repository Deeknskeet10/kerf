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
use egui_kittest::kittest::Queryable as _;
use kerf_core::{Units, units};

use super::{Bench, keep};
use crate::app::Dialog;
use crate::dialogs::{DISCARD, UNSAVED_HEADING};
use crate::fields::NOT_CHANGED;
use crate::files::in_app::{OPEN_HEADING, SAVE_HEADING};
use crate::panels::{layers, library, menu, properties};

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

/// The window at the smallest size it may be given, 960 by 600 points: the
/// two panels and the view all have room. What a hand needs in each panel
/// is whole, inside the window and clear of the view, and the view is left
/// a useful share.
///
/// By hand: the library opens 300 points wide and the properties and
/// layers 340, so the view is left 960 - 300 - 340 = 320 points across.
/// The menu bar, the status line and the row of tabs over the middle are a
/// line each, of no more than 30 points. The toolbar under the menu bar is
/// a row of 28-point buttons in a panel with 2 points above and below:
/// 32 points. So the view is at least 600 - 90 - 32 = 478 points tall,
/// 32 less than the 510 it had before the toolbar. The layers open 220
/// points tall at the foot of their panel, which leaves the properties at
/// least 600 - 60 - 32 - 220 = 288 points: room for a part's name, stock,
/// wood, layer and three sizes at a line each.
#[test]
fn the_window_at_its_smallest() {
    let mut bench = Bench::with_parts("gallery-small", &["2x4", "plywood-3/4"]);
    bench.press(egui::Key::PageDown);
    let smallest = egui::Vec2::from(crate::SMALLEST_SIZE);
    assert_eq!(smallest, egui::vec2(960.0, 600.0));
    bench.harness.set_size(smallest);
    bench.harness.run();
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, smallest);
    let picture = bench.window();
    assert_eq!((picture.width, picture.height), (960, 600));
    if let Some(path) = keep("window-8-at-its-smallest", &picture) {
        println!("kerf-app picture: {}", path.display());
    }

    let view = bench.view_rect();
    assert!(window.contains_rect(view), "{view:?}");
    assert!((view.width() - 320.0).abs() <= 1.0, "{view:?}");
    let toolbar = bench.tool("Frame all").rect();
    assert_eq!(
        toolbar.height(),
        crate::panels::toolbar::BUTTON,
        "{toolbar:?}"
    );
    assert!(view.height() >= 510.0 - 32.0, "{view:?}");

    let layer = bench.session().document().layers()[0].clone();
    let stud = bench
        .session()
        .catalog()
        .all_stock()
        .first()
        .expect("the library has stock")
        .clone();
    let named = |name: &str| bench.harness.get_by_label(name).rect();
    let field = |name: &str| bench.field(name).rect();

    // The menus, and the library to the left of the view.
    for menu in ["File", "Edit", "View", menu::PROJECT] {
        assert!(window.contains_rect(named(menu)), "{menu}");
    }
    for (what, rect) in [
        ("the search field", field(library::SEARCH_FIELD)),
        (
            "a row's Add button",
            named(&library::add_button_name(&stud)),
        ),
    ] {
        assert!(window.contains_rect(rect), "{what}: {rect:?}");
        assert!(rect.right() <= view.left(), "{what} is clear of the view");
    }

    // The layers at the foot of the right panel, each of the first layer's
    // controls whole and none over another.
    let layers_top = named(layers::ADD).top();
    let block = [
        field(&layers::name_field(&layer)),
        named(&layers::button(&layer, "Up")),
        named(&layers::button(&layer, "Down")),
        named(&layers::way_choice(&layer, "Shown")),
        named(&layers::way_choice(&layer, "Ghost")),
        named(&layers::way_choice(&layer, "Hidden")),
        named(&layers::lock(&layer)),
        named(&layers::current_mark(&layer)),
        named(&layers::button(&layer, layers::SELECT_PARTS)),
        named(&layers::button(&layer, "Remove")),
    ];
    for (place, rect) in block.iter().enumerate() {
        assert!(window.contains_rect(*rect), "{rect:?}");
        assert!(rect.left() >= view.right(), "{rect:?} is clear of the view");
        assert!(rect.top() >= layers_top, "{rect:?} is in the layers");
        for other in &block[place + 1..] {
            assert!(
                !rect.shrink(0.5).intersects(other.shrink(0.5)),
                "{rect:?} is drawn over {other:?}"
            );
        }
    }

    // The properties above them: the part's name and its three sizes are in
    // sight, over the layers, and wide enough to read a size in.
    for name in [
        properties::NAME,
        properties::LENGTH,
        properties::WIDTH,
        properties::THICKNESS,
    ] {
        let rect = field(name);
        assert!(window.contains_rect(rect), "{name}: {rect:?}");
        assert!(rect.left() >= view.right(), "{name} is clear of the view");
        assert!(rect.bottom() <= layers_top, "{name} is over the layers");
        assert!(rect.width() >= 90.0, "{name}: {rect:?}");
    }
}

/// The right panel dragged to the narrowest it goes. The last line of a
/// layer's block has no room there for its mark and its two buttons, and
/// the buttons go on a line of their own: none is drawn over another, and
/// all stay inside the panel.
#[test]
fn the_layers_in_a_panel_at_its_narrowest() {
    let mut bench = Bench::with_parts("gallery-narrow", &["2x4"]);
    let layer = bench.session().document().layers()[0].clone();
    let last_line = |bench: &Bench| {
        let named = |name: &str| bench.harness.get_by_label(name).rect();
        [
            named(&layers::current_mark(&layer)),
            named(&layers::button(&layer, layers::SELECT_PARTS)),
            named(&layers::button(&layer, "Remove")),
        ]
    };
    // As the app opens: one line.
    let [mark, select, remove] = last_line(&bench);
    assert!(mark.right() <= select.left() && select.right() <= remove.left());
    assert!(mark.center().y > select.top() && mark.center().y < select.bottom());

    // The edge between the view and the panel, dragged well past where the
    // panel stops.
    let edge = bench.view_rect().right_center();
    let wide = 1280.0 - edge.x;
    // A frame for each, as a hand gives them: over the edge, down, along,
    // up.
    let grab = edge + egui::vec2(1.0, 0.0);
    let to = edge + egui::vec2(120.0, 0.0);
    bench.harness.hover_at(grab);
    bench.harness.step();
    bench.harness.drag_at(grab);
    bench.harness.step();
    bench.harness.hover_at(to);
    bench.harness.step();
    bench.harness.drop_at(to);
    bench.harness.step();
    bench.harness.remove_cursor();
    bench.harness.run();
    let narrow = 1280.0 - bench.view_rect().right();
    assert!(
        narrow < wide - 20.0,
        "the panel is {narrow} wide, from {wide}"
    );
    picture(&mut bench, "8b-the-layers-in-a-panel-at-its-narrowest");

    let view = bench.view_rect();
    let [mark, select, remove] = last_line(&bench);
    for rect in [mark, select, remove] {
        assert!(
            rect.left() >= view.right() && rect.right() <= 1280.0,
            "{rect:?}"
        );
    }
    assert!(
        select.right() <= remove.left(),
        "the two buttons side by side"
    );
    assert!(
        select.top() >= mark.bottom() && remove.top() >= mark.bottom(),
        "and under the mark: {mark:?}, {select:?}, {remove:?}"
    );
}
