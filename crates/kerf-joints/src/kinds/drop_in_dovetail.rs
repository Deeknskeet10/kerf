// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The drop-in dovetail: the end of a beam cut to a dovetail that drops
//! from above into a matching socket in the side of another, held against
//! pulling out, lifted out the way it went in. In Japanese work, ari
//! otoshi.
//!
//! # How it is cut and what holds it
//!
//! A joist's or a beam's end stands on the side of a girder, a sill or a
//! plate, the two lying square to each other with one face of each level:
//! the top, which is the face the dovetail drops in from. The beam grows a
//! tail past its end (`docs/adr/0013-what-a-joint-does-to-a-part.md`):
//! seen from above it widens away from the beam, from its neck at the
//! girder's face to its wide end, as deep from the level face as the joint
//! says. The girder has the same shape cut as a socket, open at the top
//! and at its face. The beam below the tail butts the girder's face. The
//! flare is what holds: "The flare stops the end pulling out" (Kumiki's
//! sheet, `joints/dropin-dovetail-butt-joint.md`), and the beam comes out
//! only the way it went in, lifted along the level face's outward
//! direction until the tail has left the socket.
//!
//! Optionally the beam's whole end is housed as well, a short way into the
//! girder, with the tail beyond: Kumiki's `receiving_timber_shoulder_inset`
//! (`kumiki/joints/workshop/butt/dropin_dovetail_butt_joint.py`, MPL-2.0, at
//! commit `48d8048`). It is the housed joint's cut (`super::housed`) with
//! the tail on from its floor, so it is a setting here, nothing by
//! default. Housed, the beam lifts out until the housed end has left the
//! housing, as far as the beam meets the girder.
//!
//! The beam must lie wholly on the girder along the girder's length, and
//! the two must be level on the face the tail drops from; where they are
//! level on both, "Dovetail from the other face" turns it over. A part
//! that is turned over by a mirror keeps its own section, so the setting
//! carries over as it is (`docs/adr/0017-a-mirrored-copy.md`).
//!
//! # Its sizes
//!
//! - The slope, by the dovetail's own rule (`super::dovetail`, which has
//!   the sources): 1 in 8 where the beam is a hardwood, 1 in 6 where it is
//!   a softwood or a panel, chosen by the species (`crate::Seen::wood`); a
//!   note outside 1 in 4 to 1 in 8, and as steep as one in one or steeper
//!   refused. It is a ratio, never an angle: Kumiki's `large = small +
//!   2*length*tan(angle)` is worked as the flare on each side, the tail's
//!   length times the rise over the run, to the nearest nanometre, a half
//!   going up, so the tail's sides and the socket's run through the same
//!   points.
//! - The depth, from the level face: half the beam's depth there, to the
//!   nearest 1/16 in, Kumiki's default ("If None, defaults to half the
//!   timber dimension").
//! - The length into the girder: half the girder's depth along the beam,
//!   rounded down to a whole 1/16 in. That is Kerf's own; Kumiki takes the
//!   length as given, 4 in in its example on 4 by 5 in timbers
//!   (`patterns/butt/dropin_dovetail_butt_joint_patterns.py`), and no
//!   other source read gives one.
//! - The tail's width at its wide end: three quarters of the beam's width,
//!   to the nearest 1/16 in, the share of Kumiki's example, 3 in at the end
//!   of a tail 1 1/2 in at its neck flaring 3/16 of its 4 in length each
//!   side, on a 4 in timber. The neck is that less the flare on each side.
//!   Taking the example's share for every beam is Kerf's own.
//!
//! What is not modelled: a tail set off the beam's centre (Kumiki's
//! lateral offset), the pegs or wedges sometimes driven beside it, and a
//! dovetail that drops along the girder's grain, which Kumiki refuses too.
//! The socket is drawn with square corners, as a chisel leaves them.

use kerf_core::{Axis, Direction, Face, Joint, Length, Meeting, Point3, Value};
use kerf_geom::{Extent, Prism, Solid};

use crate::boxes::{beyond, face, reach_out, size, solid, step, with_face};
use crate::made_up::{self, inches_64, lying, part_at, plus, stock};
use crate::{
    Case, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind, PartCut, Piece,
    Refusal, Resolved, Says, Site, Step, Values, says,
};

