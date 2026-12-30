// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The finger splice: two boards of one section joined end to end by
//! square fingers that interlock, glued, so that the glue has long faces
//! of side grain to hold by.
//!
//! # How it is cut
//!
//! The fingers are laid across the boards' width, side by side, each
//! running the whole way through the thickness. The part picked first
//! keeps the first finger, the one at its low side in its own frame, and
//! every second one after; the other keeps the rest (Kumiki: "Timber1 keeps
//! the first finger", `kumiki/joints/workshop/splice/finger_splice_joint.py`,
//! MPL-2.0, commit `48d8048`). The fingers reach across the joint line by
//! half their length each way (`super::splice`): each board grows past its
//! stored end by its share, half the finger length, and loses from its
//! end the other's fingers. So each is cut half a finger longer than it is
//! stored. The joint comes apart as it goes together, pulled along its
//! length; it would slide apart through the thickness too.
//!
//! # Its sizes
//!
//! Kumiki's `cut_basic_finger_splice_joint` (`kumiki/joints/workshop/basic_joints.py`,
//! commit `48d8048`) cuts "a tapered splice with fingers about one board
//! thickness wide and twice that width long": the count is the width over
//! the thickness, rounded to the nearest whole number and at least 2, and
//! the length twice the width over the count. Kerf takes both, the length
//! rounded to the nearest 1/16 in, a half going down, and at least 1/16
//! in. No second source read gives a figure for a finger splice cut in a
//! shop, so they are Kumiki's. The fingers are as even as the grid allows:
//! each is the width divided by the count, rounded down to a whole
//! nanometre, and the nanometres left over go one each to the fingers
//! from the first.
//!
//! The finger joints that lengthen stock in a mill are another thing:
//! short, tapered and pressed, "When finger joints are cut with a high
//! slope, such as 1 in 12, the tip thickness must be no greater than 0.8
//! mm (1/32 in.)" (Wood Handbook, FPL-GTR-282, chapter 10, p. 10-16, read
//! on 30 December 2026 at
//! <https://research.fs.usda.gov/download/treesearch/62250.pdf>). Kerf
//! draws square fingers only, and does not draw the mill's tapered ones or
//! Kumiki's tapered default.
//!
//! # How strong it is
//!
//! Kumiki's count and length describe a tapered splice, and are moved here
//! onto square fingers, whose glue holds only on their cheeks of side
//! grain. The same page of the Wood Handbook: "To approximate the tensile
//! strength of clear solid wood, a scarf joint or finger joint ... should
//! have a surface area at least 10 times greater than the cross-sectional
//! area of the piece". On the 3 1/2 by 3/4 in picture the cheeks come to 1.6
//! times the section, and on thick stock the count falls to 2, a glued half
//! lap on edge. Square fingers of a sensible length cannot reach 10 times,
//! so a default is not warned of; the note says, from the joint as it is,
//! how many times the section its cheeks are, the Handbook's 10, and that a
//! scarf is the stronger way to lengthen a board that carries load.

use kerf_core::{Axis, Face, Joint, Length, Value};
use kerf_geom::Extent;

use crate::boxes::{reach_out, size, solid};
use crate::made_up::{inches_64, stock};
use crate::{
    Case, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind, PartCut, Piece,
    Refusal, Resolved, Says, Site, Step, Values, says,
};

use super::splice::{Ends, end_to_end, end_to_end_of, ends, fault, shares};
use super::{SIXTEENTH, WHOLE, case, nearest_sixteenth, refusal, set_length};

/// The finger splice.
#[derive(Debug, Clone, Copy, Default)]
pub struct FingerSplice;

/// Keys of the parameters. They never change once a released Kerf has
/// written them.
const COUNT: &str = "fingers";
const LENGTH: &str = "length";

const JOINS: &str = "A finger splice joins two boards of one size end to end.";

