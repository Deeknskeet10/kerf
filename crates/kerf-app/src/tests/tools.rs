// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tools that change the project with the pointer: placing a part by
//! dragging its stock out of the library, moving parts and pulling an end.
//!
//! Every flow is driven with pointer and key events, a frame for each, as
//! egui gets them from a hand. A project is arranged beforehand through the
//! session only where the arranging is not what the test is about.
//!
//! No size of any stock is written here. A 2x4's width `W`, its thickness
//! `T` and the length `L` it comes at are read from the catalogue; a length
//! the test types or drags by is one of the test's own.
//!
//! Where a test says what a drag must give, it works that out from the
//! camera and the pointer's two places by the rule the tool's own text
//! states (`tool::moving`, `tool::resizing`), with `kerf_render`'s ray and
//! `kerf_core`'s rounding, and not by asking the tool.

use eframe::egui;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use kerf_core::units::{drag_step, round_to};
use kerf_core::{Angle, Axis, Length, PartId, Point3};
use kerf_geom::{
    Contact, Extent, Which, contact, extent, length_from_mm, middle, overlaps, point_mm,
};

use super::Bench;
use crate::app::Dialog;
use crate::files::in_app::NAME_FIELD;
use crate::panels::properties;
use crate::panels::status::NOT_DONE;
use crate::tool::Tool;
use crate::tool::resizing::End;

use super::turning::{
    CTRL, CTRL_SHIFT, NONE, SHIFT, box_of, nm, part, picture, stock, two_by_four, with_one_selected,
};

/// One inch, in nanometres: 25.4 mm.
const INCH: i64 = 25_400_000;

/// The step a drag moves in, in the project's units.
fn step(bench: &Bench) -> Length {
    drag_step(bench.session().document().units())
}

fn is_whole_steps(length: Length, step: Length) -> bool {
    length.nm() % step.nm() == 0
}

/// A length in float millimetres, as the camera counts.
fn mm(length: Length) -> f64 {
    point_mm(Point3::new(length, Length::ZERO, Length::ZERO))[0]
}

/// A box moved by so much along each axis.
fn moved(from: Extent, by: [Length; 3]) -> Extent {
    from.moved_by(Point3::new(by[0], by[1], by[2]))
        .expect("the move fits in a length")
}

/// The point of a part that is seen at a place in the window.
fn seen_on_part(bench: &Bench, at: egui::Pos2, part: PartId) -> [f64; 3] {
    let hit = bench
        .scene()
        .pick(&bench.ray_at(at))
        .expect("a part is seen there");
    assert_eq!(hit.id, part.get(), "the part seen there");
    hit.point_mm
}

/// The move a level drag asks for, by the rule: the pointer's ray meets the
/// level plane through the point that was grabbed, and the step from that
/// point is rounded on each axis.
fn level_move(bench: &Bench, grabbed: [f64; 3], to: egui::Pos2) -> [Length; 3] {
    let met = bench
        .ray_at(to)
        .meets_plane(grabbed, [0.0, 0.0, 1.0])
        .expect("the line of sight meets the level plane");
    let step = step(bench);
    let along = |axis: usize| {
        round_to(
            length_from_mm(met[axis] - grabbed[axis]).expect("a length"),
            step,
        )
    };
    [along(0), along(1), Length::ZERO]
}

/// The rise a drag with Shift asks for, by the rule: the pointer's ray
/// meets the upright plane through the grabbed point that faces the camera,
/// and only the height of where it meets counts, rounded.
fn rise(bench: &Bench, grabbed: [f64; 3], to: egui::Pos2) -> Length {
    let eye = bench.camera().eye_mm();
    let met = bench
        .ray_at(to)
        .meets_plane(grabbed, [eye[0] - grabbed[0], eye[1] - grabbed[1], 0.0])
        .expect("the line of sight meets the upright plane");
    round_to(
        length_from_mm(met[2] - grabbed[2]).expect("a length"),
        step(bench),
    )
}

/// Where a handle was last painted.
pub(super) fn handle(bench: &Bench, end: End) -> egui::Pos2 {
    let (_, [across, down]) = bench
        .app()
        .view()
        .handles_shown()
        .iter()
        .find(|(shown, _)| *shown == end)
        .copied()
        .unwrap_or_else(|| panic!("the {end:?} handle is on show"));
    egui::pos2(across, down)
}

/// Lets the button go, and checks that the project is then exactly the one
/// the tool last showed: the preview is the result.
fn let_go_and_get_what_was_shown(bench: &mut Bench, at: egui::Pos2) {
    let shown = bench
        .app()
        .view()
        .previewed()
        .expect("the tool showed the change before it was made")
        .clone();
    assert_ne!(
        *bench.session().document(),
        shown,
        "nothing is changed until the button comes up"
    );
    bench.let_go(at);
    assert_eq!(
        *bench.session().document(),
        shown,
        "what is made is what was shown"
    );
}

/// Where a stock's row is in the library, for a press with the pointer. The
/// row must be in sight as the library stands: nothing scrolls it there.
pub(super) fn row_in_sight(bench: &Bench, key: &str) -> egui::Pos2 {
    let name =
        crate::panels::library::row_text(&stock(bench, key), bench.session().document().units());
    let row = bench.harness.get_by_label(&name).rect();
    let view = bench.view_rect();
    assert!(
        row.top() > view.top() && row.bottom() < view.bottom() && row.right() < view.left(),
        "the row for {key} is in sight in the library: {row:?}"
    );
    row.center()
}

// ----- The milestone's flow ---------------------------------------------

