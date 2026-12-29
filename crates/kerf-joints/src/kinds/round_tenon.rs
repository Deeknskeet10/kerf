// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The round tenon: the end of a rail turned or cut round, into a round
//! mortise bored in a post, as a chair's stretcher goes into its leg.
//!
//! The rail meets the post with its end, as for a mortise and tenon. The
//! tenon is a round (`kerf_geom::round`, ADR 0022) on the middle of the
//! rail's end, its axis along the rail, and the mortise the same round
//! bored into the post from the face the rail meets; it is blind, and
//! comes apart in one step along the rail. The rail grows by the tenon's
//! length and keeps the round; the post loses it.
//!
//! - **Diameter**: half the smaller of the rail's two sides and of the
//!   post's two sides across the rail, rounded down to 1/16 in. Half the
//!   stock is Kerf's own figure. Kumiki's basic round tenon starts from "a
//!   third of the smallest cross-section dimension of either timber"
//!   (`kumiki/joints/workshop/basic_joints.py`), for a timber frame. The
//!   chair book Kerf read gives no stretcher's tenon: Christopher Schwarz,
//!   *The Stick Chair Book* (Lost Art Press, 2021, excerpt read on 28
//!   December 2026 at
//!   <https://blog.lostartpress.com/wp-content/uploads/2022/05/Stick-Chair_excerpt.pdf>),
//!   pp. 158 to 162, "Leg-to-Seat Joinery", are about the leg's tenon
//!   through the seat and wedged there. Its numbers are for that joint:
//!   the leg tenons pictured as "Good tenons" are marked 5/8 in, 5/8 in and
//!   1 in, and "A typical leg mortise for a cylindrical tenon is 1" in
//!   diameter, though I have seen them as large as 1-1/2"."
//! - **Length**: three quarters of the post's depth, Kumiki's round tenon
//!   keeping "a quarter-depth reserve in the receiver", but never leaving
//!   less than 3/8 in behind the hole; rounded down to 1/16 in.
//! - **Wood left**: the mortise and tenon's 3/8 in (after Fine
//!   Woodworking's "set the tenons at least 3/8 in. below the top of the
//!   leg"), between the hole and an end of the post along its grain, and
//!   behind the hole. Less is warned about, with the sizes.
//!
//! The round is centred on the rail's end by the rail's own sides, the
//! half nanometre of an odd difference going to the high side, so that a
//! turned or mirrored copy is cut the same. Nothing about it is handed. A
//! tenon fatter than the rail, so that it has no shoulder, or one whose
//! mortise would break out of the post's side, is refused. So is one that
//! would reach through the post: a round tenon through, wedged, as the
//! chair's leg goes through its seat, is not offered yet.

use kerf_core::{Axis, Direction, Joint, Length, Meeting, Setting, Value};
use kerf_geom::{Extent, Solid, round};

use crate::boxes::{face, size, step};
use crate::made_up::{self, inches_64, rail_and_post, stock};
use crate::{
    Case, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind, PartCut, Piece,
    REACH, Refusal, Resolved, Says, Site, Step, Values, says,
};

use super::{SIXTEENTH, case, down_to_sixteenth, down_to_sixty_fourth, refusal, set_length};

/// The round tenon.
#[derive(Debug, Clone, Copy, Default)]
pub struct RoundTenon;

const DIAMETER: &str = "diameter";
const LENGTH: &str = "length";

/// 3/8 in, the least wood Kerf leaves between a mortise and the end of the
/// part it is in, and behind a blind hole: the mortise and tenon's rule,
/// after Fine Woodworking's "set the tenons at least 3/8 in. below the top
/// of the leg".
const WOOD_LEFT: Length = Length::from_nm(24 * Length::SIXTY_FOURTH_INCH.nm());

