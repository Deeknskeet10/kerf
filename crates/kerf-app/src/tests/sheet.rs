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
use kerf_core::{Axis, Dimension, PartId, Side, Sizing};
use kerf_geom::{contact, overlaps};

use super::turning::{CTRL, NONE, box_of, part};
use super::{Bench, keep};
use crate::panels::properties;

/// Keeps a picture of the whole window as it now is.
fn picture(bench: &mut Bench, name: &str) {
    bench.harness.run();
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
        Sizing::Own(kerf_core::Length::from_nm(MEASURED))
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
