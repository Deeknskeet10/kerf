// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where a part stands, as numbers a kernel and a renderer can use.
//!
//! `kerf-core` keeps a placement exact: a point in whole nanometres, one of
//! 24 square facings, and a list of turns in millionths of a degree
//! (`docs/adr/0009-placement.md`). It holds no matrix and no float. This
//! module is where the floats are made:
//!
//! - [`rigid_mm`] writes a placement as a rotation matrix and a shift in
//!   millimetres, which is what a mesh is placed with.
//! - [`turned_about`] turns a placement by any angle about a point. A free
//!   angle needs a sine and a cosine, so the new origin is rounded to the
//!   nanometre here, once, and the command stores the result.
//!
//! A turn is right-handed everywhere: a positive angle about Z carries +X
//! towards +Y.

use kerf_core::{Angle, Axis, Length, Orientation, Placement, Point3, Square};

use crate::RigidMm;
use crate::mm::point_mm;

/// The rows of a rotation matrix. Row `i` gives the world coordinate `i` of
/// a point from its three coordinates in the part's frame.
pub(crate) type Rows = [[f64; 3]; 3];

/// Where an axis comes in a row or a column: X first, then Y, then Z.
const fn index(axis: Axis) -> usize {
    match axis {
        Axis::X => 0,
        Axis::Y => 1,
        Axis::Z => 2,
    }
}

/// A square facing as a matrix. Column `j` is the world direction of the
/// part's axis `j`, so every entry is a nought or a one, with or without a
/// minus sign, and no arithmetic has touched any of them.
fn square_rows(square: Square) -> Rows {
    let mut rows = [[0.0; 3]; 3];
    for part_axis in Axis::ALL {
        let direction = square.direction_of(part_axis);
        rows[index(direction.axis)][index(part_axis)] = if direction.positive { 1.0 } else { -1.0 };
    }
    rows
}

/// The sine and cosine of an angle. The angle is a whole number of
/// millionths of a degree, which a float holds exactly.
fn sin_cos(angle: Angle) -> (f64, f64) {
    (f64::from(angle.microdegrees()) / 1e6)
        .to_radians()
        .sin_cos()
}

/// A right-handed turn about a world axis as a matrix. Going round X, Y, Z
/// from the axis turned about, the first axis met is carried towards the
/// second: about Z, +X towards +Y.
fn turn_rows(about: Axis, angle: Angle) -> Rows {
    let (sin, cos) = sin_cos(angle);
    let fixed = index(about);
    let (first, second) = (index(about.next()), index(about.next().next()));
    let mut rows = [[0.0; 3]; 3];
    rows[fixed][fixed] = 1.0;
    rows[first][first] = cos;
    rows[first][second] = -sin;
    rows[second][first] = sin;
    rows[second][second] = cos;
    rows
}

/// The matrix that does `first` and then `then`: `then` times `first`.
fn after(then: &Rows, first: &Rows) -> Rows {
    let mut rows = [[0.0; 3]; 3];
    for (row, then_row) in rows.iter_mut().zip(then) {
        for (column, entry) in row.iter_mut().enumerate() {
            *entry = then_row[0] * first[0][column]
                + then_row[1] * first[1][column]
                + then_row[2] * first[2][column];
        }
    }
    rows
}

/// An orientation as a matrix: the square facing, then each turn in the
/// order it is listed. A part that stands square has no turns, and its
/// matrix is the facing's own, untouched.
pub(crate) fn rotation(orientation: &Orientation) -> Rows {
    orientation
        .turns()
        .iter()
        .fold(square_rows(orientation.square()), |rows, turn| {
            after(&turn_rows(turn.axis, turn.angle), &rows)
        })
}

/// The placement as a rotation matrix and a translation in millimetres.
///
/// This is what a part's mesh, made in the part's own frame, is placed in
/// the world with. For a square facing every matrix entry is exactly 0.0,
/// 1.0 or -1.0, so a part that stands square to the world keeps faces that
/// are square to it: no entry is the rounded cosine of a quarter turn.
///
/// For a part at a free angle the matrix is a product of rotations in
/// floats, and misses a true rotation by about 1e-16 for each turn.
///
/// Nothing is checked here: the origin may be any point. A kernel refuses a
/// shift beyond the reach of a solid when the tree it is in is evaluated
/// ([`crate::check_tree`]).
#[must_use]
pub fn rigid_mm(placement: &Placement) -> RigidMm {
    RigidMm {
        rotation: rotation(&placement.orientation),
        translation: point_mm(placement.origin),
    }
}

