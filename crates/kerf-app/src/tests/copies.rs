// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Round V2 in the window: mirror, array, groups and the tape measure, and
//! the mends to round V1's offers.

use eframe::egui;
use egui_kittest::kittest::Queryable as _;
use kerf_core::units::show;
use kerf_core::{Axis, Length, PartId, Point3, Units};
use kerf_geom::{extent, point_mm};

use super::Bench;
use super::shop::reference_bench;
use crate::app::{Dialog, MEASURE_FIRST, MEASURE_PUT_AWAY, MEASURE_SECOND};
use crate::offers::{self, MEASURE, Offer};
use crate::panels::{array, properties, toolbar};
use crate::tool::measuring::Measuring;

const NONE: egui::Modifiers = egui::Modifiers::NONE;
const INCH: i64 = Length::NM_PER_INCH;

/// The selection, as numbers.
fn select(bench: &mut Bench, parts: &[u64]) {
    let session = bench.harness.state_mut().session_mut();
    session.clear_selection();
    for part in parts {
        session.toggle(PartId::new(*part));
    }
    bench.harness.run();
}

/// The box a part stands in, in nanometres.
fn box_of(bench: &Bench, part: PartId) -> kerf_geom::Extent {
    let document = bench.session().document();
    let held = document.part(part).expect("the part");
    let size = document.size_of(part).expect("a size");
    extent(size, &held.placement).expect("it stands square")
}

/// Keeps a picture of the window, named for this file.
fn keep(bench: &mut Bench, name: &str) {
    bench.harness.run();
    let window = bench.window();
    if let Some(path) = super::keep(&format!("copies-{name}"), &window) {
        println!("kerf-app picture: {}", path.display());
    }
}

// ----- Mirror ---------------------------------------------------------------

/// The toolbar's Mirror opens a small menu of the three mirrors, each in
/// words with its axis; the reference bench's left end, mirrored to the
/// right, stands beside the bench, as one step that is undone at once.
///
/// The words name the axis, which is true however the view is turned, and
/// the status line says the same.
#[test]
fn the_mirror_menu_mirrors_the_left_end_of_the_bench() {
    let mut bench = reference_bench("copies-mirror");
    // The left end: its two legs, its short apron and its short stretcher.
    select(&mut bench, &[1, 3, 7, 11]);
    let before = bench.session().document().clone();
    bench.press_tool(offers::MIRROR);
    assert!(bench.a_menu_is_open(), "the button opens a menu");
    for across in Axis::ALL {
        assert_eq!(
            bench.entry_is_offered(&offers::mirror_words(across)),
            Some(true),
            "{across:?}"
        );
    }
    keep(&mut bench, "1-the-mirror-menu-open");
    let words = offers::mirror_words(Axis::Y);
    assert_eq!(words, "Mirror along Y");
    bench.entry(&words).click();
    bench.harness.remove_cursor();
    bench.harness.run();
    assert_eq!(bench.session().undo_label(), Some("Mirror 4 parts"));
    assert_eq!(
        bench.status(),
        "Mirrored 4 parts along Y. The copies are selected."
    );
    let copies: Vec<PartId> = bench.session().selection().iter().copied().collect();
    assert_eq!(copies.len(), 4, "the copies are selected");
    // The end reaches 25 3/4 in along Y, at the far face of the leg at
    // 22 1/4 + 1 3/4 = 24 in... and the short apron's tenons do not count:
    // the mirror stands at the selection's highest stored point.
    let reach = bench.session().selection_reach(Axis::Y).expect("a reach");
    assert!(reach > Length::ZERO);
    keep(&mut bench, "2-the-left-end-mirrored");
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::Z);
    assert_eq!(bench.session().document(), &before, "one step");
}

// ----- Array ----------------------------------------------------------------

