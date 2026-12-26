// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Angles as the user types and sees them: degrees with a decimal point,
//! down to a millionth of a degree (ADR 0011).
//!
//! An [`Angle`] is a whole number of millionths, so showing one never
//! rounds. An angle field takes a number and nothing else: no fractions and
//! no arithmetic.

use super::error::{EntryError, MAX_CHARS, MAX_DIGITS};
use super::ratio::Ratio;
use super::show::decimal_text;
use crate::Angle;

/// Decimal places in a millionth of a degree.
const PLACES: usize = 6;

/// Millionths of a degree in a whole turn: 360 x 1,000,000.
const WHOLE_TURN: i128 = 360_000_000;

/// `angle` in degrees with the degree sign: `22.5°`, `90°`, `-30°`. Always
/// exact, with as many decimal places as the angle needs and no more.
#[must_use]
pub fn show_angle(angle: Angle) -> String {
    let millionths = angle.microdegrees();
    let sign = if millionths < 0 { "-" } else { "" };
    let mut text = decimal_text(sign, u64::from(millionths.unsigned_abs()), PLACES);
    text.push('°');
    text
}

/// Reads an angle field: degrees as a number with a decimal point, with a
/// minus sign before it or `°` or `deg` after it if the user likes. `22.5`,
/// `22.5°`, `22.5 deg` and `-30` are all read.
///
/// More than six decimal places are rounded to the nearest millionth of a
/// degree, with a half going away from zero. Whole turns are taken off, as
/// [`Angle`] does: 450 is 90.
///
/// # Errors
///
/// An [`EntryError`] whose message says what is wrong with the text. No
/// text makes this panic.
pub fn read_angle(text: &str) -> Result<Angle, EntryError> {
    let entered = text.trim();
    if entered.is_empty() {
        return Err(EntryError::Empty);
    }
    if entered.chars().nth(MAX_CHARS).is_some() {
        return Err(EntryError::TooLong);
    }
    let not_an_angle = || EntryError::NotAnAngle(entered.to_owned());

    let (negative, unsigned) = match entered.strip_prefix('-') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, entered),
    };
    let number = without_unit(unsigned).trim_end();
    let (whole, places) = number.split_once('.').unwrap_or((number, ""));
    let all_digits = |run: &str| run.bytes().all(|byte| byte.is_ascii_digit());
    if !all_digits(whole) || !all_digits(places) || (whole.is_empty() && places.is_empty()) {
        return Err(not_an_angle());
    }
    if whole.len() + places.len() > MAX_DIGITS {
        return Err(EntryError::TooManyDigits(entered.to_owned()));
    }

    // At most 24 digits, times a million, is far inside 128 bits, so none
    // of these steps fails. If one did, the text would not be an angle.
    let millionths = Ratio::from_decimal(whole, places)
        .and_then(|degrees| degrees.times(Ratio::whole(i128::from(Angle::PER_DEGREE))))
        .and_then(Ratio::rounded)
        .map(|(nearest, _)| if negative { -nearest } else { nearest })
        .ok_or_else(not_an_angle)?;
    // Whole turns come off here, in 128 bits, because the number typed may
    // be too large for the 64 that `Angle` takes. What is left is less than
    // one turn.
    i64::try_from(millionths % WHOLE_TURN)
        .map(Angle::from_microdegrees)
        .map_err(|_| not_an_angle())
}

