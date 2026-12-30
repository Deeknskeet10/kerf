// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The dovetail: two boards at the corner of a box or a drawer, the end of
//! one cut into tails that flare towards its end, the end of the other
//! into pins and sockets that take them.
//!
//! The corner is laid out as `super::case_corner` says, across the stretch
//! where the two boards' widths overlap. Which board carries the tails is
//! a setting: the board whose end meets the other, by default, or the
//! board that runs past it. "Lay out and mark the tails onto the drawer
//! sides" (Gary Rogowski, "Making Hand-Cut Half-Blind Dovetails",
//! Woodcraft, 15 August 2016, read on 28 December 2026 at
//! <https://www.woodcraft.com/blogs/cabinetry-furniture-making/making-hand-cut-half-blind-dovetails>):
//! a drawer's sides carry the tails, so that the front cannot be pulled
//! off them. A drawer drawn with its front between its sides puts the
//! tails on the board that runs past.
//!
//! - Tails on the board that meets: it grows past its end by the other's
//!   thickness, or by that less the lap for a half-blind dovetail, and
//!   keeps its tails there. Each tail is a trapezoid on its face, as wide
//!   as the layout says at its end and narrower by the slope on each side
//!   at its shoulder, and goes right through its thickness. The board that
//!   runs past loses a socket for each tail.
//! - Tails on the board that runs past: its end, over the corner square,
//!   is cut to tails, which flare towards its end and go through its
//!   thickness; the board that meets grows past its end by the other's
//!   thickness and keeps the pins between them. The solids are the same as
//!   the first choice's with the two boards' lengths the other way round.
//!   A half-blind dovetail this way would have to stop the tail board
//!   short of where it is drawn, its cut list length a lap too long, and
//!   is refused: the board with the pins must run past for the lap.
//!
//! A tail cannot be drawn out along its own board: it is wider at its end
//! than at its shoulder. The joint comes apart the one way the tails are
//! straight, along the pin board's length, as far as the tail board is
//! thick. Kumiki's dovetail corner
//! (`kumiki/joints/workshop/corner/profiled_corner_joints.py`, MPL-2.0,
//! read at commit `48d8048`) frees its tails the same way, "out through
//! timber2's end face"; it is one function for the through and the
//! half-blind dovetail, as this is one kind. No code is ported: Kumiki
//! sets each tail by an angle and a narrow width, and Kerf sets the joint
//! by a slope, a count of tails and the widths of the pins.
//!
//! # The slope
//!
//! A slope is a rise across the board over a run along it, as a
//! woodworker sets a bevel: "A 1:6 ratio – that's one unit horizontal with
//! six matching units drawn vertical – lays out as a 9.5 degree angle"
//! (Glen D. Huey, "Dovetail Layout: What Ratio or Degree?", Popular
//! Woodworking, 20 July 2013, read on 28 December 2026 at
//! <https://popularwoodworking.com/editors-blog/dovetail-layout-what-ratio-or-degree>).
//!
//! The usual pair is a convention, not strength. Chris Hedges ("Expert
//! Answers: Proper Angles for Dovetails", Woodcraft, 9 October 2018, read
//! on 28 December 2026 at
//! <https://www.woodcraft.com/blog_entries/expert-answers-proper-angles-for-dovetails>)
//! writes that "9° is recommended for softwoods, while 7° should be used
//! for hardwoods", "1:8 roughly translates to 7° and 1:6 translates
//! roughly as 9°", and that "The fact that router bits and dovetail gauges
//! are made in these angles reinforces the notion"; but that antique work
//! runs "from 7° to 14° (1:4 ratio)" (the page prints 140 for 14°), and
//! that "FPL testing on dovetail joints made at different angles between
//! 7.5° and 17.5° showed no difference in joint strength." So Kerf keeps
//! the convention as its default, 1 in 8 where the tail board's wood is a
//! hardwood and 1 in 6 where it is a softwood, chosen by the species the
//! part is made of (`crate::Seen::wood`), not by how its stock is sold. A
//! panel gets 1 in 6, as a softwood does: the convention gives the steeper
//! slope to the softer wood, and no source gives one for plywood or MDF.
//!
//! Hand-cut dovetails run "between 1:5 and 1:8" (Rogowski, as above), and
//! a dovetail jig cuts them with a 14° bit, about 1 in 4: Rockler's
//! Complete Dovetail Jig comes with "(1) 1/2'' x 14° x 8mm Shank,
//! Carbide-Tipped Router Bit" (Rockler, read on 28 December 2026 at
//! <https://www.rockler.com/rockler-s-complete-dovetail-jig>). A slope
//! from 1 in 4 to 1 in 8 passes without a word; outside that, a note says
//! it is unusual and what is usual, and claims nothing about strength. A
//! slope as steep as one in one or steeper is refused: a tail's sides
//! would lean further than its length.
//!
//! How much the slope takes off each side of a tail over its length is
//! worked out once for the joint, as the tail's length times the rise over
//! the run, to the nearest whole nanometre, a half going up. Every tail's
//! corners, and every socket's, are its end's corners and those moved in
//! by that much: whole nanometres, the same however the pair is turned or
//! mirrored, and the socket's sides on the very lines of the tail's.
//!
//! # The layout
//!
//! The layout is for cutting by hand: a jig sets its own spacing. At the
//! tails' ends, across the joint: a half pin, a tail, a pin, a tail, and
//! so on, a tail, a half pin. The widths set are those at the narrow ends
//! of the pins, which are at the tails' ends; the tails share what is left
//! evenly, to the nanometre and the same read from either edge
//! (`super::case_corner::even_shares`), and where an odd nanometre is left
//! over an even number of tails, it goes to the middle pin. So the layout
//! has no hand, and the mirrored copy keeps every setting
//! (`docs/adr/0017-a-mirrored-copy.md`).
//!
//! - The half pins: "As a rule of thumb, leave at least 1⁄4" of width at
//!   the narrowest part of a half pin for joint strength" (Andy Rae,
//!   "Expert Answers: Dovetail Anatomy 101", Woodcraft, 17 June 2020, read
//!   on 28 December 2026 at
//!   <https://www.woodcraft.com/blogs/magazine/dovetail-anatomy-101>).
//!   Worked out as half the tail board's thickness to the nearest 1/16 in,
//!   and never under 1/4 in; set under 1/4 in, it is warned about. The
//!   half is Kerf's own choice.
//! - The pins: worked out as a third of the tail board's thickness to the
//!   nearest 1/16 in, never under 1/8 in: 1/4 in in 3/4 in stock. The third
//!   is Kerf's own choice. Fine Woodworking's "Laying Out Dovetails" gives
//!   a range for pins, but its page refused to be read, so it is not
//!   quoted.
//! - The tails: "The size of the tails is generally two to three times the
//!   size of the pins" (Rogowski, as above), and Ken Burton spaces a drawer
//!   of 7/16 in sides evenly: "Dividing the width into four spaces gave me
//!   five pins. Two half pins at the outside and three full pins in
//!   between", across 8 in ("Dovetailed Drawers", Woodcraft, 13 October
//!   2023, read on 28 December 2026 at
//!   <https://www.woodcraft.com/blogs/cabinetry-furniture-making/dovetailed-drawers>),
//!   tails 2 in apart. The count worked out is the nearest, a half going
//!   down and at least one, to the width less the half pins, plus one pin,
//!   over a pitch of 2 in, or of the tail board's thickness and a pin where
//!   that is more. Taking Burton's one drawer as the pitch for every board
//!   is Kerf's own reading. A 3/4 in board 6 in wide gets three tails, each
//!   with its pins at their wide ends about three times as wide as a pin.
//!
//! # Half-blind
//!
//! A half-blind dovetail's sockets stop short of the pin board's outer
//! face by the lap, so that the tails do not show on it, as on a drawer
//! front. The tails are as long as the pin board is thick less the lap,
//! and the tail board grows by that. Rogowski marks the tails' length "at
//! about three-quarters of its full thickness" of the drawer front (as
//! above), so the lap worked out is what is left of the pin board's
//! thickness past three quarters of it, rounded down to 1/16 in: 3/16 in
//! in a 3/4 in front.
//!
//! # Not done
//!
//! A half tail at one edge, as some drawers have at the bottom. A warning
//! for dovetails in MDF or for solid wood dovetailed to plywood: forums say
//! they are weak, but no published source could be read to quote.

