// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The half lap: each part keeps a share of the wood where the two lie
//! across each other, cut on one plane so that their faces stay level.
//!
//! One kind for four ways of meeting:
//!
//! - **Cross lap**, parts that pass through each other. Nothing grows:
//!   each loses its share of the wood they share
//!   (`docs/adr/0013-what-a-joint-does-to-a-part.md`), the first from the
//!   face the meeting says it is cut from, the second from the face turned
//!   the other way.
//! - **Corner lap** and **tee lap**, an end against a side, at the other
//!   part's end or away from it. The part that meets grows across the
//!   other, as far as that part is deep, and keeps its share there; the
//!   other loses that space from its face on the same side. The two are
//!   one construction: the notch in the other part runs out past its end
//!   at a corner and stops inside it away from one. So a corner lap whose
//!   other part is lengthened carries on as a tee lap, the same cut where
//!   the parts now meet, and a tee lap brought level with an end becomes a
//!   corner lap.
//! - **Splice lap**, two ends. The first part grows along the second by
//!   the lap's length and keeps its share; the second loses that space
//!   from its end.
//!
//! The share is set by one plane square to the axis across both parts'
//! faces (the *lap axis*). Its depth is how deep the second part is cut,
//! measured from the face it is cut from; the first part keeps, or is
//! left, the rest of the wood the two share along that axis.
//!
//! # What it needs of the parts
//!
//! - A cross lap needs the first part not to stand out past the second on
//!   the face the first is cut from, and the second not past the first on
//!   its own: each cut must open through a face, or the lap would be a
//!   hole closed in on both sides.
//! - A corner or tee lap needs the part that meets to meet with its end,
//!   to lie wholly on the other along that part's grain, and to have its
//!   face level with the other's on the side it keeps. Where the faces are
//!   level on both sides, as for two parts of one thickness, either side
//!   may be kept, and "Lap on the other face" turns it over. Where only one
//!   side is level, that side is kept.
//! - A splice lap needs two parts of the same size across, end to end with
//!   every face level. Its lap is cut across the parts' thickness.
//!
//! Everything else is refused with its reason. A half lap that is mitred,
//! dovetailed or stopped is not in this milestone.
//!
//! # Sources
//!
//! Kumiki's laps (`kumiki/joints/workshop/cross/cross_lap_joint.py`,
//! `corner/plain_corner_lap_joint.py`, `splice/plain_splice_lap_joint.py`,
//! MPL-2.0, as studied in Kerf's research notes
//! `kumiki/03-milestone2-joints.md`, sections 2.5 to 2.7) are the
//! reference for the frame: one depth plane between the face one part is
//! cut from and the face the other is cut from, at half the way by
//! default (its `cut_ratio` of 1/2), the notch the other part's
//! cross-section, and assembly along the plane's normal by the overlap.
//! No code is ported. Kumiki's default splice length, the stock's
//! thickness, is a timber framer's and is not taken.
//!
//! The depth by default is half of the wood the two share along the lap
//! axis: "Most commonly in half lap joints, the members are of the same
//! thickness and half the thickness of each is removed" (Wikipedia, "Half
//! lap", read on 27 December 2026 at <https://en.wikipedia.org/wiki/Half_lap>).
//! For parts of one thickness, level on both faces, that is half of each;
//! for parts of two thicknesses it is half of what they share, which is
//! Kerf's own. It is rounded to the nearest whole 1/16 in, a half going
//! down, so that the two shares stay as even as the grid allows; where
//! that would leave a share of nothing it is the exact half, rounded down
//! to the nanometre. It never depends on the project's units.
//!
//! The length of a splice lap is by default as long as the parts are
//! wide, rounded down to a whole 1/16 in: the square the corner lap of
//! the same stock glues. No source read gives a length for a splice, so
//! this is Kerf's own.
//!
//! A splice lap, and only a splice, carries a note: it is weak in bending,
//! so it is set over a support, or bolted or pegged. The Wood Handbook
//! (FPL-GTR-282, chapter 10, pp. 10-16 and 10-17, at
//! <https://research.fs.usda.gov/download/treesearch/62250.pdf>) asks of a
//! glued end joint, a scarf, "a surface area at least 10 times greater
//! than the cross-sectional area"; a half lap as long as the parts are
//! wide glues far less than that. Turning that into this advice is Kerf's
//! own.

use kerf_core::{Axis, Direction, Face, Joint, Length, Meeting, Value};
use kerf_geom::Extent;

use crate::boxes::{beyond, face, reach_out, shared, size, solid, step, with_face};
use crate::made_up::{self, inches_64, lying, part_at, plus, stock};
use crate::{
    Case, Choice, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind,
    PartCut, Piece, Refusal, Resolved, Says, Site, Step, Values, Variant, says,
};

use super::{
    SIXTEENTH, case, down_to_sixteenth, nearest_sixteenth, refusal, set_length, set_toggle,
};

mod crossing;

use crossing::{Crossing, Notched};

/// The half lap.
#[derive(Debug, Clone, Copy, Default)]
pub struct HalfLap;

/// Keys of the parameters. They never change once a released Kerf has
/// written them.
const DEPTH: &str = "depth";
const FLIP: &str = "other-face";
const LENGTH: &str = "length";

