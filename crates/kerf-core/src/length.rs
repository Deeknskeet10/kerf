// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Lengths as whole nanometres, and the parser for the forms data files use.
//!
//! One 1/64 inch is exactly 396,875 nm, so every size a tape measure shows
//! and every metric size down to a millionth of a millimetre is an exact
//! integer. No length is ever stored as a float (`AGENTS.md`).
//!
//! This module reads and writes the one exact spelling that files hold:
//! [`FromStr`] and [`Length::parse_signed`] read it, and [`fmt::Display`]
//! writes it. What a user types into a field and what the app shows (feet,
//! arithmetic, rounding to a fraction) is the `units` module's work.

use std::fmt;
use std::num::IntErrorKind;
use std::str::FromStr;

/// A length: a whole number of nanometres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Length(i64);

impl Length {
    /// No length at all.
    pub const ZERO: Self = Self(0);

    /// Nanometres in one millimetre.
    pub const NM_PER_MM: i64 = 1_000_000;

    /// Nanometres in one inch. An inch is 25.4 mm by definition.
    pub const NM_PER_INCH: i64 = 25_400_000;

    /// A length of `nm` nanometres.
    #[must_use]
    pub const fn from_nm(nm: i64) -> Self {
        Self(nm)
    }

    /// This length in nanometres.
    #[must_use]
    pub const fn nm(self) -> i64 {
        self.0
    }

    /// One sixty-fourth of an inch, the finest mark on an inch rule:
    /// 25,400,000 / 64 = 396,875 nm, with nothing left over.
    pub const SIXTY_FOURTH_INCH: Self = Self(Self::NM_PER_INCH / 64);

    /// Whether this length is more than nothing.
    #[must_use]
    pub const fn is_positive(self) -> bool {
        self.0 > 0
    }

    /// The sum, or `None` if it does not fit in 64 bits of nanometres.
    #[must_use]
    pub const fn checked_add(self, other: Self) -> Option<Self> {
        match self.0.checked_add(other.0) {
            Some(nm) => Some(Self(nm)),
            None => None,
        }
    }

    /// The difference, or `None` if it does not fit.
    #[must_use]
    pub const fn checked_sub(self, other: Self) -> Option<Self> {
        match self.0.checked_sub(other.0) {
            Some(nm) => Some(Self(nm)),
            None => None,
        }
    }

    /// The same length the other way, or `None` for the one value that has
    /// no opposite in 64 bits.
    #[must_use]
    pub const fn checked_neg(self) -> Option<Self> {
        match self.0.checked_neg() {
            Some(nm) => Some(Self(nm)),
            None => None,
        }
    }

    /// Reads what [`fmt::Display`] writes: the forms [`FromStr`] reads, with
    /// a `-` straight before the number for a length below zero. A size in a
    /// data file is never below zero, so `FromStr` refuses the sign; a place
    /// in a project file can be.
    ///
    /// # Errors
    ///
    /// The same as [`FromStr`], with the whole text in the message.
    pub fn parse_signed(text: &str) -> Result<Self, ParseLengthError> {
        let Some(unsigned) = text.strip_prefix('-') else {
            return text.parse();
        };
        // The lowest value of the 64 bits is one further from zero than the
        // highest, so the sign is put back before the size is checked.
        i64::try_from(-nanometres(unsigned, text)?)
            .map(Self)
            .map_err(|_| ParseLengthError::TooLarge(text.to_owned()))
    }
}

/// Writes the length exactly, in a form [`Length::parse_signed`] reads back
/// to the same nanometre. A length on the 1/64 in grid is written in inches
/// as a whole number and a fraction (`28 1/2 in`). Any other length is
/// written in millimetres with as many decimal places as it needs
/// (`184.15 mm`). Which of the two is used depends on the length alone, so a
/// file does not change when the project's units do.
impl fmt::Display for Length {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let nm = self.0.unsigned_abs();
        let sixty_fourth = Self::SIXTY_FOURTH_INCH.0.unsigned_abs();
        if nm.is_multiple_of(sixty_fourth) {
            let count = nm / sixty_fourth;
            let (whole, mut above, mut below) = (count / 64, count % 64, 64_u64);
            while above != 0 && above.is_multiple_of(2) {
                above /= 2;
                below /= 2;
            }
            return match (whole, above) {
                (_, 0) => write!(formatter, "{sign}{whole} in"),
                (0, _) => write!(formatter, "{sign}{above}/{below} in"),
                _ => write!(formatter, "{sign}{whole} {above}/{below} in"),
            };
        }
        let per_mm = Self::NM_PER_MM.unsigned_abs();
        let (whole, part) = (nm / per_mm, nm % per_mm);
        if part == 0 {
            return write!(formatter, "{sign}{whole} mm");
        }
        let places = format!("{part:06}");
        write!(
            formatter,
            "{sign}{whole}.{} mm",
            places.trim_end_matches('0')
        )
    }
}