static PARAMS: &[Param] = &[
    Param {
        key: DIAMETER,
        label: "Diameter",
        help: "Across the tenon, and the bit that bores its mortise in {second}. Kerf makes it \
               half the thinner of the two parts' sides, to the 1/16 in below.",
        group: "Tenon",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: LENGTH,
        label: "Length",
        help: "How far the tenon goes into {second}. Kerf makes it three quarters of the way \
               through, leaving at least 3/8 in behind it.",
        group: "Tenon",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
];

/// How the rail meets the post.
struct Layout {
    /// The way the rail's end at the joint looks.
    n: Direction,
    /// Where the shoulder is along `n`'s axis.
    shoulder: Length,
    /// The rail's box, in its own frame.
    rail: Extent,
    /// The post's box, in the rail's frame.
    post: Extent,
    /// The two axes across the rail.
    across: [Axis; 2],
}

impl Layout {
    /// How deep the post is along the rail.
    fn depth(&self) -> Length {
        size(self.post, self.n.axis)
    }

    /// The smaller of the rail's and the post's sides across the rail.
    fn thinnest(&self) -> Length {
        self.across
            .iter()
            .flat_map(|axis| [size(self.rail, *axis), size(self.post, *axis)])
            .min()
            .unwrap_or(Length::ZERO)
    }

    /// The round's centre on the rail's end, by the rail's own sides.
    fn centre(&self) -> [Length; 2] {
        self.across.map(|axis| {
            Length::from_nm(
                self.rail.min.along(axis).nm() + size(self.rail, axis).nm().div_euclid(2),
            )
        })
    }
}

/// How the rail meets the post, or why a round tenon cannot join them.
fn layout(site: &Site) -> Result<Layout, Says> {
    let (rail, post) = (site.parts[0], site.parts[1]);
    let meets = match site.meeting {
        Meeting::Butt { meets, .. } | Meeting::Corner { meets, .. } => meets,
        Meeting::Splice { .. } => {
            return Err(says![
                rail.part,
                " and ",
                post.part,
                " meet end to end. A round tenon joins the end of one part to the side of \
                 another."
            ]);
        }
        Meeting::EdgeToEdge { .. } => {
            return Err(says![
                rail.part,
                " and ",
                post.part,
                " lie side by side. A round tenon joins the end of one part to the side of \
                 another."
            ]);
        }
        Meeting::Cross { .. } => {
            return Err(says![
                rail.part,
                " and ",
                post.part,
                " pass through each other. A round tenon needs the end of one part against \
                 the side of the other: move them apart so that they touch."
            ]);
        }
    };
    if !meets.face.is_end() {
        return Err(says![
            rail.part,
            " meets ",
            post.part,
            " with its side, not its end. A tenon is cut on the end of a part."
        ]);
    }
    if rail.category == kerf_core::Category::Sheet {
        return Err(says![
            rail.part,
            " is cut from a sheet, which has no end grain to cut a tenon on."
        ]);
    }
    let n = meets.face.outward();
    let rail_box = site.own_box(0);
    // The axis order the round's centre is given in: the two after the
    // rail's own, in turn (`kerf_geom::round`).
    let across = [n.axis.next(), n.axis.next().next()];
    Ok(Layout {
        n,
        shoulder: face(rail_box, n),
        rail: rail_box,
        post: site.box_in(1, 0),
        across,
    })
}

/// The round about the rail's axis, `radius` across, from `from` to `to`
/// past the shoulder, in the rail's frame.
fn round_past(
    layout: &Layout,
    radius: Length,
    from: Length,
    to: Length,
) -> Result<Solid, kerf_geom::SolidError> {
    let one = step(layout.shoulder, from, layout.n);
    let other = step(layout.shoulder, to, layout.n);
    round(
        layout.n.axis,
        layout.centre(),
        radius,
        one.min(other),
        one.max(other),
    )
}

/// What the values say.
struct Sizes {
    diameter: Length,
    length: Length,
}

fn sizes(values: &Values) -> Sizes {
    let length = |key| values.length(key).unwrap_or(Length::ZERO);
    Sizes {
        diameter: length(DIAMETER),
        length: length(LENGTH),
    }
}

impl JointKind for RoundTenon {
    fn key(&self) -> &'static str {
        "round-tenon"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Round tenon"
    }

    fn about(&self) -> &'static str {
        "The end of a rail cut round, with a tenon cutter or on the lathe, glued into a round \
         mortise bored in the other part, as a chair's stretchers go into its legs."
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        layout(site).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        let Ok(layout) = layout(site) else {
            return Values::default();
        };
        let depth = layout.depth();
        let diameter_default =
            down_to_sixteenth(Length::from_nm(layout.thinnest().nm() / 2)).max(SIXTEENTH);
        let diameter = set_length(joint, DIAMETER).unwrap_or(diameter_default);
        // A depth is at most 2^41 nm, so three times it fits in 64 bits.
        // Three quarters of the way in, but never leaving less than 3/8 in
        // behind the hole.
        let length_default = down_to_sixteenth(Length::from_nm(
            (depth.nm() * 3 / 4).min(depth.nm() - WOOD_LEFT.nm()),
        ))
        .max(SIXTEENTH);
        let length = set_length(joint, LENGTH).unwrap_or(length_default);
        let resolved = |key, value: Length, most: Length| Resolved {
            key,
            value: Value::Length(value),
            set: set_length(joint, key).is_some(),
            limits: Limits::Length {
                least: SIXTEENTH,
                most: most.max(SIXTEENTH),
            },
            applies: true,
        };
        let smaller_side = layout
            .across
            .iter()
            .map(|axis| size(layout.rail, *axis))
            .min()
            .unwrap_or(Length::ZERO);
        Values(vec![
            resolved(DIAMETER, diameter, smaller_side),
            resolved(
                LENGTH,
                length,
                Length::from_nm(depth.nm() - Length::SIXTY_FOURTH_INCH.nm()),
            ),
        ])
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let Ok(layout) = layout(site) else {
            return Vec::new();
        };
        let sizes = sizes(values);
        let (rail, post) = (site.parts[0].part, site.parts[1].part);
        let wrong = |about: &'static str, says: Says| {
            vec![Finding {
                level: Level::Wrong,
                says,
                about,
            }]
        };
        if !sizes.diameter.is_positive() {
            return wrong(
                DIAMETER,
                says!["The tenon's diameter must be more than nothing."],
            );
        }
        if !sizes.length.is_positive() {
            return wrong(
                LENGTH,
                says!["The tenon's length must be more than nothing."],
            );
        }
        let radius = sizes.diameter.nm() / 2;
        let centre = layout.centre();
        // The round must leave the rail a shoulder all round, and lie
        // inside the post's face; both by whole nanometres, with the round
        // reaching its full radius along both axes across.
        for (axis, middle) in layout.across.iter().zip(centre) {
            let (low, high) = (
                middle.nm() - radius,
                middle.nm() + sizes.diameter.nm() - radius,
            );
            if low <= layout.rail.min.along(*axis).nm() || high >= layout.rail.max.along(*axis).nm()
            {
                return wrong(
                    DIAMETER,
                    says![
                        "A tenon ",
                        sizes.diameter,
                        " across leaves ",
                        rail,
                        " no shoulder round it: make it thinner than ",
                        rail,
                        "."
                    ],
                );
            }
            if low <= layout.post.min.along(*axis).nm() || high >= layout.post.max.along(*axis).nm()
            {
                return wrong(
                    DIAMETER,
                    says![
                        "The mortise for a tenon ",
                        sizes.diameter,
                        " across would break out of the side of ",
                        post,
                        ": make the tenon thinner, or move ",
                        rail,
                        " further in."
                    ],
                );
            }
        }
        if sizes.length >= layout.depth() {
            return wrong(
                LENGTH,
                says![
                    "A round tenon through ",
                    post,
                    ", wedged, is not offered yet: make it shorter than ",
                    layout.depth(),
                    ", the depth of ",
                    post,
                    "."
                ],
            );
        }
        let mut findings = Vec::new();
        // Short grain between the hole and an end of the post, along the
        // post's grain where that runs across the rail.
        let grain = site.grain_in(1, 0);
        if let Some(at) = layout.across.iter().position(|axis| *axis == grain) {
            let middle = centre[at].nm();
            let below = middle - radius - layout.post.min.along(grain).nm();
            let above = layout.post.max.along(grain).nm() - (middle + sizes.diameter.nm() - radius);
            let gap = Length::from_nm(below.min(above));
            if gap < WOOD_LEFT {
                findings.push(Finding {
                    level: Level::Warning,
                    says: says![
                        "Only ",
                        down_to_sixty_fourth(gap),
                        " of ",
                        post,
                        " is left between the mortise and its end, short grain that can split \
                         out: leave at least ",
                        WOOD_LEFT,
                        ". Move ",
                        rail,
                        " further from the end of ",
                        post,
                        ", or make the tenon thinner."
                    ],
                    about: DIAMETER,
                });
            }
        }
        let behind = Length::from_nm(layout.depth().nm() - sizes.length.nm());
        if behind < WOOD_LEFT {
            findings.push(Finding {
                level: Level::Warning,
                says: says![
                    "Only ",
                    down_to_sixty_fourth(behind),
                    " of ",
                    post,
                    " is left behind the mortise: leave at least ",
                    WOOD_LEFT,
                    " there. Make the tenon shorter."
                ],
                about: LENGTH,
            });
        }
        findings
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let layout = layout(site)?;
        let sizes = sizes(values);
        let fault = |_| says!["Kerf could not build the tenon's shape. Please report it."];
        let radius = Length::from_nm(sizes.diameter.nm() / 2);
        let tenon = round_past(&layout, radius, Length::ZERO, sizes.length).map_err(fault)?;
        // The mortise opens through the face the rail meets, so it starts
        // `REACH` back from the shoulder.
        let back = Length::from_nm(-REACH.nm());
        let mortise = round_past(&layout, radius, back, sizes.length).map_err(fault)?;
        Ok(JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face: kerf_core::Face::looking(layout.n),
                        by: sizes.length,
                        keeps: vec![Piece {
                            label: "round tenon",
                            solid: tenon,
                        }],
                    }],
                    removes: Vec::new(),
                },
                PartCut {
                    grows: Vec::new(),
                    removes: vec![Piece {
                        label: "round mortise",
                        solid: site.stance(0).solid(&mortise).map_err(fault)?,
                    }],
                },
            ],
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: layout.n.reversed(),
                travel: sizes.length,
            }],
        })
    }

    fn cases(&self) -> Vec<Case> {
        cases(self)
    }

    fn refusals(&self) -> Vec<Refusal> {
        refusals(self)
    }

    /// Nothing about a round tenon is handed: it is centred on the rail by
    /// the rail's own sides.
    fn mirrored(&self, joint: &Joint) -> Vec<Setting> {
        joint.settings.clone()
    }
}