use kerf_core::{Axis, Direction, Joint, Length, PartId, Point3, Setting, SpeciesKind, Value};
use kerf_geom::{Extent, Prism, Solid, SolidError};

use crate::boxes::{reach_out, solid};
use crate::made_up::{inches_64, stock};
use crate::{
    Case, Choice, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind,
    PartCut, Piece, REACH, Refusal, Resolved, Says, Site, Step, Values, Variant, says,
};

use super::case_corner::{Board, Corner, corner, even_shares, flat, of_wood, turned};
use super::{
    Rounding, SIXTEENTH, case, down_to_sixteenth, nearest_sixteenth, refusal, set_length,
    set_toggle,
};

/// What the dovetail is called in its refusals, and what its ends are cut
/// into.
const WORDS: (&str, &str) = ("dovetail", "tails and pins");

/// The dovetail.
#[derive(Debug, Clone, Copy, Default)]
pub struct Dovetail;

/// The keys of the parameters. They never change once a released Kerf has
/// written them.
const SLOPE: &str = "slope";
const TAILS: &str = "tails";
const PIN: &str = "pin-width";
const HALF_PIN: &str = "half-pin-width";
const HALF_BLIND: &str = "half-blind";
const LAP: &str = "lap";
const TAILS_ON: &str = "tails-on";
const MEETS: &str = "meets";
const MET: &str = "met";