/// The milestone's done-when flow, with pointer and key events only.
///
/// A 2x4 is dragged out of the library into the view; its length is typed
/// as `28 1/2`; a second 2x4 is dragged out and let go close beside the
/// first, where it snaps; every step is undone and done again; the project
/// is saved, a new one started, the file opened, and saved again.
///
/// By hand, with W, T and L the catalogue's width, thickness and length of
/// a 2x4, and the first part's box, once it is placed, starting at
/// (x1, y1, 0):
///
/// - 28 1/2 in is 28.5 x 25,400,000 nm = 723,900,000 nm. The first part is
///   then x1 .. x1 + 723,900,000 along X, y1 .. y1 + W along Y, and 0 .. T
///   up.
/// - The second part is let go with the middle of its box 8 mm further
///   along X and 6 mm further along Y than where it would lie flush and
///   against. Those are within the reach of a snap and more than a step of
///   1/16 in (1.5875 mm), so it is the snap that closes them, and not the
///   rounding. Along X its low end comes flush with the first part's, at
///   x1. Along Y its low face comes against the first part's high face, at
///   y1 + W. It stays on the ground.
/// - So the second part's box is x1 .. x1 + L, y1 + W .. y1 + 2W, 0 .. T:
///   its face is exactly against the first one's, one width over.
/// - The two touch across Y in the plane y1 + W, the first on the low
///   side. Both start at x1, so along X they touch over the shorter of
///   the two lengths, x1 .. x1 + min(723,900,000, L), and up over 0 .. T.
///   They share no volume.
#[test]
fn two_2x4s_are_dragged_out_sized_snapped_undone_redone_saved_and_reopened() {
    let mut bench = Bench::new("tools-done-when");
    let (width, thickness, stock_length) = two_by_four(&bench);
    let step = step(&bench);
    let empty = bench.session().document().clone();
    assert!(bench.parts().is_empty());

    // 1. A 2x4 out of the library, let go in the middle of the view.
    let drop = bench.view_rect().center();
    let under = bench
        .ray_at(drop)
        .meets_plane([0.0; 3], [0.0, 0.0, 1.0])
        .expect("the ground is under the middle of the view");
    let row = row_in_sight(&bench, "2x4");
    bench.hold_and_move(row, &[drop], NONE);
    assert!(matches!(bench.app().view().tool(), Tool::Placing(_)));
    assert!(
        bench.parts().is_empty(),
        "nothing is added while it is carried"
    );
    assert_eq!(bench.parts_on_show(), [1], "the ghost of the part is shown");
    assert!(
        bench
            .status()
            .starts_with("Placing 2x4. Snapped: on the ground."),
        "{}",
        bench.status()
    );
    let_go_and_get_what_was_shown(&mut bench, drop);

    let first = PartId::new(1);
    assert_eq!(bench.parts(), [first]);
    assert_eq!(bench.selected(), [1], "the new part is selected");
    assert_eq!(bench.status(), "Added 2x4 to Layer 1.");
    assert_eq!(part(&bench, first).layer, bench.session().current_layer());
    let placed = box_of(&bench, first);
    // It lies flat along X on the ground, on whole steps, with the middle
    // of its box under the pointer to within half a step.
    assert_eq!(
        moved(
            placed,
            [nm(-placed.min.x.nm()), nm(-placed.min.y.nm()), nm(0)]
        )
        .max,
        Point3::new(stock_length, width, thickness)
    );
    assert_eq!(placed.min.z, Length::ZERO);
    for (axis, across, under) in [
        (Axis::X, stock_length, under[0]),
        (Axis::Y, width, under[1]),
    ] {
        let low = placed.min.along(axis);
        assert!(is_whole_steps(low, step), "{axis:?}");
        let off = low.nm() + across.nm() / 2 - length_from_mm(under).expect("a length").nm();
        assert!(off.abs() <= step.nm() / 2 + 1, "{axis:?}: {off} nm off");
    }
    let with_one = bench.session().document().clone();

    // 2. Its length: a click in the field, which selects what it holds, the
    // new length typed over it, and Enter.
    bench.field(properties::LENGTH).click();
    bench.harness.run();
    bench.field(properties::LENGTH).type_text("28 1/2");
    bench.harness.run();
    bench.press(egui::Key::Enter);
    assert_eq!(part(&bench, first).length, nm(723_900_000));
    let short = box_of(&bench, first);
    assert_eq!(short.min, placed.min, "the bottom end stays where it is");
    assert_eq!(short.max.x.nm(), placed.min.x.nm() + 723_900_000);
    let with_one_sized = bench.session().document().clone();

    // 3. A second 2x4, let go close beside the first, on the side the eye
    // is on, so that nothing stands between the eye and the ground there.
    let beside_mm = [
        mm(short.min.x) + mm(stock_length) / 2.0 + 8.0,
        mm(short.max.y) + mm(width) / 2.0 + 6.0,
        0.0,
    ];
    assert!(
        bench.camera().eye_mm()[1] > beside_mm[1],
        "the eye is on that side"
    );
    let beside = bench.seen_at(beside_mm);
    assert!(
        bench.view_rect().contains(beside),
        "the place is in the view"
    );
    assert!(
        bench.scene().pick(&bench.ray_at(beside)).is_none(),
        "the ground is seen there"
    );
    let reach = reach_mm(&bench, beside_mm);
    assert!(reach > 8.0, "a snap reaches {reach} mm there");
    bench.harness.remove_cursor();
    bench.harness.run();
    let row = row_in_sight(&bench, "2x4");
    bench.hold_and_move(row, &[beside], NONE);
    assert_eq!(
        bench.parts(),
        [first],
        "nothing is added while it is carried"
    );
    assert_eq!(bench.parts_on_show(), [1, 2]);
    assert!(
        bench
            .status()
            .starts_with("Placing 2x4. Snapped: flush with 2x4, against 2x4."),
        "{}",
        bench.status()
    );
    picture(&mut bench, "1-placing-a-part-that-snaps");
    let_go_and_get_what_was_shown(&mut bench, beside);

    let second = PartId::new(2);
    assert_eq!(bench.parts(), [first, second]);
    assert_eq!(bench.selected(), [2]);
    let (x1, y1) = (short.min.x.nm(), short.min.y.nm());
    let (w, t, l) = (width.nm(), thickness.nm(), stock_length.nm());
    let beside_box = box_of(&bench, second);
    assert_eq!(
        beside_box,
        Extent {
            min: Point3::new(nm(x1), nm(y1 + w), nm(0)),
            max: Point3::new(nm(x1 + l), nm(y1 + 2 * w), nm(t)),
        }
    );
    assert_eq!(
        contact(short, beside_box),
        Some(Contact {
            axis: Axis::Y,
            low: Which::One,
            plane: nm(y1 + w),
            min: Point3::new(nm(x1), nm(y1 + w), nm(0)),
            max: Point3::new(nm(x1 + l.min(723_900_000)), nm(y1 + w), nm(t)),
        })
    );
    assert!(!overlaps(short, beside_box));
    let with_two = bench.session().document().clone();
    picture(&mut bench, "8-the-done-when-flow-two-parts-snapped");

    // 4. Undo every step, back to the empty project, and do each again.
    for earlier in [&with_one_sized, &with_one, &empty] {
        bench.press_with(CTRL, egui::Key::Z);
        assert_eq!(bench.session().document(), earlier, "{}", bench.status());
    }
    assert!(bench.parts_on_show().is_empty());
    for later in [&with_one, &with_one_sized, &with_two] {
        bench.press_with(CTRL_SHIFT, egui::Key::Z);
        assert_eq!(bench.session().document(), later, "{}", bench.status());
    }
    assert_eq!(bench.parts_on_show(), [1, 2]);

    // 5. Save through the dialog, start a new project, open the file
    // through the dialog, and save again.
    bench.press_with(CTRL, egui::Key::S);
    assert_eq!(*bench.dialog(), Dialog::SaveFile { then: None });
    bench.field(NAME_FIELD).type_text("pair");
    bench.harness.run();
    bench.press(egui::Key::Enter);
    let file = bench.folder.path().join("pair.kerf");
    assert_eq!(bench.status(), "Saved pair.kerf.");
    let saved = std::fs::read(&file).expect("the file was written");

    bench.choose("File", "New");
    assert_eq!(*bench.session().document(), empty);
    assert_eq!(bench.session().path(), None);

    bench.choose("File", "Open\u{2026}");
    assert_eq!(*bench.dialog(), Dialog::OpenFile);
    bench.click("pair.kerf");
    bench.click("Open");
    assert_eq!(bench.status(), "Opened pair.kerf.");
    assert_eq!(*bench.session().document(), with_two, "the same document");
    assert_eq!(bench.parts_on_show(), [1, 2]);

    bench.press_with(CTRL, egui::Key::S);
    assert_eq!(*bench.dialog(), Dialog::None);
    assert_eq!(
        std::fs::read(&file).expect("the file"),
        saved,
        "saving again writes the same bytes"
    );
    assert_eq!(bench.status(), "Saved pair.kerf.");
    picture(&mut bench, "8b-the-done-when-flow-at-its-end");
}