const PARAMS: &[Param] = &[
    Param {
        key: DEPTH,
        label: "Depth",
        help: "How deep the lap is cut into the second part, the one the joint meets or \
               crosses. The first part keeps the rest. Half is the usual rule.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: FLIP,
        label: "Lap on the other face",
        help: "Turns the lap over: the part that meets keeps the wood on its other face. Only \
               where the parts' faces are level on both sides.",
        group: "",
        kind: ParamKind::Toggle,
        only_where_it_applies: false,
    },
    Param {
        key: LENGTH,
        label: "Lap length",
        help: "How far the laps of two parts joined end to end run along each other.",
        group: "Splice",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: NOTCHED,
        label: "Notch cut in",
        help: "Where two timbers cross: both notched, each by part of the depth, is a cross \
               lap; one alone notched is a housing, the other let into it whole and not cut, as \
               a joist over a beam. The notch is as deep as the two overlap where they stand.",
        group: "Crossing",
        kind: ParamKind::Choice(NOTCH_CHOICES),
        only_where_it_applies: true,
    },
    Param {
        key: SHOULDERS,
        label: "Shoulders",
        help: "Where two timbers cross: each notch is cut narrower than the timber it takes, \
               leaving shoulders, and that timber's sides are cut back to pass between them. \
               With one part notched, that is a cogged joint: the other is cut back at its sides \
               to a cog that the narrow notch drops over. Kerf leaves each shoulder an eighth of \
               the width it spans, and at least 1/8 in where that is 1/2 in or more.",
        group: "Crossing",
        kind: ParamKind::Toggle,
        only_where_it_applies: true,
    },
    Param {
        key: MOUTH_FIRST,
        label: "Width of the notch in {first}",
        help: "How wide the notch in {first} is, across {second}, with shoulders: less than \
               {second} is wide by a shoulder on each side.",
        group: "Crossing",
        kind: ParamKind::Length,
        only_where_it_applies: true,
    },
    Param {
        key: MOUTH_SECOND,
        label: "Width of the notch in {second}",
        help: "How wide the notch in {second} is, across {first}, with shoulders: less than \
               {first} is wide by a shoulder on each side.",
        group: "Crossing",
        kind: ParamKind::Length,
        only_where_it_applies: true,
    },
];

/// The keys of the crossing's settings, and the choices of the first.
const NOTCHED: &str = "notched";
const SHOULDERS: &str = "shoulders";
const MOUTH_FIRST: &str = "mouth-first";
const MOUTH_SECOND: &str = "mouth-second";
const BOTH: &str = "both";
const FIRST: &str = "first";
const SECOND: &str = "second";

const NOTCH_CHOICES: &[Choice] = &[
    Choice {
        key: BOTH,
        label: "Both",
    },
    Choice {
        key: FIRST,
        label: "{first}",
    },
    Choice {
        key: SECOND,
        label: "{second}",
    },
];

/// The four ways a half lap meets, as three cuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// Parts that cross.
    Cross,
    /// An end against a side, at that part's end or away from it.
    Tee,
    /// Two ends.
    Splice,
}

/// The joint laid out in the first part's frame.
#[derive(Debug, Clone, Copy)]
struct Layout {
    way: Way,
    /// The first part's box.
    one: Extent,
    /// The second part's box.
    other: Extent,
    /// For a cross lap the way the first part's cut face looks; for the
    /// others the side the first part keeps.
    k: Direction,
    /// The way the first part's end at the joint looks, for a tee or a
    /// splice.
    n: Direction,
    /// How much wood the parts share along the lap axis.
    span: Length,
    /// Whether the lap may be turned over.
    turns: bool,
}

/// How the parts meet for a half lap, with the lap turned over where
/// `flip` and it may be, or why a half lap cannot join them.
fn layout(site: &Site, flip: bool) -> Result<Layout, Says> {
    let (one_id, other_id) = (site.parts[0].part, site.parts[1].part);
    let one = site.own_box(0);
    let other = site.box_in(1, 0);
    let overlap = |axis: Axis| {
        Length::from_nm(
            one.max.along(axis).min(other.max.along(axis)).nm()
                - one.min.along(axis).max(other.min.along(axis)).nm(),
        )
    };
    match site.meeting {
        Meeting::EdgeToEdge { .. } => Err(says![
            one_id,
            " and ",
            other_id,
            " lie side by side. A half lap joins two parts that cross, the end of one part \
             across another, or two ends."
        ]),
        Meeting::Cross { one: member, .. } => {
            let u = member.face.outward();
            let one_out = beyond(face(one, u), face(other, u), u);
            if one_out.is_positive() {
                return Err(closed_in(one_id, other_id, one_out));
            }
            let other_out = beyond(
                face(other, u.reversed()),
                face(one, u.reversed()),
                u.reversed(),
            );
            if other_out.is_positive() {
                return Err(closed_in(other_id, one_id, other_out));
            }
            Ok(Layout {
                way: Way::Cross,
                one,
                other,
                k: u,
                n: u,
                span: overlap(u.axis),
                turns: false,
            })
        }
        Meeting::Butt { meets, .. } | Meeting::Corner { meets, .. } => {
            if !meets.face.is_end() {
                return Err(says![
                    one_id,
                    " meets ",
                    other_id,
                    " with its side, not its end. A half lap joins two parts that cross, the \
                     end of one part across another, or two ends."
                ]);
            }
            let n = meets.face.outward();
            let grain = site.grain_in(1, 0);
            for outward in [Direction::plus(grain), Direction::minus(grain)] {
                let past = beyond(face(one, outward), face(other, outward), outward);
                if past.is_positive() {
                    return Err(says![
                        one_id,
                        " stands ",
                        past,
                        " past the end of ",
                        other_id,
                        ". A half lap needs ",
                        one_id,
                        " to lie wholly across ",
                        other_id,
                        "."
                    ]);
                }
            }
            let c = Axis::ALL
                .into_iter()
                .find(|axis| *axis != n.axis && *axis != grain)
                .unwrap_or(Axis::Y);
            let (up, down) = (Direction::plus(c), Direction::minus(c));
            let level = |outward: Direction| face(one, outward) == face(other, outward);
            let k = match (level(up), level(down)) {
                (true, true) => {
                    if flip {
                        down
                    } else {
                        up
                    }
                }
                (true, false) => up,
                (false, true) => down,
                (false, false) => {
                    let off = |outward: Direction| {
                        Length::from_nm((face(one, outward).nm() - face(other, outward).nm()).abs())
                    };
                    return Err(says![
                        "The faces of ",
                        one_id,
                        " and ",
                        other_id,
                        " are level on neither side, and a half lap needs them level on the \
                         side it is seen from: move ",
                        one_id,
                        " ",
                        off(up),
                        " one way or ",
                        off(down),
                        " the other."
                    ]);
                }
            };
            Ok(Layout {
                way: Way::Tee,
                one,
                other,
                k,
                n,
                span: overlap(c),
                turns: level(up) && level(down),
            })
        }
        Meeting::Splice { one: member, .. } => {
            for outward in [Axis::X, Axis::Y]
                .into_iter()
                .flat_map(|axis| [Direction::plus(axis), Direction::minus(axis)])
            {
                let past = beyond(face(other, outward), face(one, outward), outward);
                if past != Length::ZERO {
                    return Err(says![
                        one_id,
                        " and ",
                        other_id,
                        " are not the same size across, lined up: their sides are ",
                        Length::from_nm(past.nm().abs()),
                        " apart. A splice lap joins two parts of one size end to end, with \
                         every face level."
                    ]);
                }
            }
            let up = Direction::plus(Axis::Y);
            Ok(Layout {
                way: Way::Splice,
                one,
                other,
                k: if flip { up.reversed() } else { up },
                n: member.face.outward(),
                span: size(one, Axis::Y),
                turns: true,
            })
        }
    }
}

