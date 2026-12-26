// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Whether two parts touch, and whether they collide.
//!
//! This is the one contact test (`docs/spec-risks.md`, B8). Snapping puts a
//! part against another, and milestone 2 will ask which faces of two parts
//! meet before it offers a joint; both must mean the same thing by "touch",
//! so both ask [`contact`]. It works on the exact world boxes of parts that
//! stand square ([`crate::extent`]), compares whole nanometres, and adds or
//! subtracts nothing, so there is no tolerance in it and no number it cannot
//! take.

use kerf_core::{Axis, Length, Point3};

use crate::Extent;

/// One of the two boxes given to [`contact`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Which {
    /// The first box given.
    One,
    /// The second box given.
    Other,
}

/// How two boxes touch: face against face, in one plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Contact {
    /// The world axis the shared plane is square to.
    pub axis: Axis,
    /// Which box is on the low side of the plane. Its high face along `axis`
    /// is the one that touches, and the other box's low face meets it.
    pub low: Which,
    /// Where the shared plane is along `axis`.
    pub plane: Length,
    /// The rectangle the two faces share, as its corner with the lowest
    /// coordinates. It lies in the plane: along `axis` it is at `plane`.
    pub min: Point3,
    /// The opposite corner of the shared rectangle. Along `axis` it is at
    /// `plane` too, and along each of the other two axes it is above `min`.
    pub max: Point3,
}

/// Whether a box has a size above zero along every axis.
fn has_size(extent: Extent) -> bool {
    Axis::ALL
        .into_iter()
        .all(|axis| extent.min.along(axis) < extent.max.along(axis))
}

/// How two boxes touch.
///
/// They touch if a face of one lies in the same plane as a face of the
/// other, the two boxes are on opposite sides of that plane, and the two
/// faces share a rectangle that is more than nothing along both of its
/// sides.
///
/// `None` if the boxes are apart, even by one nanometre; if they share
/// volume, even one nanometre deep; or if they meet only along an edge or at
/// a corner. Also `None` if either box has no size along some axis, which
/// [`crate::extent`] never gives.
///
/// Two boxes can touch across one axis at most: to touch across a second
/// they would have to share no length along it, and then the faces across
/// the first would share no rectangle.
#[must_use]
pub fn contact(one: Extent, other: Extent) -> Option<Contact> {
    if !(has_size(one) && has_size(other)) {
        return None;
    }
    Axis::ALL
        .into_iter()
        .find_map(|axis| contact_across(one, other, axis))
}

/// The contact square to `axis`, if there is one.
fn contact_across(one: Extent, other: Extent, axis: Axis) -> Option<Contact> {
    let (low, plane) = if one.max.along(axis) == other.min.along(axis) {
        (Which::One, one.max.along(axis))
    } else if other.max.along(axis) == one.min.along(axis) {
        (Which::Other, other.max.along(axis))
    } else {
        return None;
    };
    let mut min = Point3::default().with(axis, plane);
    let mut max = min;
    for across in [axis.next(), axis.next().next()] {
        let from = one.min.along(across).max(other.min.along(across));
        let to = one.max.along(across).min(other.max.along(across));
        if from >= to {
            return None;
        }
        min = min.with(across, from);
        max = max.with(across, to);
    }
    Some(Contact {
        axis,
        low,
        plane,
        min,
        max,
    })
}