// ----- Placing ----------------------------------------------------------

/// A stock that is let go anywhere but over the view adds nothing, and so
/// does Escape. A stock let go on a part rests on that part's top face.
///
/// By hand: the part under the pointer is a 2x4 lying flat, T tall, so the
/// new part's box starts T up and ends 2T up.
#[test]
fn a_stock_is_placed_only_over_the_view_and_rests_on_what_is_under_it() {
    let mut bench = Bench::with_parts("tools-place", &["2x4"]);
    let (_, thickness, _) = two_by_four(&bench);
    let below = bench.parts()[0];
    let before = bench.session().document().clone();
    let steps = bench.session().revision();

    // Let go over the library again: nothing.
    let in_the_library = bench.row_place("2x6");
    bench.carry_from_library("2x4", in_the_library);
    assert!(matches!(bench.app().view().tool(), Tool::Placing(_)));
    assert!(
        bench.status().starts_with("Carrying 2x4."),
        "{}",
        bench.status()
    );
    assert_eq!(bench.parts_on_show(), [1], "no ghost outside the view");
    bench.let_go(in_the_library);
    assert_eq!(*bench.app().view().tool(), Tool::Idle);
    assert_eq!(bench.status(), "Nothing was added.");
    assert_eq!(bench.session().revision(), steps);

    // Escape with the part over the view: nothing, and the ghost goes.
    let over = bench.place_of(below);
    bench.carry_from_library("2x4", over);
    assert_eq!(bench.parts_on_show(), [1, 2], "the ghost is shown");
    bench.press(egui::Key::Escape);
    assert_eq!(*bench.app().view().tool(), Tool::Idle);
    assert_eq!(bench.status(), "Nothing was added.");
    assert_eq!(bench.parts_on_show(), [1]);
    bench.let_go(over);
    assert_eq!(*bench.session().document(), before);
    assert_eq!(bench.session().revision(), steps);
    assert_eq!(
        bench.selected(),
        Vec::<u64>::new(),
        "Escape took no selection away either"
    );

    // Let go on the part: the new one rests on its top face.
    bench.carry_from_library("2x4", over);
    let_go_and_get_what_was_shown(&mut bench, over);
    let on_top = box_of(&bench, PartId::new(2));
    assert_eq!(on_top.min.z, thickness);
    assert_eq!(on_top.max.z.nm(), 2 * thickness.nm());
    assert_eq!(
        contact(box_of(&bench, below), on_top).map(|touch| touch.axis),
        Some(Axis::Z)
    );
    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(*bench.session().document(), before, "placing was one step");
}

/// The leg of the sample workbench that is nearest the eye: nothing stands
/// in front of its middle.
fn nearest_leg(bench: &Bench) -> PartId {
    let document = bench.session().document();
    let eye = bench.camera().eye_mm();
    let away = |id: PartId| {
        let middle = point_mm(middle(
            document.size_of(id).expect("a size"),
            &part(bench, id).placement,
        ));
        (middle[0] - eye[0]).hypot(middle[1] - eye[1])
    };
    bench
        .parts()
        .into_iter()
        .filter(|id| part(bench, *id).name == "Leg")
        .min_by(|one, other| away(*one).total_cmp(&away(*other)))
        .expect("the workbench has legs")
}

/// A stock let go over the side of a part is put on the ground straight
/// below the place the pointer is on, and not where the line of sight goes
/// on to meet the ground behind that part, out of sight.
///
/// By hand: the pointer is over the middle of the nearest leg of the sample
/// workbench. The leg stands upright, so the first face the line of sight
/// meets is one of its sides, at some height above the ground.
///
/// - The new part's box is put with its middle over that place on the leg,
///   to the nearest step of a drag along X and along Y: half a step at most
///   each way. A snap may then move it, by no more than a snap reaches. So
///   its middle is within half a step and a reach of the place on the leg,
///   along each of X and Y, and it lies on the ground.
/// - The line of sight goes on through the leg and comes down to the ground
///   behind it. The test checks first that that place is more than three
///   times as far from the place on the leg as the part may be, so that a
///   part put there is caught.
#[test]
fn a_stock_let_go_over_the_side_of_a_part_lands_on_the_ground_under_the_pointer() {
    let mut bench = Bench::with_workbench("tools-place-on-a-side");
    let before = bench.session().document().clone();
    let leg = nearest_leg(&bench);
    let over = bench.place_of(leg);
    let ray = bench.ray_at(over);
    let met = bench.scene().pick(&ray).expect("the leg is seen there");
    assert_eq!(met.id, leg.get(), "the leg is under the pointer");
    assert!(met.normal[2].abs() < 1e-9, "one of its sides: {met:?}");
    assert!(met.point_mm[2] > 100.0, "well above the ground: {met:?}");

    let under = [met.point_mm[0], met.point_mm[1], 0.0];
    let may_be_off = mm(step(&bench)) / 2.0 + reach_mm(&bench, under) + 1e-6;
    let beyond = ray
        .meets_plane([0.0; 3], [0.0, 0.0, 1.0])
        .expect("the line of sight comes to the ground");
    let behind = (beyond[0] - under[0]).hypot(beyond[1] - under[1]);
    assert!(
        behind > 3.0 * may_be_off * std::f64::consts::SQRT_2,
        "the ground behind the leg is far from the place on it: {behind} mm, {may_be_off} mm"
    );

    bench.carry_from_library("2x4", over);
    assert!(
        bench.status().starts_with("Placing 2x4."),
        "{}",
        bench.status()
    );
    let_go_and_get_what_was_shown(&mut bench, over);
    let new = bench
        .parts()
        .into_iter()
        .find(|id| before.part(*id).is_none())
        .expect("a part was added");
    assert_eq!(bench.selected(), [new.get()]);
    let put = box_of(&bench, new);
    assert_eq!(put.min.z, Length::ZERO, "it lies on the ground");
    for (axis, low, high) in [(0, put.min.x, put.max.x), (1, put.min.y, put.max.y)] {
        let middle = f64::midpoint(mm(low), mm(high));
        assert!(
            (middle - under[axis]).abs() <= may_be_off,
            "its middle is under the pointer's place on the leg: {middle} mm, and {} mm there",
            under[axis]
        );
    }
    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(*bench.session().document(), before, "placing was one step");
}

/// A stock is not carried into a locked layer: the tool says so in the
/// model's words as soon as the stock is picked up.
#[test]
fn a_locked_layer_takes_no_part_from_a_drag() {
    let mut bench = Bench::with_parts("tools-place-locked", &["2x4"]);
    let layer = bench.session().current_layer();
    bench
        .harness
        .state_mut()
        .session_mut()
        .set_locked(layer, true)
        .expect("the layer locks");
    bench.harness.run();
    let before = bench.session().document().clone();

    let over = bench.view_rect().center();
    bench.carry_from_library("2x4", over);
    assert_eq!(
        bench.status(),
        format!("{NOT_DONE} the layer \"Layer 1\" is locked")
    );
    assert_eq!(*bench.app().view().tool(), Tool::Over);
    assert_eq!(bench.parts_on_show(), [1], "no ghost");
    bench.let_go(over);
    assert_eq!(*bench.app().view().tool(), Tool::Idle);
    assert_eq!(*bench.session().document(), before);
}