/// The made-up joints of this kind.
fn cases(kind: &RoundTenon) -> Vec<Case> {
    let stretcher = stock("stretcher", inches_64(80), inches_64(80));
    let leg = stock("leg", inches_64(112), inches_64(112));
    let odd_rail = stock("odd-rail", inches_64(77), inches_64(83));
    let odd_leg = stock("odd-leg", inches_64(113), inches_64(115));
    let apron = stock("apron", inches_64(224), inches_64(48));
    let post = stock("post", inches_64(224), inches_64(224));
    let beam = stock("beam", inches_64(459), inches_64(459));
    let timber = stock("timber", inches_64(617), inches_64(617));
    let thin = stock("thin-stretcher", inches_64(48), inches_64(48));
    let thin_leg = stock("thin-leg", inches_64(72), inches_64(72));
    let set = |key: &str, value: Value| Setting::new(key, value);
    let joined = |rail: &kerf_core::Stock,
                  post: &kerf_core::Stock,
                  (rail_len, post_len, top): (i64, i64, i64),
                  flat: bool,
                  settings: Vec<Setting>| {
        made_up::joined(
            kind,
            vec![rail.clone(), post.clone()],
            rail_and_post(
                rail,
                post,
                inches_64(rail_len),
                inches_64(post_len),
                inches_64(top),
                flat,
            ),
            settings,
        )
    };
    vec![
        case(
            "a chair's stretcher into its leg",
            joined(&stretcher, &leg, (1024, 1152, 512), false, Vec::new()),
        ),
        case(
            "odd sizes, laid flat",
            joined(&odd_rail, &odd_leg, (1023, 1153, 511), true, Vec::new()),
        ),
        case(
            "a thin apron on edge, at the top of a post",
            joined(&apron, &post, (1280, 1920, 1920), false, Vec::new()),
        ),
        case(
            "a fat short tenon, set by hand",
            joined(
                &stretcher,
                &leg,
                (1024, 1152, 512),
                false,
                vec![
                    set(DIAMETER, Value::Length(inches_64(72))),
                    set(LENGTH, Value::Length(inches_64(33))),
                ],
            ),
        ),
        case(
            "a heavy timber",
            joined(&beam, &timber, (5000, 6000, 5500), false, Vec::new()),
        ),
        case(
            "a thin stretcher into a thin leg",
            joined(&thin, &thin_leg, (1024, 1152, 512), false, Vec::new()),
        ),
        case(
            "a chair's stretcher at the top of its leg",
            joined(&stretcher, &leg, (1024, 1152, 1152), false, Vec::new()),
        ),
    ]
}

