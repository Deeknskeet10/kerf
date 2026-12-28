// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tape measure: click a point, click another, and read how far apart
//! they are, straight and along each axis.
//!
//! It is a state machine of its own beside the drag's ([`crate::tool::Tool`]):
//! a measurement spans several clicks, and between them the view can still
//! be turned and slid with a drag. Every state has the same way out:
//! [`Measuring::cancel`] leaves the tool, and the app calls it on Escape.
//!
//! It changes nothing in the project, is no step to undo and is not saved.
//! Its points are in nanometres, so the reading is exact: two corners of
//! parts that stand square are a whole number of nanometres apart along
//! each axis, and the straight distance is the integer square root, to the
//! nearest nanometre.

use kerf_core::units::show;
use kerf_core::{Axis, Length, Point3, Units};

/// Where the tape measure is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Measuring {
    /// The tool is not in use: a click selects.
    #[default]
    Off,
    /// The tool is in use, and waits for the first point.
    First,
    /// The first point is taken, and the tape runs from it to the pointer.
    From(Point3),
    /// Both points are taken. The reading stays until the next click
    /// starts another.
    Between(Point3, Point3),
}

impl Measuring {
    /// Whether the tool is in use.
    #[must_use]
    pub const fn is_on(self) -> bool {
        !matches!(self, Self::Off)
    }

    /// Takes the tool up, waiting for the first point. A tool already in use
    /// stays as it is.
    #[must_use]
    pub const fn start(self) -> Self {
        match self {
            Self::Off => Self::First,
            other => other,
        }
    }

    /// Leaves the tool from any state.
    #[must_use]
    pub const fn cancel(self) -> Self {
        Self::Off
    }

    /// A click on `point`: the first point, the second, or the first of a
    /// new measurement. A click while the tool is off does nothing to it.
    #[must_use]
    pub const fn click(self, point: Point3) -> Self {
        match self {
            Self::Off => Self::Off,
            Self::First | Self::Between(..) => Self::From(point),
            Self::From(first) => Self::Between(first, point),
        }
    }
}

/// How far apart two points are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    /// In a straight line, to the nearest nanometre.
    pub straight: Length,
    /// Along X, Y and Z, each without its sign.
    pub along: [Length; 3],
}

/// How far apart `from` and `to` are. `None` if a distance does not fit.
#[must_use]
pub fn reading(from: Point3, to: Point3) -> Option<Reading> {
    let mut along = [Length::ZERO; 3];
    let mut squares: u128 = 0;
    for (place, axis) in Axis::ALL.into_iter().enumerate() {
        let apart = to.along(axis).checked_sub(from.along(axis))?;
        let nm = apart.nm().unsigned_abs();
        along[place] = Length::from_nm(i64::try_from(nm).ok()?);
        squares = squares.checked_add(u128::from(nm).checked_mul(u128::from(nm))?)?;
    }
    // The nearest whole number to the square root: the integer root, or
    // one more where the square lies past the half way.
    let root = squares.isqrt();
    let nearest = if squares - root * root > root {
        root + 1
    } else {
        root
    };
    Some(Reading {
        straight: Length::from_nm(i64::try_from(nearest).ok()?),
        along,
    })
}

/// The reading between `from` and `to` in words, in the project's units,
/// with `~` before a length that is rounded to be shown.
#[must_use]
pub fn said(from: Point3, to: Point3, units: Units) -> String {
    let Some(reading) = reading(from, to) else {
        return "The two points are too far apart to measure.".to_owned();
    };
    let [x, y, z] = reading.along.map(|length| show(length, units).to_string());
    format!(
        "Measured {} straight; along X {x}, Y {y}, Z {z}.",
        show(reading.straight, units)
    )
}

/// The reading on the plate beside the tape in the view: the straight
/// distance on its own line, then along each axis.
#[must_use]
pub fn plate_words(from: Point3, to: Point3, units: Units) -> String {
    let Some(reading) = reading(from, to) else {
        return "Too far to measure".to_owned();
    };
    let [x, y, z] = reading.along.map(|length| show(length, units).to_string());
    format!(
        "{} straight\nX {x}   Y {y}   Z {z}",
        show(reading.straight, units)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const INCH: i64 = Length::NM_PER_INCH;

    fn at(x: i64, y: i64, z: i64) -> Point3 {
        Point3::new(Length::from_nm(x), Length::from_nm(y), Length::from_nm(z))
    }

    /// Click, click, and a third click starts again; Escape leaves from
    /// every state.
    #[test]
    fn two_clicks_measure_and_a_third_starts_again() {
        let one = at(0, 0, 0);
        let two = at(INCH, 0, 0);
        let tool = Measuring::Off.start();
        assert_eq!(tool, Measuring::First);
        let tool = tool.click(one);
        assert_eq!(tool, Measuring::From(one));
        let tool = tool.click(two);
        assert_eq!(tool, Measuring::Between(one, two));
        assert_eq!(tool.click(two), Measuring::From(two));
        for state in [Measuring::First, Measuring::From(one), tool] {
            assert_eq!(state.cancel(), Measuring::Off);
        }
        assert_eq!(Measuring::Off.click(one), Measuring::Off);
    }

    /// A 3-4-5 triangle in inches is exactly 5 inches on its long side:
    /// 9 + 16 = 25 square inches.
    #[test]
    fn a_three_four_five_diagonal_reads_exactly_five() {
        let reading = reading(at(0, 0, 0), at(3 * INCH, 4 * INCH, 0)).expect("a reading");
        assert_eq!(reading.straight, Length::from_nm(5 * INCH));
        assert_eq!(
            reading.along,
            [
                Length::from_nm(3 * INCH),
                Length::from_nm(4 * INCH),
                Length::ZERO
            ]
        );
    }

    /// The straight distance rounds to the nearest nanometre: 1 by 1 is
    /// 1.414 nanometres, so 1; 1 by 2 is 2.236, so 2; 2 by 3 is 3.606, so 4.
    #[test]
    fn the_straight_distance_rounds_to_the_nearest_nanometre() {
        for (x, y, straight) in [(1, 1, 1), (1, 2, 2), (2, 3, 4)] {
            let reading = reading(at(0, 0, 0), at(x, y, 0)).expect("a reading");
            assert_eq!(reading.straight, Length::from_nm(straight), "{x} by {y}");
        }
    }
}
