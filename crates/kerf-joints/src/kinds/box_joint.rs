// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The box joint, or finger joint: two boards at the corner of a box,
//! their ends cut into square fingers that interlock.
//!
//! The corner is laid out as `super::case_corner` says. Along the joint the
//! boards' width is shared out into an odd number of fingers, side by
//! side, each going right through the corner square: the board that meets
//! grows past its end by the other's thickness and keeps its fingers
//! there; the other board loses a slot from its end, right through its
//! thickness, for each of them, and keeps its own fingers between. Every
//! solid is a box. The slots run out through the other board's two faces,
//! its end, and its edges at the ends of the joint, and are cut
//! [`crate::REACH`] past each.
//!
//! Glue holds it: "Because the fingers multiply the gluing surface area,
//! box joints are super strong" (Craig Bentzley, "Box Joint Basics",
//! Woodcraft, 9 October 2008, read on 28 December 2026 at
//! <https://www.woodcraft.com/blogs/shop-knowledge-guides/box-joint-basics>).
//! Nothing holds it as drawn: it comes apart with the board that meets
//! drawn back off the other, as far as the other is thick. It would come
//! out along the other board's length as well; one way is enough.
//!
//! Kumiki's finger corner (`kumiki/joints/workshop/corner/finger_corner_joint.py`
//! and `kumiki/joints/workshop/shavings/fingers.py`, MPL-2.0, read at
//! commit `48d8048`) divides the width into five fingers by default, or
//! marks fingers of a set width from one face and leaves the remainder at
//! the far face, and its first board "keeps the first finger". No code is
//! ported: here the count is always odd and the widths are spread evenly,
//! for the reasons below.
//!
//! # The finger's width
//!
//! A finger as wide as the stock is thick is the usual rule: "For 1/2 inch
//! stock, 1/2 inch fingers often suit the scale of case sides and utility
//! boxes" (Md Meraj, "Box Joint Spacing Calculator for Clean Finger
//! Layouts", Woodworking Advisor, 22 December 2026, read on 28 December
//! 2026 at <https://woodworkingadvisor.com/box-joint-spacing-calculator-finger-layouts/>).
//! Finer fingers are made too: "the finger joints use 1/4"-wide pins in
//! 1/2"-thick stock" (Dennis Perkins, "Perfect-Fitting Finger Joints",
//! Woodsmith, read on 28 December 2026 at
//! <https://www.woodsmith.com/article/perfect-fitting-finger-joints-making-the-joints/>).
//! So the width worked out is the thinner board's thickness, to the
//! nearest 1/16 in. A finger narrower than half the thinner board's
//! thickness, finer than the finest of those two, is warned about: that
//! line is Kerf's own reading of them. A slot narrower than 1/8 in is
//! warned about as well: a box joint jig takes cutters "from 1/8" (the
//! kerf thickness of a standard blade)" (Ken Burton, "Essential Box Joint
//! Jig", Woodcraft, 15 June 2018, read on 28 December 2026 at
//! <https://www.woodcraft.com/blogs/shop-knowledge-guides/essential-box-joint-jig/>).
//!
//! # A width the fingers do not divide
//!
//! "Plan your project so that two opposing sides (usually the longest)
//! start and end with a full finger" (Bentzley, as above), and "odd
//! segment counts help when the goal is bilateral symmetry with a finger
//! at each edge" (Meraj, as above), who for a width the fingers do not
//! divide says to "round to the nearest whole count". So the count is the
//! odd number nearest to the width over the finger's width (an exact half
//! going up), and the width is shared among them evenly, to the nanometre
//! and the same read from either edge (`super::case_corner::even_shares`).
//! A board then has a whole finger at both edges, and which board it is
//! is a setting: the board that meets, by default, or the board it meets.
//! Where the width set does not divide the joint, a note says what the
//! fingers come out at. With both edges alike, the layout has no hand and
//! the mirrored copy keeps every setting (`docs/adr/0017-a-mirrored-copy.md`).
//!
//! # Not warned about
//!
//! A sheet: box joints are cut in plywood, and no source was found that
//! warns against it. A board whose grain runs across its length: Kerf's
//! stock has no such grain.

use kerf_core::{Joint, Length, Value};

