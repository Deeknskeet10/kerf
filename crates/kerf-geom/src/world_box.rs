// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The box a part fills in the world.
//!
//! A part that stands square to the world fills a box whose six faces are on
//! whole nanometres, and [`extent`] gives that box exactly. Snapping and the
//! contact test work on such boxes, in whole numbers
//! (`docs/adr/0009-placement.md`). A part at a free angle has no exact box:
//! [`bounds_mm`] gives a float box around it, for framing the camera and for
//! nothing that must be exact.

use kerf_core::{Axis, Length, PartSize, Placement, Point3};

use crate::mm::point_mm;
use crate::place::{nearest_nm, nm_f64, rotation};
use crate::{part_blank, rigid_mm};

/// The exact box, in the world, of a part that stands square to it.
///
/// `min` is the corner with the lowest X, Y and Z, and `max` the one with
/// the highest. A box from [`extent`] has a size above zero along every
/// axis. The fields are open, so a box can be written down in a test or
/// built by a caller; one with no size along some axis touches nothing and
/// overlaps nothing ([`crate::contact`], [`crate::overlaps`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extent {
    /// The corner with the lowest X, Y and Z.
    pub min: Point3,
    /// The corner with the highest X, Y and Z.
    pub max: Point3,
}

impl Extent {
    /// The same box moved by `by`: where a part's box is once the move a
    /// snap asks for has been added to its origin. `None` if a distance does
    /// not fit in 64 bits of nanometres.
    #[must_use]
    pub fn moved_by(self, by: Point3) -> Option<Self> {
        Some(Self {
            min: self.min.checked_add(by)?,
            max: self.max.checked_add(by)?,
        })
    }

    /// The box round this box and `other`: along each axis, from the lower
    /// of their low sides to the higher of their high ones.
    #[must_use]
    pub fn hull(self, other: Self) -> Self {
        let mut found = self;
        for axis in Axis::ALL {
            found.min = found
                .min
                .with(axis, self.min.along(axis).min(other.min.along(axis)));
            found.max = found
                .max
                .with(axis, self.max.along(axis).max(other.max.along(axis)));
        }
        found
    }
}

/// The exact box, in the world, of a part that stands square to it.
///
/// The box is [`part_blank`]'s, the box of
/// `docs/adr/0001-frames-and-the-grid.md`, turned by the placement's square
/// facing and moved to its origin, all in whole nanometres. Where a size is
/// an odd number of nanometres the half nanometre it is off centre by turns
/// with the part: a part 3 nm wide reaches from -1 to 2 across its own X,
/// and from -2 to 1 once it is turned half round.
///
/// `None` if the part is at a free angle (the orientation is not a square
/// facing), which has no exact box. Also `None` if the sizes make no box (one
/// is nothing or less, or out of reach of a solid), or if a face would not
/// fit in 64 bits of nanometres; a document holds no such part.
#[must_use]
pub fn extent(size: PartSize, placement: &Placement) -> Option<Extent> {
    let square = placement.orientation.as_square()?;
    let blank = part_blank(size).ok()?;
    // A turn can make the blank's low corner the high one along a world
    // axis, so the two are put in order again along each.
    let (one, other) = (square.apply(blank.min()), square.apply(blank.max()));
    let origin = placement.origin;
    let mut found = Extent {
        min: origin,
        max: origin,
    };
    for axis in Axis::ALL {
        let (one, other) = (one.along(axis), other.along(axis));
        let from = origin.along(axis);
        found.min = found.min.with(axis, from.checked_add(one.min(other))?);
        found.max = found.max.with(axis, from.checked_add(one.max(other))?);
    }
    Some(found)
}

