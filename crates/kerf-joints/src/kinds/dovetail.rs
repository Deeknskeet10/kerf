// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The dovetail: two boards at the corner of a box or a drawer, the end of
//! one cut into tails that flare towards its end, the end of the other
//! into pins and sockets that take them.
//!
//! The corner is laid out as `super::case_corner` says. The board that
//! meets is the tail board: it grows past its end by the other's
//! thickness, or by that less the lap for a half-blind dovetail, and
//! keeps its tails there. Each tail is a trapezoid on the tail board's
//! face, as wide as the layout says at its end and narrower by the slope
//! on each side at its shoulder, and goes right through the tail board's
//! thickness: a prism along the tail board's thickness, from its inner
//! face to its outer. The other board, the pin board, loses a socket for
//! each tail, from its end, through the tail board's thickness of it.
//!
//! A tail cannot be drawn out along the tail board: it is wider at its end
//! than at its shoulder. The joint comes apart the one way the tails are
//! straight, along the pin board's length, out of its end, as far as the
//! tail board is thick. Kumiki's dovetail corner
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
//! The usual pair: "These days, we often hear that 9° is recommended for
//! softwoods, while 7° should be used for hardwoods", and "1:8 roughly
//! translates to 7° and 1:6 translates roughly as 9°" (Chris Hedges,
//! "Expert Answers: Proper Angles for Dovetails", Woodcraft, 9 October
//! 2018, read on 28 December 2026 at
//! <https://www.woodcraft.com/blog_entries/expert-answers-proper-angles-for-dovetails>;
//! the page as read had lost its degree signs). So 1 in 8 is worked out
//! where the tail board's stock is listed as hardwood, and 1 in 6
//! otherwise. "Set a sliding bevel for the angle, between 1:5 and 1:8 is
//! common" (Gary Rogowski, "Making Hand-Cut Half-Blind Dovetails",
//! Woodcraft, 15 August 2016, read on 28 December 2026 at
//! <https://www.woodcraft.com/blogs/cabinetry-furniture-making/making-hand-cut-half-blind-dovetails>):
//! a slope outside that is warned about. One slope steeper than one in
//! one is wrong.
//!
//! How much the slope takes off each side of a tail over its length is
//! worked out once for the joint, as the tail's length times the rise over
//! the run, to the nearest whole nanometre. Every tail's corners, and
//! every socket's, are its end's corners and those moved in by that much:
//! whole nanometres, the same however the pair is turned or mirrored, and
//! the socket's sides on the very lines of the tail's.
//!
//! # The layout
//!
//! At the tails' ends, across the joint: a half pin, a tail, a pin, a
//! tail, and so on, a tail, a half pin. The widths set are those at the
//! narrow ends of the pins, which are at the tails' ends; the tails share
//! what is left evenly, to the nanometre and the same read from either
//! edge (`super::case_corner::even_shares`), and where an odd nanometre is
//! left over an even number of tails, it goes to the middle pin. So the
//! layout has no hand, and the mirrored copy keeps every setting
//! (`docs/adr/0017-a-mirrored-copy.md`).
//!
//! - The half pins: "As a rule of thumb, leave at least 1⁄4" of width at
//!   the narrowest part of a half pin for joint strength" (Andy Rae,
//!   "Expert Answers: Dovetail Anatomy 101", Woodcraft, 17 June 2020, read
//!   on 28 December 2026 at
//!   <https://www.woodcraft.com/blogs/magazine/dovetail-anatomy-101>).
//!   Worked out as half the tail board's thickness to the nearest 1/16 in,
//!   and never under 1/4 in; set under 1/4 in, it is warned about. The
//!   half is Kerf's own choice: 3/8 in in 3/4 in stock, which Fine
//!   Woodworking's "Laying Out Dovetails" puts in its range of "1⁄4 in. to
//!   3⁄8 in. at their narrow end" (as quoted in a search on 28 December
//!   2026; the page itself refused to be read).
//! - The pins: "Interior pins range from 1⁄8 in. to 1⁄4 in. wide" (the
//!   same article, as quoted). Worked out as a third of the tail board's
//!   thickness to the nearest 1/16 in, never under 1/8 in: 1/4 in in
//!   3/4 in stock. The third is Kerf's own choice.
//! - The tails: "The size of the tails is generally two to three times the
//!   size of the pins" (Rogowski, as above). Worked out so that a tail at
//!   its end is about as wide as the tail board is thick, three times a
//!   pin of a third of it: the count nearest to the width less the half
//!   pins, plus one pin, over the thickness plus a pin, a half going down,
//!   and at least one.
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
//! # Not warned about
//!
//! A sheet: woodworkers say on forums that dovetails in plywood and MDF
//! are weak, but no published source could be read to quote, so Kerf says
//! nothing yet.

