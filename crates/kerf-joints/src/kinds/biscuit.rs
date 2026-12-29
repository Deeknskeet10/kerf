// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The biscuit joint: a slot cut by a biscuit joiner's blade in each part
//! where they meet, and a bought biscuit glued into each pair.
//!
//! The parts meet face to face as `super::fastened` lays them out: an end
//! or an edge of the first against a face of the other, or two edges side
//! by side. The biscuits stand in a row along the joint. A slot is what
//! the joiner's blade, plunged into the face, cuts: the part of its round
//! beyond that face (`kerf_geom::round_slice`,
//! `docs/adr/0022-round-and-slanted-cuts.md`), as thick as the blade, its
//! flat side on the joint's plane. It is cut [`crate::REACH`] past the face
//! it opens through. The biscuit is a lens, two slices back to back
//! (`kerf_geom::lens`), as long and as wide as the maker gives it; it is
//! shorter than the slot and less deep, and the room left in each slot is
//! declared as a void. A biscuit sits in the part that meets (ADR 0020):
//! taking the joint apart, that part is drawn back off the other with its
//! biscuits in it, as far as a biscuit is wide, so that each can then be
//! drawn from its slot clear of the other part. Glue holds the joint.
//!
//! The layout is for a biscuit joiner (a plate joiner) with its standard
//! 4 in blade, referenced from a face of the part; Kerf does not model the
//! biscuit's swelling in the glue. Kumiki has no biscuit joint to port
//! (Kerf's research notes, `kumiki/04-catalogue-milestone4.md`, section
//! 1a).
//!
//! # The biscuits and their slots
//!
//! Lamello, which makes them, gives "Size 20 56 × 23 × 4 mm", "Size 10
//! 53 × 19 × 4 mm" and "Size 0 47 × 15 × 4 mm", cut with a "Cutter Ø 100
//! × 4 × Ø 22 mm (standard cutter)" ("Lamello System" brochure, read on
//! 28 December 2026 at
//! <https://lamello.com/fileadmin/Downloads/Broschueren/Lamello_System/PDF/Lamello_System_Broschuere_EN.pdf>).
//! So the blade is a round of 50 mm and the slot and the biscuit 4 mm
//! thick. The same page's drawing under "Installation" gives the slot's
//! depth for each size, and its "Depth adjustment" the dial's settings "20
//! 10 0": 12.3 mm for size 20, 10 mm for size 10 and 8 mm for size 0
//! (brochure page 9, read for Kerf with `pdftotext` and as a picture of
//! the page on 28 December 2026). Each is more than half its biscuit's
//! width, as Woodcraft asks: "Use the depth-setting dial to ensure the
//! slot is slightly deeper than half the biscuit's width." (Joe
//! Hurst-Wajszczuk, "Mastering the Biscuit Joint", Woodcraft, 7 February
//! 2008, read on 28 December 2026 at
//! <https://woodcraft.com/blog_entries/biscuit-joining-basics>).
//!
//! # Which size, how many, where
//!
//! - **Size.** Trend's biscuits, sold by Rockler ("Trend Beech Biscuits,
//!   100 Packs", read on 28 December 2026 at
//!   <https://www.rockler.com/trend-beech-biscuits-100-packs>), say which
//!   wood each is for: #0 "For Wood Thickness: 5/16'' to 15/32'' (8mm to
//!   12mm)", #10 "33/64'' to 45/64'' (13mm to 18mm)", #20 "3/4''+ (19mm
//!   and thicker)". The default is by the joint's thickness across the
//!   slot, so, stepping down a size while the slot would be longer than
//!   the joint. Wood thinner than 5/16 in is warned about in Trend's words.
//!   A joint too short for the slot of the smallest, #0, is refused, and
//!   the refusal names dowels and a pocket screw, which need less length.
//!   A slot deeper than the part it is cut in is wrong. Lamello's table of
//!   "Joining methods" (brochure page 9, as above) draws a T-joint, an end
//!   or an edge on a face, for each size, and gives the least thickness of
//!   the part slotted in its face as "≥ 13 mm" for size 20, "≥ 11 mm" for
//!   size 10 and "≥ 9 mm" for size 0: a part met on its face that is
//!   thinner than its size's figure is warned about.
//! - **How many.** "space biscuits every 6-10 inches on center" and "the
//!   centerline of the end biscuits is 2-3 inches from the end of the
//!   workpiece" (DeWalt, DW682 manual, read on 28 December 2026 at
//!   <https://www.manualslib.com/manual/846892/Dewalt-Dw682.html?page=11>);
//!   Woodcraft (as above) puts them "Every 8", starting 3" from the ends."
//!   The end ones stand in 2 in, DeWalt's nearer figure, and there are as
//!   many as keep them no more than 8 in apart; a joint too short for two
//!   whole slots that far in has one, in the middle. Biscuits more than
//!   10 in apart are warned about. Those readings are Kerf's own.
//! - **Across the thickness.** "When working with material up to 1" thick,
//!   we advise to use a single biscuit located in the approximate center of
//!   the material thickness. If thicker stock is to be joined, you may
//!   choose to use 2 biscuits across the thickness for greater strength (see
//!   Figure 14)." (DeWalt, as above). Centred by default, and set from one
//!   face otherwise: the part's own face at the low end of its thickness,
//!   which a mirror carries to the same face of the copy. The joint is not
//!   told which of its faces shows, so the panel calls it "one face". Kerf
//!   draws one row; a joint over 1 in thick has a note that says DeWalt's
//!   second row is possible and is not drawn.
//! - **Across the grain** of a solid board met on its face, the rule of
//!   `super::fastened` ([`fastened::across_grain`]).

