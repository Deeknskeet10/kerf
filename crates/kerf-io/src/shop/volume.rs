// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Volumes of wood, counted exactly in cubic nanometres.

use kerf_core::Length;

use super::Volume;

/// The cubic inches in a board foot: 144.
///
/// This is a unit, not a size of any stock. NIST Handbook 130 (2026
/// edition), IV.B "Uniform Regulation for the Method of Sale of
/// Commodities", section 2.12.1.1, page 123: "Board Foot. – The U.S.
/// customary unit of volume measurement for hardwood lumber. A board foot
/// is the volume of a board 1 ft long, 1 ft wide, and 1 in thick or its
/// equivalent (144 in3 of wood)."
pub const BOARD_FOOT_CUBIC_INCHES: u128 = 144;

/// The cubic nanometres in a cubic inch: 25,400,000 three times over.
const CUBIC_NM_PER_CUBIC_INCH: u128 = {
    // An inch is a whole, positive number of nanometres.
    let inch = Length::NM_PER_INCH as u128;
    inch * inch * inch
};

/// The cubic nanometres in a board foot.
pub const CUBIC_NM_PER_BOARD_FOOT: u128 = BOARD_FOOT_CUBIC_INCHES * CUBIC_NM_PER_CUBIC_INCH;

/// The cubic nanometres in a cubic metre: 10^27.
pub const CUBIC_NM_PER_CUBIC_METRE: u128 = 1_000_000_000_000_000_000_000_000_000;

/// `count` divided by `unit` and multiplied by `scale`, to the nearest
/// whole number, a half going up. No step can overflow: the remainder is
/// less than `unit`, and `unit` times `scale` is far inside a `u128` for
/// every unit here. The quotient's share stops at the most a `u128` holds.
const fn scaled(count: u128, unit: u128, scale: u128) -> u128 {
    let whole = (count / unit).saturating_mul(scale);
    let rest = (count % unit) * scale;
    let (part, left) = (rest / unit, rest % unit);
    // `left` is less than `unit`, so twice it is far inside a `u128`.
    let up = if left * 2 >= unit { 1 } else { 0 };
    whole.saturating_add(part).saturating_add(up)
}

/// A length's count of nanometres, nothing for a length below nothing.
fn nanometres(length: Length) -> u128 {
    u128::try_from(length.nm()).unwrap_or(0)
}

impl Volume {
    /// The volume of a block of these sizes. A size below nothing counts as
    /// nothing, and a volume past the most the count holds stops there.
    #[must_use]
    pub fn of(thickness: Length, width: Length, length: Length) -> Self {
        let cubic_nm = nanometres(thickness)
            .checked_mul(nanometres(width))
            .and_then(|area| area.checked_mul(nanometres(length)))
            .unwrap_or(u128::MAX);
        Self { cubic_nm }
    }

    /// The two volumes together, stopping at the most the count holds
    /// rather than going round to nothing.
    #[must_use]
    pub const fn plus(self, other: Self) -> Self {
        Self {
            cubic_nm: self.cubic_nm.saturating_add(other.cubic_nm),
        }
    }

    /// The volume in hundredths of a board foot, to the nearest, a half
    /// going up: 178 for 1.78 board feet.
    #[must_use]
    pub const fn board_feet_hundredths(self) -> u128 {
        scaled(self.cubic_nm, CUBIC_NM_PER_BOARD_FOOT, 100)
    }

    /// The volume in ten-thousandths of a cubic metre, to the nearest, a
    /// half going up: 42 for 0.0042 m³.
    #[must_use]
    pub const fn cubic_metres_ten_thousandths(self) -> u128 {
        scaled(self.cubic_nm, CUBIC_NM_PER_CUBIC_METRE, 10_000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_board_foot_is_a_board_a_foot_square_and_an_inch_thick() {
        let foot = Length::from_nm(12 * Length::NM_PER_INCH);
        let inch = Length::from_nm(Length::NM_PER_INCH);
        assert_eq!(
            Volume::of(inch, foot, foot).cubic_nm,
            CUBIC_NM_PER_BOARD_FOOT
        );
        assert_eq!(Volume::of(inch, foot, foot).board_feet_hundredths(), 100);
        // 2.54^3 x 144 = 2,359,737,216,000,000,000,000,000 nm^3.
        assert_eq!(CUBIC_NM_PER_BOARD_FOOT, 2_359_737_216_000_000_000_000_000);
    }

    #[test]
    fn exactly_half_a_hundredth_goes_up_and_less_goes_down() {
        // A board foot is 2,359,737,216 x 10^15 nm^3, so a hundredth of
        // one is 23,597,372,160 x 10^12 and half of that 11,798,686,080 x
        // 10^12, a whole number.
        let half = 11_798_686_080 * 10u128.pow(12);
        assert_eq!(Volume { cubic_nm: half }.board_feet_hundredths(), 1);
        assert_eq!(Volume { cubic_nm: half - 1 }.board_feet_hundredths(), 0);
        let one_and_a_half = CUBIC_NM_PER_BOARD_FOOT + half;
        assert_eq!(
            Volume {
                cubic_nm: one_and_a_half
            }
            .board_feet_hundredths(),
            101
        );
        // A ten-thousandth of a cubic metre is 10^23 nm^3; half is 5 x 10^22.
        let half = 5 * 10u128.pow(22);
        assert_eq!(Volume { cubic_nm: half }.cubic_metres_ten_thousandths(), 1);
        assert_eq!(
            Volume { cubic_nm: half - 1 }.cubic_metres_ten_thousandths(),
            0
        );
        assert_eq!(
            Volume {
                cubic_nm: CUBIC_NM_PER_CUBIC_METRE + half
            }
            .cubic_metres_ten_thousandths(),
            10_001
        );
        assert_eq!(Volume::default().board_feet_hundredths(), 0);
    }

    #[test]
    fn adding_stops_at_the_most_rather_than_going_round() {
        let most = Volume {
            cubic_nm: u128::MAX,
        };
        let one = Volume { cubic_nm: 1 };
        assert_eq!(most.plus(one), most);
        assert_eq!(one.plus(one), Volume { cubic_nm: 2 });
        let huge = Length::from_nm(i64::MAX);
        assert_eq!(Volume::of(huge, huge, huge), most);
        assert_eq!(
            Volume::of(Length::from_nm(-5), huge, huge),
            Volume::default()
        );
        // The most there is still counts without a panic: 2^128 is about
        // 3.4028 x 10^38, over 2.3597 x 10^24 a board foot that is about
        // 1.442 x 10^14 board feet.
        let hundredths = most.board_feet_hundredths();
        assert!((14_400_000_000_000_000..14_450_000_000_000_000).contains(&hundredths));
    }
}
