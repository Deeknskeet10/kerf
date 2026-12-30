// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The box joint, or finger joint: two boards at the corner of a box,
//! their ends cut into square fingers that interlock.
//!
//! The corner is laid out as `super::case_corner` says. Along the joint,
//! where the two boards' widths overlap, the width is laid out in an odd
//! number of fingers side by side, each going right through the corner
//! square: the board that meets grows past its end by the other's
//! thickness and keeps its fingers there; the other board loses a slot
//! from its end, right through its thickness, for each of them, and keeps
//! its own fingers between. Every solid is a box. The slots run out
//! through the other board's two faces, its end, and its edges where they
//! are the ends of the joint, and are cut [`crate::REACH`] past each.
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
//! ported: here the leftover is shared between both edges, for the reasons
//! below.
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
//! nearest 1/16 in, but no more than 3/4 in: a box joint jig's fence takes
//! "any cutter width, from 1/8" (the kerf thickness of a standard blade)
//! up to 13/16" (the widest dado setup)" (Ken Burton, "Essential Box Joint
//! Jig", Woodcraft, 15 June 2018, read on 28 December 2026 at
//! <https://www.woodcraft.com/blogs/shop-knowledge-guides/essential-box-joint-jig/>),
//! and 3/4 in is the widest whole 1/16 in under that which stock is
//! commonly as thick as. Fingers set wider than 13/16 in get a note that
//! they are cut by hand or on a bandsaw; set narrower than 1/8 in, a
//! warning that no usual cutter is that narrow. Fingers narrower than half
//! the width worked out for the boards, finer than the finest of Meraj's
//! and Perkins's, are warned about: that line is Kerf's own reading of
//! them.
//!
//! # A width the fingers do not divide
//!
//! A box joint is cut with a jig whose key and cutter are one width, so
//! every finger is the width set. "Plan your project so that two opposing
//! sides (usually the longest) start and end with a full finger"
//! (Bentzley, as above), and "odd segment counts help when the goal is
//! bilateral symmetry with a finger at each edge" (Meraj, as above). Where
//! the width does not divide, Meraj says: "The practical version adds
//! symmetry: choose a whole count, then place any leftover as equal end
//! offsets", and "If it lands between counts, pick the nearest count that
//! keeps the outer pins equal and avoids a skinny edge finger".
//!
//! So the count is the largest odd number of fingers that the width holds
//! whole, and every finger is the width set except the two at the edges,
//! which share what is left over equally and are so never narrower than
//! the rest: between one and two fingers wide each. Where the leftover is
//! an odd number of nanometres, the odd one goes to the middle finger, so
//! that the layout reads the same from either edge. A note then names the
//! two nearest widths of board that the fingers would divide. The fingers
//! at the edges are one board's, a setting: the board whose end meets the
//! other, by default, or the board that runs past it. With both edges
//! alike, the layout has no hand and the mirrored copy keeps every setting
//! (`docs/adr/0017-a-mirrored-copy.md`).
//!
//! # Not warned about
//!
//! A sheet: box joints are cut in plywood, and no source was found that
//! warns against it. A board whose grain runs across its length: Kerf's
//! stock has no such grain.

use kerf_core::{Joint, Length, Setting, Value};

use crate::boxes::{reach_out, solid};
use crate::made_up::{inches_64, stock};
use crate::{
    Case, Choice, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind,
    PartCut, Piece, Refusal, Resolved, Says, Site, Step, Values, says,
};

use super::case_corner::{Board, Corner, corner, flat, turned};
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
        label: "On the board whose end meets",
    },
    Choice {
        key: MET,
        label: "On the board that runs past",
    },
];

