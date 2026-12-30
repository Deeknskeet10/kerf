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
mod groove;
mod half_lap;
mod housed;
mod housing;
mod loose_tenon;
mod miter;
mod mortise_and_tenon;
mod nuki;
mod pocket_screw;
mod rabbet;
mod round_tenon;
mod sliding_dovetail;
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
    pub use super::groove::Groove;
    pub use super::half_lap::HalfLap;
    pub use super::housed::Housed;
    pub use super::loose_tenon::LooseTenon;
    pub use super::miter::Miter;
    pub use super::mortise_and_tenon::MortiseAndTenon;
    pub use super::nuki::Nuki;
    pub use super::pocket_screw::PocketScrew;
    pub use super::rabbet::Rabbet;
    pub use super::round_tenon::RoundTenon;
    pub use super::sliding_dovetail::SlidingDovetail;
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