// ----- Moving -----------------------------------------------------------

/// A plain drag moves a part level: X and Y change by whole steps, as the
/// rule gives them, and the height does not change. It is one step.
#[test]
fn a_level_drag_moves_a_part_across_the_floor_in_whole_steps() {
    let mut bench = Bench::with_parts("tools-move-level", &["2x4"]);
    let part_id = bench.parts()[0];
    let before = box_of(&bench, part_id);
    let document = bench.session().document().clone();
    let from = bench.place_of(part_id);
    let grabbed = seen_on_part(&bench, from, part_id);
    let to = from + egui::vec2(90.0, 40.0);
    let by = level_move(&bench, grabbed, to);

    bench.hold_and_move(from, &[to], NONE);
    assert!(matches!(bench.app().view().tool(), Tool::Moving(_)));
    assert_eq!(*bench.session().document(), document);
    assert!(
        bench.status().starts_with("Moving 2x4: "),
        "{}",
        bench.status()
    );
    let_go_and_get_what_was_shown(&mut bench, to);

    assert_eq!(*bench.app().view().tool(), Tool::Idle);
    assert_eq!(box_of(&bench, part_id), moved(before, by));
    let step = step(&bench);
    assert!(by[0] != Length::ZERO && by[1] != Length::ZERO, "{by:?}");
    assert!(is_whole_steps(by[0], step) && is_whole_steps(by[1], step));
    assert_eq!(
        box_of(&bench, part_id).min.z,
        before.min.z,
        "it stays level"
    );
    assert_eq!(bench.selected(), [part_id.get()], "the part that was moved");
    assert!(
        bench.status().starts_with("Moved 2x4: "),
        "{}",
        bench.status()
    );
    assert_eq!(bench.session().undo_label(), Some("Move 2x4"));

    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(
        *bench.session().document(),
        document,
        "the drag was one step"
    );
}

/// A drag with Shift held moves a part straight up: only its height
/// changes, by whole steps, as the rule gives it.
#[test]
fn a_shift_drag_lifts_a_part_and_moves_it_nowhere_else() {
    let mut bench = Bench::with_parts("tools-move-lift", &["2x4"]);
    let part_id = bench.parts()[0];
    let before = box_of(&bench, part_id);
    let from = bench.place_of(part_id);
    let grabbed = seen_on_part(&bench, from, part_id);
    let to = from + egui::vec2(25.0, -80.0);
    let up = rise(&bench, grabbed, to);

    bench.hold_and_move(from, &[to], SHIFT);
    assert!(up.is_positive(), "the pointer went up the screen");
    let height = kerf_core::units::show(up, bench.session().document().units());
    assert_eq!(
        bench.status(),
        format!(
            "Moving 2x4: {height} up. {}",
            crate::tool::moving::NEXT_LIFTING
        )
    );

    // While it hangs in the air, a plumb line runs from the middle of its
    // underside to the ground under it, with the height written beside it.
    let middle_mm = [
        f64::midpoint(mm(before.min.x), mm(before.max.x)),
        f64::midpoint(mm(before.min.y), mm(before.max.y)),
    ];
    let [top, foot] = bench.app().view().plumb_shown().expect("a plumb line");
    let under = bench.seen_at([middle_mm[0], middle_mm[1], mm(up)]);
    let ground = bench.seen_at([middle_mm[0], middle_mm[1], 0.0]);
    assert!(
        (egui::pos2(top[0], top[1]) - under).length() < 0.5,
        "{top:?}"
    );
    assert!(
        (egui::pos2(foot[0], foot[1]) - ground).length() < 0.5,
        "{foot:?}"
    );
    assert_eq!(
        bench
            .app()
            .view()
            .tool()
            .preview()
            .and_then(|preview| preview.label.as_ref())
            .map(|(_, text)| text.clone()),
        Some(format!("{height} off the ground"))
    );
    picture(&mut bench, "3-a-shift-move-lifting-a-part");
    let_go_and_get_what_was_shown(&mut bench, to);

    assert!(is_whole_steps(up, step(&bench)));
    assert_eq!(
        box_of(&bench, part_id),
        moved(before, [Length::ZERO, Length::ZERO, up])
    );
    assert_eq!(
        bench.app().view().plumb_shown(),
        None,
        "the line goes with the drag"
    );
}

/// The compass in the corner of the view shows which way each axis runs as
/// the camera sees it: each of its lines is parallel to a step along that
/// axis at the place the camera looks at, and the longest is as long as the
/// compass is made. It turns with the view.
#[test]
fn the_compass_shows_which_way_each_axis_runs() {
    let mut bench = Bench::with_parts("tools-compass", &["2x4"]);
    let check = |bench: &Bench| {
        let shown = bench.app().view().compass_shown().to_vec();
        assert_eq!(
            shown.iter().map(|(axis, _)| *axis).collect::<Vec<_>>(),
            Axis::ALL
        );
        let target = bench.camera().target_mm;
        let mut longest = 0.0_f32;
        for (place, (axis, [across, down])) in shown.iter().enumerate() {
            let arm = egui::vec2(*across, *down);
            longest = longest.max(arm.length());
            let mut along = target;
            along[place] += 10.0;
            let seen = bench.seen_at(along) - bench.seen_at(target);
            if arm.length() > 2.0 {
                let same_way = arm.normalized().dot(seen.normalized());
                assert!(same_way > 0.999, "{axis:?}: {arm:?} against {seen:?}");
            }
        }
        assert!(
            (longest - crate::viewport::COMPASS_ARM).abs() < 0.01,
            "{longest}"
        );
        shown
    };

    let home = check(&bench);
    // The camera does not roll, so Z runs straight up the screen.
    let (_, [across, down]) = home[2];
    assert!(across.abs() < 0.5 && down < -5.0, "Z: {across}, {down}");

    bench
        .harness
        .get_by_label(crate::viewport::VIEW_LABEL)
        .focus();
    bench.harness.run();
    for _ in 0..4 {
        bench.press(egui::Key::ArrowLeft);
    }
    let turned = check(&bench);
    assert_ne!(turned[0], home[0], "X is seen from another side");
    assert_ne!(turned[1], home[1]);
}