const TAILS_ON_CHOICES: &[Choice] = &[
    Choice {
        key: MEETS,
        label: "On the board whose end meets",
    },
    Choice {
        key: MET,
        label: "On the board that runs past",
    },
];

const PARAMS: &[Param] = &[
    Param {
        key: TAILS_ON,
        label: "Tails on",
        help: "Which board is cut to tails: the board whose end meets the other, or the board \
               that runs past it. The other is cut to pins. A drawer's sides carry the tails, \
               so that the front cannot be pulled off them.",
        group: "",
        kind: ParamKind::Choice(TAILS_ON_CHOICES),
        only_where_it_applies: false,
    },
    Param {
        key: SLOPE,
        label: "Slope",
        help: "How steeply the tails flare: across the board for so far along it. By \
               convention 1 in 6 in softwood and 1 in 8 in hardwood, which are the angles \
               gauges and bits are made in; tests have found no difference in strength between \
               them. 1 in 5 to 1 in 8 by hand, about 1 in 4 from a jig's 14 degree bit.",
        group: "",
        kind: ParamKind::Slope,
        only_where_it_applies: false,
    },
    Param {
        key: TAILS,
        label: "Tails",
        help: "How many tails across the joint. Each is usually two or three times as wide as \
               a pin.",
        group: "",
        kind: ParamKind::Count,
        only_where_it_applies: false,
    },
    Param {
        key: PIN,
        label: "Pin width",
        help: "How wide each pin between two tails is at its narrow end.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: HALF_PIN,
        label: "Half pin width",
        help: "How wide the half pins at the two edges are at their narrow ends. Leave at least \
               1/4 in: a dovetailed corner fails at its edges.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: HALF_BLIND,
        label: "Half-blind",
        help: "Stop the sockets short of the outer face of the board with the pins, so that the \
               tails do not show there, as on a drawer front.",
        group: "",
        kind: ParamKind::Toggle,
        only_where_it_applies: false,
    },
    Param {
        key: LAP,
        label: "Lap",
        help: "How much of the board with the pins is left whole over the tails' ends, on its \
               outer face. A quarter of its thickness is usual.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
];

/// 1/4 in, the least a half pin should be (Andy Rae).
const QUARTER: Length = Length::from_nm(4 * SIXTEENTH.nm());

/// 1/8 in, the least a pin is worked out at.
const EIGHTH: Length = Length::from_nm(2 * SIXTEENTH.nm());

/// 2 in, the pitch of the tails worked out (Burton's drawer).
const PITCH: Length = Length::from_nm(32 * SIXTEENTH.nm());

/// The joint as its values lay it out.
struct Layout {
    /// Which part carries the tails: 0 the one that meets.
    tails_on: usize,
    /// How long the tails are, from the shoulder.
    long: i64,
    /// How much the slope takes off each side of a tail over that.
    flare: i64,
    /// Each tail's two sides at its end, along the joint.
    tails: Vec<(i64, i64)>,
}

/// Which part carries the tails, by the setting.
fn tails_on(values: &Values) -> usize {
    usize::from(values.choice(TAILS_ON) == Some(MET))
}

/// The thicknesses of the tail board and the pin board.
const fn boards(corner: &Corner, tails_on: usize) -> (Length, Length) {
    if tails_on == 0 {
        (corner.thickness(), corner.depth())
    } else {
        (corner.depth(), corner.thickness())
    }
}

/// What the values come to, or why they cannot be cut: the words of the
/// finding and the parameter it is about.
fn layout(
    corner: &Corner,
    values: &Values,
    parts: [PartId; 2],
) -> Result<Layout, (Says, &'static str)> {
    let (rise, run) = values.slope(SLOPE).unwrap_or((1, 6));
    let count = values.count(TAILS).unwrap_or(0);
    let pin = values.length(PIN).unwrap_or(Length::ZERO);
    let half = values.length(HALF_PIN).unwrap_or(Length::ZERO);
    let on = tails_on(values);
    let half_blind = values.toggle(HALF_BLIND) == Some(true);
    if half_blind && on == 1 {
        let [one, other] = parts;
        return Err((
            says![
                "For a half-blind dovetail the board with the pins runs past the end of the \
                 board with the tails, to cover it with the lap. Here ",
                other,
                ", with the tails, runs past ",
                one,
                ": draw ",
                one,
                " running past the end of ",
                other,
                ", and keep the tails on the board whose end meets."
            ],
            TAILS_ON,
        ));
    }
    if rise >= run {
        return Err((
            says![format!(
                "A slope of {rise} in {run} is as steep as one in one or steeper: the tails \
                 would be all flare."
            )],
            SLOPE,
        ));
    }
    if count == 0 {
        return Err((says!["A dovetail needs at least one tail."], TAILS));
    }
    if !half.is_positive() {
        return Err((
            says!["The half pins at the edges must be wider than nothing."],
            HALF_PIN,
        ));
    }
    if count > 1 && !pin.is_positive() {
        return Err((
            says!["The pins between the tails must be wider than nothing at their narrow ends."],
            PIN,
        ));
    }
    let (_, pins) = boards(corner, on);
    let long = if half_blind {
        let lap = values.length(LAP).unwrap_or(Length::ZERO);
        if !lap.is_positive() || lap >= pins {
            return Err((
                says![
                    "The lap must be more than nothing and less than the ",
                    pins,
                    " the board with the pins is thick."
                ],
                LAP,
            ));
        }
        pins.nm() - lap.nm()
    } else {
        pins.nm()
    };
    // Not `None`: a slope gentler than one in one, as checked above, flares
    // a tail by less than its length. Refused in the slope's words if it
    // were.
    let Some(flare) =
        super::along_slope(Length::from_nm(long), (rise, run), Rounding::Nearest).map(Length::nm)
    else {
        return Err((
            says![format!(
                "A slope of {rise} in {run} is as steep as one in one or steeper: the tails \
                 would be all flare."
            )],
            SLOPE,
        ));
    };
    let between = i64::from(count) - 1;
    let rest = corner.width().nm() - 2 * half.nm() - between * pin.nm();
    let tails = usize::try_from(count).unwrap_or(usize::MAX);
    if rest < i64::from(count) {
        return Err((
            says![format!(
                "There is no room for {count} tails between the half pins and the pins: make \
                 fewer tails, or narrower pins."
            )],
            TAILS,
        ));
    }
    // The tails share what is left; an odd nanometre over an even count
    // goes to the middle pin.
    let (widths, middle_pin) = match even_shares(rest, tails) {
        Some(widths) => (widths, 0),
        None => (even_shares(rest - 1, tails).unwrap_or_default(), 1),
    };
    let narrowest = widths.iter().copied().min().unwrap_or(0);
    if narrowest <= 2 * flare {
        return Err((
            says![
                "The tails come out ",
                Length::from_nm(narrowest),
                " wide at their ends, and the slope takes ",
                Length::from_nm(2 * flare),
                " off them by the shoulder: make fewer tails, narrower pins or a gentler slope."
            ],
            TAILS,
        ));
    }
    let mut found = Vec::with_capacity(tails);
    let mut at = corner.from.nm() + half.nm();
    for (place, width) in widths.iter().enumerate() {
        found.push((at, at + width));
        at += width;
        if place + 1 < tails {
            at += pin.nm();
            if place + 1 == tails / 2 {
                at += middle_pin;
            }
        }
    }
    Ok(Layout {
        tails_on: on,
        long,
        flare,
        tails: found,
    })
}

/// The tails' own frame, in the first part's frame: the tails run along
/// `l` from their shoulders at `base` to their ends, across `t`, and go
/// through their board along `p`, from `low` to `high`.
struct Lay {
    l: Direction,
    base: i64,
    t: Axis,
    p: Axis,
    low: i64,
    high: i64,
}

impl Lay {
    fn of(corner: &Corner, tails_on: usize) -> Self {
        let span =
            |one: Length, other: Length| (one.nm().min(other.nm()), one.nm().max(other.nm()));
        if tails_on == 0 {
            let (low, high) = span(corner.inner, corner.outer);
            Self {
                l: corner.n,
                base: corner.shoulder.nm(),
                t: corner.t,
                p: corner.towards.axis,
                low,
                high,
            }
        } else {
            let (low, high) = span(corner.shoulder, corner.far);
            Self {
                l: corner.towards,
                base: corner.inner.nm(),
                t: corner.t,
                p: corner.n.axis,
                low,
                high,
            }
        }
    }

    /// The point `by` past the shoulders, `across` along `t` and at `at`
    /// along `p`.
    fn point(&self, by: i64, across: i64, at: i64) -> Point3 {
        let along = if self.l.positive {
            self.base + by
        } else {
            self.base - by
        };
        Point3::default()
            .with(self.l.axis, Length::from_nm(along))
            .with(self.t, Length::from_nm(across))
            .with(self.p, Length::from_nm(at))
    }

    /// A prism through the board from `low` to `high` along `p`, of the
    /// outline at `corners`, each `by` past the shoulders and `across`.
    fn prism(&self, corners: &[(i64, i64)], low: i64, high: i64) -> Result<Solid, SolidError> {
        let outline = corners
            .iter()
            .map(|(by, across)| {
                let point = self.point(*by, *across, 0);
                [
                    point.along(self.p.next()),
                    point.along(self.p.next().next()),
                ]
            })
            .collect();
        Ok(Prism::new(self.p, outline, Length::from_nm(low), Length::from_nm(high))?.into())
    }

    /// The box from `by` to `to` past the shoulders, `from` to `until`
    /// across, and `low` to `high` through.
    fn extent(
        &self,
        (by, to): (i64, i64),
        (from, until): (i64, i64),
        (low, high): (i64, i64),
    ) -> Extent {
        let (one, other) = (self.point(by, from, low), self.point(to, until, high));
        let mut found = Extent { min: one, max: one };
        for axis in Axis::ALL {
            let (a, b) = (one.along(axis), other.along(axis));
            found.min = found.min.with(axis, a.min(b));
            found.max = found.max.with(axis, a.max(b));
        }
        found
    }
}

/// A tail from `a` to `b` across at its end, its sides carried on past
/// both its ends, cut off by `bounds`: by along the tails, through along
/// `p`, and the joint's whole width across.
fn flared(
    lay: &Lay,
    corner: &Corner,
    laid: &Layout,
    (a, b): (i64, i64),
    by: (i64, i64),
    through: (i64, i64),
) -> Result<Solid, SolidError> {
    let (long, flare) = (laid.long, laid.flare);
    // Far enough across to reach past the whole of the joint.
    let span = corner.width().nm() + 4 * flare + long;
    let (low, high) = through;
    let left = lay.prism(
        &[
            (-long, a + 2 * flare),
            (2 * long, a - flare),
            (2 * long, a - flare + span),
            (-long, a + 2 * flare + span),
        ],
        low,
        high,
    )?;
    let right = lay.prism(
        &[
            (-long, b - 2 * flare),
            (-long, b - 2 * flare - span),
            (2 * long, b + flare - span),
            (2 * long, b + flare),
        ],
        low,
        high,
    )?;
    let bounds = solid(lay.extent(
        by,
        (corner.from.nm() - span, corner.to.nm() + span),
        through,
    ))?;
    Ok(Solid::Intersection(vec![left, right, bounds]))
}

/// What the joint does to its two parts, each in its own frame: what the
/// first keeps past its end, and what the second loses.
fn pieces(
    site: &Site,
    corner: &Corner,
    laid: &Layout,
    through: bool,
) -> Result<(Vec<Piece>, Vec<Piece>), SolidError> {
    let lay = Lay::of(corner, laid.tails_on);
    let reach = REACH.nm();
    let long = laid.long;
    let mut kept = Vec::new();
    let mut lost = Vec::new();
    if laid.tails_on == 0 {
        // The sockets run out through the pin board's end, the tail
        // board's outer face, and are cut past it; they stop at its inner
        // face, inside the pin board.
        let (low, high) = if corner.towards.positive {
            (lay.low, lay.high + reach)
        } else {
            (lay.low - reach, lay.high)
        };
        // Past the pin board's inner face, and past its outer face for a
        // through dovetail; to the tails' ends for a half-blind one.
        let end = if through { long + reach } else { long };
        for &(a, b) in &laid.tails {
            let flare = laid.flare;
            kept.push(Piece {
                label: "tail",
                solid: lay.prism(
                    &[(0, a + flare), (long, a), (long, b), (0, b - flare)],
                    lay.low,
                    lay.high,
                )?,
            });
            let socket = flared(&lay, corner, laid, (a, b), (-reach, end), (low, high))?;
            lost.push(Piece {
                label: "socket",
                solid: site.stance(0).solid(&socket)?,
            });
        }
    } else {
        // The board that meets keeps the pins: the corner square less the
        // tails, carried on past it on every side.
        let tails: Vec<Solid> = laid
            .tails
            .iter()
            .map(|&tail| {
                flared(
                    &lay,
                    corner,
                    laid,
                    tail,
                    (-2 * reach, long + 2 * reach),
                    (lay.low - 2 * reach, lay.high + 2 * reach),
                )
            })
            .collect::<Result<_, _>>()?;
        let square = lay.extent(
            (0, long),
            (corner.from.nm(), corner.to.nm()),
            (lay.low, lay.high),
        );
        kept.push(Piece {
            label: "pins",
            solid: Solid::Difference(Box::new(solid(square)?), tails.clone()),
        });
        // The board that runs past loses the same, cut past its faces, its
        // end and its edges where they are open.
        let cut = reach_out(site.carry(square, 0, 1), site.own_box(1));
        let carried: Vec<Solid> = tails
            .iter()
            .map(|tail| site.stance(0).solid(tail))
            .collect::<Result<_, _>>()?;
        lost.push(Piece {
            label: "pin sockets",
            solid: Solid::Difference(Box::new(solid(cut)?), carried),
        });
    }
    Ok((kept, lost))
}

/// The slope worked out for a tail board of `wood`: 1 in 8 in a hardwood,
/// 1 in 6 in a softwood or a panel.
pub(crate) const fn default_slope(wood: SpeciesKind) -> (u32, u32) {
    match wood {
        SpeciesKind::Hardwood => (1, 8),
        SpeciesKind::Softwood | SpeciesKind::Panel => (1, 6),
    }
}

impl JointKind for Dovetail {
    fn key(&self) -> &'static str {
        "dovetail"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Through dovetail"
    }

    fn about(&self) -> &'static str {
        "Tails flaring towards one board's end, held in sockets in the other's: the corner of \
         a drawer or a chest, which nothing but its shape holds against a pull. The tails go \
         on the board whose end meets the other, or on the board that runs past it; a \
         drawer's sides carry them. Both show at the corner. Laid out for cutting by hand: a \
         jig sets its own spacing."
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        corner(site, WORDS).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        let Ok(corner) = corner(site, WORDS) else {
            return Values::default();
        };
        let on_choice = match joint.setting(TAILS_ON) {
            Some(Value::Choice(choice)) => choice.clone(),
            _ => MEETS.to_owned(),
        };
        let on = usize::from(on_choice == MET);
        let (thick, pins) = boards(&corner, on);
        let slope = match joint.setting(SLOPE) {
            Some(Value::Slope { rise, run }) => (*rise, *run),
            _ => default_slope(site.parts[on].wood),
        };
        let half_default = nearest_sixteenth(Length::from_nm(thick.nm() / 2)).max(QUARTER);
        let half = set_length(joint, HALF_PIN).unwrap_or(half_default);
        let pin_default = nearest_sixteenth(Length::from_nm(thick.nm() / 3)).max(EIGHTH);
        let pin = set_length(joint, PIN).unwrap_or(pin_default);
        let room = i128::from(corner.width().nm() - 2 * half.nm() + pin.nm());
        let tails_default = {
            let pitch = i128::from(PITCH.nm().max(thick.nm() + pin.nm()));
            if room <= 0 {
                1
            } else {
                // The nearest count, a half going down.
                u32::try_from((2 * room + pitch - 1) / (2 * pitch))
                    .unwrap_or(1)
                    .max(1)
            }
        };
        // As many as fit with an 1/8 in tail between pins.
        let tails_most = u32::try_from(room / i128::from(pin.nm() + EIGHTH.nm()).max(1))
            .unwrap_or(1)
            .max(tails_default);
        let tails = match joint.setting(TAILS) {
            Some(Value::Count(count)) => *count,
            _ => tails_default,
        };
        let half_blind = set_toggle(joint, HALF_BLIND).unwrap_or(false);
        let lap_default =
            Length::from_nm(pins.nm() - down_to_sixteenth(Length::from_nm(pins.nm() * 3 / 4)).nm())
                .max(SIXTEENTH);
        let lap = set_length(joint, LAP).unwrap_or(lap_default);
        let below = |length: Length| Length::from_nm(length.nm() - Length::SIXTY_FOURTH_INCH.nm());
        Values(vec![
            Resolved {
                key: TAILS_ON,
                value: Value::Choice(on_choice),
                set: joint.setting(TAILS_ON).is_some(),
                limits: Limits::None,
                applies: true,
            },
            Resolved {
                key: SLOPE,
                value: Value::Slope {
                    rise: slope.0,
                    run: slope.1,
                },
                set: joint.setting(SLOPE).is_some(),
                limits: Limits::None,
                applies: true,
            },
            Resolved {
                key: TAILS,
                value: Value::Count(tails),
                set: joint.setting(TAILS).is_some(),
                limits: Limits::Count {
                    least: 1,
                    most: tails_most,
                },
                applies: true,
            },
            Resolved {
                key: PIN,
                value: Value::Length(pin),
                set: set_length(joint, PIN).is_some(),
                limits: Limits::Length {
                    least: SIXTEENTH,
                    most: thick.max(SIXTEENTH),
                },
                applies: tails > 1,
            },
            Resolved {
                key: HALF_PIN,
                value: Value::Length(half),
                set: set_length(joint, HALF_PIN).is_some(),
                limits: Limits::Length {
                    least: SIXTEENTH,
                    most: Length::from_nm(corner.width().nm() / 2).max(SIXTEENTH),
                },
                applies: true,
            },
            Resolved {
                key: HALF_BLIND,
                value: Value::Toggle(half_blind),
                set: set_toggle(joint, HALF_BLIND).is_some(),
                limits: Limits::None,
                applies: true,
            },
            Resolved {
                key: LAP,
                value: Value::Length(lap),
                set: set_length(joint, LAP).is_some(),
                limits: Limits::Length {
                    least: SIXTEENTH.min(below(pins)),
                    most: below(pins).max(SIXTEENTH.min(below(pins))),
                },
                applies: half_blind,
            },
        ])
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let Ok(corner) = corner(site, WORDS) else {
            return Vec::new();
        };
        let parts = [site.parts[0].part, site.parts[1].part];
        if let Err((says, about)) = layout(&corner, values, parts) {
            return vec![Finding {
                level: Level::Wrong,
                says,
                about,
            }];
        }
        let mut findings = Vec::new();
        let (rise, run) = values.slope(SLOPE).unwrap_or((1, 6));
        if u64::from(rise) * 4 > u64::from(run) || u64::from(rise) * 8 < u64::from(run) {
            findings.push(Finding {
                level: Level::Note,
                says: says![format!(
                    "A slope of {rise} in {run} is unusual: dovetails cut by hand run from 1 in \
                     5 to 1 in 8, and a dovetail jig's 14 degree bit cuts about 1 in 4."
                )],
                about: SLOPE,
            });
        }
        let half = values.length(HALF_PIN).unwrap_or(Length::ZERO);
        if half < QUARTER {
            findings.push(Finding {
                level: Level::Warning,
                says: says![
                    "The half pins are ",
                    half,
                    " wide at their narrow ends, less than the 1/4\" the edges of a dovetailed \
                     corner need: that is where it fails."
                ],
                about: HALF_PIN,
            });
        }
        findings
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let corner = corner(site, WORDS)?;
        let parts = [site.parts[0].part, site.parts[1].part];
        let laid = layout(&corner, values, parts).map_err(|(says, _)| says)?;
        let through = values.toggle(HALF_BLIND) != Some(true);
        let fault = |_| says!["Kerf could not build the dovetail. Please report it."];
        let (kept, lost) = pieces(site, &corner, &laid, through).map_err(fault)?;
        let (grows, step) = if laid.tails_on == 0 {
            (
                Length::from_nm(laid.long),
                Step {
                    moves: 0,
                    along: corner.towards,
                    travel: corner.thickness(),
                },
            )
        } else {
            (
                corner.depth(),
                Step {
                    moves: 0,
                    along: corner.n.reversed(),
                    travel: corner.depth(),
                },
            )
        };
        Ok(JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face: corner.end(),
                        by: grows,
                        keeps: kept,
                    }],
                    removes: Vec::new(),
                },
                PartCut {
                    grows: Vec::new(),
                    removes: lost,
                },
            ],
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![step],
        })
    }

    fn cases(&self) -> Vec<Case> {
        cases(self)
    }

    fn refusals(&self) -> Vec<Refusal> {
        refusals(self)
    }

    fn variants(&self) -> Vec<Variant> {
        vec![Variant {
            name: "Half-blind dovetail",
            about: "Dovetails whose sockets stop short of the outer face of the board with the \
                    pins, so that the tails show only on the other: the front of a drawer, \
                    whose sides carry the tails. The front runs past the ends of the sides.",
            settings: vec![Setting::new(HALF_BLIND, Value::Toggle(true))],
            case: 1,
        }]
    }
}

