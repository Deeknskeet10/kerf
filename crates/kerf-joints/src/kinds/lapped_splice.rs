// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The lapped splices: a half lap that carries the load, with a dovetail
//! or a gooseneck above it that holds the timbers from pulling apart. In
//! Japanese work, koshikake ari tsugi and koshikake kama tsugi.
//!
//! Two kinds, one engine. The dovetail splice and the gooseneck splice are
//! cut the same way, a seat and a shape on the end that drops in from
//! above, and differ in the shape and in what can be set about it (a
//! slope; a head with its own width and length), so each is a kind of its
//! own by ADR 0021's rule, with its own key, and both are built here.
//! Kumiki does the same: one function, `_cut_lapped_profile_splice`, with
//! two profiles
//! (`kumiki/joints/workshop/splice/lapped_stub_tenoned_extruded_profile_joints.py`,
//! MPL-2.0, commit `48d8048`). No code is ported.
//!
//! # How it is cut and what holds it
//!
//! JAANUS: "An end joint which combines two joints: a half-lap and a
//! dovetail" ("koshikakearitsugi", read on 30 December 2026 at
//! <https://aisf.or.jp/~jaanus/deta/k/koshikakearitsugi.htm>), and "An end
//! joint which combines two joints: a half-lap koshikaketsugi and a
//! gooseneck tenon joint kamatsugi" ("koshikakekamatsugi", read the same
//! day at <https://aisf.or.jp/~jaanus/deta/k/koshikakekamatsugi.htm>);
//! the shape is dropped into its socket from above, over the seat.
//!
//! The *depth axis* is the way the shape drops in, across the timbers'
//! width or their thickness. The other timber, the one picked second,
//! grows its *seat* past its stored end, the lower part of its section,
//! under the part picked first's end; the part picked first loses that
//! space. The part picked first grows the shape past its stored end, the
//! upper part of its section, seen on the face it drops from; the other
//! loses the same space, the socket, open on that face. So both timbers
//! grow (`super::splice`): the part picked first by the shape's length,
//! the other by the seat's. The part picked first comes away lifted out of
//! the socket, as far as the shape is deep.
//!
//! The seat is under the part picked first's upper part, which bears on
//! it; the shape's head (the dovetail's flare, the gooseneck's hook) holds
//! against pulling apart. Kumiki's sheet for the gooseneck
//! (`joints/lapped-gooseneck-joint.md`): "The standard splice for
//! horizontal timbers, often mudsills and purlins, over a support", and
//! "The hooked head resists axial tension, but the joint does not resist
//! lateral shear." Its sheet for the dovetail
//! (`joints/half-lapped-stub-tenoned-dovetail-joint.md`): "A shorter,
//! simpler splice than the gooseneck for sills and small timbers." That a
//! lapped splice is set over a support, or just past one, is said, as a
//! note, on every joint.
//!
//! # Its sizes
//!
//! JAANUS, of both: "the mortise occupies about half the thickness of the
//! timber". So the shape is half the depth deep, to the nearest 1/16 in, a
//! half going down, and the seat is the other half. The rest are measured
//! across the shape, the timbers' size along the third axis, W:
//!
//! - The dovetail is W/2 long and its seat W/2, Kumiki's
//!   (`kumiki/joints/workshop/basic_joints.py`, commit `48d8048`). Its
//!   neck is W/4 at the shoulder, Kumiki's four-sided dovetail splice
//!   ("1/4 of that width at the shoulder"), and its sides slope 1 in 8 in
//!   a hardwood and 1 in 6 in a softwood, Kerf's dovetail rule
//!   (`super::dovetail::default_slope`). A wall beside the socket thinner
//!   than W/6 is warned of: Kerf's own figure.
//! - The gooseneck follows the Hokkaido Forest Products Research
//!   Institute's koshikake kama tsugi (林産試験場報 No. 541, 2012, Fig. 1,
//!   read on 30 December 2026): on a timber of width W, the joint is W
//!   long, its head W/2 long, its neck W/4 wide, and its head 3/8 W wide
//!   at the hook; its seat is W/2. The head and
//!   neck lengths are each W/2 rounded up to 1/16 in, so that neither is
//!   short of half at an odd width. A neck shorter than half the width, or
//!   a head, is warned of: the report's joints failed by "鎌頭のせん断"
//!   (the head shearing off) and "鎌あごの圧縮" (the hook crushing). The
//!   report's head also tapers through the depth (すべり勾配 1/10); Kerf
//!   does not draw that taper.
//!
//! Each is rounded to the nearest 1/16 in, a half going down, and at least
//! 1/16 in, except as said. The dovetail's flare each side is its
//! length times the slope, to the nearest nanometre, a half going up
//! (`super::along_slope`). The gooseneck's head is widest where it leaves
//! the neck, the hook, and narrows to the neck's width at its end: that
//! narrowing is Kumiki's shape (`draw_gooseneck_polygon` in
//! `kumiki/joints/workshop/shavings/shavings.py`, commit `48d8048`, a
//! trapezoid from the head's width at the hook to the neck's at the end),
//! not the report's, whose socket reads as ending wider.
//!
//! The shape is centred across the timbers, its low side rounded down to
//! a whole nanometre in the frame of the part picked first. The
//! gooseneck's outline is not convex: it is two prisms, the neck from the
//! joint line to the head and the head from there to the end, which touch
//! along a face. Its socket is the head, and the neck carried half way
//! into it, so that no two of its faces meet in one plane.
//!
//! What is not modelled: the stub tenons Kumiki can stand in the lap
//! (koshikake mechigai), a shape off the centre, and the pegs or bolts
//! sometimes driven through the seat.
//!
//! Both are weak in bending. JAANUS (tsugite, read again on 30 December
//! 2026 at <https://aisf.or.jp/~jaanus/deta/t/tsugite.htm>) names where a
//! splice stands: shintsugi, "the joint itself is squarely set upon a
//! supportive member such as a pillar", and mochidashitsugi, "the joint
//! itself is in part of the member which extends beyond the supportive
//! timber. This results in a certain weakness in the jointed member."
//! Kerf's note says both: over a support, or just past one with the
//! timber that carries the seat running on over it, the weaker.

