// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The workbench of SPEC section 1, built by pointer alone (SPEC 6,
//! milestone 3A, done-when 2).
//!
//! Every step is the pointer: moved, its buttons pressed and let go, or its
//! wheel turned. That is the library's drag and drop, the toolbar, the
//! menus, the end handles, moving with snapping, Join by picking, Select
//! several, Duplicate, Mirror, the turns, the Lift switch, a drag on empty
//! space to turn the view, the Properties drop-down and the file dialog's
//! buttons. The window counts every key press and every piece of text it
//! is given, and the test ends by holding that count to nothing.
//!
//! No size is typed. Each length is an end handle pulled to a step of the
//! drag or to a face it snaps to, and each place is a drag to a step or a
//! snap. The pointer is aimed, through the view's camera, at the point the
//! hand-worked size puts the end or the corner: the drag's rounding to a
//! sixteenth of an inch then gives exactly that size, and a snap within
//! reach of it gives the same.
//!
//! The stocks' own sections come from the catalogue and are read from the
//! first part of each, not written here; everything else is the bench's.

use std::time::Instant;

use eframe::egui;
use egui_kittest::kittest::Queryable as _;
use kerf_core::{Axis, Document, LayerId, Length, PartId, PartSize, Point3, SpeciesId, StockId};
use kerf_geom::{Extent, point_mm};
use kerf_io::shop::{Scope, cut_list};
use kerf_joints::{JointState, Level, Registry, clashes, derive};

use super::Bench;
use super::tools::{handle, row_in_sight};
use super::turning::box_of;
use crate::app::{Dialog, JOIN_FIRST, JOIN_SECOND};
use crate::chooser;
use crate::offers::{self, Offer};
use crate::session::UNTITLED;
use crate::tool::moving::NEXT_LIFT_SWITCH;
use crate::tool::resizing::End;

const NONE: egui::Modifiers = egui::Modifiers::NONE;
const ZERO: Length = Length::ZERO;
/// How far a drag on empty space goes to turn the view half round: 180
/// degrees at [`crate::orbit::DEGREES_PER_PIXEL`].
const HALF_TURN: f32 = 360.0;

/// So many sixteenths of an inch.
fn sixteenths(count: i64) -> Length {
    Length::from_nm(count * Length::NM_PER_INCH / 16)
}

/// So many whole inches.
fn inches(count: i64) -> Length {
    sixteenths(count * 16)
}

fn add(one: Length, other: Length) -> Length {
    Length::from_nm(one.nm() + other.nm())
}

fn less(one: Length, other: Length) -> Length {
    Length::from_nm(one.nm() - other.nm())
}

/// Halfway across `across` from `low`.
fn halfway(low: Length, across: Length) -> Length {
    Length::from_nm(low.nm() + across.nm() / 2)
}

/// The words an offer is shown with.
fn words(bench: &Bench, offer: &Offer) -> String {
    offer.entry(&bench.app().now()).words
}

/// A part's size.
fn size(bench: &Bench, part: PartId) -> PartSize {
    bench
        .session()
        .document()
        .size_of(part)
        .expect("the part has a size")
}

/// The box from `min`, so far along each axis.
fn boxed(min: [Length; 3], across: [Length; 3]) -> Extent {
    Extent {
        min: Point3::new(min[0], min[1], min[2]),
        max: Point3::new(
            add(min[0], across[0]),
            add(min[1], across[1]),
            add(min[2], across[2]),
        ),
    }
}

