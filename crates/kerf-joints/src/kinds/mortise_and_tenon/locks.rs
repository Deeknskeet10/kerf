// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What locks a tenon: pegs through it, wedges beside it in a flared
//! mortise, or a tusk through what stands past the far side. Each is a
//! setting of the mortise and tenon; with none set the joint is cut as it
//! always was (the parent module's notes give the sources and the rules).
//!
//! Everything is laid out in the rail's frame, as the rest of the kind
//! is: a place is so far past the shoulder along `n`, and so far along
//! the tenon's width and thickness axes. A slanted side is a prism's
//! outline on the plane of `n` and one other axis, pushed along the third
//! (`docs/adr/0022-round-and-slanted-cuts.md`); its corners are whole
//! nanometres worked out from the sizes alone, not from where the parts
//! stand, so a joint turned or mirrored cuts the same solids.

use kerf_core::{Axis, Direction, Length, Point3};
use kerf_geom::{Extent, Solid, SolidError};

use super::Layout;
use crate::{Accessory, REACH, Site, Size, Source};

/// The pegs through a tenon, as set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Pegs {
    /// How many, in a row across the tenon's width.
    pub count: u32,
    /// Across each peg.
    pub diameter: Length,
    /// From the shoulder to the pegs' centres.
    pub from_shoulder: Length,
    /// How much nearer the shoulder the hole through the tenon is bored
    /// than the holes through the cheeks. Not drawn: the model is the
    /// joint driven home (ADR 0013), with the peg straight.
    pub drawbore: Length,
}

/// The rail-frame point `by` past the shoulder, `along` on the width
/// axis and `through` on the thickness axis.
fn at(layout: &Layout, by: i64, along: i64, through: i64) -> Point3 {
    let n = layout.n;
    let past = if n.positive {
        layout.shoulder.nm() + by
    } else {
        layout.shoulder.nm() - by
    };
    Point3::default()
        .with(n.axis, Length::from_nm(past))
        .with(layout.width_axis, Length::from_nm(along))
        .with(layout.thickness_axis, Length::from_nm(through))
}

/// The low and high sides of `extent` along `axis`.
fn span(extent: Extent, axis: Axis) -> (i64, i64) {
    (extent.min.along(axis).nm(), extent.max.along(axis).nm())
}

/// Where each peg's centre is along the tenon's width: evenly spaced, each
/// in the middle of its share, rounded down to a whole nanometre.
pub(super) fn peg_centres(foot: Extent, layout: &Layout, pegs: &Pegs) -> Vec<i64> {
    let (low, high) = span(foot, layout.width_axis);
    let count = i64::from(pegs.count.max(1));
    (0..count)
        .map(|k| low + ((high - low) * (2 * k + 1)).div_euclid(2 * count))
        .collect()
}

/// A round along the thickness axis, about the line `by` past the shoulder
/// and `along` on the width axis, from `low` to `high` across.
fn peg_round(
    layout: &Layout,
    by: i64,
    along: i64,
    radius: Length,
    (low, high): (i64, i64),
) -> Result<Solid, SolidError> {
    let axis = layout.thickness_axis;
    let centre = at(layout, by, along, 0);
    kerf_geom::round(
        axis,
        [centre.along(axis.next()), centre.along(axis.next().next())],
        radius,
        Length::from_nm(low),
        Length::from_nm(high),
    )
}

/// What the pegs add to a joint: the holes through the tenon (rail frame),
/// the holes through the post (post frame), and the pegs, which sit in the
/// post.
pub(super) struct Pegged {
    pub tenon_holes: Vec<Solid>,
    pub post_holes: Vec<Solid>,
    pub pegs: Vec<Accessory>,
}

/// The pegs of `pegs` through the tenon over `foot`, through the post from
/// face to face.
pub(super) fn pegged(
    site: &Site,
    layout: &Layout,
    foot: Extent,
    pegs: &Pegs,
) -> Result<Pegged, SolidError> {
    let radius = Length::from_nm(pegs.diameter.nm() / 2);
    let through = layout.thickness_axis;
    let (post_low, post_high) = span(layout.post, through);
    let (foot_low, foot_high) = span(foot, through);
    let reach = REACH.nm();
    let by = pegs.from_shoulder.nm();
    let carry = |solid: &Solid| site.stance(0).solid(solid);
    let mut found = Pegged {
        tenon_holes: Vec::new(),
        post_holes: Vec::new(),
        pegs: Vec::new(),
    };
    for along in peg_centres(foot, layout, pegs) {
        found.tenon_holes.push(peg_round(
            layout,
            by,
            along,
            radius,
            (foot_low - reach, foot_high + reach),
        )?);
        found.post_holes.push(carry(&peg_round(
            layout,
            by,
            along,
            radius,
            (post_low - reach, post_high + reach),
        )?)?);
        let long = Length::from_nm(post_high - post_low);
        found.pegs.push(Accessory {
            label: "peg",
            source: Source::Made,
            size: Size::Round {
                diameter: Length::from_nm(2 * radius.nm()),
                length: long,
            },
            within: 1,
            solid: Some(carry(&peg_round(
                layout,
                by,
                along,
                radius,
                (post_low, post_high),
            )?)?),
            out: site.direction_in(0, Direction::minus(through), 1),
            travel: long,
            locks: true,
        });
    }
    Ok(found)
}