use super::dovetail::{default_slope, nearest_up};
use super::{
    SIXTEENTH, case, down_to_sixteenth, nearest_sixteenth, refusal, set_length, set_toggle,
};

/// The drop-in dovetail.
#[derive(Debug, Clone, Copy, Default)]
pub struct DropInDovetail;

/// The keys of the parameters. They never change once a released Kerf has
/// written them.
const DEPTH: &str = "depth";
const LENGTH: &str = "length";
const WIDE: &str = "wide-end";
const SLOPE: &str = "slope";
const HOUSING: &str = "housing";
const FLIP: &str = "other-face";

const PARAMS: &[Param] = &[
    Param {
        key: DEPTH,
        label: "Depth",
        help: "How far down from the face it drops in from the dovetail is cut: half the beam's \
               depth by default. The beam below it butts the other timber.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: LENGTH,
        label: "Length",
        help: "How far the dovetail reaches into the timber it drops into, from that timber's \
               face, or from the floor of the housing where the end is housed.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: WIDE,
        label: "Width at the end",
        help: "How wide the dovetail is at its end, where it is widest. It narrows by the slope \
               on each side to its neck at the face of the other timber.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: SLOPE,
        label: "Slope",
        help: "How steeply the dovetail's sides flare: across for so far along. By convention 1 \
               in 6 in softwood and 1 in 8 in hardwood, as for any dovetail.",
        group: "",
        kind: ParamKind::Slope,
        only_where_it_applies: false,
    },
    Param {
        key: HOUSING,
        label: "Housed by",
        help: "How far the beam's whole end is let into the other timber as well, with the \
               dovetail beyond: a housing to bear on and to hide the joint. Nothing by default.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: FLIP,
        label: "Dovetail from the other face",
        help: "Turns the dovetail over, to drop in from the other face. Only where the two \
               timbers are level on both faces.",
        group: "",
        kind: ParamKind::Toggle,
        only_where_it_applies: false,
    },
];

/// The joint laid out in the beam's frame.
#[derive(Debug, Clone, Copy)]
struct Layout {
    /// The beam's box.
    one: Extent,
    /// The other timber's box.
    other: Extent,
    /// Where the two touch, with no size along `n`.
    mouth: Extent,
    /// The way the beam's end looks.
    n: Direction,
    /// The way the dovetail lifts out: the level face it drops in from.
    k: Direction,
    /// The axis across the dovetail: the other timber's grain.
    w: Axis,
    /// Whether the dovetail may be turned over.
    turns: bool,
}

/// How a drop-in dovetail joins the parts of `site`, turned over where
/// `flip` and it may be, or why it cannot.
fn layout(site: &Site, flip: bool) -> Result<Layout, Says> {
    let (one_id, other_id) = (site.parts[0].part, site.parts[1].part);
    let meets = match site.meeting {
        Meeting::Butt { meets, .. } | Meeting::Corner { meets, .. } => meets,
        Meeting::Cross { .. } => {
            return Err(says![
                one_id,
                " and ",
                other_id,
                " pass through each other. A drop-in dovetail needs the end of one against the \
                 side of the other: move them apart so that they touch."
            ]);
        }
        Meeting::Splice { .. } | Meeting::EdgeToEdge { .. } => {
            return Err(says![
                one_id,
                " and ",
                other_id,
                " do not meet end to side. A drop-in dovetail drops the end of one timber into \
                 the side of another."
            ]);
        }
    };
    if !meets.face.is_end() {
        return Err(says![
            one_id,
            " meets ",
            other_id,
            " with its side, not its end. A drop-in dovetail is cut on the end of a timber."
        ]);
    }
    let n = meets.face.outward();
    let one = site.own_box(0);
    let other = site.box_in(1, 0);
    let w = site.grain_in(1, 0);
    for outward in [Direction::plus(w), Direction::minus(w)] {
        let past = beyond(face(one, outward), face(other, outward), outward);
        if past.is_positive() {
            return Err(says![
                one_id,
                " stands ",
                past,
                " past the end of ",
                other_id,
                ". A drop-in dovetail needs ",
                one_id,
                " to lie wholly on the side of ",
                other_id,
                "."
            ]);
        }
    }
    let c = Axis::ALL
        .into_iter()
        .find(|axis| *axis != n.axis && *axis != w)
        .unwrap_or(Axis::X);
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
            return Err(says![
                one_id,
                " and ",
                other_id,
                " are level on neither face, and a drop-in dovetail drops in from a face \
                 where the two are level: move ",
                one_id,
                " so that its top is level with the top of ",
                other_id,
                "."
            ]);
        }
    };
    Ok(Layout {
        one,
        other,
        mouth: site.shared(0),
        n,
        k,
        w,
        turns: level(up) && level(down),
    })
}