/// The box in float millimetres of a part at any placement, for framing the
/// camera: its lowest corner, then its highest.
///
/// For a part that stands square this is [`extent`] in millimetres, each
/// face the float nearest to its exact place. For a part at a free angle it
/// is the box around the eight corners of [`part_blank`] as
/// [`crate::rigid_mm`] places them, which is where the corners of its mesh
/// are drawn.
///
/// Sizes that make no box (one is nothing or less, or out of reach of a
/// solid) give the part's origin as both corners: there is nothing to frame
/// but the point where it stands.
#[must_use]
pub fn bounds_mm(size: PartSize, placement: &Placement) -> ([f64; 3], [f64; 3]) {
    if let Some(exact) = extent(size, placement) {
        return (point_mm(exact.min), point_mm(exact.max));
    }
    let rigid = rigid_mm(placement);
    let Ok(blank) = part_blank(size) else {
        return (rigid.translation, rigid.translation);
    };
    let (low, high) = (point_mm(blank.min()), point_mm(blank.max()));
    // Corner `which` is at the high face along X if bit 0 is set, along Y
    // for bit 1 and along Z for bit 2.
    let corner = |which: usize| {
        let pick = |axis: usize| {
            if (which >> axis) & 1 == 0 {
                low[axis]
            } else {
                high[axis]
            }
        };
        rigid.apply([pick(0), pick(1), pick(2)])
    };
    let first = corner(0);
    (1..8)
        .map(corner)
        .fold((first, first), |(mut lowest, mut highest), at| {
            for axis in 0..3 {
                lowest[axis] = lowest[axis].min(at[axis]);
                highest[axis] = highest[axis].max(at[axis]);
            }
            (lowest, highest)
        })
}

/// The middle of a part, in the world, on the nanometre grid: the point a
/// part is turned about.
///
/// **Which way it rounds.** The middle is taken in the part's own frame, as
/// the point (0, 0, `length div 2`): on the line through the part's origin
/// along the grain, half way up. Where a size is an odd number of nanometres
/// the true middle lies half a nanometre further along that axis of the
/// part, towards its right, its front or its top end, and this is the grid
/// point just short of it. It rounds towards the part's own left, back and
/// bottom, whichever way those face in the world.
///
/// That makes the middle a point of the part and not of its world box, and a
/// quarter turn carries it exactly. So a part turned by quarter turns about
/// its own middle keeps that middle, and four such turns bring it back to
/// the nanometre. A middle rounded in the world would shift by a nanometre
/// with the facing.
///
/// For a part at a free angle the point is turned in floats and rounded to
/// the nearest nanometre, a half going away from zero.
///
/// Nothing is checked: a length of nothing or less gives a point all the
/// same. A sum that does not fit in 64 bits of nanometres stops at the
/// largest value they hold; a document's limits keep every part far from
/// that.
#[must_use]
pub fn middle(size: PartSize, placement: &Placement) -> Point3 {
    let half_way_up = Length::from_nm(size.length.nm().div_euclid(2));
    let own = Point3::new(Length::ZERO, Length::ZERO, half_way_up);
    let step = match placement.orientation.as_square() {
        Some(square) => square.apply(own),
        None => {
            // The world direction of the part's Z is the third column.
            let rows = rotation(&placement.orientation);
            let half = nm_f64(half_way_up);
            // No entry of a rotation is more than a rounding error past one,
            // and half a length is at most 2^62 nm, so the product fits in
            // 64 bits. The fallback is never taken.
            let along = |row: usize| nearest_nm(rows[row][2] * half).unwrap_or(Length::ZERO);
            Point3::new(along(0), along(1), along(2))
        }
    };
    let add = |axis: Axis| {
        let (from, by) = (placement.origin.along(axis).nm(), step.along(axis).nm());
        Length::from_nm(from.saturating_add(by))
    };
    Point3::new(add(Axis::X), add(Axis::Y), add(Axis::Z))
}

#[cfg(test)]
mod tests {
    use kerf_core::{Angle, Orientation, Square};

    use super::*;
    use crate::{MAX_COORDINATE, part_mesh};

    const X: Axis = Axis::X;
    const Y: Axis = Axis::Y;
    const Z: Axis = Axis::Z;

    const MM: i64 = Length::NM_PER_MM;

    fn size(width: i64, thickness: i64, length: i64) -> PartSize {
        PartSize {
            width: Length::from_nm(width),
            thickness: Length::from_nm(thickness),
            length: Length::from_nm(length),
        }
    }