use crate::boxes::{reach_out, solid};
use crate::made_up::{inches_64, stock};
use crate::{
    Case, Choice, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind,
    PartCut, Piece, Refusal, Resolved, Says, Site, Step, Values, says,
};

use super::case_corner::{Corner, boxed, corner, even_shares, flat};
use super::{SIXTEENTH, WHOLE, case, nearest_sixteenth, refusal, set_length};

/// What the box joint is called in its refusals, and what its ends are cut
/// into.
const WORDS: (&str, &str) = ("box joint", "fingers");

/// The box joint.
#[derive(Debug, Clone, Copy, Default)]
pub struct BoxJoint;

/// The keys of the parameters. They never change once a released Kerf has
/// written them.
const FINGER: &str = "finger-width";
const OUTER: &str = "outer-fingers";
const MEETS: &str = "meets";
const MET: &str = "met";

const OUTER_CHOICES: &[Choice] = &[
    Choice {
        key: MEETS,
        label: "On the board that meets",
    },
    Choice {
        key: MET,
        label: "On the board it meets",
    },
];

const PARAMS: &[Param] = &[
    Param {
        key: FINGER,
        label: "Finger width",
        help: "How wide each finger is meant to be. The width of the joint is shared out into \
               the odd number of fingers nearest to it, so that one board has a whole finger at \
               both edges. As wide as the stock is thick is usual.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: OUTER,
        label: "Fingers at the edges",
        help: "Which board has the whole fingers at both edges of the joint. Usually the longer \
               sides of a box.",
        group: "",
        kind: ParamKind::Choice(OUTER_CHOICES),
        only_where_it_applies: false,
    },
];

/// 1/8 in, the narrowest slot a box joint jig cuts (Burton).
const EIGHTH: Length = Length::from_nm(2 * SIXTEENTH.nm());

/// The fingers as they come out: how many, each one's width along the
/// joint, and which board has those at the edges (0 for the one that
/// meets).
struct Fingers {
    widths: Vec<i64>,
    outer: usize,
}

/// The fingers of a joint `width` wide with fingers meant to be `finger`
/// wide: the odd number nearest to `width / finger`, an exact half going
/// up, shared evenly. `None` for a finger of nothing or less.
fn fingers(width: Length, finger: Length, outer: usize) -> Option<Fingers> {
    if !finger.is_positive() {
        return None;
    }
    // The odd count nearest to w / f is 2 round((w / f - 1) / 2) + 1, and
    // round(x) = floor(x + 1/2), which comes to 2 floor(w / 2f) + 1. Both
    // are within a document's reach, so twice the finger fits in 64 bits.
    let pairs = width.nm().div_euclid(2 * finger.nm());
    let count = usize::try_from(2 * pairs + 1).ok()?;
    // An odd count always has a middle piece to take an odd nanometre.
    let widths = even_shares(width.nm(), count)?;
    Some(Fingers { widths, outer })
}

/// Which board has the fingers at the edges, by the setting.
fn outer_of(values: &Values) -> usize {
    usize::from(values.choice(OUTER) == Some(MET))
}

