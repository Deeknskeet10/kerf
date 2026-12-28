// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the session does, with no window.
//!
//! Sizes of stock are read from the built-in catalogue and never written
//! here: where a test needs a number it works it out from the catalogue's
//! own, and says how.

use std::collections::BTreeSet;
use std::fs;
use std::time::Duration;

use kerf_catalog::Catalog;
use kerf_core::{
    Axis, Length, ModelError, Orientation, PartId, Point3, Side, Sizing, SpeciesId, StockId, Units,
    Visibility, size_notes,
};
use kerf_geom::{Extent, extent, overlaps};
use kerf_io::Autosave;

mod arranging;
mod copying;
mod joining;
mod keeping;
mod lengthening;
mod sizing;
mod woods;

use super::place::{gap, lying_flat};
use super::*;
use crate::test_folder::TestFolder;

/// One inch, in nanometres: 25.4 mm.
const INCH: i64 = 25_400_000;

fn catalog() -> Catalog {
    Catalog::builtin().expect("the built-in catalogue loads")
}

/// A session on an empty project that keeps its copies of unsaved work in
/// the test's own folder.
fn session_in(folder: &TestFolder) -> Session {
    let copies = Autosave::in_folder(folder.path().join("copies"));
    Session::new(catalog(), Some(copies)).expect("an empty project")
}

fn stock(key: &str) -> Stock {
    catalog()
        .stock(&StockId::new(key))
        .unwrap_or_else(|| panic!("the catalogue has {key}"))
        .clone()
}

fn add(session: &mut Session, key: &str) -> PartId {
    session
        .add_from_library(&StockId::new(key))
        .unwrap_or_else(|error| panic!("{key} is added: {error}"))
}

/// The exact box of a part that stands square.
fn box_of(session: &Session, part: PartId) -> Extent {
    let document = session.document();
    let held = document.part(part).expect("the part is in the project");
    let size = document.size_of(part).expect("the part has a size");
    extent(size, &held.placement).expect("a part that stands square has an exact box")
}

fn selected(session: &Session) -> Vec<u64> {
    session.selection().iter().map(|part| part.get()).collect()
}

/// The app opens on an empty project in fractional inches, with the
/// catalogue's usual wood and one layer, that has nothing to save.
#[test]
fn a_new_session_is_an_empty_project_with_nothing_to_save() {
    let folder = TestFolder::new("session-new");
    let session = session_in(&folder);
    let document = session.document();
    assert!(document.parts().is_empty());
    assert_eq!(document.units(), Units::FractionalInches);
    assert_eq!(
        document.default_species(),
        &catalog().default_species().id,
        "the project's usual wood is the catalogue's"
    );
    let names: Vec<&str> = document
        .layers()
        .iter()
        .map(|layer| layer.name.as_str())
        .collect();
    assert_eq!(names, ["Layer 1"]);
    assert_eq!(session.current_layer(), document.layers()[0].id);
    assert!(
        !session.is_changed(),
        "an empty project has nothing to lose"
    );
    assert_eq!(session.name(), "Untitled");
    assert_eq!(session.path(), None);
    assert!(session.selection().is_empty());
    assert_eq!((session.undo_label(), session.redo_label()), (None, None));
}

/// Required test a. One 2x4 from the library is one part: in the current
/// layer, with the catalogue's section and starting length, lying flat
/// along X with its lowest corner at the origin, and selected. A second
/// lands clear of the first.
///
/// By hand, with T, W and L the thickness, width and starting length the
/// catalogue gives a 2x4: lying flat, the part reaches L along X, W along
/// Y and T along Z, so its box is (0, 0, 0) to (L, W, T). The second part
/// would land on the first, so it moves along Y to one inch beyond the
/// first's far side: its box is (0, W + 1 in, 0) to (L, 2 W + 1 in, T).
#[test]
fn a_part_from_the_library_lies_on_the_ground_in_the_current_layer_and_is_selected() {
    let folder = TestFolder::new("session-add");
    let mut session = session_in(&folder);
    let offered = stock("2x4");
    let (thickness, width) = (
        offered.thickness.fixed().expect("a 2x4 has a thickness"),
        offered.width.fixed().expect("a 2x4 has a width"),
    );
    let length = offered.suggested_length;

    let first = add(&mut session, "2x4");
    let document = session.document();
    assert_eq!(document.parts().len(), 1);
    let part = document.part(first).expect("the part is in the project");
    assert_eq!(part.layer, session.current_layer());
    assert_eq!(part.stock, offered.id);
    assert_eq!(part.name, offered.name);
    assert_eq!((part.width, part.thickness), (Sizing::Stock, Sizing::Stock));
    let size = document.size_of(first).expect("the part has a size");
    assert_eq!(
        (size.thickness, size.width, size.length),
        (thickness, width, length)
    );
    assert_eq!(
        part.placement.orientation,
        Orientation::from_square(lying_flat())
    );
    assert_eq!(
        box_of(&session, first),
        Extent {
            min: Point3::default(),
            max: Point3::new(length, width, thickness),
        },
        "flat along X, resting on the ground, lowest corner at the origin"
    );
    assert_eq!(selected(&session), [first.get()]);
    assert_eq!(session.undo_label(), Some("Add 2x4"));
    assert!(session.is_changed());

    let second = add(&mut session, "2x4");
    assert_eq!(session.document().parts().len(), 2);
    let (one, two) = (box_of(&session, first), box_of(&session, second));
    assert!(!overlaps(one, two), "{one:?} and {two:?}");
    let beside = Length::from_nm(width.nm() + INCH);
    assert_eq!(
        two,
        Extent {
            min: Point3::new(Length::ZERO, beside, Length::ZERO),
            max: Point3::new(length, Length::from_nm(beside.nm() + width.nm()), thickness),
        }
    );
    assert_eq!(
        selected(&session),
        [second.get()],
        "the new part is selected"
    );
}