/// A length as a float count of nanometres.
pub(crate) fn nm_f64(length: Length) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "exact up to 2^53 nm, about 9,000 km, which is far past the \
                  reach of a document; a longer length is rounded here, and \
                  the callers say what that costs"
    )]
    let nm = length.nm() as f64;
    nm
}

/// A float count of nanometres as the nearest whole one. A count that falls
/// exactly between two goes to the one further from zero. `None` if it is
/// not a number or does not fit in 64 bits.
pub(crate) fn nearest_nm(nm: f64) -> Option<Length> {
    // 2^63 as a float. The whole numbers that 64 bits hold run from its
    // opposite up to, and not including, itself.
    const PAST_THE_LAST: f64 = 9_223_372_036_854_775_808.0;
    let rounded = nm.round();
    if !(-PAST_THE_LAST..PAST_THE_LAST).contains(&rounded) {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a whole number, just checked to be within what 64 bits hold"
    )]
    let whole = rounded as i64;
    Some(Length::from_nm(whole))
}

/// Float millimetres as a length: the nearest whole nanometre, a half going
/// away from zero.
///
/// This is the way back from the pointer to the document. Where the
/// pointer's ray meets the ground or a face is worked out in float
/// millimetres, and a document holds whole nanometres. The caller rounds
/// the answer to the step a drag moves in (`kerf_core::units::round_to`).
///
/// `None` if `mm` is not a number or does not fit in 64 bits of nanometres.
#[must_use]
pub fn length_from_mm(mm: f64) -> Option<Length> {
    nearest_nm(mm * 1e6)
}

/// A point in float millimetres as a point of the document: each of the
/// three through [`length_from_mm`].
#[must_use]
pub fn point_from_mm(mm: [f64; 3]) -> Option<Point3> {
    Some(Point3::new(
        length_from_mm(mm[0])?,
        length_from_mm(mm[1])?,
        length_from_mm(mm[2])?,
    ))
}

/// The placement after a turn of any angle about the world axis `about`,
/// through the point `pivot`.
///
/// The orientation is `orientation.turned(about, angle)`. The origin is
/// carried round the pivot and lands on the nanometre grid.
///
/// - **A whole number of quarter turns is exact.** It gives exactly what
///   [`Placement::quarter_turned`] gives, with no float anywhere, so four of
///   them in a row give the same placement back.
/// - **Any other angle is rounded once.** The step from the pivot to the
///   origin is turned in floats and rounded to the nearest nanometre, a half
///   going away from zero. Within the reach of a document the float result
///   is good to about a thousandth of a nanometre, so the rounding is the
///   true one unless the true value is that close to half a nanometre. The
///   distance along `about` is not touched and stays exact.
///
/// Because of that rounding, turning by an angle and then back by the same
/// angle about the same point can leave the origin one nanometre from where
/// it started, along each of the two axes that turn. The orientation comes
/// back exactly: the two turns add up to nothing.
///
/// `None` if a distance does not fit in 64 bits of nanometres.
#[must_use]
pub fn turned_about(
    placement: &Placement,
    about: Axis,
    angle: Angle,
    pivot: Point3,
) -> Option<Placement> {
    if let Some(quarters) = angle.quarter_turns() {
        return placement.quarter_turned(about, quarters, pivot);
    }
    let from_pivot = placement.origin.checked_sub(pivot)?;
    let (sin, cos) = sin_cos(angle);
    // The same two axes, in the same order, as in `turn_rows`.
    let (first, second) = (about.next(), about.next().next());
    let (along_first, along_second) = (
        nm_f64(from_pivot.along(first)),
        nm_f64(from_pivot.along(second)),
    );
    let turned = from_pivot
        .with(first, nearest_nm(cos * along_first - sin * along_second)?)
        .with(second, nearest_nm(sin * along_first + cos * along_second)?);
    Some(Placement {
        origin: pivot.checked_add(turned)?,
        orientation: placement.orientation.clone().turned(about, angle),
    })
}