use kerf_core::{Joint, Length, Setting, Value};
use kerf_geom::Slice;

use crate::made_up::{inches_64, stock};
use crate::{
    Accessory, Case, Choice, Finding, JointKind, JointResult, Level, Limits, Param, ParamKind,
    PartCut, Piece, Refusal, Resolved, Says, Site, Size, Source, Step, Values, Void, says,
};

use super::case_corner::boxed;
use super::fastened::{self, Faces, TIE, TIE_PARAM, faces, row, scenes, tied};
use super::{case, refusal, set_length};

/// The biscuit joint.
#[derive(Debug, Clone, Copy, Default)]
pub struct Biscuit;

/// What the joint is called in its refusals.
const WORD: &str = "biscuit joint";

/// The keys of the parameters. They never change once a released Kerf
/// has written them.
const SIZE: &str = "size";
const COUNT: &str = "count";
const MARGIN: &str = "margin";
const SET_IN: &str = "from-back";

const fn mm(millimetres: i64) -> Length {
    Length::from_nm(millimetres * Length::NM_PER_MM)
}

/// One size of biscuit: its trade name, its length and width (Lamello),
/// the depth of its slot, and the least thickness of a part slotted in
/// its face (all three Lamello).
struct Kind {
    key: &'static str,
    name: &'static str,
    length: Length,
    width: Length,
    depth: Length,
    surface: Length,
}

/// The three sizes, smallest first.
const SIZES: [Kind; 3] = [
    Kind {
        key: "0",
        name: "#0",
        length: mm(47),
        width: mm(15),
        depth: mm(8),
        surface: mm(9),
    },
    Kind {
        key: "10",
        name: "#10",
        length: mm(53),
        width: mm(19),
        depth: mm(10),
        surface: mm(11),
    },
    Kind {
        key: "20",
        name: "#20",
        length: mm(56),
        width: mm(23),
        depth: Length::from_nm(12_300_000),
        surface: mm(13),
    },
];

/// The least thickness of wood each size is sold for (Trend), as
/// sixty-fourths of an inch.
const FOR_WOOD: [i64; 3] = [20, 33, 48];

/// The blade's round: 100 mm across.
const BLADE: Length = mm(50);

/// The blade's thickness, the slot's and the biscuit's: 4 mm.
const THICK: Length = mm(4);

/// 2 in, how far the end biscuits stand in (DeWalt).
const MARGIN_DEFAULT: Length = inches_64(128);

/// 8 in, the most between biscuits by default (Woodcraft).
const EIGHT_INCHES: Length = inches_64(512);