/// Parts of other stock keep clear of everything that is there, each on
/// the ground, whatever layer the others are in and whether or not it is
/// shown. The gap follows the units: an inch, or 25 mm.
#[test]
fn every_new_part_lands_clear_of_all_the_others() {
    let folder = TestFolder::new("session-clear");
    let mut session = session_in(&folder);
    assert_eq!(gap(Units::FractionalInches), Length::from_nm(INCH));
    assert_eq!(gap(Units::DecimalInches), Length::from_nm(INCH));
    assert_eq!(gap(Units::Millimetres), Length::from_nm(25_000_000));

    let mut parts = vec![add(&mut session, "2x4"), add(&mut session, "plywood-3/4")];
    // The parts so far go out of sight. They still take up their room.
    let first_layer = session.current_layer();
    session
        .set_visibility(first_layer, Visibility::Hidden)
        .expect("the layer is hidden");
    session.add_layer().expect("a second layer");
    session
        .set_units(Units::Millimetres)
        .expect("the units change");
    parts.push(add(&mut session, "4x4"));
    parts.push(add(&mut session, "1x6"));

    let boxes: Vec<Extent> = parts.iter().map(|part| box_of(&session, *part)).collect();
    for (place, one) in boxes.iter().enumerate() {
        assert_eq!(one.min.z, Length::ZERO, "part {place} rests on the ground");
        assert_eq!(one.min.x, Length::ZERO, "part {place} starts at X = 0");
        for other in &boxes[place + 1..] {
            assert!(!overlaps(*one, *other), "{one:?} and {other:?}");
        }
    }
    // Each is one gap beyond the one before: an inch for the sheet, which
    // was added in inches, and 25 mm for the two added in millimetres.
    let gaps: Vec<i64> = boxes
        .windows(2)
        .map(|pair| pair[1].min.y.nm() - pair[0].max.y.nm())
        .collect();
    assert_eq!(gaps, [INCH, 25_000_000, 25_000_000]);
}

/// A part that stands at a free angle has no exact box, so a new part
/// keeps clear of everything it could reach: its three sizes added
/// together, out from its origin.
#[test]
fn a_new_part_keeps_clear_of_a_part_at_a_free_angle() {
    let folder = TestFolder::new("session-free-angle");
    let mut session = session_in(&folder);
    let tilted = add(&mut session, "2x4");
    let held = session.document().part(tilted).expect("the part").clone();
    let size = session.document().size_of(tilted).expect("its size");
    let mut placement = held.placement.clone();
    placement.orientation = placement
        .orientation
        .turned(Axis::Z, kerf_core::Angle::from_degrees(30));
    session
        .editor
        .run(
            "Tilt",
            Command::SetPlacement {
                part: tilted,
                placement: placement.clone(),
            },
        )
        .expect("the part is tilted");
    assert_eq!(
        extent(size, &placement),
        None,
        "the test needs a free angle"
    );

    let next = add(&mut session, "2x4");
    // By hand: the tilted part's origin is at Y = W / 2, where the first
    // part's bottom end was centred, and it reaches L + W + T from there.
    let reach = size.length.nm() + size.width.nm() + size.thickness.nm();
    let far_side = placement.origin.y.nm() + reach;
    assert_eq!(placement.origin.y.nm(), size.width.nm() / 2);
    assert_eq!(box_of(&session, next).min.y.nm(), far_side + INCH);
}

/// A locked layer takes no new part: the model refuses, in its own words,
/// and nothing has changed.
#[test]
fn a_locked_current_layer_refuses_a_new_part_in_the_models_words() {
    let folder = TestFolder::new("session-locked");
    let mut session = session_in(&folder);
    let layer = session.current_layer();
    session.set_locked(layer, true).expect("the layer locks");
    let before = session.revision();

    let refused = session
        .add_from_library(&StockId::new("2x4"))
        .expect_err("a locked layer takes no part");
    assert!(
        matches!(refused, SessionError::Model(ModelError::LayerLocked { layer: locked, .. }) if locked == layer),
        "{refused:?}"
    );
    assert_eq!(refused.to_string(), "the layer \"Layer 1\" is locked");
    assert!(session.document().parts().is_empty());
    assert_eq!(session.revision(), before);
    assert!(session.selection().is_empty());

    let unknown = session
        .add_from_library(&StockId::new("no-such-stock"))
        .expect_err("the library has no such stock");
    assert_eq!(
        unknown.to_string(),
        "the library has no stock with the key \"no-such-stock\""
    );
}

/// A part in a locked layer can be selected and cannot be changed: every
/// change is refused by the model and the part stays as it was.
#[test]
fn a_part_in_a_locked_layer_can_be_selected_and_cannot_be_changed() {
    let folder = TestFolder::new("session-locked-part");
    let mut session = session_in(&folder);
    let part = add(&mut session, "2x4");
    let layer = session.current_layer();
    session.set_locked(layer, true).expect("the layer locks");
    session.select_only(part);
    assert_eq!(
        selected(&session),
        [part.get()],
        "locked parts can be picked"
    );

    let before = session.document().clone();
    let locked = |refused: SessionError| {
        assert_eq!(refused.to_string(), "the layer \"Layer 1\" is locked");
    };
    locked(
        session
            .set_position(part, Axis::X, Length::from_nm(INCH))
            .expect_err("a locked part does not move"),
    );
    locked(
        session
            .set_length(part, Length::from_nm(10 * INCH))
            .expect_err("nor change length"),
    );
    locked(session.delete_selected().expect_err("nor go away"));
    locked(
        session
            .rename_part(part, "Leg")
            .expect_err("nor change name"),
    );
    assert_eq!(session.document(), &before);
}