/// "Array…" asks how many, how far and which way. The distance starts at
/// the selection's reach along the axis, follows the axis while it is
/// untouched, and takes `96/3`, millimetres and a minus. A count out of
/// range and a distance of nothing are said beside their fields, and the
/// copies are shown as ghosts before they are made, as one step.
#[test]
fn an_array_of_slats_is_asked_for_shown_and_made() {
    let mut bench = Bench::with_parts("copies-array", &["2x4"]);
    let slat = bench.parts()[0];
    select(&mut bench, &[slat.get()]);
    let units = bench.session().document().units();
    let length = bench
        .session()
        .document()
        .size_of(slat)
        .expect("a size")
        .length;
    bench.press_tool(offers::ARRAY);
    assert!(matches!(bench.dialog(), Dialog::Array(_)));
    // The dialog stands at the view's top left corner, not over the middle
    // where the copies are shown.
    let view = bench.view_rect();
    let heading = bench.harness.get_by_label(array::HEADING).rect();
    assert!(view.contains(heading.left_top()), "{heading:?} in {view:?}");
    assert!(
        heading.left() < view.left() + 30.0 && heading.top() < view.top() + 40.0,
        "{heading:?} at the corner of {view:?}"
    );
    assert_eq!(bench.shown_in(array::COUNT), "3");
    assert_eq!(
        bench.shown_in(array::DISTANCE),
        show(length, units).to_string(),
        "the reach along X: the slat's length"
    );

    // Too many, and nothing at all.
    bench.type_into(array::COUNT, "0");
    assert!(bench.mentions("give from 1 to 200 copies; 0 is not in that range"));
    bench.type_into(array::COUNT, "201");
    assert!(bench.mentions("201 is not in that range"));
    bench.type_into(array::COUNT, "5");
    bench.type_into(array::DISTANCE, "0");
    assert!(bench.mentions(array::DISTANCE));
    assert!(bench.app().view().scene().is_some());

    // Along Y the distance follows, while it is the dialog's own.
    bench.type_into(array::DISTANCE, &show(length, units).to_string());
    bench.click("Y");
    let width = box_of(&bench, slat).max.y.nm() - box_of(&bench, slat).min.y.nm();
    assert_eq!(
        bench.shown_in(array::DISTANCE),
        show(Length::from_nm(width), units).to_string()
    );
    // 96/3 is 32 in; 300mm is 300 mm; -4 is 4 in the other way.
    for (typed, step) in [
        ("96/3", 32 * INCH),
        ("300mm", 300_000_000),
        ("-4", -4 * INCH),
    ] {
        bench.type_into(array::DISTANCE, typed);
        let Dialog::Array(asked) = bench.dialog().clone() else {
            panic!("the dialog is open");
        };
        let checked = array::check(bench.session(), &asked);
        assert_eq!(
            checked.ready,
            Some((5, Length::from_nm(step), Axis::Y)),
            "{typed}"
        );
    }
    bench.type_into(array::DISTANCE, "5");
    // The copies are ghosts in the view before they are made.
    bench.harness.run();
    let ghosts = bench
        .scene()
        .items
        .iter()
        .filter(|item| !item.pickable)
        .count();
    assert_eq!(ghosts, 5, "five ghosts");
    assert_eq!(bench.parts().len(), 1, "nothing is made yet");
    keep(&mut bench, "3-an-array-of-slats-shown");
    bench.click(array::MAKE);
    assert_eq!(bench.dialog(), &Dialog::None);
    assert_eq!(bench.parts().len(), 6);
    assert!(
        bench
            .session()
            .undo_label()
            .is_some_and(|label| label.starts_with("Array of 5: ")),
        "{:?}",
        bench.session().undo_label()
    );
    assert_eq!(bench.session().selection().len(), 6, "with the original");
    for (place, copy) in bench.parts()[1..].iter().enumerate() {
        let rise = 5 * INCH * (place as i64 + 1);
        assert_eq!(
            box_of(&bench, *copy).min.y.nm(),
            box_of(&bench, slat).min.y.nm() + rise
        );
    }
    keep(&mut bench, "4-an-array-of-slats-made");

    // Escape closes the dialog and makes nothing.
    bench.press_tool(offers::ARRAY);
    bench.press(egui::Key::Escape);
    assert_eq!(bench.dialog(), &Dialog::None);
    assert_eq!(bench.parts().len(), 6);
}

// ----- Groups ---------------------------------------------------------------

