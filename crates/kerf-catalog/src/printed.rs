// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A size as a source prints it.
//!
//! The sources print every size twice: once in inches or feet, once in
//! millimetres or metres. A data file holds both as text, typed separately,
//! and one checks the other (`docs/adr/0006-stock-data-sources.md`). This
//! module reads one such text: how long it is, which unit it is in, and how
//! finely it is printed, which decides how far the two may differ.
//!
//! The number itself is read by `kerf-core`'s parser and by nothing else.
//! That parser knows inches and millimetres. Feet and metres, which the
//! sources use for lengths, are read here as twelve inches and a thousand
//! millimetres.

use kerf_core::{Length, ParseLengthError};

/// A unit a source prints a size in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unit {
    /// Inches: `1 1/2 in`.
    Inch,
    /// Feet: `8 ft`.
    Foot,
    /// Millimetres: `38.1 mm`.
    Millimetre,
    /// Metres: `2.4 m`.
    Metre,
}

impl Unit {
    /// Every unit. `mm` stands before `m` only for the reader's ease: no
    /// text ends in both ` mm` and ` m`, since the space is part of each.
    pub(crate) const ALL: [Self; 4] = [Self::Inch, Self::Foot, Self::Millimetre, Self::Metre];

    /// How a value in this unit ends: one space and the unit.
    pub(crate) const fn ending(self) -> &'static str {
        match self {
            Self::Inch => " in",
            Self::Foot => " ft",
            Self::Millimetre => " mm",
            Self::Metre => " m",
        }
    }

    /// The unit of `kerf-core`'s parser that this one is a whole number of,
    /// and that number: a foot is 12 inches, a metre 1,000 millimetres.
    const fn in_parser_units(self) -> (Self, i64) {
        match self {
            Self::Inch => (Self::Inch, 1),
            Self::Foot => (Self::Inch, 12),
            Self::Millimetre => (Self::Millimetre, 1),
            Self::Metre => (Self::Millimetre, 1_000),
        }
    }

    /// Nanometres in one of this unit, or `None` if the product does not
    /// fit, which it always does: the largest is a metre, 10^9 nm.
    fn nm(self) -> Option<i64> {
        let (_, times) = self.in_parser_units();
        let per_parser_unit = if self.is_customary() {
            Length::NM_PER_INCH
        } else {
            Length::NM_PER_MM
        };
        per_parser_unit.checked_mul(times)
    }

    /// Whether this is inches or feet. Sizes in those are kept on the
    /// 1/64 in grid.
    pub(crate) const fn is_customary(self) -> bool {
        matches!(self, Self::Inch | Self::Foot)
    }
}

/// One printed size, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Printed {
    /// The size.
    pub(crate) length: Length,
    /// The unit it is printed in.
    pub(crate) unit: Unit,
    /// Half of one step of the last place it is printed to. `38.1 mm` is
    /// printed to 0.1 mm, so it stands for any size within 0.05 mm of it,
    /// and that is how far it may be from the value it checks. A whole
    /// number is taken as printed to 1, and a fraction to one of its parts:
    /// `13/16 in` to 1/16 in.
    pub(crate) half_step: Length,
}

/// Reads a size as a source prints it: a number in one of the forms
/// `kerf-core` reads, one space, and `in`, `ft`, `mm` or `m`.
///
/// # Errors
///
/// The shared parser's reason, with the text as it was written.
pub(crate) fn read(text: &str) -> Result<Printed, ParseLengthError> {
    let Some(unit) = Unit::ALL
        .into_iter()
        .find(|unit| text.ends_with(unit.ending()))
    else {
        // No unit this module knows, so the shared parser cannot read the
        // text either, and its refusal says why: no unit, or an unknown
        // one.
        return Err(text
            .parse::<Length>()
            .err()
            .unwrap_or_else(|| ParseLengthError::UnknownUnit(text.to_owned())));
    };
    let too_large = || ParseLengthError::TooLarge(text.to_owned());

    let number = text.strip_suffix(unit.ending()).unwrap_or(text);
    let (parser_unit, times) = unit.in_parser_units();
    let length = format!("{number}{}", parser_unit.ending())
        .parse::<Length>()
        .map_err(|error| in_the_words_of(error, text))?;
    let length = length
        .nm()
        .checked_mul(times)
        .map(Length::from_nm)
        .ok_or_else(too_large)?;

    // How many of the last printed place make one unit: 10 for one decimal
    // place, 16 for sixteenths, 1 for a whole number. The parser has read
    // the number, so a decimal has at most 30 places and 10^30 fits.
    let per_unit = if let Some((_, places)) = number.split_once('.') {
        u32::try_from(places.len())
            .ok()
            .and_then(|places| 10_i128.checked_pow(places))
    } else if let Some((_, below)) = number.rsplit_once('/') {
        below.parse::<i128>().ok()
    } else {
        Some(1)
    };
    let half_step = per_unit
        .filter(|per_unit| *per_unit > 0)
        .and_then(|per_unit| per_unit.checked_mul(2))
        .zip(unit.nm())
        .and_then(|(halves_per_unit, nm)| i64::try_from(i128::from(nm) / halves_per_unit).ok())
        .map(Length::from_nm)
        .ok_or_else(too_large)?;

    Ok(Printed {
        length,
        unit,
        half_step,
    })
}

