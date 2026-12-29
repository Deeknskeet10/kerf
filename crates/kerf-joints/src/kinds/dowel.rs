// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The dowel joint: round holes drilled in both parts where they meet,
//! and a bought dowel glued into each pair.
//!
//! The parts meet face to face as `super::fastened` lays them out: an end
//! or an edge of the first against a face of the other, at a corner or
//! away from one, or two edges side by side. The dowels stand in a row
//! along the joint, centred across its thickness, square to the faces
//! that meet. Each hole is a round (`docs/adr/0022-round-and-slanted-cuts.md`)
//! cut [`crate::REACH`] past the face it opens through, and each dowel the
//! same round, so a dowel fills its holes to the nanometre but for the
//! room left at their bottoms, which is declared as a void. A dowel sits
//! in the part that meets (ADR 0020): taking the joint apart, that part is
//! drawn back off the other with its dowels in it, as far as a dowel is
//! long, so that each can then be drawn from its hole clear of the other
//! part. Glue holds the joint; nothing in its shape does.
//!
//! The layout is for a doweling jig or marking pins, which drill each
//! hole square to its face; Kerf does not model the dowel's flutes or
//! chamfered ends. Kumiki has no dowel joint to port (Kerf's research
//! notes, `kumiki/04-catalogue-milestone4.md`, section 1a).
//!
//! # The dowels that are sold
//!
//! Rockler's "Spiral Dowel Pins - Choose size" (read on 28 December 2026
//! at <https://www.rockler.com/spiral-dowel-pins-choose-size>) lists
//! them "by diameter x length": "1/4"x1-1/2"", "5/16"x1-1/2"" and
//! "5/16"x2"", "3/8"x1-1/2"", "3/8"x2"" and "3/8"x2-1/2"",
//! "7/16"x1-1/2"" and "7/16"x2"", "1/2"x2"" and "1/2"x2-1/2"". Those are
//! [`SOLD`]. They are spiral pins; WOODWEB's guidelines (below) ask for
//! "multi-groove straight dowels, not spiral dowels". Kerf lists the sizes
//! Rockler sells and draws a plain round either way.
//!
//! # Its sizes
//!
//! - **Diameter.** "If possible, the diameter of a wooden dowel should be
//!   one third of the material thickness used" (DICTUM, "4 x 3 tips for
//!   dowelling with wooden dowels", 25 July 2022, read on 28 December 2026
//!   at <https://dictum.com/en/blog/tips-tricks/4-x-3-tips-for-dowelling-with-wooden-dowels>),
//!   and "Choose a dowel diameter that is approximately one-third to
//!   one-half the thickness of the wood being joined for ideal strength
//!   and alignment." (Kreg, "How to Use a Dowel Jig", 8 May 2025, read on
//!   28 December 2026 at <https://learn.kregtool.com/?p=31259>). The
//!   default is the largest sold diameter no more than DICTUM's third of
//!   the joint's thickness across the dowels, or the smallest sold where
//!   none is that small; it gives Rockler's figure for 3/4 in stock: "On
//!   3/4-in.-thick stock, use 1/4- or 5/16-in.-diameter dowels." (Rockler,
//!   "Building a Dowel Joint", 27 November 2020, read on 28 December 2026
//!   at <https://rockler.com/learn/building-a-dowel-joint>). Over half the
//!   thickness, Kreg's upper end, is warned about with Rockler's reason,
//!   which follows that sentence: "Thicker dowels will leave the walls of
//!   your stock too thin, weakening the joint." A hole that leaves less
//!   than 1/16 in of wood on either side of it is refused: that figure is
//!   Kerf's own reading.
//! - **Holes and room.** "Drill each of the dowel holes slightly deeper
//!   than one half the dowel length to create a little gap for excess
//!   glue." (Rockler, as above), and "The total length of the hole should
//!   therefore be approx. 3 mm deeper than the total length of the dowel."
//!   (DICTUM, "4 x 3 tips for dowelling with wooden dowels", 25 July 2022,
//!   read on 28 December 2026 at
//!   <https://dictum.com/en/blog/tips-tricks/4-x-3-tips-for-dowelling-with-wooden-dowels>).
//!   So each hole is the dowel's reach into its part and 1/16 in more
//!   ([`ROOM`]): two of those are 3.175 mm, DICTUM's "approx. 3 mm". The
//!   dowel reaches half its length into each part, except where the part
//!   it meets is too thin: a hole is never deeper than two thirds of the
//!   part it is drilled into, rounded down to 1/16 in, so that a third is
//!   left behind it, and the dowel then reaches less into that part and
//!   more into the other. The two thirds is Kerf's own rule.
//! - **Length.** The longest sold for the diameter that fits both parts
//!   so, or the shortest where none does.
//! - **How far in.** "The length of the dowel penetration should be one
//!   and one half to two times the diameter of the dowel." (WOODWEB,
//!   "Dowel case joinery guidelines", 25 April 2001, read on 28 December
//!   2026 at <https://woodweb.com/knowledge_base/Dowel_case_joinery_guidelines.html>):
//!   a dowel that reaches less than one and a half times its diameter into
//!   either part is warned about, in those words.
//! - **How many and how spaced.** "You need one dowel connection front to
//!   back for every 6" of panel plus the first dowel." (WOODWEB, as above),
//!   and "If your workpieces are less than three inches wide or so, two
//!   dowels will do the job." (Rockler, as above). So the count is one
//!   for every whole 6 in between the first and the last and one more,
//!   and never fewer than two unless two holes would not fit side by side
//!   with 1/4 in between. The first and last stand in from the ends of the
//!   joint by its thickness, and never so near that less than 1/4 in is
//!   left beside a hole: "Locate the dowel holes at least 1/4 in. away
//!   from the workpiece edges" (Rockler, as above), which is also what a
//!   margin set by hand is warned against. Standing in by the thickness is
//!   Kerf's own rule. Kreg's guide (as above) spaces them "5” to 8” apart"
//!   in 1/2 in stock, "5” to 10” inches apart" in 3/4 in stock and "8” to
//!   10” inches apart" in stock 1 in and thicker: dowels further apart than
//!   8 in in a joint up to 1/2 in thick, or than 10 in in a thicker one,
//!   are warned about. The count worked out is never fewer than keeps them
//!   within that, so that a default never warns about its own spacing: a
//!   joint of 3/4 in boards 11 41/64 in long, 10 9/64 in between the first
//!   and last, takes three dowels, not the two one per 6 in would give.
//! - **Across the grain** of a solid board met on its face, the rule of
//!   `super::fastened` ([`fastened::across_grain`]).
//!
//! Every default is rounded to a whole 1/16 in and none depends on the
//! project's units (`docs/adr/0012-joints-in-the-document.md`).