/// How far each side of the tail flares over `length`, to the nearest
/// nanometre, a half going up.
fn flare(length: Length, (rise, run): (u32, u32)) -> i64 {
    if run == 0 || length.nm() <= 0 {
        return 0;
    }
    let found = nearest_up(i128::from(length.nm()) * i128::from(rise), i128::from(run));
    i64::try_from(found).unwrap_or(i64::MAX / 4)
}

/// The joint's sizes, read back.
#[derive(Debug, Clone, Copy)]
struct Sizes {
    depth: Length,
    length: Length,
    wide: Length,
    slope: (u32, u32),
    housing: Length,
}

fn sizes(values: &Values) -> Sizes {
    Sizes {
        depth: values.length(DEPTH).unwrap_or_default(),
        length: values.length(LENGTH).unwrap_or_default(),
        wide: values.length(WIDE).unwrap_or_default(),
        slope: values.slope(SLOPE).unwrap_or((1, 8)),
        housing: values.length(HOUSING).unwrap_or_default(),
    }
}

fn flipped(values: &Values) -> bool {
    values.toggle(FLIP).unwrap_or(false)
}

impl JointKind for DropInDovetail {
    fn key(&self) -> &'static str {
        "drop-in-dovetail"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Drop-in dovetail"
    }

    fn about(&self) -> &'static str {
        "The end of a joist or a beam cut to a dovetail that drops from above into a matching \
         socket in the side of a girder, a sill or a plate, the two level on top. The flare \
         holds it against pulling out; it lifts out the way it went in. The whole end can be \
         housed as well. The socket is drawn square; pegs are not drawn. In Japanese work, ari \
         otoshi."
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        layout(site, false).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        let flip = set_toggle(joint, FLIP);
        let Ok(layout) = layout(site, flip.unwrap_or(false)) else {
            return Values::default();
        };
        let n = layout.n;
        let deep = size(layout.mouth, layout.k.axis);
        let beam_deep = size(layout.one, layout.k.axis);
        let across = size(layout.one, layout.w);
        let into = size(layout.other, n.axis);
        let depth_default = nearest_sixteenth(Length::from_nm(beam_deep.nm() / 2)).max(SIXTEENTH);
        let length_default = down_to_sixteenth(Length::from_nm(into.nm() / 2)).max(SIXTEENTH);
        let wide_default = nearest_sixteenth(Length::from_nm(across.nm() * 3 / 4)).max(SIXTEENTH);
        let slope = match joint.setting(SLOPE) {
            Some(Value::Slope { rise, run }) => (*rise, *run),
            _ => default_slope(site.parts[0].wood),
        };
        let mark = Length::SIXTY_FOURTH_INCH;
        let up_to = |most: Length| Limits::Length {
            least: mark,
            most: Length::from_nm(most.nm() - mark.nm()).max(mark),
        };
        let length = |key: &'static str, default: Length, limits: Limits| Resolved {
            key,
            value: Value::Length(set_length(joint, key).unwrap_or(default)),
            set: set_length(joint, key).is_some(),
            limits,
            applies: true,
        };
        Values(vec![
            length(DEPTH, depth_default, up_to(deep)),
            length(LENGTH, length_default, up_to(into)),
            length(WIDE, wide_default, up_to(across)),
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
            length(
                HOUSING,
                Length::ZERO,
                Limits::Length {
                    least: Length::ZERO,
                    most: Length::from_nm(into.nm() - mark.nm()).max(Length::ZERO),
                },
            ),
            Resolved {
                key: FLIP,
                value: Value::Toggle(flip.unwrap_or(false)),
                set: flip.is_some(),
                limits: Limits::None,
                applies: layout.turns,
            },
        ])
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
        let (rise, run) = sizes.slope;
        if rise >= run {
            return wrong(
                SLOPE,
                says![format!(
                    "A slope of {rise} in {run} is as steep as one in one or steeper: the \
                     dovetail would be all flare."
                )],
            );
        }
        if !sizes.depth.is_positive() {
            return wrong(
                DEPTH,
                says!["The dovetail's depth must be more than nothing."],
            );
        }
        let deep = size(layout.mouth, layout.k.axis);
        if sizes.depth >= deep {
            return wrong(
                DEPTH,
                says![
                    "The dovetail is ",
                    sizes.depth,
                    " deep, but ",
                    one,
                    " meets ",
                    other,
                    " over only ",
                    deep,
                    ": make it shallower than that."
                ],
            );
        }
        if !sizes.length.is_positive() {
            return wrong(
                LENGTH,
                says!["The dovetail's length must be more than nothing."],
            );
        }
        if sizes.housing < Length::ZERO {
            return wrong(HOUSING, says!["The housing cannot be less than nothing."]);
        }
        let into = size(layout.other, layout.n.axis);
        let reach = Length::from_nm(sizes.length.nm() + sizes.housing.nm());
        if reach >= into {
            return wrong(
                LENGTH,
                says![
                    "The dovetail reaches ",
                    reach,
                    " into ",
                    other,
                    ", which is only ",
                    into,
                    " deep there: make it shorter."
                ],
            );
        }
        let across = size(layout.one, layout.w);
        if sizes.wide >= across {
            return wrong(
                WIDE,
                says![
                    "The dovetail is ",
                    sizes.wide,
                    " wide at its end, and ",
                    one,
                    " is only ",
                    across,
                    " wide: make it narrower, to leave a shoulder each side."
                ],
            );
        }
        let flare = flare(sizes.length, sizes.slope);
        if 2 * flare >= sizes.wide.nm() {
            return wrong(
                WIDE,
                says![
                    "The slope takes ",
                    Length::from_nm(flare),
                    " off each side of the dovetail over its length, and it is only ",
                    sizes.wide,
                    " wide at its end: make it wider or shorter, or the slope gentler."
                ],
            );
        }
        if u64::from(rise) * 4 > u64::from(run) || u64::from(rise) * 8 < u64::from(run) {
            return vec![Finding {
                level: Level::Note,
                says: says![format!(
                    "A slope of {rise} in {run} is unusual: dovetails are cut from 1 in 4 to 1 \
                     in 8."
                )],
                about: SLOPE,
            }];
        }
        Vec::new()
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let layout = layout(site, flipped(values))?;
        let sizes = sizes(values);
        let fault = || says!["Kerf could not build the drop-in dovetail. Please report it."];
        let Layout {
            one,
            other,
            mouth,
            n,
            k,
            w,
            ..
        } = layout;
        let c = k.axis;
        let shoulder = face(mouth, n);
        let floor = step(shoulder, sizes.housing, n);
        let end = step(floor, sizes.length, n);
        let flare = flare(sizes.length, sizes.slope);
        // Centred across the beam, in its own frame.
        let (lo, hi) = (one.min.along(w).nm(), one.max.along(w).nm());
        let a = lo + (hi - lo - sizes.wide.nm()).div_euclid(2);
        let b = a + sizes.wide.nm();
        let top = face(one, k);
        let bottom = step(top, sizes.depth, k.reversed());
        let (c0, c1) = (top.min(bottom), top.max(bottom));
        // The wedges run past both faces of the socket's depth: its bounds
        // set where it stops, so that no face of the wedges lies on the
        // girder's face the socket opens through.
        let (w0, w1) = (
            Length::from_nm(c0.nm() - crate::boxes::REACH.nm()),
            Length::from_nm(c1.nm() + crate::boxes::REACH.nm()),
        );
        // A point `by` into the other timber from the beam's end and at
        // `across` along `w`, in the order a prism along `c` takes.
        let corner = |by: i64, across: i64| {
            let into = if n.positive {
                shoulder.nm() + by
            } else {
                shoulder.nm() - by
            };
            let point = Point3::default()
                .with(n.axis, Length::from_nm(into))
                .with(w, Length::from_nm(across));
            [point.along(c.next()), point.along(c.next().next())]
        };
        let prism = |corners: &[(i64, i64)], from: Length, to: Length| {
            Prism::new(
                c,
                corners
                    .iter()
                    .map(|(by, across)| corner(*by, *across))
                    .collect(),
                from,
                to,
            )
            .map(Solid::from)
            .map_err(|_| fault())
        };
        let (h, l) = (sizes.housing.nm(), sizes.length.nm());
        let tail = prism(
            &[(h, a + flare), (h + l, a), (h + l, b), (h, b - flare)],
            c0,
            c1,
        )?;
        // The socket: its two sides carried back past the girder's face
        // by whole lengths of the tail, so that its corners stay on the
        // grid, cut off by its bounds.
        let back = (h + crate::boxes::REACH.nm()) / l.max(1) + 2;
        let wide_span = sizes.wide.nm() + 4 * flare + 4 * l;
        // Each wedge lies on the socket's side of its line, out to well past
        // the other side.
        let left = prism(
            &[
                (h - back * l, a + flare + back * flare),
                (h + 2 * l, a - flare),
                (h + 2 * l, a - flare + wide_span),
                (h - back * l, a + flare + back * flare + wide_span),
            ],
            w0,
            w1,
        )?;
        let right = prism(
            &[
                (h - back * l, b - flare - back * flare),
                (h - back * l, b - flare - back * flare - wide_span),
                (h + 2 * l, b + flare - wide_span),
                (h + 2 * l, b + flare),
            ],
            w0,
            w1,
        )?;
        // The socket's bounds: from past the girder's face to the tail's
        // end, the tail's width at its end, from the depth to past the face
        // it opens through.
        let bounds = {
            let along = with_face(
                with_face(
                    mouth,
                    n.reversed(),
                    step(shoulder, crate::boxes::REACH, n.reversed()),
                ),
                n,
                end,
            );
            let across = Extent {
                min: along.min.with(w, Length::from_nm(a)),
                max: along.max.with(w, Length::from_nm(b)),
            };
            let deep = Extent {
                min: across.min.with(c, c0),
                max: across.max.with(c, c1),
            };
            reach_out(deep, other)
        };
        let socket = Solid::Intersection(vec![left, right, solid(bounds).map_err(|_| fault())?]);
        let mut keeps = Vec::new();
        let mut removes = Vec::new();
        if sizes.housing.is_positive() {
            let housed = with_face(mouth, n, floor);
            keeps.push(Piece {
                label: "housed end",
                solid: solid(housed).map_err(|_| fault())?,
            });
            removes.push(Piece {
                label: "housing",
                solid: site
                    .stance(0)
                    .solid(&solid(reach_out(housed, other)).map_err(|_| fault())?)
                    .map_err(|_| fault())?,
            });
        }
        keeps.push(Piece {
            label: "dovetail",
            solid: tail,
        });
        removes.push(Piece {
            label: "dovetail socket",
            solid: site.stance(0).solid(&socket).map_err(|_| fault())?,
        });
        // Housed, the beam lifts until its end has left the housing, as far
        // as it meets the other timber; else until the dovetail is out.
        let travel = if sizes.housing.is_positive() {
            size(mouth, c)
        } else {
            sizes.depth
        };
        Ok(JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face: Face::looking(n),
                        by: Length::from_nm(h + l),
                        keeps,
                    }],
                    removes: Vec::new(),
                },
                PartCut {
                    grows: Vec::new(),
                    removes,
                },
            ],
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: k,
                travel,
            }],
        })
    }

    fn cases(&self) -> Vec<Case> {
        cases(self)
    }

    fn refusals(&self) -> Vec<Refusal> {
        refusals(self)
    }
}