/// Whether two boxes share volume: the parts would collide.
///
/// Boxes that only touch, face to face, along an edge or at a corner, share
/// none. Nor does a box with no size along some axis, which
/// [`crate::extent`] never gives.
#[must_use]
pub fn overlaps(one: Extent, other: Extent) -> bool {
    has_size(one)
        && has_size(other)
        && Axis::ALL.into_iter().all(|axis| {
            one.min.along(axis) < other.max.along(axis)
                && other.min.along(axis) < one.max.along(axis)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn box_nm(min: [i64; 3], max: [i64; 3]) -> Extent {
        Extent {
            min: Point3::from_nm(min[0], min[1], min[2]),
            max: Point3::from_nm(max[0], max[1], max[2]),
        }
    }

    /// A cube of 10 nm with a corner at the origin.
    fn cube() -> Extent {
        box_nm([0, 0, 0], [10, 10, 10])
    }

    /// The cube reaches X = 10. A box from X = 10 to 20 starts there, so the
    /// plane X = 10 is shared, with the cube on the low side. Along Y the
    /// cube runs 0 to 10 and the box 5 to 15: they share 5 to 10. Along Z
    /// the cube runs 0 to 10 and the box -5 to 5: they share 0 to 5.
    #[test]
    fn two_boxes_face_to_face_touch_in_the_rectangle_they_share() {
        let neighbour = box_nm([10, 5, -5], [20, 15, 5]);
        let expected = Contact {
            axis: Axis::X,
            low: Which::One,
            plane: Length::from_nm(10),
            min: Point3::from_nm(10, 5, 0),
            max: Point3::from_nm(10, 10, 5),
        };
        assert_eq!(contact(cube(), neighbour), Some(expected));
        // Asked the other way round, the same plane and rectangle, with the
        // other box named as the low one.
        assert_eq!(
            contact(neighbour, cube()),
            Some(Contact {
                low: Which::Other,
                ..expected
            })
        );
        assert!(!overlaps(cube(), neighbour));
        assert!(!overlaps(neighbour, cube()));
    }

    /// The same across Y and across Z. A box on top of the cube, from Z = 10
    /// up, reaching past the cube all round: the shared rectangle is the
    /// whole top of the cube. A box behind it, ending at Y = 0, and half as
    /// wide: X from 2 to 7 and Z from 0 to 10 are shared.
    #[test]
    fn a_touch_is_found_across_each_axis() {
        let on_top = box_nm([-5, -5, 10], [15, 15, 12]);
        assert_eq!(
            contact(cube(), on_top),
            Some(Contact {
                axis: Axis::Z,
                low: Which::One,
                plane: Length::from_nm(10),
                min: Point3::from_nm(0, 0, 10),
                max: Point3::from_nm(10, 10, 10),
            })
        );
        let behind = box_nm([2, -8, 0], [7, 0, 30]);
        assert_eq!(
            contact(cube(), behind),
            Some(Contact {
                axis: Axis::Y,
                low: Which::Other,
                plane: Length::ZERO,
                min: Point3::from_nm(2, 0, 0),
                max: Point3::from_nm(7, 0, 10),
            })
        );
    }

    /// A box from (10, 10, 0): it meets the cube only along the edge where
    /// X = 10 and Y = 10. The faces at X = 10 lie in one plane, but along Y
    /// the cube ends at 10 where the box begins, so they share no rectangle.
    #[test]
    fn boxes_that_meet_along_an_edge_do_not_touch() {
        let along_an_edge = box_nm([10, 10, 0], [20, 20, 10]);
        assert_eq!(contact(cube(), along_an_edge), None);
        assert_eq!(contact(along_an_edge, cube()), None);
        assert!(!overlaps(cube(), along_an_edge));
    }

    /// A box from (10, 10, 10): it meets the cube at that one corner.
    #[test]
    fn boxes_that_meet_at_a_corner_do_not_touch() {
        let at_a_corner = box_nm([10, 10, 10], [20, 20, 20]);
        assert_eq!(contact(cube(), at_a_corner), None);
        assert_eq!(contact(at_a_corner, cube()), None);
        assert!(!overlaps(cube(), at_a_corner));
    }

    /// The cube ends at X = 10 and the box begins at X = 11: one nanometre
    /// of air. Not touching, and not colliding.
    #[test]
    fn a_gap_of_one_nanometre_is_not_a_touch() {
        let apart = box_nm([11, 0, 0], [21, 10, 10]);
        assert_eq!(contact(cube(), apart), None);
        assert_eq!(contact(apart, cube()), None);
        assert!(!overlaps(cube(), apart));
        assert!(!overlaps(apart, cube()));
    }

    /// The cube ends at X = 10 and the box begins at X = 9: they share a
    /// slab one nanometre thick. Colliding, and so not touching.
    #[test]
    fn an_overlap_of_one_nanometre_is_a_collision_and_not_a_touch() {
        let into = box_nm([9, 0, 0], [19, 10, 10]);
        assert_eq!(contact(cube(), into), None);
        assert_eq!(contact(into, cube()), None);
        assert!(overlaps(cube(), into));
        assert!(overlaps(into, cube()));
        // One nanometre into the cube along every axis, at its far corner.
        let corner = box_nm([9, 9, 9], [19, 19, 19]);
        assert!(overlaps(cube(), corner));
        // A box inside another, and a box against itself.
        assert!(overlaps(cube(), box_nm([4, 4, 4], [5, 5, 5])));
        assert!(overlaps(cube(), cube()));
        assert_eq!(contact(cube(), cube()), None);
    }

    /// Faces in one plane whose rectangles share one nanometre each way
    /// touch. Moved one nanometre along Y, they share only a line, and one
    /// more, nothing.
    #[test]
    fn the_shared_rectangle_must_be_more_than_a_line() {
        let just = box_nm([10, 9, 9], [20, 19, 19]);
        assert_eq!(
            contact(cube(), just),
            Some(Contact {
                axis: Axis::X,
                low: Which::One,
                plane: Length::from_nm(10),
                min: Point3::from_nm(10, 9, 9),
                max: Point3::from_nm(10, 10, 10),
            })
        );
        assert_eq!(contact(cube(), box_nm([10, 10, 9], [20, 20, 19])), None);
        assert_eq!(contact(cube(), box_nm([10, 11, 9], [20, 21, 19])), None);
    }

    /// Boxes far apart across the plane's own axes do not touch although a
    /// face of each is in the plane X = 10.
    #[test]
    fn faces_in_one_plane_but_apart_do_not_touch() {
        let far = box_nm([10, 500, 0], [20, 510, 10]);
        assert_eq!(contact(cube(), far), None);
        assert!(!overlaps(cube(), far));
    }

    /// A box with no size along an axis is not a part: it touches nothing
    /// and collides with nothing, whichever way round it is asked. Nor does
    /// one written with its corners the wrong way round.
    #[test]
    fn a_box_with_no_size_touches_and_overlaps_nothing() {
        let sheet = box_nm([10, 0, 0], [10, 10, 10]);
        let inside = box_nm([5, 0, 0], [5, 10, 10]);
        let backwards = box_nm([20, 10, 10], [10, 0, 0]);
        for flat in [sheet, inside, backwards] {
            assert_eq!(contact(cube(), flat), None);
            assert_eq!(contact(flat, cube()), None);
            assert!(!overlaps(cube(), flat));
            assert!(!overlaps(flat, cube()));
        }
    }

    /// Nothing is added or subtracted, so the ends of the 64 bits are
    /// numbers like any other: a box that ends at the last number touches
    /// nothing beyond it, and the two halves of all there is touch at zero.
    #[test]
    fn the_largest_numbers_are_compared_like_any_other() {
        let (lowest, highest) = (i64::MIN, i64::MAX);
        let below = box_nm([lowest, lowest, lowest], [highest, highest, 0]);
        let above = box_nm([lowest, lowest, 0], [highest, highest, highest]);
        let touch = contact(below, above).unwrap();
        assert_eq!(
            (touch.axis, touch.low, touch.plane),
            (Axis::Z, Which::One, Length::ZERO)
        );
        assert_eq!(touch.min, Point3::from_nm(lowest, lowest, 0));
        assert_eq!(touch.max, Point3::from_nm(highest, highest, 0));
        assert!(!overlaps(below, above));
        assert!(overlaps(below, below));
    }
}