    /// A made-up board 90 mm wide, 30 mm thick and 600 mm long.
    fn board() -> PartSize {
        size(90 * MM, 30 * MM, 600 * MM)
    }

    /// A part of 3 x 5 x 7 nm: every size odd, so no middle is on the grid.
    /// In its own frame, by the grid rule: 3 div 2 = 1, so X runs from -1 to
    /// -1 + 3 = 2; 5 div 2 = 2, so Y runs from -2 to 3; Z runs from 0 to 7.
    fn odd() -> PartSize {
        size(3, 5, 7)
    }

    fn box_nm(min: [i64; 3], max: [i64; 3]) -> Extent {
        Extent {
            min: Point3::from_nm(min[0], min[1], min[2]),
            max: Point3::from_nm(max[0], max[1], max[2]),
        }
    }

    fn box_mm(min: [i64; 3], max: [i64; 3]) -> Extent {
        box_nm(min.map(|mm| mm * MM), max.map(|mm| mm * MM))
    }

    fn quarter(about: Axis, quarters: i32, origin: Point3) -> Placement {
        Placement {
            origin,
            orientation: Orientation::from_square(Square::IDENTITY.turned(about, quarters)),
        }
    }

    fn free(turns: &[(Axis, i32)], origin: Point3) -> Placement {
        let mut orientation = Orientation::default();
        for (axis, degrees) in turns {
            orientation = orientation.turned(*axis, Angle::from_degrees(*degrees));
        }
        Placement {
            origin,
            orientation,
        }
    }

    /// The board standing at (1000, 2000, 0) mm. Half of 90 is 45 and half
    /// of 30 is 15, so it reaches from (1000 - 45, 2000 - 15, 0) =
    /// (955, 1985, 0) to (1000 + 45, 2000 + 15, 600) = (1045, 2015, 600) mm.
    #[test]
    fn a_part_at_the_identity_has_the_box_of_the_grid_rule() {
        let placement = Placement::at(Point3::from_nm(1000 * MM, 2000 * MM, 0));
        assert_eq!(
            extent(board(), &placement),
            Some(box_mm([955, 1985, 0], [1045, 2015, 600]))
        );
    }

    /// The hull of (0, 5, -3)..(10, 6, 2) and (-4, 5, 0)..(3, 9, 2) takes
    /// the lower low side and the higher high side along each axis: x from
    /// -4 to 10, y from 5 to 9, z from -3 to 2. It is the same either way
    /// round, and a box's hull with itself is the box. Two boxes that only
    /// touch, flush at x = 10, run on through the face they share.
    #[test]
    fn the_hull_of_two_boxes_takes_the_outer_side_on_each_axis() {
        let one = box_nm([0, 5, -3], [10, 6, 2]);
        let other = box_nm([-4, 5, 0], [3, 9, 2]);
        assert_eq!(one.hull(other), box_nm([-4, 5, -3], [10, 9, 2]));
        assert_eq!(other.hull(one), one.hull(other));
        assert_eq!(one.hull(one), one);
        let flush = box_nm([10, 5, -3], [12, 6, 2]);
        assert_eq!(one.hull(flush), box_nm([0, 5, -3], [12, 6, 2]));
    }

    /// 1/64 in is 396,875 nm, an odd number: 396,875 div 2 = 198,437, so the
    /// low face is at -198,437 and the high face at -198,437 + 396,875 =
    /// 198,438. A width of 3 nm runs from -1 to 2. The length runs from 0.
    /// With the origin at (10, 20, 30) nm each face moves by that much.
    #[test]
    fn an_odd_size_has_its_low_face_at_minus_half_rounded_down() {
        let sixty_fourth = size(3, 396_875, 7);
        assert_eq!(
            extent(sixty_fourth, &Placement::default()),
            Some(box_nm([-1, -198_437, 0], [2, 198_438, 7]))
        );
        assert_eq!(
            extent(sixty_fourth, &Placement::at(Point3::from_nm(10, 20, 30))),
            Some(box_nm([9, -198_417, 30], [12, 198_458, 37]))
        );
    }

