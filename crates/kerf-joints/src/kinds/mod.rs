// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The kinds of joint Kerf has, one module each. [`crate::Registry::builtin`]
//! names them.
//!
//! A kind is added here in two lines, its `mod` and its name in
//! [`named`], and once in the registry. The crate's root takes [`named`]
//! whole, so it needs no line for a new kind.

mod biscuit;
mod box_joint;
mod bridle;
mod butt;
mod case_corner;
mod dado;
mod dovetail;
mod dowel;
mod drop_in_dovetail;
mod fastened;
mod finger_splice;
mod groove;
mod half_lap;
mod housed;
mod housing;
mod kanawa;
mod lapped_splice;
mod loose_tenon;
mod miter;
mod mortise_and_tenon;
mod nuki;
mod pocket_screw;
mod rabbet;
mod round_tenon;
mod scarf;
mod sliding_dovetail;
mod splice;
mod stub_tenon_splice;
mod tongue_and_groove;
mod wedged_half_dovetail;

/// Every kind by the name of its type. The crate's root re-exports this
/// module whole.
pub mod named {
    pub use super::biscuit::Biscuit;
    pub use super::box_joint::BoxJoint;
    pub use super::bridle::Bridle;
    pub use super::butt::Butt;
    pub use super::dado::Dado;
    pub use super::dovetail::Dovetail;
    pub use super::dowel::Dowel;
    pub use super::drop_in_dovetail::DropInDovetail;
    pub use super::finger_splice::FingerSplice;
    pub use super::groove::Groove;
    pub use super::half_lap::HalfLap;
    pub use super::housed::Housed;
    pub use super::kanawa::Kanawa;
    pub use super::lapped_splice::DovetailSplice;
    pub use super::lapped_splice::GooseneckSplice;
    pub use super::loose_tenon::LooseTenon;
    pub use super::miter::Miter;
    pub use super::mortise_and_tenon::MortiseAndTenon;
    pub use super::nuki::Nuki;
    pub use super::pocket_screw::PocketScrew;
    pub use super::rabbet::Rabbet;
    pub use super::round_tenon::RoundTenon;
    pub use super::scarf::Scarf;
    pub use super::sliding_dovetail::SlidingDovetail;
    pub use super::stub_tenon_splice::StubTenonSplice;
    pub use super::tongue_and_groove::TongueAndGroove;
    pub use super::wedged_half_dovetail::WedgedHalfDovetail;
}

use kerf_core::{Joint, Length, Value};

use crate::Case;

/// One sixteenth of an inch, the grid defaults are rounded on
/// (`docs/adr/0012-joints-in-the-document.md`): 1,587,500 nm.
pub(crate) const SIXTEENTH: Length = Length::from_nm(4 * Length::SIXTY_FOURTH_INCH.nm());

/// 3/8 in, the least wood Kerf leaves between a cut and the end of the
/// part it is cut in, along that part's grain, before warning of short
/// grain that can split out: "Unless there's a haunch, set the tenons at
/// least 3/8 in. below the top of the leg" (Fine Woodworking, "Strong
/// Tenons in Skinny Legs", seen as a search result only, as
/// `mortise_and_tenon`'s notes say). The mortise and tenon, the round
/// tenon and the housed joint all use it; the round tenon also behind a
/// blind hole.
pub(crate) const END_WOOD: Length = Length::from_nm(6 * SIXTEENTH.nm());

/// `length` rounded down to a whole sixteenth of an inch. Down, so that a
/// default worked out to stay within a limit stays within it.
pub(crate) const fn down_to_sixteenth(length: Length) -> Length {
    Length::from_nm(length.nm() - length.nm().rem_euclid(SIXTEENTH.nm()))
}

/// `length` rounded up to a whole sixty-fourth of an inch, for a size a
/// refusal or a warning names that is not on the grid: up, so that what
/// it says is needed is at least enough, and printed with no "~".
pub(crate) const fn up_to_sixty_fourth(length: Length) -> Length {
    let step = Length::SIXTY_FOURTH_INCH.nm();
    let left = length.nm().rem_euclid(step);
    if left == 0 {
        length
    } else {
        Length::from_nm(length.nm() - left + step)
    }
}

