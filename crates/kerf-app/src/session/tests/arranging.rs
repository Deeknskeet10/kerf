// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Turning the selected parts, squaring them up, copying them, and making
//! a change that was worked out beforehand.
//!
//! The sizes of a 2x4 are the catalogue's, read here as `W` (its width)
//! and `T` (its thickness); none is written in this file.

use kerf_core::{Angle, Command, Placement};
use kerf_geom::{middle, turned_about};

use super::*;

/// The width and the thickness the catalogue gives a 2x4.
fn section_of_a_2x4() -> (Length, Length) {
    let stud = stock("2x4");
    (
        stud.width.fixed().expect("a 2x4 comes at one width"),
        stud.thickness.fixed().expect("and at one thickness"),
    )
}

fn placement_of(session: &Session, part: PartId) -> Placement {
    session
        .document()
        .part(part)
        .expect("the part is in the project")
        .placement
        .clone()
}

fn quarter() -> Angle {
    Angle::from_degrees(90)
}

/// Four quarter turns about any axis, either way, bring a part back to the
/// nanometre, and after each turn its lowest point is where it was.
///
/// By hand, for the first turn about X of a 2x4 that lies flat on the
/// ground: it lies with its width W across the floor and its thickness T
/// up, so it is T tall. Turned a quarter about its own middle it is on
/// edge and W tall, about the same middle, T/2 up: it would reach from
/// T/2 - W/2 to T/2 + W/2. It is lifted by W/2 - T/2 and stands from 0 to
/// W.
#[test]
fn four_quarter_turns_about_each_axis_bring_a_part_back_exactly() {
    let folder = TestFolder::new("session-quarter-turns");
    let mut session = session_in(&folder);
    let part = add(&mut session, "2x4");
    let (width, thickness) = section_of_a_2x4();
    let start = placement_of(&session, part);
    let flat = box_of(&session, part);
    assert_eq!(flat.min.z, Length::ZERO);
    assert_eq!(flat.max.z, thickness);

    session
        .turn_selected(Axis::X, quarter())
        .expect("a quarter turn about X");
    let on_edge = box_of(&session, part);
    assert_eq!((on_edge.min.z, on_edge.max.z), (Length::ZERO, width));
    // The length still runs along X, from where it did.
    assert_eq!((on_edge.min.x, on_edge.max.x), (flat.min.x, flat.max.x));
    assert_eq!(session.undo_label(), Some("Quarter turn about X"));
    session.undo().expect("undo");
    assert_eq!(placement_of(&session, part), start);

    for about in Axis::ALL {
        for way in [quarter(), quarter().reversed()] {
            for turn in 1..=4 {
                session.turn_selected(about, way).expect("a quarter turn");
                let now = box_of(&session, part);
                assert_eq!(
                    now.min.z,
                    Length::ZERO,
                    "turn {turn} about {about:?}: the part is on the ground"
                );
                assert_eq!(
                    placement_of(&session, part) == start,
                    turn == 4,
                    "turn {turn} about {about:?}"
                );
            }
        }
    }
}

/// A part that is not on the ground keeps its height too: one standing
/// five inches up has its lowest point five inches up after a turn about X
/// and after a turn about Y. A turn about Z changes no height at all.
#[test]
fn a_turn_about_a_level_axis_keeps_the_lowest_point_where_it_was() {
    let folder = TestFolder::new("session-turn-height");
    let mut session = session_in(&folder);
    let part = add(&mut session, "2x4");
    let up = Length::from_nm(5 * INCH);
    session
        .set_position(part, Axis::Z, up)
        .expect("the part is lifted");
    for about in [Axis::X, Axis::Y] {
        session.turn_selected(about, quarter()).expect("a turn");
        assert_eq!(box_of(&session, part).min.z, up, "{about:?}");
    }
    let before = box_of(&session, part);
    session.turn_selected(Axis::Z, quarter()).expect("a turn");
    let after = box_of(&session, part);
    assert_eq!((after.min.z, after.max.z), (before.min.z, before.max.z));
}