/// Why a cross lap cannot be cut where `part` stands out past `past` by
/// `by` on the face it is cut from.
fn closed_in(part: kerf_core::PartId, past: kerf_core::PartId, by: Length) -> Says {
    says![
        part,
        " stands ",
        by,
        " out past ",
        past,
        " on the face ",
        part,
        " is cut from, so its lap would be closed in. Make the faces level there."
    ]
}

/// The values of one joint, read back.
#[derive(Debug, Clone, Copy)]
struct Sizes {
    depth: Length,
    length: Length,
}

fn sizes(values: &Values) -> Sizes {
    Sizes {
        depth: values.length(DEPTH).unwrap_or(Length::ZERO),
        length: values.length(LENGTH).unwrap_or(Length::ZERO),
    }
}

fn flipped(values: &Values) -> bool {
    values.toggle(FLIP).unwrap_or(false)
}

impl JointKind for HalfLap {
    fn key(&self) -> &'static str {
        "half-lap"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Half lap"
    }

    fn about(&self) -> &'static str {
        "Each part cut to half its thickness where they overlap, so that their faces stay \
         level: at a corner, in a tee, where they cross, or end to end. A broad glued face \
         that resists racking."
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        layout(site, false).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        let flip_set = set_toggle(joint, FLIP);
        let Ok(layout) = layout(site, flip_set.unwrap_or(false)) else {
            return Values::default();
        };
        let span = layout.span.nm();
        let half = nearest_sixteenth(Length::from_nm(span.div_euclid(2)));
        let depth_default = if half.is_positive() && half.nm() < span {
            half
        } else {
            Length::from_nm(span.div_euclid(2))
        };
        let depth = set_length(joint, DEPTH).unwrap_or(depth_default);
        let wide = size(layout.one, Axis::X);
        let length =
            set_length(joint, LENGTH).unwrap_or_else(|| down_to_sixteenth(wide).max(SIXTEENTH));
        let along = size(layout.other, layout.n.axis);
        let least = Length::SIXTY_FOURTH_INCH;
        let limits = |most: Length| Limits::Length {
            least,
            most: most.max(least),
        };
        let less_a_mark = |length: Length| Length::from_nm(length.nm() - least.nm());
        let crossing = Crossing::of(&layout, joint);
        let mut values = Values(vec![
            Resolved {
                key: DEPTH,
                value: Value::Length(depth),
                set: set_length(joint, DEPTH).is_some(),
                limits: limits(less_a_mark(layout.span)),
                applies: crossing.notched == Notched::Both,
            },
            Resolved {
                key: FLIP,
                value: Value::Toggle(flip_set.unwrap_or(false)),
                set: flip_set.is_some(),
                limits: Limits::None,
                applies: layout.turns,
            },
            Resolved {
                key: LENGTH,
                value: Value::Length(length),
                set: set_length(joint, LENGTH).is_some(),
                limits: limits(less_a_mark(along)),
                applies: layout.way == Way::Splice,
            },
        ]);
        crossing.resolve(&layout, joint, &mut values);
        values
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let Ok(layout) = layout(site, flipped(values)) else {
            return Vec::new();
        };
        let (one, other) = (site.parts[0].part, site.parts[1].part);
        let sizes = sizes(values);
        let wrong = |about, says| {
            vec![Finding {
                level: Level::Wrong,
                says,
                about,
            }]
        };
        let mut warned = Vec::new();
        if layout.way == Way::Cross {
            let crossing = Crossing::read(values);
            if let Some((about, says)) = crossing.wrong(&layout, [one, other]) {
                return wrong(about, says);
            }
            warned = crossing.warnings(site, &layout, [one, other]);
            if crossing.notched != Notched::Both {
                return warned;
            }
        }
        if !sizes.depth.is_positive() {
            return wrong(DEPTH, says!["The lap's depth must be more than nothing."]);
        }
        if sizes.depth >= layout.span {
            return wrong(
                DEPTH,
                says![
                    "The lap is ",
                    sizes.depth,
                    " deep, but ",
                    one,
                    " and ",
                    other,
                    " share only ",
                    layout.span,
                    " of wood across the joint: make it shallower than that."
                ],
            );
        }
        if layout.way == Way::Splice {
            let along = size(layout.other, layout.n.axis);
            if !sizes.length.is_positive() {
                return wrong(LENGTH, says!["The lap's length must be more than nothing."]);
            }
            if sizes.length > along {
                return wrong(
                    LENGTH,
                    says![
                        "The lap is ",
                        Length::from_nm(sizes.length.nm() - along.nm()),
                        " longer than ",
                        other,
                        "."
                    ],
                );
            }
            if sizes.length == along {
                return wrong(
                    LENGTH,
                    says![
                        "The lap is as long as ",
                        other,
                        ", and would leave it no shoulder."
                    ],
                );
            }
            // True of every splice lap: a note.
            return vec![Finding {
                level: Level::Note,
                says: says![
                    "A half-lap splice is weak in bending: set it over a support, or bolt or peg \
                     it through."
                ],
                about: super::WHOLE,
            }];
        }
        warned
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let layout = layout(site, flipped(values))?;
        let sizes = sizes(values);
        let fault = |_| says!["Kerf could not build the shape of the lap. Please report it."];
        let lap = |extent: Extent| solid(extent).map_err(fault);
        let carried = |extent: Extent| site.carry(reach_out(extent, layout.other), 0, 1);
        if layout.way == Way::Cross && !Crossing::read(values).plain() {
            return Crossing::read(values).cut(site, &layout, sizes.depth);
        }
        if layout.way == Way::Cross {
            let u = layout.k;
            // Both are cut from the wood they share; the plane is the
            // second part's cut face moved in by the depth.
            let both = shared(layout.one, layout.other).ok_or_else(|| {
                says!["Kerf could not find the wood these parts share. Please report it."]
            })?;
            let plane = step(face(layout.other, u.reversed()), sizes.depth, u);
            let mine = with_face(both, u.reversed(), plane);
            let theirs = with_face(both, u, plane);
            return Ok(JointResult {
                cuts: [
                    PartCut {
                        grows: Vec::new(),
                        removes: vec![Piece {
                            label: "lap",
                            solid: lap(reach_out(mine, layout.one))?,
                        }],
                    },
                    PartCut {
                        grows: Vec::new(),
                        removes: vec![Piece {
                            label: "lap",
                            solid: lap(carried(theirs))?,
                        }],
                    },
                ],
                voids: Vec::new(),
                accessories: Vec::new(),
                steps: vec![Step {
                    moves: 0,
                    along: u.reversed(),
                    travel: layout.span,
                }],
            });
        }
        // The first part grows past its end: across the second part for a
        // tee, by the lap's length for a splice.
        let n = layout.n;
        let shoulder = face(layout.one, n);
        let by = if layout.way == Way::Splice {
            sizes.length
        } else {
            size(layout.other, n.axis)
        };
        let reach = with_face(
            with_face(layout.one, n, step(shoulder, by, n)),
            n.reversed(),
            shoulder,
        );
        let k = layout.k;
        let plane = step(face(layout.other, k), sizes.depth, k.reversed());
        let kept = with_face(reach, k.reversed(), plane);
        Ok(JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face: Face::looking(n),
                        by,
                        keeps: vec![Piece {
                            label: "lap",
                            solid: lap(kept)?,
                        }],
                    }],
                    removes: Vec::new(),
                },
                PartCut {
                    grows: Vec::new(),
                    removes: vec![Piece {
                        label: "lap",
                        solid: lap(carried(kept))?,
                    }],
                },
            ],
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: k,
                travel: sizes.depth,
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
        let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
        vec![
            Variant {
                name: "Cross-lap housing",
                about: "Where two timbers cross, a notch in one takes the other whole, and the \
                        other is not cut in return: a joist notched where it sits on a wall \
                        plate or a beam, or a beam notched to take a joist. Carpenters call it \
                        notching. The notch is as deep as the two overlap where they stand; it \
                        locates each on the other and leaves the timber that is not cut its full \
                        depth. Kerf cuts the notch in the part picked first, and \"Notch cut in\" \
                        turns it over.",
                settings: vec![set(NOTCHED, Value::Choice(FIRST.to_owned()))],
                case: HOUSING_CASE,
            },
            Variant {
                name: "Shouldered cross lap",
                about: "A cross lap whose notches are each narrower than the timber they take, \
                        so that each timber's sides are cut back to pass between the other's \
                        shoulders, the corners between divided on the diagonals. The form is \
                        Kumiki's; no carpentry book Kerf read describes it. Where the two lie \
                        flush it leaves less wood at the crossing than a plain cross lap: two 4 \
                        in squares are each left 3 in by 2 in there, where a plain cross lap \
                        leaves 4 in by 2 in. Kerf leaves each shoulder an eighth of the width it \
                        spans, and at least 1/8 in where that is 1/2 in or more.",
                settings: vec![set(SHOULDERS, Value::Toggle(true))],
                case: SHOULDERED_CASE,
            },
            Variant {
                name: "Cogged joint",
                about: "Where a timber that is carried crosses the timber that carries it, as a \
                        joist on a wall plate or a binder, the carrying timber is let in at each \
                        side by a shallow notch, leaving a cog standing between them, and a \
                        narrow notch in the carried timber drops over the cog. Each is located \
                        on the other, and \"The upper beam is kept at its full thickness at the \
                        point of support, and is therefore slightly stronger than when notched\" \
                        (Fidler). Kerf centres the cog across the carrying timber, where Fidler \
                        keeps it narrow and toward the inside on a wall plate, and leaves each \
                        side notch an eighth of the carrying timber's width. Kerf cuts the \
                        narrow notch in the part picked first, and \"Notch cut in\" turns it \
                        over. In Japanese work, watari ago.",
                settings: vec![
                    set(NOTCHED, Value::Choice(FIRST.to_owned())),
                    set(SHOULDERS, Value::Toggle(true)),
                ],
                case: COG_CASE,
            },
        ]
    }
}