    /// The board, in its own frame from (-45, -15, 0) to (45, 15, 600) mm,
    /// turned a quarter about each world axis through its origin.
    ///
    /// - About Z, (x, y, z) goes to (-y, x, z): X is the old Y reversed,
    ///   -15 to 15; Y is the old X, -45 to 45; Z stays 0 to 600.
    /// - About X, (x, y, z) goes to (x, -z, y): X stays -45 to 45; Y is the
    ///   old Z reversed, -600 to 0; Z is the old Y, -15 to 15.
    /// - About Y, (x, y, z) goes to (z, y, -x): X is the old Z, 0 to 600; Y
    ///   stays -15 to 15; Z is the old X reversed, -45 to 45.
    ///
    /// Then the origin (1000, 2000, 3000) mm is added.
    #[test]
    fn a_quarter_turn_about_each_axis_gives_the_box_worked_by_hand() {
        let origin = Point3::from_nm(1000 * MM, 2000 * MM, 3000 * MM);
        assert_eq!(
            extent(board(), &quarter(Z, 1, origin)),
            Some(box_mm([985, 1955, 3000], [1015, 2045, 3600]))
        );
        assert_eq!(
            extent(board(), &quarter(X, 1, origin)),
            Some(box_mm([955, 1400, 2985], [1045, 2000, 3015]))
        );
        assert_eq!(
            extent(board(), &quarter(Y, 1, origin)),
            Some(box_mm([1000, 1985, 2955], [1600, 2015, 3045]))
        );
    }

    /// The part of 3 x 5 x 7 nm, own box from (-1, -2, 0) to (2, 3, 7),
    /// turned through its origin, so the half nanometre each size is off
    /// centre by can be seen to turn with it.
    ///
    /// - About Z, (x, y, z) goes to (-y, x, z): X is -3 to 2, Y is -1 to 2,
    ///   Z is 0 to 7.
    /// - About X, (x, y, z) goes to (x, -z, y): X is -1 to 2, Y is -7 to 0,
    ///   Z is -2 to 3.
    /// - About Y, (x, y, z) goes to (z, y, -x): X is 0 to 7, Y is -2 to 3,
    ///   Z is -2 to 1.
    /// - Half round about Z, (x, y, z) goes to (-x, -y, z): X is -2 to 1, Y
    ///   is -3 to 2, Z is 0 to 7.
    #[test]
    fn the_half_nanometre_of_an_odd_size_turns_with_the_part() {
        let at_origin =
            |about, quarters| extent(odd(), &quarter(about, quarters, Point3::default()));
        assert_eq!(at_origin(Z, 0), Some(box_nm([-1, -2, 0], [2, 3, 7])));
        assert_eq!(at_origin(Z, 1), Some(box_nm([-3, -1, 0], [2, 2, 7])));
        assert_eq!(at_origin(X, 1), Some(box_nm([-1, -7, -2], [2, 0, 3])));
        assert_eq!(at_origin(Y, 1), Some(box_nm([0, -2, -2], [7, 3, 1])));
        assert_eq!(at_origin(Z, 2), Some(box_nm([-2, -3, 0], [1, 2, 7])));
    }

    /// Whichever of the 24 ways a part faces, its box is as long along a
    /// world axis as the part is along the own axis that points that way,
    /// and the part's origin, which is on its bottom end, is on the box.
    #[test]
    fn every_facing_keeps_the_three_sizes() {
        let origin = Point3::from_nm(100, 200, 300);
        for square in Square::all() {
            let placement = Placement {
                origin,
                orientation: Orientation::from_square(square),
            };
            let found = extent(odd(), &placement).unwrap();
            for part_axis in Axis::ALL {
                let world_axis = square.direction_of(part_axis).axis;
                assert_eq!(
                    found.max.along(world_axis).nm() - found.min.along(world_axis).nm(),
                    odd().along(part_axis).nm(),
                    "{square:?}"
                );
            }
            for axis in Axis::ALL {
                assert!(found.min.along(axis) <= origin.along(axis), "{square:?}");
                assert!(origin.along(axis) <= found.max.along(axis), "{square:?}");
            }
        }
    }