use kerf_core::{Axis, Direction, Face, Joint, Length, Value};
use kerf_geom::{Extent, Solid};

use crate::boxes::{REACH, reach_out, size, solid, with_face};
use crate::made_up::{inches_64, stock};
use crate::{
    Case, Choice, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind,
    PartCut, Piece, Refusal, Resolved, Says, Site, Step, Values, says,
};

use super::dovetail::default_slope;
use super::splice::{Ends, Plane, end_to_end, end_to_end_of, ends, fault, share};
use super::{SIXTEENTH, WHOLE, along_slope, case, refusal, up_to_sixteenth};

/// The dovetail splice.
#[derive(Debug, Clone, Copy, Default)]
pub struct DovetailSplice;

/// The gooseneck splice.
#[derive(Debug, Clone, Copy, Default)]
pub struct GooseneckSplice;

/// Keys of the parameters. They never change once a released Kerf has
/// written them.
const DEPTH: &str = "depth";
const LENGTH: &str = "length";
const NECK: &str = "neck";
const SLOPE: &str = "slope";
const HEAD: &str = "head";
const HEAD_LENGTH: &str = "head-length";
const SEAT: &str = "seat";
const ACROSS: &str = "across";
const FLIP: &str = "other-face";

/// The choices of [`ACROSS`].
const WIDTH: &str = "width";
const THICKNESS: &str = "thickness";

const ACROSS_CHOICES: &[Choice] = &[
    Choice {
        key: WIDTH,
        label: "Across the width, the shape seen on an edge",
    },
    Choice {
        key: THICKNESS,
        label: "Across the thickness, the shape seen on a broad face",
    },
];

const DEPTH_PARAM: Param = Param {
    key: DEPTH,
    label: "Depth",
    help: "How deep the shape is, down from the face it drops in from; the seat below it is \
           the rest. JAANUS: about half.",
    group: "",
    kind: ParamKind::Length,
    only_where_it_applies: false,
};

const SEAT_PARAM: Param = Param {
    key: SEAT,
    label: "Seat length",
    help: "How far the seat of the part picked second reaches under the end of the part \
           picked first. Kumiki's rule: half the width across the shape.",
    group: "",
    kind: ParamKind::Length,
    only_where_it_applies: false,
};

const ACROSS_PARAM: Param = Param {
    key: ACROSS,
    label: "Drops in",
    help: "Which way the shape drops into its socket: across the timbers' width, so that it \
           is seen on an edge, as in a beam stood on edge; or across their thickness.",
    group: "",
    kind: ParamKind::Choice(ACROSS_CHOICES),
    only_where_it_applies: false,
};

const FLIP_PARAM: Param = Param {
    key: FLIP,
    label: "Drop in from the other face",
    help: "Turns the joint over: the shape is cut from the other face, and the seat lies on \
           the face it was cut from.",
    group: "",
    kind: ParamKind::Toggle,
    only_where_it_applies: false,
};