/// The cases that are the pictures of the half lap's entries, counted from
/// nothing.
const HOUSING_CASE: usize = 19;
const SHOULDERED_CASE: usize = 20;
const COG_CASE: usize = 21;

/// Two timbers crossing in the middle of each other, `length`
/// sixty-fourths long each: the first, named `names[0]`, along the world's
/// X, the second along Y, each on edge with its width up Z from `z`, or
/// lying flat with its thickness up Z from `z`.
fn timbers_crossing(
    kind: &HalfLap,
    stocks: [&kerf_core::Stock; 2],
    names: [&str; 2],
    z: [i64; 2],
    length: i64,
    on_edge: bool,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    timbers_crossing_on(kind, stocks, names, z, length, [on_edge, false], settings)
}

/// [`timbers_crossing`], with `[on_edge, turned]`: turned, the first runs
/// along the world's Y and the second along X, so that the second's sides
/// face the camera of the library's pictures.
fn timbers_crossing_on(
    kind: &HalfLap,
    stocks: [&kerf_core::Stock; 2],
    names: [&str; 2],
    z: [i64; 2],
    length: i64,
    [on_edge, turned]: [bool; 2],
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    let [one, other] = stocks;
    let (first_axis, second_axis) = if turned {
        (Axis::Y, Axis::X)
    } else {
        (Axis::X, Axis::Y)
    };
    let (up, across) = if on_edge {
        (plus(Axis::Z), plus(Axis::Z))
    } else {
        (plus(second_axis), plus(first_axis))
    };
    let along_first = lying(up, plus(first_axis)).ok_or("no facing")?;
    let along_second = lying(across, plus(second_axis)).ok_or("no facing")?;
    let wide = |stock: &kerf_core::Stock| {
        if on_edge {
            stock.thickness.starting()
        } else {
            stock.width.starting()
        }
    };
    let middle = |stock: &kerf_core::Stock| {
        Length::from_nm(inches_64(length).nm() / 2 - wide(stock).nm() / 2)
    };
    let at = |axis: Axis, across_it: Length, height: i64| {
        kerf_core::Point3::new(Length::ZERO, Length::ZERO, inches_64(height)).with(axis, across_it)
    };
    let parts = vec![
        part_at(
            1,
            names[0],
            one,
            inches_64(length),
            along_first,
            at(second_axis, middle(one), z[0]),
        ),
        part_at(
            2,
            names[1],
            other,
            inches_64(length),
            along_second,
            at(first_axis, middle(other), z[1]),
        ),
    ];
    made_up::joined(kind, stocks_of(one, other), parts, settings)
}

