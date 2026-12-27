// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Small exact sums on boxes, in whole nanometres.
//!
//! Every box here belongs to a part of a document, whose sizes are at most
//! `kerf_core::MAX_SIZE` (2^36 nm) and whose origins are within
//! `kerf_core::MAX_REACH` (2^39 nm). Seen from another part's frame a
//! corner is so within 2^41 nm, and a sum or a difference of two such
//! numbers is far inside 64 bits. That is the invariant that lets the sums
//! below use plain `+` and `-` on nanometres.

use kerf_core::{Axis, Direction, Length, Point3};
use kerf_geom::{Cuboid, Extent, Solid, SolidError};

/// How far a cut that runs out through a face of a part reaches past it:
/// 1/64 in, the finest mark on an inch rule. The kernel is then never
/// handed a cut whose face lies exactly in a face of the part it cuts.
/// Any reach far above a float's error at the size of a project would do;
/// this one is on the grid and too small to reach anything a joint keeps
/// past the face.
pub const REACH: Length = Length::SIXTY_FOURTH_INCH;

/// The size of `extent` along `axis`.
pub(crate) const fn size(extent: Extent, axis: Axis) -> Length {
    Length::from_nm(extent.max.along(axis).nm() - extent.min.along(axis).nm())
}

/// Where the face of `extent` that looks along `outward` lies, along that
/// direction's axis.
pub(crate) const fn face(extent: Extent, outward: Direction) -> Length {
    if outward.positive {
        extent.max.along(outward.axis)
    } else {
        extent.min.along(outward.axis)
    }
}

/// How far `point` lies beyond `plane` in the direction `outward`: above
/// zero beyond it, below zero short of it.
pub(crate) const fn beyond(point: Length, plane: Length, outward: Direction) -> Length {
    if outward.positive {
        Length::from_nm(point.nm() - plane.nm())
    } else {
        Length::from_nm(plane.nm() - point.nm())
    }
}

/// `length` moved by `by` in the direction `outward`.
pub(crate) const fn step(length: Length, by: Length, outward: Direction) -> Length {
    if outward.positive {
        Length::from_nm(length.nm() + by.nm())
    } else {
        Length::from_nm(length.nm() - by.nm())
    }
}

/// `extent` with its face that looks along `outward` moved to `to`.
pub(crate) const fn with_face(extent: Extent, outward: Direction, to: Length) -> Extent {
    let mut found = extent;
    if outward.positive {
        found.max = found.max.with(outward.axis, to);
    } else {
        found.min = found.min.with(outward.axis, to);
    }
    found
}

/// What two boxes share, if that is more than nothing along every axis.
pub(crate) fn shared(one: Extent, other: Extent) -> Option<Extent> {
    let mut found = one;
    for axis in Axis::ALL {
        let from = one.min.along(axis).max(other.min.along(axis));
        let to = one.max.along(axis).min(other.max.along(axis));
        if from >= to {
            return None;
        }
        found.min = found.min.with(axis, from);
        found.max = found.max.with(axis, to);
    }
    Some(found)
}

/// The middle of `extent`, rounded towards the low corner where a size is
/// an odd number of nanometres.
pub(crate) fn middle(extent: Extent) -> Point3 {
    let mut found = extent.min;
    for axis in Axis::ALL {
        let (low, high) = (extent.min.along(axis).nm(), extent.max.along(axis).nm());
        found = found.with(axis, Length::from_nm(low + (high - low).div_euclid(2)));
    }
    found
}

/// The point halfway between two points, rounded down.
pub(crate) fn halfway(one: Point3, other: Point3) -> Point3 {
    let mut found = one;
    for axis in Axis::ALL {
        let (one, other) = (one.along(axis).nm(), other.along(axis).nm());
        found = found.with(axis, Length::from_nm((one + other).div_euclid(2)));
    }
    found
}

