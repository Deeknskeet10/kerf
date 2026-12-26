// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Axes, points and the rule that keeps faces on the nanometre grid.
//!
//! The frames are decided in `docs/adr/0001-frames-and-the-grid.md`:
//!
//! - The world is right-handed with Z up.
//! - A part's own origin is at the centre of its bottom end. +Z runs along
//!   the grain from the bottom end to the top end, +X across the width and
//!   +Y across the thickness.
//! - Faces are named as in Kumiki: right is +X, left is -X, front is +Y,
//!   back is -Y, top is the end at +Z and bottom is the end at Z = 0.

use crate::Length;

/// One of the three axes of a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Axis {
    /// Across the width of a part.
    X,
    /// Across the thickness of a part.
    Y,
    /// Along the grain of a part.
    Z,
}

impl Axis {
    /// The three axes, in order.
    pub const ALL: [Self; 3] = [Self::X, Self::Y, Self::Z];

    /// The axis after this one, going round X, Y, Z and back to X. In a
    /// right-handed frame a quarter turn about an axis carries the next axis
    /// onto the one after it.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::X => Self::Y,
            Self::Y => Self::Z,
            Self::Z => Self::X,
        }
    }
}

/// A point in some frame, on the nanometre grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Point3 {
    /// The distance along X.
    pub x: Length,
    /// The distance along Y.
    pub y: Length,
    /// The distance along Z.
    pub z: Length,
}

impl Point3 {
    /// The point at the given distances along X, Y and Z.
    #[must_use]
    pub const fn new(x: Length, y: Length, z: Length) -> Self {
        Self { x, y, z }
    }

    /// The point at the given whole nanometres along X, Y and Z.
    #[must_use]
    pub const fn from_nm(x: i64, y: i64, z: i64) -> Self {
        Self::new(Length::from_nm(x), Length::from_nm(y), Length::from_nm(z))
    }

    /// The distance along `axis`.
    #[must_use]
    pub const fn along(self, axis: Axis) -> Length {
        match axis {
            Axis::X => self.x,
            Axis::Y => self.y,
            Axis::Z => self.z,
        }
    }

    /// The same point with the distance along `axis` replaced.
    #[must_use]
    pub const fn with(mut self, axis: Axis, distance: Length) -> Self {
        match axis {
            Axis::X => self.x = distance,
            Axis::Y => self.y = distance,
            Axis::Z => self.z = distance,
        }
        self
    }

    /// This point moved by `by`, or `None` if a distance does not fit.
    #[must_use]
    pub fn checked_add(self, by: Self) -> Option<Self> {
        Some(Self::new(
            self.x.checked_add(by.x)?,
            self.y.checked_add(by.y)?,
            self.z.checked_add(by.z)?,
        ))
    }

    /// The step from `from` to this point, or `None` if a distance does not
    /// fit.
    #[must_use]
    pub fn checked_sub(self, from: Self) -> Option<Self> {
        Some(Self::new(
            self.x.checked_sub(from.x)?,
            self.y.checked_sub(from.y)?,
            self.z.checked_sub(from.z)?,
        ))
    }
}

/// The two faces of a size that is centred on an axis: `(low, high)`.
///
/// The low face is at `-(size div 2)` and the high face at `low + size`, so
/// both are whole nanometres and exactly `size` apart. A size that is an odd
/// number of nanometres ends up off centre by half a nanometre. That case is
/// common, since 1/64 in is 396,875 nm.
///
/// A zero or negative `size` gives faces that are not in order. The caller
/// that builds a solid from them reports the error.
#[must_use]
pub const fn centred_span(size: Length) -> (Length, Length) {
    let low = -size.nm().div_euclid(2);
    // `low + size` cannot overflow for a positive size: it is at most `size`.
    // For a negative size it is closer to zero than `size`.
    (Length::from_nm(low), Length::from_nm(low + size.nm()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(nm: i64) -> (i64, i64) {
        let (low, high) = centred_span(Length::from_nm(nm));
        (low.nm(), high.nm())
    }

    /// 1 1/2 in is 38,100,000 nm, an even number: half is 19,050,000.
    #[test]
    fn an_even_size_is_centred_exactly() {
        assert_eq!(span(38_100_000), (-19_050_000, 19_050_000));
    }

    /// 1/64 in is 396,875 nm, an odd number. 396,875 div 2 = 198,437, so the
    /// faces are at -198,437 and -198,437 + 396,875 = 198,438: still exactly
    /// 396,875 apart, and half a nanometre off centre.
    #[test]
    fn an_odd_size_keeps_both_faces_on_the_grid() {
        assert_eq!(span(396_875), (-198_437, 198_438));
        assert_eq!(span(1), (0, 1));
        assert_eq!(span(3), (-1, 2));
    }

    #[test]
    fn the_faces_are_always_the_size_apart() {
        for nm in [1, 2, 3, 396_875, 38_100_000, 88_900_000, i64::MAX] {
            let (low, high) = span(nm);
            assert_eq!(high - low, nm);
        }
    }

    /// A caller sees faces out of order and reports the bad size.
    #[test]
    fn a_size_that_is_not_positive_gives_faces_out_of_order() {
        assert_eq!(span(0), (0, 0));
        let (low, high) = span(-3);
        assert!(high < low, "{low} {high}");
    }

    #[test]
    fn a_point_reads_back_along_each_axis() {
        let point = Point3::from_nm(1, 2, 3);
        assert_eq!(point.along(Axis::X).nm(), 1);
        assert_eq!(point.along(Axis::Y).nm(), 2);
        assert_eq!(point.along(Axis::Z).nm(), 3);
    }
}