const PARAMS: &[Param] = &[
    Param {
        key: COUNT,
        label: "Fingers",
        help: "How many fingers across the width, counting both boards' together. Kumiki's \
               rule: about as wide as the boards are thick. No finger may be narrower than \
               1/16 in, Kerf's own figure, so a board takes at most one finger for each 1/16 in \
               of its width.",
        group: "",
        kind: ParamKind::Count,
        only_where_it_applies: false,
    },
    Param {
        key: LENGTH,
        label: "Finger length",
        help: "How long the fingers are. Each board is cut half of it longer than it is drawn. \
               Kumiki's rule: twice the fingers' width.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
];

/// The count of a joint as set, if a count is set.
fn set_count(joint: &Joint) -> Option<u32> {
    match joint.setting(COUNT)? {
        Value::Count(count) => Some(*count),
        _ => None,
    }
}

/// Where the fingers part across the width, from the low side of the
/// first part's own frame: `count + 1` places.
fn parting(ends: &Ends, count: u32) -> Vec<i64> {
    let (low, high) = (ends.one.min.x.nm(), ends.one.max.x.nm());
    let count = i64::from(count.max(1));
    let (each, left) = (
        (high - low).div_euclid(count),
        (high - low).rem_euclid(count),
    );
    (0..=count)
        .map(|at| low + at * each + at.min(left))
        .collect()
}

/// The count worked out for a board `wide` and `thick`: Kumiki's, a
/// finger about as wide as the board is thick, but no more than
/// [`most_fingers`] and at least two.
fn worked_count(wide: Length, thick: Length) -> u32 {
    let (across, thick) = (i128::from(wide.nm()), i128::from(thick.nm()).max(1));
    let rounded = (2 * across + thick) / (2 * thick);
    let rounded = u32::try_from(rounded).unwrap_or(u32::MAX);
    rounded.min(most_fingers(wide)).max(2)
}

/// The most fingers a board `wide` takes: one for each whole 1/16 in of
/// its width, so that no finger is narrower than 1/16 in, Kerf's own
/// figure for the narrowest finger a saw or a router bit cuts true.
fn most_fingers(wide: Length) -> u32 {
    u32::try_from(wide.nm().div_euclid(SIXTEENTH.nm())).unwrap_or(u32::MAX)
}

/// How many times the boards' section the fingers' glued cheeks are, to
/// a tenth: `count - 1` cheeks, each `length` long and as deep as the
/// boards are thick, over a section `wide` across and as thick, so
/// `(count - 1) length / wide`, a half going up.
fn cheeks(count: u32, length: Length, wide: Length) -> String {
    let top = 20 * i128::from(count.saturating_sub(1)) * i128::from(length.nm());
    let bottom = 2 * i128::from(wide.nm().max(1));
    let tenths = (top + bottom / 2) / bottom;
    format!("{}.{}", tenths / 10, tenths % 10)
}

impl JointKind for FingerSplice {
    fn key(&self) -> &'static str {
        "finger-splice"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Finger splice"
    }

    fn about(&self) -> &'static str {
        "Two boards of one size joined end to end by square fingers that interlock across the \
         width and run through the thickness, glued, so that the glue holds on long faces of \
         side grain. Even so, glued only on the fingers' cheeks it is much weaker than the board: \
         it is for a board that carries little. The fingers are about as wide as the boards are thick and twice that long, \
         Kumiki's figures. Each board is cut half a finger longer than it is drawn. Square \
         fingers only: the short tapered finger joint a mill presses into stock is not \
         offered."
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        ends(site, JOINS).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        let Ok(ends) = ends(site, JOINS) else {
            return Values::default();
        };
        let (wide, thick) = (size(ends.one, Axis::X), size(ends.one, Axis::Y));
        let count = set_count(joint).unwrap_or_else(|| worked_count(wide, thick));
        let each = Length::from_nm(wide.nm() / i64::from(count.max(1)));
        let length = set_length(joint, LENGTH)
            .unwrap_or_else(|| nearest_sixteenth(Length::from_nm(2 * each.nm())).max(SIXTEENTH));
        let shortest = ends.lengths()[0].min(ends.lengths()[1]);
        let most = most_fingers(wide).max(2);
        Values(vec![
            Resolved {
                key: COUNT,
                value: Value::Count(count),
                set: set_count(joint).is_some(),
                limits: Limits::Count { least: 2, most },
                applies: true,
            },
            Resolved {
                key: LENGTH,
                value: Value::Length(length),
                set: set_length(joint, LENGTH).is_some(),
                limits: Limits::Length {
                    least: Length::SIXTY_FOURTH_INCH,
                    most: Length::from_nm(2 * (shortest.nm() - 1)).max(Length::SIXTY_FOURTH_INCH),
                },
                applies: true,
            },
        ])
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let Ok(ends) = ends(site, JOINS) else {
            return Vec::new();
        };
        let (one, other) = (site.parts[0].part, site.parts[1].part);
        let count = values.count(COUNT).unwrap_or(0);
        let length = values.length(LENGTH).unwrap_or(Length::ZERO);
        let wrong = |about, says| {
            vec![Finding {
                level: Level::Wrong,
                says,
                about,
            }]
        };
        let wide = size(ends.one, Axis::X);
        if count < 2 {
            return wrong(
                COUNT,
                says!["A finger splice needs at least two fingers, one on each board."],
            );
        }
        let most = most_fingers(wide);
        if most < 2 {
            return wrong(
                COUNT,
                says![
                    "Boards ",
                    wide,
                    " wide are too narrow for a finger splice: two fingers would each be \
                     narrower than ",
                    SIXTEENTH,
                    ", too thin to cut."
                ],
            );
        }
        if count > most {
            return wrong(
                COUNT,
                says![
                    format!("{count} fingers cannot be laid across "),
                    wide,
                    ": each would be narrower than ",
                    SIXTEENTH,
                    format!(", too thin to cut. Use at most {most}.")
                ],
            );
        }
        if !length.is_positive() {
            return wrong(
                LENGTH,
                says!["The fingers' length must be more than nothing."],
            );
        }
        let [into_first, into_second] = shares(length);
        let [first_long, second_long] = ends.lengths();
        for (share, part, long) in [
            (into_second, other, second_long),
            (into_first, one, first_long),
        ] {
            if share >= long.nm() {
                return wrong(
                    LENGTH,
                    says![
                        "Half the fingers' length, ",
                        Length::from_nm(share),
                        ", reaches as far as the other end of ",
                        part,
                        ", which is ",
                        long,
                        " long: make the fingers shorter than twice that."
                    ],
                );
            }
        }
        vec![Finding {
            level: Level::Note,
            says: says![format!(
                "A finger splice holds by its glue: glue every finger. Its glued cheeks of side \
                 grain are {} times the boards' section, and the Wood Handbook asks a glued end \
                 joint for 10 times \"to approximate the tensile strength of clear solid wood\": \
                 it is much weaker than the board. To lengthen a board that carries load, a scarf \
                 is the stronger way.",
                cheeks(count, length, wide)
            )],
            about: WHOLE,
        }]
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let ends = ends(site, JOINS)?;
        let count = values.count(COUNT).unwrap_or(2);
        let length = values.length(LENGTH).unwrap_or(Length::ZERO);
        let [a, b] = shares(length);
        let places = parting(&ends, count);
        let mine_zone = ends.span(Length::ZERO, Length::from_nm(b));
        let theirs_zone = ends.span(Length::from_nm(-a), Length::ZERO);
        let finger = |zone: Extent, at: usize| Extent {
            min: zone.min.with(Axis::X, Length::from_nm(places[at])),
            max: zone.max.with(Axis::X, Length::from_nm(places[at + 1])),
        };
        let carry = |extent: Extent| {
            site.stance(0)
                .solid(&solid(extent).map_err(|_| fault())?)
                .map_err(|_| fault())
        };
        let (mut my_keeps, mut my_removes, mut their_keeps, mut their_removes) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for at in 0..places.len() - 1 {
            if at % 2 == 0 {
                let kept = finger(mine_zone, at);
                my_keeps.push(Piece {
                    label: "finger",
                    solid: solid(kept).map_err(|_| fault())?,
                });
                their_removes.push(Piece {
                    label: "finger slot",
                    solid: carry(reach_out(kept, ends.other))?,
                });
            } else {
                let kept = finger(theirs_zone, at);
                their_keeps.push(Piece {
                    label: "finger",
                    solid: carry(kept)?,
                });
                my_removes.push(Piece {
                    label: "finger slot",
                    solid: solid(reach_out(kept, ends.one)).map_err(|_| fault())?,
                });
            }
        }
        Ok(JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face: Face::looking(ends.n),
                        by: Length::from_nm(b),
                        keeps: my_keeps,
                    }],
                    removes: my_removes,
                },
                PartCut {
                    grows: vec![Growth {
                        face: site.parts[1].face,
                        by: Length::from_nm(a),
                        keeps: their_keeps,
                    }],
                    removes: their_removes,
                },
            ],
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: ends.n.reversed(),
                travel: length,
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

