// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A cut on a slant: a pocket for a screw, which a jig drills at about 15
//! degrees to the face (`docs/adr/0022-round-and-slanted-cuts.md`).
//!
//! It is drawn as a band: a straight strip on the plane it slants in, as
//! wide as the hole, its two ends square to its centre line, pushed
//! across by the hole's width. Kerf draws where the pocket goes and how
//! far in it reaches; it does not model the bit's round.
//!
//! # Its corners
//!
//! The heading is given as a run and a rise in whole numbers, so that a
//! kind of joint names its slope without a float. The unit along it is
//! worked out once with a square root, which every platform rounds the
//! same way (a library's `cos` need not). Each corner is the start plus a
//! sum of two terms, so far along the heading and half the width across
//! it, each worked out from the sizes of the run and the rise alone and
//! then given its sign, and the sum is rounded to the nearest whole
//! nanometre, a half going away from zero. Rounding a float is the same
//! either side of zero, so a band whose heading is mirrored in either axis
//! has its corners mirrored to the nanometre: the image of a pocket in a
//! mirrored part is that part's pocket.
//!
//! Nothing else is cut to fit a band exactly, so a corner moved by under
//! a nanometre changes nothing a joint relies on.

use kerf_core::{Axis, Length};

use crate::place::{nearest_nm, nm_f64};
use crate::{Prism, Solid, SolidError};

/// A whole number as a float, for a run or a rise.
fn whole(value: i64) -> f64 {
    nm_f64(Length::from_nm(value))
}

/// `value` with the sign of `sign`, or as it is for a sign of nothing.
fn signed(value: f64, sign: i64) -> f64 {
    if sign < 0 { -value } else { value }
}

/// The corners of a band about `start`, as offsets: from the start's
/// left side, along to the far end, and back on the right side.
fn band_offsets(heading: [i64; 2], length: Length, width: Length) -> Option<[[i64; 2]; 4]> {
    let [run, rise] = heading;
    let (run_size, rise_size) = (whole(run.abs()), whole(rise.abs()));
    let across = run_size.hypot(rise_size);
    if across == 0.0 {
        return None;
    }
    let (long, half) = (nm_f64(length), nm_f64(width) / 2.0);
    // Along the heading: (run, rise) / across. Across it, to the left:
    // (-rise, run) / across.
    let along = [
        signed(long * run_size / across, run),
        signed(long * rise_size / across, rise),
    ];
    let left = [
        signed(half * rise_size / across, -rise),
        signed(half * run_size / across, run),
    ];
    let corner = |far: bool, side: f64| -> Option<[i64; 2]> {
        let mut found = [0_i64; 2];
        for (coordinate, value) in found.iter_mut().enumerate() {
            let reach = if far { along[coordinate] } else { 0.0 };
            *value = nearest_nm(reach + side * left[coordinate])?.nm();
        }
        Some(found)
    };
    Some([
        corner(false, 1.0)?,
        corner(true, 1.0)?,
        corner(true, -1.0)?,
        corner(false, -1.0)?,
    ])
}

/// The corners of a band: a strip `width` across whose centre line runs
/// from `start` for `length` along `heading`, a run and a rise in the
/// outline's two coordinates, its ends square to that line. Each corner
/// is on the nanometre grid by the rule in this module's notes. The two
/// coordinates are those of [`Prism::new`]'s outline. Empty for a heading
/// of nothing either way.
#[must_use]
pub fn band_outline(
    start: [Length; 2],
    heading: [i64; 2],
    length: Length,
    width: Length,
) -> Vec<[Length; 2]> {
    band_offsets(heading, length, width).map_or_else(Vec::new, |offsets| {
        offsets
            .iter()
            .map(|[x, y]| {
                [
                    Length::from_nm(start[0].nm() + x),
                    Length::from_nm(start[1].nm() + y),
                ]
            })
            .collect()
    })
}

/// A band: the outline of [`band_outline`] pushed along `axis` from `from`
/// to `to`.
///
/// # Errors
///
/// Returns an error for a heading of nothing, a band of no length or no
/// width (its outline is then not convex), if `to` is not past `from`, or
/// if a corner is out of reach.
pub fn band(
    axis: Axis,
    start: [Length; 2],
    heading: [i64; 2],
    length: Length,
    width: Length,
    from: Length,
    to: Length,
) -> Result<Solid, SolidError> {
    Ok(Prism::new(axis, band_outline(start, heading, length, width), from, to)?.into())
}