/// Why a piece of text is not a length.
///
/// Each variant carries the text as it was written, so the message can show
/// it back. The message writes it between quotation marks with control
/// characters, quotation marks and backslashes escaped, as `{:?}` does: the
/// text comes from a file, and a line break or a terminal's escape code in it
/// must not reach a log or the screen as itself.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseLengthError {
    /// There is no space followed by a unit.
    #[error("{0:?} has no unit: write a number, one space, then \"in\" or \"mm\"")]
    MissingUnit(String),
    /// The unit is not one this parser knows.
    #[error("{0:?} has a unit Kerf does not know: use \"in\" or \"mm\"")]
    UnknownUnit(String),
    /// The number is in none of the four forms.
    #[error("{0:?} is not a number Kerf can read: write it like 24, 3/4, 1 1/2 or 38.1")]
    BadNumber(String),
    /// A fraction has zero below the line.
    #[error("{0:?} divides by zero")]
    ZeroDenominator(String),
    /// The value falls between two nanometres, such as 1/3 in.
    #[error("{0:?} is not a whole number of nanometres, so Kerf cannot store it exactly")]
    NotWholeNanometres(String),
    /// The value does not fit in 64 bits of nanometres (about 9 million km).
    #[error("{0:?} is too large")]
    TooLarge(String),
}

/// A decimal may have at most this many digits after the point. Six places of
/// a millimetre already reach one nanometre; thirty is far past any real size
/// and keeps the arithmetic in range.
const MAX_DECIMAL_PLACES: u32 = 30;

/// A string of ASCII digits as a number. `None` if it is anything else, and
/// `Some(None)` if it is digits but too many to hold.
fn digits(text: &str) -> Option<Option<i128>> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    match text.parse::<u64>() {
        Ok(value) => Some(Some(i128::from(value))),
        Err(error) if *error.kind() == IntErrorKind::PosOverflow => Some(None),
        Err(_) => None,
    }
}

/// The number part of a length as an exact fraction: `(above, below)`.
/// `text` is the whole input, for the error.
fn fraction(number: &str, text: &str) -> Result<(i128, i128), ParseLengthError> {
    let bad = || ParseLengthError::BadNumber(text.to_owned());
    let too_large = || ParseLengthError::TooLarge(text.to_owned());
    let read = |digits_text: &str| digits(digits_text).ok_or_else(bad)?.ok_or_else(too_large);

    if let Some((before, after)) = number.split_once('.') {
        // A decimal: digits, a point, digits.
        let before = read(before)?;
        let places = u32::try_from(after.len())
            .ok()
            .filter(|places| *places <= MAX_DECIMAL_PLACES)
            .ok_or_else(bad)?;
        let after = read(after)?;
        let below = 10_i128.pow(places);
        let above = before
            .checked_mul(below)
            .and_then(|scaled| scaled.checked_add(after))
            .ok_or_else(too_large)?;
        return Ok((above, below));
    }

    let (whole, part) = match number.split_once(' ') {
        Some((whole, part)) => (Some(read(whole)?), Some(part)),
        None if number.contains('/') => (None, Some(number)),
        None => (Some(read(number)?), None),
    };
    let Some(part) = part else {
        return Ok((whole.unwrap_or(0), 1));
    };
    let (above, below) = part.split_once('/').ok_or_else(bad)?;
    let (above, below) = (read(above)?, read(below)?);
    if below == 0 {
        return Err(ParseLengthError::ZeroDenominator(text.to_owned()));
    }
    match whole {
        // "1 1/2": the fraction is the part less than one.
        Some(_) if above >= below => Err(bad()),
        Some(whole) => whole
            .checked_mul(below)
            .and_then(|scaled| scaled.checked_add(above))
            .map(|above| (above, below))
            .ok_or_else(too_large),
        // "5/4" on its own is allowed, as lumber is named that way.
        None => Ok((above, below)),
    }
}

