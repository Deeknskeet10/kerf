// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sliding dovetail: a dado whose sides lean in, and a tail along the
//! end or the edge of the part that meets it, slid in from one end.
//!
//! # How it is cut and what holds it
//!
//! A shelf's end, a divider's or a batten's edge stands on the face of a
//! board. The board has a trench cut across its grain, as a dado is
//! (`super::housing`), but with a dovetail bit, so that it is wider at its
//! bottom than at its mouth; the part that meets has the matching tail
//! along its end, with a shoulder on each face. The tail cannot be lifted
//! out of the trench nor pushed sideways: it goes in and comes out only
//! along the trench, from an end that is open. "Even without glue, the
//! parts stay linked together" ("Making Sliding Dovetail Joints", Rockler,
//! 7 December 2020, read on 28 December 2026 at
//! <https://rockler.com/learn/making-sliding-dovetail-joints>). The joint
//! holds by its shape, so it is glued little or not at all: a part "joined
//! to the main panel with a sliding dovetail and glued only at the front",
//! and a base "joined to the underside of a tabletop with an unglued
//! sliding dovetail" (Rockler, as above); "gluing just the front edge of
//! the joint to allow for movement", as a maker writes in "Sliding
//! Dovetails in Bookcases" (WOODWEB, 3 February 2011, read on 28 December 2026 at
//! <https://www.woodweb.com/knowledge_base/Sliding_Dovetails_in_Bookcases.html>).
//! So Kerf says nothing about wood moving across the joint, as it does for
//! glue across the grain (`super::fastened`): the board is free to move
//! along the tail.
//!
//! Timber framing cuts the same shape as a housed dovetail, a beam's end
//! dropped into a socket from above. Furniture slides the tail in along a
//! trench that runs out through an edge, and that is what is modelled
//! here. Kumiki's `cut_practice_sliding_dovetail_joint_on_orthogonal_boards`
//! (`kumiki/joints/workshop/board/sliding_dovetail_joint.py`, MPL-2.0)
//! slides the tail in from a named front face and takes the depth, the
//! narrow width, an angle, a shortening at the front (a stop) and a taper.
//! It figures the flare from the angle in floats; Kerf works it from the
//! slope as a ratio, as the dovetail does. No code is ported.
//!
//! # Its sizes
//!
//! - The depth: a third of the board's thickness rounded down to a whole
//!   1/16 in, as for a dado (`super::dado` has the source), and never more
//!   than 1/2 in, the cutting height of the usual dovetail bit, "1/2" Dia x
//!   1/2" H" (Rockler, "14° Dovetail Pattern Router Bit", read on 28
//!   December 2026 at
//!   <https://www.rockler.com/14-dovetail-pattern-router-bit>). Past
//!   half the board is warned about, as for a dado.
//! - The slope: 1 in 4 by default, a setting. A sliding dovetail is cut
//!   with a router bit, and the usual one is 14 degrees, whose tangent is
//!   0.249: "Angles range from 7° to 14°. (I used a 14°, 1/2″ wide bit,
//!   the standard for half-blind dovetail jigs)" (Chad Stanton, "How to
//!   make a Sliding Dovetail", Popular Woodworking, 17 September 2026, read
//!   again on 28 December 2026 at
//!   <https://www.popularwoodworking.com/techniques/how-to-make-a-sliding-dovetail/>),
//!   and Rockler sells it as the "Rockler 14° Dovetail Pattern Router Bit -
//!   1/2" Dia x 1/2" H x 1/4" Shank" (read again on 28 December 2026 at
//!   <https://www.rockler.com/14-dovetail-pattern-router-bit>). The hand-cut
//!   dovetail's 1 in 8 (`super::dovetail`), 7.1 degrees, has no usual bit,
//!   so it is not the default here, though it can be set. The slope's help
//!   says how wide a bit the drawn sizes need: the tail's width at the
//!   bottom of the trench, the neck and the flare on each side.
//! - The neck, the tail's width at the mouth: half the thickness of the
//!   part that meets, to the nearest 1/16 in. That is Kerf's own reading:
//!   a 14 degree bit 1/2 in wide cut 1/4 in deep leaves a neck of 1/2 - 2
//!   x 1/4 x tan 14 degrees = 0.375 in, half of 3/4 in stock. The tail is
//!   centred, with a shoulder on each face.
//! - The stops, as for a stopped dado (`super::housing`): one end at least
//!   must run out through the board, so that the tail can slide in.
//!
//! The tail's wide end is the neck and the flare on each side, the flare
//! worked out as the dovetail's is: the depth times the slope, to the
//! nearest nanometre, so that the sides run through exact points.
//!
//! What is not modelled: a tail with one shoulder, a tapered sliding
//! dovetail, one in a groove (along the grain of the board it is cut in),
//! and the round end a router bit leaves where the trench stops. A stop is
//! drawn square.