/// When Shift goes down in the middle of a drag the move made so far is
/// kept and the part does not jump; from there the drag lifts. When Shift
/// comes up again the lift is kept and the drag goes level from there.
#[test]
fn shift_in_the_middle_of_a_drag_keeps_the_move_so_far() {
    let mut bench = Bench::with_parts("tools-move-shift-change", &["2x4"]);
    let part_id = bench.parts()[0];
    let before = box_of(&bench, part_id);
    let from = bench.place_of(part_id);
    let grabbed = seen_on_part(&bench, from, part_id);
    let across = from + egui::vec2(70.0, 30.0);
    let level = level_move(&bench, grabbed, across);
    let shown = |bench: &Bench| {
        let preview = bench.app().view().previewed().expect("a preview");
        let size = preview.size_of(part_id).expect("a size");
        let held = preview.part(part_id).expect("the part");
        extent(size, &held.placement).expect("it stands square")
    };

    bench.hold_and_move(from, &[across], NONE);
    assert_eq!(shown(&bench), moved(before, level));

    // Shift goes down with the pointer still: nothing moves.
    bench.hold_keys(SHIFT);
    assert_eq!(shown(&bench), moved(before, level));

    // From here the pointer lifts. The upright plane goes through the
    // grabbed point where the level move has taken it.
    let lifted_from = [
        grabbed[0] + mm(level[0]),
        grabbed[1] + mm(level[1]),
        grabbed[2],
    ];
    let higher = across + egui::vec2(0.0, -60.0);
    let eye = bench.camera().eye_mm();
    let facing = [eye[0] - lifted_from[0], eye[1] - lifted_from[1], 0.0];
    let height_at = |at: egui::Pos2| {
        bench
            .ray_at(at)
            .meets_plane(lifted_from, facing)
            .expect("the upright plane")[2]
    };
    // The unrounded level move is what the plane goes through, so the
    // height is worked out to within a step and the X and Y exactly.
    let about = height_at(higher) - height_at(across);
    bench.move_to(higher);
    let lifted = shown(&bench);
    assert_eq!((lifted.min.x, lifted.min.y), {
        let level = moved(before, level);
        (level.min.x, level.min.y)
    });
    let up = lifted.min.z.nm() - before.min.z.nm();
    let step = step(&bench);
    assert!(up > 0 && is_whole_steps(nm(up), step), "{up}");
    assert!(
        (mm(nm(up)) - about).abs() <= 2.0 * mm(step),
        "lifted {} mm, by the rule about {about} mm",
        mm(nm(up))
    );

    // Shift comes up: nothing moves, and the drag is level again.
    bench.hold_keys(NONE);
    assert_eq!(shown(&bench), lifted);
    let_go_and_get_what_was_shown(&mut bench, higher);
    assert_eq!(box_of(&bench, part_id), lifted);
    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(
        box_of(&bench, part_id),
        before,
        "the whole drag was one step"
    );
}

/// How far a snap reaches for something at `at_mm`, by the rule: what
/// twelve points of the screen cover there, in the plane that faces the
/// eye.
fn reach_mm(bench: &Bench, at_mm: [f64; 3]) -> f64 {
    let eye = bench.camera().eye_mm();
    let beside = bench
        .ray_at(bench.seen_at(at_mm) + egui::vec2(12.0, 0.0))
        .meets_plane(
            at_mm,
            [eye[0] - at_mm[0], eye[1] - at_mm[1], eye[2] - at_mm[2]],
        )
        .expect("the plane that faces the eye");
    ((beside[0] - at_mm[0]).powi(2)
        + (beside[1] - at_mm[1]).powi(2)
        + (beside[2] - at_mm[2]).powi(2))
    .sqrt()
}

/// A part dragged near another snaps against it, and the status line says
/// against which. Further off than a snap reaches, it does not.
///
/// By hand, with W the width of a 2x4: the first part lies at Y = 0 .. W
/// and the second one inch further on, at W + 1 in .. 2W + 1 in (the inch
/// is the room the app leaves between parts it lays out, not a stock size).
///
/// - The second is dragged 150 mm along X and not at all along Y. In steps
///   of 1/16 in (1.5875 mm) 150 mm is 94.49 steps, so 94 steps: 5 7/8 in.
///   It is still an inch from the first, and an inch is further than a snap
///   reaches at this zoom, so nothing snaps.
/// - The pointer goes on to 20.4 mm back along Y. That is 12.85 steps, so
///   13 steps, 20.6375 mm, which leaves 25.4 - 20.6375 = 4.7625 mm
///   (3/16 in) between the two: within reach. Its low Y face goes against
///   the first one's high face, at W exactly, so it has moved one inch back
///   along Y. Along X nothing is within reach: its ends are 5 7/8 in from
///   the first one's ends.
#[test]
fn a_part_dragged_near_another_snaps_against_it_and_the_status_names_it() {
    let mut bench = Bench::with_parts("tools-move-snap", &["2x4", "2x4"]);
    let (width, thickness, _) = two_by_four(&bench);
    let (fixed, dragged) = (bench.parts()[0], bench.parts()[1]);
    bench
        .harness
        .state_mut()
        .session_mut()
        .rename_part(fixed, "Rail")
        .expect("a name");
    bench.harness.run();
    let step = step(&bench);
    let before = box_of(&bench, dragged);
    assert_eq!(before.min.y.nm(), width.nm() + INCH, "an inch apart");

    let from = bench.place_of(dragged);
    let grabbed = seen_on_part(&bench, from, dragged);
    let reach = reach_mm(&bench, grabbed);
    assert!(
        4.7625 < reach && reach < 25.4,
        "a snap reaches {reach} mm here"
    );
    let far = bench.seen_at([grabbed[0] + 150.0, grabbed[1], grabbed[2]]);
    let near = bench.seen_at([grabbed[0] + 150.0, grabbed[1] - 20.4, grabbed[2]]);
    assert_eq!(
        level_move(&bench, grabbed, far),
        [nm(94 * step.nm()), nm(0), nm(0)]
    );
    assert_eq!(
        level_move(&bench, grabbed, near),
        [nm(94 * step.nm()), nm(-13 * step.nm()), nm(0)],
        "what the drag asks for before it snaps"
    );

    bench.hold_and_move(from, &[far], NONE);
    assert_eq!(
        bench.status(),
        "Moving 2x4: 5 7/8\" along X. Hold Shift to lift it, type a distance and press Enter \
         to move it exactly, or press Esc to put it back."
    );
    assert!(bench.app().view().snap_marks_shown().is_empty());

    let to = near;
    bench.move_to(to);
    assert_eq!(
        bench.status(),
        "Moving 2x4: 5 7/8\" along X, 1\" back along Y. Snapped: against Rail. Hold Shift to \
         lift it, type a distance and press Enter to move it exactly, or press Esc to put it \
         back."
    );
    assert_eq!(
        bench.app().view().snap_marks_shown().len(),
        1,
        "a mark is painted where the snap is"
    );
    picture(&mut bench, "2-a-move-snapped-against-another-part");
    // The mark is in the middle of the face that meets the other part: half
    // way along the dragged part, on the plane Y = W, half its thickness up.
    let [across, down] = bench.app().view().snap_marks_shown()[0];
    let meeting = bench.seen_at([
        149.225 + mm(part(&bench, dragged).length) / 2.0,
        mm(width),
        mm(thickness) / 2.0,
    ]);
    assert!(
        (egui::pos2(across, down) - meeting).length() < 0.5,
        "the mark is at {across}, {down} and the faces meet at {meeting:?}"
    );
    let_go_and_get_what_was_shown(&mut bench, to);

    let after = box_of(&bench, dragged);
    assert_eq!(after, moved(before, [nm(94 * step.nm()), nm(-INCH), nm(0)]));
    assert_eq!(after.min.y, width, "against the first part's face exactly");
    let touch = contact(box_of(&bench, fixed), after).expect("the two touch");
    assert_eq!((touch.axis, touch.plane), (Axis::Y, width));
    assert_eq!(touch.max.z, thickness);
    assert!(!overlaps(box_of(&bench, fixed), after));
    assert_eq!(
        bench.status(),
        "Moved 2x4: 5 7/8\" along X, 1\" back along Y. Snapped: against Rail."
    );
}