/// Reads the forms that Kerf's data files store, and nothing else:
///
/// - a whole number: `24 in`
/// - a fraction: `3/4 in`
/// - a whole number and a fraction: `1 1/2 in`
/// - a decimal: `38.1 mm`
///
/// each followed by one space and `in` or `mm`. The arithmetic is done in
/// exact fractions. A value that is not a whole number of nanometres is an
/// error, not a rounding.
impl FromStr for Length {
    type Err = ParseLengthError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        i64::try_from(nanometres(text, text)?)
            .map(Self)
            .map_err(|_| ParseLengthError::TooLarge(text.to_owned()))
    }
}

/// The nanometres that `written` spells: zero or more. `text` is the whole
/// input, for the message. The two differ when a sign was taken off first.
fn nanometres(written: &str, text: &str) -> Result<i128, ParseLengthError> {
    if written.trim() != written {
        return Err(ParseLengthError::BadNumber(text.to_owned()));
    }
    let (number, unit) = written
        .rsplit_once(' ')
        .ok_or_else(|| ParseLengthError::MissingUnit(text.to_owned()))?;
    let nm_per_unit = match unit {
        "in" => Length::NM_PER_INCH,
        "mm" => Length::NM_PER_MM,
        // "1 1/2" with no unit: the last word is still part of the number.
        _ if unit
            .bytes()
            .all(|byte| byte.is_ascii_digit() || b"/.".contains(&byte)) =>
        {
            return Err(ParseLengthError::MissingUnit(text.to_owned()));
        }
        _ => return Err(ParseLengthError::UnknownUnit(text.to_owned())),
    };
    let (above, below) = fraction(number, text)?;
    let nm_above = above
        .checked_mul(i128::from(nm_per_unit))
        .ok_or_else(|| ParseLengthError::TooLarge(text.to_owned()))?;
    if nm_above % below != 0 {
        return Err(ParseLengthError::NotWholeNanometres(text.to_owned()));
    }
    Ok(nm_above / below)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nm(text: &str) -> i64 {
        text.parse::<Length>().unwrap().nm()
    }

    fn error(text: &str) -> ParseLengthError {
        text.parse::<Length>().unwrap_err()
    }

    /// `AGENTS.md`: "One 1/64 inch is exactly 396,875 nm."
    /// 25,400,000 / 64 = 396,875 with nothing left over.
    #[test]
    fn a_sixty_fourth_of_an_inch_is_exact() {
        assert_eq!(nm("1/64 in"), 396_875);
    }

    #[test]
    fn whole_numbers() {
        // 24 x 25,400,000
        assert_eq!(nm("24 in"), 609_600_000);
        assert_eq!(nm("19 mm"), 19_000_000);
        assert_eq!(nm("0 in"), 0);
    }

    #[test]
    fn fractions() {
        // 25,400,000 x 3 / 4
        assert_eq!(nm("3/4 in"), 19_050_000);
        // 25,400,000 x 5 / 4. Lumber is named this way, so it is allowed.
        assert_eq!(nm("5/4 in"), 31_750_000);
        assert_eq!(nm("4/4 in"), 25_400_000);
        assert_eq!(nm("1/2 mm"), 500_000);
    }

    #[test]
    fn whole_numbers_with_fractions() {
        // The dressed size of a 2x4: 1 1/2 by 3 1/2 in, so 38.1 by 88.9 mm.
        assert_eq!(nm("1 1/2 in"), 38_100_000);
        assert_eq!(nm("3 1/2 in"), 88_900_000);
        // 7 x 25,400,000 + 25,400,000 / 4
        assert_eq!(nm("7 1/4 in"), 184_150_000);
    }

    #[test]
    fn decimals() {
        assert_eq!(nm("38.1 mm"), 38_100_000);
        assert_eq!(nm("38.10 mm"), 38_100_000);
        assert_eq!(nm("0.75 in"), 19_050_000);
        // The smallest step there is.
        assert_eq!(nm("0.000001 mm"), 1);
        // 0.0001 in = 2,540 nm
        assert_eq!(nm("0.0001 in"), 2_540);
    }

    #[test]
    fn inch_and_metric_spellings_of_one_size_are_equal() {
        assert_eq!("1 1/2 in".parse::<Length>(), "38.1 mm".parse::<Length>());
        assert_eq!("1.5 in".parse::<Length>(), "38.1 mm".parse::<Length>());
    }

    #[test]
    fn a_value_between_two_nanometres_is_an_error_not_a_rounding() {
        // 25,400,000 / 3 = 8,466,666.67
        assert_eq!(
            error("1/3 in"),
            ParseLengthError::NotWholeNanometres("1/3 in".to_owned())
        );
        // 25,400,000 / 128 = 198,437.5: half a nanometre.
        assert!(matches!(
            error("1/128 in"),
            ParseLengthError::NotWholeNanometres(_)
        ));
        // A tenth of a nanometre.
        assert!(matches!(
            error("0.0000001 mm"),
            ParseLengthError::NotWholeNanometres(_)
        ));
    }

    #[test]
    fn a_unit_is_required() {
        assert_eq!(error("24"), ParseLengthError::MissingUnit("24".to_owned()));
        assert!(matches!(error(""), ParseLengthError::MissingUnit(_)));
        assert!(matches!(error("1 1/2"), ParseLengthError::MissingUnit(_)));
        assert!(matches!(error("24 12"), ParseLengthError::MissingUnit(_)));
        assert!(matches!(error("24in"), ParseLengthError::MissingUnit(_)));
        assert!(matches!(error("38.1mm"), ParseLengthError::MissingUnit(_)));
    }

    #[test]
    fn only_inches_and_millimetres_are_known() {
        assert_eq!(
            error("2 ft"),
            ParseLengthError::UnknownUnit("2 ft".to_owned())
        );
        assert!(matches!(error("2 cm"), ParseLengthError::UnknownUnit(_)));
        assert!(matches!(error("2 IN"), ParseLengthError::UnknownUnit(_)));
        assert!(matches!(error("2 \""), ParseLengthError::UnknownUnit(_)));
    }

    #[test]
    fn other_spellings_of_a_number_are_refused() {
        for text in [
            "-1 in",
            "+1 in",
            "1e3 mm",
            ".5 in",
            "5. in",
            "1.5.2 mm",
            "1 0.5 in",
            "1  1/2 in",
            " 1 in",
            "1 in ",
            "1 3/2 in",
            "1 2/2 in",
            "1/2/3 in",
            "1/ in",
            "/2 in",
            "1 1 in",
            "one in",
            "1,5 mm",
            " in",
            // Too many decimal places to be a real size.
            "0.0000000000000000000000000000001 mm",
        ] {
            assert_eq!(
                error(text),
                ParseLengthError::BadNumber(text.to_owned()),
                "{text:?}"
            );
        }
    }

    #[test]
    fn a_fraction_cannot_divide_by_zero() {
        assert_eq!(
            error("1/0 in"),
            ParseLengthError::ZeroDenominator("1/0 in".to_owned())
        );
        assert!(matches!(
            error("2 1/0 in"),
            ParseLengthError::ZeroDenominator(_)
        ));
    }

    #[test]
    fn a_value_too_large_for_64_bits_is_an_error() {
        // i64::MAX nanometres is 9,223,372,036,854,775,807.
        assert_eq!(nm("9223372036854.775807 mm"), i64::MAX);
        assert!(matches!(
            error("9223372036854.775808 mm"),
            ParseLengthError::TooLarge(_)
        ));
        assert!(matches!(
            error("9223372036854775807 mm"),
            ParseLengthError::TooLarge(_)
        ));
        // More digits than 64 bits hold.
        assert!(matches!(
            error("99999999999999999999999 mm"),
            ParseLengthError::TooLarge(_)
        ));
        // Thirty decimal places are read; the value is still exact.
        assert_eq!(nm("1.000000000000000000000000000000 mm"), 1_000_000);
    }

    #[test]
    fn messages_show_the_text_back() {
        assert_eq!(
            error("1/3 in").to_string(),
            "\"1/3 in\" is not a whole number of nanometres, so Kerf cannot store it exactly"
        );
    }

    /// The text is from a file and can hold anything. A message shows it
    /// with control characters written out, so that it stays on one line
    /// and a terminal's escape code is not run.
    #[test]
    fn messages_escape_what_the_text_holds() {
        // An escape character (U+001B) that would clear a terminal.
        assert_eq!(
            error("1\u{1b}[2J in").to_string(),
            "\"1\\u{1b}[2J in\" is not a number Kerf can read: \
             write it like 24, 3/4, 1 1/2 or 38.1"
        );
        // A line break that would start a second, made-up line in a log.
        assert_eq!(
            error("24 in\nfake line").to_string(),
            "\"24 in\\nfake line\" has a unit Kerf does not know: use \"in\" or \"mm\""
        );
        // A quotation mark in the text cannot end the quotation early.
        assert_eq!(
            error("2 \"").to_string(),
            "\"2 \\\"\" has a unit Kerf does not know: use \"in\" or \"mm\""
        );

        // Every message, not only the three above.
        let text = "a\u{0}b\nc\u{7f}d\u{1b}e\tf".to_owned();
        for error in [
            ParseLengthError::MissingUnit(text.clone()),
            ParseLengthError::UnknownUnit(text.clone()),
            ParseLengthError::BadNumber(text.clone()),
            ParseLengthError::ZeroDenominator(text.clone()),
            ParseLengthError::NotWholeNanometres(text.clone()),
            ParseLengthError::TooLarge(text.clone()),
        ] {
            let message = error.to_string();
            assert!(!message.chars().any(char::is_control), "{message:?}");
            assert!(
                message.starts_with("\"a\\0b\\nc\\u{7f}d\\u{1b}e\\tf\" "),
                "{message:?}"
            );
        }
    }

    fn written(nm: i64) -> String {
        Length::from_nm(nm).to_string()
    }

    /// 28 1/2 in = 57/2 x 25,400,000 = 723,900,000 nm. 3 1/2 in = 88,900,000.
    /// 3/4 in = 19,050,000. 1/64 in = 396,875. 63/64 in = 25,003,125.
    #[test]
    fn a_length_on_the_inch_grid_is_written_in_inches() {
        assert_eq!(written(723_900_000), "28 1/2 in");
        assert_eq!(written(88_900_000), "3 1/2 in");
        assert_eq!(written(19_050_000), "3/4 in");
        assert_eq!(written(396_875), "1/64 in");
        assert_eq!(written(25_003_125), "63/64 in");
        assert_eq!(written(609_600_000), "24 in");
        assert_eq!(written(0), "0 in");
    }

    /// 724 mm is 724,000,000 nm, and 724,000,000 / 396,875 leaves 100,000
    /// over, so it is off the inch grid. 184.15 mm is 7 1/4 in: on it.
    #[test]
    fn any_other_length_is_written_in_millimetres() {
        assert_eq!(written(724_000_000), "724 mm");
        assert_eq!(written(100_500_000), "100.5 mm");
        assert_eq!(written(1), "0.000001 mm");
        assert_eq!(written(1_000_001), "1.000001 mm");
        assert_eq!(written(184_150_000), "7 1/4 in");
    }

    #[test]
    fn a_length_below_zero_is_written_with_a_sign_and_read_back() {
        assert_eq!(written(-38_100_000), "-1 1/2 in");
        assert_eq!(written(-724_000_000), "-724 mm");
        assert_eq!(
            Length::parse_signed("-1 1/2 in"),
            Ok(Length::from_nm(-38_100_000))
        );
        assert_eq!(Length::parse_signed("-0 in"), Ok(Length::ZERO));
        // The data files' reader still refuses a sign.
        assert_eq!(
            error("-1 in"),
            ParseLengthError::BadNumber("-1 in".to_owned())
        );
        // A fault in a signed length shows the whole text back.
        assert_eq!(
            Length::parse_signed("-1/3 in"),
            Err(ParseLengthError::NotWholeNanometres("-1/3 in".to_owned()))
        );
        assert_eq!(
            Length::parse_signed("--1 in"),
            Err(ParseLengthError::BadNumber("--1 in".to_owned()))
        );
    }

    /// What is written is read back to the same nanometre, at both ends of
    /// the range and around the grid.
    #[test]
    fn what_is_written_reads_back_exactly() {
        let mut samples = vec![i64::MAX, i64::MIN + 1, i64::MIN, 0, 1, -1];
        for count in -130_i64..=130 {
            samples.push(count * 396_875);
            samples.push(count * 396_875 + 1);
            samples.push(count * 1_000_000);
            samples.push(count * 123_457);
        }
        for nm in samples {
            let text = written(nm);
            assert_eq!(
                Length::parse_signed(&text),
                Ok(Length::from_nm(nm)),
                "{nm} was written as {text}"
            );
        }
    }

    #[test]
    fn sums_that_do_not_fit_are_none() {
        let one = Length::from_nm(1);
        assert_eq!(one.checked_add(one), Some(Length::from_nm(2)));
        assert_eq!(Length::from_nm(i64::MAX).checked_add(one), None);
        assert_eq!(Length::from_nm(i64::MIN).checked_sub(one), None);
        assert_eq!(Length::from_nm(i64::MIN).checked_neg(), None);
        assert_eq!(one.checked_neg(), Some(Length::from_nm(-1)));
        assert!(one.is_positive());
        assert!(!Length::ZERO.is_positive());
        assert_eq!(Length::SIXTY_FOURTH_INCH.nm(), 396_875);
    }
}