/// The sizes of a part. A width that is not the stock's is the part's own,
/// and the model says what that means; the stock's own size typed in, or
/// the way back, makes it the stock's again.
///
/// By hand: the stock's width W less one inch is narrower than the stock,
/// so the part is ripped from W to W - 1 in.
#[test]
fn a_side_is_the_stocks_or_the_parts_own() {
    let folder = TestFolder::new("session-sides");
    let mut session = session_in(&folder);
    let part = add(&mut session, "2x4");
    let offered = stock("2x4");
    let width = offered.width.fixed().expect("a 2x4 has a width");
    let narrower = Length::from_nm(width.nm() - INCH);
    let held = |session: &Session| session.document().part(part).expect("the part").clone();

    session
        .set_side(part, Side::Width, narrower)
        .expect("a narrower width");
    assert_eq!(held(&session).width, Sizing::Own(narrower));
    assert_eq!(
        side_source(&held(&session), &offered, Side::Width),
        SideSource::OwnInsteadOfStock
    );
    assert_eq!(
        size_notes(&held(&session), &offered),
        [kerf_core::SizeNote::Ripped {
            from: width,
            to: narrower
        }]
    );
    assert_eq!(session.undo_label(), Some("Set width"));

    // Typing the stock's own width is the stock's size again, not a size
    // of the part's own that happens to match.
    session
        .set_side(part, Side::Width, width)
        .expect("the stock's width");
    assert_eq!(held(&session).width, Sizing::Stock);
    assert_eq!(
        side_source(&held(&session), &offered, Side::Width),
        SideSource::FromStock
    );

    session
        .set_side(part, Side::Thickness, Length::from_nm(INCH))
        .expect("a thickness of its own");
    assert_eq!(held(&session).thickness, Sizing::Own(Length::from_nm(INCH)));
    session
        .use_stock_size(part, Side::Thickness)
        .expect("back to the stock's");
    assert_eq!(held(&session).thickness, Sizing::Stock);
    assert_eq!(session.undo_label(), Some("Use the stock's thickness"));

    // A size of nothing is the model's to refuse.
    let before = session.document().clone();
    session
        .set_side(part, Side::Width, Length::ZERO)
        .expect_err("no width at all");
    session
        .set_length(part, Length::from_nm(-INCH))
        .expect_err("a length below nothing");
    assert_eq!(session.document(), &before);

    // A sheet's width is the user's to choose: it is never "the stock's".
    let sheet = add(&mut session, "plywood-3/4");
    let plywood = stock("plywood-3/4");
    let held = |session: &Session| session.document().part(sheet).expect("the sheet").clone();
    assert_eq!(
        side_source(&held(&session), &plywood, Side::Width),
        SideSource::Free
    );

    // Its thickness comes within a range (18.65 mm to 19.45 mm for 3/4
    // plywood). A new part takes the sheet as it comes. A sheet measured at
    // 3/4 in, which is 19,050,000 nm and inside the range, is the part's
    // own size with nothing to say about it: it is the sheet as it comes,
    // not "thicker than its stock".
    let kerf_core::Dimension::Range { least, most } = plywood.thickness else {
        panic!("a sheet comes within a range of thickness");
    };
    let measured = Length::from_nm(3 * INCH / 4);
    assert!(least < measured && measured < most);
    assert_eq!(
        side_source(&held(&session), &plywood, Side::Thickness),
        SideSource::FromStock
    );
    session
        .set_side(sheet, Side::Thickness, measured)
        .expect("the thickness the sheet measures");
    assert_eq!(held(&session).thickness, Sizing::Own(measured));
    assert_eq!(
        side_source(&held(&session), &plywood, Side::Thickness),
        SideSource::OwnInsteadOfStock
    );
    assert_eq!(size_notes(&held(&session), &plywood), []);
    // The way back is to the sheet as it comes, drawn at the least.
    session
        .use_stock_size(sheet, Side::Thickness)
        .expect("back to the sheet as it comes");
    assert_eq!(held(&session).thickness, Sizing::Stock);
    assert_eq!(held(&session).size(&plywood).thickness, least);
}

/// A part's position is that of its lowest corner, and typing one moves
/// the part without turning it.
///
/// By hand: a new part's lowest corner is at the origin. X = 10 in moves
/// it by 10 in along X; then Z = 3 in lifts it 3 in. Its origin, the
/// middle of its bottom end, moves by the same, so it ends 10 in further
/// along X and 3 in higher than it began.
#[test]
fn a_position_is_the_lowest_corner_and_typing_one_moves_the_part() {
    let folder = TestFolder::new("session-position");
    let mut session = session_in(&folder);
    let part = add(&mut session, "2x4");
    let began = session.document().part(part).expect("the part").clone();
    assert_eq!(
        session.position_of(part),
        Some((Point3::default(), Anchor::LowestCorner))
    );

    session
        .set_position(part, Axis::X, Length::from_nm(10 * INCH))
        .expect("the part moves along X");
    session
        .set_position(part, Axis::Z, Length::from_nm(3 * INCH))
        .expect("the part moves up");
    assert_eq!(
        session.position_of(part),
        Some((
            Point3::from_nm(10 * INCH, 0, 3 * INCH),
            Anchor::LowestCorner
        ))
    );
    let now = session.document().part(part).expect("the part");
    assert_eq!(now.placement.orientation, began.placement.orientation);
    assert_eq!(
        now.placement.origin,
        Point3::from_nm(
            began.placement.origin.x.nm() + 10 * INCH,
            began.placement.origin.y.nm(),
            began.placement.origin.z.nm() + 3 * INCH
        )
    );
    assert_eq!(session.undo_label(), Some("Move part"));

    let nowhere = session
        .set_position(PartId::new(99), Axis::X, Length::ZERO)
        .expect_err("no such part");
    assert_eq!(nowhere.to_string(), "part 99 is not in the project");
}