/// The placement of the mirrored copy of a part `length` long that stands
/// at `placement`, for the mirror square to `across` at `at`
/// (`docs/adr/0017-a-mirrored-copy.md`).
///
/// The copy's own Z is turned over and its origin is the image of the
/// original's top end ([`Placement::mirrored`]). Exact when the part stands
/// square: the top end is then worked out in whole nanometres
/// ([`Placement::top_end`]). When a free turn tilts the part's length, the
/// top end is the origin plus the length along the turned Z, worked out in
/// floats and rounded to the nearest nanometre, a half going away from
/// zero, as [`turned_about`] rounds. The copy can then stand up to a
/// nanometre from the true image along each axis; mirroring it back can
/// leave it a nanometre from where it was.
///
/// `None` if a distance does not fit, or the copy's origin is beyond a
/// document's reach.
#[must_use]
pub fn mirrored_placement(
    placement: &Placement,
    length: Length,
    across: Axis,
    at: Length,
) -> Option<Placement> {
    let top_end = match placement.top_end(length) {
        Some(exact) => exact,
        None if placement.orientation.as_square().is_some() => return None,
        None => {
            let rows = rotation(&placement.orientation);
            let along = nm_f64(length);
            let mut top = placement.origin;
            for axis in Axis::ALL {
                let step = nearest_nm(rows[index(axis)][index(Axis::Z)] * along)?;
                top = top.with(axis, placement.origin.along(axis).checked_add(step)?);
            }
            top
        }
    };
    placement.mirrored(across, at, top_end)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    const X: Axis = Axis::X;
    const Y: Axis = Axis::Y;
    const Z: Axis = Axis::Z;

    /// The square root of 3, halved: the cosine of 30 degrees.
    /// 1.7320508075688772 / 2.
    const COS_30: f64 = 0.866_025_403_784_438_6;
    /// The sine of 30 degrees is one half.
    const SIN_30: f64 = 0.5;
    /// The square root of 2, halved: the sine and the cosine of 45 degrees.
    /// 1.4142135623730951 / 2 = 0.7071067811865476, which the standard
    /// library has as one over the square root of 2.
    const COS_45: f64 = std::f64::consts::FRAC_1_SQRT_2;

    /// 28 1/2 in is 723.9 mm, which is 723,900,000 nm. 0.4 nm is nearer to
    /// nothing and 0.6 nm is nearer to one. What is not a number, or is too
    /// far for 64 bits (10^19 mm is 10^25 nm), has no length.
    #[test]
    fn float_millimetres_come_back_as_the_nearest_nanometre() {
        assert_eq!(length_from_mm(723.9), Some(Length::from_nm(723_900_000)));
        assert_eq!(length_from_mm(-38.1), Some(Length::from_nm(-38_100_000)));
        assert_eq!(length_from_mm(0.000_000_4), Some(Length::from_nm(0)));
        assert_eq!(length_from_mm(0.000_000_6), Some(Length::from_nm(1)));
        assert_eq!(length_from_mm(-0.000_000_6), Some(Length::from_nm(-1)));
        assert_eq!(length_from_mm(f64::NAN), None);
        assert_eq!(length_from_mm(f64::INFINITY), None);
        assert_eq!(length_from_mm(1e19), None);

        // A point on the 1/64 in grid goes out to millimetres and comes
        // back as itself: 28 1/2 in, -1 1/2 in and 3/4 in.
        let exact = Point3::new(
            Length::from_nm(723_900_000),
            Length::from_nm(-38_100_000),
            Length::from_nm(19_050_000),
        );
        assert_eq!(point_mm(exact), [723.9, -38.1, 19.05]);
        assert_eq!(point_from_mm(point_mm(exact)), Some(exact));
        assert_eq!(point_from_mm([0.0, f64::NAN, 0.0]), None);
    }

    fn degrees(degrees: i32) -> Angle {
        Angle::from_degrees(degrees)
    }

    fn facing(square: Square) -> Placement {
        Placement {
            origin: Point3::default(),
            orientation: Orientation::from_square(square),
        }
    }

    fn turned(turns: &[(Axis, i32)]) -> Placement {
        let mut orientation = Orientation::default();
        for (axis, angle) in turns {
            orientation = orientation.turned(*axis, degrees(*angle));
        }
        Placement {
            origin: Point3::default(),
            orientation,
        }
    }

    fn assert_close(found: &Rows, expected: &Rows, within: f64) {
        for (found_row, expected_row) in found.iter().zip(expected) {
            for (found_entry, expected_entry) in found_row.iter().zip(expected_row) {
                assert!(
                    (found_entry - expected_entry).abs() <= within,
                    "{found:?} is not {expected:?}"
                );
            }
        }
    }

    /// A quarter turn about Z carries +X onto +Y and +Y onto -X, so the
    /// first column is (0, 1, 0) and the second (-1, 0, 0). About X, +Y goes
    /// onto +Z and +Z onto -Y: columns (1, 0, 0), (0, 0, 1), (0, -1, 0).
    /// About Y, +Z goes onto +X and +X onto -Z: columns (0, 0, -1),
    /// (0, 1, 0), (1, 0, 0). Written below as rows.
    #[test]
    fn a_single_quarter_turn_is_the_matrix_written_by_hand() {
        let quarter = |about| rigid_mm(&facing(Square::IDENTITY.turned(about, 1))).rotation;
        assert_eq!(
            quarter(Z),
            [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]
        );
        assert_eq!(
            quarter(X),
            [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]]
        );
        assert_eq!(
            quarter(Y),
            [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]]
        );
        assert_eq!(
            rigid_mm(&Placement::default()).rotation,
            RigidMm::IDENTITY.rotation
        );
    }

    /// Each of the 24 facings: nine entries that are bit for bit 0.0, 1.0 or
    /// -1.0 (so not -0.0 either), one of them not zero in every row and in
    /// every column, and right-handed: the first row crossed with the second
    /// is the third. The 24 matrices are all different, and each sends the
    /// point (1, 2, 3) mm where `Square::apply` sends it in whole
    /// nanometres.
    #[test]
    fn every_square_facing_is_a_matrix_of_noughts_and_ones() {
        let allowed = [0.0_f64, 1.0, -1.0].map(f64::to_bits);
        let mut seen = HashSet::new();
        for square in Square::all() {
            let rigid = rigid_mm(&facing(square));
            let rows = rigid.rotation;
            for entry in rows.iter().flatten() {
                assert!(allowed.contains(&entry.to_bits()), "{rows:?}");
            }
            for line in 0..3 {
                let in_row = rows[line].iter().filter(|entry| **entry != 0.0).count();
                let in_column = rows.iter().filter(|row| row[line] != 0.0).count();
                assert_eq!((in_row, in_column), (1, 1), "{rows:?}");
            }
            let cross = [
                rows[0][1] * rows[1][2] - rows[0][2] * rows[1][1],
                rows[0][2] * rows[1][0] - rows[0][0] * rows[1][2],
                rows[0][0] * rows[1][1] - rows[0][1] * rows[1][0],
            ];
            assert_eq!(cross, rows[2], "{rows:?}");

            let exact = square.apply(Point3::from_nm(1_000_000, 2_000_000, 3_000_000));
            assert_eq!(rigid.apply([1.0, 2.0, 3.0]), point_mm(exact));
            seen.insert(rows.map(|row| row.map(f64::to_bits)));
        }
        assert_eq!(seen.len(), 24);
    }

    /// 25,400,000 nm is 25.4 mm and -25,000,000 nm is -25 mm. The shift is
    /// the origin, whatever the facing.
    #[test]
    fn the_shift_is_the_origin_in_millimetres() {
        let origin = Point3::from_nm(25_400_000, 0, -25_000_000);
        let standing = rigid_mm(&Placement::at(origin));
        assert_eq!(standing.translation, [25.4, 0.0, -25.0]);
        let lying = rigid_mm(&Placement::at(origin).quarter_turned(X, 1, origin).unwrap());
        assert_eq!(lying.translation, [25.4, 0.0, -25.0]);
    }

    /// 30 degrees about Z: +X goes to (cos, sin, 0) and +Y to (-sin, cos, 0).
    /// About X: +Y to (0, cos, sin) and +Z to (0, -sin, cos). About Y: +Z to
    /// (sin, 0, cos) and +X to (cos, 0, -sin). Those are the columns.
    #[test]
    fn a_free_turn_is_the_plain_rotation_about_its_axis() {
        let (c, s) = (COS_30, SIN_30);
        assert_close(
            &rigid_mm(&turned(&[(Z, 30)])).rotation,
            &[[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]],
            1e-15,
        );
        assert_close(
            &rigid_mm(&turned(&[(X, 30)])).rotation,
            &[[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]],
            1e-15,
        );
        assert_close(
            &rigid_mm(&turned(&[(Y, 30)])).rotation,
            &[[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]],
            1e-15,
        );
    }

    /// The square facing comes first and the turns after it, in order.
    ///
    /// A quarter about Z and then 30 about X is Rx(30) times Rz(90). The
    /// rows of Rz(90) are (0, -1, 0), (1, 0, 0), (0, 0, 1), and Rx(30) keeps
    /// the first, and makes c times the second minus s times the third, and
    /// s times the second plus c times the third: (0, -1, 0), (c, 0, -s),
    /// (s, 0, c).
    ///
    /// 30 about X and then 45 about Z is Rz(45) times Rx(30). The rows of
    /// Rx(30) are (1, 0, 0), (0, c, -s), (0, s, c), and Rz(45) makes k times
    /// the first minus k times the second, k times the first plus k times
    /// the second, and keeps the third: (k, -kc, ks), (k, kc, -ks),
    /// (0, s, c). With k = 0.7071067811865476, kc is the square root of 6
    /// over 4, 0.6123724356957945, and ks is the square root of 2 over 4,
    /// 0.3535533905932738.
    #[test]
    fn the_turns_are_applied_in_the_order_they_are_listed() {
        let (c, s, k) = (COS_30, SIN_30, COS_45);
        assert_close(
            &rigid_mm(&turned(&[(Z, 90), (X, 30)])).rotation,
            &[[0.0, -1.0, 0.0], [c, 0.0, -s], [s, 0.0, c]],
            1e-15,
        );
        let (kc, ks) = (0.612_372_435_695_794_5, 0.353_553_390_593_273_8);
        assert_close(
            &rigid_mm(&turned(&[(X, 30), (Z, 45)])).rotation,
            &[[k, -kc, ks], [k, kc, -ks], [0.0, s, c]],
            1e-15,
        );
    }

    /// A whole number of quarter turns goes through `kerf-core` and is
    /// exact, for a part that stands square and for one at a free angle,
    /// about every axis and any pivot, however many quarters.
    #[test]
    fn a_quarter_turn_about_a_point_is_exactly_kerf_cores() {
        let pivot = Point3::from_nm(3, -7, 11);
        let square = Placement::at(Point3::from_nm(123_456_789, -987_654_321, 55));
        let free = Placement {
            origin: Point3::from_nm(-5, 400_000_001, 17),
            orientation: Orientation::default()
                .turned(X, degrees(30))
                .turned(Z, degrees(-45)),
        };
        for placement in [square, free] {
            for about in Axis::ALL {
                for quarters in -5..=5 {
                    let angle = degrees(90).times(quarters);
                    assert_eq!(
                        turned_about(&placement, about, angle, pivot),
                        placement.quarter_turned(about, quarters, pivot),
                        "{quarters} quarters about {about:?}"
                    );
                }
                // No turn at all leaves the placement as it is.
                assert_eq!(
                    turned_about(&placement, about, Angle::ZERO, pivot),
                    Some(placement.clone())
                );
            }
        }
    }

    /// A quarter turn is exact however far out it is, where a float is not.
    /// The origin (2^62 + 1, 5, 9) is (2^62, 3, 6) from the pivot (1, 2, 3).
    /// A quarter about Z sends (x, y, z) to (-y, x, z): (-3, 2^62, 6), and
    /// back on the pivot that is (-2, 2^62 + 2, 9).
    ///
    /// Worked in floats this goes wrong twice. The cosine of a quarter turn
    /// comes out as 6e-17 and not nothing, which over 2^62 nm is 282 nm.
    /// And no float holds 2^62 + 2: the one after 2^62 is 2^62 + 1024.
    #[test]
    fn a_quarter_turn_far_out_is_exact_where_a_float_is_not() {
        let far = 1_i64 << 62;
        let placement = Placement::at(Point3::from_nm(far + 1, 5, 9));
        let turned = turned_about(&placement, Z, degrees(90), Point3::from_nm(1, 2, 3)).unwrap();
        assert_eq!(turned.origin, Point3::from_nm(-2, far + 2, 9));
        assert_eq!(
            turned.orientation.as_square(),
            Some(Square::IDENTITY.turned(Z, 1))
        );
    }

    /// 100 mm is 100,000,000 nm. Turned 30 degrees about Z, the point
    /// (100 mm, 0, 0) goes to (100 cos 30, 100 sin 30, 0) mm =
    /// (86.60254037..., 50, 0) mm, which is 86,602,540.37... nm and rounds
    /// to 86,602,540 nm, and 50,000,000 nm.
    ///
    /// About X the same turn carries +Y towards +Z: (0, 100 mm, 0) goes to
    /// (0, 86.602540, 50) mm. About Y it carries +Z towards +X:
    /// (0, 0, 100 mm) goes to (50, 0, 86.602540) mm. The other way round
    /// about Z, (100 mm, 0, 0) goes to (86.602540, -50, 0) mm.
    #[test]
    fn a_free_turn_about_the_origin_lands_where_trigonometry_puts_it() {
        let hundred = 100_000_000;
        let turn = |origin: Point3, about, angle| {
            turned_about(
                &Placement::at(origin),
                about,
                degrees(angle),
                Point3::default(),
            )
            .unwrap()
        };
        let about_z = turn(Point3::from_nm(hundred, 0, 0), Z, 30);
        assert_eq!(about_z.origin, Point3::from_nm(86_602_540, 50_000_000, 0));
        assert_eq!(
            about_z.orientation,
            Orientation::default().turned(Z, degrees(30))
        );
        assert_eq!(
            turn(Point3::from_nm(0, hundred, 0), X, 30).origin,
            Point3::from_nm(0, 86_602_540, 50_000_000)
        );
        assert_eq!(
            turn(Point3::from_nm(0, 0, hundred), Y, 30).origin,
            Point3::from_nm(50_000_000, 0, 86_602_540)
        );
        assert_eq!(
            turn(Point3::from_nm(hundred, 0, 0), Z, -30).origin,
            Point3::from_nm(86_602_540, -50_000_000, 0)
        );
    }

    /// The pivot is taken off and put back, and the distance along the axis
    /// is left alone. The origin (110, 20, 7) mm is (100, 0, 2) mm from the
    /// pivot (10, 20, 5) mm. Turned 45 degrees about Z that step is
    /// (100 cos 45, 100 sin 45, 2) = (70.710678118..., 70.710678118..., 2)
    /// mm, which rounds to 70,710,678 nm twice. Put back on the pivot:
    /// (10 + 70.710678, 20 + 70.710678, 5 + 2) = (80.710678, 90.710678, 7)
    /// mm.
    ///
    /// The part was already turned 20 degrees about X, and keeps that turn
    /// under the new one.
    #[test]
    fn a_free_turn_goes_round_the_pivot() {
        let placement = Placement {
            origin: Point3::from_nm(110_000_000, 20_000_000, 7_000_000),
            orientation: Orientation::default().turned(X, degrees(20)),
        };
        let pivot = Point3::from_nm(10_000_000, 20_000_000, 5_000_000);
        let turned = turned_about(&placement, Z, degrees(45), pivot).unwrap();
        assert_eq!(
            turned.origin,
            Point3::from_nm(80_710_678, 90_710_678, 7_000_000)
        );
        assert_eq!(
            turned.orientation,
            Orientation::default()
                .turned(X, degrees(20))
                .turned(Z, degrees(45))
        );
    }

    /// The origin is rounded to the nearest nanometre, not cut off. 10 nm
    /// along X turned 30 degrees about Z is (8.66..., 5) nm: 9 and 5. Cut
    /// off, the first would be 8. The other way from the pivot it is
    /// (-8.66..., -5): -9 and -5.
    #[test]
    fn a_free_turn_rounds_to_the_nearest_nanometre() {
        let turn = |x| {
            turned_about(
                &Placement::at(Point3::from_nm(x, 0, 0)),
                Z,
                degrees(30),
                Point3::default(),
            )
            .unwrap()
            .origin
        };
        assert_eq!(turn(10), Point3::from_nm(9, 5, 0));
        assert_eq!(turn(-10), Point3::from_nm(-9, -5, 0));
    }

    /// 0.5 goes to 1 and -0.5 to -1; 0.49 to 0; 2^63 and anything that is
    /// not a number fit nowhere, and the lowest value of the 64 bits, -2^63,
    /// does fit.
    #[test]
    fn a_float_count_of_nanometres_goes_to_the_nearest_whole_one() {
        let nm = |value: f64| nearest_nm(value).map(Length::nm);
        assert_eq!(nm(0.5), Some(1));
        assert_eq!(nm(-0.5), Some(-1));
        assert_eq!(nm(0.49), Some(0));
        assert_eq!(nm(-2.5), Some(-3));
        assert_eq!(nm(86_602_540.378), Some(86_602_540));
        assert_eq!(nm(9_223_372_036_854_775_808.0), None);
        assert_eq!(nm(-9_223_372_036_854_775_808.0), Some(i64::MIN));
        assert_eq!(nm(f64::NAN), None);
        assert_eq!(nm(f64::INFINITY), None);
        assert_eq!(nm(f64::NEG_INFINITY), None);
    }

    /// Turning by an angle and back by the same angle about the same point
    /// brings the orientation back exactly, and the origin to within one
    /// nanometre along each axis. Each turn rounds by at most half a
    /// nanometre along each of the two axes that turn. The second turn
    /// carries the first rounding, which is at most 0.5 x the square root of
    /// 2 = 0.71 nm long, and adds its own half: under 1.21 nm, and both
    /// origins are whole nanometres, so they differ by at most 1. Along the
    /// axis turned about nothing is rounded.
    #[test]
    fn turning_back_returns_to_within_a_nanometre() {
        let placement = Placement::at(Point3::from_nm(123_456_789, -987_654_321, 55));
        let pivot = Point3::from_nm(1_000, 2_000, 3_000);
        let angle = Angle::from_microdegrees(37_123_456);
        for about in Axis::ALL {
            let there = turned_about(&placement, about, angle, pivot).unwrap();
            assert_ne!(there.origin, placement.origin);
            let back = turned_about(&there, about, angle.reversed(), pivot).unwrap();
            assert_eq!(back.orientation, placement.orientation);
            for axis in Axis::ALL {
                let off = back.origin.along(axis).nm() - placement.origin.along(axis).nm();
                let allowed = i64::from(axis != about);
                assert!(off.abs() <= allowed, "{off} nm along {axis:?}");
            }
        }
    }

    /// The eight corners of a part's own box as `kerf-geom` builds it, and
    /// for each the corner at the same width and thickness and the other
    /// end of the length: the one the copy's corner is the image of, for
    /// the copy's own Z is turned over (ADR 0017).
    fn corners_and_partners(size: kerf_core::PartSize) -> Vec<(Point3, Point3)> {
        let blank = crate::part_blank(size).unwrap();
        let (min, max) = (blank.min(), blank.max());
        let mut found = Vec::new();
        for x in [min.x, max.x] {
            for y in [min.y, max.y] {
                for z in [min.z, max.z] {
                    let partner = Length::from_nm(size.length.nm() - z.nm());
                    found.push((Point3::new(x, y, z), Point3::new(x, y, partner)));
                }
            }
        }
        found
    }

    /// `point` in the mirror square to `across` at `at`, exactly.
    fn mirror_point(point: Point3, across: Axis, at: Length) -> Point3 {
        point.with(
            across,
            Length::from_nm(2 * at.nm() - point.along(across).nm()),
        )
    }

    /// The case the first rule got wrong, by hand. A part 3 nm wide, 5 nm
    /// thick and 7 nm long, square to the world at the origin: its box runs
    /// from -1 to 2 across X (the odd half nanometre goes to the high
    /// side), -2 to 3 across Y, and 0 to 7 up Z. Its image in the mirror
    /// square to X at 10 nm runs from 2 * 10 - 2 = 18 to 2 * 10 + 1 = 21
    /// across X.
    ///
    /// The copy stands on the image of the top end, (0, 0, 7): (20, 0, 7),
    /// on a half turn about Y, so its own x goes to 20 - x and its own z to
    /// 7 - z. Its box runs from 20 - 2 = 18 to 20 + 1 = 21 across X, from
    /// -2 to 3 across Y, and from 7 - 7 = 0 to 7 up Z: the image, to the
    /// nanometre. Turning X over instead, as first written, put it from 19
    /// to 22.
    #[test]
    fn a_mirrored_copy_of_an_odd_part_is_its_image_to_the_nanometre() {
        let size = kerf_core::PartSize {
            width: Length::from_nm(3),
            thickness: Length::from_nm(5),
            length: Length::from_nm(7),
        };
        let copy =
            mirrored_placement(&Placement::default(), size.length, X, Length::from_nm(10)).unwrap();
        assert_eq!(copy.origin, Point3::from_nm(20, 0, 7));
        assert_eq!(
            copy.orientation.as_square(),
            Some(Square::IDENTITY.turned(Y, 2))
        );
        let stance = crate::Stance::of(&copy).unwrap();
        let blank = crate::part_blank(size).unwrap();
        assert_eq!(
            (blank.min(), blank.max()),
            (Point3::from_nm(-1, -2, 0), Point3::from_nm(2, 3, 7))
        );
        let placed = stance
            .extent(crate::Extent {
                min: blank.min(),
                max: blank.max(),
            })
            .unwrap();
        assert_eq!(
            (placed.min, placed.max),
            (Point3::from_nm(18, -2, 0), Point3::from_nm(21, 3, 7))
        );
    }

    /// For a part that stands square, exactly, in nanometres: each corner of
    /// the mirrored copy's own box is the mirror image of the original's
    /// corner at the other end of the length. Widths, thicknesses, lengths
    /// and origins are odd numbers of nanometres (63, 41 and 1601 64ths of
    /// an inch; 1/64 in is 396,875 nm), for every one of the 24 facings, in
    /// all three mirrors, at three places each, one of them odd.
    #[test]
    fn a_mirrored_copy_standing_square_is_its_image_exactly() {
        let size = kerf_core::PartSize {
            width: Length::from_nm(63 * 396_875),
            thickness: Length::from_nm(41 * 396_875),
            length: Length::from_nm(1601 * 396_875),
        };
        assert_eq!(size.width.nm() % 2, 1);
        assert_eq!(size.thickness.nm() % 2, 1);
        assert_eq!(size.length.nm() % 2, 1);
        let origin = Point3::from_nm(123_456_789, -45_600_001, 789_000_003);
        let mut cases = 0;
        for square in Square::all() {
            let placement = Placement {
                origin,
                orientation: Orientation::from_square(square),
            };
            let original = crate::Stance::of(&placement).unwrap();
            for across in Axis::ALL {
                for at in [0, 250_000_000, -333_333_333].map(Length::from_nm) {
                    let copy = mirrored_placement(&placement, size.length, across, at).unwrap();
                    let image = crate::Stance::of(&copy).unwrap();
                    for (corner, partner) in corners_and_partners(size) {
                        assert_eq!(
                            image.point(corner).unwrap(),
                            mirror_point(original.point(partner).unwrap(), across, at),
                            "{corner:?} of {square:?} across {across:?} at {at:?}"
                        );
                    }
                    // And back: the mirror of the copy is the original.
                    assert_eq!(
                        mirrored_placement(&copy, size.length, across, at),
                        Some(placement.clone())
                    );
                    cases += 1;
                }
            }
        }
        // 24 facings, 3 mirrors, 3 places for each.
        assert_eq!(cases, 24 * 3 * 3);
    }

    /// At a free angle the top end is worked out in floats and rounded to
    /// the nanometre, so the copy can stand up to a nanometre from the true
    /// image along each axis: each corner is checked to within 1e-6 mm, one
    /// nanometre, and 1e-9 mm more for the floats of the check itself,
    /// which over a few hundred millimetres are good to about 1e-13 mm. A
    /// part square to the world with a free turn about each axis, and with
    /// two, on every facing.
    #[test]
    fn a_mirrored_copy_at_a_free_angle_is_its_image_to_within_a_nanometre() {
        let size = kerf_core::PartSize {
            width: Length::from_nm(63 * 396_875),
            thickness: Length::from_nm(41 * 396_875),
            length: Length::from_nm(1601 * 396_875),
        };
        let mm_of = |point: Point3| point_mm(point);
        let turn_lists: [&[(Axis, i32)]; 4] =
            [&[(Z, 30)], &[(X, -17)], &[(Y, 40)], &[(X, -17), (Y, 40)]];
        let origin = Point3::from_nm(123_456_789, -45_600_001, 789_000_003);
        let mut cases = 0;
        for square in Square::all() {
            for turns in turn_lists {
                let mut orientation = Orientation::from_square(square);
                for (axis, angle) in turns {
                    orientation = orientation.turned(*axis, degrees(*angle));
                }
                let placement = Placement {
                    origin,
                    orientation,
                };
                assert_eq!(placement.top_end(size.length), None);
                let original = rigid_mm(&placement);
                for across in Axis::ALL {
                    for at_nm in [0, 250_000_000, -333_333_333] {
                        let at = Length::from_nm(at_nm);
                        let copy = rigid_mm(
                            &mirrored_placement(&placement, size.length, across, at).unwrap(),
                        );
                        for (corner, partner) in corners_and_partners(size) {
                            let found = copy.apply(mm_of(corner));
                            let mut expected = original.apply(mm_of(partner));
                            let at_mm = nm_f64(at) / 1e6;
                            expected[index(across)] = 2.0 * at_mm - expected[index(across)];
                            for (found, expected) in found.into_iter().zip(expected) {
                                assert!(
                                    (found - expected).abs() <= 1e-6 + 1e-9,
                                    "{corner:?} of {placement:?} across {across:?}"
                                );
                            }
                        }
                        cases += 1;
                    }
                }
            }
        }
        assert_eq!(cases, 24 * 4 * 3 * 3);
    }

    /// A step from the pivot that does not fit in 64 bits is refused, for a
    /// quarter turn and for a free one. So is a result that does not fit:
    /// the point (max, max, 0) turned 45 degrees back about Z would be at
    /// 1.41 times max along X.
    #[test]
    fn a_turn_that_does_not_fit_is_refused() {
        let far = Placement::at(Point3::from_nm(i64::MAX, 0, 0));
        let pivot = Point3::from_nm(-1, 0, 0);
        assert_eq!(turned_about(&far, Z, degrees(90), pivot), None);
        assert_eq!(turned_about(&far, Z, degrees(30), pivot), None);
        let corner = Placement::at(Point3::from_nm(i64::MAX, i64::MAX, 0));
        assert_eq!(
            turned_about(&corner, Z, degrees(-45), Point3::default()),
            None
        );
    }
}