/// A girder lying on edge along the world's +Y, its box from the world's
/// origin, `lengths[1]` long; a joist on edge along the world's +X from the
/// girder's right face, `lengths[0]` long, centred along the girder, its
/// top `top` sixty-fourths up.
fn joist_on_girder(
    kind: &DropInDovetail,
    stocks: [&kerf_core::Stock; 2],
    lengths: [i64; 2],
    top: i64,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    let [joist, girder] = stocks;
    let along_x = lying(plus(Axis::Z), plus(Axis::X)).ok_or("no facing")?;
    let along_y = lying(plus(Axis::Z), plus(Axis::Y)).ok_or("no facing")?;
    let across = (inches_64(lengths[1]).nm() - joist.thickness.starting().nm()) / 2;
    let parts = vec![
        part_at(
            1,
            "Joist",
            joist,
            inches_64(lengths[0]),
            along_x,
            Point3::new(
                girder.thickness.starting(),
                Length::from_nm(across),
                Length::from_nm(inches_64(top).nm() - joist.width.starting().nm()),
            ),
        ),
        part_at(
            2,
            "Girder",
            girder,
            inches_64(lengths[1]),
            along_y,
            Point3::default(),
        ),
    ];
    let stocks = if joist.id == girder.id {
        vec![joist.clone()]
    } else {
        vec![joist.clone(), girder.clone()]
    };
    made_up::joined(kind, stocks, parts, settings)
}