/// A cut `cut` of a part whose box is `part`, with every face of the cut
/// that lies in a face of the part, or beyond it, taken [`REACH`] past
/// that face. A cut that runs out through a face so reaches past it
/// (`docs/adr/0003-boolean-kernel.md`); a cut that stops inside the part
/// is left as it is.
pub(crate) fn reach_out(cut: Extent, part: Extent) -> Extent {
    let mut found = cut;
    for axis in Axis::ALL {
        if cut.min.along(axis) <= part.min.along(axis) {
            let past = Length::from_nm(part.min.along(axis).nm() - REACH.nm());
            found.min = found.min.with(axis, cut.min.along(axis).min(past));
        }
        if cut.max.along(axis) >= part.max.along(axis) {
            let past = Length::from_nm(part.max.along(axis).nm() + REACH.nm());
            found.max = found.max.with(axis, cut.max.along(axis).max(past));
        }
    }
    found
}

/// The box as a solid.
///
/// # Errors
///
/// Returns an error if the box has no size along some axis, or is out of
/// reach of a solid.
pub(crate) fn solid(extent: Extent) -> Result<Solid, SolidError> {
    Ok(Cuboid::new(extent.min, extent.max)?.into())
}

/// The exact volume of a box, in cubic nanometres.
pub(crate) fn volume(extent: Extent) -> i128 {
    Axis::ALL
        .into_iter()
        .map(|axis| i128::from(size(extent, axis).nm()))
        .product()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extent(min: [i64; 3], max: [i64; 3]) -> Extent {
        Extent {
            min: Point3::from_nm(min[0], min[1], min[2]),
            max: Point3::from_nm(max[0], max[1], max[2]),
        }
    }

    /// A part from 0 to 100 each way. A cut from (-5, 10, 0) to (20, 30,
    /// 100) runs out at the low X face (it is past it) and at both Z faces
    /// (it lies in them); each of those goes 1/64 in, 396,875 nm, past the
    /// part. Its faces inside the part stay where they are. A cut wholly
    /// inside the part is not touched.
    #[test]
    fn a_cut_that_runs_out_through_a_face_reaches_past_it() {
        let part = extent([0, 0, 0], [100, 100, 100]);
        let reached = reach_out(extent([-5, 10, 0], [20, 30, 100]), part);
        assert_eq!(reached, extent([-396_875, 10, -396_875], [20, 30, 396_975]));
        let inside = extent([1, 1, 1], [99, 99, 99]);
        assert_eq!(reach_out(inside, part), inside);
        // A cut that reaches further than that already keeps its own face.
        let far = extent([-1_000_000, 10, 10], [20, 30, 30]);
        assert_eq!(reach_out(far, part).min.x.nm(), -1_000_000);
    }

    #[test]
    fn faces_steps_and_middles() {
        let one = extent([-3, 0, 10], [4, 6, 70]);
        assert_eq!(face(one, Direction::plus(Axis::X)).nm(), 4);
        assert_eq!(face(one, Direction::minus(Axis::Z)).nm(), 10);
        assert_eq!(size(one, Axis::X).nm(), 7);
        assert_eq!(volume(one), 7 * 6 * 60);
        // 7 across from -3: the middle is rounded down to 0.
        assert_eq!(middle(one), Point3::from_nm(0, 3, 40));
        assert_eq!(
            beyond(
                Length::from_nm(12),
                Length::from_nm(10),
                Direction::minus(Axis::Z)
            )
            .nm(),
            -2
        );
        assert_eq!(
            step(
                Length::from_nm(10),
                Length::from_nm(3),
                Direction::minus(Axis::Y)
            )
            .nm(),
            7
        );
        let other = extent([0, 0, 0], [10, 10, 20]);
        assert_eq!(shared(one, other), Some(extent([0, 0, 10], [4, 6, 20])));
        assert_eq!(shared(one, extent([4, 0, 0], [5, 1, 1])), None);
        assert_eq!(
            with_face(one, Direction::plus(Axis::Z), Length::from_nm(90)),
            extent([-3, 0, 10], [4, 6, 90])
        );
        assert_eq!(
            halfway(Point3::from_nm(0, 0, 0), Point3::from_nm(3, -3, 4)),
            Point3::from_nm(1, -2, 2)
        );
    }
}