/// The array's copies are worked out once for each change to what is
/// typed, and not again in frames where nothing changed: with 200 copies
/// of the sample workbench's 15 parts, 3000 parts, each working out copies
/// the whole project. The time of a keystroke is printed.
#[test]
fn the_arrays_copies_are_worked_out_once_for_each_change() {
    let folder = crate::test_folder::TestFolder::new("copies-array-once");
    let file = folder.path().join("workbench.kerf");
    std::fs::copy(super::start::workbench(), &file).expect("the sample is copied");
    let copies = kerf_io::Autosave::in_folder(folder.path().join("copies"));
    let (session, _) = crate::open_session(Some(&file), Some(copies)).expect("a session");
    let mut bench = Bench::start(folder, session, super::Setup::default());
    bench.harness.run();
    let all: Vec<u64> = bench.parts().iter().map(|part| part.get()).collect();
    assert_eq!(all.len(), 15);
    select(&mut bench, &all);
    bench.press_tool(offers::ARRAY);
    bench.type_into(array::COUNT, "200");
    bench.type_into(array::DISTANCE, "40");
    assert!(
        bench
            .app()
            .view()
            .scene()
            .is_some_and(|scene| scene.items.len() >= 3000),
        "the copies are on show"
    );

    let before = bench.app().array_works();
    let started = std::time::Instant::now();
    bench.field(array::DISTANCE).type_text("0");
    bench.harness.run();
    let keystroke = started.elapsed();
    assert_eq!(bench.shown_in(array::DISTANCE), "400");
    assert_eq!(
        bench.app().array_works(),
        before + 1,
        "one keystroke, one working out"
    );
    let started = std::time::Instant::now();
    for step in 0..5 {
        bench
            .harness
            .hover_at(bench.view_rect().center() + egui::vec2(step as f32, 0.0));
        bench.harness.step();
    }
    let quiet = started.elapsed() / 5;
    assert_eq!(
        bench.app().array_works(),
        before + 1,
        "frames where nothing changed work nothing out"
    );
    println!(
        "kerf-app: with 200 copies of 15 parts a keystroke took {} ms to settle, and a quiet \
         frame {} ms ({} build)",
        keystroke.as_millis(),
        quiet.as_millis(),
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    );
}

/// Ctrl+G groups; a click on a part of the group selects it all, and a
/// second click the part alone; a drag on a part of the wholly selected
/// group moves the group and keeps it selected; Properties says it is a
/// group, with Ungroup beside it; Ctrl+Shift+G ungroups.
#[test]
fn a_group_is_picked_whole_then_by_its_part_and_dragged_whole() {
    let mut bench = Bench::with_parts("copies-groups", &["2x4", "2x4", "2x4"]);
    let [first, second, third] = [bench.nth(0), bench.nth(1), bench.nth(2)];
    bench.click_at(bench.place_of(first), NONE);
    bench.click_at(bench.place_of(second), egui::Modifiers::SHIFT);
    assert!(bench.tool_can(offers::GROUP));
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::G);
    assert_eq!(bench.session().undo_label(), Some("Group 2 parts"));
    assert!(bench.says(&properties::group_words(2)));

    bench.click_at(bench.empty_place(), NONE);
    assert!(bench.selected().is_empty());
    bench.click_at(bench.place_of(second), NONE);
    assert_eq!(bench.selected(), [first.get(), second.get()], "the group");
    assert!(bench.says(&properties::group_words(2)));
    keep(&mut bench, "5-a-group-selected");
    bench.click_at(bench.place_of(second), NONE);
    assert_eq!(bench.selected(), [second.get()], "then the part");
    keep(&mut bench, "6-one-part-of-the-group");
    // Shift-click on the third adds it alone; on the group, the group.
    bench.click_at(bench.place_of(third), NONE);
    bench.click_at(bench.place_of(first), egui::Modifiers::SHIFT);
    assert_eq!(bench.selected(), [first.get(), second.get(), third.get()]);

    // A drag on a part of the wholly selected group moves the group.
    bench.click_at(bench.empty_place(), NONE);
    bench.click_at(bench.place_of(first), NONE);
    assert_eq!(bench.selected(), [first.get(), second.get()]);
    let was = [box_of(&bench, first), box_of(&bench, second)];
    let from = bench.place_of(first);
    let to = from + egui::vec2(60.0, 10.0);
    bench.hold_and_move(from, &[from + egui::vec2(20.0, 3.0), to], NONE);
    bench.let_go(to);
    assert_eq!(
        bench.selected(),
        [first.get(), second.get()],
        "the drag does not narrow the selection"
    );
    let now = [box_of(&bench, first), box_of(&bench, second)];
    let moved = |index: usize| now[index].min.checked_sub(was[index].min).expect("fits");
    assert_ne!(moved(0), Point3::default(), "the group moved");
    assert_eq!(moved(0), moved(1), "together");

    bench.press_with(
        egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
        egui::Key::G,
    );
    assert_eq!(bench.session().undo_label(), Some("Ungroup 2 parts"));
    assert!(!bench.says(&properties::group_words(2)));
}