use kerf_core::{Joint, Length, Setting, Value};

use crate::made_up::{inches_64, stock};
use crate::{
    Accessory, Case, Finding, JointKind, JointResult, Level, Limits, Param, ParamKind, PartCut,
    Piece, Refusal, Resolved, Says, Site, Size, Source, Step, Values, Void, says,
};

use super::case_corner::boxed;
use super::fastened::{self, Faces, TIE, TIE_PARAM, faces, row, scenes, tied};
use super::{SIXTEENTH, WHOLE, case, down_to_sixteenth, nearest_sixteenth, refusal, set_length};

/// The dowel joint.
#[derive(Debug, Clone, Copy, Default)]
pub struct Dowel;

/// What the joint is called in its refusals.
const WORD: &str = "dowel joint";

/// The keys of the parameters. They never change once a released Kerf
/// has written them.
const DIAMETER: &str = "diameter";
const LENGTH: &str = "dowel-length";
const DEPTH: &str = "depth-in-other";
const ROOM_KEY: &str = "room";
const COUNT: &str = "count";
const MARGIN: &str = "margin";

const PARAMS: &[Param] = &[
    Param {
        key: DIAMETER,
        label: "Dowel diameter",
        help: "How thick the dowels are. A third to a half of the thickness of the wood is \
               usual; past a half the walls beside the holes are thin.",
        group: "Dowels",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: LENGTH,
        label: "Dowel length",
        help: "How long the dowels are, as bought.",
        group: "Dowels",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: COUNT,
        label: "How many",
        help: "How many dowels in the row. They are spread evenly between the first and the \
               last.",
        group: "Dowels",
        kind: ParamKind::Count,
        only_where_it_applies: false,
    },
    Param {
        key: MARGIN,
        label: "In from the ends",
        help: "How far the first and the last dowel's centres stand in from the ends of the \
               joint. Leave at least 1/4\" of wood beside each hole.",
        group: "Dowels",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: DEPTH,
        label: "Hole depth in the part met",
        help: "How deep the holes are drilled into the part the other stands against: the leg \
               an apron meets, the bottom a divider stands on, the second of two boards edge to \
               edge. The holes in the part that meets take the rest of the dowel and the same \
               room.",
        group: "Holes",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: ROOM_KEY,
        label: "Room at the bottom",
        help: "How much deeper each hole is than the dowel reaches, for glue.",
        group: "Holes",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    TIE_PARAM,
];

/// The dowels sold, as sixty-fourths of an inch: each diameter with its
/// lengths (Rockler, in this module's notes).
const SOLD: &[(i64, &[i64])] = &[
    (16, &[96]),
    (20, &[96, 128]),
    (24, &[96, 128, 160]),
    (28, &[96, 128]),
    (32, &[128, 160]),
];

/// 1/16 in, the room at the bottom of each hole.
const ROOM: Length = SIXTEENTH;

/// 1/4 in, the wood to leave beside a hole (Rockler).
const QUARTER: Length = inches_64(16);

/// 6 in, the panel each dowel after the first serves (WOODWEB).
const SIX_INCHES: Length = inches_64(384);

/// 10 in, the widest spacing Kreg's guide gives; 8 in, the widest it gives
/// for 1/2 in stock.
const TEN_INCHES: Length = inches_64(640);
const EIGHT_INCHES: Length = inches_64(512);
const HALF_INCH: Length = inches_64(32);

/// The deepest hole a part `depth` deep takes: two thirds of it, rounded
/// down to 1/16 in.
fn deepest(depth: Length) -> Length {
    down_to_sixteenth(Length::from_nm(depth.nm() * 2 / 3))
}

/// The lengths sold for `diameter`, or every length sold for a diameter
/// that is not.
fn lengths_for(diameter: Length) -> Vec<Length> {
    SOLD.iter()
        .find(|(across, _)| inches_64(*across) == diameter)
        .map_or_else(
            || vec![inches_64(96), inches_64(128), inches_64(160)],
            |(_, lengths)| lengths.iter().map(|length| inches_64(*length)).collect(),
        )
}

/// How far a dowel `length` long reaches into the part it meets by
/// default: half its length, rounded down to 1/16 in, or less where that
/// part takes no deeper hole, but never less than nothing.
fn reach_default(faces: &Faces, length: Length, room: Length) -> Length {
    let half = down_to_sixteenth(Length::from_nm(length.nm() / 2));
    half.min(Length::from_nm(deepest(faces.beyond).nm() - room.nm()))
        .max(Length::ZERO)
}

/// Every value of one joint, as numbers.
struct Set {
    diameter: Length,
    length: Length,
    depth: Length,
    room: Length,
    count: u32,
    margin: Length,
    low: bool,
}

impl Set {
    fn of(values: &Values, faces: &Faces) -> Option<Self> {
        Some(Self {
            diameter: values.length(DIAMETER)?,
            length: values.length(LENGTH)?,
            depth: values.length(DEPTH)?,
            room: values.length(ROOM_KEY)?,
            count: values.count(COUNT)?,
            margin: values.length(MARGIN)?,
            low: fastened::low(faces, values.toggle(TIE)),
        })
    }

    /// How far each dowel reaches into the part it meets, and into the
    /// part that meets.
    const fn reaches(&self) -> (Length, Length) {
        let into_other = self.depth.nm() - self.room.nm();
        (
            Length::from_nm(into_other),
            Length::from_nm(self.length.nm() - into_other),
        )
    }

    /// How deep the holes are in the part that meets.
    const fn own_depth(&self) -> Length {
        Length::from_nm(self.reaches().1.nm() + self.room.nm())
    }
}

impl JointKind for Dowel {
    fn key(&self) -> &'static str {
        "dowel"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Dowels"
    }

    fn about(&self) -> &'static str {
        "Round holes drilled in both parts and a bought dowel glued into each pair: an end or \
         an edge to a face, or two edges side by side. Laid out for a doweling jig, which \
         drills each hole square to its face."
    }

    fn params(&self) -> &'static [Param] {
        PARAMS
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        faces(site, WORD, false).map(|_| ())
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        let Ok(faces) = faces(site, WORD, false) else {
            return Values::default();
        };
        let thick = faces.thickness();
        let sold_diameter = SOLD
            .iter()
            .rev()
            .map(|(across, _)| inches_64(*across))
            .find(|across| 3 * across.nm() <= thick.nm())
            .unwrap_or(inches_64(SOLD[0].0));
        let diameter = set_length(joint, DIAMETER).unwrap_or(sold_diameter);
        let room = set_length(joint, ROOM_KEY).unwrap_or(ROOM);
        let fits = |length: Length| {
            let into_other = reach_default(&faces, length, room);
            length.nm() - into_other.nm() + room.nm() <= deepest(faces.behind).nm()
        };
        let lengths = lengths_for(diameter);
        let length = set_length(joint, LENGTH).unwrap_or_else(|| {
            lengths
                .iter()
                .rev()
                .copied()
                .find(|length| fits(*length))
                .unwrap_or(lengths[0])
        });
        let depth = set_length(joint, DEPTH).unwrap_or_else(|| {
            Length::from_nm(reach_default(&faces, length, room).nm() + room.nm())
        });
        let margin = set_length(joint, MARGIN).unwrap_or_else(|| {
            nearest_sixteenth(thick).max(Length::from_nm(diameter.nm() / 2 + QUARTER.nm()))
        });
        let span = faces.length().nm() - 2 * margin.nm();
        // One dowel each 6 in, and one more; but never so few that they
        // stand further apart than the widest spacing the warning holds
        // them to, so that a default never warns about its own spacing.
        let widest = widest_spacing(thick).nm();
        let worked_count = if span < diameter.nm() + QUARTER.nm() {
            1
        } else {
            let gaps = (span / SIX_INCHES.nm()).max((span + widest - 1) / widest);
            u32::try_from(gaps + 1).unwrap_or(u32::MAX).max(2)
        };
        let count = match joint.setting(COUNT) {
            Some(Value::Count(count)) => Some(*count),
            _ => None,
        };
        let low = super::set_toggle(joint, TIE);
        let length_value = |key, value: Length, set: bool, least: Length, most: Length| Resolved {
            key,
            value: Value::Length(value),
            set,
            limits: Limits::Length { least, most },
            applies: true,
        };
        let count_now = count.unwrap_or(worked_count);
        Values(vec![
            length_value(
                DIAMETER,
                diameter,
                set_length(joint, DIAMETER).is_some(),
                SIXTEENTH,
                thick,
            ),
            length_value(
                LENGTH,
                length,
                set_length(joint, LENGTH).is_some(),
                SIXTEENTH,
                Length::from_nm(faces.behind.nm() + faces.beyond.nm()),
            ),
            Resolved {
                key: COUNT,
                value: Value::Count(count_now),
                set: count.is_some(),
                limits: Limits::Count {
                    least: 1,
                    most: u32::try_from(faces.length().nm() / diameter.nm().max(1))
                        .unwrap_or(1)
                        .max(1),
                },
                applies: true,
            },
            length_value(
                MARGIN,
                margin,
                set_length(joint, MARGIN).is_some(),
                Length::ZERO,
                Length::from_nm(faces.length().nm() / 2),
            ),
            length_value(
                DEPTH,
                depth,
                set_length(joint, DEPTH).is_some(),
                SIXTEENTH,
                faces.beyond,
            ),
            length_value(
                ROOM_KEY,
                room,
                set_length(joint, ROOM_KEY).is_some(),
                Length::ZERO,
                faces.beyond,
            ),
            Resolved {
                key: TIE,
                value: Value::Toggle(low.unwrap_or(false)),
                set: low.is_some(),
                limits: Limits::None,
                applies: faces.t == kerf_core::Axis::Z && tied(faces.along, count_now, margin),
            },
        ])
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let Ok(faces) = faces(site, WORD, false) else {
            return Vec::new();
        };
        let Some(set) = Set::of(values, &faces) else {
            return Vec::new();
        };
        let (one, other) = (site.parts[0].part, site.parts[1].part);
        let wrong = |says, about| {
            vec![Finding {
                level: Level::Wrong,
                says,
                about,
            }]
        };
        if !set.diameter.is_positive() {
            return wrong(says!["The dowels must be thicker than nothing."], DIAMETER);
        }
        if set.count == 0 {
            return wrong(says!["A dowel joint needs at least one dowel."], COUNT);
        }
        if set.room < Length::ZERO {
            return wrong(
                says!["The room at the bottom of a hole cannot be less than nothing."],
                ROOM_KEY,
            );
        }
        let thick = faces.thickness();
        if set.diameter > thick {
            return wrong(
                says![
                    "Dowels ",
                    set.diameter,
                    " across do not fit in the ",
                    thick,
                    " thickness of the joint."
                ],
                DIAMETER,
            );
        }
        // The wood left each side of a hole centred across the joint; the
        // odd half nanometre goes to the high side, so the low side is the
        // thinner.
        let wall = Length::from_nm((thick.nm() - set.diameter.nm()).div_euclid(2));
        if wall < SIXTEENTH {
            return wrong(
                says![
                    "Dowels ",
                    set.diameter,
                    " across leave ",
                    wall,
                    " of wood each side of their holes in the ",
                    thick,
                    " thickness of the joint: leave at least 1/16\"."
                ],
                DIAMETER,
            );
        }
        let (into_other, into_own) = set.reaches();
        if !into_other.is_positive() {
            return wrong(
                says![
                    "The holes in ",
                    other,
                    " must be deeper than the ",
                    set.room,
                    " of room left at their bottoms."
                ],
                DEPTH,
            );
        }
        if set.depth >= faces.beyond {
            return wrong(
                says![
                    "Holes ",
                    set.depth,
                    " deep go through ",
                    other,
                    ", which is ",
                    faces.beyond,
                    " thick there: make them shallower."
                ],
                DEPTH,
            );
        }
        if !into_own.is_positive() {
            return wrong(
                says![
                    "Dowels ",
                    set.length,
                    " long go wholly into holes ",
                    set.depth,
                    " deep in ",
                    other,
                    ": make the dowels longer or the holes shallower."
                ],
                LENGTH,
            );
        }
        if set.own_depth() >= faces.behind {
            return wrong(
                says![
                    "Holes ",
                    set.own_depth(),
                    " deep go through ",
                    one,
                    ", which is ",
                    faces.behind,
                    " deep there: choose shorter dowels or deeper holes in ",
                    other,
                    "."
                ],
                LENGTH,
            );
        }
        let Some(centres) = row(faces.along, set.count, set.margin, set.low) else {
            return wrong(
                says![
                    "Dowels ",
                    set.margin,
                    " in from both ends leave no room between them along the ",
                    faces.length(),
                    " of the joint."
                ],
                MARGIN,
            );
        };
        let closest = centres
            .windows(2)
            .map(|pair| pair[1] - pair[0])
            .min()
            .map(Length::from_nm);
        if let Some(closest) = closest
            && closest <= set.diameter
        {
            return wrong(
                says![
                    format!("{} dowels ", set.count),
                    set.diameter,
                    " across do not fit side by side in the ",
                    faces.length(),
                    " of the joint: their holes run into each other."
                ],
                COUNT,
            );
        }
        let mut findings = Vec::new();
        if 2 * set.diameter.nm() > thick.nm() {
            findings.push(Finding {
                level: Level::Warning,
                says: says![
                    "Dowels ",
                    set.diameter,
                    " across are more than half the ",
                    thick,
                    " thickness of the joint, the most Kreg's guide gives. Rockler: \"Thicker \
                     dowels will leave the walls of your stock too thin, weakening the joint.\""
                ],
                about: DIAMETER,
            });
        }
        let nearest_end = centres
            .first()
            .zip(centres.last())
            .map(|(first, last)| {
                (first - faces.along[0].nm()).min(faces.along[1].nm() - last)
                    - set.diameter.nm() / 2
            })
            .map_or(Length::ZERO, Length::from_nm);
        if nearest_end < QUARTER {
            findings.push(Finding {
                level: Level::Warning,
                says: says![
                    "The holes come within ",
                    nearest_end.max(Length::ZERO),
                    " of the ends of the joint: locate them at least 1/4\" from the edges."
                ],
                about: MARGIN,
            });
        }
        let enough = Length::from_nm(set.diameter.nm() * 3 / 2);
        for (reach, part) in [(into_other, other), (into_own, one)] {
            if reach < enough {
                findings.push(Finding {
                    level: Level::Warning,
                    says: says![
                        "The dowels reach only ",
                        reach,
                        " into ",
                        part,
                        ": a dowel's reach into each part should be one and a half to two \
                         times its diameter, ",
                        enough,
                        " or more."
                    ],
                    about: DEPTH,
                });
            }
        }
        let widest = widest_spacing(thick);
        let widest_words = if thick <= HALF_INCH {
            " apart, more than the 8\" Kreg's guide gives as the widest spacing in 1/2\" stock: \
             add more."
        } else {
            " apart, more than the 10\" Kreg's guide gives as the widest spacing: add more."
        };
        if let Some(closest) = closest
            && closest > widest
        {
            findings.push(Finding {
                level: Level::Warning,
                says: says!["The dowels are ", closest, widest_words],
                about: COUNT,
            });
        }
        findings.extend(fastened::across_grain(site, &faces));
        let single = centres.len() == 1;
        let mut note = says![
            if single {
                "Drill a hole "
            } else {
                "Drill holes "
            },
            set.diameter,
            " across, ",
            set.own_depth(),
            " deep in ",
            one,
            " and ",
            set.depth,
            " deep in ",
            other,
            ", centred on the ",
            thick,
            if single {
                " thickness, its centre "
            } else {
                " thickness, their centres "
            }
        ]
        .bits()
        .to_vec();
        // Measured from the end the row is spread from, the end that is
        // not left the odd nanometre: a mirrored copy, its setting turned
        // over, reads the same.
        let from_ends: Vec<i64> = if set.low {
            centres
                .iter()
                .rev()
                .map(|centre| faces.along[1].nm() - centre)
                .collect()
        } else {
            centres
                .iter()
                .map(|centre| centre - faces.along[0].nm())
                .collect()
        };
        for (index, from_end) in from_ends.iter().enumerate() {
            let words = match (index, from_ends.len() - index) {
                (0, _) => "",
                (_, 1) => " and ",
                _ => ", ",
            };
            note.extend(
                says![words, Length::from_nm(*from_end)]
                    .bits()
                    .iter()
                    .cloned(),
            );
        }
        note.extend(says![" from one end of the joint."].bits().iter().cloned());
        findings.push(Finding {
            level: Level::Note,
            says: Says::of(note),
            about: WHOLE,
        });
        findings
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let faces = faces(site, WORD, false)?;
        let fault = || says!["Kerf could not build the dowel joint. Please report it."];
        let set = Set::of(values, &faces).ok_or_else(fault)?;
        let centres = row(faces.along, set.count, set.margin, set.low).ok_or_else(fault)?;
        let (into_other, into_own) = set.reaches();
        let (own_depth, depth) = (set.own_depth().nm(), set.depth.nm());
        let radius = Length::from_nm(set.diameter.nm() / 2);
        let across = faces.middle().nm();
        let reach = crate::REACH.nm();
        let carry = |solid: kerf_geom::Solid| site.stance(0).solid(&solid);
        let mut result = JointResult {
            cuts: [PartCut::default(), PartCut::default()],
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: faces.n.reversed(),
                travel: set.length,
            }],
        };
        let build = |result: &mut JointResult| -> Result<(), kerf_geom::SolidError> {
            for along in &centres {
                let round = |from: i64, to: i64| faces.round(*along, across, radius, from, to);
                result.cuts[0].removes.push(Piece {
                    label: "dowel hole",
                    solid: round(-own_depth, reach)?,
                });
                result.cuts[1].removes.push(Piece {
                    label: "dowel hole",
                    solid: carry(round(-reach, depth)?)?,
                });
                if set.room.is_positive() {
                    result.voids.push(Void {
                        within: 0,
                        solid: round(-own_depth, -into_own.nm())?,
                    });
                    result.voids.push(Void {
                        within: 1,
                        solid: carry(round(into_other.nm(), depth)?)?,
                    });
                }
                result.accessories.push(Accessory {
                    label: "dowel",
                    source: Source::Bought,
                    size: Size::Round {
                        diameter: Length::from_nm(2 * radius.nm()),
                        length: set.length,
                    },
                    trimmed: false,
                    within: 0,
                    solid: Some(round(-into_own.nm(), into_other.nm())?),
                    out: faces.n,
                    travel: into_own,
                    locks: false,
                });
            }
            Ok(())
        };
        build(&mut result).map_err(|_| fault())?;
        Ok(result)
    }

    fn cases(&self) -> Vec<Case> {
        cases(self)
    }

    fn refusals(&self) -> Vec<Refusal> {
        refusals(self)
    }

    fn mirrored(&self, joint: &Joint) -> Vec<Setting> {
        fastened::mirrored(joint)
    }
}