impl JointKind for BoxJoint {
    fn key(&self) -> &'static str {
        "box-joint"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Box joint"
    }

    fn about(&self) -> &'static str {
        "The ends of two boards cut into square fingers that interlock, for the corners of \
         boxes and drawers. Strong from the glue on all those faces, and quick to cut with a \
         jig."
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
        let thinner = corner.thickness().min(corner.depth());
        let finger =
            set_length(joint, FINGER).unwrap_or_else(|| nearest_sixteenth(thinner).max(SIXTEENTH));
        let outer = match joint.setting(OUTER) {
            Some(Value::Choice(choice)) => choice.clone(),
            _ => MEETS.to_owned(),
        };
        Values(vec![
            Resolved {
                key: FINGER,
                value: Value::Length(finger),
                set: set_length(joint, FINGER).is_some(),
                limits: Limits::Length {
                    least: SIXTEENTH.min(corner.width()),
                    most: Length::from_nm(corner.width().nm() / 2),
                },
                applies: true,
            },
            Resolved {
                key: OUTER,
                value: Value::Choice(outer),
                set: joint.setting(OUTER).is_some(),
                limits: Limits::None,
                applies: true,
            },
        ])
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let Ok(corner) = corner(site, WORDS) else {
            return Vec::new();
        };
        let finger = values.length(FINGER).unwrap_or(Length::ZERO);
        let width = corner.width();
        let wrong = |says| {
            vec![Finding {
                level: Level::Wrong,
                says,
                about: FINGER,
            }]
        };
        if !finger.is_positive() {
            return wrong(says!["The fingers must be wider than nothing."]);
        }
        if 2 * finger.nm() > width.nm() {
            return wrong(says![
                "Fingers ",
                finger,
                " wide leave room for only one across the ",
                width,
                " of the joint: make them ",
                Length::from_nm(width.nm() / 2),
                " wide or less."
            ]);
        }
        let Some(laid) = fingers(width, finger, outer_of(values)) else {
            return Vec::new();
        };
        let narrowest = Length::from_nm(laid.widths.iter().copied().min().unwrap_or(0));
        let mut findings = Vec::new();
        let (one, other) = (site.parts[0].part, site.parts[1].part);
        let thinner = corner.thickness().min(corner.depth());
        let thin_board = if corner.thickness() <= corner.depth() {
            one
        } else {
            other
        };
        if narrowest < EIGHTH {
            findings.push(Finding {
                level: Level::Warning,
                says: says![
                    "The fingers come out ",
                    narrowest,
                    " wide, narrower than 1/8\", the kerf of a standard saw blade: no box \
                     joint cutter makes slots that narrow."
                ],
                about: FINGER,
            });
        } else if 2 * narrowest.nm() < thinner.nm() {
            findings.push(Finding {
                level: Level::Warning,
                says: says![
                    "The fingers come out ",
                    narrowest,
                    " wide, less than half as wide as ",
                    thin_board,
                    " is thick: fingers that thin break off easily and are slow to cut."
                ],
                about: FINGER,
            });
        }
        let count = laid.widths.len();
        if i64::try_from(count).unwrap_or(1) * finger.nm() != width.nm() {
            let edges = if laid.outer == 0 { one } else { other };
            findings.push(Finding {
                level: Level::Note,
                says: says![
                    format!("{count} fingers of "),
                    finger,
                    " do not make the ",
                    width,
                    " of the joint, so they are spread evenly, about ",
                    narrowest,
                    format!(" each: {count} fingers, with a whole one of "),
                    edges,
                    " at both edges."
                ],
                about: WHOLE,
            });
        }
        findings
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let corner = corner(site, WORDS)?;
        let fault = || says!["Kerf could not build the box joint. Please report it."];
        let finger = values.length(FINGER).ok_or_else(fault)?;
        let laid = fingers(corner.width(), finger, outer_of(values)).ok_or_else(fault)?;
        let (kept, slots) = pieces(site, &corner, &laid).map_err(|_| fault())?;
        Ok(JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face: corner.end(),
                        by: corner.depth(),
                        keeps: kept,
                    }],
                    removes: Vec::new(),
                },
                PartCut {
                    grows: Vec::new(),
                    removes: slots,
                },
            ],
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: corner.n.reversed(),
                travel: corner.depth(),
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

/// The fingers the board that meets keeps, and the slots the other loses
/// for them, each in its own part's frame.
fn pieces(
    site: &Site,
    corner: &Corner,
    laid: &Fingers,
) -> Result<(Vec<Piece>, Vec<Piece>), kerf_geom::SolidError> {
    let mut kept = Vec::new();
    let mut slots = Vec::new();
    let other = site.own_box(1);
    let mut low = corner.from.nm();
    for (place, width) in laid.widths.iter().enumerate() {
        let high = low + width;
        // The board with the edge fingers has the first, the third and so
        // on.
        let owner = if place % 2 == 0 {
            laid.outer
        } else {
            1 - laid.outer
        };
        if owner == 0 {
            let finger = corner.slab(corner.depth(), Length::from_nm(low), Length::from_nm(high));
            kept.push(Piece {
                label: "finger",
                solid: solid(finger)?,
            });
            slots.push(Piece {
                label: "slot",
                solid: solid(reach_out(site.carry(finger, 0, 1), other))?,
            });
        }
        low = high;
    }
    Ok((kept, slots))
}

