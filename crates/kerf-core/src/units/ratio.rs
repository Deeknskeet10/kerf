// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Exact fractions, for the arithmetic a length field does.
//!
//! `96/3 - 1/8` and `100/3` have to be worked out without losing anything,
//! and rounded once at the end (ADR 0011). A float cannot do that and may
//! not be named in this crate, so a value is one whole number over another.
//!
//! What the user types decides how large those numbers get, so every
//! operation is checked: it gives `None` where the answer does not fit in
//! 128 bits, and never panics or wraps round.

/// A whole number over another: `above / below`.
///
/// Always in lowest terms with `below` more than zero, so two equal values
/// are equal field by field. The fields are private to keep that true.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Ratio {
    above: i128,
    below: i128,
}

impl Ratio {
    /// The whole number `value`.
    pub(super) const fn whole(value: i128) -> Self {
        Self {
            above: value,
            below: 1,
        }
    }

    /// `above / below` in lowest terms. `None` if `below` is zero, or for
    /// the one number so far below zero that it has no opposite.
    pub(super) fn new(above: i128, below: i128) -> Option<Self> {
        if below == 0 {
            return None;
        }
        // `below` is not zero, so the shared factor is at least 1.
        let shared = shared_factor(above, below)?;
        let (above, below) = (above / shared, below / shared);
        if below < 0 {
            Some(Self {
                above: above.checked_neg()?,
                below: below.checked_neg()?,
            })
        } else {
            Some(Self { above, below })
        }
    }

    /// The number that `whole`, a point, and then `places` spell: `28` and
    /// `5` for 28.5. Either may be empty, for `.5` and `5.`. `None` if
    /// either holds anything but digits, or more of them than fit.
    pub(super) fn from_decimal(whole: &str, places: &str) -> Option<Self> {
        let below = 10_i128.checked_pow(u32::try_from(places.len()).ok()?)?;
        let above = digits(whole)?
            .checked_mul(below)?
            .checked_add(digits(places)?)?;
        Self::new(above, below)
    }

    /// Whether this is nothing.
    pub(super) const fn is_zero(self) -> bool {
        self.above == 0
    }

    /// The same value the other way.
    pub(super) fn negated(self) -> Option<Self> {
        Some(Self {
            above: self.above.checked_neg()?,
            below: self.below,
        })
    }

    /// The sum.
    pub(super) fn plus(self, other: Self) -> Option<Self> {
        // Over the smallest shared denominator, which keeps the numbers as
        // small as they can be: 1/4 + 1/8 is worked out in eighths, not in
        // thirty-seconds. Both denominators are above zero, so the shared
        // factor is at least 1.
        let shared = shared_factor(self.below, other.below)?;
        let left = self.above.checked_mul(other.below / shared)?;
        let right = other.above.checked_mul(self.below / shared)?;
        let below = self.below.checked_mul(other.below / shared)?;
        Self::new(left.checked_add(right)?, below)
    }

    /// The product.
    pub(super) fn times(self, other: Self) -> Option<Self> {
        // Each number above is cancelled against the other value's number
        // below before anything is multiplied, so 25,400,000 x 1/64 never
        // holds more than it must. A denominator is above zero, so each
        // shared factor is at least 1.
        let first = shared_factor(self.above, other.below)?;
        let second = shared_factor(other.above, self.below)?;
        let above = (self.above / first).checked_mul(other.above / second)?;
        let below = (self.below / second).checked_mul(other.below / first)?;
        Self::new(above, below)
    }

    /// This divided by `other`. `None` if `other` is zero: a caller that
    /// wants to say so checks [`Ratio::is_zero`] first.
    pub(super) fn divided_by(self, other: Self) -> Option<Self> {
        self.times(Self::new(other.below, other.above)?)
    }

    /// The nearest whole number, with a half going away from zero, and
    /// whether the value was that whole number already.
    pub(super) fn rounded(self) -> Option<(i128, bool)> {
        // `below` is above zero. Division goes towards zero and the rest
        // takes the sign of `above`.
        let towards_zero = self.above / self.below;
        let rest = (self.above % self.below).abs();
        if rest == 0 {
            return Some((towards_zero, true));
        }
        // "Half or more is left over", written without doubling `rest`,
        // which could be too large to double.
        let nearest = if rest < self.below - rest {
            towards_zero
        } else if self.above < 0 {
            towards_zero.checked_sub(1)?
        } else {
            towards_zero.checked_add(1)?
        };
        Some((nearest, false))
    }
}