/// `length` rounded down to a whole sixty-fourth of an inch, for wood a
/// warning says is left: down, so that it never claims more than there
/// is, and printed with no "~".
pub(crate) const fn down_to_sixty_fourth(length: Length) -> Length {
    Length::from_nm(length.nm() - length.nm().rem_euclid(Length::SIXTY_FOURTH_INCH.nm()))
}

/// `length` rounded up to a whole sixteenth of an inch. Up, so that a
/// default worked out to be at least something stays at least that.
pub(crate) const fn up_to_sixteenth(length: Length) -> Length {
    let left = length.nm().rem_euclid(SIXTEENTH.nm());
    if left == 0 {
        length
    } else {
        Length::from_nm(length.nm() - left + SIXTEENTH.nm())
    }
}

/// `length` rounded to the nearest whole sixteenth of an inch, a half
/// going down. For a default that is a share of something, such as half
/// a board, where rounding down would make the shares less even than they
/// need be.
pub(crate) const fn nearest_sixteenth(length: Length) -> Length {
    let step = SIXTEENTH.nm();
    let left = length.nm().rem_euclid(step);
    let down = length.nm() - left;
    if left * 2 > step {
        Length::from_nm(down + step)
    } else {
        Length::from_nm(down)
    }
}

/// How [`along_slope`] rounds to a whole nanometre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "every slope Kerf cuts today rounds to the nearest; the other two are tested \
                  so that a kind that needs one has it"
    )
)]
pub(crate) enum Rounding {
    /// To the nearest, a half going up.
    Nearest,
    /// Down, towards nothing.
    Down,
    /// Up, away from nothing.
    Up,
}

/// So far across a slope of `rise` in `run` over `length`: `length × rise
/// / run`, to a whole nanometre as `rounding` says, worked in 128 bits.
/// `None` for a run of nothing, a length below nothing, or an answer past
/// the reach of a length. The caller says what that means: its kind's
/// usual value when it works out a default, a refusal in `check`, and
/// "Kerf could not build it" in `cut`.
pub(crate) fn along_slope(
    length: Length,
    (rise, run): (u32, u32),
    rounding: Rounding,
) -> Option<Length> {
    if run == 0 || length.nm() < 0 {
        return None;
    }
    // At most 2^63 x 2^32: well within 128 bits, doubled or not.
    let product = i128::from(length.nm()) * i128::from(rise);
    let run = i128::from(run);
    let found = match rounding {
        Rounding::Nearest => (2 * product + run) / (2 * run),
        Rounding::Down => product / run,
        Rounding::Up => (product + run - 1) / run,
    };
    i64::try_from(found).ok().map(Length::from_nm)
}

/// The length the user set for `key`, if a length is set there. A value of
/// the wrong sort is a finding of its own, and is passed over here.
pub(crate) fn set_length(joint: &Joint, key: &str) -> Option<Length> {
    match joint.setting(key)? {
        Value::Length(length) => Some(*length),
        _ => None,
    }
}

/// Whether the user switched `key` on or off, if a yes or no is set there.
pub(crate) fn set_toggle(joint: &Joint, key: &str) -> Option<bool> {
    match joint.setting(key)? {
        Value::Toggle(on) => Some(*on),
        _ => None,
    }
}

/// A case of a kind, from a made-up project the kind's own module builds.
///
/// The projects are fixed data in the source, and each is built by the
/// contract suite on every run, so a failure here is a mistake in that
/// data that the suite shows at once.
pub(crate) fn case(name: &str, document: Result<kerf_core::Document, String>) -> Case {
    #[expect(
        clippy::expect_used,
        reason = "a case is fixed data written in the kind's module, and the contract suite \
                  builds every one on each run: a case that does not build is a mistake in the \
                  source, not a condition a user can reach"
    )]
    let document = document.expect("a made-up case builds");
    Case {
        name: name.to_owned(),
        document,
    }
}

/// A refusal of a kind, as [`case`] builds a case.
pub(crate) fn refusal(
    name: &str,
    document: Result<kerf_core::Document, String>,
    says: &str,
) -> crate::Refusal {
    crate::Refusal {
        case: case(name, document),
        says: says.to_owned(),
    }
}

/// The `about` of a finding about the joint as a whole.
pub(crate) const WHOLE: &str = "";

#[cfg(test)]
mod tests {
    use super::*;

    const MAX: i64 = i64::MAX;

    fn at(nm: i64, slope: (u32, u32), rounding: Rounding) -> Option<i64> {
        along_slope(Length::from_nm(nm), slope, rounding).map(Length::nm)
    }

