// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Rounds: a dowel, a peg, a round tenon and their holes, and the slice of
//! a round that a biscuit and its slot are
//! (`docs/adr/0022-round-and-slanted-cuts.md`).
//!
//! A round is a [`Prism`] whose outline has 32 corners on the circle, each
//! moved to the nearest whole nanometre. A kind of joint never builds the
//! outline itself: it asks for it here, so that a peg worked out in one
//! part's frame and its hole in the other's are one outline.
//!
//! # The rule for moving the corners
//!
//! The corners stand every 11.25 degrees from the first axis of the
//! outline, so that one lies on each axis and the round is its diameter
//! across. Only the first eighth is worked out: the five corners from 0 to
//! 45 degrees, each coordinate the radius times a fixed cosine or sine,
//! rounded to the nearest whole nanometre (a half going away from zero).
//! The corner at 45 degrees has its two coordinates equal. The next eighth
//! is the first mirrored in the line at 45 degrees (its two coordinates
//! swapped), and the other three quarters are those two eighths turned by
//! quarter turns, which in whole nanometres is exact. So the outline is
//! the same outline turned a quarter turn about its centre, or mirrored in
//! either axis through it, or in either diagonal: the eight ways a square
//! part can be turned or mirrored about the round's axis.
//!
//! The cosines and sines are written out below as numbers, not worked out
//! by the platform's `cos`, so that the rounding is the same on every
//! system: a product of two floats is rounded the same everywhere, and a
//! library's `cos` need not be. A corner is so the nearest whole
//! nanometre to the true one unless the true one lies within about 1e-8 nm
//! of a half, where the float's own rounding may decide.
//!
//! # Its area
//!
//! Taken about the centre, each side of the outline adds a whole number to
//! twice the area, and the 32 sides fall into four sets of eight that the
//! eight symmetries carry into each other, each adding the same. So twice
//! the area is eight times a whole number, and the area is a whole number
//! of square nanometres. A slice is symmetric in the line square to its
//! cut through the centre, its sides pair off the same way, and the cut's
//! own side adds an even number: its area is whole too.

use kerf_core::{Axis, Length};

use crate::place::{nearest_nm, nm_f64};
use crate::{Prism, Solid, SolidError};

/// How many corners a round has.
pub const ROUND_CORNERS: usize = 32;

/// cos(k pi / 16) for k from 0 to 4, to the 17 figures a float holds.
const COSINES: [f64; 5] = [
    1.0,
    0.980_785_280_403_230_4,
    0.923_879_532_511_286_7,
    0.831_469_612_302_545_2,
    0.707_106_781_186_547_5,
];

/// sin(k pi / 16) for k from 0 to 4: the cosines the other way round.
const SINES: [f64; 5] = [
    0.0,
    0.195_090_322_016_128_26,
    0.382_683_432_365_089_8,
    0.555_570_233_019_602_2,
    0.707_106_781_186_547_5,
];

/// `radius` times `factor`, to the nearest whole nanometre.
fn scaled(radius: Length, factor: f64) -> i64 {
    // A radius is within a solid's reach, 2^40 nm, and a factor at most
    // one: the product is a float of a whole number of nanometres or near
    // one, far inside 64 bits. The fallback is never taken.
    nearest_nm(nm_f64(radius) * factor).map_or(0, Length::nm)
}

/// The 32 corners of a round of `radius` about the origin,
/// counter-clockwise from the corner on the first axis, in whole
/// nanometres.
fn offsets(radius: Length) -> [[i64; 2]; ROUND_CORNERS] {
    let mut found = [[0_i64; 2]; ROUND_CORNERS];
    // The first eighth, from 0 to 45 degrees.
    for (corner, (cosine, sine)) in found.iter_mut().zip(COSINES.iter().zip(SINES)) {
        *corner = [scaled(radius, *cosine), scaled(radius, sine)];
    }
    // The second eighth: the first mirrored in the line at 45 degrees.
    for k in 5..=8 {
        let [x, y] = found[8 - k];
        found[k] = [y, x];
    }
    // The other three quarters, each the one before turned a quarter turn.
    for k in 9..ROUND_CORNERS {
        let [x, y] = found[k - 8];
        found[k] = [-y, x];
    }
    found
}

/// The corners of a round of `radius` about `centre`, counter-clockwise
/// from the one on the outline's first axis, each on the nanometre grid by
/// the rule in this module's notes. The two coordinates are those of
/// [`Prism::new`]'s outline.
#[must_use]
pub fn round_outline(centre: [Length; 2], radius: Length) -> Vec<[Length; 2]> {
    offsets(radius)
        .iter()
        .map(|[x, y]| {
            [
                Length::from_nm(centre[0].nm() + x),
                Length::from_nm(centre[1].nm() + y),
            ]
        })
        .collect()
}

