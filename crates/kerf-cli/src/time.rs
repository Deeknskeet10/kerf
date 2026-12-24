// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The time a STEP file's header carries.
//!
//! The same input must give the same file, or a build cannot be checked by
//! building it twice. So the time is taken from `SOURCE_DATE_EPOCH` when
//! that is set, as reproducible builds do, and from the clock otherwise. It
//! is written in UTC.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::CliError;

/// The variable that fixes the time: whole seconds since 1970.
const VARIABLE: &str = "SOURCE_DATE_EPOCH";

/// The last second of the year 9999, the last a four-digit year can write.
const LAST_SECOND: u64 = 253_402_300_799;

/// The time for a file's header, as `YYYY-MM-DDTHH:MM:SS`.
///
/// # Errors
///
/// Returns an error if `SOURCE_DATE_EPOCH` is set and is not a number of
/// seconds that a four-digit year can hold.
pub fn stamp() -> Result<String, CliError> {
    let seconds = match std::env::var_os(VARIABLE) {
        Some(value) => {
            let shown = value.to_string_lossy().into_owned();
            value
                .to_str()
                .and_then(|text| text.parse::<u64>().ok())
                .filter(|seconds| *seconds <= LAST_SECOND)
                .ok_or(CliError::BadEpoch(shown))?
        }
        // A clock set before 1970 gives 1970, and one set past the year
        // 9999 gives that year's last second.
        None => SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs().min(LAST_SECOND)),
    };
    Ok(iso(seconds))
}

/// `seconds` since 1970 as a date and time of day in UTC.
///
/// The date comes from counting days in the calendar's cycle of 400 years,
/// which is 146,097 days long. Years are counted from 1 March, so that the
/// day a leap year adds is the last of its year.
fn iso(seconds: u64) -> String {
    let days = seconds / 86_400;
    let second_of_day = seconds % 86_400;

    // Days since 1 March of the year 0: 1 January 1970 is 719,468 days on.
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    // Take out the leap days to get whole years of 365 days.
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    // Months from March: five months hold 153 days.
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    // January and February belong to the next calendar year.
    let year = era * 400 + year_of_era + u64::from(month <= 2);

    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}",
        second_of_day / 3_600,
        second_of_day % 3_600 / 60,
        second_of_day % 60
    )
}

#[cfg(test)]
mod tests {
    use super::{LAST_SECOND, iso};

    #[test]
    fn the_count_starts_at_the_first_second_of_1970() {
        assert_eq!(iso(0), "1970-01-01T00:00:00");
        // One second short of a day: 86,400 - 1.
        assert_eq!(iso(86_399), "1970-01-01T23:59:59");
        assert_eq!(iso(86_400), "1970-01-02T00:00:00");
    }

    /// From 1970 to 2000 is 30 years, 7 of them leap years (1972 to 1996):
    /// 30 x 365 + 7 = 10,957 days. January and February of 2000 add 31 + 28
    /// = 59, so 29 February 2000 is day 11,016, and 11,016 x 86,400 =
    /// 951,782,400. The year 2000 is a leap year, as every 400th is.
    #[test]
    fn the_leap_day_of_2000_is_there() {
        assert_eq!(iso(951_782_400), "2000-02-29T00:00:00");
        assert_eq!(iso(951_782_400 + 86_400), "2000-03-01T00:00:00");
    }

    /// From 1970 to 2100 is 130 years, 32 of them leap years (1972 to
    /// 2096): 130 x 365 + 32 = 47,482 days, and 47,482 x 86,400 =
    /// 4,102,444,800. The year 2100 is not a leap year: 59 days later it is
    /// 1 March, with no 29 February between.
    #[test]
    fn the_year_2100_has_no_leap_day() {
        assert_eq!(iso(4_102_444_800), "2100-01-01T00:00:00");
        assert_eq!(iso(4_102_444_800 + 58 * 86_400), "2100-02-28T00:00:00");
        assert_eq!(iso(4_102_444_800 + 59 * 86_400), "2100-03-01T00:00:00");
    }

    /// 13 h 45 min 30 s into a day is 13 x 3,600 + 45 x 60 + 30 = 49,530 s.
    #[test]
    fn the_time_of_day_is_written_in_two_digits_each() {
        assert_eq!(iso(49_530), "1970-01-01T13:45:30");
    }

    #[test]
    fn the_last_second_a_four_digit_year_can_write() {
        assert_eq!(iso(LAST_SECOND), "9999-12-31T23:59:59");
    }
}