/// The refusals of this kind, each with a case that reaches it.
fn refusals(kind: &RoundTenon) -> Vec<Refusal> {
    let stretcher = stock("stretcher", inches_64(80), inches_64(80));
    let leg = stock("leg", inches_64(112), inches_64(112));
    let square = stock("square", inches_64(224), inches_64(224));
    let set = |key: &str, value: Value| Setting::new(key, value);
    let chair = |settings: Vec<Setting>| {
        made_up::joined(
            kind,
            vec![stretcher.clone(), leg.clone()],
            rail_and_post(
                &stretcher,
                &leg,
                inches_64(1024),
                inches_64(1152),
                inches_64(512),
                false,
            ),
            settings,
        )
    };
    vec![
        refusal(
            "a tenon as fat as the stretcher",
            chair(vec![set(DIAMETER, Value::Length(inches_64(80)))]),
            "A tenon 1 1/4\" across leaves Rail no shoulder round it: make it thinner than \
             Rail.",
        ),
        refusal(
            "a tenon fatter than the leg it goes into",
            made_up::joined(
                kind,
                vec![square.clone(), leg.clone()],
                rail_and_post(
                    &square,
                    &leg,
                    inches_64(1024),
                    inches_64(1152),
                    inches_64(512),
                    false,
                ),
                vec![set(DIAMETER, Value::Length(inches_64(128)))],
            ),
            "The mortise for a tenon 2\" across would break out of the side of Post: make \
             the tenon thinner, or move Rail further in.",
        ),
        refusal(
            "a tenon that reaches through the leg",
            chair(vec![set(LENGTH, Value::Length(inches_64(112)))]),
            "A round tenon through Post, wedged, is not offered yet: make it shorter than 1 \
             3/4\", the depth of Post.",
        ),
        refusal(
            "a tenon of no diameter",
            chair(vec![set(DIAMETER, Value::Length(Length::ZERO))]),
            "The tenon's diameter must be more than nothing.",
        ),
        refusal(
            "a tenon of no length",
            chair(vec![set(LENGTH, Value::Length(Length::ZERO))]),
            "The tenon's length must be more than nothing.",
        ),
    ]
}