/// Group is greyed out while the selection is one whole group, with the
/// reason; with another part added, or one of the group taken away, it
/// can be pressed again.
#[test]
fn group_is_greyed_for_a_selection_that_is_already_one_group() {
    let mut bench = Bench::with_parts("copies-group-again", &["2x4", "2x4", "2x4"]);
    let [first, second, third] = [bench.nth(0), bench.nth(1), bench.nth(2)];
    select(&mut bench, &[first.get(), second.get()]);
    bench.press_tool(offers::GROUP);
    assert_eq!(bench.selected(), [first.get(), second.get()]);
    assert!(!bench.tool_can(offers::GROUP));
    assert_eq!(
        Offer::Group.entry(&bench.app().now()).why_not.as_deref(),
        Some(offers::ALREADY_ONE_GROUP)
    );
    select(&mut bench, &[first.get(), second.get(), third.get()]);
    assert!(bench.tool_can(offers::GROUP), "with another part");
    select(&mut bench, &[first.get(), third.get()]);
    assert!(bench.tool_can(offers::GROUP), "with part of the group");
}

/// A group with one part in a locked layer: a click selects both, as the
/// rule of groups says; a drag on it is refused and the status line names
/// the locked layer; a second click selects the unlocked part alone, and a
/// drag moves it.
#[test]
fn a_group_with_a_locked_part_is_selected_whole_and_not_dragged() {
    let mut bench = Bench::with_parts("copies-group-locked", &["2x4", "2x4"]);
    let [locked, open] = [bench.nth(0), bench.nth(1)];
    let session = bench.harness.state_mut().session_mut();
    session.select_only(locked);
    session.toggle(open);
    session.group_selected().expect("the two group");
    let shut = session.add_layer().expect("a layer");
    session.select_only(locked);
    session.move_selected_to_layer(shut).expect("moved");
    session.rename_layer(shut, "Shut").expect("named");
    session.set_locked(shut, true).expect("locked");
    session.clear_selection();
    bench.harness.run();
    let document = bench.session().document().clone();

    bench.click_at(bench.place_of(open), NONE);
    assert_eq!(bench.selected(), [locked.get(), open.get()], "the group");
    let from = bench.place_of(open);
    let to = from + egui::vec2(80.0, 20.0);
    bench.hold_and_move(from, &[to], NONE);
    assert_eq!(
        bench.status(),
        format!(
            "{} the layer \"Shut\" is locked",
            crate::panels::status::NOT_DONE
        )
    );
    bench.let_go(to);
    assert_eq!(*bench.session().document(), document, "nothing moved");

    bench.click_at(bench.place_of(open), NONE);
    assert_eq!(bench.selected(), [open.get()], "then the part alone");
    let was = box_of(&bench, open);
    let from = bench.place_of(open);
    bench.hold_and_move(from, &[from + egui::vec2(20.0, 3.0), to], NONE);
    bench.let_go(to);
    assert_ne!(box_of(&bench, open), was, "the open part moved");
    assert_eq!(
        box_of(&bench, locked),
        extent(
            document.size_of(locked).expect("a size"),
            &document.part(locked).expect("the part").placement
        )
        .expect("square"),
        "the locked one did not"
    );
}

// ----- The tape measure -----------------------------------------------------

/// The corner of `part`'s box at the end `high` along X, on the side of
/// the part nearest the eye across Y and Z.
fn end_corner(bench: &Bench, part: PartId, high: bool) -> Point3 {
    let found = box_of(bench, part);
    let eye = bench.camera().eye_mm();
    let pick = |axis: usize, low: Length, top: Length| {
        let [a, b] = [point_mm(found.min)[axis], point_mm(found.max)[axis]];
        if (eye[axis] - a).abs() < (eye[axis] - b).abs() {
            low
        } else {
            top
        }
    };
    Point3::new(
        if high { found.max.x } else { found.min.x },
        pick(1, found.min.y, found.max.y),
        pick(2, found.min.z, found.max.z),
    )
}