    /// A run of nothing and a length below nothing have no answer; a length
    /// of nothing goes nowhere across.
    #[test]
    fn a_slope_with_no_run_or_a_negative_length_has_no_answer() {
        for rounding in [Rounding::Nearest, Rounding::Down, Rounding::Up] {
            assert_eq!(at(100, (1, 0), rounding), None);
            assert_eq!(at(0, (0, 0), rounding), None);
            assert_eq!(at(-1, (1, 8), rounding), None);
            assert_eq!(at(0, (1, 8), rounding), Some(0));
            assert_eq!(at(100, (0, 8), rounding), Some(0));
        }
    }

    /// 10 x 1/4 = 2.5, 9 x 1/4 = 2.25 and 11 x 1/4 = 2.75, each way.
    #[test]
    fn each_rounding_rounds_its_own_way() {
        assert_eq!(at(10, (1, 4), Rounding::Nearest), Some(3));
        assert_eq!(at(10, (1, 4), Rounding::Down), Some(2));
        assert_eq!(at(10, (1, 4), Rounding::Up), Some(3));
        assert_eq!(at(9, (1, 4), Rounding::Nearest), Some(2));
        assert_eq!(at(9, (1, 4), Rounding::Down), Some(2));
        assert_eq!(at(9, (1, 4), Rounding::Up), Some(3));
        assert_eq!(at(11, (1, 4), Rounding::Nearest), Some(3));
        assert_eq!(at(11, (1, 4), Rounding::Down), Some(2));
        assert_eq!(at(11, (1, 4), Rounding::Up), Some(3));
        // Whole: every way the same.
        assert_eq!(at(12, (1, 4), Rounding::Nearest), Some(3));
        assert_eq!(at(12, (1, 4), Rounding::Down), Some(3));
        assert_eq!(at(12, (1, 4), Rounding::Up), Some(3));
    }

    /// Near the reach of 64 bits, 2^63 - 1 = 9,223,372,036,854,775,807.
    #[test]
    fn an_answer_past_the_reach_of_a_length_has_none() {
        // A product past 2^63 whose answer is back within it: 2^62 x 3 / 2
        // = 3 x 2^61 = 6,917,529,027,641,081,856.
        assert_eq!(
            at(1 << 62, (3, 2), Rounding::Nearest),
            Some(6_917_529_027_641_081_856)
        );
        // The longest length at one in one is itself, every way.
        for rounding in [Rounding::Nearest, Rounding::Down, Rounding::Up] {
            assert_eq!(at(MAX, (1, 1), rounding), Some(MAX));
            // Just past: (2^63 - 1) x 3 / 2 and x 2.
            assert_eq!(at(MAX, (3, 2), rounding), None);
            assert_eq!(at(MAX, (2, 1), rounding), None);
            assert_eq!(at(MAX, (u32::MAX, 1), rounding), None);
        }
        // (2^63 - 1) / 2 = 2^62 - 1/2: down to 2^62 - 1, up and to the
        // nearest (a half going up) to 2^62.
        assert_eq!(at(MAX, (1, 2), Rounding::Down), Some((1 << 62) - 1));
        assert_eq!(at(MAX, (1, 2), Rounding::Up), Some(1 << 62));
        assert_eq!(at(MAX, (1, 2), Rounding::Nearest), Some(1 << 62));
        // An answer just under the reach, not whole: (2^63 - 1) x (d - 1) /
        // d, d = 2^32 - 1, is 2^63 - 1 less (2^63 - 1) / d. As 2^63 - 1 =
        // 2^31 d + (2^31 - 1), that is 2^31 and (2^31 - 1) / d, a shade
        // under a half: 9,223,372,036,854,775,807 - 2,147,483,648 =
        // 9,223,372,034,707,292,159, less a shade under a half,
        // 9,223,372,034,707,292,158.5000000001. Down to ...158; up, and to
        // the nearest, to ...159.
        let steep = (u32::MAX - 1, u32::MAX);
        assert_eq!(
            at(MAX, steep, Rounding::Down),
            Some(9_223_372_034_707_292_158)
        );
        assert_eq!(
            at(MAX, steep, Rounding::Up),
            Some(9_223_372_034_707_292_159)
        );
        assert_eq!(
            at(MAX, steep, Rounding::Nearest),
            Some(9_223_372_034_707_292_159)
        );
    }
}