/// The widest Kreg's guide spaces dowels: 8 in in stock 1/2 in thick or
/// less, 10 in in thicker.
const fn widest_spacing(thick: Length) -> Length {
    if thick.nm() <= HALF_INCH.nm() {
        EIGHT_INCHES
    } else {
        TEN_INCHES
    }
}

/// The made-up joints of this kind.
fn cases(kind: &Dowel) -> Vec<Case> {
    // Made-up stock on the 1/64 in grid; the odd ones are an odd number
    // of nanometres.
    let apron = stock("apron", inches_64(192), inches_64(48));
    let leg = stock("leg", inches_64(112), inches_64(112));
    let board = stock("board", inches_64(256), inches_64(48));
    let half = stock("half-board", inches_64(256), inches_64(32));
    let thin = stock("thin", inches_64(128), inches_64(32));
    let heavy = stock("heavy", inches_64(352), inches_64(96));
    let post = stock("post", inches_64(224), inches_64(224));
    let odd = stock("odd", inches_64(255), inches_64(47));
    let wide = stock("wide", inches_64(640), inches_64(48));
    let set = |key: &str, value: Value| vec![Setting::new(key, value)];
    vec![
        case(
            "an apron into a leg, defaults",
            scenes::rail_into_post(kind, [&apron, &leg], [512, 768], 704, false, Vec::new()),
        ),
        case(
            "two boards edge to edge",
            scenes::edge_to_edge(kind, &board, 1280, Vec::new()),
        ),
        case(
            "a box corner of 1/2 in boards",
            boxed(kind, [&half, &half], [512, 384], Vec::new()),
        ),
        case(
            "thin boards edge to edge",
            scenes::edge_to_edge(kind, &thin, 768, Vec::new()),
        ),
        case(
            "a heavy rail into a post",
            scenes::rail_into_post(kind, [&heavy, &post], [960, 1920], 1600, false, Vec::new()),
        ),
        case(
            "odd boards edge to edge, three dowels with a nanometre over",
            scenes::edge_to_edge(kind, &odd, 959, Vec::new()),
        ),
        case(
            "odd boards edge to edge, spread from the other end",
            scenes::edge_to_edge(kind, &odd, 959, set(TIE, Value::Toggle(true))),
        ),
        case(
            "a divider on edge on a bottom",
            scenes::edge_on_face(kind, [&board, &wide], 768, Vec::new()),
        ),
        case(
            "a rail laid flat into a post",
            scenes::rail_into_post(kind, [&heavy, &post], [960, 1920], 1600, true, Vec::new()),
        ),
        case(
            "one dowel, the largest, 1/2 in in heavy stock",
            scenes::rail_into_post(
                kind,
                [&heavy, &post],
                [960, 1920],
                1600,
                false,
                vec![
                    Setting::new(COUNT, Value::Count(1)),
                    Setting::new(DIAMETER, Value::Length(inches_64(32))),
                    Setting::new(LENGTH, Value::Length(inches_64(160))),
                ],
            ),
        ),
        case(
            "no room at the bottoms",
            scenes::edge_to_edge(
                kind,
                &board,
                1280,
                set(ROOM_KEY, Value::Length(Length::ZERO)),
            ),
        ),
        case(
            "thin boards edge to edge, 10 in, two dowels set by hand",
            scenes::edge_to_edge(kind, &thin, 640, set(COUNT, Value::Count(2))),
        ),
        case(
            "boards edge to edge, 11 41/64 in",
            scenes::edge_to_edge(kind, &board, 745, Vec::new()),
        ),
        case(
            "3/8 in dowels in 1/2 in boards, 1/16 in walls",
            boxed(
                kind,
                [&half, &half],
                [512, 384],
                set(DIAMETER, Value::Length(inches_64(24))),
            ),
        ),
        case(
            "a batten across a top",
            scenes::batten_across(kind, [&apron, &wide], 1536, Vec::new()),
        ),
        case(
            "a batten across a top 4 in wide",
            scenes::batten_across(kind, [&apron, &board], 1536, Vec::new()),
        ),
        case(
            "a batten across a plywood top",
            scenes::panel(
                scenes::batten_across(kind, [&apron, &wide], 1536, Vec::new()),
                &[2],
            ),
        ),
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &Dowel) -> Vec<Refusal> {
    let apron = stock("apron", inches_64(192), inches_64(48));
    let leg = stock("leg", inches_64(112), inches_64(112));
    let board = stock("board", inches_64(256), inches_64(48));
    let half = stock("half-board", inches_64(256), inches_64(32));
    let set = |key: &str, value: Value| vec![Setting::new(key, value)];
    vec![
        refusal(
            "two rails end to end",
            scenes::end_to_end(kind, &apron),
            "Left rail and Right rail meet end to end. A dowel joint joins an end or an edge \
             of one part to a face of another, or two edges side by side.",
        ),
        refusal(
            "holes through the leg",
            scenes::rail_into_post(
                kind,
                [&apron, &leg],
                [512, 768],
                704,
                false,
                set(DEPTH, Value::Length(inches_64(112))),
            ),
            "Holes 1 3/4\" deep go through Post, which is 1 3/4\" thick there: make them \
             shallower.",
        ),
        refusal(
            "dowels thicker than the boards",
            boxed(
                kind,
                [&half, &half],
                [512, 384],
                set(DIAMETER, Value::Length(inches_64(40))),
            ),
            "Dowels 5/8\" across do not fit in the 1/2\" thickness of the joint.",
        ),
        refusal(
            "dowels that leave walls thinner than 1/16 in",
            boxed(
                kind,
                [&half, &half],
                [512, 384],
                set(DIAMETER, Value::Length(inches_64(28))),
            ),
            "Dowels 7/16\" across leave 1/32\" of wood each side of their holes in the 1/2\" \
             thickness of the joint: leave at least 1/16\".",
        ),
        refusal(
            "no dowels",
            scenes::edge_to_edge(kind, &board, 1280, set(COUNT, Value::Count(0))),
            "A dowel joint needs at least one dowel.",
        ),
        refusal(
            "dowels too many to fit",
            scenes::edge_to_edge(kind, &board, 128, set(COUNT, Value::Count(6))),
            "6 dowels 1/4\" across do not fit side by side in the 2\" of the joint: their \
             holes run into each other.",
        ),
    ]
}