/// The made-up joints of this kind. The first is its picture: a 2 by 5 in
/// joist 12 in long dropped into a 4 by 6 in girder, level on top; the
/// joist lifts away up, and the camera above sees the socket and the tail.
fn cases(kind: &DropInDovetail) -> Vec<Case> {
    let joist = stock("joist", inches_64(320), inches_64(128));
    let girder = stock("girder", inches_64(384), inches_64(256));
    let deep_joist = stock("deep-joist", inches_64(384), inches_64(128));
    let odd_joist = stock("odd-joist", inches_64(319), inches_64(127));
    let odd_girder = stock("odd-girder", inches_64(383), inches_64(255));
    let heavy = stock("heavy-beam", inches_64(640), inches_64(384));
    let heavy_girder = stock("heavy-girder", inches_64(768), inches_64(512));
    let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
    let length = |sixty_fourths| Value::Length(inches_64(sixty_fourths));
    vec![
        case(
            "a 2x5 joist into a 4x6 girder, level on top",
            joist_on_girder(kind, [&joist, &girder], [768, 768], 384, Vec::new()),
        ),
        case(
            "a joist as deep as the girder, level both faces",
            joist_on_girder(kind, [&deep_joist, &girder], [768, 768], 384, Vec::new()),
        ),
        case(
            "the same, dropped in from the other face",
            joist_on_girder(
                kind,
                [&deep_joist, &girder],
                [768, 768],
                384,
                vec![set(FLIP, Value::Toggle(true))],
            ),
        ),
        case(
            "a joist level with the girder's bottom only",
            joist_on_girder(kind, [&joist, &girder], [768, 768], 320, Vec::new()),
        ),
        case(
            "housed 1/2 in as well",
            joist_on_girder(
                kind,
                [&joist, &girder],
                [768, 768],
                384,
                vec![set(HOUSING, length(32))],
            ),
        ),
        case(
            "odd sizes, off centre by half a nanometre",
            joist_on_girder(kind, [&odd_joist, &odd_girder], [767, 769], 383, Vec::new()),
        ),
        case(
            "heavy timbers, housed",
            joist_on_girder(
                kind,
                [&heavy, &heavy_girder],
                [1536, 1536],
                768,
                vec![set(HOUSING, length(48))],
            ),
        ),
        case(
            "a jig's slope, 1 in 4, the shortest dovetail",
            joist_on_girder(
                kind,
                [&joist, &girder],
                [768, 768],
                384,
                vec![
                    set(SLOPE, Value::Slope { rise: 1, run: 4 }),
                    set(LENGTH, length(1)),
                ],
            ),
        ),
        case(
            "the longest dovetail, the deepest",
            joist_on_girder(
                kind,
                [&joist, &girder],
                [768, 768],
                384,
                vec![set(LENGTH, length(255)), set(DEPTH, length(319))],
            ),
        ),
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &DropInDovetail) -> Vec<Refusal> {
    let joist = stock("joist", inches_64(320), inches_64(128));
    let girder = stock("girder", inches_64(384), inches_64(256));
    let thick = stock("thick-joist", inches_64(320), inches_64(448));
    let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
    let length = |sixty_fourths| Value::Length(inches_64(sixty_fourths));
    let at = |stocks: [&kerf_core::Stock; 2], top: i64, settings| {
        joist_on_girder(kind, stocks, [768, 768], top, settings)
    };
    let pair = [&joist, &girder];
    // Two joists end to end.
    let along_x = lying(plus(Axis::Z), plus(Axis::X)).unwrap_or_default();
    let spliced = made_up::joined(
        kind,
        vec![joist.clone()],
        vec![
            part_at(
                1,
                "Joist",
                &joist,
                inches_64(768),
                along_x,
                Point3::default(),
            ),
            part_at(
                2,
                "Other",
                &joist,
                inches_64(768),
                along_x,
                Point3::new(inches_64(768), Length::ZERO, Length::ZERO),
            ),
        ],
        Vec::new(),
    );
    // A joist standing upright with its side on the girder's face.
    let along_y = lying(plus(Axis::Z), plus(Axis::Y)).unwrap_or_default();
    let side_on = made_up::joined(
        kind,
        vec![joist.clone(), girder.clone()],
        vec![
            part_at(
                1,
                "Joist",
                &joist,
                inches_64(256),
                made_up::STANDING,
                Point3::new(inches_64(256), inches_64(64), inches_64(64)),
            ),
            part_at(
                2,
                "Girder",
                &girder,
                inches_64(768),
                along_y,
                Point3::default(),
            ),
        ],
        Vec::new(),
    );
    vec![
        refusal(
            "two joists end to end",
            spliced,
            "Joist and Other do not meet end to side. A drop-in dovetail drops the end of one \
             timber into the side of another.",
        ),
        refusal(
            "a joist's side along the girder",
            side_on,
            "Joist meets Girder with its side, not its end. A drop-in dovetail is cut on the end \
             of a timber.",
        ),
        refusal(
            "a joist level with the girder on neither face",
            at(pair, 352, Vec::new()),
            "Joist and Girder are level on neither face, and a drop-in dovetail drops in from a \
             face where the two are level: move Joist so that its top is level with the top of \
             Girder.",
        ),
        refusal(
            "a joist wider than the girder is long",
            joist_on_girder(kind, [&thick, &girder], [768, 384], 384, Vec::new()),
            "Joist stands 1/2\" past the end of Girder. A drop-in dovetail needs Joist to lie \
             wholly on the side of Girder.",
        ),
        refusal(
            "a dovetail as deep as the joint",
            at(pair, 384, vec![set(DEPTH, length(320))]),
            "The dovetail is 5\" deep, but Joist meets Girder over only 5\": make it shallower \
             than that.",
        ),
        refusal(
            "a dovetail through the girder",
            at(
                pair,
                384,
                vec![set(LENGTH, length(224)), set(HOUSING, length(32))],
            ),
            "The dovetail reaches 4\" into Girder, which is only 4\" deep there: make it shorter.",
        ),
        refusal(
            "a dovetail as wide as the joist",
            at(pair, 384, vec![set(WIDE, length(128))]),
            "The dovetail is 2\" wide at its end, and Joist is only 2\" wide: make it narrower, \
             to leave a shoulder each side.",
        ),
        refusal(
            "a dovetail all flare",
            at(
                pair,
                384,
                vec![
                    set(SLOPE, Value::Slope { rise: 1, run: 2 }),
                    set(WIDE, length(64)),
                ],
            ),
            "The slope takes 1\" off each side of the dovetail over its length, and it is only \
             1\" wide at its end: make it wider or shorter, or the slope gentler.",
        ),
        refusal(
            "a slope of one in one",
            at(
                pair,
                384,
                vec![set(SLOPE, Value::Slope { rise: 1, run: 1 })],
            ),
            "A slope of 1 in 1 is as steep as one in one or steeper: the dovetail would be all \
             flare.",
        ),
        refusal(
            "a depth of nothing",
            at(pair, 384, vec![set(DEPTH, Value::Length(Length::ZERO))]),
            "The dovetail's depth must be more than nothing.",
        ),
        refusal(
            "a length of nothing",
            at(pair, 384, vec![set(LENGTH, Value::Length(Length::ZERO))]),
            "The dovetail's length must be more than nothing.",
        ),
        refusal(
            "a housing of less than nothing",
            at(
                pair,
                384,
                vec![set(HOUSING, Value::Length(Length::from_nm(-1)))],
            ),
            "The housing cannot be less than nothing.",
        ),
    ]
}