/// A place in the window where `part` is seen and nothing stands in front
/// of it, well clear of the selected part's end handles and as near the
/// middle of the part as that allows; and the point of the part seen
/// there. `None` if the part is seen nowhere from where the eye is.
fn seen_place(bench: &Bench, part: PartId) -> Option<(egui::Pos2, [f64; 3])> {
    let held = box_of(bench, part);
    let (low, high) = (point_mm(held.min), point_mm(held.max));
    let handles: Vec<egui::Pos2> = bench
        .app()
        .view()
        .handles_shown()
        .iter()
        .map(|(_, [x, y])| egui::pos2(*x, *y))
        .collect();
    let view = bench.view_rect().shrink(20.0);
    let middle = bench.seen_at([
        f64::midpoint(low[0], high[0]),
        f64::midpoint(low[1], high[1]),
        f64::midpoint(low[2], high[2]),
    ]);
    let steps = 8;
    let share = |step: i32, axis: usize| {
        low[axis] + (high[axis] - low[axis]) * f64::from(step) / f64::from(steps)
    };
    let mut best: Option<(f32, egui::Pos2, [f64; 3])> = None;
    for i in 1..steps {
        for j in 1..steps {
            for k in 1..steps {
                let place = bench.seen_at([share(i, 0), share(j, 1), share(k, 2)]);
                if !view.contains(place) {
                    continue;
                }
                let Some(hit) = bench.scene().pick(&bench.ray_at(place)) else {
                    continue;
                };
                if hit.id != part.get() {
                    continue;
                }
                let score = handles
                    .iter()
                    .map(|shown| shown.distance(place))
                    .fold(60.0, f32::min)
                    - 0.01 * place.distance(middle);
                if best.is_none_or(|(most, _, _)| score > most) {
                    best = Some((score, place, hit.point_mm));
                }
            }
        }
    }
    best.map(|(_, place, point)| (place, point))
}

/// [`seen_place`], for a part that must be in sight.
fn in_sight(bench: &Bench, part: PartId) -> (egui::Pos2, [f64; 3]) {
    seen_place(bench, part).unwrap_or_else(|| panic!("{part} is in sight"))
}

/// Drags `part` by `by`: the button goes down where the part is seen, and
/// comes up where the point grabbed is to go. Level, unless the Lift
/// switch is on. Returns what the status line said before the button came
/// up.
fn drag(bench: &mut Bench, part: PartId, by: [Length; 3]) -> String {
    let (from, grabbed) = in_sight(bench, part);
    let by_mm = point_mm(Point3::new(by[0], by[1], by[2]));
    let to = bench.seen_at([
        grabbed[0] + by_mm[0],
        grabbed[1] + by_mm[1],
        grabbed[2] + by_mm[2],
    ]);
    bench.hold_and_move(from, &[to], NONE);
    let said = bench.status();
    bench.let_go(to);
    said
}

/// Drags `part` level so that its box's low corner comes to `x` and `y`.
fn drag_to(bench: &mut Bench, part: PartId, x: Length, y: Length) -> String {
    let at = box_of(bench, part).min;
    drag(bench, part, [less(x, at.x), less(y, at.y), ZERO])
}

/// Lifts or lowers `part` with the Lift switch, so that its bottom comes
/// to `height`.
fn lift_to(bench: &mut Bench, part: PartId, height: Length) -> String {
    let lift = words(bench, &Offer::Lift);
    bench.press_tool(&lift);
    assert!(bench.app().switches().lift);
    let at = box_of(bench, part).min.z;
    let said = drag(bench, part, [ZERO, ZERO, less(height, at)]);
    bench.press_tool(&lift);
    assert!(!bench.app().switches().lift);
    said
}

/// A click where `part` is seen.
fn click_part(bench: &mut Bench, part: PartId) {
    let (at, _) = in_sight(bench, part);
    bench.click_at(at, NONE);
}

/// A click on empty space, which leaves nothing selected.
fn click_nothing(bench: &mut Bench) {
    let empty = bench.empty_place();
    bench.click_at(empty, NONE);
    assert!(bench.selected().is_empty());
}

/// Selects `part` and pulls whichever of its end handles is nearer `to`
/// there. Returns what the status line said before the button came up.
fn pull(bench: &mut Bench, part: PartId, to: Point3) -> String {
    click_part(bench, part);
    assert_eq!(bench.selected(), [part.get()]);
    let target = bench.seen_at(point_mm(to));
    let end = [End::Bottom, End::Top]
        .into_iter()
        .min_by(|one, other| {
            handle(bench, *one)
                .distance(target)
                .total_cmp(&handle(bench, *other).distance(target))
        })
        .expect("two ends");
    let from = handle(bench, end);
    bench.hold_and_move(from, &[target], NONE);
    let said = bench.status();
    bench.let_go(target);
    said
}