use kerf_core::{Axis, Direction, Face, Joint, Length, Value};
use kerf_geom::{Extent, Prism, Solid};

use crate::boxes::{beyond, face, reach_out, size, solid, step, with_face};
use crate::made_up::{inches_64, stock};
use crate::{
    Case, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind, PartCut, Piece,
    Refusal, Resolved, Says, Site, Step, Values, Void, says,
};

use super::housing::{self, Housing, Lies, Stops};
use super::{SIXTEENTH, WHOLE, case, down_to_sixteenth, nearest_sixteenth, refusal, set_length};

/// The sliding dovetail.
#[derive(Debug, Clone, Copy, Default)]
pub struct SlidingDovetail;

/// The keys of the parameters. They never change once a released Kerf has
/// written them.
const DEPTH: &str = housing::DEPTH;
const NECK: &str = "neck";
const SLOPE: &str = "slope";

/// 1 in 4, the slope worked out: the usual 14 degree bit's, tan 14
/// degrees being 0.249.
const BIT_SLOPE: (u32, u32) = (1, 4);

/// 1/2 in, the most the depth is worked out at: the usual bit's height.
const MOST: Length = Length::from_nm(8 * SIXTEENTH.nm());

const PARAMS: &[Param] = &[
    Param {
        key: DEPTH,
        label: "Depth",
        help: "How deep the trench is cut into the board. A third of the board is usual, and \
               past a half weakens it; the usual dovetail bit cuts 1/2 in deep at most.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: NECK,
        label: "Neck",
        help: "How wide the tail is where it leaves its part, at the mouth of the trench. It \
               widens below that by the slope on each side.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: SLOPE,
        label: "Slope",
        help: "How steeply the tail's sides lean: across for so far deep. 1 in 4 by default, \
               the 14 degree bit sold for dovetail jigs; bits run from 7 degrees, about 1 in 8, \
               to 14. The bit must be as wide as the tail at the bottom of the trench, the neck \
               and the lean on each side: 1/2 in for a neck of 3/8 in, 1/4 in deep, at 1 in 4.",
        group: "",
        kind: ParamKind::Slope,
        only_where_it_applies: false,
    },
    housing::STOP_PARAMS[0],
    housing::STOP_PARAMS[1],
];

/// The joint's sizes, read back.
#[derive(Debug, Clone, Copy)]
struct Sizes {
    depth: Length,
    neck: Length,
    slope: (u32, u32),
    stops: [Length; 2],
}

fn sizes(values: &Values) -> Sizes {
    Sizes {
        depth: values.length(DEPTH).unwrap_or(Length::ZERO),
        neck: values.length(NECK).unwrap_or(Length::ZERO),
        slope: values.slope(SLOPE).unwrap_or((1, 6)),
        stops: housing::stops(values),
    }
}

/// How far each side of the tail leans out over `depth`, to the nearest
/// nanometre, a half going up; nothing for a run of nothing. `None` past
/// the reach of a length, or for a depth below nothing.
fn flare(depth: Length, (rise, run): (u32, u32)) -> Option<i64> {
    if run == 0 {
        return Some(0);
    }
    super::along_slope(depth, (rise, run), super::Rounding::Nearest).map(Length::nm)
}

/// The tail and the trench laid out in the first part's frame: `n` into
/// the board, the trench along `run`, its width along `wide`.
struct Lay {
    n: Direction,
    run: Axis,
    wide: Axis,
    /// Where the mouth is along `n`.
    shoulder: i64,
    /// The tail's two sides at the mouth, along `wide`.
    sides: (i64, i64),
    depth: i64,
    flare: i64,
}