/// The made-up joints of this kind.
fn cases(kind: &BoxJoint) -> Vec<Case> {
    // Made-up stock on the 1/64 in grid.
    let three_quarter = stock("box-board", inches_64(240), inches_64(48));
    let half = stock("half-board", inches_64(352), inches_64(32));
    let thin = stock("thin", inches_64(128), inches_64(16));
    let heavy = stock("heavy", inches_64(640), inches_64(128));
    let odd = stock("odd", inches_64(239), inches_64(47));
    let half_wide = stock("half-wide", inches_64(240), inches_64(32));
    let set = |finger: i64| {
        vec![kerf_core::Setting::new(
            FINGER,
            Value::Length(inches_64(finger)),
        )]
    };
    let on_the_side = vec![kerf_core::Setting::new(
        OUTER,
        Value::Choice(MET.to_owned()),
    )];
    vec![
        case(
            "a box corner of 3/4 in boards, defaults",
            boxed(
                kind,
                [&three_quarter, &three_quarter],
                [256, 256],
                Vec::new(),
            ),
        ),
        case(
            "a drawer of 1/2 in boards, eleven fingers",
            boxed(kind, [&half, &half], [1024, 1280], Vec::new()),
        ),
        case(
            "thin boards, nine fingers spread evenly",
            boxed(kind, [&thin, &thin], [512, 384], Vec::new()),
        ),
        case(
            "a chest of heavy boards",
            boxed(kind, [&heavy, &heavy], [2560, 1920], Vec::new()),
        ),
        case(
            "odd sizes",
            boxed(kind, [&odd, &odd], [1279, 767], Vec::new()),
        ),
        case(
            "a thinner side, the fingers as wide as it is thick",
            boxed(kind, [&three_quarter, &half_wide], [1280, 768], Vec::new()),
        ),
        case(
            "the edge fingers on the side",
            boxed(
                kind,
                [&three_quarter, &three_quarter],
                [1280, 768],
                on_the_side,
            ),
        ),
        case(
            "the widest fingers, three across",
            boxed(
                kind,
                [&three_quarter, &three_quarter],
                [1280, 768],
                set(120),
            ),
        ),
        case(
            "the narrowest fingers, 1/16 in",
            boxed(kind, [&thin, &thin], [512, 384], set(4)),
        ),
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &BoxJoint) -> Vec<Refusal> {
    let board = stock("box-board", inches_64(240), inches_64(48));
    let narrow = stock("narrow", inches_64(224), inches_64(48));
    let set = |finger: i64| {
        vec![kerf_core::Setting::new(
            FINGER,
            Value::Length(inches_64(finger)),
        )]
    };
    let flat = flat(kind, &board);
    vec![
        refusal(
            "a frame laid flat",
            flat,
            "Rail and Stile meet across their widths, as in a frame laid flat. A box joint's \
             fingers run through the boards' thickness, as at the corner of a box: stand both \
             on edge, or choose a miter or a half lap.",
        ),
        refusal(
            "a front narrower than the side",
            boxed(kind, [&narrow, &board], [1280, 768], Vec::new()),
            "The edges of Front and Side are not level along the corner: they are 1/4\" out \
             on one side. A box joint needs the two boards as wide as each other there, edge \
             level with edge.",
        ),
        refusal(
            "fingers more than half the width",
            boxed(kind, [&board, &board], [1280, 768], set(121)),
            "Fingers 1 57/64\" wide leave room for only one across the 3 3/4\" of the joint: \
             make them 1 7/8\" wide or less.",
        ),
        refusal(
            "a side only as long as the front is thick",
            boxed(kind, [&board, &board], [1280, 48], Vec::new()),
            "Side is only as long as Front is thick, so the joint would cut it into loose \
             pieces. Make Side longer.",
        ),
        refusal(
            "a side shorter than the front is thick",
            boxed(kind, [&board, &board], [1280, 32], Vec::new()),
            "Side is 1/4\" shorter than Front is thick, so it does not reach the inside \
             corner. Make Side longer.",
        ),
        refusal(
            "fingers of nothing",
            boxed(kind, [&board, &board], [1280, 768], set(0)),
            "The fingers must be wider than nothing.",
        ),
    ]
}