const DOVETAIL_PARAMS: &[Param] = &[
    DEPTH_PARAM,
    Param {
        key: LENGTH,
        label: "Dovetail length",
        help: "How far the dovetail reaches past the end of the part picked first. Kumiki's \
               rule: half the width across it.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: NECK,
        label: "Width at the neck",
        help: "How wide the dovetail is where it leaves the part picked first. Kumiki's rule \
               for a four-sided dovetail splice: a quarter of the width across it. It widens by \
               the slope each side.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: SLOPE,
        label: "Slope",
        help: "How fast each side of the dovetail widens: a rise across over a run along it. \
               As Kerf's other dovetails: 1 in 8 in a hardwood, 1 in 6 in a softwood. One in \
               one or steeper is refused, Kerf's own limit.",
        group: "",
        kind: ParamKind::Slope,
        only_where_it_applies: false,
    },
    SEAT_PARAM,
    ACROSS_PARAM,
    FLIP_PARAM,
];

const GOOSENECK_PARAMS: &[Param] = &[
    DEPTH_PARAM,
    Param {
        key: LENGTH,
        label: "Gooseneck length",
        help: "How far the gooseneck, neck and head, reaches past the end of the part picked \
               first. From tests in Hokkaido: the width across it, half of it head and half \
               neck.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: NECK,
        label: "Neck width",
        help: "How wide the neck is. From tests in Hokkaido, and Kumiki's rule: a quarter of \
               the width across it.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: HEAD,
        label: "Head width",
        help: "How wide the head is at the hook, where it leaves the neck. From tests in \
               Hokkaido: three eighths of the width across it, so that the hook stands out a \
               sixteenth of the width each side. Kerf narrows it to the neck's width at its \
               end, as Kumiki draws it.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: HEAD_LENGTH,
        label: "Head length",
        help: "How long the head is, from the hook to its end; the rest of the gooseneck is \
               the neck. From tests in Hokkaido: half the width across it. A head or a neck \
               shorter than that is warned of.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    SEAT_PARAM,
    ACROSS_PARAM,
    FLIP_PARAM,
];

/// Which of the two shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Dovetail,
    Gooseneck,
}

impl Shape {
    const fn joins(self) -> &'static str {
        match self {
            Self::Dovetail => "A dovetail splice joins two timbers of one size end to end.",
            Self::Gooseneck => "A gooseneck splice joins two timbers of one size end to end.",
        }
    }

    const fn word(self) -> &'static str {
        match self {
            Self::Dovetail => "dovetail",
            Self::Gooseneck => "gooseneck",
        }
    }
}

/// The joint laid out in the first part's frame.
#[derive(Debug, Clone, Copy)]
struct Layout {
    ends: Ends,
    /// The way the part picked first lifts out: from the seat towards the
    /// face the shape is cut from.
    up: Direction,
    /// The shape's plane: the length and the axis across the shape, the
    /// shape pushed along the depth axis.
    plane: Plane,
    /// The timbers' size along the depth axis.
    deep: Length,
    /// Their size across the shape.
    wide: Length,
}

fn layout(site: &Site, shape: Shape, width: bool, flip: bool) -> Result<Layout, Says> {
    let ends = ends(site, shape.joins())?;
    let (depth_axis, across_axis) = if width {
        (Axis::X, Axis::Y)
    } else {
        (Axis::Y, Axis::X)
    };
    let up = if flip {
        Direction::minus(depth_axis)
    } else {
        Direction::plus(depth_axis)
    };
    Ok(Layout {
        ends,
        up,
        plane: Plane::of(&ends, Direction::plus(across_axis)),
        deep: size(ends.one, depth_axis),
        wide: size(ends.one, across_axis),
    })
}

fn layout_of(site: &Site, shape: Shape, values: &Values) -> Result<Layout, Says> {
    layout(
        site,
        shape,
        values.choice(ACROSS) != Some(THICKNESS),
        values.toggle(FLIP).unwrap_or(false),
    )
}

/// The values of one joint, read back.
#[derive(Debug, Clone, Copy)]
struct Sizes {
    depth: Length,
    length: Length,
    neck: Length,
    seat: Length,
    /// The dovetail's slope.
    slope: (u32, u32),
    /// The gooseneck's head, its width and its length.
    head: Length,
    head_length: Length,
}

fn sizes(values: &Values) -> Sizes {
    let length = |key| values.length(key).unwrap_or(Length::ZERO);
    Sizes {
        depth: length(DEPTH),
        length: length(LENGTH),
        neck: length(NECK),
        seat: length(SEAT),
        slope: values.slope(SLOPE).unwrap_or((1, 8)),
        head: length(HEAD),
        head_length: length(HEAD_LENGTH),
    }
}

/// Where across the shape a width `wide` starts, centred on the timbers,
/// in the plane's own measure from the low side: rounded down.
const fn centred(layout: &Layout, wide: Length) -> i64 {
    (layout.wide.nm() - wide.nm()).div_euclid(2)
}