/// Required test c. Switching the units there and back leaves the project
/// file's text as it was, and one switch changes only the `units` line.
#[test]
fn switching_units_changes_only_the_units_line_and_switching_back_changes_nothing() {
    let folder = TestFolder::new("session-units");
    let mut session = session_in(&folder);
    let part = add(&mut session, "2x4");
    add(&mut session, "plywood-3/4");
    // A length that millimetres cannot write in a few digits.
    session
        .set_length(part, Length::from_nm(723_900_000 + 396_875))
        .expect("a length");
    let inches = kerf_io::to_text(session.document());

    session.set_units(Units::Millimetres).expect("millimetres");
    assert_eq!(session.document().units(), Units::Millimetres);
    assert_eq!(session.undo_label(), Some("Show millimetres"));
    let metric = kerf_io::to_text(session.document());
    let differing: Vec<(&str, &str)> = inches
        .lines()
        .zip(metric.lines())
        .filter(|(before, after)| before != after)
        .collect();
    assert_eq!(inches.lines().count(), metric.lines().count());
    assert_eq!(differing.len(), 1, "{differing:?}");
    let (before, after) = differing[0];
    assert!(
        before.starts_with("units = ") && after.starts_with("units = "),
        "{before:?} became {after:?}"
    );

    session
        .set_units(Units::DecimalInches)
        .expect("decimal inches");
    session
        .set_units(Units::FractionalInches)
        .expect("fractional inches");
    assert_eq!(kerf_io::to_text(session.document()), inches);
}

/// Required test d, the session's share. Hiding a layer takes its parts
/// out of the selection, and so does ghosting one. They do not come back
/// into it when the layer is shown again, and none can be selected while
/// it is out of sight.
#[test]
fn parts_that_cannot_be_picked_leave_the_selection() {
    let folder = TestFolder::new("session-hide");
    let mut session = session_in(&folder);
    let first_layer = session.current_layer();
    let hidden = add(&mut session, "2x4");
    let second_layer = session.add_layer().expect("a second layer");
    let ghost = add(&mut session, "2x4");
    let third_layer = session.add_layer().expect("a third layer");
    let shown = add(&mut session, "2x4");
    assert_eq!(session.current_layer(), third_layer);

    session.select_all();
    assert_eq!(selected(&session), [hidden.get(), ghost.get(), shown.get()]);

    session
        .set_visibility(first_layer, Visibility::Hidden)
        .expect("the first layer is hidden");
    assert_eq!(selected(&session), [ghost.get(), shown.get()]);
    session
        .set_visibility(second_layer, Visibility::Ghosted)
        .expect("the second layer is ghosted");
    assert_eq!(selected(&session), [shown.get()]);

    // Neither can be picked: not alone, not added, not with everything.
    for part in [hidden, ghost] {
        assert!(!session.can_select(part));
        session.toggle(part);
        assert_eq!(selected(&session), [shown.get()]);
    }
    session.select_only(hidden);
    assert!(session.selection().is_empty());
    session.select_all();
    assert_eq!(selected(&session), [shown.get()]);

    // Undo brings the layer back into sight, not its parts into the
    // selection.
    assert_eq!(
        session.undo().expect("undo"),
        Some("Ghost layer".to_owned())
    );
    assert_eq!(session.undo().expect("undo"), Some("Hide layer".to_owned()));
    assert_eq!(selected(&session), [shown.get()]);
    assert!(session.can_select(hidden) && session.can_select(ghost));

    // Redo hides the layer again, and a part selected meanwhile leaves.
    session.toggle(hidden);
    assert_eq!(selected(&session), [hidden.get(), shown.get()]);
    assert_eq!(session.redo().expect("redo"), Some("Hide layer".to_owned()));
    assert_eq!(selected(&session), [shown.get()]);
}

/// Picking with the keyboard and with Ctrl held.
#[test]
fn the_selection_is_picked_one_part_at_a_time_or_added_to() {
    let folder = TestFolder::new("session-select");
    let mut session = session_in(&folder);
    let parts = [
        add(&mut session, "2x4"),
        add(&mut session, "1x6"),
        add(&mut session, "4x4"),
    ];
    let numbers = parts.map(PartId::get);

    session.select_only(parts[0]);
    assert_eq!(selected(&session), [numbers[0]]);
    session.toggle(parts[2]);
    assert_eq!(selected(&session), [numbers[0], numbers[2]]);
    session.toggle(parts[0]);
    assert_eq!(selected(&session), [numbers[2]]);
    session.clear_selection();
    assert!(session.selection().is_empty());
    session.select_only(PartId::new(99));
    assert!(session.selection().is_empty(), "no such part");

    // Forward from nothing is the first part, and round the end.
    for expected in [0, 1, 2, 0] {
        session.select_neighbour(true, false);
        assert_eq!(selected(&session), [numbers[expected]]);
    }
    // Back from the first is the last.
    for expected in [2, 1, 0, 2] {
        session.select_neighbour(false, false);
        assert_eq!(selected(&session), [numbers[expected]]);
    }
    session.clear_selection();
    session.select_neighbour(false, false);
    assert_eq!(
        selected(&session),
        [numbers[2]],
        "back from nothing is the last"
    );

    // Adding: the keyboard's Shift-click. The part before joins the
    // selection, then the one before that, and the end is the end.
    session.select_neighbour(false, true);
    assert_eq!(selected(&session), [numbers[1], numbers[2]]);
    session.select_neighbour(false, true);
    assert_eq!(selected(&session), [numbers[0], numbers[1], numbers[2]]);
    session.select_neighbour(false, true);
    session.select_neighbour(true, true);
    assert_eq!(
        selected(&session),
        [numbers[0], numbers[1], numbers[2]],
        "nothing is added past either end"
    );
    session.select_only(parts[0]);
    session.select_neighbour(true, true);
    assert_eq!(selected(&session), [numbers[0], numbers[1]]);
    session.clear_selection();
    session.select_neighbour(true, true);
    assert_eq!(
        selected(&session),
        [numbers[0]],
        "adding to nothing is the first"
    );

    // A part that is out of sight is passed over.
    let layer = session.add_layer().expect("a layer");
    session.select_only(parts[1]);
    session
        .move_selected_to_layer(layer)
        .expect("the part moves to the layer");
    session
        .set_visibility(layer, Visibility::Hidden)
        .expect("the layer is hidden");
    session.select_only(parts[0]);
    session.select_neighbour(true, false);
    assert_eq!(selected(&session), [numbers[2]]);

    // With nothing to pick, nothing is selected.
    let folder = TestFolder::new("session-select-empty");
    let mut empty = session_in(&folder);
    empty.select_neighbour(true, false);
    assert!(empty.selection().is_empty());
}