impl Lay {
    fn of(housing: &Housing, sizes: &Sizes) -> Option<Self> {
        let wide = housing.wide();
        let mouth = housing.mouth();
        let (lo, hi) = (mouth.min.along(wide).nm(), mouth.max.along(wide).nm());
        let a = lo + (hi - lo - sizes.neck.nm()).div_euclid(2);
        Some(Self {
            n: housing.n(),
            run: housing.run,
            wide,
            shoulder: face(mouth, housing.n()).nm(),
            sides: (a, a + sizes.neck.nm()),
            depth: sizes.depth.nm(),
            flare: flare(sizes.depth, sizes.slope)?,
        })
    }

    /// The coordinates across `run` of the point `by` into the board and
    /// at `across` along `wide`, in the order a prism along `run` takes.
    fn corner(&self, by: i64, across: i64) -> [Length; 2] {
        let into = if self.n.positive {
            self.shoulder + by
        } else {
            self.shoulder - by
        };
        let point = kerf_core::Point3::default()
            .with(self.n.axis, Length::from_nm(into))
            .with(self.wide, Length::from_nm(across));
        [
            point.along(self.run.next()),
            point.along(self.run.next().next()),
        ]
    }

    fn prism(&self, corners: &[(i64, i64)], along: (i64, i64)) -> Result<Solid, Says> {
        let outline = corners
            .iter()
            .map(|(by, across)| self.corner(*by, *across))
            .collect();
        Prism::new(
            self.run,
            outline,
            Length::from_nm(along.0.min(along.1)),
            Length::from_nm(along.0.max(along.1)),
        )
        .map(Into::into)
        .map_err(|_| fault())
    }

    /// The tail, from the mouth to the bottom, `along` the trench.
    fn tail(&self, along: (i64, i64)) -> Result<Solid, Says> {
        let (a, b) = self.sides;
        let (d, f) = (self.depth, self.flare);
        self.prism(&[(0, a), (d, a - f), (d, b + f), (0, b)], along)
    }

    /// The trench's shape across, its sides carried on past the mouth and
    /// the bottom, cut off by `bounds`, `along` the trench.
    fn trench(&self, bounds: Extent, along: (i64, i64)) -> Result<Solid, Says> {
        let (a, b) = self.sides;
        let (d, f) = (self.depth, self.flare);
        let span = size(bounds, self.wide).nm() + 4 * f + 4 * d;
        let left = self.prism(
            &[
                (-d, a + f),
                (2 * d, a - 2 * f),
                (2 * d, a - 2 * f + span),
                (-d, a + f + span),
            ],
            along,
        )?;
        let right = self.prism(
            &[
                (-d, b - f),
                (-d, b - f - span),
                (2 * d, b + 2 * f - span),
                (2 * d, b + 2 * f),
            ],
            along,
        )?;
        Ok(Solid::Intersection(vec![
            left,
            right,
            solid(bounds).map_err(|_| fault())?,
        ]))
    }
}

fn fault() -> Says {
    says!["Kerf could not build the sliding dovetail. Please report it."]
}

/// The end the tail slides in from: the low one if its stop is nothing,
/// else the high one if its is, else none.
fn open_end(stops: [Length; 2]) -> Option<usize> {
    (0..2).find(|end| stops[*end] == Length::ZERO)
}