fn resolve(shape: Shape, site: &Site, joint: &Joint) -> Values {
    let across = match joint.setting(ACROSS) {
        Some(Value::Choice(choice)) if choice == THICKNESS => THICKNESS,
        _ => WIDTH,
    };
    let flip = super::set_toggle(joint, FLIP);
    let Ok(layout) = layout(site, shape, across == WIDTH, flip.unwrap_or(false)) else {
        return Values::default();
    };
    let (deep, wide) = (layout.deep, layout.wide);
    let least = Length::SIXTY_FOURTH_INCH;
    let below = |most: Length| Limits::Length {
        least,
        most: Length::from_nm(most.nm() - least.nm()).max(least),
    };
    let [first_long, second_long] = layout.ends.lengths();
    let length_of = |key: &'static str, worked: Length, limits: Limits| {
        let set = super::set_length(joint, key);
        Resolved {
            key,
            value: Value::Length(set.unwrap_or(worked)),
            set: set.is_some(),
            limits,
            applies: true,
        }
    };
    let mut found = vec![length_of(DEPTH, share(deep, 1, 2), below(deep))];
    match shape {
        Shape::Dovetail => {
            let slope = match joint.setting(SLOPE) {
                Some(Value::Slope { rise, run }) => (*rise, *run),
                _ => default_slope(site.parts[0].wood),
            };
            found.push(length_of(LENGTH, share(wide, 1, 2), below(second_long)));
            found.push(length_of(NECK, share(wide, 1, 4), below(wide)));
            found.push(Resolved {
                key: SLOPE,
                value: Value::Slope {
                    rise: slope.0,
                    run: slope.1,
                },
                set: joint.setting(SLOPE).is_some(),
                limits: Limits::None,
                applies: true,
            });
        }
        Shape::Gooseneck => {
            // Head and neck each half the width, rounded up so that
            // neither is shorter than that.
            let half =
                up_to_sixteenth(Length::from_nm(wide.nm() / 2 + wide.nm() % 2)).max(SIXTEENTH);
            found.push(length_of(
                LENGTH,
                Length::from_nm(2 * half.nm()),
                below(second_long),
            ));
            found.push(length_of(NECK, share(wide, 1, 4), below(wide)));
            found.push(length_of(HEAD, share(wide, 3, 8), below(wide)));
            found.push(length_of(HEAD_LENGTH, half, below(second_long)));
        }
    }
    found.push(length_of(SEAT, share(wide, 1, 2), below(first_long)));
    found.push(Resolved {
        key: ACROSS,
        value: Value::Choice(across.to_owned()),
        set: joint.setting(ACROSS).is_some(),
        limits: Limits::None,
        applies: true,
    });
    found.push(Resolved {
        key: FLIP,
        value: Value::Toggle(flip.unwrap_or(false)),
        set: flip.is_some(),
        limits: Limits::None,
        applies: true,
    });
    Values(found)
}

/// How much the dovetail widens each side over its length, if that can be
/// worked out.
fn flare(sizes: &Sizes) -> Option<Length> {
    along_slope(sizes.length, sizes.slope)
}