/// What is done to several parts is one step: one undo puts all of them
/// back. A wood the project does not hold yet comes in with the step and
/// goes out with its undo.
#[test]
fn a_change_to_several_parts_is_one_step() {
    let folder = TestFolder::new("session-several");
    let mut session = session_in(&folder);
    let parts = [add(&mut session, "2x4"), add(&mut session, "2x4")];
    let usual = session.document().default_species().clone();
    let other = catalog()
        .all_species()
        .iter()
        .map(|species| species.id.clone())
        .find(|id| session.document().species(id).is_none())
        .expect("the catalogue has a wood the project does not hold yet");
    let woods = |session: &Session| -> Vec<SpeciesId> {
        parts
            .iter()
            .map(|part| {
                session
                    .document()
                    .part(*part)
                    .expect("the part")
                    .species
                    .clone()
            })
            .collect()
    };
    let before = session.revision();

    session.select_all();
    session.set_species(&other).expect("the wood changes");
    assert_eq!(woods(&session), [other.clone(), other.clone()]);
    assert!(session.document().species(&other).is_some());
    assert_eq!(session.undo_label(), Some("Change wood"));
    assert_eq!(
        session.undo().expect("undo"),
        Some("Change wood".to_owned())
    );
    assert_eq!(woods(&session), [usual.clone(), usual.clone()]);
    assert!(
        session.document().species(&other).is_none(),
        "the wood went out with the step that brought it in"
    );
    assert_eq!(session.revision(), before);

    // To another layer, as one step.
    let home = session.current_layer();
    let layer = session.add_layer().expect("a layer");
    session.select_all();
    session
        .move_selected_to_layer(layer)
        .expect("the parts move");
    assert_eq!(session.document().parts_in(layer).count(), 2);
    assert_eq!(
        session.undo().expect("undo"),
        Some("Move to layer".to_owned())
    );
    assert_eq!(session.document().parts_in(home).count(), 2);

    // Deleted, as one step.
    session.select_all();
    assert_eq!(session.delete_selected().expect("both are deleted"), 2);
    assert!(session.document().parts().is_empty());
    assert!(session.selection().is_empty());
    assert_eq!(session.undo_label(), Some("Delete 2 parts"));
    assert_eq!(
        session.undo().expect("undo"),
        Some("Delete 2 parts".to_owned())
    );
    assert_eq!(session.document().parts().len(), 2);

    // With nothing selected there is nothing to do it to.
    session.clear_selection();
    for refused in [
        session.delete_selected().map(|_| ()),
        session.set_species(&other),
        session.move_selected_to_layer(layer),
    ] {
        assert_eq!(
            refused.expect_err("nothing is selected").to_string(),
            "no part is selected"
        );
    }
    let no_wood = SpeciesId::new("no-such-wood");
    session.select_all();
    assert_eq!(
        session
            .set_species(&no_wood)
            .expect_err("no such wood")
            .to_string(),
        "neither the project nor the library has a wood with the key \"no-such-wood\""
    );
}

/// Required test f, the session's share. Undo and redo say what they
/// undid and did again, the labels say what is next, and the state's
/// number comes back with undo.
#[test]
fn undo_and_redo_say_what_they_did_and_the_state_number_comes_back() {
    let folder = TestFolder::new("session-undo");
    let mut session = session_in(&folder);
    let empty = session.revision();
    assert_eq!(session.undo().expect("nothing to undo"), None);

    let part = add(&mut session, "2x4");
    let added = session.revision();
    assert_ne!(added, empty);
    session
        .set_length(part, Length::from_nm(30 * INCH))
        .expect("a length");
    let lengthened = session.revision();
    assert_eq!(
        (session.undo_label(), session.redo_label()),
        (Some("Set length"), None)
    );

    assert_eq!(session.undo().expect("undo"), Some("Set length".to_owned()));
    assert_eq!(session.revision(), added, "the state number comes back");
    assert_eq!(
        (session.undo_label(), session.redo_label()),
        (Some("Add 2x4"), Some("Set length"))
    );
    assert_eq!(session.undo().expect("undo"), Some("Add 2x4".to_owned()));
    assert_eq!(session.revision(), empty);
    assert!(session.document().parts().is_empty());
    assert!(session.selection().is_empty(), "the part is gone");
    assert!(
        !session.is_changed(),
        "back at what was there to begin with"
    );

    assert_eq!(session.redo().expect("redo"), Some("Add 2x4".to_owned()));
    assert_eq!(session.redo().expect("redo"), Some("Set length".to_owned()));
    assert_eq!(session.revision(), lengthened);
    assert_eq!(session.redo().expect("nothing to redo"), None);
    assert_eq!(
        session.document().size_of(part).expect("the part").length,
        Length::from_nm(30 * INCH)
    );
}