/// A round: the outline of [`round_outline`] about `centre`, pushed along
/// `axis` from `from` to `to`.
///
/// # Errors
///
/// Returns an error if the radius is so small that the corners on the grid
/// no longer make a convex outline (a few nanometres), if `to` is not past
/// `from`, or if a corner is out of reach.
pub fn round(
    axis: Axis,
    centre: [Length; 2],
    radius: Length,
    from: Length,
    to: Length,
) -> Result<Solid, SolidError> {
    Ok(Prism::new(axis, round_outline(centre, radius), from, to)?.into())
}

/// Twice the area of an outline about the origin, by the shoelace sum.
fn twice_area(corners: &[[i64; 2]]) -> i128 {
    let count = corners.len();
    (0..count)
        .map(|index| {
            let ([x0, y0], [x1, y1]) = (corners[index], corners[(index + 1) % count]);
            i128::from(x0) * i128::from(y1) - i128::from(x1) * i128::from(y0)
        })
        .sum()
}

/// The exact area of a round of `radius`, in square nanometres: the area
/// of the outline [`round_outline`] gives, which is a whole number (this
/// module's notes say why).
#[must_use]
pub fn round_area(radius: Length) -> i128 {
    twice_area(&offsets(radius)) / 2
}

/// Where a round is cut to make a slice of it: by a line square to one of
/// the outline's two axes, so far from the centre, keeping the part beyond
/// the line.
///
/// A biscuit's slot in one board is the part of the cutter's round that
/// reaches into that board past its face: the round's centre stands
/// outside the board, and `beyond` is the distance from the centre to the
/// face, towards the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Slice {
    /// Which of the outline's two axes the line is square to: 0 for the
    /// first, 1 for the second (as in [`Prism::new`]).
    pub across: usize,
    /// Whether the part kept lies towards the positive end of that axis.
    pub positive: bool,
    /// How far the line stands from the centre towards the part kept. Less
    /// than nothing keeps more than half the round.
    pub beyond: Length,
}

/// The corners of a slice of a round of `radius` about the origin.
fn slice_offsets(radius: Length, slice: Slice) -> Vec<[i64; 2]> {
    let full = offsets(radius);
    let (along, other) = if slice.across == 0 { (0, 1) } else { (1, 0) };
    let sign: i64 = if slice.positive { 1 } else { -1 };
    let line = slice.beyond.nm();
    // How far a corner stands past the line, towards the part kept.
    let past = |corner: [i64; 2]| i128::from(sign * corner[along]) - i128::from(line);
    let mut found = Vec::new();
    for index in 0..ROUND_CORNERS {
        let (here, next) = (full[index], full[(index + 1) % ROUND_CORNERS]);
        let (from, to) = (past(here), past(next));
        if from >= 0 {
            found.push(here);
        }
        if (from > 0 && to < 0) || (from < 0 && to > 0) {
            // The side crosses the line: where, along the other axis, as
            // the nearest whole nanometre to the exact point, a half going
            // away from zero, so that the two crossings of a slice are
            // mirror images.
            let (o0, o1) = (i128::from(here[other]), i128::from(next[other]));
            let numerator = o0 * (from - to) + (o1 - o0) * from;
            let crossing = nearest(numerator, from - to);
            let mut corner = [0_i64; 2];
            corner[along] = sign * line;
            // The crossing lies between two corners of the round, so it is
            // within the radius and fits in 64 bits.
            corner[other] = i64::try_from(crossing).unwrap_or(0);
            found.push(corner);
        }
    }
    found
}

/// The corners of a lens about the origin: the slice of a round of
/// `radius` that reaches `half` past a line square to the outline's axis
/// `across`, and its mirror image in that line, back to back. Each corner
/// once, in the order they lie around the origin.
fn lens_offsets(radius: Length, across: usize, half: Length) -> Vec<[i64; 2]> {
    let line = radius.nm() - half.nm();
    let slice = Slice {
        across,
        positive: true,
        beyond: Length::from_nm(line),
    };
    let mut found: Vec<[i64; 2]> = Vec::new();
    for corner in slice_offsets(radius, slice) {
        let mut near = corner;
        near[across] -= line;
        let mut far = near;
        far[across] = -near[across];
        for one in [near, far] {
            if !found.contains(&one) {
                found.push(one);
            }
        }
    }
    // Around the origin, which lies inside: those above the first axis (or
    // on it, ahead) first, then by the turn from one to the next.
    let below = |[x, y]: [i64; 2]| y < 0 || (y == 0 && x < 0);
    found.sort_by(|one, other| {
        below(*one).cmp(&below(*other)).then_with(|| {
            let turn = i128::from(one[0]) * i128::from(other[1])
                - i128::from(one[1]) * i128::from(other[0]);
            0.cmp(&turn)
        })
    });
    found
}

