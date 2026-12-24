// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The built-in demo part.
//!
//! Until a project file can be opened (milestone 1), the app and
//! `kerf-cli shot` show one part, and both must show the same one. What that
//! part is, is written here once: a stock by its name in the catalogue, and a
//! length.
//!
//! The section is not written here. It comes from the catalogue, where every
//! stock size has a source (`AGENTS.md`).

use crate::Length;

/// The demo part's stock, by its name in the catalogue.
pub const STOCK: &str = "2x4";

/// The demo part's length from end to end: 24 in.
pub const LENGTH: Length = Length::from_nm(24 * Length::NM_PER_INCH);

#[cfg(test)]
mod tests {
    use super::LENGTH;
    use crate::Length;

    /// 24 x 25,400,000 = 609,600,000 nm, and the same length as the text a
    /// user would type.
    #[test]
    fn the_demo_part_is_24_inches_long() {
        assert_eq!(LENGTH.nm(), 609_600_000);
        assert_eq!("24 in".parse::<Length>(), Ok(LENGTH));
    }
}