/// The layers: added at the end and made current, renamed, moved, and
/// removed when the model allows it. The current layer is always one that
/// exists.
#[test]
fn layers_are_added_named_moved_and_removed() {
    let folder = TestFolder::new("session-layers");
    let mut session = session_in(&folder);
    let first = session.current_layer();
    let names = |session: &Session| -> Vec<String> {
        session
            .document()
            .layers()
            .iter()
            .map(|layer| layer.name.clone())
            .collect()
    };

    let second = session.add_layer().expect("a second layer");
    let third = session.add_layer().expect("a third layer");
    assert_eq!(names(&session), ["Layer 1", "Layer 2", "Layer 3"]);
    assert_eq!(
        session.current_layer(),
        third,
        "new parts go to the new layer"
    );

    session.rename_layer(second, "  Legs ").expect("a name");
    assert_eq!(names(&session), ["Layer 1", "Legs", "Layer 3"]);
    session
        .rename_layer(second, "   ")
        .expect_err("a layer needs a name");

    session.move_layer(third, Shift::Up).expect("up one");
    assert_eq!(names(&session), ["Layer 1", "Layer 3", "Legs"]);
    session.move_layer(third, Shift::Up).expect("up one more");
    assert_eq!(names(&session), ["Layer 3", "Layer 1", "Legs"]);
    let top = session.revision();
    session
        .move_layer(third, Shift::Up)
        .expect("already at the top");
    assert_eq!(session.revision(), top, "nothing moved, so nothing to undo");
    session.move_layer(third, Shift::Down).expect("down one");
    assert_eq!(names(&session), ["Layer 1", "Layer 3", "Legs"]);

    // A layer that holds a part stays, in the model's words.
    session
        .set_current_layer(second)
        .expect("the layer is there");
    add(&mut session, "2x4");
    assert_eq!(
        session
            .remove_layer(second)
            .expect_err("it holds a part")
            .to_string(),
        "the layer \"Legs\" still holds parts"
    );
    // Removing the current layer leaves a current layer that exists.
    session
        .set_current_layer(third)
        .expect("the layer is there");
    session.remove_layer(third).expect("an empty layer goes");
    assert_eq!(names(&session), ["Layer 1", "Legs"]);
    assert_eq!(session.current_layer(), first);
    session
        .set_current_layer(third)
        .expect_err("a layer that is gone cannot be current");

    // Undoing the layer a part was added to cannot happen before the part
    // is undone, and the current layer follows what exists.
    session
        .set_current_layer(second)
        .expect("the layer is there");
    while session.undo().expect("undo").is_some() {}
    assert_eq!(names(&session), ["Layer 1"]);
    assert_eq!(session.current_layer(), first);

    assert_eq!(
        session
            .remove_layer(first)
            .expect_err("the last layer stays")
            .to_string(),
        "the last layer cannot be removed"
    );
}

/// Required test g, the session's share. A project is saved and opened
/// again: the document is the same, and saving it again writes the same
/// bytes.
#[test]
fn a_saved_project_opens_as_it_was_and_saves_to_the_same_bytes() {
    let folder = TestFolder::new("session-save");
    let mut session = session_in(&folder);
    let part = add(&mut session, "2x4");
    add(&mut session, "plywood-3/4");
    session
        .set_length(part, Length::from_nm(723_900_000))
        .expect("a length");
    session.add_layer().expect("a layer");
    let saved = session.document().clone();

    assert_eq!(
        session.save().expect_err("no file yet").to_string(),
        "the project has no file yet: use Save As and give it a name"
    );
    let file = folder.path().join("bench.kerf");
    session.save_as(&file).expect("the project is saved");
    assert!(!session.is_changed());
    assert_eq!(session.path(), Some(file.as_path()));
    assert_eq!(session.name(), "bench.kerf");
    let bytes = fs::read(&file).expect("the file is there");

    // A change, then Save, goes to the same file.
    session
        .set_length(part, Length::from_nm(30 * INCH))
        .expect("another length");
    assert!(session.is_changed());
    session.save().expect("saved to its file");
    assert_ne!(fs::read(&file).expect("the file"), bytes);
    session.undo().expect("undo");
    session.save().expect("saved again");
    assert_eq!(fs::read(&file).expect("the file"), bytes);

    let mut other = session_in(&TestFolder::new("session-save-other"));
    add(&mut other, "4x4");
    let before = other.revision();
    other.open(&file).expect("the project opens");
    assert_eq!(other.document(), &saved);
    assert!(!other.is_changed());
    assert_eq!(other.path(), Some(file.as_path()));
    assert!(other.selection().is_empty());
    assert_ne!(
        other.revision(),
        before,
        "another project is another revision"
    );
    assert_eq!((other.undo_label(), other.redo_label()), (None, None));
    assert_eq!(other.current_layer(), saved.layers()[0].id);

    let copy = folder.path().join("copy.kerf");
    other.save_as(&copy).expect("saved under another name");
    assert_eq!(fs::read(&copy).expect("the copy"), bytes);
    assert_eq!(other.name(), "copy.kerf");
}

/// Required test j, the session's share. A file that is not a project is
/// refused with the reader's message, and the project that was open is
/// still open, as it was.
#[test]
fn a_broken_file_is_refused_in_the_readers_words_and_the_project_stays() {
    let folder = TestFolder::new("session-broken");
    let mut session = session_in(&folder);
    let part = add(&mut session, "2x4");
    let (document, revision) = (session.document().clone(), session.revision());

    let broken = folder.path().join("broken.kerf");
    fs::write(&broken, "kerf = 1\nunits = \"cubits\"\n").expect("the file is written");
    let reader_says = kerf_io::load(&broken)
        .expect_err("the reader refuses the file")
        .to_string();
    let refused = session.open(&broken).expect_err("the session refuses it");
    assert_eq!(refused.to_string(), reader_says);
    assert!(
        reader_says.starts_with(&format!("cannot open {}: ", broken.display())),
        "{reader_says}"
    );

    let missing = folder.path().join("missing.kerf");
    let refused = session.open(&missing).expect_err("no such file");
    assert!(
        refused
            .to_string()
            .starts_with(&format!("cannot open {}: ", missing.display())),
        "{refused}"
    );

    assert_eq!(session.document(), &document);
    assert_eq!(session.revision(), revision);
    assert_eq!(session.path(), None);
    assert_eq!(selected(&session), [part.get()]);
    assert!(session.is_changed());
}

/// A new project takes the place of the one that was open, and counts as
/// saved. Its states are not the old project's states, though an editor
/// numbers both from nought.
#[test]
fn a_new_project_is_empty_and_is_not_the_old_one() {
    let folder = TestFolder::new("session-new-project");
    let mut session = session_in(&folder);
    let empty_before = session.revision();
    add(&mut session, "2x4");
    session
        .save_as(&folder.path().join("old.kerf"))
        .expect("saved");

    session.new_project().expect("a new project");
    assert!(session.document().parts().is_empty());
    assert!(!session.is_changed());
    assert_eq!(session.path(), None);
    assert_eq!(session.name(), "Untitled");
    assert!(session.selection().is_empty());
    assert_ne!(
        session.revision(),
        empty_before,
        "two empty projects are two projects"
    );
}