/// Several parts turn together about the middle of the box round them, as
/// one step, and what stood on the ground still does.
///
/// By hand: two 2x4s lie side by side along X, a gap apart: together they
/// are L long (X) and 2W + gap across (Y). After a quarter turn about Z
/// they are 2W + gap long and L across, about the same middle.
#[test]
fn several_parts_turn_together_as_one_step() {
    let folder = TestFolder::new("session-turn-several");
    let mut session = session_in(&folder);
    let one = add(&mut session, "2x4");
    let other = add(&mut session, "2x4");
    session.select_all();
    let (width, _) = section_of_a_2x4();
    let length = stock("2x4").suggested_length;
    let across = Length::from_nm(2 * width.nm() + gap(Units::FractionalInches).nm());
    let round = |session: &Session| {
        let (a, b) = (box_of(session, one), box_of(session, other));
        (
            a.max.x.max(b.max.x).nm() - a.min.x.min(b.min.x).nm(),
            a.max.y.max(b.max.y).nm() - a.min.y.min(b.min.y).nm(),
            a.min.z.min(b.min.z).nm(),
        )
    };
    assert_eq!(round(&session), (length.nm(), across.nm(), 0));
    let before = session.document().clone();

    session.turn_selected(Axis::Z, quarter()).expect("a turn");
    assert_eq!(round(&session), (across.nm(), length.nm(), 0));
    assert!(!overlaps(box_of(&session, one), box_of(&session, other)));

    session.turn_selected(Axis::X, quarter()).expect("a turn");
    assert_eq!(round(&session).2, 0, "the lowest of them is on the ground");

    session.undo().expect("undo");
    session.undo().expect("undo");
    assert_eq!(session.document(), &before, "two turns were two steps");
}

/// A turn by a typed angle is the model's: 30 degrees about Z, through the
/// part's own middle, gives exactly what `kerf_geom::turned_about` gives,
/// and the orientation `Orientation::turned` gives. The part is then off
/// square.
#[test]
fn a_turn_by_an_angle_is_about_the_parts_middle_as_the_model_says() {
    let folder = TestFolder::new("session-turn-angle");
    let mut session = session_in(&folder);
    let part = add(&mut session, "2x4");
    let size = session.document().size_of(part).expect("a size");
    let before = placement_of(&session, part);
    let thirty = Angle::from_degrees(30);
    assert!(!session.selection_is_off_square());

    session
        .turn_selected(Axis::Z, thirty)
        .expect("a turn by an angle");
    let after = placement_of(&session, part);
    let predicted = turned_about(&before, Axis::Z, thirty, middle(size, &before))
        .expect("the turn fits in a length");
    assert_eq!(after, predicted);
    assert_eq!(
        after.orientation,
        before.orientation.clone().turned(Axis::Z, thirty)
    );
    assert_eq!(after.orientation.as_square(), None);
    assert_eq!(
        after.origin.z, before.origin.z,
        "a turn about Z lifts nothing"
    );
    assert!(session.selection_is_off_square());
    assert_eq!(session.undo_label(), Some("Turn about Z"));

    session.undo().expect("undo");
    assert_eq!(placement_of(&session, part), before);
}