/// The same drag as the one above, with the first part hidden: a part out
/// of sight is nothing to snap to, so the drag ends where it was aimed,
/// 13 steps back along Y and not the inch the snap would make it.
#[test]
fn a_part_out_of_sight_is_not_snapped_to() {
    let mut bench = Bench::with_parts("tools-move-no-snap-hidden", &["2x4", "2x4"]);
    let (fixed, dragged) = (bench.parts()[0], bench.parts()[1]);
    let step = step(&bench);
    let before = box_of(&bench, dragged);
    let from = bench.place_of(dragged);
    let grabbed = seen_on_part(&bench, from, dragged);
    let near = bench.seen_at([grabbed[0] + 150.0, grabbed[1] - 20.4, grabbed[2]]);

    bench.click_at(bench.place_of(fixed), NONE);
    bench.press(egui::Key::H);
    assert!(bench.session().out_of_sight().contains(&fixed));

    bench.hold_and_move(from, &[near], NONE);
    assert!(!bench.status().contains("Snapped"), "{}", bench.status());
    bench.let_go(near);
    assert_eq!(
        box_of(&bench, dragged),
        moved(before, [nm(94 * step.nm()), nm(-13 * step.nm()), nm(0)])
    );
}

/// Escape in the middle of a move leaves the project and the undo list as
/// they were, and what the hand does afterwards changes nothing.
#[test]
fn escape_gives_a_move_up_and_leaves_the_project_and_the_undo_list_alone() {
    let mut bench = Bench::with_parts("tools-move-escape", &["2x4"]);
    let part_id = bench.parts()[0];
    let document = bench.session().document().clone();
    let steps = bench.session().revision();
    let undo = bench.session().undo_label().map(str::to_owned);
    let scenes_at_rest = bench.scene().bounds_mm();

    let from = bench.place_of(part_id);
    let to = from + egui::vec2(120.0, 50.0);
    bench.hold_and_move(from, &[to], NONE);
    assert!(matches!(bench.app().view().tool(), Tool::Moving(_)));
    assert_ne!(
        bench.scene().bounds_mm(),
        scenes_at_rest,
        "the move is shown"
    );

    bench.press(egui::Key::Escape);
    assert_eq!(bench.status(), "Nothing was moved.");
    assert_eq!(*bench.session().document(), document);
    assert_eq!(bench.session().revision(), steps);
    assert_eq!(bench.session().undo_label().map(str::to_owned), undo);
    assert_eq!(
        bench.scene().bounds_mm(),
        scenes_at_rest,
        "the part is shown back"
    );

    bench.move_to(to + egui::vec2(40.0, 0.0));
    bench.let_go(to + egui::vec2(40.0, 0.0));
    assert_eq!(*bench.app().view().tool(), Tool::Idle);
    assert_eq!(*bench.session().document(), document);
    assert_eq!(bench.session().revision(), steps);
    assert_eq!(
        bench.selected(),
        Vec::<u64>::new(),
        "and Escape did not change what is selected"
    );
}

/// A part in a locked layer is not moved: the tool does not start, and
/// says why in the model's words.
#[test]
fn a_part_in_a_locked_layer_is_not_dragged() {
    let mut bench = Bench::with_parts("tools-move-locked", &["2x4"]);
    let part_id = bench.parts()[0];
    let layer = bench.session().current_layer();
    bench
        .harness
        .state_mut()
        .session_mut()
        .set_locked(layer, true)
        .expect("the layer locks");
    bench.harness.run();
    let document = bench.session().document().clone();
    let camera = bench.camera();

    let from = bench.place_of(part_id);
    let to = from + egui::vec2(120.0, 50.0);
    bench.hold_and_move(from, &[to], NONE);
    assert_eq!(
        bench.status(),
        format!("{NOT_DONE} the layer \"Layer 1\" is locked")
    );
    assert!(bench.app().status().is_refusal());
    assert_eq!(*bench.app().view().tool(), Tool::Over);
    bench.let_go(to);
    assert_eq!(*bench.app().view().tool(), Tool::Idle);
    assert_eq!(*bench.session().document(), document);
    assert_eq!(bench.camera(), camera, "and the view did not turn instead");

    // With one part selected in a locked layer there are no handles, and
    // its fields are shown and take nothing.
    bench.click_at(from, NONE);
    assert_eq!(bench.selected(), [part_id.get()]);
    assert!(bench.app().view().handles_shown().is_empty());
    assert!(bench.says(properties::LOCKED_ONE));
    assert!(
        bench
            .field(properties::LENGTH)
            .accesskit_node()
            .is_disabled()
    );
}

/// Several selected parts move together by the same amount, as one step.
#[test]
fn several_selected_parts_move_together_as_one_step() {
    let mut bench = Bench::with_parts("tools-move-several", &["2x4", "2x4"]);
    let (one, other) = (bench.parts()[0], bench.parts()[1]);
    bench.press_with(CTRL, egui::Key::A);
    assert_eq!(bench.selected().len(), 2);
    let document = bench.session().document().clone();
    let (one_before, other_before) = (box_of(&bench, one), box_of(&bench, other));

    let from = bench.place_of(other);
    let grabbed = seen_on_part(&bench, from, other);
    let to = from + egui::vec2(60.0, 70.0);
    let by = level_move(&bench, grabbed, to);
    bench.hold_and_move(from, &[to], NONE);
    assert!(
        bench.status().starts_with("Moving 2 parts: "),
        "{}",
        bench.status()
    );
    let_go_and_get_what_was_shown(&mut bench, to);

    assert!(by[0] != Length::ZERO || by[1] != Length::ZERO);
    assert_eq!(box_of(&bench, one), moved(one_before, by));
    assert_eq!(box_of(&bench, other), moved(other_before, by));
    assert_eq!(bench.selected().len(), 2);
    assert_eq!(bench.session().undo_label(), Some("Move 2 parts"));

    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(*bench.session().document(), document, "one undo for both");

    // A drag that starts on a part that is not selected moves that part
    // alone, and selects it.
    bench.click_at(bench.place_of(one), NONE);
    assert_eq!(bench.selected(), [one.get()]);
    let from = bench.place_of(other);
    let to = from + egui::vec2(60.0, 70.0);
    bench.hold_and_move(from, &[to], NONE);
    bench.let_go(to);
    assert_eq!(box_of(&bench, one), one_before);
    assert_ne!(box_of(&bench, other), other_before);
    assert_eq!(bench.selected(), [other.get()]);
}