/// Required test i, the session's share. A copy of unsaved work is written
/// when there is a change, not again until a minute has passed and there
/// is more to copy, and removed by a save.
#[test]
fn a_copy_of_unsaved_work_is_written_when_it_is_due() {
    let folder = TestFolder::new("session-autosave");
    let copies = folder.path().join("copies");
    let mut session = session_in(&folder);
    let at = Duration::from_secs;
    let copy_files = || -> Vec<std::path::PathBuf> {
        fs::read_dir(&copies).map_or_else(
            |_| Vec::new(),
            |entries| {
                entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .filter(|path| path.extension().is_some_and(|ext| ext == "kerf"))
                    .collect()
            },
        )
    };

    // Nothing to copy: no copy, and no wish to be woken.
    assert!(!session.autosave_if_due(at(5)).expect("nothing is due"));
    assert_eq!(session.next_copy_due_in(at(5)), None);
    assert!(copy_files().is_empty());

    // A change is copied at once.
    let part = add(&mut session, "2x4");
    assert_eq!(session.next_copy_due_in(at(10)), Some(Duration::ZERO));
    assert!(session.autosave_if_due(at(10)).expect("the first copy"));
    assert_eq!(copy_files().len(), 1);
    let first_copy = fs::read(&copy_files()[0]).expect("the copy");
    assert_eq!(
        session.next_copy_due_in(at(11)),
        None,
        "the copy is up to date"
    );
    assert!(
        !session
            .autosave_if_due(at(500))
            .expect("nothing new to copy")
    );

    // More work within the minute waits for the minute to be up: the
    // first copy was made at 10 s, so the next is due at 70 s.
    session
        .set_length(part, Length::from_nm(30 * INCH))
        .expect("a length");
    assert_eq!(session.next_copy_due_in(at(25)), Some(at(45)));
    assert!(!session.autosave_if_due(at(25)).expect("not yet"));
    assert_eq!(fs::read(&copy_files()[0]).expect("the copy"), first_copy);
    assert_eq!(session.next_copy_due_in(at(69)), Some(at(1)));
    assert_eq!(session.next_copy_due_in(at(70)), Some(Duration::ZERO));
    assert!(session.autosave_if_due(at(70)).expect("the second copy"));
    assert_eq!(copy_files().len(), 1, "one copy for one run");
    assert_ne!(fs::read(&copy_files()[0]).expect("the copy"), first_copy);

    // What the copy holds is the project.
    let held = kerf_io::load(&copy_files()[0]).expect("the copy reads as a project");
    assert_eq!(&held, session.document());

    // Saving removes the copy: the work is in its own file now.
    session
        .save_as(&folder.path().join("bench.kerf"))
        .expect("saved");
    assert!(copy_files().is_empty());
    assert_eq!(session.next_copy_due_in(at(200)), None);
    assert!(
        !session
            .autosave_if_due(at(200))
            .expect("nothing is unsaved")
    );
}

/// Required test i, the rest. A run that ends with work unsaved leaves its
/// copy behind. The next start finds it, and opening it gives the document
/// back, as unsaved work that belongs to the file it came from. Once that
/// work is saved, the copy is gone.
#[test]
fn a_copy_that_was_left_behind_is_found_and_opens_as_the_document() {
    let folder = TestFolder::new("session-recover");
    let file = folder.path().join("bench.kerf");
    let lost = {
        let mut session = session_in(&folder);
        add(&mut session, "2x4");
        session.save_as(&file).expect("saved once");
        let part = add(&mut session, "plywood-3/4");
        session
            .set_length(part, Length::from_nm(40 * INCH))
            .expect("a length");
        assert!(
            session
                .autosave_if_due(Duration::from_secs(3))
                .expect("the copy is written")
        );
        session.document().clone()
        // The run ends here without a save, as when the power goes.
    };
    assert_ne!(kerf_io::load(&file).expect("the saved file"), lost);

    let mut session = session_in(&folder);
    let copies = session.left_behind().expect("the folder is listed");
    assert_eq!(copies.len(), 1);
    assert_eq!(copies[0].project.as_deref(), Some(file.as_path()));
    assert!(copies[0].written.is_some());

    session.open_recovered(&copies[0]).expect("the copy opens");
    assert_eq!(session.document(), &lost);
    assert!(session.is_changed(), "recovered work is not saved yet");
    assert_eq!(session.path(), Some(file.as_path()));
    assert!(
        copies[0].copy.exists(),
        "the copy stays until the work is on the disk some other way"
    );

    session.save().expect("saved to the file it came from");
    assert!(!copies[0].copy.exists());
    assert_eq!(kerf_io::load(&file).expect("the saved file"), lost);
    assert!(session.left_behind().expect("listed").is_empty());
}

/// A copy the user does not want is removed, and a copy of work that was
/// never saved opens as a project with no file. A fresh copy of recovered
/// work takes the old copy's place.
#[test]
fn a_copy_is_discarded_or_replaced_by_a_fresh_one() {
    let folder = TestFolder::new("session-discard");
    for _ in 0..2 {
        let mut session = session_in(&folder);
        add(&mut session, "2x4");
        assert!(
            session
                .autosave_if_due(Duration::from_secs(1))
                .expect("the copy is written")
        );
    }

    let mut session = session_in(&folder);
    let copies = session.left_behind().expect("listed");
    assert_eq!(copies.len(), 2);
    assert_eq!(copies[0].project, None, "the work was never saved");

    session
        .discard_recovered(&copies[0])
        .expect("the copy is removed");
    assert!(!copies[0].copy.exists());
    assert_eq!(session.left_behind().expect("listed"), [copies[1].clone()]);

    session.open_recovered(&copies[1]).expect("the copy opens");
    assert_eq!(session.path(), None);
    assert_eq!(session.name(), "Untitled");
    assert_eq!(session.document().parts().len(), 1);
    assert!(session.is_changed());

    // This run's own copy of the recovered work replaces the old one.
    assert!(
        session
            .autosave_if_due(Duration::from_secs(2))
            .expect("a fresh copy")
    );
    assert!(!copies[1].copy.exists());
    assert!(
        session.left_behind().expect("listed").is_empty(),
        "this run's own copy is not one that was left behind"
    );
}