/// `text` less a degree sign or `deg`, in capitals or small letters, at its
/// end.
fn without_unit(text: &str) -> &str {
    if let Some(number) = text.strip_suffix('°') {
        return number;
    }
    // `get` gives nothing if the last three bytes do not start at a
    // character's edge.
    let word_start = text.len().saturating_sub(3);
    match (text.get(..word_start), text.get(word_start..)) {
        (Some(number), Some(word)) if word.eq_ignore_ascii_case("deg") => number,
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn degrees(text: &str) -> i32 {
        read_angle(text).unwrap().microdegrees()
    }

    fn error(text: &str) -> EntryError {
        read_angle(text).unwrap_err()
    }

    fn not_an_angle(text: &str) -> EntryError {
        EntryError::NotAnAngle(text.to_owned())
    }

    /// One degree is 1,000,000 millionths: 22.5 degrees is 22,500,000.
    #[test]
    fn angles_are_shown_in_degrees_with_the_sign() {
        assert_eq!(show_angle(Angle::from_microdegrees(22_500_000)), "22.5°");
        assert_eq!(show_angle(Angle::from_degrees(90)), "90°");
        assert_eq!(show_angle(Angle::from_degrees(-30)), "-30°");
        assert_eq!(show_angle(Angle::ZERO), "0°");
        assert_eq!(show_angle(Angle::from_degrees(180)), "180°");
        assert_eq!(show_angle(Angle::from_microdegrees(-500_000)), "-0.5°");
        // A millionth of a degree, the finest there is, and one short of
        // half a turn the other way.
        assert_eq!(show_angle(Angle::from_microdegrees(1)), "0.000001°");
        assert_eq!(
            show_angle(Angle::from_microdegrees(-179_999_999)),
            "-179.999999°"
        );
        assert_eq!(show_angle(Angle::from_microdegrees(45_050_000)), "45.05°");
    }

    #[test]
    fn angles_are_read_as_degrees_with_a_decimal_point() {
        assert_eq!(degrees("22.5"), 22_500_000);
        assert_eq!(degrees("22.5°"), 22_500_000);
        assert_eq!(degrees("22.5 deg"), 22_500_000);
        assert_eq!(degrees("22.5deg"), 22_500_000);
        assert_eq!(degrees("22.5 DEG"), 22_500_000);
        assert_eq!(degrees("22.5 °"), 22_500_000);
        assert_eq!(degrees("-30"), -30_000_000);
        assert_eq!(degrees("-30°"), -30_000_000);
        assert_eq!(degrees("- 30"), -30_000_000);
        assert_eq!(degrees("  90  "), 90_000_000);
        assert_eq!(degrees("0"), 0);
        assert_eq!(degrees("-0"), 0);
        assert_eq!(degrees(".5"), 500_000);
        assert_eq!(degrees("5."), 5_000_000);
        assert_eq!(degrees("0.000001"), 1);
        assert_eq!(degrees("045.50"), 45_500_000);
    }

    /// `Angle` keeps more than -180 degrees and at most 180.
    #[test]
    fn whole_turns_are_taken_off() {
        // 450 - 360 = 90. 270 - 360 = -90. -270 + 360 = 90. 360 = 0.
        assert_eq!(degrees("450"), 90_000_000);
        assert_eq!(degrees("270"), -90_000_000);
        assert_eq!(degrees("-270"), 90_000_000);
        assert_eq!(degrees("360"), 0);
        assert_eq!(degrees("180"), 180_000_000);
        assert_eq!(degrees("-180"), 180_000_000);
        // 3,600,000,000,000,000,000,045 = 10^19 x 360 + 45: more degrees
        // than 64 bits of millionths hold, and still 45.
        assert_eq!(degrees("3600000000000000000045"), 45_000_000);
        assert_eq!(degrees("-3600000000000000000045"), -45_000_000);
    }

    #[test]
    fn places_past_the_sixth_are_rounded_with_a_half_going_away_from_zero() {
        // 0.0000005 degrees is half a millionth.
        assert_eq!(degrees("0.0000005"), 1);
        assert_eq!(degrees("-0.0000005"), -1);
        assert_eq!(degrees("0.0000004"), 0);
        assert_eq!(degrees("-0.0000004"), 0);
        assert_eq!(degrees("22.5000004"), 22_500_000);
        assert_eq!(degrees("22.4999995"), 22_500_000);
        assert_eq!(degrees("22.49999949"), 22_499_999);
    }

    #[test]
    fn what_shown_angles_say_is_read_back() {
        for millionths in [
            0,
            1,
            -1,
            22_500_000,
            -30_000_000,
            90_000_000,
            180_000_000,
            -179_999_999,
            123_456_789,
            45_050_000,
        ] {
            let angle = Angle::from_microdegrees(millionths);
            let text = show_angle(angle);
            assert_eq!(read_angle(&text), Ok(angle), "{millionths} shown as {text}");
        }
    }

    #[test]
    fn anything_else_is_not_an_angle() {
        assert_eq!(error(""), EntryError::Empty);
        assert_eq!(error("   "), EntryError::Empty);
        for text in [
            "abc",
            "22.5 mm",
            "22.5 degrees",
            "1/2",
            "22 1/2",
            "22,5",
            "--5",
            "+5",
            "5 5",
            "1.5.2",
            ".",
            "-",
            "°",
            "deg",
            "- deg",
            "45°°",
            "45 deg deg",
            "45 + 45",
            "(45)",
            "~45",
            "1e2",
            "4\u{0}5",
            // A character of more than one byte where `deg` would start.
            "45é",
            "45\u{20ac}g",
        ] {
            assert_eq!(error(text), not_an_angle(text), "{text:?}");
        }
        assert_eq!(
            error("4\u{7}5").to_string(),
            "\u{201c}4\\u{7}5\u{201d} is not an angle Kerf can read: write degrees with a \
             decimal point, such as 22.5 or -30"
        );
    }

    #[test]
    fn an_angle_has_at_most_twenty_four_digits_and_two_hundred_characters() {
        let most = format!("{}.{}", "3".repeat(12), "0".repeat(12));
        // 333,333,333,333 = 925,925,925 x 360 + 333, and 333 - 360 = -27.
        assert_eq!(degrees(&most), -27_000_000);
        let more = format!("{}.{}", "3".repeat(12), "0".repeat(13));
        assert_eq!(error(&more), EntryError::TooManyDigits(more.clone()));
        assert_eq!(
            error(&"9".repeat(200)),
            EntryError::TooManyDigits("9".repeat(200))
        );
        assert_eq!(error(&"9".repeat(201)), EntryError::TooLong);
        assert_eq!(error(&"é".repeat(201)), EntryError::TooLong);
    }
}