/// A size typed in the middle of a move, and Enter, finishes the move at
/// exactly that distance along the axis the drag has gone furthest on, the
/// way it has gone, and nowhere along the others.
///
/// By hand: the drag goes mostly back along X, so `10 3/32` moves the part
/// 10 3/32 in back along X: 10.09375 x 25,400,000 = 256,381,250 nm, which
/// is not a whole number of 1/16 in steps. Nothing rounds it.
#[test]
fn a_distance_typed_in_the_middle_of_a_move_ends_it_at_exactly_that() {
    let mut bench = Bench::with_parts("tools-move-typed", &["2x4"]);
    let part_id = bench.parts()[0];
    let before = box_of(&bench, part_id);
    let document = bench.session().document().clone();

    let from = bench.place_of(part_id);
    let grabbed = seen_on_part(&bench, from, part_id);
    let to = bench.seen_at([grabbed[0] - 120.0, grabbed[1] + 30.0, grabbed[2]]);
    bench.hold_and_move(from, &[to], NONE);

    bench.harness.event(egui::Event::Text("10 3/3".to_owned()));
    bench.harness.run();
    assert_eq!(bench.app().view().typed(), "10 3/3");
    assert!(
        bench.status().ends_with(
            "Typed: 10 3/3. Press Enter to move it exactly that far, or Esc to put it back."
        ),
        "{}",
        bench.status()
    );
    // A size that cannot be read yet says so and the drag goes on.
    bench.harness.event(egui::Event::Text("x".to_owned()));
    bench.press(egui::Key::Enter);
    assert!(matches!(bench.app().view().tool(), Tool::Moving(_)));
    assert!(bench.app().status().is_refusal(), "{}", bench.status());
    assert_eq!(*bench.session().document(), document);
    bench.press(egui::Key::Backspace);
    bench.harness.event(egui::Event::Text("2".to_owned()));
    bench.harness.run();
    assert_eq!(bench.app().view().typed(), "10 3/32");

    bench.press(egui::Key::Enter);
    assert_eq!(
        *bench.app().view().tool(),
        Tool::Over,
        "the button is still down"
    );
    assert_eq!(
        box_of(&bench, part_id),
        moved(before, [nm(-256_381_250), nm(0), nm(0)])
    );
    assert_eq!(bench.status(), "Moved 2x4: 10 3/32\" back along X.");

    // What the hand does until the button comes up changes nothing more.
    bench.move_to(to + egui::vec2(50.0, 50.0));
    bench.let_go(to + egui::vec2(50.0, 50.0));
    assert_eq!(*bench.app().view().tool(), Tool::Idle);
    assert_eq!(
        box_of(&bench, part_id),
        moved(before, [nm(-256_381_250), nm(0), nm(0)])
    );
    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(*bench.session().document(), document, "one step");
}

// ----- Resizing ---------------------------------------------------------

/// Where the two ends of a part that lies along X are, in millimetres: the
/// middles of its end faces.
fn ends_mm(bench: &Bench, part_id: PartId) -> ([f64; 3], [f64; 3]) {
    let held = part(bench, part_id);
    let bottom = point_mm(held.placement.origin);
    (bottom, [bottom[0] + mm(held.length), bottom[1], bottom[2]])
}

/// Each handle moves its own end and leaves the other where it is, the
/// length lands on a whole step, and a pull is one step.
///
/// By hand, with L the length a 2x4 comes at, lying from X = 0 to X = L:
///
/// - The top end is pulled to 300 mm short of where it was. L - 300 mm,
///   rounded to steps of 1/16 in, is the new length; the bottom end stays
///   at 0 and the top end is at the new length.
/// - Then the bottom end is pulled 200 mm along the part. The length is
///   that length less 200 mm, rounded to a step; the top end stays, and
///   the bottom end is at the top end less the length.
#[test]
fn each_handle_moves_its_end_and_keeps_the_other_where_it_is() {
    let (mut bench, part_id) = with_one_selected("tools-resize", &["2x4"]);
    let (_, _, stock_length) = two_by_four(&bench);
    let step = step(&bench);
    let before = box_of(&bench, part_id);
    let document = bench.session().document().clone();
    assert_eq!((before.min.x, before.max.x), (Length::ZERO, stock_length));
    assert_eq!(
        bench
            .app()
            .view()
            .handles_shown()
            .iter()
            .map(|(end, _)| *end)
            .collect::<Vec<_>>(),
        [End::Bottom, End::Top]
    );

    // The pointer on a handle marks it and says what a drag does.
    let top = handle(&bench, End::Top);
    let (_, top_mm) = ends_mm(&bench, part_id);
    assert!(
        (top - bench.seen_at(top_mm)).length() < 0.01,
        "at the end's middle"
    );
    bench.move_to(top);
    picture(&mut bench, "4-the-two-handles-and-the-pointer-on-one");

    // The top end, 300 mm shorter.
    let shorter = round_to(nm(stock_length.nm() - 300 * Length::NM_PER_MM), step);
    let to = bench.seen_at([top_mm[0] - 300.0, top_mm[1], top_mm[2]]);
    bench.hold_and_move(top, &[to], NONE);
    assert!(matches!(bench.app().view().tool(), Tool::Resizing(_)));
    assert_eq!(*bench.session().document(), document);
    picture(&mut bench, "5-an-end-being-pulled-with-its-length-shown");
    let_go_and_get_what_was_shown(&mut bench, to);
    let after_top = box_of(&bench, part_id);
    assert_eq!(part(&bench, part_id).length, shorter);
    assert!(is_whole_steps(shorter, step));
    assert_eq!(after_top.min, before.min, "the bottom end did not move");
    assert_eq!(after_top.max.x, shorter);
    assert_eq!(
        part(&bench, part_id).placement,
        document.part(part_id).expect("the part").placement
    );
    assert_eq!(bench.session().undo_label(), Some("Set length"));
    bench.harness.remove_cursor();
    bench.harness.run();

    // The bottom end, 200 mm along the part.
    let shortest = round_to(nm(shorter.nm() - 200 * Length::NM_PER_MM), step);
    let bottom = handle(&bench, End::Bottom);
    let (bottom_mm, _) = ends_mm(&bench, part_id);
    let to = bench.seen_at([bottom_mm[0] + 200.0, bottom_mm[1], bottom_mm[2]]);
    bench.hold_and_move(bottom, &[to], NONE);
    let_go_and_get_what_was_shown(&mut bench, to);
    let after_bottom = box_of(&bench, part_id);
    assert_eq!(part(&bench, part_id).length, shortest);
    assert!(is_whole_steps(shortest, step));
    assert_eq!(after_bottom.max, after_top.max, "the top end did not move");
    assert_eq!(after_bottom.min.x.nm(), shorter.nm() - shortest.nm());
    assert_eq!(
        (after_bottom.min.y, after_bottom.min.z),
        (before.min.y, before.min.z)
    );

    // Each pull was one step.
    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(box_of(&bench, part_id), after_top);
    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(*bench.session().document(), document);
}