    /// A part at a free angle has no exact box, and neither has one whose
    /// sizes make no box or whose faces do not fit in 64 bits.
    #[test]
    fn only_a_square_part_with_a_box_has_an_extent() {
        assert_eq!(extent(board(), &free(&[(Z, 30)], Point3::default())), None);
        // Turned back, it stands square again.
        assert!(extent(board(), &free(&[(Z, 30), (Z, -30)], Point3::default())).is_some());
        // 45 and 45 about one axis are a quarter turn, which is square.
        assert_eq!(
            extent(board(), &free(&[(Z, 45), (Z, 45)], Point3::default())),
            extent(board(), &quarter(Z, 1, Point3::default()))
        );

        assert_eq!(extent(size(0, 1, 1), &Placement::default()), None);
        assert_eq!(extent(size(1, -1, 1), &Placement::default()), None);
        assert_eq!(extent(size(1, 1, 0), &Placement::default()), None);
        assert_eq!(
            extent(size(1, 1, MAX_COORDINATE + 1), &Placement::default()),
            None
        );

        // The top end would be one nanometre past the last number.
        let top = Placement::at(Point3::from_nm(0, 0, i64::MAX - 6));
        assert_eq!(extent(odd(), &top), None);
        let just_fits = Placement::at(Point3::from_nm(0, 0, i64::MAX - 7));
        assert_eq!(
            extent(odd(), &just_fits).map(|found| found.max.z.nm()),
            Some(i64::MAX)
        );
    }

    /// A box moved by (1, -2, 3) nm: each corner moves by that much.
    #[test]
    fn a_box_moves_by_a_step() {
        let moved = box_nm([0, 0, 0], [10, 20, 30]).moved_by(Point3::from_nm(1, -2, 3));
        assert_eq!(moved, Some(box_nm([1, -2, 3], [11, 18, 33])));
        assert_eq!(
            box_nm([0, 0, 0], [i64::MAX, 1, 1]).moved_by(Point3::from_nm(1, 0, 0)),
            None
        );
    }

    /// For a part that stands square, the float box is the exact one in
    /// millimetres. The board turned a quarter about X at (1000, 2000, 3000)
    /// mm reaches from (955, 1400, 2985) to (1045, 2000, 3015) mm, as worked
    /// out above. The part of 3 x 5 x 7 nm reaches from (-1, -2, 0) to
    /// (2, 3, 7) nm, and a nanometre is 0.000001 mm.
    #[test]
    fn the_float_box_of_a_square_part_is_its_extent_in_millimetres() {
        let origin = Point3::from_nm(1000 * MM, 2000 * MM, 3000 * MM);
        assert_eq!(
            bounds_mm(board(), &quarter(X, 1, origin)),
            ([955.0, 1400.0, 2985.0], [1045.0, 2000.0, 3015.0])
        );
        assert_eq!(
            bounds_mm(odd(), &Placement::default()),
            (
                [-0.000_001, -0.000_002, 0.0],
                [0.000_002, 0.000_003, 0.000_007]
            )
        );
        // And so for every facing and an origin that is not a round number.
        let origin = Point3::from_nm(123_456_789, -987_654_321, 55);
        for square in Square::all() {
            let placement = Placement {
                origin,
                orientation: Orientation::from_square(square),
            };
            let exact = extent(odd(), &placement).unwrap();
            assert_eq!(
                bounds_mm(odd(), &placement),
                (point_mm(exact.min), point_mm(exact.max))
            );
        }
    }

    fn assert_box_close(found: ([f64; 3], [f64; 3]), expected: ([f64; 3], [f64; 3])) {
        let all = |bounds: ([f64; 3], [f64; 3])| bounds.0.into_iter().chain(bounds.1);
        for (found_value, expected_value) in all(found).zip(all(expected)) {
            assert!(
                (found_value - expected_value).abs() <= 1e-9,
                "{found:?} is not {expected:?}"
            );
        }
    }