impl JointKind for SlidingDovetail {
    fn key(&self) -> &'static str {
        "sliding-dovetail"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Sliding dovetail"
    }

    fn about(&self) -> &'static str {
        "A shelf's end, a divider's or a batten's edge slid into a dovetailed trench across a \
         board, which holds it every way but along the trench. Glued only at the front, or not \
         at all, so that the board can move. Laid out for a dovetail bit in a router; one end \
         at least runs out through the board, to slide it in from."
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        housing::layout(site, Lies::Slide).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        let Ok(housing) = housing::layout(site, Lies::Slide) else {
            return Values::default();
        };
        let mut values = housing::resolve(&housing, joint, (1, 3), Stops::WithThePart, false);
        // The depth is the dado's, but never past the bit's height; there
        // is no room at the bottom.
        values.0.retain(|resolved| resolved.key != housing::ROOM);
        if set_length(joint, DEPTH).is_none()
            && let Some(depth) = values.0.iter_mut().find(|resolved| resolved.key == DEPTH)
            && let Value::Length(found) = &mut depth.value
        {
            *found = (*found).min(MOST);
        }
        let thick = size(housing.mouth(), housing.wide());
        let neck_default = nearest_sixteenth(Length::from_nm(thick.nm() / 2)).max(SIXTEENTH);
        let neck_default = if neck_default >= thick {
            down_to_sixteenth(Length::from_nm(thick.nm() / 2))
        } else {
            neck_default
        };
        let neck = set_length(joint, NECK).unwrap_or(neck_default);
        let slope = match joint.setting(SLOPE) {
            Some(Value::Slope { rise, run }) => (*rise, *run),
            _ => BIT_SLOPE,
        };
        values.0.insert(
            1,
            Resolved {
                key: NECK,
                value: Value::Length(neck),
                set: set_length(joint, NECK).is_some(),
                limits: Limits::Length {
                    least: SIXTEENTH,
                    most: thick.max(SIXTEENTH),
                },
                applies: true,
            },
        );
        values.0.insert(
            2,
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
        );
        values
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let Ok(housing) = housing::layout(site, Lies::Slide) else {
            return Vec::new();
        };
        check(site, &housing, values)
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let housing = housing::layout(site, Lies::Slide)?;
        cut(site, &housing, &sizes(values))
    }

    fn cases(&self) -> Vec<Case> {
        cases(self)
    }

    fn refusals(&self) -> Vec<Refusal> {
        refusals(self)
    }
}

fn check(site: &Site, housing: &Housing, values: &Values) -> Vec<Finding> {
    let (one, other) = (site.parts[0].part, site.parts[1].part);
    let sizes = sizes(values);
    let wrong = |about, says| {
        vec![Finding {
            level: Level::Wrong,
            says,
            about,
        }]
    };
    if !sizes.neck.is_positive() {
        return wrong(NECK, says!["The neck must be more than nothing."]);
    }
    // The depth and the stops are a dado's.
    let mut findings = housing::check(
        site,
        housing,
        values,
        "sliding dovetail",
        (1, 2),
        "past half, the board left behind the trench is weak",
    );
    if findings.iter().any(|finding| finding.level == Level::Wrong) {
        return findings;
    }
    let thick = size(housing.mouth(), housing.wide());
    // The neck and a flare each side: past the reach of a length for a deep
    // trench at a slope far steeper than any bit's.
    let Some(widest) = flare(sizes.depth, sizes.slope)
        .and_then(|flare| flare.checked_mul(2))
        .and_then(|flares| sizes.neck.nm().checked_add(flares))
        .map(Length::from_nm)
    else {
        return wrong(
            NECK,
            says![
                "The tail would be wider at the bottom of the trench than Kerf can work out, and ",
                one,
                " is only ",
                thick,
                " thick: make the neck narrower, the trench shallower or the slope gentler."
            ],
        );
    };
    if widest >= thick {
        return wrong(
            NECK,
            says![
                "The tail would be ",
                widest,
                " wide at the bottom of the trench, and ",
                one,
                " is only ",
                thick,
                " thick: make the neck narrower or the trench shallower."
            ],
        );
    }
    if open_end(sizes.stops).is_none() {
        return wrong(
            housing::STOP_LOW,
            says![
                "Both ends of the trench are stopped, so ",
                one,
                " could not be slid into ",
                other,
                ": set one stop to nothing, or move ",
                one,
                " so that it reaches an edge of ",
                other,
                "."
            ],
        );
    }
    let (rise, run) = sizes.slope;
    if u64::from(rise) * 4 > u64::from(run) || u64::from(rise) * 8 < u64::from(run) {
        findings.push(Finding {
            level: Level::Note,
            says: says![format!(
                "A slope of {rise} in {run} is unusual: dovetail bits run from about 1 in 8 to \
                 about 1 in 4 (7 to 14 degrees)."
            )],
            about: SLOPE,
        });
    }
    let _ = WHOLE;
    findings
}

