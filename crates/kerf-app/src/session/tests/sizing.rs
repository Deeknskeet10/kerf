// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A new width or thickness leaves a part where the panel says it is.
//!
//! Sizes of stock are read from the catalogue. An inch here and there is
//! the test's own.

use kerf_core::units::read_angle;

use super::*;

/// A part that stands square keeps the lowest corner of its box when its
/// width or its thickness is changed, and each change is one step.
///
/// By hand, with W, T and L the width, thickness and length of a 2x4 as
/// the catalogue gives them. A new part lies flat along X with its lowest
/// corner at the origin: L along X, W along Y and T up. It is moved to
/// (10 in, 7 in, 3 in), so its box runs from there to (10 in + L,
/// 7 in + W, 3 in + T).
///
/// - Its width is set to W - 1 in. The lowest corner stays, so the box
///   ends at 7 in + W - 1 in along Y and nowhere else differently. Grown
///   about its middle instead, the box would start at 7 in + 1/2 in.
/// - Its thickness is set to 1 in. The lowest corner stays, so the box
///   ends at 3 in + 1 in = 4 in up.
/// - "Use stock size" for the thickness: the box ends at 3 in + T again.
#[test]
fn a_new_width_or_thickness_keeps_the_lowest_corner_and_is_one_step() {
    let folder = TestFolder::new("session-sized-in-place");
    let mut session = session_in(&folder);
    let part = add(&mut session, "2x4");
    let offered = stock("2x4");
    let width = offered.width.fixed().expect("a 2x4 has a width");
    let thickness = offered.thickness.fixed().expect("and a thickness");
    assert!(width.nm() > INCH && thickness.nm() != INCH);
    for (axis, to) in [(Axis::X, 10), (Axis::Y, 7), (Axis::Z, 3)] {
        session
            .set_position(part, axis, Length::from_nm(to * INCH))
            .expect("the part moves");
    }
    let corner = Point3::from_nm(10 * INCH, 7 * INCH, 3 * INCH);
    let began = box_of(&session, part);
    assert_eq!(began.min, corner);
    assert_eq!(began.max.y.nm(), 7 * INCH + width.nm());
    assert_eq!(began.max.z.nm(), 3 * INCH + thickness.nm());

    let before = session.document().clone();
    session
        .set_side(part, Side::Width, Length::from_nm(width.nm() - INCH))
        .expect("a narrower width");
    let narrower = box_of(&session, part);
    assert_eq!(narrower.min, corner, "the lowest corner stays");
    assert_eq!(
        narrower.max,
        Point3::new(
            began.max.x,
            Length::from_nm(7 * INCH + width.nm() - INCH),
            began.max.z
        )
    );
    assert_eq!(
        session.position_of(part),
        Some((corner, Anchor::LowestCorner))
    );
    assert_eq!(session.undo_label(), Some("Set width"));
    assert_eq!(session.undo().expect("undo"), Some("Set width".to_owned()));
    assert_eq!(
        session.document(),
        &before,
        "the size and the move are one step"
    );
    session.redo().expect("redo");

    let before = session.document().clone();
    session
        .set_side(part, Side::Thickness, Length::from_nm(INCH))
        .expect("a thickness of its own");
    let thinner = box_of(&session, part);
    assert_eq!(thinner.min, corner);
    assert_eq!(
        thinner.max,
        Point3::new(narrower.max.x, narrower.max.y, Length::from_nm(4 * INCH))
    );
    session
        .use_stock_size(part, Side::Thickness)
        .expect("back to the stock's");
    assert_eq!(box_of(&session, part), narrower);
    assert_eq!(
        session.document(),
        &before,
        "there and back is the project as it was"
    );
    assert_eq!(
        session.undo().expect("undo"),
        Some("Use the stock's thickness".to_owned())
    );
    assert_eq!(box_of(&session, part), thinner, "the way back is one step");

    // A size that is refused changes nothing, as before.
    let before = session.document().clone();
    session
        .set_side(part, Side::Width, Length::ZERO)
        .expect_err("no width at all");
    assert_eq!(session.document(), &before);
}

/// A part turned by an angle has no box of whole nanometres. The place the
/// panel shows for it is the middle of its bottom end, and that is what a
/// new width leaves alone.
#[test]
fn a_part_at_a_free_angle_keeps_its_bottom_end_when_its_width_changes() {
    let folder = TestFolder::new("session-sized-at-an-angle");
    let mut session = session_in(&folder);
    let part = add(&mut session, "2x4");
    let width = stock("2x4").width.fixed().expect("a 2x4 has a width");
    session
        .turn_selected(Axis::Z, read_angle("30").expect("an angle"))
        .expect("the part turns");
    let held = session.document().part(part).expect("the part").clone();
    let Some((shown, Anchor::BottomEnd)) = session.position_of(part) else {
        panic!("a part at a free angle is placed by its bottom end");
    };
    assert_eq!(shown, held.placement.origin);

    session
        .set_side(part, Side::Width, Length::from_nm(width.nm() - INCH))
        .expect("a narrower width");
    let now = session.document().part(part).expect("the part");
    assert_eq!(now.placement, held.placement);
    assert_eq!(
        session.position_of(part),
        Some((shown, Anchor::BottomEnd)),
        "the place the panel shows is the same"
    );
}