fn check(shape: Shape, site: &Site, values: &Values) -> Vec<Finding> {
    let Ok(layout) = layout_of(site, shape, values) else {
        return Vec::new();
    };
    let (one, other) = (site.parts[0].part, site.parts[1].part);
    let sizes = sizes(values);
    let word = shape.word();
    let wrong = |about, says| {
        vec![Finding {
            level: Level::Wrong,
            says,
            about,
        }]
    };
    let positive = [
        (DEPTH, sizes.depth, "depth"),
        (LENGTH, sizes.length, "length"),
        (NECK, sizes.neck, "neck"),
        (SEAT, sizes.seat, "seat"),
    ];
    for (key, value, what) in positive {
        if !value.is_positive() {
            return wrong(
                key,
                says![format!("The {word}'s {what} must be more than nothing.")],
            );
        }
    }
    if sizes.depth >= layout.deep {
        return wrong(
            DEPTH,
            says![
                format!("The {word} is "),
                sizes.depth,
                " deep, and the timbers only ",
                layout.deep,
                ": it would leave no seat under it."
            ],
        );
    }
    let [first_long, second_long] = layout.ends.lengths();
    if sizes.length >= second_long {
        return wrong(
            LENGTH,
            says![
                format!("The {word} is "),
                sizes.length,
                " long, and ",
                other,
                " only ",
                second_long,
                ": its socket would run out through the far end."
            ],
        );
    }
    if sizes.seat >= first_long {
        return wrong(
            SEAT,
            says![
                "The seat is ",
                sizes.seat,
                " long, and ",
                one,
                " only ",
                first_long,
                ": it would cut away the whole of its lower part."
            ],
        );
    }
    let widest = match shape {
        Shape::Dovetail => {
            let (rise, run) = sizes.slope;
            if run == 0 || rise >= run {
                return wrong(
                    SLOPE,
                    says![format!(
                        "A slope of {rise} in {run} is as steep as one in one or steeper: the \
                         dovetail's sides would split off."
                    )],
                );
            }
            let Some(flare) = flare(&sizes) else {
                return wrong(SLOPE, says!["The dovetail's slope cannot be worked out."]);
            };
            Length::from_nm(sizes.neck.nm() + 2 * flare.nm())
        }
        Shape::Gooseneck => {
            if !sizes.head_length.is_positive() || sizes.head_length >= sizes.length {
                return wrong(
                    HEAD_LENGTH,
                    says![
                        "The head is ",
                        sizes.head_length,
                        " long, and the gooseneck ",
                        sizes.length,
                        ": make the head longer than nothing and shorter than the gooseneck, so \
                         that it has a neck."
                    ],
                );
            }
            if sizes.head <= sizes.neck {
                return wrong(
                    HEAD,
                    says![
                        "The head is ",
                        sizes.head,
                        " wide, no wider than the neck's ",
                        sizes.neck,
                        ": it would not hook. Make it wider than the neck."
                    ],
                );
            }
            sizes.head
        }
    };
    if widest >= layout.wide {
        return wrong(
            if shape == Shape::Dovetail { NECK } else { HEAD },
            says![
                format!("The {word} is "),
                widest,
                " wide at its widest, and the timbers only ",
                layout.wide,
                " across it: it would leave no wood beside its socket."
            ],
        );
    }
    let mut found = Vec::new();
    // Kerf's own: the wood beside the socket at its widest, a sixth.
    let wall = (layout.wide.nm() - widest.nm()).div_euclid(2);
    if 6 * i128::from(wall) < i128::from(layout.wide.nm()) {
        found.push(Finding {
            level: Level::Warning,
            says: says![
                format!("The wood beside the {word}'s socket is "),
                Length::from_nm(wall),
                " at its widest, less than a sixth of the ",
                layout.wide,
                format!(
                    " the timbers are across it: it may split off when the joint is driven \
                     together. Make the {word} narrower or its slope shallower."
                )
            ],
            about: if shape == Shape::Dovetail { NECK } else { HEAD },
        });
    }
    if shape == Shape::Gooseneck {
        let neck_long = Length::from_nm(sizes.length.nm() - sizes.head_length.nm());
        if 2 * i128::from(neck_long.nm()) < i128::from(layout.wide.nm()) {
            found.push(Finding {
                level: Level::Warning,
                says: says![
                    "The neck is ",
                    neck_long,
                    " long, less than half the ",
                    layout.wide,
                    " the timbers are across the gooseneck: the short grain beside the socket, \
                     between the end of ",
                    other,
                    " and the hook, may shear off. In the Hokkaido tests (report No. 541) the \
                     neck was half the joint, and the joint at least as long as the timbers \
                     were wide."
                ],
                about: HEAD_LENGTH,
            });
        }
        if 2 * i128::from(sizes.head_length.nm()) < i128::from(layout.wide.nm()) {
            found.push(Finding {
                level: Level::Warning,
                says: says![
                    "The head is ",
                    sizes.head_length,
                    " long, less than half the ",
                    layout.wide,
                    " the timbers are across the gooseneck: it may shear off along the grain, \
                     as most of the Hokkaido tests (report No. 541) failed, with the head half \
                     the joint and the joint at least as long as the timbers were wide."
                ],
                about: HEAD_LENGTH,
            });
        }
    }
    found.push(Finding {
        level: Level::Note,
        says: says![format!(
            "A {word} splice is weak in bending: set it over a support, where its seat carries \
             the load, or just past one, the timber with the seat running on over the support. \
             JAANUS names both, the joint set \"squarely set upon a supportive member such as a \
             pillar\" and the joint in the part of the member \"which extends beyond the \
             supportive timber\", and of the second says \"This results in a certain weakness \
             in the jointed member.\" Against pulling apart it holds only as far as its head \
             and the wood beside its neck do."
        )],
        about: WHOLE,
    });
    found
}

