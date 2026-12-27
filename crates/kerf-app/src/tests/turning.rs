// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Turning the selected parts and copying them, from the properties panel,
//! the Edit menu and the keyboard.
//!
//! No size of any stock is written here. A 2x4's width `W`, its thickness
//! `T` and the length `L` it comes at are read from the catalogue.

use eframe::egui;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use kerf_core::{Angle, Axis, Length, Orientation, Part, PartId, Point3, Stock, StockId};
use kerf_geom::{Extent, extent, middle, overlaps, turned_about};

use super::{Bench, keep};
use crate::panels::status::NOT_DONE;
use crate::panels::{menu, properties};

pub(super) const NONE: egui::Modifiers = egui::Modifiers::NONE;
pub(super) const SHIFT: egui::Modifiers = egui::Modifiers::SHIFT;
pub(super) const CTRL: egui::Modifiers = egui::Modifiers::COMMAND;
pub(super) const CTRL_SHIFT: egui::Modifiers =
    egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT);

/// Keeps a picture of the whole window as it now is.
pub(super) fn picture(bench: &mut Bench, name: &str) {
    let window = bench.window();
    if let Some(path) = keep(&format!("tools-{name}"), &window) {
        println!("kerf-app picture: {}", path.display());
    }
}

/// A stock as the catalogue holds it.
pub(super) fn stock(bench: &Bench, key: &str) -> Stock {
    bench
        .session()
        .catalog()
        .stock(&StockId::new(key))
        .unwrap_or_else(|| panic!("the catalogue has {key}"))
        .clone()
}

/// The width, the thickness and the length the catalogue gives a 2x4.
pub(super) fn two_by_four(bench: &Bench) -> (Length, Length, Length) {
    let stud = stock(bench, "2x4");
    (
        stud.width.fixed().expect("a 2x4 comes at one width"),
        stud.thickness.fixed().expect("and at one thickness"),
        stud.suggested_length,
    )
}

pub(super) fn part(bench: &Bench, id: PartId) -> Part {
    bench
        .session()
        .document()
        .part(id)
        .unwrap_or_else(|| panic!("{id} is in the project"))
        .clone()
}

/// The box a part takes up.
pub(super) fn box_of(bench: &Bench, id: PartId) -> Extent {
    let document = bench.session().document();
    let size = document.size_of(id).expect("the part has a size");
    extent(size, &part(bench, id).placement).expect("the part stands square")
}

pub(super) fn nm(length: i64) -> Length {
    Length::from_nm(length)
}

/// The app with parts of these stocks, the first of them selected by a
/// click in the view.
pub(super) fn with_one_selected(test: &str, stock: &'static [&'static str]) -> (Bench, PartId) {
    let mut bench = Bench::with_parts(test, stock);
    let part_id = bench.parts()[0];
    bench.click_at(bench.place_of(part_id), NONE);
    assert_eq!(bench.selected(), [part_id.get()]);
    bench.harness.remove_cursor();
    bench.harness.run();
    (bench, part_id)
}