/// The corners of a lens about `centre`, the shape of a biscuit: two
/// slices of a round of `radius` back to back on the line through
/// `centre` square to the outline's axis `across`, each reaching `half`
/// from that line, counter-clockwise. The slice on the positive side is
/// [`slice_outline`]'s, by its rule, with the line at `radius - half` from
/// the round's centre; the other is its mirror image in the line, so the
/// two meet at the same two tips and the lens is the same lens mirrored in
/// either axis through its centre.
#[must_use]
pub fn lens_outline(
    centre: [Length; 2],
    radius: Length,
    across: usize,
    half: Length,
) -> Vec<[Length; 2]> {
    lens_offsets(radius, across, half)
        .iter()
        .map(|[x, y]| {
            [
                Length::from_nm(centre[0].nm() + x),
                Length::from_nm(centre[1].nm() + y),
            ]
        })
        .collect()
}

/// A lens: the outline of [`lens_outline`] pushed along `axis` from `from`
/// to `to`.
///
/// # Errors
///
/// As for [`round_slice`]: `half` must be more than nothing and less than
/// the radius, by enough that the slice is convex on the grid.
pub fn lens(
    axis: Axis,
    centre: [Length; 2],
    radius: Length,
    across: usize,
    half: Length,
    from: Length,
    to: Length,
) -> Result<Solid, SolidError> {
    Ok(Prism::new(axis, lens_outline(centre, radius, across, half), from, to)?.into())
}

/// The exact area of a lens, in square nanometres: twice the area of the
/// slice it is made of, since its two halves are mirror images that share
/// the cut side.
#[must_use]
pub fn lens_area(radius: Length, half: Length) -> i128 {
    let slice = Slice {
        across: 0,
        positive: true,
        beyond: Length::from_nm(radius.nm() - half.nm()),
    };
    2 * slice_area(radius, slice)
}

/// `numerator / denominator` to the nearest whole number, a half going away
/// from zero. `denominator` is not zero.
fn nearest(numerator: i128, denominator: i128) -> i128 {
    let (numerator, denominator) = if denominator < 0 {
        (-numerator, -denominator)
    } else {
        (numerator, denominator)
    };
    let magnitude = (2 * numerator.abs() + denominator) / (2 * denominator);
    if numerator < 0 { -magnitude } else { magnitude }
}

/// The corners of a slice of a round of `radius` about `centre`,
/// counter-clockwise: the corners of [`round_outline`] that lie on the
/// line or beyond it, and where the outline crosses the line, each moved
/// along the line to the nearest whole nanometre.
#[must_use]
pub fn slice_outline(centre: [Length; 2], radius: Length, slice: Slice) -> Vec<[Length; 2]> {
    slice_offsets(radius, slice)
        .iter()
        .map(|[x, y]| {
            [
                Length::from_nm(centre[0].nm() + x),
                Length::from_nm(centre[1].nm() + y),
            ]
        })
        .collect()
}

/// A slice of a round: the outline of [`slice_outline`] about `centre`,
/// pushed along `axis` from `from` to `to`.
///
/// # Errors
///
/// Returns an error if the line leaves fewer than three corners beyond it
/// or a slice too thin to be convex on the grid (the line at or past the
/// round's edge), if `to` is not past `from`, or if a corner is out of
/// reach.
pub fn round_slice(
    axis: Axis,
    centre: [Length; 2],
    radius: Length,
    slice: Slice,
    from: Length,
    to: Length,
) -> Result<Solid, SolidError> {
    Ok(Prism::new(axis, slice_outline(centre, radius, slice), from, to)?.into())
}

/// The exact area of a slice of a round, in square nanometres: the area
/// of the outline [`slice_outline`] gives, a whole number.
#[must_use]
pub fn slice_area(radius: Length, slice: Slice) -> i128 {
    twice_area(&slice_offsets(radius, slice)) / 2
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The written cosines and sines are the platform's own to within a
    /// float's last place, and each sine is the cosine of the angle's
    /// complement.
    #[test]
    fn the_written_cosines_are_the_cosines() {
        for k in 0..=4 {
            #[expect(clippy::cast_precision_loss, reason = "k is at most 4")]
            let angle = k as f64 * std::f64::consts::PI / 16.0;
            assert!(
                (COSINES[k] - angle.cos()).abs() <= 2.0 * f64::EPSILON,
                "{k}"
            );
            assert!((SINES[k] - angle.sin()).abs() <= 2.0 * f64::EPSILON, "{k}");
        }
    }

    /// Half away from zero, either sign of either number.
    #[test]
    fn nearest_rounds_a_half_away_from_zero() {
        assert_eq!(nearest(5, 2), 3);
        assert_eq!(nearest(-5, 2), -3);
        assert_eq!(nearest(5, -2), -3);
        assert_eq!(nearest(7, 3), 2);
        assert_eq!(nearest(-7, 3), -2);
        assert_eq!(nearest(8, 3), 3);
    }
}