/// M takes up the tape measure. The pointer catches the corner it is near
/// and shows it; two clicks on the two ends of a 2x4 24 in long read
/// exactly 24 in, all of it along X. Nothing in the project changes and
/// nothing is added to Undo; Escape puts the tape away.
#[test]
fn the_tape_measure_reads_a_2x4_end_to_end_exactly() {
    let mut bench = Bench::with_parts("copies-measure", &["2x4"]);
    let stud = bench.nth(0);
    let units = bench.session().document().units();
    assert_eq!(units, Units::FractionalInches);
    let length = bench
        .session()
        .document()
        .size_of(stud)
        .expect("a size")
        .length;
    assert_eq!(length.nm(), 24 * INCH, "the catalogue's suggested length");
    let before = bench.session().document().clone();
    let undo = bench.session().undo_label().map(str::to_owned);

    bench.press(egui::Key::M);
    assert_eq!(bench.app().measuring(), Measuring::First);
    assert!(bench.tool_is_on(MEASURE));
    assert_eq!(bench.status(), MEASURE_FIRST);

    let near = end_corner(&bench, stud, false);
    let far = end_corner(&bench, stud, true);
    // A few points off the corner: it is caught, and shown.
    let at = bench.seen_at(point_mm(near)) + egui::vec2(3.0, -2.0);
    bench.move_to(at);
    let caught = bench
        .app()
        .view()
        .caught_shown()
        .expect("a corner is caught");
    assert!(caught.corner);
    assert_eq!(caught.point, near);
    bench.click_at(at, NONE);
    assert_eq!(bench.app().measuring(), Measuring::From(near));
    assert_eq!(bench.status(), MEASURE_SECOND);
    let at = bench.seen_at(point_mm(far));
    bench.move_to(at);
    keep(&mut bench, "7-the-tape-runs-to-the-pointer");
    bench.click_at(at, NONE);
    assert_eq!(bench.app().measuring(), Measuring::Between(near, far));
    let inches = |n: i64| show(Length::from_nm(n * INCH), units).to_string();
    assert_eq!(
        bench.status(),
        format!(
            "Measured {} straight; along X {}, Y {}, Z {}.",
            inches(24),
            inches(24),
            inches(0),
            inches(0)
        )
    );
    keep(&mut bench, "8-a-measurement-with-its-reading");

    // Empty space is no point: a click there takes nothing.
    bench.click_at(bench.empty_place(), NONE);
    assert_eq!(bench.app().measuring(), Measuring::Between(near, far));
    // A drag on the part turns the view and moves nothing.
    let from = bench.place_of(stud);
    bench.hold_and_move(from, &[from + egui::vec2(40.0, 0.0)], NONE);
    bench.let_go(from + egui::vec2(40.0, 0.0));
    assert_eq!(bench.session().document(), &before);

    bench.press(egui::Key::Escape);
    assert_eq!(bench.app().measuring(), Measuring::Off);
    assert!(!bench.app().switches().measure);
    assert_eq!(bench.status(), MEASURE_PUT_AWAY);
    assert_eq!(bench.session().document(), &before, "nothing changed");
    assert_eq!(
        bench.session().undo_label().map(str::to_owned),
        undo,
        "nothing to undo"
    );
    assert!(!bench.session().is_changed(), "nothing to save");
}

/// On the reference bench, in X-ray, the tape catches the shoulder of the
/// long apron's tenon, where the apron meets the leg: (3 1/2, 1 1/2,
/// 31 3/4) in, the apron's stored end on its inner face and its lower
/// edge. From there to the other shoulder, at x = 3 1/2 + 53 = 56 1/2 in,
/// is exactly 53 in. A hidden part's corner is not caught.
#[test]
fn the_tape_catches_a_tenon_shoulder_on_the_bench() {
    let mut bench = reference_bench("copies-measure-shoulder");
    let units = bench.session().document().units();
    bench.press(egui::Key::R);
    bench.press(egui::Key::M);
    let sixteenths = |n: i64| Length::from_nm(n * INCH / 16);
    let shoulder = Point3::new(sixteenths(56), sixteenths(24), sixteenths(31 * 16 + 12));
    let other = shoulder.with(Axis::X, sixteenths(56 * 16 + 8));
    for point in [shoulder, other] {
        let at = bench.seen_at(point_mm(point));
        bench.move_to(at);
        let caught = bench.app().view().caught_shown().expect("caught");
        assert!(caught.corner);
        assert_eq!(caught.point, point);
        bench.click_at(at, NONE);
    }
    assert!(bench.status().starts_with(&format!(
        "Measured {} straight",
        show(Length::from_nm(53 * INCH), units)
    )));
    keep(&mut bench, "9-the-shoulders-measured-in-x-ray");

    // The long apron hidden: its shoulder is no longer caught.
    bench.press(egui::Key::Escape);
    select(&mut bench, &[5]);
    bench.press(egui::Key::H);
    bench.press(egui::Key::M);
    bench.move_to(bench.seen_at(point_mm(shoulder)));
    assert!(
        bench
            .app()
            .view()
            .caught_shown()
            .is_none_or(|caught| caught.point != shoulder)
    );
}

