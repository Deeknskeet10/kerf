// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sheet goods: a sheet is made to a thickness somewhere between two
//! limits, and the one in the shop has to be measured.
//!
//! The limits of a stock are read from the catalogue or from the project
//! and never written here. A thickness the test types is one of its own,
//! as a woodworker's reading off a caliper would be.

use eframe::egui;
use egui_kittest::kittest::Queryable as _;
use kerf_core::units::show;
use kerf_core::{Axis, Dimension, Length, PartId, Side, Sizing, Units};
use kerf_geom::{contact, overlaps};

use super::turning::{CTRL, NONE, box_of, part, stock};
use super::{Bench, keep};
use crate::panels::{library, menu, properties};

/// Keeps a picture of the whole window as it now is, for the eye: the
/// pictures the reviews of the first milestone asked for.
pub(super) fn picture(bench: &mut Bench, name: &str) {
    let window = bench.window();
    if let Some(path) = keep(&format!("review-{name}"), &window) {
        println!("kerf-app picture: {}", path.display());
    }
}

/// The parts of the project with this name.
fn named(bench: &Bench, name: &str) -> Vec<PartId> {
    bench
        .parts()
        .into_iter()
        .filter(|id| part(bench, *id).name == name)
        .collect()
}

/// The sample workbench's top is a sheet of 3/4 plywood lying on four legs.
/// It is given the thickness it measures, 3/4 in, in the properties panel.
/// It stays on the legs, and grows upward.
///
/// By hand, in nanometres, of which an inch has 25,400,000:
///
/// - The four legs are 35 1/4 in long and stand on the ground, so their
///   upper ends are at 35.25 x 25,400,000 = 895,350,000.
/// - The top lies on them, so its underside is at 895,350,000. It is drawn
///   at the least its stock is made at, which the project gives: its upper
///   face is at 895,350,000 + least.
/// - 3/4 in is 0.75 x 25,400,000 = 19,050,000, which is more than the
///   least. The underside stays at 895,350,000, which the panel writes as
///   35 1/4", and the upper face is 3/4 in above it, at 895,350,000 +
///   19,050,000 = 914,400,000. That is 36 in exactly: 36 x 25,400,000.
/// - Grown about its middle instead, the sheet would reach down to
///   895,350,000 - (19,050,000 - least) / 2, into the legs.
/// - A sheet's thickness runs upward here, so nothing changes across the
///   floor.
#[test]
fn the_workbench_top_given_the_thickness_it_measures_stays_on_its_legs() {
    const LEGS_END: i64 = 895_350_000;
    const MEASURED: i64 = 19_050_000;
    const UPPER_FACE: i64 = 914_400_000;

    let mut bench = Bench::with_workbench("sheet-workbench-top");
    let before = bench.session().document().clone();
    let [top] = named(&bench, "Top")[..] else {
        panic!("the workbench has one top");
    };
    let legs = named(&bench, "Leg");
    assert_eq!(legs.len(), 4);
    for leg in &legs {
        assert_eq!(box_of(&bench, *leg).max.z.nm(), LEGS_END);
    }
    let plywood = before
        .stock(&part(&bench, top).stock)
        .expect("the top's stock");
    let Dimension::Range { least, most } = plywood.thickness else {
        panic!("a sheet comes within a range of thickness");
    };
    assert!(least.nm() < MEASURED && MEASURED <= most.nm());
    let was = box_of(&bench, top);
    assert_eq!(was.min.z.nm(), LEGS_END);
    assert_eq!(was.max.z.nm(), LEGS_END + least.nm());

    bench.click_at(bench.place_of(top), NONE);
    assert_eq!(bench.selected(), [top.get()]);
    bench.harness.remove_cursor();
    bench.enter(properties::THICKNESS, "3/4");
    assert_eq!(bench.status(), "Changed the thickness.");
    assert_eq!(
        part(&bench, top).thickness,
        Sizing::Own(Length::from_nm(MEASURED))
    );

    let now = box_of(&bench, top);
    assert_eq!(now.min, was.min, "its lowest corner is where it was");
    assert_eq!(now.min.z.nm(), LEGS_END, "the underside is at 35 1/4 in");
    assert_eq!(
        now.max.z.nm(),
        UPPER_FACE,
        "the upper face is 3/4 in higher"
    );
    assert_eq!((now.max.x, now.max.y), (was.max.x, was.max.y));
    for other in bench.parts().into_iter().filter(|id| *id != top) {
        assert!(
            !overlaps(now, box_of(&bench, other)),
            "the top is in none of {}",
            part(&bench, other).name
        );
    }
    for leg in &legs {
        assert_eq!(
            contact(box_of(&bench, *leg), now).map(|touch| touch.axis),
            Some(Axis::Z),
            "the top lies on the leg"
        );
    }
    let (_, z_field) = properties::POSITION[2];
    assert_eq!(bench.shown_in(z_field), "35 1/4\"");
    assert_eq!(bench.shown_in(properties::THICKNESS), "3/4\"");
    picture(&mut bench, "6-the-workbench-with-its-top-at-three-quarters");

    // The size and the move that keeps the sheet on the legs are one step.
    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(*bench.session().document(), before, "one step to undo");
    bench.press_with(CTRL, egui::Key::Y);
    assert_eq!(box_of(&bench, top), now);

    // The way back to the sheet as the catalogue gives it: the underside
    // stays again, and the project is as it was opened.
    bench.click(&properties::stock_size_button(Side::Thickness));
    assert_eq!(box_of(&bench, top), was);
    assert_eq!(*bench.session().document(), before);
}

