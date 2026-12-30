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
use kerf_geom::{Extent, Prism, Solid, SolidError};

use super::Layout;
use crate::boxes::{face, solid};
use crate::{Accessory, REACH, Site, Size, Source, Void};

/// 1 in, how much longer than the post is thick a peg is cut, so that one
/// end can be pointed to drive it and both sawn off flush once it is home
/// (the parent module's notes). Kerf's own figure.
pub(super) const PEG_ALLOWANCE: Length = Length::from_nm(Length::NM_PER_INCH);

/// 1 in, how much longer than the flare it goes into a tenon's wedge is
/// cut: Caspar's "about 1" longer than the tenon".
pub(super) const WEDGE_ALLOWANCE: Length = Length::from_nm(Length::NM_PER_INCH);

/// 1/8 in, the saw kerf in the tenon's end that a wedge is driven into, and
/// so how much thicker than the flare it fills a wedge is cut at its head:
/// Burton's slot, "typically a heavy 1/8"".
pub(super) const WEDGE_KERF: Length = Length::from_nm(8 * Length::SIXTY_FOURTH_INCH.nm());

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
                length: Length::from_nm(long.nm() + PEG_ALLOWANCE.nm()),
            },
            trimmed: true,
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

/// The flare of a wedged tenon's mortise, as set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Flare {
    /// How far each end wall of the mortise leans: a rise across over a
    /// run along the rail.
    pub slope: (u32, u32),
    /// How far in from the far face the flare starts.
    pub depth: Length,
}

/// So far along a slope of `rise` in `run`: `along * rise / run` to the
/// nearest nanometre, a half going up, a negative `along` taken as nothing
/// and a run of nothing as one. `None` past the reach of a length: a
/// length a document holds, at most 2^36 nm, times a rise of up to 2^32
/// can be.
pub(super) fn across(along: Length, (rise, run): (u32, u32)) -> Option<Length> {
    super::super::along_slope(
        along.max(Length::ZERO),
        (rise, run.max(1)),
        super::super::Rounding::Nearest,
    )
}

/// A prism whose outline lies on the plane of `n` and `on`, at `corners`
/// each so far past the shoulder and so far along `on`, pushed along the
/// third axis from `low` to `high`.
fn prism(
    layout: &Layout,
    on: Axis,
    corners: &[(i64, i64)],
    (low, high): (i64, i64),
) -> Result<Solid, SolidError> {
    let through = Axis::ALL
        .into_iter()
        .find(|axis| *axis != layout.n.axis && *axis != on)
        .unwrap_or(Axis::Z);
    let outline = corners
        .iter()
        .map(|(by, along)| {
            let mut point = at(layout, *by, 0, 0);
            point = point.with(on, Length::from_nm(*along));
            [
                point.along(through.next()),
                point.along(through.next().next()),
            ]
        })
        .collect();
    Ok(Prism::new(
        through,
        outline,
        Length::from_nm(low),
        Length::from_nm(high),
    )?
    .into())
}

/// The axis the wedges spread the tenon along: whichever of its width and
/// thickness runs along the post's grain, so that they press on the end
/// grain at the mortise's ends.
pub(super) fn spread_axis(site: &Site, layout: &Layout) -> Axis {
    let grain = site.grain_in(1, 0);
    if layout.thickness_axis == grain {
        layout.thickness_axis
    } else {
        layout.width_axis
    }
}

/// What the flare adds to a through tenon: the flare at each end of the mortise,
/// along the spread axis from `flare.depth` in from the far face to the far
/// face (rail frame), and the two wedges in the room the flare leaves
/// beside the straight tenon.
pub(super) struct Flared {
    pub flare: Solid,
    pub wedges: Vec<Accessory>,
}

/// How much the flare widens the mortise at each end, at the far face, if
/// a length can say it.
pub(super) fn flare_at_face(flare: &Flare) -> Option<Length> {
    across(flare.depth, flare.slope)
}