/// A rail lying flat with its bottom end on the right edge of a stile that
/// lies flat along the world's Y, its box from the world's origin. The
/// rail runs along the world's +X, its width along Y from `y`, its
/// thickness up Z from `z`.
fn frame(
    kind: &HalfLap,
    stocks: [&kerf_core::Stock; 2],
    lengths: [i64; 2],
    y: i64,
    z: i64,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    let [rail, stile] = stocks;
    let along_x = lying(plus(Axis::Y), plus(Axis::X)).ok_or("no facing")?;
    let along_y = lying(plus(Axis::X), plus(Axis::Y)).ok_or("no facing")?;
    let parts = vec![
        part_at(
            1,
            "Rail",
            rail,
            inches_64(lengths[0]),
            along_x,
            kerf_core::Point3::new(stile.width.starting(), inches_64(y), inches_64(z)),
        ),
        part_at(
            2,
            "Stile",
            stile,
            inches_64(lengths[1]),
            along_y,
            kerf_core::Point3::default(),
        ),
    ];
    made_up::joined(kind, stocks_of(rail, stile), parts, settings)
}

/// The frame of [`frame`] stood up, as its picture shows it: the stile
/// standing from the world's origin, the rail running along the world's +X
/// from its right edge with its width upright from `z`, both with their
/// thickness along the world's Y, so that the laps stand upright and the
/// parts come apart sideways.
fn frame_upright(
    kind: &HalfLap,
    stocks: [&kerf_core::Stock; 2],
    lengths: [i64; 2],
    z: i64,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    let [rail, stile] = stocks;
    let along_x = lying(plus(Axis::Z), plus(Axis::X)).ok_or("no facing")?;
    let upright = lying(plus(Axis::X), plus(Axis::Z)).ok_or("no facing")?;
    let parts = vec![
        part_at(
            1,
            "Rail",
            rail,
            inches_64(lengths[0]),
            along_x,
            kerf_core::Point3::new(stile.width.starting(), Length::ZERO, inches_64(z)),
        ),
        part_at(
            2,
            "Stile",
            stile,
            inches_64(lengths[1]),
            upright,
            kerf_core::Point3::default(),
        ),
    ];
    made_up::joined(kind, stocks_of(rail, stile), parts, settings)
}