/// Square up drops the turns by an angle and keeps the facing the part had
/// before them, with the part's middle where it was.
///
/// The part is first turned a quarter about Z, so that the facing to come
/// back to is not the one every new part has. Turning by 30 degrees rounds
/// the origin to the nanometre once, and the middle of the turned part once
/// more, so the origin comes back within two nanometres along each axis,
/// and exactly along Z, which a turn about Z does not touch.
#[test]
fn square_up_drops_the_free_turns_and_keeps_the_facing() {
    let folder = TestFolder::new("session-square-up");
    let mut session = session_in(&folder);
    let part = add(&mut session, "2x4");
    session
        .turn_selected(Axis::Z, quarter())
        .expect("a quarter turn");
    let squared = placement_of(&session, part);
    let facing = squared.orientation.as_square().expect("it stands square");
    assert_ne!(facing, lying_flat(), "the quarter turn changed the facing");
    assert_eq!(
        session.square_up_selected().expect("nothing to square up"),
        0
    );
    let steps = session.revision();

    session
        .turn_selected(Axis::Z, Angle::from_degrees(30))
        .expect("a turn by an angle");
    let size = session.document().size_of(part).expect("a size");
    let middle_turned = middle(size, &placement_of(&session, part));

    assert_eq!(session.square_up_selected().expect("it is squared up"), 1);
    let after = placement_of(&session, part);
    assert_eq!(after.orientation.as_square(), Some(facing));
    assert_eq!(after.orientation, Orientation::from_square(facing));
    assert_eq!(middle(size, &after), middle_turned);
    for axis in [Axis::X, Axis::Y] {
        let off = after.origin.along(axis).nm() - squared.origin.along(axis).nm();
        assert!(off.abs() <= 2, "{axis:?}: {off} nm");
    }
    assert_eq!(after.origin.z, squared.origin.z);
    assert!(!session.selection_is_off_square());
    assert_eq!(session.undo_label(), Some("Square up"));

    // One step each: the square-up, then the turn.
    session.undo().expect("undo");
    session.undo().expect("undo");
    assert_eq!(session.revision(), steps);
}

/// Copies are their originals but for number and place, stand clear of
/// every part, are selected, and go again with one undo.
///
/// By hand, with W the width of a 2x4 and g the gap: three 2x4s lie in a
/// row, at Y = 0, W + g and 2W + 2g. The first two are copied. Together
/// they reach from 0 to 2W + g, so the copies start one gap beyond that, at
/// 2W + 2g: on the third part. They move on to one gap beyond its far
/// side, 3W + 2g + g = 3W + 3g. So each copy is 3W + 3g along Y from its
/// original, and nowhere along X or Z.
#[test]
fn copies_equal_their_originals_but_for_number_and_place() {
    let folder = TestFolder::new("session-duplicate");
    let mut session = session_in(&folder);
    let first = add(&mut session, "2x4");
    let second = add(&mut session, "2x4");
    let third = add(&mut session, "2x4");
    session
        .set_length(second, Length::from_nm(30 * INCH))
        .expect("a length of its own");
    session.rename_part(second, "Rail").expect("a name");
    session.select_only(first);
    session.toggle(second);
    let before = session.document().clone();
    let (width, _) = section_of_a_2x4();
    let gap = gap(Units::FractionalInches);
    assert_eq!(
        box_of(&session, third).min.y.nm(),
        2 * (width.nm() + gap.nm())
    );

    assert_eq!(session.duplicate_selected().expect("two copies"), 2);
    let document = session.document();
    assert_eq!(document.parts().len(), 5);
    let copies: Vec<PartId> = session.selection().iter().copied().collect();
    assert_eq!(copies, [PartId::new(4), PartId::new(5)], "fresh numbers");
    assert_eq!(session.undo_label(), Some("Duplicate 2 parts"));

    let shift = Point3::new(
        Length::ZERO,
        Length::from_nm(3 * (width.nm() + gap.nm())),
        Length::ZERO,
    );
    for (original, copy) in [(first, copies[0]), (second, copies[1])] {
        let original = document.part(original).expect("the original");
        let copy = document.part(copy).expect("the copy");
        let mut expected = original.clone();
        expected.id = copy.id;
        expected.placement = original.placement.moved_by(shift).expect("it fits");
        assert_eq!(copy, &expected);
    }
    assert_eq!(
        document.part(copies[1]).map(|part| part.name.as_str()),
        Some("Rail")
    );
    // No copy shares volume with any other part.
    let all: Vec<PartId> = document.parts().iter().map(|part| part.id).collect();
    for copy in &copies {
        for other in all.iter().filter(|other| *other != copy) {
            assert!(
                !overlaps(box_of(&session, *copy), box_of(&session, *other)),
                "{copy} and {other}"
            );
        }
    }

    assert_eq!(
        session.undo().expect("undo").as_deref(),
        Some("Duplicate 2 parts")
    );
    assert_eq!(session.document(), &before, "one undo removes every copy");
    session.redo().expect("redo");
    assert_eq!(session.document().parts().len(), 5);
}