    /// The board turned 45 degrees about Z, through its origin at
    /// (100, 200, 300) mm. A corner (x, y) goes to (k (x - y), k (x + y))
    /// with k the square root of 2 over 2. With x at 45 either way and y at
    /// 15 either way, x - y and x + y each reach 60 either way, and 60 k =
    /// 42.42640687119285 mm. So the box is 42.426... either side of the
    /// origin along X and Y, and from 300 to 900 along Z.
    ///
    /// The board turned 30 degrees about X, at the origin. A corner (y, z)
    /// goes to (c y - s z, s y + c z) with c = 0.8660254037844386 and s =
    /// 0.5, y at 15 either way and z at 0 or 600:
    ///
    /// - the highest Y is c x 15 = 12.990381056766579, and the lowest is
    ///   -12.990381056766579 - 0.5 x 600 = -312.990381056766579;
    /// - the highest Z is 0.5 x 15 + c x 600 = 7.5 + 519.6152422706632 =
    ///   527.1152422706632, and the lowest is -7.5;
    /// - X is not touched: -45 to 45.
    #[test]
    fn the_float_box_of_a_turned_part_is_worked_by_trigonometry() {
        let about_z = free(&[(Z, 45)], Point3::from_nm(100 * MM, 200 * MM, 300 * MM));
        let reach = 42.426_406_871_192_85;
        assert_box_close(
            bounds_mm(board(), &about_z),
            (
                [100.0 - reach, 200.0 - reach, 300.0],
                [100.0 + reach, 200.0 + reach, 900.0],
            ),
        );
        let about_x = free(&[(X, 30)], Point3::default());
        assert_box_close(
            bounds_mm(board(), &about_x),
            (
                [-45.0, -312.990_381_056_766_6, -7.5],
                [45.0, 12.990_381_056_766_58, 527.115_242_270_663_2],
            ),
        );
    }

    /// The float box of a part at a free angle holds every corner of the
    /// part's mesh once the mesh is placed, and no more: each of its six
    /// faces has a corner of the mesh on it. No slack is given, because the
    /// box is made from the same corners by the same move.
    #[test]
    fn the_float_box_encloses_the_placed_mesh_and_no_more() {
        let origin = Point3::from_nm(123_456_789, -987_654_321, 55);
        let placements = [
            free(&[(Z, 30)], origin),
            free(&[(X, 17), (Y, -65)], origin),
            free(&[(Z, 90), (Y, 33), (X, 180), (Z, -121)], origin),
        ];
        for part in [board(), odd(), size(17_859_375, 36_115_625, 300 * MM)] {
            let mesh = part_mesh(part).unwrap();
            for placement in &placements {
                assert_eq!(extent(part, placement), None);
                let rigid = rigid_mm(placement);
                let placed: Vec<[f64; 3]> = mesh
                    .positions
                    .iter()
                    .map(|corner| rigid.apply(*corner))
                    .collect();
                let (lowest, highest) = bounds_mm(part, placement);
                for axis in 0..3 {
                    assert!(lowest[axis] < highest[axis]);
                    assert!(
                        placed
                            .iter()
                            .all(|at| lowest[axis] <= at[axis] && at[axis] <= highest[axis]),
                        "a corner is outside the box along axis {axis}"
                    );
                    assert!(placed.iter().any(|at| at[axis] == lowest[axis]));
                    assert!(placed.iter().any(|at| at[axis] == highest[axis]));
                }
            }
        }
    }

    /// Sizes that make no box leave only the point where the part stands:
    /// (25.4, 0, -25) mm, whether it stands square or not.
    #[test]
    fn a_part_with_no_box_is_framed_as_its_origin() {
        let origin = Point3::from_nm(25_400_000, 0, -25_000_000);
        let at_origin = ([25.4, 0.0, -25.0], [25.4, 0.0, -25.0]);
        assert_eq!(bounds_mm(size(0, 1, 1), &Placement::at(origin)), at_origin);
        assert_eq!(
            bounds_mm(size(1, 1, -5), &free(&[(Z, 30)], origin)),
            at_origin
        );
    }

