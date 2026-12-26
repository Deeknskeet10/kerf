// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Writing a length for the user (ADR 0011), and the steps a drag moves in.
//!
//! A length is a whole number of nanometres, and most of those are not a
//! fraction a tape measure has. Each setting shows the nearest value it can
//! write, with a half going away from zero, and says whether that value is
//! the length itself:
//!
//! - fractional inches: the nearest 1/64 in, as a whole number and a
//!   fraction in lowest terms, `28 1/2"`;
//! - decimal inches: at most four decimal places, `28.5"`;
//! - millimetres: at most three, `723.9 mm`.
//!
//! Inches are never turned into feet: lumber and sheets are named in inches
//! up to 96 and beyond, and one unit in a column is easier to compare.

use std::fmt;

use super::Units;
use crate::Length;

/// A length as text for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// The text, with its unit and with no mark for rounding: `28 1/2"`.
    pub text: String,
    /// Whether `text` is the length itself. False if the length falls
    /// between two values the setting can write and `text` is the nearer.
    pub exact: bool,
}

/// Writes the text, with `~` before it if it is not exact: `~1.588 mm`.
impl fmt::Display for Shown {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.exact {
            formatter.write_str("~")?;
        }
        formatter.write_str(&self.text)
    }
}

/// One ten-thousandth of an inch, the last decimal place shown in inches:
/// 25,400,000 / 10,000 = 2,540 nm, with nothing left over.
const TEN_THOUSANDTH_INCH: u64 = 2_540;

/// One thousandth of a millimetre, the last decimal place shown in
/// millimetres: 1,000,000 / 1,000 = 1,000 nm.
const THOUSANDTH_MM: u64 = 1_000;

/// `length` as the project's units write it.
#[must_use]
pub fn show(length: Length, units: Units) -> Shown {
    match units {
        Units::FractionalInches => fractional_inches(length),
        Units::DecimalInches => decimal(length, TEN_THOUSANDTH_INCH, 4, "\""),
        Units::Millimetres => decimal(length, THOUSANDTH_MM, 3, " mm"),
    }
}

/// The step a drag moves in: 1/16 in in both inch settings, 1 mm in
/// millimetres.
#[must_use]
pub const fn drag_step(units: Units) -> Length {
    match units {
        // 25,400,000 / 16 = 1,587,500 nm, with nothing left over.
        Units::FractionalInches | Units::DecimalInches => Length::from_nm(Length::NM_PER_INCH / 16),
        Units::Millimetres => Length::from_nm(Length::NM_PER_MM),
    }
}

/// The nearest whole multiple of `step`, with a half going away from zero.
/// `length` itself if `step` is not more than nothing.
///
/// At the very ends of the range the nearest multiple can be one that 64
/// bits of nanometres do not hold. The answer is then the last multiple
/// that they do hold, which is the one towards zero.
#[must_use]
pub fn round_to(length: Length, step: Length) -> Length {
    if !step.is_positive() {
        return length;
    }
    let (count, _) = nearest_count(length, step.nm().unsigned_abs());
    let size = i128::from(count) * i128::from(step.nm());
    let nearest = if length.nm() < 0 { -size } else { size };
    match i64::try_from(nearest) {
        Ok(nm) => Length::from_nm(nm),
        // `%` takes the sign of `length`, so this steps towards zero.
        Err(_) => Length::from_nm(length.nm() - length.nm() % step.nm()),
    }
}

/// How many `step`s the size of `length` is nearest to, with a half going
/// up, and whether it is exactly that many. The sign is left to the caller,
/// which makes "up" mean away from zero.
fn nearest_count(length: Length, step: u64) -> (u64, bool) {
    let size = length.nm().unsigned_abs();
    let (count, rest) = (size / step, size % step);
    if rest == 0 {
        (count, true)
    } else if rest < step - rest {
        (count, false)
    } else {
        // `count` is at most 2^63, so one more fits.
        (count + 1, false)
    }
}

/// `-` for a length below zero whose shown value is not nothing. A length
/// that rounds to nothing is shown as `0`, not `-0`.
const fn sign(length: Length, count: u64) -> &'static str {
    if length.nm() < 0 && count != 0 {
        "-"
    } else {
        ""
    }
}