/// Where the widget `name` is once it has stopped moving: a list glides
/// after the wheel, and a dialog grows as it opens, over several frames
/// while something else may be asking for frames; a click aimed at where a
/// widget was a frame ago misses it.
fn still(bench: &mut Bench, name: &str) -> egui::Rect {
    let mut was = bench.harness.get_by_label(name).rect();
    let mut still = 0;
    for _ in 0..200 {
        if still == 3 {
            break;
        }
        bench.harness.step();
        let now = bench.harness.get_by_label(name).rect();
        if now == was {
            still += 1;
        } else {
            still = 0;
            was = now;
        }
    }
    was
}

/// Turns the wheel with the pointer at `over` until the widget `name` lies
/// between `top` and `bottom`, as a hand scrolls a list to what it wants.
fn wheel_to(bench: &mut Bench, name: &str, over: egui::Pos2, top: f32, bottom: f32) {
    for _ in 0..60 {
        let at = still(bench, name);
        if at.top() >= top && at.bottom() <= bottom {
            return;
        }
        let towards = if at.top() < top { 60.0 } else { -60.0 };
        bench.harness.hover_at(over);
        bench.harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, towards),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: NONE,
        });
        bench.harness.run();
    }
    panic!(
        "the wheel brings {name} into sight: {:?} not in {top}..{bottom}",
        bench.harness.get_by_label(name).rect()
    );
}

/// Joins two parts by picking: Join on the toolbar, a click on each, and
/// the kind chosen in the chooser, its list turned with the wheel to the
/// kind. A part seen only from the other side is reached by turning the
/// view half round with a drag on empty space, and back again after.
fn join(bench: &mut Bench, one: PartId, other: PartId, kind: &str) {
    click_nothing(bench);
    let round = seen_place(bench, one).is_none() || seen_place(bench, other).is_none();
    if round {
        bench.pointer_drag(HALF_TURN, 0.0);
    }
    let join = words(bench, &Offer::Join);
    bench.press_tool(&join);
    assert_eq!(bench.status(), JOIN_FIRST);
    click_part(bench, one);
    assert_eq!(bench.status(), JOIN_SECOND);
    click_part(bench, other);
    assert!(matches!(bench.dialog(), Dialog::Join { .. }));
    // The chooser's list stands just above its Cancel button, at most the
    // window's height less 220 points tall (`chooser::show`), with a
    // spacing between: a button that starts no higher than that is at most
    // a few points under the list's edge, and its middle, where the click
    // lands, is in sight.
    let cancel = still(bench, chooser::CANCEL);
    let tall = bench.harness.ctx.content_rect().height() - 220.0;
    let over = egui::pos2(cancel.left() + 300.0, cancel.top() - 120.0);
    let button = chooser::kind_button(kind);
    wheel_to(
        bench,
        &button,
        over,
        cancel.top() - tall - 12.0,
        cancel.top() - 10.0,
    );
    bench.click(&button);
    assert!(
        bench.status().starts_with("Joined "),
        "{one} and {other}: {}",
        bench.status()
    );
    if round {
        bench.pointer_drag(-HALF_TURN, 0.0);
    }
}

/// Carries a stock out of the library, its list turned with the wheel to
/// the stock's row if need be, and lets it go at `at`.
fn put_down(bench: &mut Bench, key: &str, at: egui::Pos2) -> PartId {
    let before = bench.parts();
    let name = {
        let stock = bench
            .session()
            .catalog()
            .stock(&StockId::new(key))
            .expect("the catalogue has the stock");
        crate::panels::library::row_text(stock, bench.session().document().units())
    };
    let search = bench.harness.get_by_label("Search the library").rect();
    let over = egui::pos2(search.center().x, search.bottom() + 200.0);
    let bottom = bench.view_rect().bottom();
    wheel_to(bench, &name, over, search.bottom() + 40.0, bottom);
    let row = row_in_sight(bench, key);
    bench.hold_and_move(row, &[at], NONE);
    bench.let_go(at);
    let after = bench.parts();
    assert_eq!(after.len(), before.len() + 1, "one part is put down");
    *after.last().expect("the new part")
}

/// Turns the selected parts a quarter turn about `axis` with the toolbar.
fn quarter_turn(bench: &mut Bench, axis: Axis) {
    let turn = words(bench, &Offer::QuarterTurn(axis));
    bench.press_tool(&turn);
}