/// 10 in, the most DeWalt spaces them.
const TEN_INCHES: Length = inches_64(640);

/// 1 in, the thickest material DeWalt joins with one biscuit.
const ONE_INCH: Length = inches_64(64);

const SIZE_CHOICES: &[Choice] = &[
    Choice {
        key: "0",
        label: "#0",
    },
    Choice {
        key: "10",
        label: "#10",
    },
    Choice {
        key: "20",
        label: "#20",
    },
];

const PARAMS: &[Param] = &[
    Param {
        key: SIZE,
        label: "Biscuit size",
        help: "Which biscuit: #0 for wood about 5/16\" to 15/32\" thick, #10 for 33/64\" to \
               45/64\", #20 for 3/4\" and thicker.",
        group: "",
        kind: ParamKind::Choice(SIZE_CHOICES),
        only_where_it_applies: false,
    },
    Param {
        key: COUNT,
        label: "How many",
        help: "How many biscuits in the row, spread evenly between the first and the last.",
        group: "",
        kind: ParamKind::Count,
        only_where_it_applies: false,
    },
    Param {
        key: MARGIN,
        label: "In from the ends",
        help: "How far the first and the last biscuit's centres stand in from the ends of the \
               joint: 2\" to 3\" is usual.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: SET_IN,
        label: "Slot centre from one face",
        help: "How far the middle of the slots stands from one broad face of the part that \
               meets, the face you set the joiner's fence from if you reference a face. \
               Centred on the thickness by default. The face is the part's own, not the \
               furniture's front or back: look at the view, and measure from the other face \
               instead if the slots come out on the wrong side.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    TIE_PARAM,
];

/// How long the slot of a biscuit of size `kind` is on the face: the
/// chord of the blade's round at its depth, to the nanometre below.
fn slot_length(kind: &Kind) -> Length {
    let (radius, line) = (BLADE.nm(), BLADE.nm() - kind.depth.nm());
    let half = (radius * radius - line * line).isqrt();
    Length::from_nm(2 * half)
}

/// The size of biscuit a key names.
fn size_of(key: &str) -> Option<&'static Kind> {
    SIZES.iter().find(|kind| kind.key == key)
}

/// The radius of the round each half of a biscuit is a slice of: the
/// round through its two tips and the middle of its side, (L²/4 + h²) / 2h
/// for a biscuit `L` long and `2h` wide, to the nanometre below.
fn biscuit_radius(kind: &Kind) -> Length {
    let (long, half) = (
        i128::from(kind.length.nm()),
        i128::from(kind.width.nm() / 2),
    );
    let radius = (long * long / 4 + half * half) / (2 * half);
    Length::from_nm(i64::try_from(radius).unwrap_or(i64::MAX))
}

/// Every value of one joint, as numbers.
struct Set {
    kind: &'static Kind,
    count: u32,
    margin: Length,
    set_in: Length,
    low: bool,
}

impl Set {
    fn of(values: &Values, faces: &Faces) -> Option<Self> {
        Some(Self {
            kind: size_of(values.choice(SIZE)?)?,
            count: values.count(COUNT)?,
            margin: values.length(MARGIN)?,
            set_in: values.length(SET_IN)?,
            low: fastened::low(faces, values.toggle(TIE)),
        })
    }
}

