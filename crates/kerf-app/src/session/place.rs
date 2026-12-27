// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where a part added from the library is put down.
//!
//! The rule, in the order it is applied:
//!
//! 1. **Lying flat along X.** The part's length runs along the world's +X,
//!    its width along +Y and its thickness up +Z: a board on the floor.
//! 2. **On the ground.** The lowest face of its box is at Z = 0 exactly.
//!    The box is `kerf_geom::extent`'s, so nothing here halves a thickness.
//! 3. **Starting at the origin.** The box's lowest corner starts at the
//!    world's origin, so the near ends of the parts line up at X = 0.
//! 4. **Clear of every other part.** While the box shares volume with the
//!    box of any part in the project, whatever its layer and whether or not
//!    it is shown, the new part moves along +Y to one [`gap`] beyond the
//!    farthest side of the parts it meets. Parts end up in a row, like
//!    boards laid out side by side.
//!
//! A part at a free angle has no exact box. It is given one that is sure to
//! hold it: its origin, and its three sizes added together out from there
//! in every direction.
//!
//! Everything is in whole nanometres.

use kerf_core::{
    Axis, Direction, Document, Length, Orientation, Part, PartSize, Placement, Point3, Square,
    Units,
};
use kerf_geom::{Extent, extent, overlaps};

use super::SessionError;

/// The room left between a new part and the part it would have landed on:
/// an inch in the inch settings, 25 mm in millimetres. It is not a stock
/// size, only how far apart boards are laid out.
#[must_use]
pub const fn gap(units: Units) -> Length {
    match units {
        Units::FractionalInches | Units::DecimalInches => Length::from_nm(Length::NM_PER_INCH),
        Units::Millimetres => Length::from_nm(25 * Length::NM_PER_MM),
    }
}

/// How a new part faces: its X along the world's +Y and its Y along +Z, so
/// that its Z, the length, runs along +X.
#[must_use]
#[expect(
    clippy::expect_used,
    reason = "Y and Z are different axes, which is all `Square::new` asks of its two directions"
)]
pub fn lying_flat() -> Square {
    Square::new(Direction::plus(Axis::Y), Direction::plus(Axis::Z))
        .expect("two directions along different axes make a facing")
}

/// Where a new part of `size` goes in `document`, by the rule at the top of
/// this file.
///
/// # Errors
///
/// [`SessionError::NoBox`] if the sizes make no box, [`SessionError::TooFar`]
/// if a place does not fit in a length, and [`SessionError::NoRoom`] if no
/// free place was found, which cannot happen: each step clears one part
/// more for good.
pub fn free_place(document: &Document, size: PartSize) -> Result<Placement, SessionError> {
    let facing = Orientation::from_square(lying_flat());
    // Where the box is while the part's own origin is at the world's.
    let unmoved = extent(
        size,
        &Placement {
            origin: Point3::default(),
            orientation: facing.clone(),
        },
    )
    .ok_or(SessionError::NoBox)?;
    // The move that brings the box's lowest corner to the world's origin.
    let to_origin = Point3::default()
        .checked_sub(unmoved.min)
        .ok_or(SessionError::TooFar)?;
    let mut found = unmoved.moved_by(to_origin).ok_or(SessionError::TooFar)?;

    let others: Vec<Extent> = document
        .parts()
        .iter()
        .filter_map(|part| reach_of(document, part))
        .collect();
    let gap = gap(document.units());
    // Each pass moves the box beyond every part it meets, and it only ever
    // moves along +Y, so a part once cleared stays cleared: one pass more
    // than there are parts is enough.
    for _ in 0..=others.len() {
        let farthest = others
            .iter()
            .filter(|other| overlaps(found, **other))
            .map(|other| other.max.y)
            .max();
        let Some(farthest) = farthest else {
            let origin = found
                .min
                .checked_sub(unmoved.min)
                .ok_or(SessionError::TooFar)?;
            return Ok(Placement {
                origin,
                orientation: facing,
            });
        };
        let to = farthest.checked_add(gap).ok_or(SessionError::TooFar)?;
        let by = to.checked_sub(found.min.y).ok_or(SessionError::TooFar)?;
        found = found
            .moved_by(Point3::default().with(Axis::Y, by))
            .ok_or(SessionError::TooFar)?;
    }
    Err(SessionError::NoRoom)
}

/// A box that is sure to hold `part`: its exact box if it stands square,
/// and otherwise its three sizes added together, out from its origin in
/// every direction. No point of a part is further from its origin than
/// that, however it is turned.
pub(super) fn reach_of(document: &Document, part: &Part) -> Option<Extent> {
    let size = document.size_of(part.id)?;
    if let Some(exact) = extent(size, &part.placement) {
        return Some(exact);
    }
    let reach = size
        .length
        .checked_add(size.width)?
        .checked_add(size.thickness)?;
    let out = Point3::new(reach, reach, reach);
    let origin = part.placement.origin;
    Some(Extent {
        min: origin.checked_sub(out)?,
        max: origin.checked_add(out)?,
    })
}