fn cut(shape: Shape, site: &Site, values: &Values) -> Result<JointResult, Says> {
    let layout = layout_of(site, shape, values)?;
    let sizes = sizes(values);
    let Layout {
        ends, up, plane, ..
    } = layout;
    let one = ends.one;
    let depth = sizes.depth.nm();
    // Along the depth axis: the shape from the face it is cut from down by
    // its depth, the seat the rest.
    let (low, high) = (one.min.along(up.axis).nm(), one.max.along(up.axis).nm());
    let (shape_from, shape_to, seat_from, seat_to) = if up.positive {
        (high - depth, high, low, high - depth)
    } else {
        (low, low + depth, low + depth, high)
    };
    let g = sizes.length.nm();
    let neck = sizes.neck.nm();
    let a = centred(&layout, sizes.neck);
    // The shape's outlines on the plane, as `(by, across)`, and its socket.
    let reach = REACH.nm();
    let socket_bounds = |by_from: i64, by_to: i64, across: (i64, i64)| -> Extent {
        let along = ends.span(Length::from_nm(by_from), Length::from_nm(by_to));
        let axis = plane.up.axis;
        let base = plane.base.nm();
        let mut found = along;
        found.min = found
            .min
            .with(axis, Length::from_nm(base + across.0))
            .with(up.axis, Length::from_nm(shape_from));
        found.max = found
            .max
            .with(axis, Length::from_nm(base + across.1))
            .with(up.axis, Length::from_nm(shape_to));
        reach_out(found, ends.other)
    };
    let (from, to) = (Length::from_nm(shape_from), Length::from_nm(shape_to));
    let mut kept = Vec::new();
    let mut socket = Vec::new();
    match shape {
        Shape::Dovetail => {
            let flare = flare(&sizes).ok_or_else(fault)?.nm();
            let b = a + neck;
            kept.push(plane.prism(&[(0, a), (g, a - flare), (g, b + flare), (0, b)], from, to)?);
            let bounds = socket_bounds(-reach, g, (a - flare, b + flare));
            socket.push(Solid::Intersection(vec![
                plane.beside((0, a), (g, a - flare), true, bounds)?,
                plane.beside((0, b), (g, b + flare), false, bounds)?,
            ]));
        }
        Shape::Gooseneck => {
            let hook = g - sizes.head_length.nm();
            let h = centred(&layout, sizes.head);
            let (b, hb) = (a + neck, h + sizes.head.nm());
            kept.push(plane.prism(&[(0, a), (hook, a), (hook, b), (0, b)], from, to)?);
            kept.push(plane.prism(&[(hook, h), (g, a), (g, b), (hook, hb)], from, to)?);
            let into_head = hook + sizes.head_length.nm() / 2;
            socket.push(solid(socket_bounds(-reach, into_head, (a, b))).map_err(|_| fault())?);
            let bounds = socket_bounds(hook, g, (h, hb));
            socket.push(Solid::Intersection(vec![
                plane.beside((hook, h), (g, a), true, bounds)?,
                plane.beside((hook, hb), (g, b), false, bounds)?,
            ]));
        }
    }
    // The seat: the other part's lower part, past its end under the part
    // picked first's.
    let seat_span = ends.span(Length::from_nm(-sizes.seat.nm()), Length::ZERO);
    let seat = with_face(
        with_face(
            seat_span,
            Direction::minus(up.axis),
            Length::from_nm(seat_from),
        ),
        Direction::plus(up.axis),
        Length::from_nm(seat_to),
    );
    let carry = |solid: &Solid| site.stance(0).solid(solid).map_err(|_| fault());
    let label = shape.word();
    Ok(JointResult {
        cuts: [
            PartCut {
                grows: vec![Growth {
                    face: Face::looking(ends.n),
                    by: sizes.length,
                    keeps: kept
                        .into_iter()
                        .map(|solid| Piece { label, solid })
                        .collect(),
                }],
                removes: vec![Piece {
                    label: "seat",
                    solid: solid(reach_out(seat, one)).map_err(|_| fault())?,
                }],
            },
            PartCut {
                grows: vec![Growth {
                    face: site.parts[1].face,
                    by: sizes.seat,
                    keeps: vec![Piece {
                        label: "seat",
                        solid: carry(&solid(seat).map_err(|_| fault())?)?,
                    }],
                }],
                removes: socket
                    .iter()
                    .map(|solid| {
                        Ok(Piece {
                            label: "socket",
                            solid: carry(solid)?,
                        })
                    })
                    .collect::<Result<_, Says>>()?,
            },
        ],
        voids: Vec::new(),
        accessories: Vec::new(),
        steps: vec![Step {
            moves: 0,
            along: up,
            travel: sizes.depth,
        }],
    })
}

impl JointKind for DovetailSplice {
    fn key(&self) -> &'static str {
        "dovetail-splice"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Dovetail splice"
    }

    fn about(&self) -> &'static str {
        "Two timbers of one size joined end to end: the end of one rests on a seat, half the \
         depth, left on the end of the other, and a dovetail above it drops into a socket that \
         holds it from pulling apart. A shorter, simpler splice than the gooseneck, for sills \
         and small timbers, set over a support or just past one. Its length is Kumiki's, its neck a quarter of \
         the timber, and its slope that of Kerf's other dovetails. Each timber is cut \
         longer than it is drawn, one by the dovetail, the other by the seat. The stub tenons \
         sometimes set in the seat are not drawn. In Japanese work, koshikake ari tsugi."
    }

    fn params(&self) -> &'static [Param] {
        DOVETAIL_PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        ends(site, Shape::Dovetail.joins()).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        resolve(Shape::Dovetail, site, joint)
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        check(Shape::Dovetail, site, values)
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        cut(Shape::Dovetail, site, values)
    }

    fn cases(&self) -> Vec<Case> {
        cases(self, Shape::Dovetail)
    }

    fn refusals(&self) -> Vec<Refusal> {
        refusals(self, Shape::Dovetail)
    }
}