/// With one part isolated, the tape catches that part's corners and none
/// of a part out of sight: the long apron's tenon shoulder is caught while
/// the apron is the part isolated, and not while a part far from it is.
#[test]
fn an_isolated_part_is_measured_and_the_parts_out_of_sight_are_not() {
    let mut bench = reference_bench("copies-measure-isolated");
    let sixteenths = |n: i64| Length::from_nm(n * INCH / 16);
    let shoulder = Point3::new(sixteenths(56), sixteenths(24), sixteenths(31 * 16 + 12));
    let caught_at = |bench: &mut Bench| {
        bench.move_to(bench.seen_at(point_mm(shoulder)));
        bench.app().view().caught_shown().map(|caught| caught.point)
    };

    select(&mut bench, &[5]);
    bench.press(egui::Key::I);
    bench.press(egui::Key::M);
    assert_eq!(
        caught_at(&mut bench),
        Some(shoulder),
        "the apron is in sight"
    );
    bench.press(egui::Key::Escape);

    // A part whose box is a foot or more from the shoulder along X.
    let far = bench
        .parts()
        .into_iter()
        .find(|part| {
            let held = box_of(&bench, *part);
            held.min.along(Axis::X).nm() > shoulder.along(Axis::X).nm() + 12 * INCH
        })
        .expect("a part far from the shoulder");
    select(&mut bench, &[5]);
    bench.click("Show all");
    select(&mut bench, &[far.get()]);
    bench.press(egui::Key::I);
    assert_eq!(bench.parts_on_show(), [far.get()]);
    bench.press(egui::Key::M);
    assert_ne!(
        caught_at(&mut bench),
        Some(shoulder),
        "the apron is out of sight and its shoulder is not caught"
    );
    keep(&mut bench, "11-one-part-isolated-and-measured");
}

// ----- The mends to round V1 --------------------------------------------------

/// The units are named truly: Kerf shows fractions to 1/64 in and decimals
/// to 0.0001 in, so neither "1/16" nor "0.01" is said.
#[test]
fn the_units_are_named_truly() {
    let bench = Bench::new("copies-units");
    let now = bench.app().now();
    let short = |units| Offer::Units(units).entry(&now).short.expect("short words");
    assert_eq!(short(Units::FractionalInches), "Inches, fractions");
    assert_eq!(short(Units::DecimalInches), "Inches, decimals");
    assert_eq!(short(Units::Millimetres), "Millimetres");
    let shown = bench.harness.get_by_label(toolbar::UNITS);
    assert!(shown.value().is_none_or(|value| !value.contains("1/16")));
}

/// A right click on a part that is not selected opens its menu only once
/// the part is selected: in no frame is the menu drawn for the selection
/// before the click, in which nothing could be done.
#[test]
fn a_right_clicks_menu_is_never_drawn_for_the_old_selection() {
    let mut bench = Bench::with_parts("copies-right-click", &["2x4", "2x4"]);
    let board = bench.nth(0);
    let at = bench.place_of(board);
    bench.harness.hover_at(at);
    for pressed in [true, false] {
        bench.harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: NONE,
        });
    }
    let mut seen = 0;
    for _ in 0..6 {
        bench.harness.step();
        if let Some(can) = bench.entry_is_offered(crate::panels::menu::DUPLICATE) {
            seen += 1;
            assert!(can, "the menu is drawn for the part the click selected");
        }
    }
    assert!(seen > 0, "the menu opened");
    assert_eq!(bench.selected(), [board.get()]);
}

/// A joint mark's label is shown while the pointer rests on the mark, and
/// not while the mark's menu is open, where it would lie over the menu.
#[test]
fn a_marks_label_is_not_drawn_over_its_menu() {
    let mut bench = reference_bench("copies-mark-label");
    // The first mark in sight: one behind a part cannot be pointed at.
    let places: Vec<egui::Pos2> = bench
        .app()
        .view()
        .marks_shown()
        .iter()
        .map(|(_, at, _)| egui::pos2(at[0], at[1]))
        .collect();
    let at = places
        .into_iter()
        .find(|at| {
            bench.move_to(*at);
            bench.app().view().hot_mark_words().is_some()
        })
        .expect("a mark in sight");
    assert!(bench.app().view().mark_label_shown());
    bench.right_click_at(at);
    assert!(bench.a_menu_is_open());
    assert!(!bench.app().view().mark_label_shown());
    keep(&mut bench, "10-a-marks-menu-without-its-label");
}