const PARAMS: &[Param] = &[
    Param {
        key: FINGER,
        label: "Finger width",
        help: "How wide each finger is: the width of the cutter. The two fingers at the edges \
               share what the width of the joint leaves over, so they are never narrower. As \
               wide as the stock is thick is usual, up to 3/4 in. At least 1/16 in, Kerf's own \
               figure for the narrowest finger that can be cut.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: OUTER,
        label: "Fingers at the edges",
        help: "Which board has the fingers at both edges of the joint: the board whose end meets \
               the other, or the board that runs past it. Usually the longer sides of a box.",
        group: "",
        kind: ParamKind::Choice(OUTER_CHOICES),
        only_where_it_applies: false,
    },
];

/// 1/8 in, the narrowest usual cutter (Burton).
const EIGHTH: Length = Length::from_nm(2 * SIXTEENTH.nm());

/// 3/4 in, the widest finger worked out.
const WIDEST_WORKED_OUT: Length = Length::from_nm(12 * SIXTEENTH.nm());

/// 13/16 in, the widest dado set, so the widest jig cut (Burton).
const WIDEST_DADO: Length = Length::from_nm(13 * SIXTEENTH.nm());

/// The fingers as they come out: each one's width along the joint, and
/// which board has those at the edges (0 for the one that meets).
struct Fingers {
    widths: Vec<i64>,
    outer: usize,
}

/// The fingers of a joint `width` wide with fingers `finger` wide: the
/// largest odd count the width holds whole, all `finger` wide but the two
/// at the edges, which share the rest equally, an odd nanometre going to
/// the middle finger. `None` for a finger of nothing or less, or one the
/// width holds fewer than three of.
fn fingers(width: Length, finger: Length, outer: usize) -> Option<Fingers> {
    if !finger.is_positive() {
        return None;
    }
    let whole = width.nm().div_euclid(finger.nm());
    let count = if whole % 2 == 0 { whole - 1 } else { whole };
    if count < 3 {
        return None;
    }
    let inner = count - 2;
    let rest = width.nm() - inner * finger.nm();
    let edge = rest / 2;
    let mut widths = vec![finger.nm(); usize::try_from(count).ok()?];
    let last = widths.len() - 1;
    widths[0] = edge;
    widths[last] = edge;
    widths[last / 2] += rest % 2;
    Some(Fingers { widths, outer })
}

/// Which board has the fingers at the edges, by the setting.
fn outer_of(values: &Values) -> usize {
    usize::from(values.choice(OUTER) == Some(MET))
}