/// With nowhere to keep copies the session runs without them.
#[test]
fn a_session_with_no_folder_for_copies_keeps_none() {
    let mut session = Session::new(catalog(), None).expect("an empty project");
    add(&mut session, "2x4");
    assert!(
        !session
            .autosave_if_due(Duration::from_secs(1))
            .expect("nothing to do")
    );
    assert_eq!(session.next_copy_due_in(Duration::from_secs(1)), None);
    assert!(session.left_behind().expect("nothing to list").is_empty());
    session.close().expect("nothing to tidy");
    session.new_project().expect("a new project");
}

/// The woods offered for a part are the ones its stock is sold in, the
/// project's own copy of each where it has one.
#[test]
fn the_woods_offered_are_the_ones_the_stock_is_sold_in() {
    let folder = TestFolder::new("session-woods");
    let session = session_in(&folder);
    let offered = stock("2x4");
    assert!(!offered.species.is_empty(), "a 2x4 names its woods");
    let sold: Vec<&SpeciesId> = session
        .woods_sold(&offered)
        .into_iter()
        .map(|species| &species.id)
        .collect();
    assert_eq!(sold, offered.species.iter().collect::<Vec<_>>());

    let known: BTreeSet<&SpeciesId> = catalog_ids(session.catalog());
    assert!(sold.iter().all(|id| known.contains(id)));
    assert!(session.wood(&SpeciesId::new("no-such-wood")).is_none());
}

/// The woods offered for what is selected are the ones every selected
/// part's stock is sold in, in the order the first part's stock lists them.
/// What the stocks are sold in is read from the catalogue.
#[test]
fn the_woods_offered_for_several_parts_are_the_ones_all_their_stocks_are_sold_in() {
    let folder = TestFolder::new("session-woods-for-several");
    let mut session = session_in(&folder);
    let ids = |woods: Vec<&Species>| -> Vec<SpeciesId> {
        woods.into_iter().map(|wood| wood.id.clone()).collect()
    };
    assert!(
        session.woods_for_selection().is_empty(),
        "nothing is selected"
    );

    let (board, stud, plank) = (stock("1x6"), stock("2x4"), stock("hardwood-4/4"));
    let first = add(&mut session, "1x6");
    assert_eq!(ids(session.woods_for_selection()), board.species);
    let second = add(&mut session, "2x4");
    assert_eq!(ids(session.woods_for_selection()), stud.species);

    // Both: the woods of the first that the second is sold in too, in the
    // first's order, by hand from the two lists.
    session.select_only(first);
    session.toggle(second);
    let both: Vec<SpeciesId> = board
        .species
        .iter()
        .filter(|wood| stud.species.contains(wood))
        .cloned()
        .collect();
    assert_eq!(ids(session.woods_for_selection()), both);
    assert!(
        !both.is_empty() && both.len() < board.species.len(),
        "the test needs two stocks that share some of their woods and not all"
    );

    // With a third stock, the woods all three are sold in.
    add(&mut session, "hardwood-4/4");
    session.select_all();
    assert_eq!(session.selection().len(), 3);
    let all_three: Vec<SpeciesId> = both
        .iter()
        .filter(|wood| plank.species.contains(wood))
        .cloned()
        .collect();
    assert_eq!(ids(session.woods_for_selection()), all_three);
}

fn catalog_ids(catalog: &Catalog) -> BTreeSet<&SpeciesId> {
    catalog
        .all_species()
        .iter()
        .map(|species| &species.id)
        .collect()
}

/// A joint goes with the parts it joins. Deleting one of two joined parts
/// takes the joint between them in the same step, and one undo brings the
/// part and the joint back. The other part stays, and is then free to be
/// deleted on its own.
#[test]
fn deleting_a_joined_part_takes_its_joints_in_the_same_step() {
    use kerf_core::{Face, Joint, Meeting, Member};

    let folder = TestFolder::new("session-delete-joined");
    let mut session = session_in(&folder);
    let rail = add(&mut session, "2x4");
    let leg = add(&mut session, "2x4");
    // The document does not ask whether the parts stand this way: that is
    // for the joint's kind to say, and no kind is asked here.
    let joint = Joint {
        id: session.document().next_joint_id(),
        kind: "butt".to_owned(),
        rules: 1,
        meeting: Meeting::Butt {
            meets: Member::new(rail, Face::Top),
            receives: Member::new(leg, Face::Right),
        },
        settings: Vec::new(),
    };
    let join = Command::add_joint(session.document(), joint.clone());
    session.run("Join", join).expect("the parts are joined");
    let joined = session.revision();

    session.select_only(leg);
    assert_eq!(session.delete_selected().expect("the leg is deleted"), 1);
    assert!(session.document().part(leg).is_none());
    assert!(session.document().part(rail).is_some());
    assert!(session.document().joints().is_empty());

    let label = session.undo().expect("undo").expect("a step to undo");
    assert!(label.starts_with("Delete "), "{label}");
    assert_eq!(session.document().joints(), [joint]);
    assert_eq!(session.revision(), joined);

    // Both at once: the joint is taken once, and the step is still one.
    session.select_all();
    assert_eq!(session.delete_selected().expect("both are deleted"), 2);
    assert!(session.document().parts().is_empty());
    assert!(session.document().joints().is_empty());
    session.undo().expect("undo");
    assert_eq!(session.revision(), joined);
}