/// The quarter-turn keys and buttons: four turns about an axis bring a
/// part back exactly, and a part on the ground stays on the ground after
/// each.
#[test]
fn quarter_turns_by_key_and_by_button_come_back_after_four_and_stay_on_the_ground() {
    let (mut bench, part_id) = with_one_selected("tools-quarter-turns", &["2x4"]);
    let (width, thickness, _) = two_by_four(&bench);
    let start = part(&bench, part_id).placement;
    let document = bench.session().document().clone();
    assert_eq!(box_of(&bench, part_id).max.z, thickness);

    // The X key: a quarter turn about X stands the board on edge.
    bench.press(egui::Key::X);
    assert_eq!(bench.status(), "Turned a quarter turn about X.");
    let on_edge = box_of(&bench, part_id);
    assert_eq!((on_edge.min.z, on_edge.max.z), (Length::ZERO, width));
    picture(
        &mut bench,
        "6-a-part-after-a-quarter-turn-and-the-turn-controls",
    );
    // Shift and the key turn it back.
    bench.press_with(SHIFT, egui::Key::X);
    assert_eq!(bench.status(), "Turned a quarter turn back about X.");
    assert_eq!(part(&bench, part_id).placement, start);

    for (about, key) in [
        (Axis::X, egui::Key::X),
        (Axis::Y, egui::Key::Y),
        (Axis::Z, egui::Key::Z),
    ] {
        for turn in 1..=4 {
            bench.press(key);
            assert_eq!(
                box_of(&bench, part_id).min.z,
                Length::ZERO,
                "{about:?} {turn}"
            );
            assert_eq!(part(&bench, part_id).placement == start, turn == 4);
        }
        for turn in 1..=4 {
            bench.click(&properties::quarter_turn_button(about, true));
            assert_eq!(
                box_of(&bench, part_id).min.z,
                Length::ZERO,
                "{about:?} {turn}"
            );
            assert_eq!(part(&bench, part_id).placement == start, turn == 4);
        }
        bench.click(&properties::quarter_turn_button(about, false));
        assert_ne!(part(&bench, part_id).placement, start);
        bench.press_with(CTRL, egui::Key::Z);
        assert_eq!(part(&bench, part_id).placement, start, "a turn is one step");
    }
    assert_eq!(bench.selected(), [part_id.get()]);

    // With nothing selected the key says so and changes nothing.
    bench.press(egui::Key::Escape);
    assert_eq!(bench.selected(), Vec::<u64>::new());
    let steps = bench.session().revision();
    bench.press(egui::Key::Z);
    assert!(bench.app().status().is_refusal(), "{}", bench.status());
    assert_eq!(bench.session().revision(), steps);
    assert_eq!(
        bench.session().document().parts(),
        document.parts(),
        "the parts are as they were"
    );
}

/// A turn by a typed angle is the one the model predicts, an angle that
/// cannot be read changes nothing and says why, and Square up returns the
/// part to the facing it had.
#[test]
fn a_typed_angle_turns_as_the_model_says_and_square_up_returns_to_the_facing() {
    let (mut bench, part_id) = with_one_selected("tools-turn-angle", &["2x4"]);
    let before = part(&bench, part_id).placement;
    let size = bench.session().document().size_of(part_id).expect("a size");
    let steps = bench.session().revision();
    assert!(
        bench
            .harness
            .get_by_label(properties::SQUARE_UP)
            .accesskit_node()
            .is_disabled(),
        "a part that stands square has nothing to square up"
    );

    // An angle that cannot be read.
    bench.type_into(properties::ANGLE, "thirty");
    bench.click(properties::TURN_BY_ANGLE);
    assert_eq!(bench.session().revision(), steps);
    assert!(bench.mentions(crate::fields::NOT_CHANGED));

    // 30 degrees about Z.
    bench.type_into(properties::ANGLE, "30");
    bench.click(&properties::about_choice(Axis::X));
    bench.click(&properties::about_choice(Axis::Z));
    bench.click(properties::TURN_BY_ANGLE);
    let thirty = Angle::from_degrees(30);
    let turned = part(&bench, part_id).placement;
    assert_eq!(
        turned,
        turned_about(&before, Axis::Z, thirty, middle(size, &before)).expect("it fits")
    );
    assert_eq!(
        turned.orientation,
        before.orientation.clone().turned(Axis::Z, thirty)
    );
    assert_eq!(bench.status(), "Turned 30\u{b0} about Z.");
    assert!(!bench.mentions(crate::fields::NOT_CHANGED));
    picture(&mut bench, "7-a-part-at-a-free-angle");

    // Enter in the field turns too: 12.5 degrees more, about X.
    bench.click(&properties::about_choice(Axis::X));
    bench.enter(properties::ANGLE, "12.5");
    let twice = part(&bench, part_id).placement;
    assert_eq!(
        twice.orientation,
        turned
            .orientation
            .clone()
            .turned(Axis::X, Angle::from_microdegrees(12_500_000))
    );

    // Square up: the facing it had before the two turns, standing square.
    bench.click(properties::SQUARE_UP);
    let squared = part(&bench, part_id).placement;
    assert_eq!(
        squared.orientation,
        Orientation::from_square(before.orientation.square())
    );
    assert_eq!(squared.orientation, before.orientation);
    assert_eq!(bench.status(), "Squared the part up.");
    assert_eq!(bench.session().undo_label(), Some("Square up"));
}