/// Mirrors the selection along `across` with the toolbar's Mirror menu.
fn mirror(bench: &mut Bench, across: Axis) {
    bench.press_tool(offers::MIRROR);
    bench.entry(&offers::mirror_words(across)).click();
    bench.harness.remove_cursor();
    bench.harness.run();
    assert!(
        bench.status().starts_with("Mirrored "),
        "{}",
        bench.status()
    );
}

/// What `kerf-cli validate --strict` counts as a warning, worked out the
/// way it works them out (`kerf-cli/src/validate.rs`): the size notes on
/// each part's blank, each joint that does not fit or warns, each pair of
/// parts that share space, and each pair the kernel could not measure.
fn warnings(document: &Document) -> Vec<String> {
    let derived = derive(document, &Registry::builtin());
    let mut said = Vec::new();
    for part in document.parts() {
        let stock = document.stock(&part.stock).expect("the part's stock");
        let notes = derived.parts.get(&part.id).map_or_else(
            || kerf_core::size_notes(part, stock),
            |shaped| shaped.notes.clone(),
        );
        for note in notes {
            said.push(format!(
                "{} is {}",
                part.id,
                note.describe(document.units())
            ));
        }
    }
    for joint in document.joints() {
        let worked = derived.joints.get(&joint.id).expect("worked out");
        match &worked.state {
            JointState::DoesNotFit(why) => {
                said.push(format!("{} does not fit: {}", joint.id, why.show(document)));
            }
            JointState::Fits => {
                for finding in &worked.findings {
                    if finding.level != Level::Note {
                        said.push(format!("{}: {}", joint.id, finding.says.show(document)));
                    }
                }
            }
        }
    }
    let found = clashes(document, &derived);
    for clash in &found.found {
        said.push(format!("{:?} run into each other", clash.parts));
    }
    for (pair, why) in &found.unmeasured {
        said.push(format!("{pair:?} could not be measured: {why}"));
    }
    said
}

/// Keeps a picture of the window, named for this file.
fn picture(bench: &mut Bench, name: &str) {
    bench.harness.run();
    if let Some(path) = super::keep(&format!("workbench-{name}"), &bench.window()) {
        println!("kerf-app picture: {}", path.display());
    }
}