fn cut(site: &Site, housing: &Housing, sizes: &Sizes) -> Result<JointResult, Says> {
    let lay = Lay::of(housing, sizes).ok_or_else(fault)?;
    let n = housing.n();
    let shoulder = face(housing.mouth(), n);
    let bottom = step(shoulder, sizes.depth, n);
    let ends = housing.ends(sizes.stops);
    let span = |at: [Length; 2]| (at[0].nm(), at[1].nm());
    let receiver = housing.receiver();
    // The trench's bounds: from the mouth to the bottom, the board's whole
    // width across, the stops along; carried past every face of the board
    // it is open at.
    let wide = lay.wide;
    let across = with_face(
        with_face(
            housing.mouth(),
            Direction::plus(wide),
            face(receiver, Direction::plus(wide)),
        ),
        Direction::minus(wide),
        face(receiver, Direction::minus(wide)),
    );
    let full = housing.along(with_face(across, n, bottom), ends.trench);
    let bounds = reach_out(full, receiver);
    let reach = crate::REACH.nm();
    let (low, high) = {
        let (one, other) = (
            bounds.min.along(lay.run).nm(),
            bounds.max.along(lay.run).nm(),
        );
        (one - reach, other + reach)
    };
    let trench = lay.trench(bounds, (low, high))?;
    let tail = lay.tail(span(ends.housed))?;
    let mut voids = Vec::new();
    for end in 0..2 {
        let outward = housing.ways()[end];
        if beyond(ends.trench[end], ends.housed[end], outward).is_positive() {
            voids.push(Void {
                within: 1,
                solid: site
                    .stance(0)
                    .solid(&lay.tail((ends.housed[end].nm(), ends.trench[end].nm()))?)
                    .map_err(|_| fault())?,
            });
        }
    }
    // It slides out towards the open end until its far end has left the
    // board.
    let open = open_end(sizes.stops).unwrap_or(0);
    let out = housing.ways()[open];
    let travel = beyond(face(receiver, out), ends.housed[Site::other(open)], out);
    let label = if site.parts[0].face.is_end() {
        "tail"
    } else {
        "tail along the edge"
    };
    Ok(JointResult {
        cuts: [
            PartCut {
                grows: vec![Growth {
                    face: Face::looking(n),
                    by: sizes.depth,
                    keeps: vec![Piece { label, solid: tail }],
                }],
                removes: Vec::new(),
            },
            PartCut {
                grows: Vec::new(),
                removes: vec![Piece {
                    label: "dovetail trench",
                    solid: site.stance(0).solid(&trench).map_err(|_| fault())?,
                }],
            },
        ],
        voids,
        accessories: Vec::new(),
        steps: vec![Step {
            moves: 0,
            along: out,
            travel,
        }],
    })
}