/// Duplicate, from the keyboard and from the Edit menu: the copy is the
/// part again with another number, beside it and clear of everything, and
/// it is selected. One undo removes it.
///
/// By hand, with W the width of a 2x4 and g the gap: the part lies at
/// Y = 0 .. W, so its copy starts one gap beyond, at W + g.
#[test]
fn duplicate_copies_the_selection_beside_it_as_one_step() {
    let (mut bench, part_id) = with_one_selected("tools-duplicate", &["2x4"]);
    let (width, _, _) = two_by_four(&bench);
    let document = bench.session().document().clone();
    let original = part(&bench, part_id);

    bench.press_with(CTRL, egui::Key::D);
    let copy_id = PartId::new(2);
    assert_eq!(bench.parts(), [part_id, copy_id]);
    assert_eq!(bench.selected(), [2], "the copy is selected");
    let copy = part(&bench, copy_id);
    let gap = box_of(&bench, copy_id).min.y.nm() - width.nm();
    assert_eq!(
        gap,
        crate::session::place::gap(bench.session().document().units()).nm()
    );
    let mut expected = original.clone();
    expected.id = copy_id;
    expected.placement = original
        .placement
        .moved_by(Point3::new(nm(0), nm(width.nm() + gap), nm(0)))
        .expect("it fits");
    assert_eq!(copy, expected);
    assert!(!overlaps(box_of(&bench, part_id), box_of(&bench, copy_id)));
    assert_eq!(
        bench.status(),
        "Made a copy beside the part. The copy is selected."
    );

    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(*bench.session().document(), document, "one undo removes it");

    // From the menu, with both parts of a pair selected.
    bench.press_with(CTRL_SHIFT, egui::Key::Z);
    bench.press_with(CTRL, egui::Key::A);
    let pair = bench.session().document().clone();
    bench.choose("Edit", menu::DUPLICATE);
    assert_eq!(bench.parts().len(), 4);
    assert_eq!(bench.selected(), [3, 4]);
    let all = bench.parts();
    for one in &all {
        for other in all.iter().filter(|other| *other > one) {
            assert!(
                !overlaps(box_of(&bench, *one), box_of(&bench, *other)),
                "{one} and {other}"
            );
        }
    }
    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(*bench.session().document(), pair, "one undo removes both");

    // With nothing selected the entry is not offered.
    bench.press(egui::Key::Escape);
    bench.click("Edit");
    assert_eq!(bench.entry_is_offered(menu::DUPLICATE), Some(false));
    bench.close_menu();
}

/// A part in a locked layer can be selected and looked at, and nothing
/// about it can be changed: the panel says that the layer is locked, its
/// fields and its buttons are shown and take nothing, and the keys that
/// turn and copy are refused in the model's words.
#[test]
fn a_part_in_a_locked_layer_shows_its_properties_and_takes_no_turn() {
    let (mut bench, part_id) = with_one_selected("tools-turn-locked", &["2x4"]);
    let layer = bench.session().current_layer();
    bench
        .harness
        .state_mut()
        .session_mut()
        .set_locked(layer, true)
        .expect("the layer locks");
    bench.harness.run();
    let document = bench.session().document().clone();
    assert_eq!(bench.selected(), [part_id.get()], "it is still selected");

    assert!(bench.says(properties::LOCKED_ONE));
    for field in [properties::LENGTH, properties::ANGLE] {
        assert!(
            bench.field(field).accesskit_node().is_disabled(),
            "{field} takes nothing"
        );
    }
    for button in [
        properties::quarter_turn_button(Axis::Z, false),
        properties::TURN_BY_ANGLE.to_owned(),
    ] {
        assert!(
            bench
                .harness
                .get_by_label(&button)
                .accesskit_node()
                .is_disabled(),
            "{button} takes nothing"
        );
    }

    let locked = format!("{NOT_DONE} the layer \"Layer 1\" is locked");
    bench.press(egui::Key::Z);
    assert_eq!(bench.status(), locked);
    bench.press_with(CTRL, egui::Key::D);
    assert_eq!(bench.status(), locked);
    assert_eq!(*bench.session().document(), document);
    picture(&mut bench, "6b-a-part-in-a-locked-layer");
}