impl JointKind for GooseneckSplice {
    fn key(&self) -> &'static str {
        "gooseneck-splice"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Gooseneck splice"
    }

    fn about(&self) -> &'static str {
        "Two timbers of one size joined end to end: the end of one rests on a seat, half the \
         depth, left on the end of the other, and a gooseneck above it, a neck with a hooked \
         head, drops into a socket that holds it from pulling apart. The usual splice for \
         sills and purlins, set over a support or just past one. Its sizes are from tensile tests in Hokkaido. \
         A real head is tapered a little through its depth, so that it draws the joint tight \
         as it drops in; Kerf does not draw the taper. Each timber is cut \
         longer than it is drawn, one by the gooseneck, the other by the seat. The stub tenons \
         sometimes set in the seat are not drawn. In Japanese work, koshikake kama tsugi."
    }

    fn params(&self) -> &'static [Param] {
        GOOSENECK_PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        ends(site, Shape::Gooseneck.joins()).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        resolve(Shape::Gooseneck, site, joint)
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        check(Shape::Gooseneck, site, values)
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        cut(Shape::Gooseneck, site, values)
    }

    fn cases(&self) -> Vec<Case> {
        cases(self, Shape::Gooseneck)
    }

    fn refusals(&self) -> Vec<Refusal> {
        refusals(self, Shape::Gooseneck)
    }
}

/// The made-up joints of a kind. The first is its picture: two 4 by 6 in
/// timbers on edge end to end, 18 in long each, the shape dropped in from
/// the top edge.
fn cases(kind: &dyn JointKind, shape: Shape) -> Vec<Case> {
    let big = stock("big", inches_64(768), inches_64(768));
    let beam = stock("beam", inches_64(384), inches_64(256));
    let odd = stock("odd", inches_64(383), inches_64(255));
    let heavy = stock("heavy", inches_64(768), inches_64(512));
    let small = stock("small", inches_64(224), inches_64(96));
    let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
    let length = |sixty_fourths| Value::Length(inches_64(sixty_fourths));
    let mut found = vec![
        case(
            "two 12x12 timbers lying flat, the shape toward you",
            end_to_end(kind, &big, [1536, 1536], false, Vec::new()),
        ),
        case(
            "two 4x6 timbers on edge",
            end_to_end(kind, &beam, [1152, 1152], true, Vec::new()),
        ),
        case(
            "dropped in from the other face",
            end_to_end(
                kind,
                &beam,
                [1152, 1152],
                true,
                vec![set(FLIP, Value::Toggle(true))],
            ),
        ),
        case(
            "dropped in across the thickness",
            end_to_end(
                kind,
                &beam,
                [1152, 1152],
                true,
                vec![set(ACROSS, Value::Choice(THICKNESS.to_owned()))],
            ),
        ),
        case(
            "odd sizes, off centre by half a nanometre",
            end_to_end(kind, &odd, [1151, 1153], true, Vec::new()),
        ),
        case(
            "heavy timbers",
            end_to_end_of(kind, [&heavy, &heavy], [3000, 2000], true, Vec::new()),
        ),
        case(
            "small timbers lying flat",
            end_to_end(kind, &small, [1152, 1152], false, Vec::new()),
        ),
        case(
            "the shallowest shape, 1/64 in",
            end_to_end(kind, &beam, [1152, 1152], true, vec![set(DEPTH, length(1))]),
        ),
        case(
            "the deepest shape, 1/64 in short of through",
            end_to_end(
                kind,
                &beam,
                [1152, 1152],
                true,
                vec![set(DEPTH, length(383))],
            ),
        ),
        case(
            "the longest seat, 1/64 in short of the far end",
            end_to_end(
                kind,
                &beam,
                [1152, 1152],
                true,
                vec![set(SEAT, length(1151))],
            ),
        ),
    ];
    match shape {
        // 1 in 4 over 207/64 in is 51 3/4 / 64 in each side: 152 + 103 1/2 =
        // 255 1/2 / 64 in at its end, 1/256 in short of each side.
        Shape::Dovetail => found.push(case(
            "the longest dovetail the width allows",
            end_to_end(
                kind,
                &beam,
                [1152, 1152],
                true,
                vec![set(LENGTH, length(207))],
            ),
        )),
        Shape::Gooseneck => found.push(case(
            "the longest gooseneck, 1/64 in short of the far end",
            end_to_end(
                kind,
                &beam,
                [1152, 1152],
                true,
                vec![set(LENGTH, length(1151))],
            ),
        )),
    }
    match shape {
        Shape::Dovetail => found.push(case(
            "a slope of 1 in 8, the widest neck",
            end_to_end(
                kind,
                &beam,
                [1152, 1152],
                true,
                vec![
                    set(SLOPE, Value::Slope { rise: 1, run: 8 }),
                    set(NECK, length(223)),
                ],
            ),
        )),
        Shape::Gooseneck => found.push(case(
            "the shortest neck and the widest head",
            end_to_end(
                kind,
                &beam,
                [1152, 1152],
                true,
                vec![set(HEAD_LENGTH, length(255)), set(HEAD, length(255))],
            ),
        )),
    }
    found
}