/// Two parts crossing in the middle, 24 in long each: the first along the
/// world's X, the second along Y, each lying flat with its thickness up Z
/// from `z`, or standing on edge with its width up Z from `z`.
fn crossing(
    kind: &HalfLap,
    stocks: [&kerf_core::Stock; 2],
    z: [i64; 2],
    on_edge: bool,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    let [one, other] = stocks;
    let up = if on_edge {
        plus(Axis::Z)
    } else {
        plus(Axis::Y)
    };
    let across = if on_edge {
        plus(Axis::Z)
    } else {
        plus(Axis::X)
    };
    let along_x = lying(up, plus(Axis::X)).ok_or("no facing")?;
    let along_y = lying(across, plus(Axis::Y)).ok_or("no facing")?;
    // Across the other's length: its width lying flat, its thickness on
    // edge.
    let wide = |stock: &kerf_core::Stock| {
        if on_edge {
            stock.thickness.starting()
        } else {
            stock.width.starting()
        }
    };
    let middle =
        |stock: &kerf_core::Stock| Length::from_nm(inches_64(768).nm() - wide(stock).nm() / 2);
    let parts = vec![
        part_at(
            1,
            "Rail",
            one,
            inches_64(1536),
            along_x,
            kerf_core::Point3::new(Length::ZERO, middle(one), inches_64(z[0])),
        ),
        part_at(
            2,
            "Stile",
            other,
            inches_64(1536),
            along_y,
            kerf_core::Point3::new(middle(other), Length::ZERO, inches_64(z[1])),
        ),
    ];
    made_up::joined(kind, stocks_of(one, other), parts, settings)
}

/// Two parts end to end along the world's X, each lying flat, the first
/// `lengths[0]` long from the origin and the second from where it ends.
fn spliced(
    kind: &HalfLap,
    stocks: [&kerf_core::Stock; 2],
    lengths: [i64; 2],
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    let [one, other] = stocks;
    let along_x = lying(plus(Axis::Y), plus(Axis::X)).ok_or("no facing")?;
    let parts = vec![
        part_at(
            1,
            "Left",
            one,
            inches_64(lengths[0]),
            along_x,
            kerf_core::Point3::default(),
        ),
        part_at(
            2,
            "Right",
            other,
            inches_64(lengths[1]),
            along_x,
            kerf_core::Point3::new(inches_64(lengths[0]), Length::ZERO, Length::ZERO),
        ),
    ];
    made_up::joined(kind, stocks_of(one, other), parts, settings)
}

/// The stock of two parts, once where they share it.
fn stocks_of(one: &kerf_core::Stock, other: &kerf_core::Stock) -> Vec<kerf_core::Stock> {
    if one.id == other.id {
        vec![one.clone()]
    } else {
        vec![one.clone(), other.clone()]
    }
}

/// The made-up joints of this kind.
fn cases(kind: &HalfLap) -> Vec<Case> {
    // Made-up stock on the 1/64 in grid, from thin boards to heavy
    // timbers; the odd ones put a part off centre by half a nanometre.
    let frame_stock = stock("frame", inches_64(192), inches_64(48));
    let thin_rail = stock("thin-rail", inches_64(192), inches_64(32));
    let odd = stock("odd", inches_64(191), inches_64(47));
    let thin = stock("thin", inches_64(131), inches_64(13));
    let divider = stock("divider", inches_64(224), inches_64(16));
    let timber = stock("timber", inches_64(384), inches_64(384));
    let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
    let length = |sixty_fourths| Value::Length(inches_64(sixty_fourths));
    let same = [&frame_stock, &frame_stock];
    let mut found = vec![
        case(
            "corner lap, a frame standing up",
            frame_upright(kind, same, [1152, 1536], 1344, Vec::new()),
        ),
        case(
            "corner lap, a frame laid flat",
            frame(kind, same, [1152, 1536], 1344, 0, Vec::new()),
        ),
        case(
            "tee lap, a rail across the middle of a stile",
            frame(kind, same, [1152, 1536], 600, 0, Vec::new()),
        ),
        case(
            "tee lap turned over",
            frame(
                kind,
                same,
                [1152, 1536],
                600,
                0,
                vec![set(FLIP, Value::Toggle(true))],
            ),
        ),
        case(
            "tee lap, a thinner rail level with the top of the stile",
            frame(
                kind,
                [&thin_rail, &frame_stock],
                [1152, 1536],
                600,
                16,
                Vec::new(),
            ),
        ),
        case(
            "tee lap, the shallowest lap, 1/64 in",
            frame(
                kind,
                same,
                [1152, 1536],
                600,
                0,
                vec![set(DEPTH, length(1))],
            ),
        ),
        case(
            "tee lap, the deepest lap, 1/64 in short of through",
            frame(
                kind,
                same,
                [1152, 1536],
                600,
                0,
                vec![set(DEPTH, length(47))],
            ),
        ),
        case(
            "corner lap, odd sizes",
            frame(kind, [&odd, &odd], [1151, 1535], 1344, 0, Vec::new()),
        ),
        case(
            "corner lap, heavy timbers",
            frame(kind, [&timber, &timber], [4000, 5000], 4616, 0, Vec::new()),
        ),
        case(
            "cross lap, two rails laid flat",
            crossing(kind, same, [0, 0], false, Vec::new()),
        ),
        case(
            "cross lap, dividers on edge",
            crossing(kind, [&divider, &divider], [0, 0], true, Vec::new()),
        ),
        case(
            "cross lap, a thinner part level on top",
            crossing(kind, [&frame_stock, &thin_rail], [0, 16], false, Vec::new()),
        ),
        case(
            "cross lap, odd sizes",
            crossing(kind, [&odd, &odd], [0, 0], false, Vec::new()),
        ),
        case(
            "cross lap, heavy timbers",
            crossing(kind, [&timber, &timber], [0, 0], false, Vec::new()),
        ),
        case(
            "splice lap, two rails end to end",
            spliced(kind, same, [1152, 1152], Vec::new()),
        ),
        case(
            "splice lap turned over, the shortest lap",
            spliced(
                kind,
                same,
                [1152, 1152],
                vec![set(FLIP, Value::Toggle(true)), set(LENGTH, length(1))],
            ),
        ),
        case(
            "splice lap, the longest lap",
            spliced(kind, same, [1152, 1152], vec![set(LENGTH, length(1151))]),
        ),
        case(
            "splice lap, thin odd boards",
            spliced(kind, [&thin, &thin], [801, 803], Vec::new()),
        ),
        case(
            "splice lap, heavy timbers",
            spliced(kind, [&timber, &timber], [6000, 6000], Vec::new()),
        ),
    ];
    found.extend(crossings(kind));
    found
}