    /// The board standing at (10, 20, 30) mm: its middle is on the grain
    /// line through its origin, half of 600 mm up, at (10, 20, 330) mm. That
    /// is also the middle of its box, from (-35, 5, 30) to (55, 35, 630).
    ///
    /// Turned a quarter about X through its origin, the grain runs along -Y
    /// (+Z goes onto -Y), so the middle is 300 mm that way:
    /// (10, 20 - 300, 30) = (10, -280, 30) mm.
    #[test]
    fn the_middle_is_half_way_along_the_grain_line() {
        let origin = Point3::from_nm(10 * MM, 20 * MM, 30 * MM);
        assert_eq!(
            middle(board(), &Placement::at(origin)),
            Point3::from_nm(10 * MM, 20 * MM, 330 * MM)
        );
        assert_eq!(
            middle(board(), &quarter(X, 1, origin)),
            Point3::from_nm(10 * MM, -280 * MM, 30 * MM)
        );
    }

    /// The part of 3 x 5 x 7 nm reaches from (-1, -2, 0) to (2, 3, 7), so
    /// its true middle is at (0.5, 0.5, 3.5). The middle given is the grid
    /// point towards the part's left, back and bottom: (0, 0, 3), since
    /// 7 div 2 = 3.
    ///
    /// Turned half round about X, (x, y, z) goes to (x, -y, -z), and the box
    /// runs from (-1, -3, -7) to (2, 2, 0), with its true middle at
    /// (0.5, -0.5, -3.5). The middle given is the same point of the part,
    /// now at (0, 0, -3): still towards the part's bottom end, which in the
    /// world is now upwards.
    #[test]
    fn the_middle_of_an_odd_size_rounds_towards_the_parts_own_low_faces() {
        assert_eq!(
            middle(odd(), &Placement::default()),
            Point3::from_nm(0, 0, 3)
        );
        assert_eq!(
            middle(odd(), &quarter(X, 2, Point3::default())),
            Point3::from_nm(0, 0, -3)
        );
    }

    /// A part turned by a quarter about its own middle keeps that middle,
    /// to the nanometre, whichever way it faces and although every size is
    /// odd. Four such turns bring the whole placement back.
    #[test]
    fn a_quarter_turn_about_the_middle_keeps_the_middle() {
        let origin = Point3::from_nm(123_456_789, -987_654_321, 55);
        for square in Square::all() {
            let start = Placement {
                origin,
                orientation: Orientation::from_square(square),
            };
            let pivot = middle(odd(), &start);
            for about in Axis::ALL {
                let mut placement = start.clone();
                for _ in 0..4 {
                    placement = placement.quarter_turned(about, 1, pivot).unwrap();
                    assert_eq!(middle(odd(), &placement), pivot);
                }
                assert_eq!(placement, start);
            }
        }
    }

    /// The board turned 30 degrees about X, at the origin. Its own middle
    /// (0, 0, 300) mm goes to (0, -300 sin 30, 300 cos 30) =
    /// (0, -150, 259.80762113...) mm, which is 259,807,621.1... nm and
    /// rounds to 259,807,621 nm. From (5, 6, 7) nm the same step is added.
    #[test]
    fn the_middle_of_a_part_at_a_free_angle_is_rounded_to_the_nanometre() {
        assert_eq!(
            middle(board(), &free(&[(X, 30)], Point3::default())),
            Point3::from_nm(0, -150_000_000, 259_807_621)
        );
        assert_eq!(
            middle(board(), &free(&[(X, 30)], Point3::from_nm(5, 6, 7))),
            Point3::from_nm(5, -149_999_994, 259_807_628)
        );
    }

    /// Sizes and places no document holds do not panic: the sum stops at
    /// the largest value 64 bits hold.
    #[test]
    fn a_middle_that_does_not_fit_stops_at_the_limit() {
        let far = Placement::at(Point3::from_nm(0, 0, i64::MAX));
        assert_eq!(middle(board(), &far), Point3::from_nm(0, 0, i64::MAX));
        let longest = size(1, 1, i64::MAX);
        assert_eq!(
            middle(longest, &free(&[(X, 30)], Point3::from_nm(0, i64::MIN, 0))).y,
            Length::from_nm(i64::MIN)
        );
        assert_eq!(
            middle(size(1, 1, i64::MIN), &Placement::default()),
            Point3::from_nm(0, 0, i64::MIN / 2)
        );
    }
}