use kerf_core::{Axis, Category, Joint, Length, Setting, Value};
use kerf_geom::{Cuboid, Prism, Solid, SolidError};

use crate::made_up::{inches_64, stock};
use crate::{
    Case, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind, PartCut, Piece,
    REACH, Refusal, Resolved, Says, Site, Step, Values, Variant, says,
};

use super::case_corner::{Corner, boxed, corner, even_shares, flat};
use super::{
    SIXTEENTH, case, down_to_sixteenth, nearest_sixteenth, refusal, set_length, set_toggle,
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

const PARAMS: &[Param] = &[
    Param {
        key: SLOPE,
        label: "Slope",
        help: "How steeply the tails flare: across the board for so far along it. 1 in 6 is \
               usual in softwood, 1 in 8 in hardwood.",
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
        help: "How wide each pin between two tails is at its narrow end. 1/8 in to 1/4 in is \
               usual.",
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

/// The joint as its values lay it out.
struct Layout {
    /// How long the tails are, from the shoulder.
    long: i64,
    /// How much the slope takes off each side of a tail over that.
    flare: i64,
    /// Each tail's two sides at its end, along the joint.
    tails: Vec<(i64, i64)>,
}

/// `numerator / denominator` to the nearest whole number, a half going
/// up. Both above nothing.
const fn nearest_up(numerator: i128, denominator: i128) -> i128 {
    (2 * numerator + denominator) / (2 * denominator)
}

/// What the values come to, or why they cannot be cut: the words of the
/// finding and the parameter it is about.
fn layout(corner: &Corner, values: &Values) -> Result<Layout, (Says, &'static str)> {
    let (rise, run) = values.slope(SLOPE).unwrap_or((1, 6));
    let count = values.count(TAILS).unwrap_or(0);
    let pin = values.length(PIN).unwrap_or(Length::ZERO);
    let half = values.length(HALF_PIN).unwrap_or(Length::ZERO);
    if rise >= run {
        return Err((
            says![format!(
                "A slope of {rise} in {run} is steeper than one in one: the tails would be all \
                 flare."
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
    let depth = corner.depth();
    let long = if values.toggle(HALF_BLIND) == Some(true) {
        let lap = values.length(LAP).unwrap_or(Length::ZERO);
        if !lap.is_positive() || lap >= depth {
            return Err((
                says![
                    "The lap must be more than nothing and less than the ",
                    depth,
                    " the board with the pins is thick."
                ],
                LAP,
            ));
        }
        depth.nm() - lap.nm()
    } else {
        depth.nm()
    };
    let flare = i64::try_from(nearest_up(
        i128::from(long) * i128::from(rise),
        i128::from(run),
    ))
    .unwrap_or(i64::MAX);
    let pins = i64::from(count) - 1;
    let rest = corner.width().nm() - 2 * half.nm() - pins * pin.nm();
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
        long,
        flare,
        tails: found,
    })
}

/// The corner of an outline across the tail board's thickness, `by` past
/// its end and `across` along the joint.
fn corner_of(corner: &Corner, by: i64, across: i64) -> [Length; 2] {
    let point = corner.point(by, Length::from_nm(across), Length::ZERO);
    let axis = corner.towards.axis;
    [point.along(axis.next()), point.along(axis.next().next())]
}

/// A prism across the tail board's thickness from `low` to `high` along
/// it, of the outline at `corners` (each `by` past the end and `across`).
fn across_the_board(
    corner: &Corner,
    corners: &[(i64, i64)],
    low: i64,
    high: i64,
) -> Result<Solid, SolidError> {
    let outline = corners
        .iter()
        .map(|(by, across)| corner_of(corner, *by, *across))
        .collect();
    Ok(Prism::new(
        corner.towards.axis,
        outline,
        Length::from_nm(low),
        Length::from_nm(high),
    )?
    .into())
}

/// The tails the tail board keeps, and the sockets the pin board loses
/// for them, each in its own part's frame.
fn pieces(
    site: &Site,
    corner: &Corner,
    laid: &Layout,
    through: bool,
) -> Result<(Vec<Piece>, Vec<Piece>), SolidError> {
    let (inner, outer) = (corner.inner.nm(), corner.outer.nm());
    let (low, high) = (inner.min(outer), inner.max(outer));
    let reach = REACH.nm();
    // The sockets run out through the pin board's end, the tail board's
    // outer face, and are cut past it; they stop at its inner face.
    let (socket_low, socket_high) = if corner.towards.positive {
        (low, high + reach)
    } else {
        (low - reach, high)
    };
    let (long, flare) = (laid.long, laid.flare);
    // Far enough along the joint to reach past the whole of it.
    let span = corner.width().nm() + 4 * flare + long;
    let mut tails = Vec::new();
    let mut sockets = Vec::new();
    for (a, b) in &laid.tails {
        let (a, b) = (*a, *b);
        tails.push(Piece {
            label: "tail",
            solid: across_the_board(
                corner,
                &[(0, a + flare), (long, a), (long, b), (0, b - flare)],
                low,
                high,
            )?,
        });
        // Each side of the socket is the tail's side, carried on past
        // both its ends by its own length, with the wood beyond it.
        let left = across_the_board(
            corner,
            &[
                (-long, a + 2 * flare),
                (2 * long, a - flare),
                (2 * long, a - flare + span),
                (-long, a + 2 * flare + span),
            ],
            low - reach,
            high + reach,
        )?;
        let right = across_the_board(
            corner,
            &[
                (-long, b - 2 * flare),
                (-long, b - 2 * flare - span),
                (2 * long, b + flare - span),
                (2 * long, b + flare),
            ],
            low - reach,
            high + reach,
        )?;
        // Past the pin board's inner face, and past its outer face for a
        // through dovetail; to the tails' ends for a half-blind one.
        let end = if through { long + reach } else { long };
        let one = corner.point(-reach, corner.from, Length::from_nm(socket_low));
        let other = corner.point(
            end,
            Length::from_nm(corner.to.nm()),
            Length::from_nm(socket_high),
        );
        let mut min = one;
        let mut max = one;
        for axis in Axis::ALL {
            let (x, y) = (one.along(axis), other.along(axis));
            min = min.with(axis, x.min(y));
            max = max.with(axis, x.max(y));
        }
        let bounds: Solid = Cuboid::new(min, max)?.into();
        sockets.push(Piece {
            label: "socket",
            solid: site
                .stance(0)
                .solid(&Solid::Intersection(vec![left, right, bounds]))?,
        });
    }
    Ok((tails, sockets))
}

/// The slope worked out: 1 in 8 for a tail board of hardwood, 1 in 6
/// otherwise.
fn default_slope(site: &Site) -> (u32, u32) {
    if site.parts[0].category == Category::Hardwood {
        (1, 8)
    } else {
        (1, 6)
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
        "Dovetail"
    }

    fn about(&self) -> &'static str {
        "Tails flaring towards one board's end, held in sockets in the other's: the corner of \
         a drawer or a chest, which nothing but its shape holds against a pull. Through, so \
         that both show, unless set half-blind."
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
        let thick = corner.thickness();
        let depth = corner.depth();
        let slope = match joint.setting(SLOPE) {
            Some(Value::Slope { rise, run }) => (*rise, *run),
            _ => default_slope(site),
        };
        let half_default = nearest_sixteenth(Length::from_nm(thick.nm() / 2)).max(QUARTER);
        let half = set_length(joint, HALF_PIN).unwrap_or(half_default);
        let pin_default = nearest_sixteenth(Length::from_nm(thick.nm() / 3)).max(EIGHTH);
        let pin = set_length(joint, PIN).unwrap_or(pin_default);
        let tails_default = {
            let room = i128::from(corner.width().nm() - 2 * half.nm() + pin.nm());
            let pitch = i128::from(thick.nm() + pin.nm());
            if room <= 0 || pitch <= 0 {
                1
            } else {
                // The nearest count, a half going down.
                u32::try_from((2 * room + pitch - 1) / (2 * pitch))
                    .unwrap_or(1)
                    .max(1)
            }
        };
        let tails = match joint.setting(TAILS) {
            Some(Value::Count(count)) => *count,
            _ => tails_default,
        };
        let half_blind = set_toggle(joint, HALF_BLIND).unwrap_or(false);
        let lap_default = Length::from_nm(
            depth.nm() - down_to_sixteenth(Length::from_nm(depth.nm() * 3 / 4)).nm(),
        )
        .max(SIXTEENTH);
        let lap = set_length(joint, LAP).unwrap_or(lap_default);
        let below = |length: Length| Length::from_nm(length.nm() - Length::SIXTY_FOURTH_INCH.nm());
        Values(vec![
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
                    most: tails_default.saturating_mul(3).max(1),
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
                    least: SIXTEENTH.min(below(depth)),
                    most: below(depth).max(SIXTEENTH.min(below(depth))),
                },
                applies: half_blind,
            },
        ])
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let Ok(corner) = corner(site, WORDS) else {
            return Vec::new();
        };
        if let Err((says, about)) = layout(&corner, values) {
            return vec![Finding {
                level: Level::Wrong,
                says,
                about,
            }];
        }
        let mut findings = Vec::new();
        let (rise, run) = values.slope(SLOPE).unwrap_or((1, 6));
        if u64::from(rise) * 5 > u64::from(run) || u64::from(rise) * 8 < u64::from(run) {
            findings.push(Finding {
                level: Level::Warning,
                says: says![format!(
                    "A slope of {rise} in {run} is outside the usual 1 in 5 to 1 in 8: steeper, \
                     the tails' corners are short-grained and split off; shallower, the tails \
                     hold little more than a box joint's fingers."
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
        let laid = layout(&corner, values).map_err(|(says, _)| says)?;
        let through = values.toggle(HALF_BLIND) != Some(true);
        let fault = |_| says!["Kerf could not build the dovetail. Please report it."];
        let (tails, sockets) = pieces(site, &corner, &laid, through).map_err(fault)?;
        Ok(JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face: corner.end(),
                        by: Length::from_nm(laid.long),
                        keeps: tails,
                    }],
                    removes: Vec::new(),
                },
                PartCut {
                    grows: Vec::new(),
                    removes: sockets,
                },
            ],
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: corner.towards,
                travel: corner.thickness(),
            }],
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
                    pins, so that the tails show only on the side: the front of a drawer.",
            settings: vec![Setting::new(HALF_BLIND, Value::Toggle(true))],
            case: 1,
        }]
    }
}

fn set(key: &str, value: Value) -> Setting {
    Setting::new(key, value)
}

/// The made-up joints of this kind. The first is its picture, and the
/// second the half-blind entry's.
fn cases(kind: &Dovetail) -> Vec<Case> {
    let board = stock("drawer-board", inches_64(384), inches_64(48));
    let side = stock("drawer-side", inches_64(384), inches_64(32));
    let thin = stock("thin", inches_64(128), inches_64(16));
    let heavy = stock("heavy", inches_64(768), inches_64(128));
    let odd = stock("odd", inches_64(383), inches_64(47));
    let mut hard = stock("hard-board", inches_64(320), inches_64(48));
    hard.category = Category::Hardwood;
    let half_blind = || set(HALF_BLIND, Value::Toggle(true));
    vec![
        case(
            "a drawer corner of 3/4 in boards, through, defaults",
            boxed(kind, [&board, &board], [384, 384], Vec::new()),
        ),
        case(
            "a drawer corner of 3/4 in boards, half-blind",
            boxed(kind, [&board, &board], [384, 384], vec![half_blind()]),
        ),
        case(
            "a 1/2 in drawer side into a 3/4 in front, half-blind",
            boxed(kind, [&side, &board], [1024, 1280], vec![half_blind()]),
        ),
        case(
            "thin boards",
            boxed(kind, [&thin, &thin], [512, 384], Vec::new()),
        ),
        case(
            "a chest of heavy boards",
            boxed(kind, [&heavy, &heavy], [2560, 1920], Vec::new()),
        ),
        case(
            "odd sizes, half-blind",
            boxed(kind, [&odd, &odd], [1279, 767], vec![half_blind()]),
        ),
        case(
            "hardwood boards, one in eight",
            boxed(kind, [&hard, &hard], [1280, 768], Vec::new()),
        ),
        case(
            "one tail",
            boxed(
                kind,
                [&board, &board],
                [1280, 768],
                vec![set(TAILS, Value::Count(1))],
            ),
        ),
        case(
            "six tails, an odd nanometre to the middle pin",
            boxed(
                kind,
                [&odd, &odd],
                [1279, 767],
                vec![set(TAILS, Value::Count(6))],
            ),
        ),
        case(
            "a steep slope, one in four",
            boxed(
                kind,
                [&board, &board],
                [1280, 768],
                vec![set(SLOPE, Value::Slope { rise: 1, run: 4 })],
            ),
        ),
        case(
            "the thinnest lap, 1/16 in",
            boxed(
                kind,
                [&board, &board],
                [1280, 768],
                vec![half_blind(), set(LAP, Value::Length(inches_64(4)))],
            ),
        ),
        case(
            "the thickest lap, 1/64 in short of the tail board's end",
            boxed(
                kind,
                [&board, &board],
                [1280, 768],
                vec![half_blind(), set(LAP, Value::Length(inches_64(47)))],
            ),
        ),
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &Dovetail) -> Vec<Refusal> {
    let board = stock("drawer-board", inches_64(384), inches_64(48));
    let narrow = stock("narrow", inches_64(368), inches_64(48));
    let with = |settings| boxed(kind, [&board, &board], [1280, 768], settings);
    vec![
        refusal(
            "a frame laid flat",
            flat(kind, &board),
            "Rail and Stile meet across their widths, as in a frame laid flat. A dovetail's \
             tails and pins run through the boards' thickness, as at the corner of a box: \
             stand both on edge, or choose a miter or a half lap.",
        ),
        refusal(
            "a front narrower than the side",
            boxed(kind, [&narrow, &board], [1280, 768], Vec::new()),
            "The edges of Front and Side are not level along the corner: they are 1/4\" out \
             on one side. A dovetail needs the two boards as wide as each other there, edge \
             level with edge.",
        ),
        refusal(
            "a side only as long as the front is thick",
            boxed(kind, [&board, &board], [1280, 48], Vec::new()),
            "Side is only as long as Front is thick, so the joint would cut it into loose \
             pieces. Make Side longer.",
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
            with(vec![set(TAILS, Value::Count(11))]),
            "The tails come out 1/4\" wide at their ends, and the slope takes 1/4\" off \
             them by the shoulder: make fewer tails, narrower pins or a gentler slope.",
        ),
        refusal(
            "a slope of one in one",
            with(vec![set(SLOPE, Value::Slope { rise: 1, run: 1 })]),
            "A slope of 1 in 1 is steeper than one in one: the tails would be all flare.",
        ),
        refusal(
            "half pins of nothing",
            with(vec![set(HALF_PIN, Value::Length(Length::ZERO))]),
            "The half pins at the edges must be wider than nothing.",
        ),
        refusal(
            "a lap as thick as the side",
            with(vec![
                set(HALF_BLIND, Value::Toggle(true)),
                set(LAP, Value::Length(inches_64(48))),
            ]),
            "The lap must be more than nothing and less than the 3/4\" the board with the \
             pins is thick.",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_goes_up_at_a_half() {
        assert_eq!(nearest_up(5, 2), 3);
        assert_eq!(nearest_up(7, 3), 2);
        assert_eq!(nearest_up(8, 3), 3);
    }
}