/// The flared mortise and the wedges, for a tenon over `foot` whose
/// straight mortise is `mortise` (reached out past the post's faces).
pub(super) fn flared(
    site: &Site,
    layout: &Layout,
    foot: Extent,
    mortise: Extent,
    flare: &Flare,
) -> Result<Flared, SolidError> {
    let on = spread_axis(site, layout);
    let other = if on == layout.width_axis {
        layout.thickness_axis
    } else {
        layout.width_axis
    };
    let (low, high) = span(foot, on);
    let depth = layout.depth.nm();
    let long = flare.depth.nm();
    let start = depth - long;
    let widen = flare_at_face(flare).ok_or(SolidError::TooFar)?.nm();
    // The flare is cut over the straight mortise as a prism of its own,
    // since the two together are not convex. Its sides are carried on, on
    // the same lines, one flare length back inside the mortise, where they
    // stand in by the flare (so they cross the mortise's sides rather than
    // lie on them), and past the far face to twice its length, where they
    // stand out by twice as much: all on whole nanometres.
    let (before, past) = (start - long, start + 2 * long);
    let outline = [
        (before, low + widen),
        (past, low - 2 * widen),
        (past, high + 2 * widen),
        (before, high - widen),
    ];
    let flare_solid = prism(layout, on, &outline, span(mortise, other))?;
    let through = span(foot, other);
    let wedge = |corners: &[(i64, i64)]| prism(layout, on, corners, through);
    let wedges = [
        wedge(&[(start, low), (depth, low), (depth, low - widen)])?,
        wedge(&[(start, high), (depth, high + widen), (depth, high)])?,
    ];
    let width = Length::from_nm(through.1 - through.0);
    // The blank to cut: a kerf thicker at its head than the flare it
    // fills, and longer than the flare to drive it and saw it off.
    let head = Length::from_nm(widen + WEDGE_KERF.nm());
    Ok(Flared {
        flare: site.stance(0).solid(&flare_solid)?,
        wedges: wedges
            .into_iter()
            .map(|solid| Accessory {
                label: "wedge",
                source: Source::Made,
                size: Size::Flat {
                    width: width.max(head),
                    thickness: width.min(head),
                    length: Length::from_nm(flare.depth.nm() + WEDGE_ALLOWANCE.nm()),
                },
                trimmed: true,
                within: 0,
                solid: Some(solid),
                out: layout.n,
                travel: flare.depth,
                locks: true,
            })
            .collect(),
    })
}

/// The wood left between the flared mortise and the post's faces along the
/// spread axis, at the far face: low side, high side. `None` if the flare
/// is past the reach of a length.
pub(super) fn wood_past_flare(
    site: &Site,
    layout: &Layout,
    foot: Extent,
    flare: &Flare,
) -> Option<(Length, Length)> {
    let on = spread_axis(site, layout);
    let widen = flare_at_face(flare)?.nm();
    let low = Direction::minus(on);
    let high = Direction::plus(on);
    let wood = |outward: Direction| {
        Length::from_nm(
            crate::boxes::beyond(face(layout.post, outward), face(foot, outward), outward).nm()
                - widen,
        )
    };
    Some((wood(low), wood(high)))
}

/// A tusk through the tenon past the far side, as set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Tusk {
    /// How fast its sloped edge closes: a rise across over a run along
    /// its length.
    pub taper: (u32, u32),
    /// Across the tenon's thickness.
    pub thickness: Length,
    /// Along the rail, where it leaves the tenon's far edge.
    pub width: Length,
    /// How far inside the far face of the post its mortise starts.
    pub inset: Length,
    /// Driven from the tenon's edge on the low side of its width axis,
    /// towards the high side; otherwise from the high side.
    pub from_low_edge: bool,
}

/// How a tusk lies, worked out from its settings and the tenon's width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TuskLay {
    /// How far it stands past the tenon's far edge, and back past the edge
    /// it is driven from.
    pub tip: Length,
    pub back: Length,
    /// Along the rail at its tip and at its back.
    pub at_tip: Length,
    pub at_back: Length,
    /// Along the rail where it enters the tenon: how far its mortise
    /// reaches past the far face there.
    pub at_entry: Length,
}