/// What the panel says under the thickness of a part cut from this sheet,
/// by the rule: whether the thickness was typed, and then the library's
/// advice, with the two ends the catalogue gives written in `units`.
fn note(bench: &Bench, typed: bool, units: Units) -> String {
    let sheet = stock(bench, "plywood-3/4");
    let Dimension::Range { least, most } = sheet.thickness else {
        panic!("a sheet comes within a range of thickness");
    };
    let which = if typed {
        "This thickness is the one you typed."
    } else {
        "This thickness is the thinnest made, not one you typed."
    };
    format!(
        "{which} Sheets sold as 3/4 plywood measure from {} to {} thick. Kerf draws the thinnest \
         until a thickness is typed. Before you cut a groove for a sheet, read its stamp, \
         measure the sheet, and type its thickness for the part.",
        show(least, units),
        show(most, units)
    )
}

/// The properties of a part cut from a sheet say what such sheets measure,
/// in the project's units, that the thickness shown is the thinnest made
/// until one is typed, and to measure the sheet before a groove is cut for
/// it. Once a thickness is typed the panel says that it was.
///
/// By hand: 3/4 in is 0.75 x 25,400,000 = 19,050,000 nm, which is 19.05 mm.
/// The session's own test checks that it is inside what the catalogue gives
/// for the sheet, so nothing is said about planing.
#[test]
fn a_plywood_part_says_what_its_sheet_measures_and_whether_its_thickness_was_typed() {
    let mut bench = Bench::new("sheet-properties");
    bench.add("plywood-3/4");
    let [id] = bench.parts()[..] else {
        panic!("one part");
    };
    assert_eq!(bench.selected(), [id.get()]);
    assert_eq!(part(&bench, id).thickness, Sizing::Stock);
    let way_back = properties::stock_size_button(Side::Thickness);

    let inches = Units::FractionalInches;
    assert!(bench.says(&note(&bench, false, inches)), "as it comes");
    assert!(bench.says("the thinnest made"));
    assert!(!bench.says("as the stock comes"), "that is a 2x4's word");
    assert!(
        bench.harness.query_by_label(&way_back).is_none(),
        "there is no way back from the sheet as it comes"
    );
    picture(&mut bench, "2-a-plywood-part-as-its-sheet-comes-in-inches");

    bench.enter(properties::THICKNESS, "3/4");
    assert_eq!(
        part(&bench, id).thickness,
        Sizing::Own(Length::from_nm(19_050_000))
    );
    assert!(bench.says(&note(&bench, true, inches)), "typed");
    assert!(!bench.says(&note(&bench, false, inches)));
    assert!(!bench.says("the thinnest made"));
    assert!(
        bench.harness.query_by_label(&way_back).is_some(),
        "the way back to the thinnest"
    );
    assert!(
        !bench.mentions("than its stock") && !bench.mentions("planed"),
        "a sheet at the size it measures is not planed"
    );
    picture(
        &mut bench,
        "2b-a-plywood-part-with-a-typed-thickness-in-inches",
    );

    // The same in millimetres: the two ends are written the project's way.
    let millimetres = Units::Millimetres;
    bench.choose("View", &menu::units_entry(millimetres));
    assert_ne!(note(&bench, true, millimetres), note(&bench, true, inches));
    assert!(bench.says(&note(&bench, true, millimetres)));
    assert_eq!(bench.shown_in(properties::THICKNESS), "19.05 mm");
    picture(
        &mut bench,
        "3b-a-plywood-part-with-a-typed-thickness-in-millimetres",
    );
    bench.click(&way_back);
    assert_eq!(part(&bench, id).thickness, Sizing::Stock);
    assert_eq!(bench.status(), "The thickness is the thinnest made again.");
    assert!(bench.says(&note(&bench, false, millimetres)));
    assert!(bench.says("the thinnest made"));
    picture(
        &mut bench,
        "3-a-plywood-part-as-its-sheet-comes-in-millimetres",
    );

    // A 2x4 comes at one size each way: none of this is said of it, and
    // its way back is to the stock's size.
    bench.add("2x4");
    let stud = *bench.parts().last().expect("the 2x4");
    assert_eq!(bench.selected(), [stud.get()]);
    assert!(!bench.mentions("Sheets sold as"));
    assert!(bench.says("as the stock comes"));
    bench.enter(properties::THICKNESS, "25 mm");
    assert_eq!(
        part(&bench, stud).thickness,
        Sizing::Own(Length::from_nm(25_000_000))
    );
    bench.click(&way_back);
    assert_eq!(part(&bench, stud).thickness, Sizing::Stock);
    assert_eq!(bench.status(), "The thickness is the stock\u{2019}s again.");
}