/// The nearest 1/64 in, as a whole number and a fraction in lowest terms.
fn fractional_inches(length: Length) -> Shown {
    let step = Length::SIXTY_FOURTH_INCH.nm().unsigned_abs();
    let (count, exact) = nearest_count(length, step);
    let sign = sign(length, count);
    let (whole, mut above, mut below) = (count / 64, count % 64, 64_u64);
    // 64 is a power of two, so halving both is all that lowest terms need.
    while above != 0 && above.is_multiple_of(2) {
        above /= 2;
        below /= 2;
    }
    let text = match (whole, above) {
        (_, 0) => format!("{sign}{whole}\""),
        (0, _) => format!("{sign}{above}/{below}\""),
        _ => format!("{sign}{whole} {above}/{below}\""),
    };
    Shown { text, exact }
}

/// The nearest multiple of `step`, written with at most `places` decimal
/// places and then `unit`. `step` is one unit of the last place.
fn decimal(length: Length, step: u64, places: usize, unit: &str) -> Shown {
    let (count, exact) = nearest_count(length, step);
    let mut text = decimal_text(sign(length, count), count, places);
    text.push_str(unit);
    Shown { text, exact }
}

/// `count` units of the last of `places` decimal places, as a number with
/// the zeros at its end dropped: 285,000 with four places is `28.5`.
pub(super) fn decimal_text(sign: &str, count: u64, places: usize) -> String {
    // The count as digits, with zeros in front so that there is at least
    // one digit before the point.
    let digits = format!("{count:0width$}", width = places + 1);
    let (whole, part) = digits.split_at(digits.len() - places);
    let part = part.trim_end_matches('0');
    if part.is_empty() {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{part}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(nm: i64, units: Units) -> (String, bool) {
        let shown = show(Length::from_nm(nm), units);
        (shown.text, shown.exact)
    }

    fn fractional(nm: i64) -> (String, bool) {
        shown(nm, Units::FractionalInches)
    }

    fn inches(nm: i64) -> (String, bool) {
        shown(nm, Units::DecimalInches)
    }

    fn millimetres(nm: i64) -> (String, bool) {
        shown(nm, Units::Millimetres)
    }

    fn exactly(text: &str) -> (String, bool) {
        (text.to_owned(), true)
    }

    fn about(text: &str) -> (String, bool) {
        (text.to_owned(), false)
    }

    /// 1 in = 25,400,000 nm and 1/64 in = 396,875 nm.
    /// 28 1/2 in = 57 x 12,700,000 = 723,900,000. 3/4 in = 19,050,000.
    /// 24 in = 609,600,000. 1 1/2 in = 38,100,000.
    #[test]
    fn fractional_inches_are_a_whole_number_and_a_fraction_with_the_inch_mark() {
        assert_eq!(fractional(723_900_000), exactly("28 1/2\""));
        assert_eq!(fractional(19_050_000), exactly("3/4\""));
        assert_eq!(fractional(609_600_000), exactly("24\""));
        assert_eq!(fractional(0), exactly("0\""));
        assert_eq!(fractional(-38_100_000), exactly("-1 1/2\""));
        assert_eq!(fractional(-19_050_000), exactly("-3/4\""));
        assert_eq!(fractional(-609_600_000), exactly("-24\""));
    }

    /// Sixty-fourths: 1/64 = 396,875. 2/64 = 793,750 is 1/32. 4/64 =
    /// 1,587,500 is 1/16. 8/64 = 3,175,000 is 1/8. 16/64 = 6,350,000 is
    /// 1/4. 32/64 = 12,700,000 is 1/2. 48/64 = 19,050,000 is 3/4.
    /// 63/64 = 25,400,000 - 396,875 = 25,003,125. 10/64 = 3,968,750 is 5/32.
    #[test]
    fn the_fraction_is_in_lowest_terms() {
        assert_eq!(fractional(396_875), exactly("1/64\""));
        assert_eq!(fractional(793_750), exactly("1/32\""));
        assert_eq!(fractional(1_587_500), exactly("1/16\""));
        assert_eq!(fractional(3_175_000), exactly("1/8\""));
        assert_eq!(fractional(6_350_000), exactly("1/4\""));
        assert_eq!(fractional(12_700_000), exactly("1/2\""));
        assert_eq!(fractional(19_050_000), exactly("3/4\""));
        assert_eq!(fractional(25_003_125), exactly("63/64\""));
        assert_eq!(fractional(3_968_750), exactly("5/32\""));
        // 2 in less 1/64: 50,800,000 - 396,875 = 50,403,125.
        assert_eq!(fractional(50_403_125), exactly("1 63/64\""));
    }

    /// 8 ft = 96 in = 96 x 25,400,000 = 2,438,400,000 nm, and 10 ft =
    /// 120 in = 3,048,000,000 nm. ADR 0011: inches only.
    #[test]
    fn inches_are_never_turned_into_feet() {
        assert_eq!(fractional(2_438_400_000), exactly("96\""));
        assert_eq!(fractional(3_048_000_000), exactly("120\""));
        assert_eq!(inches(2_438_400_000), exactly("96\""));
        // 96 1/2 in = 2,438,400,000 + 12,700,000.
        assert_eq!(fractional(2_451_100_000), exactly("96 1/2\""));
    }

    /// Half of 1/64 in is 198,437.5 nm, so no length is exactly half way
    /// and the nearer mark is the one within 198,437 nm.
    #[test]
    fn a_length_off_the_sixty_fourths_shows_the_nearest_and_says_so() {
        // 724 mm = 723,900,000 + 100,000: 100,000 past 28 1/2 in.
        assert_eq!(fractional(724_000_000), about("28 1/2\""));
        // 1 mm = 2 x 396,875 + 206,250, and 206,250 is over half: 3/64.
        assert_eq!(fractional(1_000_000), about("3/64\""));
        assert_eq!(fractional(-1_000_000), about("-3/64\""));
        // 198,437 is just under half and 198,438 just over.
        assert_eq!(fractional(198_437), about("0\""));
        assert_eq!(fractional(198_438), about("1/64\""));
        assert_eq!(fractional(-198_437), about("0\""));
        assert_eq!(fractional(-198_438), about("-1/64\""));
        // 100,000 short of an inch: 63/64 is 25,003,125, and 25,300,000 is
        // 296,875 past it, over half. The next mark is the whole inch.
        assert_eq!(fractional(25_300_000), about("1\""));
        // One nanometre off a mark.
        assert_eq!(fractional(723_900_001), about("28 1/2\""));
        assert_eq!(fractional(723_899_999), about("28 1/2\""));
        assert_eq!(fractional(1), about("0\""));
        assert_eq!(fractional(-1), about("0\""));
    }

    /// One place of four is 2,540 nm. 28 1/2 in = 723,900,000 = 285,000 x
    /// 2,540: 28.5000. 3/8 in = 9,525,000 = 3,750 x 2,540: 0.3750.
    /// 1/16 in = 1,587,500 = 625 x 2,540: 0.0625.
    #[test]
    fn decimal_inches_have_at_most_four_places_and_the_inch_mark() {
        assert_eq!(inches(723_900_000), exactly("28.5\""));
        assert_eq!(inches(9_525_000), exactly("0.375\""));
        assert_eq!(inches(1_587_500), exactly("0.0625\""));
        assert_eq!(inches(609_600_000), exactly("24\""));
        assert_eq!(inches(2_540), exactly("0.0001\""));
        assert_eq!(inches(0), exactly("0\""));
        assert_eq!(inches(-38_100_000), exactly("-1.5\""));
        // 10.01 in = 254,000,000 + 254,000: the zero inside is kept.
        assert_eq!(inches(254_254_000), exactly("10.01\""));
    }

    #[test]
    fn decimal_inches_round_to_the_fourth_place_and_say_so() {
        // 1/64 in = 0.015625 in: 396,875 = 156 x 2,540 + 635, and 635 is
        // under half of 2,540. 0.0156.
        assert_eq!(inches(396_875), about("0.0156\""));
        // 1/32 in = 0.03125 in: 793,750 = 312 x 2,540 + 1,270, exactly
        // half. Away from zero: 0.0313.
        assert_eq!(inches(793_750), about("0.0313\""));
        assert_eq!(inches(-793_750), about("-0.0313\""));
        // Half a place and one nanometre less.
        assert_eq!(inches(1_270), about("0.0001\""));
        assert_eq!(inches(-1_270), about("-0.0001\""));
        assert_eq!(inches(1_269), about("0\""));
        assert_eq!(inches(-1_269), about("0\""));
        // 724 mm = 285,039 x 2,540 + 940: 28.5039.
        assert_eq!(inches(724_000_000), about("28.5039\""));
        // 0.99995 in is half a place short of an inch, 25,400,000 - 1,270 =
        // 25,398,730, and goes up to the whole inch.
        assert_eq!(inches(25_398_730), about("1\""));
    }

    /// One place of three is 1,000 nm. 3 1/2 in = 88,900,000 nm = 88.9 mm.
    /// 28 1/2 in = 723,900,000 nm = 723.9 mm.
    #[test]
    fn millimetres_have_at_most_three_places_a_space_and_the_unit() {
        assert_eq!(millimetres(88_900_000), exactly("88.9 mm"));
        assert_eq!(millimetres(723_900_000), exactly("723.9 mm"));
        assert_eq!(millimetres(724_000_000), exactly("724 mm"));
        assert_eq!(millimetres(1_000), exactly("0.001 mm"));
        assert_eq!(millimetres(0), exactly("0 mm"));
        assert_eq!(millimetres(-38_100_000), exactly("-38.1 mm"));
        // 100.05 mm: the zero inside is kept, the one at the end is not.
        assert_eq!(millimetres(100_050_000), exactly("100.05 mm"));
    }

    #[test]
    fn millimetres_round_to_the_third_place_and_say_so() {
        // 1/16 in = 1,587,500 nm = 1.5875 mm: exactly half a place. Away
        // from zero: 1.588.
        assert_eq!(millimetres(1_587_500), about("1.588 mm"));
        assert_eq!(millimetres(-1_587_500), about("-1.588 mm"));
        // 1.234567 mm: 567 is over half of 1,000.
        assert_eq!(millimetres(1_234_567), about("1.235 mm"));
        // 1.2344 mm: 400 is under half.
        assert_eq!(millimetres(1_234_400), about("1.234 mm"));
        assert_eq!(millimetres(500), about("0.001 mm"));
        assert_eq!(millimetres(-500), about("-0.001 mm"));
        assert_eq!(millimetres(499), about("0 mm"));
        assert_eq!(millimetres(-499), about("0 mm"));
        // 0.9995 mm goes up to the whole millimetre.
        assert_eq!(millimetres(999_500), about("1 mm"));
    }

    #[test]
    fn a_shown_length_is_marked_only_when_it_is_not_exact() {
        let exact = show(Length::from_nm(723_900_000), Units::FractionalInches);
        assert_eq!(exact.to_string(), "28 1/2\"");
        let rounded = show(Length::from_nm(1_587_500), Units::Millimetres);
        assert_eq!(rounded.text, "1.588 mm");
        assert_eq!(rounded.to_string(), "~1.588 mm");
        let nothing = show(Length::from_nm(-1), Units::DecimalInches);
        assert_eq!(nothing.to_string(), "~0\"");
    }

    /// The ends of the range must be written, not panic. The highest length
    /// is 9,223,372,036,854,775,807 nm and the lowest is one further from
    /// zero.
    #[test]
    fn the_ends_of_the_range_are_shown() {
        // In millimetres the digits are the nanometres' own with the point
        // six places in: 9,223,372,036,854.775807 mm, and 807 over 500
        // rounds the third place up.
        assert_eq!(millimetres(i64::MAX), about("9223372036854.776 mm"));
        assert_eq!(millimetres(i64::MIN), about("-9223372036854.776 mm"));
        // The other two are checked for their shape only: an inch mark, a
        // sign at the low end, and not exact, since 2^63 and 2^63 - 1 are
        // not multiples of 5, which both steps are.
        for units in [Units::FractionalInches, Units::DecimalInches] {
            let (most, exact) = shown(i64::MAX, units);
            assert!(!exact && most.ends_with('"') && !most.starts_with('-'));
            let (least, exact) = shown(i64::MIN, units);
            assert!(!exact && least.ends_with('"') && least.starts_with('-'));
        }
    }

    /// 1/16 in = 25,400,000 / 16 = 1,587,500 nm. 1 mm = 1,000,000 nm.
    #[test]
    fn a_drag_moves_in_sixteenths_or_in_millimetres() {
        assert_eq!(drag_step(Units::FractionalInches).nm(), 1_587_500);
        assert_eq!(drag_step(Units::DecimalInches).nm(), 1_587_500);
        assert_eq!(drag_step(Units::Millimetres).nm(), 1_000_000);
    }

    fn rounded(nm: i64, step: i64) -> i64 {
        round_to(Length::from_nm(nm), Length::from_nm(step)).nm()
    }

    #[test]
    fn rounding_to_a_step_takes_the_nearest_multiple() {
        // To the millimetre.
        assert_eq!(rounded(1_499_999, 1_000_000), 1_000_000);
        assert_eq!(rounded(1_500_001, 1_000_000), 2_000_000);
        assert_eq!(rounded(-1_499_999, 1_000_000), -1_000_000);
        assert_eq!(rounded(-1_500_001, 1_000_000), -2_000_000);
        assert_eq!(rounded(3_000_000, 1_000_000), 3_000_000);
        assert_eq!(rounded(0, 1_000_000), 0);
        assert_eq!(rounded(499_999, 1_000_000), 0);
        assert_eq!(rounded(-499_999, 1_000_000), 0);
        // To 1/16 in, 1,587,500 nm. 28 1/2 in is 456 sixteenths:
        // 723,900,000. 700,000 past it is under half a step (793,750).
        assert_eq!(rounded(724_600_000, 1_587_500), 723_900_000);
        // 800,000 past it is over half: 457 sixteenths = 725,487,500.
        assert_eq!(rounded(724_700_000, 1_587_500), 725_487_500);
    }

    #[test]
    fn a_half_step_rounds_away_from_zero() {
        assert_eq!(rounded(1_500_000, 1_000_000), 2_000_000);
        assert_eq!(rounded(-1_500_000, 1_000_000), -2_000_000);
        assert_eq!(rounded(500_000, 1_000_000), 1_000_000);
        assert_eq!(rounded(-500_000, 1_000_000), -1_000_000);
        // 28 1/2 in and 1/32 in: 723,900,000 + 793,750 = 724,693,750, half
        // way to the next sixteenth, 725,487,500.
        assert_eq!(rounded(724_693_750, 1_587_500), 725_487_500);
        assert_eq!(rounded(-724_693_750, 1_587_500), -725_487_500);
    }

    #[test]
    fn a_step_that_is_not_positive_changes_nothing() {
        assert_eq!(rounded(1_234_567, 0), 1_234_567);
        assert_eq!(rounded(1_234_567, -1_000_000), 1_234_567);
        assert_eq!(rounded(-1_234_567, i64::MIN), -1_234_567);
        // A step of one nanometre is every length.
        assert_eq!(rounded(1_234_567, 1), 1_234_567);
        assert_eq!(rounded(i64::MIN, 1), i64::MIN);
    }

    /// The highest length is 9,223,372,036,854,775,807 nm. To the
    /// millimetre the nearest multiple is 9,223,372,036,855,000,000, which
    /// is past it, so the answer is the multiple before:
    /// 9,223,372,036,854,000,000. The low end mirrors it.
    #[test]
    fn rounding_at_the_ends_of_the_range_stays_inside_it() {
        assert_eq!(rounded(i64::MAX, 1_000_000), 9_223_372_036_854_000_000);
        assert_eq!(rounded(i64::MIN, 1_000_000), -9_223_372_036_854_000_000);
        // A step as long as the range: the highest length is one step, and
        // the lowest is one nanometre past one step the other way.
        assert_eq!(rounded(i64::MAX, i64::MAX), i64::MAX);
        assert_eq!(rounded(i64::MIN, i64::MAX), -i64::MAX);
        // Half the range and one more is over half a step: up to the step.
        assert_eq!(rounded(i64::MAX / 2 + 1, i64::MAX), i64::MAX);
        assert_eq!(rounded(i64::MAX / 2, i64::MAX), 0);
        // 2^62 is the step once; 2^62 + 2^61 is half way to twice, and
        // twice is 2^63, one past the highest length. Back to once.
        assert_eq!(rounded((1 << 62) + (1 << 61), 1 << 62), 1 << 62);
        // The low end holds -2^63, so there the same rounding fits.
        assert_eq!(rounded(-(1 << 62) - (1 << 61), 1 << 62), i64::MIN);
    }

    #[test]
    fn decimal_text_drops_the_zeros_at_the_end_and_keeps_one_before_the_point() {
        assert_eq!(decimal_text("", 285_000, 4), "28.5");
        assert_eq!(decimal_text("-", 285_000, 4), "-28.5");
        assert_eq!(decimal_text("", 156, 4), "0.0156");
        assert_eq!(decimal_text("", 0, 4), "0");
        assert_eq!(decimal_text("", 240_000, 4), "24");
        assert_eq!(decimal_text("", 22_500_000, 6), "22.5");
        assert_eq!(decimal_text("", 1, 6), "0.000001");
        assert_eq!(decimal_text("", 7, 0), "7");
    }
}