/// The crossings with one part notched or with shoulders, after the first
/// nineteen cases: the entries' pictures first, short timbers on edge or
/// flat, the lap's axis upright, so that the lower part comes away down
/// and the camera above sees its notch and the cut-back sides.
fn crossings(kind: &HalfLap) -> Vec<Case> {
    let beam = stock("beam", inches_64(384), inches_64(256));
    let joist = stock("joist", inches_64(384), inches_64(128));
    let upper = stock("upper-beam", inches_64(384), inches_64(192));
    let square = stock("square", inches_64(256), inches_64(256));
    let small = stock("small-square", inches_64(192), inches_64(192));
    let odd = stock("odd-beam", inches_64(383), inches_64(255));
    let odd_joist = stock("odd-joist", inches_64(381), inches_64(127));
    let heavy = stock("heavy-beam", inches_64(640), inches_64(512));
    let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
    let notched = |key: &str| set(NOTCHED, Value::Choice(key.to_owned()));
    let shoulders = || set(SHOULDERS, Value::Toggle(true));
    let names = ["Beam", "Joist"];
    let upper_first = ["Upper", "Lower"];
    vec![
        case(
            "cross-lap housing, a joist let 1 1/2 in into a beam",
            timbers_crossing(
                kind,
                [&beam, &joist],
                names,
                [0, 288],
                768,
                true,
                vec![notched(FIRST)],
            ),
        ),
        case(
            "shouldered cross lap, two 4 in squares flush",
            timbers_crossing(
                kind,
                [&square, &square],
                ["Rail", "Stile"],
                [0, 0],
                768,
                false,
                vec![shoulders()],
            ),
        ),
        case(
            "cogged joint, the first part notched over a cog in the second, 1 1/2 in deep",
            timbers_crossing_on(
                kind,
                [&upper, &beam],
                upper_first,
                [288, 0],
                768,
                [true, true],
                vec![notched(FIRST), shoulders()],
            ),
        ),
        case(
            "cross-lap housing in the second part, the joist above it first",
            timbers_crossing(
                kind,
                [&joist, &beam],
                ["Joist", "Beam"],
                [288, 0],
                768,
                true,
                vec![notched(SECOND)],
            ),
        ),
        case(
            "cross-lap housing, odd sizes",
            timbers_crossing(
                kind,
                [&odd, &odd_joist],
                names,
                [0, 288],
                767,
                true,
                vec![notched(FIRST)],
            ),
        ),
        case(
            "cross-lap housing, heavy timbers",
            timbers_crossing(
                kind,
                [&heavy, &beam],
                names,
                [0, 512],
                1536,
                true,
                vec![notched(FIRST)],
            ),
        ),
        case(
            "shouldered cross lap, odd sizes",
            timbers_crossing(
                kind,
                [&odd, &odd],
                ["Rail", "Stile"],
                [0, 0],
                767,
                false,
                vec![shoulders()],
            ),
        ),
        case(
            "shouldered cross lap, one notch full width and one 1 in",
            timbers_crossing(
                kind,
                [&square, &square],
                ["Rail", "Stile"],
                [0, 0],
                768,
                false,
                vec![
                    shoulders(),
                    set(MOUTH_FIRST, Value::Length(inches_64(256))),
                    set(MOUTH_SECOND, Value::Length(inches_64(64))),
                ],
            ),
        ),
        case(
            "shouldered cross lap, a smaller square level on top",
            timbers_crossing(
                kind,
                [&square, &small],
                ["Rail", "Stile"],
                [0, 64],
                768,
                false,
                vec![shoulders()],
            ),
        ),
        case(
            "shouldered cross lap, heavy timbers",
            timbers_crossing(
                kind,
                [&heavy, &heavy],
                ["Rail", "Stile"],
                [0, 0],
                1536,
                true,
                vec![shoulders()],
            ),
        ),
        case(
            "cog, odd sizes",
            timbers_crossing(
                kind,
                [&odd_joist, &odd],
                upper_first,
                [319, 0],
                767,
                true,
                vec![notched(FIRST), shoulders()],
            ),
        ),
        case(
            "cog, heavy timbers, the cog's notch in the second part",
            timbers_crossing(
                kind,
                [&beam, &heavy],
                upper_first,
                [576, 0],
                1536,
                true,
                vec![notched(SECOND), shoulders()],
            ),
        ),
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &HalfLap) -> Vec<Refusal> {
    let frame_stock = stock("frame", inches_64(192), inches_64(48));
    let wide = stock("wide", inches_64(208), inches_64(48));
    let thin_rail = stock("thin-rail", inches_64(192), inches_64(32));
    let square = stock("square", inches_64(256), inches_64(256));
    let same = [&frame_stock, &frame_stock];
    let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
    let side_by_side = {
        let along_y = lying(plus(Axis::X), plus(Axis::Y)).unwrap_or_default();
        let parts = vec![
            part_at(
                1,
                "Left",
                &frame_stock,
                inches_64(1536),
                along_y,
                kerf_core::Point3::default(),
            ),
            part_at(
                2,
                "Right",
                &frame_stock,
                inches_64(1536),
                along_y,
                kerf_core::Point3::new(inches_64(192), Length::ZERO, Length::ZERO),
            ),
        ];
        made_up::joined(kind, vec![frame_stock.clone()], parts, Vec::new())
    };
    let laid_on = {
        let along_x = lying(plus(Axis::Y), plus(Axis::X)).unwrap_or_default();
        let along_y = lying(plus(Axis::X), plus(Axis::Y)).unwrap_or_default();
        let parts = vec![
            part_at(
                1,
                "Batten",
                &thin_rail,
                inches_64(1536),
                along_x,
                kerf_core::Point3::new(Length::ZERO, inches_64(600), inches_64(48)),
            ),
            part_at(
                2,
                "Board",
                &wide,
                inches_64(1536),
                along_y,
                kerf_core::Point3::new(inches_64(600), Length::ZERO, Length::ZERO),
            ),
        ];
        made_up::joined(kind, stocks_of(&thin_rail, &wide), parts, Vec::new())
    };
    vec![
        refusal(
            "boards side by side",
            side_by_side,
            "Left and Right lie side by side. A half lap joins two parts that cross, the end \
             of one part across another, or two ends.",
        ),
        refusal(
            "a batten laid on a board",
            laid_on,
            "Batten meets Board with its side, not its end. A half lap joins two parts that \
             cross, the end of one part across another, or two ends.",
        ),
        refusal(
            "a rail level with the stile on neither face",
            frame(kind, same, [1152, 1536], 600, 8, Vec::new()),
            "The faces of Rail and Stile are level on neither side, and a half lap needs them \
             level on the side it is seen from: move Rail 1/8\" one way or 1/8\" the other.",
        ),
        refusal(
            "a rail past the end of the stile",
            frame(kind, same, [1152, 1536], 1360, 0, Vec::new()),
            "Rail stands 1/4\" past the end of Stile. A half lap needs Rail to lie wholly \
             across Stile.",
        ),
        refusal(
            "a lap as deep as the parts are thick",
            frame(
                kind,
                same,
                [1152, 1536],
                600,
                0,
                vec![set(DEPTH, Value::Length(inches_64(48)))],
            ),
            "The lap is 3/4\" deep, but Rail and Stile share only 3/4\" of wood across the \
             joint: make it shallower than that.",
        ),
        refusal(
            "a thin part crossing inside a thick one",
            crossing(kind, [&frame_stock, &thin_rail], [0, 8], false, Vec::new()),
            "Rail stands 1/8\" out past Stile on the face Rail is cut from, so its lap would \
             be closed in. Make the faces level there.",
        ),
        refusal(
            "a splice of two widths",
            spliced(kind, [&frame_stock, &wide], [1152, 1152], Vec::new()),
            "Left and Right are not the same size across, lined up: their sides are 1/4\" \
             apart. A splice lap joins two parts of one size end to end, with every face \
             level.",
        ),
        refusal(
            "a splice lap as long as the part it laps",
            spliced(
                kind,
                same,
                [1152, 1152],
                vec![set(LENGTH, Value::Length(inches_64(1152)))],
            ),
            "The lap is as long as Right, and would leave it no shoulder.",
        ),
        refusal(
            "a housing for a joist that passes right through the beam",
            timbers_crossing(
                kind,
                [&square, &square],
                ["Beam", "Joist"],
                [0, 0],
                768,
                false,
                vec![set(NOTCHED, Value::Choice(FIRST.to_owned()))],
            ),
            "Joist passes right through Beam, so a notch to take it whole would cut Beam in \
             two: notch both, or move Joist so that it overlaps Beam by part of its depth.",
        ),
        refusal(
            "a housing in the second part, the first right through it",
            timbers_crossing(
                kind,
                [&square, &square],
                ["Joist", "Beam"],
                [0, 0],
                768,
                false,
                vec![set(NOTCHED, Value::Choice(SECOND.to_owned()))],
            ),
            "Joist passes right through Beam, so a notch to take it whole would cut Beam in \
             two: notch both, or move Joist so that it overlaps Beam by part of its depth.",
        ),
        refusal(
            "a shouldered notch wider than the timber it takes",
            timbers_crossing(
                kind,
                [&square, &square],
                ["Rail", "Stile"],
                [0, 0],
                768,
                false,
                vec![
                    set(SHOULDERS, Value::Toggle(true)),
                    set(MOUTH_FIRST, Value::Length(inches_64(320))),
                ],
            ),
            "The notch in Rail is 1\" wider than Stile: make it no wider than Stile is.",
        ),
        refusal(
            "a shouldered notch of nothing",
            timbers_crossing(
                kind,
                [&square, &square],
                ["Rail", "Stile"],
                [0, 0],
                768,
                false,
                vec![
                    set(SHOULDERS, Value::Toggle(true)),
                    set(MOUTH_SECOND, Value::Length(Length::ZERO)),
                ],
            ),
            "The notch in Stile must be more than nothing wide.",
        ),
    ]
}