/// The parser's refusal of a size in feet or metres, which it was handed in
/// inches or millimetres, put back in the words that were written.
fn in_the_words_of(error: ParseLengthError, text: &str) -> ParseLengthError {
    let text = text.to_owned();
    match error {
        ParseLengthError::ZeroDenominator(_) => ParseLengthError::ZeroDenominator(text),
        ParseLengthError::NotWholeNanometres(_) => ParseLengthError::NotWholeNanometres(text),
        ParseLengthError::TooLarge(_) => ParseLengthError::TooLarge(text),
        // The unit was put there by this module, so what is left is the
        // number.
        _ => ParseLengthError::BadNumber(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nm(text: &str) -> i64 {
        read(text).unwrap().length.nm()
    }

    fn half_step(text: &str) -> i64 {
        read(text).unwrap().half_step.nm()
    }

    /// One inch is 25,400,000 nm, so a foot is 12 x 25,400,000 =
    /// 304,800,000 nm and 8 ft is 8 x 304,800,000 = 2,438,400,000 nm.
    /// A metre is 1,000 mm = 1,000,000,000 nm, so 2.4 m is 2,400,000,000 nm.
    #[test]
    fn feet_are_twelve_inches_and_metres_a_thousand_millimetres() {
        assert_eq!(nm("1 ft"), 304_800_000);
        assert_eq!(nm("8 ft"), 2_438_400_000);
        assert_eq!(nm("1 m"), 1_000_000_000);
        assert_eq!(nm("2.4 m"), 2_400_000_000);
        assert_eq!(read("8 ft").unwrap().unit, Unit::Foot);
        assert_eq!(read("2.4 m").unwrap().unit, Unit::Metre);
    }

    /// Inches and millimetres are read as `kerf-core` reads them.
    /// 1 1/2 in = 25,400,000 + 12,700,000 = 38,100,000 nm.
    #[test]
    fn inches_and_millimetres_go_straight_to_the_shared_parser() {
        assert_eq!(nm("1 1/2 in"), 38_100_000);
        assert_eq!(nm("38.1 mm"), 38_100_000);
        assert_eq!(read("1 1/2 in").unwrap().unit, Unit::Inch);
        // `305 mm` ends in an m, and is still millimetres, not metres.
        assert_eq!(read("305 mm").unwrap().unit, Unit::Millimetre);
        assert_eq!(nm("305 mm"), 305_000_000);
    }

    /// Half of the last printed place.
    ///
    ///   38.1 mm    printed to 0.1 mm:   1,000,000 / 10 / 2 = 50,000 nm
    ///   18.65 mm   printed to 0.01 mm:  1,000,000 / 100 / 2 = 5,000 nm
    ///   21 mm      printed to 1 mm:     1,000,000 / 2 = 500,000 nm
    ///   0.734 in   printed to 0.001 in: 25,400,000 / 1,000 / 2 = 12,700 nm
    ///   13/16 in   printed to 1/16 in:  25,400,000 / 16 / 2 = 793,750 nm
    ///   1 5/16 in  the same
    ///   2.4 m      printed to 0.1 m:    1,000,000,000 / 10 / 2 = 50,000,000 nm
    ///   8 ft       printed to 1 ft:     304,800,000 / 2 = 152,400,000 nm
    #[test]
    fn a_printed_size_is_good_to_half_of_its_last_place() {
        assert_eq!(half_step("38.1 mm"), 50_000);
        assert_eq!(half_step("18.65 mm"), 5_000);
        assert_eq!(half_step("21 mm"), 500_000);
        assert_eq!(half_step("0.734 in"), 12_700);
        assert_eq!(half_step("13/16 in"), 793_750);
        assert_eq!(half_step("1 5/16 in"), 793_750);
        assert_eq!(half_step("2.4 m"), 50_000_000);
        assert_eq!(half_step("8 ft"), 152_400_000);
        // A trailing zero is a printed place: 235.0 mm is good to 0.05 mm.
        assert_eq!(half_step("235.0 mm"), 50_000);
        // Six places of a millimetre are single nanometres, and half of one
        // is none.
        assert_eq!(half_step("6.400001 mm"), 0);
    }

    /// What the shared parser refuses is refused in its words, with the
    /// text as written and not as it was handed on.
    #[test]
    fn a_refusal_shows_the_text_as_it_was_written() {
        let refused = |text: &str| read(text).unwrap_err();
        assert_eq!(
            refused("eight ft"),
            ParseLengthError::BadNumber("eight ft".to_owned())
        );
        assert_eq!(
            refused("1/0 ft"),
            ParseLengthError::ZeroDenominator("1/0 ft".to_owned())
        );
        // 1,000,000,000 / 3 nm is not a whole number.
        assert_eq!(
            refused("1/3 m"),
            ParseLengthError::NotWholeNanometres("1/3 m".to_owned())
        );
        // The millimetres fit in 64 bits and a thousand times as many do
        // not.
        assert_eq!(
            refused("9223372036854 m"),
            ParseLengthError::TooLarge("9223372036854 m".to_owned())
        );
        assert_eq!(refused("8"), ParseLengthError::MissingUnit("8".to_owned()));
        assert_eq!(
            refused("8 yd"),
            ParseLengthError::UnknownUnit("8 yd".to_owned())
        );
        assert_eq!(
            refused("1-1/2 in"),
            ParseLengthError::BadNumber("1-1/2 in".to_owned())
        );
    }
}