/// The row of a sheet in the library says the same when the pointer rests
/// on it, and then where the catalogue's sizes come from. The row of a
/// stock that comes at one size says only where its sizes come from.
#[test]
fn the_row_of_a_sheet_says_on_hover_what_such_sheets_measure() {
    let mut bench = Bench::new("sheet-hover");
    let sheet = stock(&bench, "plywood-3/4");
    let units = bench.session().document().units();
    let advice = library::measure_first(&sheet, Side::Thickness, units).expect("advice");
    assert!(!bench.mentions("Sheets sold as"), "not before the pointer");

    let row = bench.row_place("plywood-3/4");
    bench.harness.hover_at(row);
    // A hint waits for the pointer to rest.
    for _ in 0..8 {
        bench.harness.step();
    }
    assert!(
        bench.says(&library::hover_text(&sheet, units)),
        "the hint says what to measure, and then the source"
    );
    assert!(bench.mentions(&advice));
    assert!(bench.mentions(&sheet.source));
    picture(&mut bench, "1-the-plywood-rows-hover");

    let stud = stock(&bench, "2x4");
    let row = bench.row_place("2x4");
    bench.harness.hover_at(row);
    for _ in 0..8 {
        bench.harness.step();
    }
    assert!(bench.says(&stud.source));
    assert!(!bench.mentions("Sheets sold as"));
}