/// The made-up joints of a kind that must not fit.
fn refusals(kind: &dyn JointKind, shape: Shape) -> Vec<Refusal> {
    let beam = stock("beam", inches_64(384), inches_64(256));
    let wide = stock("wide", inches_64(448), inches_64(256));
    let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
    let length = |sixty_fourths| Value::Length(inches_64(sixty_fourths));
    let word = shape.word();
    let mut found = vec![
        refusal(
            "timbers of two sizes",
            end_to_end_of(kind, [&beam, &wide], [1152, 1152], true, Vec::new()),
            &format!(
                "Left and Right are not the same size across, lined up: their sides are 1\" \
                 apart. A {word} splice joins two timbers of one size end to end."
            ),
        ),
        refusal(
            "a shape as deep as the timbers",
            end_to_end(
                kind,
                &beam,
                [1152, 1152],
                true,
                vec![set(DEPTH, length(384))],
            ),
            &format!(
                "The {word} is 6\" deep, and the timbers only 6\": it would leave no seat under \
                 it."
            ),
        ),
        refusal(
            "a shape as long as the other timber",
            end_to_end(
                kind,
                &beam,
                [1152, 640],
                true,
                vec![set(LENGTH, length(640))],
            ),
            &format!(
                "The {word} is 10\" long, and Right only 10\": its socket would run out through \
                 the far end."
            ),
        ),
        refusal(
            "a seat as long as the first timber",
            end_to_end(kind, &beam, [640, 1152], true, vec![set(SEAT, length(640))]),
            "The seat is 10\" long, and Left only 10\": it would cut away the whole of its lower \
             part.",
        ),
        refusal(
            "a seat of nothing",
            end_to_end(kind, &beam, [1152, 1152], true, vec![set(SEAT, length(0))]),
            &format!("The {word}'s seat must be more than nothing."),
        ),
    ];
    match shape {
        Shape::Dovetail => {
            found.push(refusal(
                "a dovetail wider than the timbers",
                end_to_end(
                    kind,
                    &beam,
                    [1152, 1152],
                    true,
                    vec![set(NECK, length(240))],
                ),
                "The dovetail is 4 1/4\" wide at its widest, and the timbers only 4\" across it: \
                 it would leave no wood beside its socket.",
            ));
            found.push(refusal(
                "a slope of one in one",
                end_to_end(
                    kind,
                    &beam,
                    [1152, 1152],
                    true,
                    vec![set(SLOPE, Value::Slope { rise: 1, run: 1 })],
                ),
                "A slope of 1 in 1 is as steep as one in one or steeper: the dovetail's sides \
                 would split off.",
            ));
        }
        Shape::Gooseneck => {
            found.push(refusal(
                "a head no wider than the neck",
                end_to_end(kind, &beam, [1152, 1152], true, vec![set(HEAD, length(64))]),
                "The head is 1\" wide, no wider than the neck's 1\": it would not hook. Make it \
                 wider than the neck.",
            ));
            found.push(refusal(
                "a head as wide as the timbers",
                end_to_end(
                    kind,
                    &beam,
                    [1152, 1152],
                    true,
                    vec![set(HEAD, length(256))],
                ),
                "The gooseneck is 4\" wide at its widest, and the timbers only 4\" across it: it \
                 would leave no wood beside its socket.",
            ));
            found.push(refusal(
                "a head as long as the gooseneck",
                end_to_end(
                    kind,
                    &beam,
                    [1152, 1152],
                    true,
                    vec![set(HEAD_LENGTH, length(256))],
                ),
                "The head is 4\" long, and the gooseneck 4\": make the head longer than nothing \
                 and shorter than the gooseneck, so that it has a neck.",
            ));
        }
    }
    found
}