/// The finger worked out for these boards.
fn worked_out(corner: &Corner) -> Length {
    let thinner = corner.thickness().min(corner.depth());
    nearest_sixteenth(thinner)
        .max(SIXTEENTH)
        .min(WIDEST_WORKED_OUT)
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
        let finger = set_length(joint, FINGER).unwrap_or_else(|| worked_out(&corner));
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
                    most: Length::from_nm(corner.width().nm() / 3),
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
        if finger < SIXTEENTH {
            return wrong(says![
                "The fingers are ",
                finger,
                " wide, narrower than ",
                SIXTEENTH,
                ": too thin to cut. Make them ",
                SIXTEENTH,
                " wide or more."
            ]);
        }
        let Some(laid) = fingers(width, finger, outer_of(values)) else {
            return wrong(says![
                "Fingers ",
                finger,
                " wide leave room for fewer than three across the ",
                width,
                " of the joint: make them ",
                Length::from_nm(width.nm() / 3),
                " wide or less."
            ]);
        };
        let mut findings = Vec::new();
        let usual = worked_out(&corner);
        if finger < EIGHTH {
            findings.push(Finding {
                level: Level::Warning,
                says: says![
                    "The fingers are ",
                    finger,
                    " wide, narrower than the narrowest usual cutter, 1/8\", the kerf of a \
                     standard saw blade."
                ],
                about: FINGER,
            });
        } else if 2 * finger.nm() < usual.nm() {
            findings.push(Finding {
                level: Level::Warning,
                says: says![
                    "The fingers are ",
                    finger,
                    " wide, less than half the ",
                    usual,
                    " worked out for boards this thick: fingers that thin break off easily \
                     and are slow to cut."
                ],
                about: FINGER,
            });
        }
        if finger > WIDEST_DADO {
            findings.push(Finding {
                level: Level::Note,
                says: says![
                    "Fingers ",
                    finger,
                    " wide are wider than the widest dado set, 13/16\": they are cut by hand \
                     or on a bandsaw, not on a box joint jig."
                ],
                about: FINGER,
            });
        }
        let count = laid.widths.len();
        let edge = Length::from_nm(laid.widths[0]);
        if edge != finger {
            let fingers = i64::try_from(count).unwrap_or(0);
            let below = Length::from_nm(fingers * finger.nm());
            let above = Length::from_nm((fingers + 2) * finger.nm());
            let (one, other) = (site.own_box(0), site.box_in(1, 0));
            let level = one.min.along(corner.t) == other.min.along(corner.t)
                && one.max.along(corner.t) == other.max.along(corner.t);
            let what = if level {
                "make the boards "
            } else {
                "make the stretch where the boards overlap "
            };
            findings.push(Finding {
                level: Level::Note,
                says: says![
                    format!("{count} fingers of "),
                    finger,
                    " leave ",
                    edge,
                    " at each edge: ",
                    what,
                    below,
                    " or ",
                    above,
                    " wide for fingers all ",
                    finger,
                    "."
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

fn set_finger(finger: i64) -> Vec<Setting> {
    vec![Setting::new(FINGER, Value::Length(inches_64(finger)))]
}

/// The made-up joints of this kind. The first is its picture: short
/// boards, so that the joint fills it.
fn cases(kind: &BoxJoint) -> Vec<Case> {
    // Made-up stock on the 1/64 in grid.
    let three_quarter = stock("box-board", inches_64(240), inches_64(48));
    let half = stock("half-board", inches_64(352), inches_64(32));
    let thin = stock("thin", inches_64(128), inches_64(16));
    let heavy = stock("heavy", inches_64(640), inches_64(128));
    let odd = stock("odd", inches_64(239), inches_64(47));
    let half_wide = stock("half-wide", inches_64(240), inches_64(32));
    let back = stock("back", inches_64(144), inches_64(48));
    let tall = stock("tall", inches_64(320), inches_64(48));
    let front = |stock, length| Board::new("Front", stock, length);
    let side = |stock, length| Board::new("Side", stock, length);
    let on_the_side = vec![Setting::new(OUTER, Value::Choice(MET.to_owned()))];
    vec![
        case(
            "a box corner of 3/4 in boards, defaults",
            turned(
                kind,
                [front(&three_quarter, 256), side(&three_quarter, 256)],
                Vec::new(),
            ),
        ),
        case(
            "a drawer of 1/2 in boards, eleven fingers",
            turned(kind, [front(&half, 1024), side(&half, 1280)], Vec::new()),
        ),
        case(
            "thin boards, the leftover in the edge fingers",
            turned(kind, [front(&thin, 512), side(&thin, 384)], Vec::new()),
        ),
        case(
            "a chest of heavy boards, the fingers 3/4 in",
            turned(kind, [front(&heavy, 2560), side(&heavy, 1920)], Vec::new()),
        ),
        case(
            "heavy boards with fingers 1 in, cut by hand",
            turned(
                kind,
                [front(&heavy, 2560), side(&heavy, 1920)],
                set_finger(64),
            ),
        ),
        case(
            "odd sizes",
            turned(kind, [front(&odd, 1279), side(&odd, 767)], Vec::new()),
        ),
        case(
            "a thinner side, the fingers as wide as it is thick",
            turned(
                kind,
                [front(&three_quarter, 1280), side(&half_wide, 768)],
                Vec::new(),
            ),
        ),
        case(
            "the edge fingers on the side",
            turned(
                kind,
                [front(&three_quarter, 1280), side(&three_quarter, 768)],
                on_the_side,
            ),
        ),
        case(
            "the widest fingers, three across",
            turned(
                kind,
                [front(&three_quarter, 1280), side(&three_quarter, 768)],
                set_finger(80),
            ),
        ),
        case(
            "the narrowest fingers, 1/16 in",
            turned(kind, [front(&thin, 512), side(&thin, 384)], set_finger(4)),
        ),
        case(
            "a narrower back above the bottom, its top level with the side's",
            turned(
                kind,
                [
                    Board::new("Back", &back, 1024).lifted(96),
                    side(&three_quarter, 768),
                ],
                Vec::new(),
            ),
        ),
        case(
            "a front taller than the side, standing past both its edges",
            turned(
                kind,
                [front(&tall, 1024).lifted(-32), side(&three_quarter, 768)],
                Vec::new(),
            ),
        ),
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &BoxJoint) -> Vec<Refusal> {
    let board = stock("box-board", inches_64(240), inches_64(48));
    let low = stock("low", inches_64(96), inches_64(48));
    let front = |length| Board::new("Front", &board, length);
    let side = |length| Board::new("Side", &board, length);
    vec![
        refusal(
            "a frame laid flat",
            flat(kind, &board),
            "Rail and Stile meet across their widths, as in a frame laid flat. A box joint's \
             fingers run through the boards' thickness, as at the corner of a box: stand both \
             on edge, or choose a miter or a half lap.",
        ),
        refusal(
            "a side only as long as the front is thick",
            turned(kind, [front(1280), side(48)], Vec::new()),
            "Side is only as long as Front is thick, so the joint would cut it into loose \
             pieces. Make Side longer.",
        ),
        refusal(
            "a side shorter than the front is thick",
            turned(kind, [front(1280), side(32)], Vec::new()),
            "Side is 1/4\" shorter than Front is thick, so it does not reach the inside \
             corner. Make Side longer.",
        ),
        refusal(
            "fingers too wide for three",
            turned(kind, [front(1280), side(768)], set_finger(81)),
            "Fingers 1 17/64\" wide leave room for fewer than three across the 3 3/4\" of the \
             joint: make them 1 1/4\" wide or less.",
        ),
        refusal(
            "fingers 1/64 in wide",
            turned(kind, [front(1280), side(768)], set_finger(1)),
            "The fingers are 1/64\" wide, narrower than 1/16\": too thin to cut. Make them \
             1/16\" wide or more.",
        ),
        refusal(
            "fingers of nothing",
            turned(kind, [front(1280), side(768)], set_finger(0)),
            "The fingers must be wider than nothing.",
        ),
        refusal(
            "a front too low for three fingers",
            turned(
                kind,
                [Board::new("Front", &low, 1280), side(768)],
                Vec::new(),
            ),
            "Fingers 3/4\" wide leave room for fewer than three across the 1 1/2\" of the \
             joint: make them 1/2\" wide or less.",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2 in (50,800,000 nm) in 1/4 in (6,350,000 nm) fingers: 8 whole, so
    /// 7, five of 1/4 in and 2 - 5/4 = 3/4 in left for the two edges, 3/8
    /// in (9,525,000 nm) each. 11 nm in 3 nm fingers: 3 whole, 3 fingers,
    /// one of 3 and 8 left: 4 each. 12 nm in 3: 4 whole, 3 fingers, 9 left,
    /// 4 each and 1 to the middle. 8 nm in 3: 2 whole, too few.
    #[test]
    fn every_finger_is_the_width_set_but_the_edges() {
        let laid = |width, finger| {
            fingers(Length::from_nm(width), Length::from_nm(finger), 0).map(|laid| laid.widths)
        };
        assert_eq!(
            laid(50_800_000, 6_350_000),
            Some(vec![
                9_525_000, 6_350_000, 6_350_000, 6_350_000, 6_350_000, 6_350_000, 9_525_000
            ])
        );
        assert_eq!(laid(11, 3), Some(vec![4, 3, 4]));
        assert_eq!(laid(12, 3), Some(vec![4, 4, 4]));
        assert_eq!(laid(13, 3), Some(vec![5, 3, 5]));
        assert_eq!(laid(8, 3), None);
        assert_eq!(laid(8, 0), None);
    }
}