/// The made-up joints of this kind. The first is its picture: two boards
/// 3/4 in thick and 3 1/2 in wide lying flat end to end, 12 in long each,
/// the fingers seen from above.
fn cases(kind: &FingerSplice) -> Vec<Case> {
    let board = stock("board", inches_64(224), inches_64(48));
    let odd = stock("odd", inches_64(225), inches_64(47));
    let wide = stock("wide", inches_64(576), inches_64(32));
    let timber = stock("timber", inches_64(384), inches_64(256));
    let veneer = stock("veneer", inches_64(384), inches_64(2));
    let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
    vec![
        case(
            "two 1x4 boards, fingers seen from above",
            end_to_end(kind, &board, [768, 768], false, Vec::new()),
        ),
        case(
            "two fingers, the fewest",
            end_to_end(
                kind,
                &board,
                [768, 768],
                false,
                vec![set(COUNT, Value::Count(2))],
            ),
        ),
        case(
            "an even count, six",
            end_to_end(
                kind,
                &board,
                [768, 768],
                false,
                vec![set(COUNT, Value::Count(6))],
            ),
        ),
        case(
            "odd sizes, seven fingers uneven by a nanometre",
            end_to_end(
                kind,
                &odd,
                [767, 769],
                false,
                vec![set(COUNT, Value::Count(7))],
            ),
        ),
        case(
            "a wide thin board, many fingers",
            end_to_end(kind, &wide, [768, 768], true, Vec::new()),
        ),
        case(
            "timbers on edge",
            end_to_end(kind, &timber, [1536, 1536], true, Vec::new()),
        ),
        case(
            "the most fingers, each 1/16 in",
            end_to_end(
                kind,
                &board,
                [768, 768],
                false,
                vec![set(COUNT, Value::Count(56))],
            ),
        ),
        case(
            "a thin veneer, its fingers held to 1/16 in",
            end_to_end(kind, &veneer, [384, 384], false, Vec::new()),
        ),
        case(
            "the shortest fingers, 1/64 in",
            end_to_end(
                kind,
                &board,
                [768, 768],
                false,
                vec![set(LENGTH, Value::Length(inches_64(1)))],
            ),
        ),
        case(
            "the longest fingers, 1/64 in short of an end",
            end_to_end_of(
                kind,
                [&board, &board],
                [768, 400],
                false,
                vec![set(LENGTH, Value::Length(inches_64(798)))],
            ),
        ),
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &FingerSplice) -> Vec<Refusal> {
    let board = stock("board", inches_64(224), inches_64(48));
    let narrow = stock("narrow", inches_64(192), inches_64(48));
    let sliver = stock("sliver", inches_64(7), inches_64(2));
    let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
    vec![
        refusal(
            "boards of two widths",
            end_to_end_of(kind, [&board, &narrow], [768, 768], false, Vec::new()),
            "Left and Right are not the same size across, lined up: their sides are 1/2\" apart. \
             A finger splice joins two boards of one size end to end.",
        ),
        refusal(
            "one finger",
            end_to_end(
                kind,
                &board,
                [768, 768],
                false,
                vec![set(COUNT, Value::Count(1))],
            ),
            "A finger splice needs at least two fingers, one on each board.",
        ),
        refusal(
            "a finger narrower than 1/16 in",
            end_to_end(
                kind,
                &board,
                [768, 768],
                false,
                vec![set(COUNT, Value::Count(57))],
            ),
            "57 fingers cannot be laid across 3 1/2\": each would be narrower than 1/16\", too \
             thin to cut. Use at most 56.",
        ),
        refusal(
            "boards too narrow for two fingers",
            end_to_end(kind, &sliver, [768, 768], false, Vec::new()),
            "Boards 7/64\" wide are too narrow for a finger splice: two fingers would each be \
             narrower than 1/16\", too thin to cut.",
        ),
        refusal(
            "fingers longer than twice a board",
            end_to_end_of(
                kind,
                [&board, &board],
                [768, 400],
                false,
                vec![set(LENGTH, Value::Length(inches_64(800)))],
            ),
            "Half the fingers' length, 6 1/4\", reaches as far as the other end of Right, which \
             is 6 1/4\" long: make the fingers shorter than twice that.",
        ),
        refusal(
            "fingers of no length",
            end_to_end(
                kind,
                &board,
                [768, 768],
                false,
                vec![set(LENGTH, Value::Length(Length::ZERO))],
            ),
            "The fingers' length must be more than nothing.",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use kerf_core::{Direction, Point3};

    use super::*;

    /// 3 1/2 in is 88,900,000 nm. Six fingers: 14,816,666 nm each and 4 nm
    /// over, one each to the first four. A 1/64 in grid width always
    /// divides by five (396,875 is 5^5 x 127), so six is the count that
    /// leaves nanometres over.
    #[test]
    fn the_nanometres_left_over_go_one_each_to_the_first_fingers() {
        let one = Extent {
            min: Point3::default(),
            max: Point3::new(
                Length::from_nm(88_900_000),
                Length::from_nm(19_050_000),
                Length::from_nm(304_800_000),
            ),
        };
        let ends = Ends {
            one,
            other: one,
            n: Direction::plus(Axis::Z),
        };
        assert_eq!(
            parting(&ends, 6),
            [
                0, 14_816_667, 29_633_334, 44_450_001, 59_266_668, 74_083_334, 88_900_000
            ]
        );
    }
}