/// An end pulled near a neighbour's face snaps to it.
///
/// By hand: the neighbour is made 60 in long (1,524,000,000 nm) and set
/// against the part, so its far end face is at X = 60 in. The part's top
/// end is pulled to 7 mm beyond that. Rounded to a step that would be
/// 60 in and 4 steps (6.35 mm); the face snaps flush with the neighbour's
/// instead, and the part is exactly 60 in long.
#[test]
fn a_pulled_end_snaps_to_a_neighbours_face() {
    let (mut bench, part_id) = with_one_selected("tools-resize-snap", &["2x4", "2x4"]);
    let (width, _, _) = two_by_four(&bench);
    let neighbour = bench.parts()[1];
    let sixty = nm(60 * INCH);
    {
        let session = bench.harness.state_mut().session_mut();
        session.set_length(neighbour, sixty).expect("a length");
        session
            .set_position(neighbour, Axis::Y, width)
            .expect("against the part");
        session.rename_part(neighbour, "Rail").expect("a name");
        session.select_only(part_id);
    }
    bench.harness.run();
    assert_eq!(box_of(&bench, neighbour).max.x, sixty);
    assert!(contact(box_of(&bench, part_id), box_of(&bench, neighbour)).is_some());

    let top = handle(&bench, End::Top);
    let (_, top_mm) = ends_mm(&bench, part_id);
    let to = bench.seen_at([mm(sixty) + 7.0, top_mm[1], top_mm[2]]);
    bench.hold_and_move(top, &[to], NONE);
    assert_eq!(
        bench.status(),
        "2x4: length 60\". Snapped: flush with Rail. Type a length and press Enter to set it \
         exactly, or press Esc to put it back."
    );
    let_go_and_get_what_was_shown(&mut bench, to);
    assert_eq!(part(&bench, part_id).length, sixty);
    assert_eq!(
        box_of(&bench, part_id).max.x,
        box_of(&bench, neighbour).max.x
    );
    assert_eq!(
        bench.status(),
        "2x4: length 60\". Snapped: flush with Rail."
    );
}

/// A length typed in the middle of a pull, and Enter, makes the part
/// exactly that long, with the other end where it was.
///
/// By hand: `30 1/64` in is 30.015625 x 25,400,000 = 762,396,875 nm, which
/// no drag in steps of 1/16 in lands on.
#[test]
fn a_length_typed_in_the_middle_of_a_pull_is_the_length() {
    let (mut bench, part_id) = with_one_selected("tools-resize-typed", &["2x4"]);
    let before = box_of(&bench, part_id);
    let bottom = handle(&bench, End::Bottom);
    let (bottom_mm, _) = ends_mm(&bench, part_id);
    let to = bench.seen_at([bottom_mm[0] + 150.0, bottom_mm[1], bottom_mm[2]]);
    bench.hold_and_move(bottom, &[to], NONE);

    bench.harness.event(egui::Event::Text("30 1/64".to_owned()));
    bench.press(egui::Key::Enter);
    assert_eq!(part(&bench, part_id).length, nm(762_396_875));
    let after = box_of(&bench, part_id);
    assert_eq!(after.max, before.max, "the top end stays");
    assert_eq!(after.min.x.nm(), before.max.x.nm() - 762_396_875);
    bench.let_go(to);
    assert_eq!(*bench.app().view().tool(), Tool::Idle);
    assert_eq!(part(&bench, part_id).length, nm(762_396_875));
    assert_eq!(bench.session().undo_label(), Some("Set length"));
}

/// Escape in the middle of a pull leaves the length as it was, and a part
/// at a free angle offers only the handle on its top end.
#[test]
fn escape_gives_a_pull_up_and_a_part_at_a_free_angle_has_one_handle() {
    let (mut bench, part_id) = with_one_selected("tools-resize-escape", &["2x4"]);
    let document = bench.session().document().clone();
    let steps = bench.session().revision();
    let top = handle(&bench, End::Top);
    let (_, top_mm) = ends_mm(&bench, part_id);
    let to = bench.seen_at([top_mm[0] - 400.0, top_mm[1], top_mm[2]]);
    bench.hold_and_move(top, &[to], NONE);
    assert!(matches!(bench.app().view().tool(), Tool::Resizing(_)));
    bench.press(egui::Key::Escape);
    assert_eq!(bench.status(), "The length was left as it was.");
    bench.let_go(to);
    assert_eq!(*bench.session().document(), document);
    assert_eq!(bench.session().revision(), steps);
    assert_eq!(bench.selected(), [part_id.get()], "it is still selected");

    bench
        .harness
        .state_mut()
        .session_mut()
        .turn_selected(Axis::Z, Angle::from_degrees(30))
        .expect("a turn");
    bench.harness.remove_cursor();
    bench.harness.run();
    assert_eq!(
        bench
            .app()
            .view()
            .handles_shown()
            .iter()
            .map(|(end, _)| *end)
            .collect::<Vec<_>>(),
        [End::Top]
    );
    // Its top end is pulled along the part's own length, which no longer
    // runs along a world axis: 250 mm shorter, to the step.
    let held = part(&bench, part_id);
    let size = bench.session().document().size_of(part_id).expect("a size");
    let centre = point_mm(middle(size, &held.placement));
    let bottom = point_mm(held.placement.origin);
    // From the bottom end through the middle is the way the length runs.
    let half = mm(held.length) / 2.0;
    let along = [
        (centre[0] - bottom[0]) / half,
        (centre[1] - bottom[1]) / half,
        (centre[2] - bottom[2]) / half,
    ];
    let far = mm(held.length) - 250.0;
    let to = bench.seen_at([
        bottom[0] + along[0] * far,
        bottom[1] + along[1] * far,
        bottom[2] + along[2] * far,
    ]);
    let top = handle(&bench, End::Top);
    bench.hold_and_move(top, &[to], NONE);
    let_go_and_get_what_was_shown(&mut bench, to);
    let after = part(&bench, part_id);
    assert_eq!(
        after.length,
        round_to(nm(held.length.nm() - 250 * Length::NM_PER_MM), step(&bench))
    );
    assert_eq!(
        after.placement, held.placement,
        "its bottom end and its angle stay"
    );
}

// ----- The sample project -----------------------------------------------

/// The tools on a real project: a leg of the sample workbench is picked by
/// a click, shows a handle on each end, and is dragged across the floor
/// with the fourteen other parts left where they are. One undo puts it back.
#[test]
fn a_leg_of_the_sample_workbench_is_picked_and_dragged() {
    let mut bench = Bench::with_workbench("tools-workbench");
    let document = bench.session().document().clone();
    assert_eq!(bench.parts_on_show().len(), 15);

    let leg = nearest_leg(&bench);
    let from = bench.place_of(leg);
    bench.click_at(from, NONE);
    assert_eq!(bench.selected(), [leg.get()]);
    assert_eq!(bench.app().view().handles_shown().len(), 2);
    picture(&mut bench, "9-the-workbench-with-a-leg-selected");

    let grabbed = seen_on_part(&bench, from, leg);
    let to = from + egui::vec2(-70.0, 40.0);
    let by = level_move(&bench, grabbed, to);
    let before = box_of(&bench, leg);
    bench.hold_and_move(from, &[to], NONE);
    assert!(
        bench.status().starts_with("Moving Leg: "),
        "{}",
        bench.status()
    );
    let_go_and_get_what_was_shown(&mut bench, to);
    assert_eq!(box_of(&bench, leg).min.z, before.min.z, "it stays level");
    assert_ne!(box_of(&bench, leg), before, "{by:?}");
    for other in bench.parts().into_iter().filter(|id| *id != leg) {
        assert_eq!(
            part(&bench, other),
            *document.part(other).expect("the part"),
            "{other} was left alone"
        );
    }
    bench.press_with(CTRL, egui::Key::Z);
    assert_eq!(*bench.session().document(), document, "one step");
}