/// The made-up joints of this kind. The first is its picture: a short
/// shelf in a short side.
fn cases(kind: &SlidingDovetail) -> Vec<Case> {
    let side = stock("side", inches_64(720), inches_64(48));
    let set_back = stock("set-back-shelf", inches_64(656), inches_64(48));
    let odd = stock("odd-side", inches_64(719), inches_64(47));
    let thin = stock("thin", inches_64(224), inches_64(32));
    let thick = stock("thick", inches_64(448), inches_64(112));
    let at = |side: &kerf_core::Stock, shelf: &kerf_core::Stock, x: i64, settings| {
        housing::shelf_at(
            kind,
            side,
            shelf,
            [inches_64(768), inches_64(512)],
            [inches_64(x), inches_64(512)],
            settings,
        )
    };
    let set = |key: &str, value: Value| vec![kerf_core::Setting::new(key, value)];
    vec![
        // The kind's picture: a short shelf set back from the front, turned
        // as a whole so that the camera sees the trench open at the back.
        case(
            "a short shelf 3 in wide, set back 1 in, seen from the back of the side",
            housing::shelf_turned(
                kind,
                &stock("narrow-side", inches_64(256), inches_64(48)),
                &stock("narrow-shelf", inches_64(192), inches_64(48)),
                [inches_64(384), inches_64(192)],
                [Length::ZERO, inches_64(256)],
                Vec::new(),
            ),
        ),
        case("a shelf slid into a side", at(&side, &side, 0, Vec::new())),
        case(
            "a shelf set back 1 in, the trench stopped at the front",
            at(&side, &set_back, 0, Vec::new()),
        ),
        case(
            "a flush shelf, the trench stopped 1 in short at the front",
            at(
                &side,
                &side,
                0,
                set(housing::STOP_HIGH, Value::Length(inches_64(64))),
            ),
        ),
        case(
            "stopped at the back instead",
            at(&side, &set_back, 64, Vec::new()),
        ),
        case("odd sizes", at(&odd, &odd, 0, Vec::new())),
        case("thin stock", at(&thin, &thin, 0, Vec::new())),
        case(
            "heavy stock, the depth held to 1/2 in",
            at(&thick, &thick, 0, Vec::new()),
        ),
        case(
            "the hand-cut slope, 1 in 8",
            at(
                &side,
                &side,
                0,
                set(SLOPE, Value::Slope { rise: 1, run: 8 }),
            ),
        ),
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &SlidingDovetail) -> Vec<Refusal> {
    let side = stock("side", inches_64(720), inches_64(48));
    let set_back = stock("set-back-shelf", inches_64(592), inches_64(48));
    let at = |shelf: &kerf_core::Stock, x: i64, settings| {
        housing::shelf_at(
            kind,
            &side,
            shelf,
            [inches_64(768), inches_64(512)],
            [inches_64(x), inches_64(512)],
            settings,
        )
    };
    let length = |value| Value::Length(inches_64(value));
    let set = |key: &str, value: Value| vec![kerf_core::Setting::new(key, value)];
    let rail = stock("rail", inches_64(192), inches_64(48));
    let panel = stock("panel", inches_64(768), inches_64(16));
    vec![
        refusal(
            "a shelf stopped short of both edges",
            at(&set_back, 64, Vec::new()),
            "Both ends of the trench are stopped, so Shelf could not be slid into Side: set one \
             stop to nothing, or move Shelf so that it reaches an edge of Side.",
        ),
        refusal(
            "a shelf level with the top of the side",
            housing::shelf(
                kind,
                &side,
                &side,
                [inches_64(2304), inches_64(1280)],
                inches_64(2304),
                Vec::new(),
            ),
            "This housing is open at the end of Side, so the tail would have a shoulder on one \
             side only. A half dovetail locks on that one side, but Kerf does not cut a \
             one-shouldered sliding dovetail yet: move Shelf in from the end, or choose a \
             rabbet.",
        ),
        refusal(
            "a neck so wide the tail is wider than the shelf",
            at(&side, 0, set(NECK, length(40))),
            "The tail would be 3/4\" wide at the bottom of the trench, and Shelf is only 3/4\" \
             thick: make the neck narrower or the trench shallower.",
        ),
        // A side 64 in thick, a trench 60 in deep in it, 1,524,000,000 nm,
        // at the steepest slope a setting holds, 4294967295 in 1: each side
        // flares 6,545,530,157,580,000,000 nm (1,524,000,000 x
        // 4,294,967,295), within 64 bits, but the two flares together are
        // past them (2^63 is about 9.22 x 10^18).
        refusal(
            "a tail too wide to work out, a trench 60 in deep at the steepest slope",
            housing::shelf_at(
                kind,
                &stock("deep-side", inches_64(720), inches_64(4096)),
                &side,
                [inches_64(768), inches_64(512)],
                [Length::ZERO, inches_64(512)],
                vec![
                    kerf_core::Setting::new(DEPTH, length(3840)),
                    kerf_core::Setting::new(
                        SLOPE,
                        Value::Slope {
                            rise: u32::MAX,
                            run: 1,
                        },
                    ),
                ],
            ),
            "The tail would be wider at the bottom of the trench than Kerf can work out, and \
             Shelf is only 3/4\" thick: make the neck narrower, the trench shallower or the \
             slope gentler.",
        ),
        refusal(
            "a trench along the grain",
            housing::panel(
                kind,
                &rail,
                &panel,
                [inches_64(704), inches_64(1536)],
                inches_64(16),
                Vec::new(),
            ),
            "This sliding dovetail would run along the grain of Rail. Kerf cuts a sliding \
             dovetail across the grain of the board it is in: for a part along the grain, \
             choose a groove.",
        ),
    ]
}