/// A part in a locked layer is not turned, squared up or copied, in the
/// model's own words, and the project is left as it was.
#[test]
fn a_locked_layer_refuses_a_turn_and_a_copy() {
    let folder = TestFolder::new("session-arrange-locked");
    let mut session = session_in(&folder);
    let part = add(&mut session, "2x4");
    session
        .turn_selected(Axis::Z, Angle::from_degrees(30))
        .expect("a turn");
    session
        .set_locked(session.current_layer(), true)
        .expect("the layer locks");
    session.select_only(part);
    let before = session.document().clone();
    let locked = "the layer \"Layer 1\" is locked";

    let refused = session
        .turn_selected(Axis::Z, quarter())
        .expect_err("a locked part does not turn");
    assert_eq!(refused.to_string(), locked);
    let refused = session
        .square_up_selected()
        .expect_err("nor is it squared up");
    assert_eq!(refused.to_string(), locked);
    let refused = session
        .duplicate_selected()
        .expect_err("nor copied into its layer");
    assert_eq!(refused.to_string(), locked);
    assert_eq!(session.why_not_changed(part).as_deref(), Some(locked));
    assert!(session.is_locked(part));
    assert_eq!(session.document(), &before);
    assert_eq!(selected(&session), [part.get()]);

    session.clear_selection();
    assert!(matches!(
        session.turn_selected(Axis::Z, quarter()),
        Err(SessionError::NothingSelected)
    ));
    assert!(matches!(
        session.duplicate_selected(),
        Err(SessionError::NothingSelected)
    ));
}

/// A change that was worked out beforehand is made as one step and selects
/// what it says; one that leaves the project as it is makes no step; and
/// one worked out for a project that has changed since is not made.
#[test]
fn a_change_worked_out_beforehand_is_made_once_and_only_to_its_own_project() {
    let folder = TestFolder::new("session-commit");
    let mut session = session_in(&folder);
    let new = session.new_part(&StockId::new("2x4")).expect("a new part");
    let somewhere = Placement::at(Point3::new(
        Length::from_nm(3 * INCH),
        Length::from_nm(4 * INCH),
        Length::ZERO,
    ));
    let change = session.placing(&new, somewhere.clone());
    assert_eq!(change.label, "Add 2x4");
    assert_eq!(change.said, "Added 2x4 to Layer 1.");

    // The preview is the project with the change made, and the project
    // itself is untouched by it.
    let previewed = session.preview(&change.command).expect("a preview");
    assert!(session.document().parts().is_empty());
    assert!(session.commit(change.clone()).expect("the change is made"));
    assert_eq!(session.document(), &previewed);
    assert_eq!(selected(&session), [new.part.id.get()]);
    assert_eq!(placement_of(&session, new.part.id), somewhere);
    assert_eq!(session.undo_label(), Some("Add 2x4"));

    // The same change again was worked out for the empty project.
    let before = session.document().clone();
    assert!(matches!(session.commit(change), Err(SessionError::Stale)));
    assert_eq!(session.document(), &before);

    // A move to where the part already is changes nothing: no step.
    let steps = session.revision();
    let nowhere = Change {
        label: "Move 2x4".to_owned(),
        command: Command::SetPlacement {
            part: new.part.id,
            placement: somewhere,
        },
        select: BTreeSet::from([new.part.id]),
        revision: steps,
        said: String::new(),
    };
    assert!(
        !session
            .commit(nowhere)
            .expect("a move of nothing is allowed")
    );
    assert_eq!(session.revision(), steps);
    assert_eq!(session.undo_label(), Some("Add 2x4"));
}