impl JointKind for Biscuit {
    fn key(&self) -> &'static str {
        "biscuit"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Biscuits"
    }

    fn about(&self) -> &'static str {
        "A slot cut in each part by a biscuit joiner and a bought biscuit glued into each pair: \
         an end or an edge to a face, or two edges side by side. Quick to line up. Laid out \
         for a joiner with the standard 4\" blade."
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
        let (thick, long) = (faces.thickness(), faces.length());
        let by_wood = FOR_WOOD
            .iter()
            .rposition(|least| inches_64(*least) <= thick)
            .unwrap_or(0);
        let fitting = (0..=by_wood)
            .rev()
            .find(|index| slot_length(&SIZES[*index]) <= long)
            .unwrap_or(0);
        let set_size = match joint.setting(SIZE) {
            Some(Value::Choice(key)) if size_of(key).is_some() => Some(key.clone()),
            _ => None,
        };
        let size_key = set_size
            .clone()
            .unwrap_or_else(|| SIZES[fitting].key.to_owned());
        let kind = size_of(&size_key).unwrap_or(&SIZES[fitting]);
        let slot = slot_length(kind);
        let margin = set_length(joint, MARGIN).unwrap_or(MARGIN_DEFAULT);
        let between = long.nm() - 2 * margin.nm();
        let worked_count = if between < slot.nm() {
            1
        } else {
            u32::try_from((between + EIGHT_INCHES.nm() - 1) / EIGHT_INCHES.nm() + 1)
                .unwrap_or(u32::MAX)
        };
        let count = match joint.setting(COUNT) {
            Some(Value::Count(count)) => Some(*count),
            _ => None,
        };
        let count_now = count.unwrap_or(worked_count);
        let set_in = set_length(joint, SET_IN)
            .unwrap_or(Length::from_nm(faces.middle().nm() - faces.across[0].nm()));
        let low = super::set_toggle(joint, TIE);
        Values(vec![
            Resolved {
                key: SIZE,
                value: Value::Choice(size_key),
                set: set_size.is_some(),
                limits: Limits::None,
                applies: true,
            },
            Resolved {
                key: COUNT,
                value: Value::Count(count_now),
                set: count.is_some(),
                limits: Limits::Count {
                    least: 1,
                    most: u32::try_from(long.nm() / slot.nm().max(1))
                        .unwrap_or(1)
                        .max(1),
                },
                applies: true,
            },
            Resolved {
                key: MARGIN,
                value: Value::Length(margin),
                set: set_length(joint, MARGIN).is_some(),
                limits: Limits::Length {
                    least: Length::ZERO,
                    most: Length::from_nm(long.nm() / 2),
                },
                applies: count_now > 1,
            },
            Resolved {
                key: SET_IN,
                value: Value::Length(set_in),
                set: set_length(joint, SET_IN).is_some(),
                limits: Limits::Length {
                    least: Length::from_nm(THICK.nm() / 2),
                    most: Length::from_nm(thick.nm() - THICK.nm() / 2),
                },
                applies: true,
            },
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
        let name = set.kind.name;
        let wrong = |says, about| {
            vec![Finding {
                level: Level::Wrong,
                says,
                about,
            }]
        };
        if set.count == 0 {
            return wrong(says!["A biscuit joint needs at least one biscuit."], COUNT);
        }
        let thick = faces.thickness();
        let half = THICK.nm() / 2;
        if set.set_in.nm() < half || set.set_in.nm() + half > thick.nm() {
            return wrong(
                says![
                    "A slot 4 mm thick centred ",
                    set.set_in,
                    " from one face does not fit in the ",
                    thick,
                    " thickness of the joint."
                ],
                SET_IN,
            );
        }
        let slot = slot_length(set.kind);
        if slot > faces.length() && set.kind.key == SIZES[0].key {
            return wrong(
                says![
                    "The joint is ",
                    faces.length(),
                    " long, shorter than the ",
                    slot,
                    " slot of the smallest biscuit, #0: join it with dowels or a pocket screw."
                ],
                SIZE,
            );
        }
        if slot > faces.length() {
            return wrong(
                says![
                    format!("The slot for a {name} biscuit is "),
                    slot,
                    " long, longer than the ",
                    faces.length(),
                    " of the joint: choose a smaller biscuit."
                ],
                SIZE,
            );
        }
        for (deep, part) in [(faces.beyond, other), (faces.behind, one)] {
            if set.kind.depth >= deep {
                return wrong(
                    says![
                        format!("The slot for a {name} biscuit is "),
                        set.kind.depth,
                        " deep, and goes through ",
                        part,
                        ", which is ",
                        deep,
                        " there: choose a smaller biscuit."
                    ],
                    SIZE,
                );
            }
        }
        let Some(centres) = row(faces.along, set.count, set.margin, set.low) else {
            return wrong(
                says![
                    "Biscuits ",
                    set.margin,
                    " in from both ends leave no room between them along the ",
                    faces.length(),
                    " of the joint."
                ],
                MARGIN,
            );
        };
        let ends_out = centres
            .first()
            .zip(centres.last())
            .is_some_and(|(first, last)| {
                first - slot.nm() / 2 < faces.along[0].nm()
                    || last + slot.nm() / 2 > faces.along[1].nm()
            });
        if ends_out {
            return wrong(
                says![
                    "Biscuits ",
                    set.margin,
                    format!(
                        " in from the ends put their slots out past the ends of the joint: a {name} slot is "
                    ),
                    slot,
                    " long."
                ],
                MARGIN,
            );
        }
        let closest = centres
            .windows(2)
            .map(|pair| pair[1] - pair[0])
            .min()
            .map(Length::from_nm);
        if let Some(closest) = closest
            && closest < slot
        {
            return wrong(
                says![
                    format!(
                        "{} {name} biscuits do not fit side by side in the ",
                        set.count
                    ),
                    faces.length(),
                    " of the joint: their slots run into each other."
                ],
                COUNT,
            );
        }
        let mut findings = Vec::new();
        if thick < inches_64(FOR_WOOD[0]) {
            findings.push(Finding {
                level: Level::Warning,
                says: says![
                    "The joint is ",
                    thick,
                    " thick, thinner than the smallest biscuit, #0, is sold for: 5/16\" to \
                     15/32\" (8 mm to 12 mm)."
                ],
                about: SIZE,
            });
        }
        if faces.beyond < set.kind.surface && !site.parts[1].face.is_end() {
            findings.push(Finding {
                level: Level::Warning,
                says: says![
                    other,
                    " is ",
                    faces.beyond,
                    format!(
                        " thick where the slots are cut in its face, less than the {} mm Lamello \
                         gives as the least for a {name} slot in a face.",
                        set.kind.surface.nm() / Length::NM_PER_MM
                    )
                ],
                about: SIZE,
            });
        }
        if let Some(closest) = closest
            && closest > TEN_INCHES
        {
            findings.push(Finding {
                level: Level::Warning,
                says: says![
                    "The biscuits are ",
                    closest,
                    " apart, more than the 10\" DeWalt's manual gives as the widest spacing: \
                     add more."
                ],
                about: COUNT,
            });
        }
        findings.extend(fastened::across_grain(site, &faces));
        if thick > ONE_INCH {
            findings.push(Finding {
                level: Level::Note,
                says: says![
                    "The joint is ",
                    thick,
                    " thick. DeWalt's manual advises one biscuit in the middle of material up \
                     to 1\" thick, and says thicker stock may take 2 biscuits across the \
                     thickness for greater strength. Kerf draws one row."
                ],
                about: SIZE,
            });
        }
        findings
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let faces = faces(site, WORD, false)?;
        let fault = || says!["Kerf could not build the biscuit joint. Please report it."];
        let set = Set::of(values, &faces).ok_or_else(fault)?;
        let centres = row(faces.along, set.count, set.margin, set.low).ok_or_else(fault)?;
        let kind = set.kind;
        let middle = faces.across[0].nm() + set.set_in.nm();
        let half = THICK.nm() / 2;
        let axis = faces.u;
        let n_index = usize::from(axis.next() != faces.n.axis);
        let (from, to) = (
            Length::from_nm(middle - half),
            Length::from_nm(middle + half),
        );
        let line = BLADE.nm() - kind.depth.nm();
        let (b_radius, b_half) = (biscuit_radius(kind), Length::from_nm(kind.width.nm() / 2));
        let carry = |solid: kerf_geom::Solid| site.stance(0).solid(&solid);
        let (own, theirs) = (site.own_box(0), site.own_box(1));
        let boxed_in = |extent: kerf_geom::Extent| crate::boxes::solid(extent);
        let mut result = JointResult {
            cuts: [PartCut::default(), PartCut::default()],
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: faces.n.reversed(),
                travel: kind.width,
            }],
        };
        let build = |result: &mut JointResult| -> Result<(), kerf_geom::SolidError> {
            let (own_box, their_box) = (boxed_in(own)?, boxed_in(theirs)?);
            for along in &centres {
                // A slot in the first part: the blade's centre `line` past
                // the plane into the other part, keeping the round back
                // towards the first, its cut side `REACH` past the plane.
                let slot = |by: i64, towards_first: bool| {
                    let positive = faces.n.positive != towards_first;
                    kerf_geom::round_slice(
                        axis,
                        Faces::outline(axis, faces.point(by, *along, 0)),
                        BLADE,
                        Slice {
                            across: n_index,
                            positive,
                            beyond: Length::from_nm(line - crate::REACH.nm()),
                        },
                        from,
                        to,
                    )
                };
                let own_slot = slot(line, true)?;
                let their_slot = carry(slot(-line, false)?)?;
                let biscuit = kerf_geom::lens(
                    axis,
                    Faces::outline(axis, faces.point(0, *along, 0)),
                    b_radius,
                    n_index,
                    b_half,
                    from,
                    to,
                )?;
                result.cuts[0].removes.push(Piece {
                    label: "biscuit slot",
                    solid: own_slot.clone(),
                });
                result.cuts[1].removes.push(Piece {
                    label: "biscuit slot",
                    solid: their_slot.clone(),
                });
                result.voids.push(Void {
                    within: 0,
                    solid: kerf_geom::Solid::Difference(
                        Box::new(kerf_geom::Solid::Intersection(vec![
                            own_slot,
                            own_box.clone(),
                        ])),
                        vec![biscuit.clone()],
                    ),
                });
                result.voids.push(Void {
                    within: 1,
                    solid: kerf_geom::Solid::Difference(
                        Box::new(kerf_geom::Solid::Intersection(vec![
                            their_slot,
                            their_box.clone(),
                        ])),
                        vec![carry(biscuit.clone())?],
                    ),
                });
                result.accessories.push(Accessory {
                    label: "biscuit",
                    source: Source::Bought,
                    size: Size::Named(kind.name),
                    trimmed: false,
                    within: 0,
                    solid: Some(biscuit),
                    out: faces.n,
                    travel: b_half,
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

/// The made-up joints of this kind.
fn cases(kind: &Biscuit) -> Vec<Case> {
    let board = stock("board", inches_64(256), inches_64(48));
    let shelf = stock("shelf", inches_64(448), inches_64(48));
    let side = stock("side", inches_64(704), inches_64(48));
    let half = stock("half-board", inches_64(256), inches_64(32));
    let thin = stock("thin", inches_64(192), inches_64(24));
    let heavy = stock("heavy", inches_64(352), inches_64(96));
    let post = stock("post", inches_64(224), inches_64(224));
    let odd = stock("odd", inches_64(255), inches_64(47));
    let frame = stock("frame", inches_64(160), inches_64(48));
    let divider = stock("divider", inches_64(448), inches_64(40));
    let wide = stock("wide", inches_64(640), inches_64(48));
    let set = |key: &str, value: Value| vec![Setting::new(key, value)];
    vec![
        // First, so that it is the chooser's picture: turned so that the
        // camera sees the bare slots of one board and the biscuits
        // standing out of the other.
        case(
            "two boards edge to edge, turned to the view",
            scenes::edge_to_edge_turned(kind, &board, 832, Vec::new()),
        ),
        case(
            "two boards edge to edge, defaults",
            scenes::edge_to_edge(kind, &board, 832, Vec::new()),
        ),
        case(
            "a divider on edge on a bottom",
            scenes::edge_on_face(kind, [&shelf, &side], 768, Vec::new()),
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
            "odd boards edge to edge",
            scenes::edge_to_edge(kind, &odd, 959, Vec::new()),
        ),
        case(
            "odd boards edge to edge, spread from the other end",
            scenes::edge_to_edge(kind, &odd, 959, set(TIE, Value::Toggle(true))),
        ),
        case(
            "a frame rail into a stile, one biscuit",
            scenes::rail_into_post(kind, [&frame, &board], [640, 1280], 1024, false, Vec::new()),
        ),
        case(
            "the slots near one face",
            scenes::edge_to_edge(kind, &board, 832, set(SET_IN, Value::Length(inches_64(8)))),
        ),
        case(
            "#0 biscuits in thick boards",
            scenes::edge_to_edge(kind, &board, 832, set(SIZE, Value::Choice("0".to_owned()))),
        ),
        case(
            "#10 biscuits into the face of 1/2 in stock",
            scenes::edge_on_face(kind, [&divider, &half], 768, Vec::new()),
        ),
        case(
            "#20 biscuits into the face of 1/2 in stock",
            scenes::edge_on_face(
                kind,
                [&shelf, &half],
                768,
                set(SIZE, Value::Choice("20".to_owned())),
            ),
        ),
        case(
            "a batten across a top",
            scenes::batten_across(kind, [&frame, &wide], 1536, Vec::new()),
        ),
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &Biscuit) -> Vec<Refusal> {
    let board = stock("board", inches_64(256), inches_64(48));
    let narrow = stock("narrow", inches_64(96), inches_64(48));
    let short = stock("short", inches_64(128), inches_64(32));
    let post = stock("post", inches_64(224), inches_64(224));
    let set = |key: &str, value: Value| vec![Setting::new(key, value)];
    vec![
        refusal(
            "a rail too short for a #0",
            scenes::rail_into_post(kind, [&short, &post], [640, 1280], 1024, false, Vec::new()),
            // The #0 slot, 54.258638 mm, is 2.13617 in: 136.7 sixty-fourths,
            // to the nearest 2 9/64 in.
            "The joint is 2\" long, shorter than the ~2 9/64\" slot of the smallest biscuit, \
             #0: join it with dowels or a pocket screw.",
        ),
        refusal(
            "two rails end to end",
            scenes::end_to_end(kind, &board),
            "Left rail and Right rail meet end to end. A biscuit joint joins an end or an \
             edge of one part to a face of another, or two edges side by side.",
        ),
        refusal(
            "a #20 in a rail 1 1/2 in wide",
            scenes::rail_into_post(
                kind,
                [&narrow, &post],
                [640, 1280],
                1024,
                false,
                set(SIZE, Value::Choice("20".to_owned())),
            ),
            // 65.68744 mm is 2.58612 in: 165.5 sixty-fourths, to the
            // nearest 2 19/32 in.
            "The slot for a #20 biscuit is ~2 19/32\" long, longer than the 1 1/2\" of the \
             joint: choose a smaller biscuit.",
        ),
        refusal(
            "a slot past the face",
            scenes::edge_to_edge(kind, &board, 832, set(SET_IN, Value::Length(inches_64(2)))),
            "A slot 4 mm thick centred 1/32\" from one face does not fit in the 3/4\" \
             thickness of the joint.",
        ),
        refusal(
            "no biscuits",
            scenes::edge_to_edge(kind, &board, 832, set(COUNT, Value::Count(0))),
            "A biscuit joint needs at least one biscuit.",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The slots' lengths on the face, by hand, from Lamello's depths and
    /// the 50 mm round: the blade's centre stands 50 - depth past the
    /// face, and the slot is the chord 2 x sqrt(50^2 - (50 - depth)^2).
    ///
    /// - #20, 12.3 mm deep: 2 x sqrt(2,500 - 37.7^2) = 2 x sqrt(1,078.71)
    ///   = 2 x 32.8437209 mm; to the nanometre below, isqrt(1,078,710 x
    ///   10^12) = 32,843,720 (32,843,720.86 by hand), so 65,687,440 nm.
    /// - #10, 10 mm deep: 2 x sqrt(2,500 - 40^2) = 2 x 30 = 60 mm exactly.
    /// - #0, 8 mm deep: 2 x sqrt(2,500 - 42^2) = 2 x sqrt(736) = 2 x
    ///   27.1293199 mm; isqrt(736 x 10^12) = 27,129,319, so 54,258,638 nm.
    #[test]
    fn the_slots_are_as_long_as_lamellos_depths_make_them() {
        assert_eq!(slot_length(&SIZES[2]).nm(), 65_687_440);
        assert_eq!(slot_length(&SIZES[1]).nm(), 60_000_000);
        assert_eq!(slot_length(&SIZES[0]).nm(), 54_258_638);
    }
}