fn set(key: &str, value: Value) -> Setting {
    Setting::new(key, value)
}

/// The made-up joints of this kind. The first is its picture, and the
/// second the half-blind entry's: short boards, so that the joint fills
/// them. The tail board is the Side and the pin board the Front, Back or
/// Front.
fn cases(kind: &Dovetail) -> Vec<Case> {
    let board = stock("drawer-board", inches_64(384), inches_64(48));
    let half_side = stock("drawer-side", inches_64(384), inches_64(32));
    let thin = stock("thin", inches_64(128), inches_64(16));
    let heavy = stock("heavy", inches_64(768), inches_64(128));
    let odd = stock("odd", inches_64(383), inches_64(47));
    let back = stock("drawer-back", inches_64(288), inches_64(32));
    let low_side = stock("low-side", inches_64(320), inches_64(32));
    let tall = stock("tall-front", inches_64(448), inches_64(48));
    let side = |stock, length| Board::new("Side", stock, length);
    let front = |stock, length| Board::new("Front", stock, length);
    let half_blind = || set(HALF_BLIND, Value::Toggle(true));
    let on_the_side = || set(TAILS_ON, Value::Choice(MET.to_owned()));
    let drawer = |settings| turned(kind, [side(&board, 384), front(&board, 384)], settings);
    let long = |settings| turned(kind, [side(&board, 1280), front(&board, 768)], settings);
    vec![
        case(
            "a drawer corner of 3/4 in boards, through, defaults",
            drawer(Vec::new()),
        ),
        case(
            "a drawer corner of 3/4 in boards, half-blind",
            drawer(vec![half_blind()]),
        ),
        case(
            "a 1/2 in drawer side into a 3/4 in front, half-blind",
            turned(
                kind,
                [side(&half_side, 1024), front(&board, 1280)],
                vec![half_blind()],
            ),
        ),
        case(
            "the tails on the side, which runs past the front",
            turned(
                kind,
                [front(&board, 384), side(&board, 384)],
                vec![on_the_side()],
            ),
        ),
        case(
            "thin softwood boards, four tails",
            of_wood(
                turned(
                    kind,
                    [side(&thin, 512), front(&thin, 384)],
                    vec![set(TAILS, Value::Count(4))],
                ),
                SpeciesKind::Softwood,
            ),
        ),
        case(
            "a chest of heavy boards",
            turned(kind, [side(&heavy, 2560), front(&heavy, 1920)], Vec::new()),
        ),
        case(
            "odd sizes, half-blind",
            turned(
                kind,
                [side(&odd, 1279), front(&odd, 767)],
                vec![half_blind()],
            ),
        ),
        case(
            "softwood boards, one in six",
            of_wood(long(Vec::new()), SpeciesKind::Softwood),
        ),
        case(
            "plywood boards, one in six",
            of_wood(long(Vec::new()), SpeciesKind::Panel),
        ),
        case("one tail", long(vec![set(TAILS, Value::Count(1))])),
        case(
            "six tails, an odd nanometre to the middle pin",
            turned(
                kind,
                [side(&odd, 1279), front(&odd, 767)],
                vec![set(TAILS, Value::Count(6))],
            ),
        ),
        case(
            "a jig's slope, one in four",
            long(vec![set(SLOPE, Value::Slope { rise: 1, run: 4 })]),
        ),
        case(
            "an unusual slope, one in three",
            long(vec![set(SLOPE, Value::Slope { rise: 1, run: 3 })]),
        ),
        case(
            "the thinnest lap, 1/16 in",
            long(vec![half_blind(), set(LAP, Value::Length(inches_64(4)))]),
        ),
        case(
            "the thickest lap, 1/64 in short of the tail board's end",
            long(vec![half_blind(), set(LAP, Value::Length(inches_64(47)))]),
        ),
        case(
            "a narrower back between the sides, above the bottom, the tails on the side",
            turned(
                kind,
                [
                    Board::new("Back", &back, 1024).lifted(32),
                    side(&low_side, 768),
                ],
                vec![on_the_side()],
            ),
        ),
        case(
            "a front taller than the side, standing past both its edges",
            turned(
                kind,
                [side(&half_side, 1024), front(&tall, 768).lifted(-32)],
                Vec::new(),
            ),
        ),
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &Dovetail) -> Vec<Refusal> {
    let board = stock("drawer-board", inches_64(384), inches_64(48));
    let side = |length| Board::new("Side", &board, length);
    let front = |length| Board::new("Front", &board, length);
    let with = |settings| turned(kind, [side(1280), front(768)], settings);
    vec![
        refusal(
            "a frame laid flat",
            flat(kind, &board),
            "Rail and Stile meet across their widths, as in a frame laid flat. A dovetail's \
             tails and pins run through the boards' thickness, as at the corner of a box: \
             stand both on edge, or choose a miter or a half lap.",
        ),
        refusal(
            "a front only as long as the side is thick",
            turned(kind, [side(1280), front(48)], Vec::new()),
            "Front is only as long as Side is thick, so the joint would cut it into loose \
             pieces. Make Front longer.",
        ),
        refusal(
            "no tails",
            with(vec![set(TAILS, Value::Count(0))]),
            "A dovetail needs at least one tail.",
        ),
        refusal(
            "pins too wide to leave room for the tails",
            with(vec![
                set(TAILS, Value::Count(5)),
                set(PIN, Value::Length(inches_64(96))),
            ]),
            "There is no room for 5 tails between the half pins and the pins: make fewer \
             tails, or narrower pins.",
        ),
        refusal(
            "tails exactly as wide at their ends as the slope takes off them",
            with(vec![
                set(TAILS, Value::Count(11)),
                set(SLOPE, Value::Slope { rise: 1, run: 6 }),
            ]),
            "The tails come out 1/4\" wide at their ends, and the slope takes 1/4\" off \
             them by the shoulder: make fewer tails, narrower pins or a gentler slope.",
        ),
        refusal(
            "a slope of one in one",
            with(vec![set(SLOPE, Value::Slope { rise: 1, run: 1 })]),
            "A slope of 1 in 1 is as steep as one in one or steeper: the tails would be all \
             flare.",
        ),
        refusal(
            "half pins of nothing",
            with(vec![set(HALF_PIN, Value::Length(Length::ZERO))]),
            "The half pins at the edges must be wider than nothing.",
        ),
        refusal(
            "a lap as thick as the front",
            with(vec![
                set(HALF_BLIND, Value::Toggle(true)),
                set(LAP, Value::Length(inches_64(48))),
            ]),
            "The lap must be more than nothing and less than the 3/4\" the board with the \
             pins is thick.",
        ),
        refusal(
            "half-blind with the tails on the side, which runs past the front",
            turned(
                kind,
                [front(384), side(384)],
                vec![
                    set(HALF_BLIND, Value::Toggle(true)),
                    set(TAILS_ON, Value::Choice(MET.to_owned())),
                ],
            ),
            "For a half-blind dovetail the board with the pins runs past the end of the board \
             with the tails, to cover it with the lap. Here Side, with the tails, runs past \
             Front: draw Front running past the end of Side, and keep the tails on the board \
             whose end meets.",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_goes_up_at_a_half() {
        let at =
            |nm, slope| super::super::along_slope(Length::from_nm(nm), slope, Rounding::Nearest);
        assert_eq!(at(5, (1, 2)), Some(Length::from_nm(3)));
        assert_eq!(at(7, (1, 3)), Some(Length::from_nm(2)));
        assert_eq!(at(8, (1, 3)), Some(Length::from_nm(3)));
    }
}