/// The number a run of ASCII digits spells. An empty run is zero: the part
/// before the point in `.5`.
fn digits(run: &str) -> Option<i128> {
    if run.is_empty() {
        return Some(0);
    }
    // `parse` alone would take a sign.
    if !run.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    run.parse().ok()
}

/// The largest whole number that divides both, by Euclid's method. Zero only
/// if both are zero. `None` for the one answer that 128 bits with a sign
/// cannot hold.
fn shared_factor(first: i128, second: i128) -> Option<i128> {
    let (mut larger, mut smaller) = (first.unsigned_abs(), second.unsigned_abs());
    while smaller != 0 {
        (larger, smaller) = (smaller, larger % smaller);
    }
    i128::try_from(larger).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ratio(above: i128, below: i128) -> Ratio {
        Ratio::new(above, below).unwrap()
    }

    #[test]
    fn a_ratio_is_kept_in_lowest_terms_with_the_sign_above() {
        // 6/4 = 3/2. 6/-4 = -3/2. -6/-4 = 3/2. 0/7 = 0/1.
        assert_eq!(ratio(6, 4), ratio(3, 2));
        assert_eq!(ratio(6, -4), ratio(-3, 2));
        assert_eq!(ratio(-6, -4), ratio(3, 2));
        assert_eq!(ratio(0, 7), Ratio::whole(0));
        assert_eq!(ratio(64, 64), Ratio::whole(1));
        assert_eq!(Ratio::new(1, 0), None);
        assert_eq!(Ratio::new(0, 0), None);
        assert!(ratio(0, -3).is_zero());
        assert!(!ratio(1, 3).is_zero());
    }

    #[test]
    fn decimals_are_read_as_tenths_hundredths_and_so_on() {
        // 28.5 = 285/10 = 57/2. .5 = 5/10 = 1/2. 5. = 5. 0.015625 = 1/64.
        assert_eq!(Ratio::from_decimal("28", "5"), Some(ratio(57, 2)));
        assert_eq!(Ratio::from_decimal("", "5"), Some(ratio(1, 2)));
        assert_eq!(Ratio::from_decimal("5", ""), Some(Ratio::whole(5)));
        assert_eq!(Ratio::from_decimal("0", "015625"), Some(ratio(1, 64)));
        assert_eq!(Ratio::from_decimal("007", "50"), Some(ratio(15, 2)));
        assert_eq!(Ratio::from_decimal("", ""), Some(Ratio::whole(0)));
        // Not digits, a sign included.
        assert_eq!(Ratio::from_decimal("-1", "5"), None);
        assert_eq!(Ratio::from_decimal("+1", "5"), None);
        assert_eq!(Ratio::from_decimal("1", "x"), None);
        // More digits than 128 bits hold: 39 nines above, 39 places below.
        assert_eq!(Ratio::from_decimal(&"9".repeat(39), ""), None);
        assert_eq!(Ratio::from_decimal("", &"9".repeat(39)), None);
    }

    #[test]
    fn sums_products_and_quotients() {
        // 1/2 + 1/3 = 3/6 + 2/6 = 5/6.
        assert_eq!(ratio(1, 2).plus(ratio(1, 3)), Some(ratio(5, 6)));
        // 1/4 + 1/4 = 2/4 = 1/2.
        assert_eq!(ratio(1, 4).plus(ratio(1, 4)), Some(ratio(1, 2)));
        // 32 + -1/8 = 256/8 - 1/8 = 255/8.
        assert_eq!(Ratio::whole(32).plus(ratio(-1, 8)), Some(ratio(255, 8)));
        // 1/8 + -32 = -255/8.
        assert_eq!(ratio(1, 8).plus(Ratio::whole(-32)), Some(ratio(-255, 8)));
        // 2/3 x 3/4 = 6/12 = 1/2.
        assert_eq!(ratio(2, 3).times(ratio(3, 4)), Some(ratio(1, 2)));
        // -5/2 x 0 = 0.
        assert_eq!(ratio(-5, 2).times(Ratio::whole(0)), Some(Ratio::whole(0)));
        // 1/2 divided by 1/4 = 1/2 x 4 = 2.
        assert_eq!(ratio(1, 2).divided_by(ratio(1, 4)), Some(Ratio::whole(2)));
        // 3 divided by -2/5 = 3 x -5/2 = -15/2.
        assert_eq!(
            Ratio::whole(3).divided_by(ratio(-2, 5)),
            Some(ratio(-15, 2))
        );
        assert_eq!(ratio(1, 2).divided_by(Ratio::whole(0)), None);
        assert_eq!(ratio(1, 2).negated(), Some(ratio(-1, 2)));
    }

    #[test]
    fn rounding_goes_to_the_nearest_and_a_half_goes_away_from_zero() {
        // 5/2 = 2.5 and -5/2 = -2.5: halves, so 3 and -3.
        assert_eq!(ratio(5, 2).rounded(), Some((3, false)));
        assert_eq!(ratio(-5, 2).rounded(), Some((-3, false)));
        // 7/3 = 2.33 and 8/3 = 2.67.
        assert_eq!(ratio(7, 3).rounded(), Some((2, false)));
        assert_eq!(ratio(-7, 3).rounded(), Some((-2, false)));
        assert_eq!(ratio(8, 3).rounded(), Some((3, false)));
        assert_eq!(ratio(-8, 3).rounded(), Some((-3, false)));
        // 1/2 and -1/2 are halves too.
        assert_eq!(ratio(1, 2).rounded(), Some((1, false)));
        assert_eq!(ratio(-1, 2).rounded(), Some((-1, false)));
        assert_eq!(ratio(1, 3).rounded(), Some((0, false)));
        // Whole already.
        assert_eq!(ratio(8, 2).rounded(), Some((4, true)));
        assert_eq!(ratio(-8, 2).rounded(), Some((-4, true)));
        assert_eq!(Ratio::whole(0).rounded(), Some((0, true)));
    }

    /// What the user types sets the size of these numbers, so nothing here
    /// may panic or wrap round.
    #[test]
    fn an_answer_that_does_not_fit_is_none() {
        let most = Ratio::whole(i128::MAX);
        let least = Ratio::whole(i128::MIN);
        assert_eq!(most.plus(Ratio::whole(1)), None);
        assert_eq!(least.plus(Ratio::whole(-1)), None);
        assert_eq!(most.times(Ratio::whole(2)), None);
        assert_eq!(least.negated(), None);
        // The lowest number has no opposite to move the sign to.
        assert_eq!(Ratio::new(1, i128::MIN), None);
        assert_eq!(Ratio::new(i128::MIN, i128::MIN), None);
        // Two denominators with nothing in common multiply out of range:
        // 1/(2^126) + 1/(2^126 - 1).
        let fine = ratio(1, 1 << 126);
        let finer = ratio(1, (1 << 126) - 1);
        assert_eq!(fine.plus(finer), None);
        assert_eq!(fine.times(finer), None);
        // What does fit is still right at the edge: MAX + 0, MAX x 1,
        // MAX / MAX.
        assert_eq!(most.plus(Ratio::whole(0)), Some(most));
        assert_eq!(most.times(Ratio::whole(1)), Some(most));
        assert_eq!(most.divided_by(most), Some(Ratio::whole(1)));
        assert_eq!(
            least.plus(Ratio::whole(1)),
            Some(Ratio::whole(i128::MIN + 1))
        );
    }

    #[test]
    fn rounding_holds_at_the_edge_of_the_range() {
        // (MAX - 1) / MAX is just under one: rounds to 1. 1 / MAX is just
        // over nothing: rounds to 0. Doubling either rest would not fit.
        assert_eq!(ratio(i128::MAX - 1, i128::MAX).rounded(), Some((1, false)));
        assert_eq!(ratio(1 - i128::MAX, i128::MAX).rounded(), Some((-1, false)));
        assert_eq!(ratio(1, i128::MAX).rounded(), Some((0, false)));
        // MAX / 2 is MAX's half and a half over: away from zero is
        // (MAX + 1) / 2 = 2^126.
        assert_eq!(ratio(i128::MAX, 2).rounded(), Some((1 << 126, false)));
        assert_eq!(Ratio::whole(i128::MAX).rounded(), Some((i128::MAX, true)));
        assert_eq!(Ratio::whole(i128::MIN).rounded(), Some((i128::MIN, true)));
    }

    #[test]
    fn the_shared_factor_is_the_largest_that_divides_both() {
        // 64 and 48 share 16. 25,400,000 = 64 x 396,875, so they share 64.
        assert_eq!(shared_factor(64, 48), Some(16));
        assert_eq!(shared_factor(25_400_000, 64), Some(64));
        assert_eq!(shared_factor(-12, 18), Some(6));
        assert_eq!(shared_factor(0, 7), Some(7));
        assert_eq!(shared_factor(7, 0), Some(7));
        assert_eq!(shared_factor(0, 0), Some(0));
        assert_eq!(shared_factor(17, 5), Some(1));
        // 2^127 has no place in 128 bits with a sign.
        assert_eq!(shared_factor(i128::MIN, 0), None);
        assert_eq!(shared_factor(i128::MIN, i128::MIN), None);
    }
}