/// The bench, by pointer alone.
///
/// # The bench, worked by hand
///
/// The catalogue gives a 4x4 as `w4` square and a 2x4 as `t2` by `w2`
/// (3 1/2 in, and 1 1/2 in by 3 1/2 in); each part is put down 24 in long.
/// A sheet of 3/4 plywood is put down 24 in by 24 in, `t` thick. Leg 1
/// stands where the toolbar's turn leaves it, its low corner at
/// `(x0, y0, 0)`; everything else is placed from it.
///
/// - **Legs**: four 4x4s standing, each **30 in** (leg 1 pulled up 6 in,
///   the rest copies). They stand at the corners of a 36 in by 24 in
///   footprint: along X from `x0` and from `x0 + 36 - 3 1/2 = x0 + 32 1/2`,
///   along Y from `y0` and from `y0 + 24 - 3 1/2 = y0 + 20 1/2`.
/// - **Long aprons**: 2x4s on edge between the legs along X,
///   `36 - 2 x 3 1/2 = 29 in` between the legs' faces, from `x0 + 3 1/2`.
///   Their tops are level with the legs' tops, so they stand from
///   `30 - 3 1/2 = 26 1/2 in` to 30 in, and their outer faces are flush
///   with the legs': the near one from `y0` to `y0 + 1 1/2`, the far one
///   from `y0 + 24 - 1 1/2 = y0 + 22 1/2` to `y0 + 24`.
/// - **Long stretchers**: the same, 6 in off the floor, from 6 in to
///   `6 + 3 1/2 = 9 1/2 in`.
/// - **Short aprons**: 2x4s on edge between the legs along Y,
///   `24 - 2 x 3 1/2 = 17 in`, from `y0 + 3 1/2` to `y0 + 20 1/2`, flush
///   outside, from `x0` to `x0 + 1 1/2` and from `x0 + 36 - 1 1/2 =
///   x0 + 34 1/2` to `x0 + 36`, tops level with the legs'.
/// - **Top**: the sheet as it comes, 24 in wide, pulled from 24 in to
///   **36 in** long, lying on the legs from `x0` and `y0`, from 30 in to
///   `30 + t`.
///
/// Where a rail's end meets a leg there is a mortise and tenon, 4 x 2 + 2 x
/// 2 = 12 of them; where the top lies on the frame a butt, on the 4 legs
/// and the 4 aprons: 20 joints.
///
/// # How it is built
///
/// Leg 1 is put down, turned upright and pulled up. The near long apron is
/// put down, turned on edge, dragged against leg 1 flush with its outer
/// face, lifted level with its top, and pulled to 29 in against leg 2,
/// which is leg 1 duplicated and dragged to `x0 + 32 1/2`. The near long
/// stretcher is that apron duplicated, lowered to 6 in and dragged under
/// it. Its four joints made, the near side (two legs, apron, stretcher) is
/// mirrored along Y: the copy lands against it, its legs from
/// `y0 + 3 1/2`, with the four joints copied, and is dragged
/// `20 1/2 - 3 1/2 = 17 in` along Y to its place. A short apron is put
/// down, turned to run along Y on edge, dragged against leg 1 flush
/// outside, lifted, and pulled to 17 in against the far leg; mirrored along
/// X it lands against itself, from `x0 + 1 1/2`, and is dragged
/// `34 1/2 - 1 1/2 = 33 in` along X. The top is let go on leg 1, dragged
/// flush with the frame and pulled to 36 in.
///
/// # The cut list, by hand
///
/// A tenon as the mortise and tenon works it out: a third of the thinner
/// of the rail and the leg, `1 1/2 / 3 = 1/2 in` thick, and five times
/// that, `2 1/2 in`, long. Each rail grows one at both ends,
/// `2 x 2 1/2 = 5 in`. A butt grows nothing. The lines go by the wood's
/// name, then the stock's, then longest first:
///
/// | Wood | Stock | Qty | Thick | Wide | To cut | Shoulders |
/// | --- | --- | --- | --- | --- | --- | --- |
/// | Fir plywood | 3/4 plywood | 1 | t | 24 | 36 | 36 |
/// | Spruce-pine-fir | 2x4 | 4 | 1 1/2 | 3 1/2 | 29 + 5 = 34 | 29 |
/// | Spruce-pine-fir | 2x4 | 2 | 1 1/2 | 3 1/2 | 17 + 5 = 22 | 17 |
/// | Spruce-pine-fir | 4x4 | 4 | 3 1/2 | 3 1/2 | 30 | 30 |
#[test]
#[expect(clippy::too_many_lines, reason = "one build, step by step")]
fn the_workbench_is_built_by_pointer_alone() {
    let started = Instant::now();
    let mut bench = Bench::new("workbench-by-pointer");
    assert!(bench.parts().is_empty());

    // ----- Leg 1 ----------------------------------------------------------
    let middle = bench.view_rect().center();
    let leg_1 = put_down(&mut bench, "4x4", middle);
    quarter_turn(&mut bench, Axis::Y);
    let four = size(&bench, leg_1);
    let w4 = four.width;
    assert_eq!(four.thickness, w4, "a 4x4 is square");
    assert_eq!(four.length, inches(24), "as it is put down");
    let at = box_of(&bench, leg_1).min;
    let (x0, y0) = (at.x, at.y);
    assert_eq!(at.z, ZERO, "it stands on the floor");
    let leg_height = inches(30);
    let top_of_leg_1 = Point3::new(halfway(x0, w4), halfway(y0, w4), leg_height);
    let said = pull(&mut bench, leg_1, top_of_leg_1);
    assert!(said.starts_with("4x4: length 30\""), "{said}");
    assert_eq!(
        box_of(&bench, leg_1),
        boxed([x0, y0, ZERO], [w4, w4, leg_height])
    );

    // ----- The near long apron, and leg 2 ----------------------------------
    let corner = point_mm(Point3::new(x0, y0, ZERO));
    let away = bench.seen_at([corner[0] + 300.0, corner[1] - 400.0, 0.0]);
    let apron_near = put_down(&mut bench, "2x4", away);
    let two = size(&bench, apron_near);
    let (t2, w2) = (two.thickness, two.width);
    quarter_turn(&mut bench, Axis::X);
    let rail_x = add(x0, w4);
    let said = drag_to(&mut bench, apron_near, rail_x, y0);
    assert!(
        said.contains("Snapped: against 4x4, flush with 4x4."),
        "{said}"
    );
    let apron_height = less(leg_height, w2);
    let said = lift_to(&mut bench, apron_near, apron_height);
    assert!(said.contains("Snapped: flush with 4x4."), "{said}");
    assert!(said.contains(NEXT_LIFT_SWITCH), "{said}");

    let leg_far_x = add(x0, less(inches(36), w4));
    click_part(&mut bench, leg_1);
    let duplicate = words(&bench, &Offer::Duplicate);
    bench.press_tool(&duplicate);
    let leg_2 = *bench.parts().last().expect("the copy");
    drag_to(&mut bench, leg_2, leg_far_x, y0);
    assert_eq!(
        box_of(&bench, leg_2),
        boxed([leg_far_x, y0, ZERO], [w4, w4, leg_height])
    );

    let between_x = less(inches(36), add(w4, w4));
    assert_eq!(between_x, inches(29));
    let said = pull(
        &mut bench,
        apron_near,
        Point3::new(leg_far_x, halfway(y0, t2), halfway(apron_height, w2)),
    );
    assert!(
        said.contains("length 29\". Snapped: against 4x4."),
        "{said}"
    );
    assert_eq!(
        box_of(&bench, apron_near),
        boxed([rail_x, y0, apron_height], [between_x, t2, w2])
    );

    // ----- The near long stretcher ------------------------------------------
    let stretcher_height = inches(6);
    bench.press_tool(&duplicate);
    let stretcher_near = *bench.parts().last().expect("the copy");
    lift_to(&mut bench, stretcher_near, stretcher_height);
    drag_to(&mut bench, stretcher_near, rail_x, y0);
    assert_eq!(
        box_of(&bench, stretcher_near),
        boxed([rail_x, y0, stretcher_height], [between_x, t2, w2])
    );

    for rail in [apron_near, stretcher_near] {
        for leg in [leg_1, leg_2] {
            join(&mut bench, rail, leg, "Mortise and tenon");
        }
    }
    assert_eq!(bench.session().document().joints().len(), 4);

    // ----- The far side, mirrored --------------------------------------------
    click_nothing(&mut bench);
    let several = words(&bench, &Offer::SelectSeveral);
    bench.press_tool(&several);
    let near_side = [leg_1, leg_2, apron_near, stretcher_near];
    for part in near_side {
        click_part(&mut bench, part);
    }
    bench.press_tool(&several);
    let mut picked = near_side.map(PartId::get);
    picked.sort_unstable();
    assert_eq!(bench.selected(), picked);
    mirror(&mut bench, Axis::Y);
    let copies: Vec<PartId> = bench.parts()[4..].to_vec();
    // The copies come in the order of what they copy: leg 1, the apron,
    // leg 2, the stretcher.
    let [leg_3, apron_far, leg_4, stretcher_far] = copies[..] else {
        panic!("four copies: {copies:?}");
    };
    assert_eq!(
        bench.selected(),
        copies.iter().map(|part| part.get()).collect::<Vec<_>>(),
        "the copies are selected"
    );
    assert_eq!(bench.session().document().joints().len(), 8);
    assert_eq!(box_of(&bench, leg_3).min.y, add(y0, w4), "against it");
    let leg_far_y = add(y0, less(inches(24), w4));
    assert_eq!(less(leg_far_y, add(y0, w4)), inches(17));
    drag(&mut bench, leg_3, [ZERO, inches(17), ZERO]);
    let rail_far_y = add(y0, less(inches(24), t2));
    for (part, expected) in [
        (leg_3, boxed([x0, leg_far_y, ZERO], [w4, w4, leg_height])),
        (
            leg_4,
            boxed([leg_far_x, leg_far_y, ZERO], [w4, w4, leg_height]),
        ),
        (
            apron_far,
            boxed([rail_x, rail_far_y, apron_height], [between_x, t2, w2]),
        ),
        (
            stretcher_far,
            boxed([rail_x, rail_far_y, stretcher_height], [between_x, t2, w2]),
        ),
    ] {
        assert_eq!(box_of(&bench, part), expected, "{part}");
    }

    // ----- The short aprons -------------------------------------------------
    click_nothing(&mut bench);
    let away = bench.seen_at([corner[0] + 300.0, corner[1] - 400.0, 0.0]);
    let short_near = put_down(&mut bench, "2x4", away);
    quarter_turn(&mut bench, Axis::Z);
    quarter_turn(&mut bench, Axis::Y);
    let short_y = add(y0, w4);
    let said = drag_to(&mut bench, short_near, x0, short_y);
    assert!(
        said.contains("Snapped: flush with 4x4, against 4x4."),
        "{said}"
    );
    lift_to(&mut bench, short_near, apron_height);
    let said = pull(
        &mut bench,
        short_near,
        Point3::new(halfway(x0, t2), leg_far_y, halfway(apron_height, w2)),
    );
    assert!(
        said.contains("length 17\". Snapped: against 4x4."),
        "{said}"
    );
    let between_y = less(inches(24), add(w4, w4));
    assert_eq!(between_y, inches(17));
    assert_eq!(
        box_of(&bench, short_near),
        boxed([x0, short_y, apron_height], [t2, between_y, w2])
    );
    mirror(&mut bench, Axis::X);
    let short_far = *bench.parts().last().expect("the copy");
    assert_eq!(box_of(&bench, short_far).min.x, add(x0, t2), "against it");
    let short_far_x = add(x0, less(inches(36), t2));
    assert_eq!(less(short_far_x, add(x0, t2)), inches(33));
    drag(&mut bench, short_far, [inches(33), ZERO, ZERO]);
    assert_eq!(
        box_of(&bench, short_far),
        boxed([short_far_x, short_y, apron_height], [t2, between_y, w2])
    );
    for (rail, leg) in [
        (short_near, leg_1),
        (short_near, leg_3),
        (short_far, leg_2),
        (short_far, leg_4),
    ] {
        join(&mut bench, rail, leg, "Mortise and tenon");
    }
    assert_eq!(bench.session().document().joints().len(), 12);

    // ----- The top ------------------------------------------------------------
    let on_leg = bench.seen_at(point_mm(top_of_leg_1));
    let top = put_down(&mut bench, "plywood-3/4", on_leg);
    let sheet = size(&bench, top);
    let t = sheet.thickness;
    assert_eq!((sheet.width, sheet.length), (inches(24), inches(24)));
    assert_eq!(box_of(&bench, top).min.z, leg_height, "it lies on the leg");
    let said = drag_to(&mut bench, top, x0, y0);
    assert!(said.contains("Snapped: flush with 4x4."), "{said}");
    let said = pull(
        &mut bench,
        top,
        Point3::new(
            add(x0, inches(36)),
            halfway(y0, inches(24)),
            halfway(leg_height, t),
        ),
    );
    assert!(
        said.contains("length 36\". Snapped: flush with 4x4."),
        "{said}"
    );
    assert_eq!(
        box_of(&bench, top),
        boxed([x0, y0, leg_height], [inches(36), inches(24), t])
    );
    for part in [
        leg_1, leg_2, leg_3, leg_4, apron_near, apron_far, short_near, short_far,
    ] {
        join(&mut bench, top, part, "Butt");
    }
    assert_eq!(bench.session().document().joints().len(), 20);

    // ----- Two layers: the top on a layer of its own ---------------------------
    bench.click("Add layer");
    click_part(&mut bench, top);
    assert_eq!(bench.selected(), [top.get()]);
    let combo = bench
        .harness
        .get_by_role_and_label(egui::Role::ComboBox, "Layer");
    let under = combo.rect();
    combo.click();
    bench.harness.run();
    let choice = bench
        .harness
        .query_all_by_label("Layer 2")
        .find(|node| {
            let at = node.rect();
            at.top() >= under.bottom()
                && at.left() >= under.left() - 4.0
                && at.right() <= under.right() + 4.0
        })
        .expect("Layer 2 in the drop-down")
        .rect()
        .center();
    bench.click_at(choice, NONE);
    let document = bench.session().document().clone();
    for part in document.parts() {
        let layer = LayerId::new(if part.id == top { 2 } else { 1 });
        assert_eq!(part.layer, layer, "{}", part.id);
    }

    // ----- What it comes to -------------------------------------------------
    assert_eq!(document.parts().len(), 11);
    let warned = warnings(&document);
    assert!(warned.is_empty(), "{warned:#?}");
    let derived = derive(&document, &Registry::builtin());
    for joint in document.joints() {
        assert_eq!(
            derived.joints.get(&joint.id).map(|worked| &worked.state),
            Some(&JointState::Fits),
            "{}",
            joint.id
        );
    }
    let list = cut_list(&document, &derived, &Scope::Project);
    let lines: Vec<_> = list
        .lines
        .iter()
        .map(|line| {
            (
                line.species.clone(),
                line.stock.clone(),
                line.parts.len(),
                line.to_cut.thickness,
                line.to_cut.width,
                line.to_cut.length,
                line.stored.length,
            )
        })
        .collect();
    let tenons = inches(5);
    let (plywood, spf) = (SpeciesId::new("fir-plywood"), SpeciesId::new("spf"));
    let (two_by_four, four_by_four) = (StockId::new("2x4"), StockId::new("4x4"));
    assert_eq!(
        lines,
        [
            (
                plywood,
                StockId::new("plywood-3/4"),
                1,
                t,
                inches(24),
                inches(36),
                inches(36),
            ),
            (
                spf.clone(),
                two_by_four.clone(),
                4,
                t2,
                w2,
                add(inches(29), tenons),
                inches(29),
            ),
            (
                spf.clone(),
                two_by_four,
                2,
                t2,
                w2,
                add(inches(17), tenons),
                inches(17),
            ),
            (spf, four_by_four, 4, w4, w4, inches(30), inches(30)),
        ]
    );

    // ----- The pictures --------------------------------------------------------
    click_nothing(&mut bench);
    let frame = words(&bench, &Offer::FrameAll);
    bench.press_tool(&frame);
    picture(&mut bench, "1-the-workbench-built-by-pointer");
    let xray = words(&bench, &Offer::XRay);
    bench.press_tool(&xray);
    picture(&mut bench, "2-the-workbench-in-x-ray");
    bench.press_tool(&xray);

    // ----- Saved, and opened again ------------------------------------------------
    bench.choose("File", "Save");
    assert_eq!(*bench.dialog(), Dialog::SaveFile { then: None });
    bench.click("Save");
    let name = format!("{UNTITLED}.{}", kerf_io::EXTENSION);
    assert_eq!(bench.status(), format!("Saved {name}."));
    assert!(bench.folder.path().join(&name).is_file());
    bench.choose("File", "New");
    assert!(bench.session().document().parts().is_empty());
    bench.choose("File", "Open\u{2026}");
    assert_eq!(*bench.dialog(), Dialog::OpenFile);
    bench.click(&name);
    bench.click("Open");
    assert_eq!(bench.status(), format!("Opened {name}."));
    assert_eq!(*bench.session().document(), document, "the same document");

    // ----- By pointer alone ---------------------------------------------------------
    assert_eq!(
        bench.app().keys_heard(),
        0,
        "no key was pressed and nothing was typed"
    );
    println!(
        "kerf-app: the workbench by pointer took {:.1} s",
        started.elapsed().as_secs_f64()
    );
}

/// The count the workbench test holds to nothing does count: a key press,
/// and text typed into a field, each add to it.
#[test]
fn the_window_counts_the_keys_it_hears() {
    let mut bench = Bench::new("workbench-keys-counted");
    assert_eq!(bench.app().keys_heard(), 0);
    bench.press(egui::Key::Escape);
    let pressed = bench.app().keys_heard();
    assert!(pressed > 0, "a key press is heard");
    bench
        .harness
        .get_by_label("Search the library")
        .type_text("oak");
    bench.harness.run();
    assert!(bench.app().keys_heard() > pressed, "typed text is heard");
}