/// Two thirds of `width`, to the nearest 1/16 in: how far a tusk stands
/// past each edge of the tenon, after Kumiki.
pub(super) fn stand_past(width: Length) -> Length {
    super::super::nearest_sixteenth(Length::from_nm(width.nm() * 2 / 3))
}

/// The tusk's lay through a tenon `width` wide (a tenon's, within a
/// solid's reach). `None` if a width along it is past the reach of a
/// length, as a taper far steeper than a tusk can have makes it.
pub(super) fn tusk_lay(width: Length, tusk: &Tusk) -> Option<TuskLay> {
    let past = stand_past(width);
    let widening = |by: Length| across(by, tusk.taper).map(Length::nm);
    let plus = |by: Length| {
        tusk.width
            .nm()
            .checked_add(widening(by)?)
            .map(Length::from_nm)
    };
    Some(TuskLay {
        tip: past,
        back: past,
        at_tip: Length::from_nm(tusk.width.nm().checked_sub(widening(past)?)?),
        at_back: plus(Length::from_nm(width.nm() + past.nm()))?,
        at_entry: plus(width)?,
    })
}

/// What a tusk adds: the mortise through the tenon (taken from the tenon),
/// the room inside the post's far face, and the tusk, which sits in the
/// rail.
pub(super) struct Tusked {
    pub hole: Solid,
    pub room: Void,
    pub tusk: Accessory,
}

/// The tusk through a tenon over `foot`.
pub(super) fn tusked(layout: &Layout, foot: Extent, tusk: &Tusk) -> Result<Tusked, SolidError> {
    let on = layout.width_axis;
    let (low, high) = span(foot, on);
    let width = Length::from_nm(high - low);
    let lay = tusk_lay(width, tusk).ok_or(SolidError::TooFar)?;
    // Measured back from the far edge, against the way it is driven.
    let (far, back_sign) = if tusk.from_low_edge {
        (high, -1)
    } else {
        (low, 1)
    };
    let x = |u: i64| far + back_sign * u;
    let (tip_x, back_x) = (x(-lay.tip.nm()), x(width.nm() + lay.back.nm()));
    let f = layout.depth.nm();
    let inside = f - tusk.inset.nm();
    let (t_low, t_high) = span(foot, layout.thickness_axis);
    let thick_low = t_low + (t_high - t_low - tusk.thickness.nm()).div_euclid(2);
    let through = (thick_low, thick_low + tusk.thickness.nm());
    let tusk_solid = prism(
        layout,
        on,
        &[
            (f, tip_x),
            (f + lay.at_tip.nm(), tip_x),
            (f + lay.at_back.nm(), back_x),
            (f, back_x),
        ],
        through,
    )?;
    let hole = prism(
        layout,
        on,
        &[
            (inside, tip_x),
            (f + lay.at_tip.nm(), tip_x),
            (f + lay.at_back.nm(), back_x),
            (inside, back_x),
        ],
        through,
    )?;
    let mut room = Extent {
        min: at(layout, inside, low, through.0),
        max: at(layout, f, high, through.1),
    };
    let (one, other) = (room.min, room.max);
    for axis in Axis::ALL {
        let (a, b) = (one.along(axis), other.along(axis));
        room.min = room.min.with(axis, a.min(b));
        room.max = room.max.with(axis, a.max(b));
    }
    let long = Length::from_nm(lay.tip.nm() + width.nm() + lay.back.nm());
    Ok(Tusked {
        hole,
        room: Void {
            within: 0,
            solid: solid(room)?,
        },
        tusk: Accessory {
            label: "tusk",
            source: Source::Made,
            size: Size::Flat {
                width: lay.at_back,
                thickness: tusk.thickness,
                length: long,
            },
            trimmed: false,
            within: 0,
            solid: Some(tusk_solid),
            out: Direction {
                axis: on,
                positive: !tusk.from_low_edge,
            },
            travel: long,
            locks: true,
        },
    })
}
