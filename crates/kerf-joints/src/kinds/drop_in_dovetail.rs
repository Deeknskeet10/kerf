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
//! The beam's whole end is housed as well, a short way into the girder,
//! with the tail beyond: Kumiki's `receiving_timber_shoulder_inset`
//! (`kumiki/joints/workshop/butt/dropin_dovetail_butt_joint.py`, MPL-2.0, at
//! commit `48d8048`), 1/2 in in its example. JAANUS describes the same
//! pocket: "In front of the dovetail mortise a shallow rectangular pocket
//! is made the height of the beam" ("ariotoshi", Japanese Architecture and
//! Art Net Users System, read on 29 December 2026 at
//! <https://aisf.or.jp/~jaanus/deta/a/ariotoshi.htm>). It is the housed
//! joint's cut (`super::housed`) with the tail on from its floor. Where
//! the beam is shallower than the girder, the pocket's wall on the far
//! side from the face the tail drops from is the beam's seat: the beam
//! bears there with its whole section, not on the tail alone. Housed, the
//! beam lifts out until the housed end has left the housing, as far as
//! the beam meets the girder.
//!
//! The beam must lie wholly on the girder along the girder's length, and
//! the two must be level on the face the tail drops from; where they are
//! level on both, "Dovetail from the other face" turns it over. A part
//! that is turned over by a mirror keeps its own section, so the setting
//! carries over as it is (`docs/adr/0017-a-mirrored-copy.md`).
//!
//! The tail may be the beam's whole depth, as in furniture: a rail lying
//! flat, dovetailed its whole thickness into the top edge of an apron or a
//! side. Where the beam is also as deep as the girder, the socket opens
//! through both of the girder's faces; the beam lifts out the way it went
//! in, and nothing stops it dropping on through the other way, which the
//! frame must. A rail dovetailed into the top of a leg drops along the
//! leg's grain, into its end, and is not this kind's layout (below).
//!
//! # Its sizes
//!
//! - The slope, by the dovetail's own rule (`super::dovetail`, which has
//!   the sources): 1 in 8 where the beam is a hardwood, 1 in 6 where it is
//!   a softwood or a panel, chosen by the species (`crate::Seen::wood`); a
//!   note outside 1 in 4 to 1 in 8, and as steep as one in one or steeper
//!   refused. Those are the furniture dovetail's figures; using them for
//!   timber is Kerf's own. Kumiki's example flares 3/16 in to the inch
//!   (its `dovetail_angle` of `atan(3/16)`). It is a ratio, never an
//!   angle: Kumiki's `large = small + 2*length*tan(angle)` is worked as the
//!   flare on each side, the tail's length times the rise over the run, to
//!   the nearest nanometre, a half going up, so the tail's sides and the
//!   socket's run through the same points.
//! - The neck, the tail's width where it leaves the beam at the girder's
//!   face (or the housing's floor): half the beam's width across the tail,
//!   rounded up to a whole 1/16 in, so that it is never less than half.
//!   The wide end is the neck and the flare each side. The setting is the
//!   neck, Kumiki's `dovetail_small_width`, because that is what a maker
//!   marks out and what breaks: set the wide end instead, as Kerf first
//!   did, and a steeper slope or a longer tail narrows the neck behind the
//!   user's back (a 1 1/2 in softwood joist into a 6 in girder came out
//!   with a neck of 1/8 in). The key was `wide-end`; no project outside
//!   Kerf's tests had saved it, so it is renamed `neck`. Kumiki's example
//!   keeps a 1 1/2 in neck on a 4 in timber, which this rule would warn of.
//!   Half is Kerf's own: no source read gives a share.
//! - The length into the girder: the lesser of half the girder's thickness
//!   along the beam and the beam's width, rounded down to a whole 1/16 in.
//!   So at 1 in 8 the wide end is three quarters of the beam's width, as
//!   in Kumiki's example (3 in at the end of a 4 in timber), and at 1 in 6
//!   five sixths. Kerf's own; Kumiki takes the length as given, 4 in in
//!   its example on 4 by 5 in timbers
//!   (`patterns/butt/dropin_dovetail_butt_joint_patterns.py`).
//! - The depth, from the level face: half the beam's depth there, to the
//!   nearest 1/16 in, Kumiki's default ("If None, defaults to half the
//!   timber dimension"), where the girder reaches past the beam's other
//!   face, so that the housing seats it. Where it does not (the beam level
//!   with the girder on both faces, or past it) there is no seat, the beam
//!   bears on the tail alone, and its end below the tail is a notch: the
//!   depth is then three quarters of the beam's depth, rounded up to a
//!   whole 1/16 in and no more than the depth the two meet over, so that
//!   the notch is no more than the quarter of a joist's depth the code
//!   allows at its end (below). Vermont Timber Works ("What are dovetail
//!   joint sizes in design standards?", read on 29 December 2026 at
//!   <https://www.vermonttimberworks.com/ask-the-timber-framing-experts/what-are-dovetail-joint-sizes-in-design-standards/>)
//!   writes "Typically we use 1 ½” – 2” deep dovetails that are about 2”
//!   less deep than the joist"; the page does not say what either "deep"
//!   measures, and the two cannot both be the height, so no figure is
//!   taken from it.
//! - The housing: 1/2 in, Kumiki's, no more than a quarter of the girder's
//!   thickness along the beam, rounded down to a whole 1/16 in (the cap is
//!   Kerf's own, as the housed joint's is). Nothing where the tail is the
//!   beam's whole depth: there is nothing below the tail to seat, and the
//!   beam's end is all tail.
//!
//! # What it warns of
//!
//! - A neck less than half the beam's width (Kerf's own figure).
//! - A beam with no seat, notched at its bearing by more than a quarter
//!   of its depth: "Notches at the ends of the member shall not exceed
//!   one-fourth the depth of the member" (International Residential Code,
//!   2021, R502.8.1, sawn lumber, as quoted in the ICC's "CodeNotes:
//!   Cutting, drilling and notching", read on 29 December 2026 at
//!   <https://www.iccsafe.org/building-safety-journal/bsj-technical/codenotes-cutting-drilling-and-notching/>).
//!   The warning claims that for a sawn joist and no more.
//! - A socket near the girder's end: less wood between its wide end and
//!   the girder's end, along the girder's grain, than the tail is long.
//!   That short grain can shear out under the tail's pull; the figure is
//!   Kerf's own.
//!
//! # Shrinkage
//!
//! The tail's width runs across the beam's grain and shrinks as it dries;
//! the socket's width runs along the girder's grain and does not, so the
//! joint works loose. Thomas Tredgold: "On account of the shrinkage of
//! timber, dovetail joints should seldom be used in carpentry"
//! (*Elementary Principles of Carpentry*, section XI, paragraph 395, read
//! on 29 December 2026 at
//! <https://chestofbooks.com/home-improvement/woodworking/Carpentry-Principles/Section-XI-Joints-Straps-And-Other-Fastenings.html>).
//! That is true of every joint of the kind, so it is said in the kind's
//! `about`, not in a note on each joint. No source read prescribes a
//! wedge or a peg against it, so Kerf prescribes none.
//!
//! What is not modelled: a tail set off the beam's centre (Kumiki's
//! lateral offset), the pegs or wedges sometimes driven beside it, and a
//! dovetail that drops along the girder's grain, into its end, as a rail
//! into the top of a leg, which Kumiki refuses too: choosing between that
//! and a drop from a level side would need a setting of its own. The
//! socket is drawn with square corners, as a chisel leaves them.

use kerf_core::{Axis, Direction, Face, Joint, Length, Meeting, Point3, Value};
use kerf_geom::{Extent, Prism, Solid};

use crate::boxes::{beyond, face, reach_out, size, solid, step, with_face};
use crate::made_up::{self, inches_64, lying, part_at, plus, stock};
use crate::{
    Case, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind, PartCut, Piece,
    Refusal, Resolved, Says, Site, Step, Values, says,
};

use super::dovetail::default_slope;
use super::{
    SIXTEENTH, case, down_to_sixteenth, down_to_sixty_fourth, nearest_sixteenth, refusal,
    set_length, set_toggle, up_to_sixteenth, up_to_sixty_fourth,
};

/// The drop-in dovetail.
#[derive(Debug, Clone, Copy, Default)]
pub struct DropInDovetail;

/// The keys of the parameters. They never change once a released Kerf has
/// written them.
const DEPTH: &str = "depth";
const LENGTH: &str = "length";
const NECK: &str = "neck";
const SLOPE: &str = "slope";
const HOUSING: &str = "housing";
const FLIP: &str = "other-face";

const PARAMS: &[Param] = &[
    Param {
        key: DEPTH,
        label: "Depth",
        help: "How far down from the face it drops in from the dovetail is cut. Half the beam's \
               depth by default where the other timber reaches past the beam's other face to \
               seat it; three quarters where it does not, so that the beam's end is cut away by \
               no more than a quarter. The beam below it butts the other timber. It may be the \
               beam's whole depth, as for a rail lying flat.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: LENGTH,
        label: "Length",
        help: "How far the dovetail reaches into the timber it drops into, from that timber's \
               face, or from the floor of the housing where the end is housed. By default the \
               lesser of half that timber's thickness and the beam's width.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: NECK,
        label: "Width at the neck",
        help: "How wide the dovetail is at its neck, where it leaves the beam at the face of the \
               other timber: half the beam's width by default. It widens by the slope on each \
               side to its end.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: SLOPE,
        label: "Slope",
        help: "How steeply the dovetail's sides flare: across for so far along. Kerf takes the \
               furniture dovetail's 1 in 6 in softwood and 1 in 8 in hardwood for timber as \
               well; Kumiki's example flares 3/16 in to the inch.",
        group: "",
        kind: ParamKind::Slope,
        only_where_it_applies: false,
    },
    Param {
        key: HOUSING,
        label: "Housing depth",
        help: "How far the beam's whole end is let into the other timber as well, with the \
               dovetail beyond: a seat for the beam below the dovetail, which also hides the \
               joint. 1/2 in by default, never more than a quarter of the other timber's \
               thickness; nothing where the dovetail is the beam's whole depth, which leaves \
               nothing below it to seat.",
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
    /// Whether the other timber reaches past the beam's face opposite the
    /// one the dovetail drops from, so that a housing has a wall there to
    /// seat the beam.
    seats: bool,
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
                 side of the other: move them apart so that they touch, or for two timbers that \
                 cross, choose the half lap's Cross-lap housing."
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
    let below = k.reversed();
    Ok(Layout {
        one,
        other,
        mouth: site.shared(0),
        n,
        k,
        w,
        turns: level(up) && level(down),
        seats: beyond(face(other, below), face(one, below), below).is_positive(),
    })
}

/// How far each side of the tail flares over `length`, to the nearest
/// nanometre, a half going up; nothing for a run or a length of nothing.
/// `None` past the reach of a length.
fn flare(length: Length, (rise, run): (u32, u32)) -> Option<i64> {
    if run == 0 || length.nm() <= 0 {
        return Some(0);
    }
    super::along_slope(length, (rise, run), super::Rounding::Nearest).map(Length::nm)
}

/// The joint's sizes, read back.
#[derive(Debug, Clone, Copy)]
struct Sizes {
    depth: Length,
    length: Length,
    neck: Length,
    slope: (u32, u32),
    housing: Length,
}

impl Sizes {
    /// The tail's width at its end: the neck and the flare each side, if a
    /// length can say it.
    fn wide(self) -> Option<Length> {
        let flares = flare(self.length, self.slope)?.checked_mul(2)?;
        self.neck.nm().checked_add(flares).map(Length::from_nm)
    }
}

fn sizes(values: &Values) -> Sizes {
    Sizes {
        depth: values.length(DEPTH).unwrap_or_default(),
        length: values.length(LENGTH).unwrap_or_default(),
        neck: values.length(NECK).unwrap_or_default(),
        slope: values.slope(SLOPE).unwrap_or((1, 8)),
        housing: values.length(HOUSING).unwrap_or_default(),
    }
}

/// 1/2 in, the housing worked out: Kumiki's example's
/// `receiving_timber_shoulder_inset`.
const HOUSED: Length = Length::from_nm(8 * SIXTEENTH.nm());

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
         socket in the side of a girder, a sill or a plate, the two level on top, with the \
         joist's whole end housed a little way to seat it. The flare holds it against pulling \
         out; it lifts out the way it went in. It drops in from a face, where a sliding \
         dovetail slides along a groove. In furniture it joins a rail lying flat, dovetailed \
         its whole thickness into the top edge of an apron or a side; dropped into the top of \
         a leg, along the leg's grain, it is not drawn yet. The tail shrinks across its width \
         and its socket does not, so it works loose as the wood dries: \"On account of the \
         shrinkage of timber, dovetail joints should seldom be used in carpentry\" (Tredgold). \
         The socket is drawn square; pegs and wedges are not drawn. In Japanese work, ari \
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
        // The module's notes give these rules and their sources.
        let depth_default = if layout.seats {
            nearest_sixteenth(Length::from_nm(beam_deep.nm() / 2)).max(SIXTEENTH)
        } else {
            let three_quarters = Length::from_nm((beam_deep.nm() * 3 + 3).div_euclid(4));
            up_to_sixteenth(three_quarters).min(deep).max(SIXTEENTH)
        };
        let length_default =
            down_to_sixteenth(Length::from_nm(into.nm() / 2).min(across)).max(SIXTEENTH);
        let neck_default =
            up_to_sixteenth(Length::from_nm((across.nm() + 1).div_euclid(2))).max(SIXTEENTH);
        let depth = set_length(joint, DEPTH).unwrap_or(depth_default);
        let housing_default = if depth >= beam_deep {
            Length::ZERO
        } else {
            HOUSED.min(down_to_sixteenth(Length::from_nm(into.nm() / 4)))
        };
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
            length(
                DEPTH,
                depth_default,
                Limits::Length {
                    least: mark,
                    most: deep.max(mark),
                },
            ),
            length(LENGTH, length_default, up_to(into)),
            length(NECK, neck_default, up_to(across)),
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
                housing_default,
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
        if sizes.depth > deep {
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
                    ": make it no deeper than that."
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
                    " thick there: make it shorter."
                ],
            );
        }
        if !sizes.neck.is_positive() {
            return wrong(
                NECK,
                says!["The dovetail's neck must be more than nothing wide."],
            );
        }
        let across = size(layout.one, layout.w);
        // Not `None`: a slope gentler than one in one, as checked above,
        // flares a tail no longer than a length by less than its length.
        // Refused in the slope's words if it were.
        let Some(wide) = sizes.wide() else {
            return wrong(
                SLOPE,
                says![format!(
                    "A slope of {rise} in {run} is as steep as one in one or steeper: the \
                     dovetail would be all flare."
                )],
            );
        };
        if wide >= across {
            return wrong(
                NECK,
                says![
                    "The dovetail is ",
                    up_to_sixty_fourth(wide),
                    " wide at its end, its neck and the slope's flare each side, and ",
                    one,
                    " is only ",
                    across,
                    " wide: make the neck narrower, the dovetail shorter or its slope gentler, \
                     to leave a shoulder each side."
                ],
            );
        }
        let mut found = Vec::new();
        let warning = |about, says| Finding {
            level: Level::Warning,
            says,
            about,
        };
        // The module's notes give the three warnings' figures and sources.
        if 2 * sizes.neck.nm() < across.nm() {
            found.push(warning(
                NECK,
                says![
                    "The dovetail's neck is ",
                    down_to_sixty_fourth(sizes.neck),
                    ", less than half the width of ",
                    one,
                    ", ",
                    up_to_sixty_fourth(Length::from_nm((across.nm() + 1).div_euclid(2))),
                    ": it can break off there. Make the neck wider, and if that leaves no \
                     shoulder at the dovetail's end, the dovetail shorter or its slope gentler."
                ],
            ));
        }
        let beam_deep = size(layout.one, layout.k.axis);
        let notch = Length::from_nm(beam_deep.nm() - sizes.depth.nm());
        let seated = layout.seats && sizes.housing.is_positive();
        if !seated && notch.nm() * 4 > beam_deep.nm() {
            let (why, fix) = if sizes.housing.is_positive() {
                (
                    says![
                        "The housing gives ",
                        one,
                        " no seat, as ",
                        one,
                        " reaches the other face of ",
                        other,
                        ", so it hangs"
                    ],
                    says![" Cut the dovetail deeper."],
                )
            } else {
                (
                    says!["With no housing, ", one, " hangs"],
                    says![
                        " House its end in ",
                        other,
                        " to give it a seat, or cut the dovetail deeper."
                    ],
                )
            };
            found.push(warning(
                HOUSING,
                Says::of(
                    [
                        why.bits(),
                        says![
                            " on its dovetail alone: its end is cut away for ",
                            down_to_sixty_fourth(notch),
                            " of its ",
                            down_to_sixty_fourth(beam_deep),
                            " depth where it bears, more than the quarter of its depth that \
                             the residential code (IRC R502.8.1) allows in a notch at the end \
                             of a sawn joist."
                        ]
                        .bits(),
                        fix.bits(),
                    ]
                    .concat(),
                ),
            ));
        }
        // Along the other timber's grain, from the socket's wide end to
        // that timber's end, on the nearer side.
        let (lo, hi) = (
            layout.one.min.along(layout.w).nm(),
            layout.one.max.along(layout.w).nm(),
        );
        let a = lo + (hi - lo - wide.nm()).div_euclid(2);
        let b = a + wide.nm();
        let left = (a - layout.other.min.along(layout.w).nm())
            .min(layout.other.max.along(layout.w).nm() - b);
        if left < sizes.length.nm() {
            found.push(warning(
                LENGTH,
                says![
                    "The socket's wide end is only ",
                    down_to_sixty_fourth(Length::from_nm(left)),
                    " from the end of ",
                    other,
                    ", less than the dovetail's ",
                    down_to_sixty_fourth(sizes.length),
                    " length: the short grain there can split out. Move ",
                    one,
                    " further from the end of ",
                    other,
                    ", or make the dovetail shorter or narrower."
                ],
            ));
        }
        if u64::from(rise) * 4 > u64::from(run) || u64::from(rise) * 8 < u64::from(run) {
            found.push(Finding {
                level: Level::Note,
                says: says![format!(
                    "A slope of {rise} in {run} is unusual: dovetails are cut from 1 in 4 to 1 \
                     in 8."
                )],
                about: SLOPE,
            });
        }
        found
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
        let flare = flare(sizes.length, sizes.slope).ok_or_else(fault)?;
        let wide = sizes.wide().ok_or_else(fault)?.nm();
        // Centred across the beam, in its own frame.
        let (lo, hi) = (one.min.along(w).nm(), one.max.along(w).nm());
        let a = lo + (hi - lo - wide).div_euclid(2);
        let b = a + wide;
        let top = face(one, k);
        let bottom = step(top, sizes.depth, k.reversed());
        let (c0, c1) = (top.min(bottom), top.max(bottom));
        // The wedges run past both faces of the socket's depth, twice as far
        // as its bounds reach past a face of the girder it opens through
        // (one face, or both where the dovetail is the girder's whole
        // depth): the bounds set where it stops, and no face of a wedge lies
        // on a face of the bounds or of the girder.
        let (w0, w1) = (
            Length::from_nm(c0.nm() - 2 * crate::boxes::REACH.nm()),
            Length::from_nm(c1.nm() + 2 * crate::boxes::REACH.nm()),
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
        let wide_span = wide + 4 * flare + 4 * l;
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
    let across = (inches_64(lengths[1]).nm() - stocks[0].thickness.starting().nm()) / 2;
    joist_at(
        kind,
        stocks,
        lengths,
        [Length::from_nm(across), inches_64(top)],
        true,
        settings,
    )
}

/// The parts of [`joist_on_girder`], the joist's low side at `at[0]` along
/// the world's Y and its top at `at[1]`; on edge, or lying flat with its
/// thickness up.
fn joist_at(
    kind: &DropInDovetail,
    stocks: [&kerf_core::Stock; 2],
    lengths: [i64; 2],
    at: [Length; 2],
    on_edge: bool,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    let [joist, girder] = stocks;
    let (up, deep) = if on_edge {
        (plus(Axis::Z), joist.width.starting())
    } else {
        (plus(Axis::Y), joist.thickness.starting())
    };
    let along_x = lying(up, plus(Axis::X)).ok_or("no facing")?;
    let along_y = lying(plus(Axis::Z), plus(Axis::Y)).ok_or("no facing")?;
    let parts = vec![
        part_at(
            1,
            "Joist",
            joist,
            inches_64(lengths[0]),
            along_x,
            Point3::new(
                girder.thickness.starting(),
                at[0],
                Length::from_nm(at[1].nm() - deep.nm()),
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

/// The picture: [`joist_on_girder`]'s 2 by 5 in joist 12 in long into a 4
/// by 6 in girder 12 in long, level on the face it drops in from, the
/// whole turned so that that face looks along the world's +Y, towards the
/// library's camera: the girder stands with its grain up Z from the
/// world's origin, 4 in thick along X and 6 in deep along Y; the joist runs
/// along -X from the girder's left face, x = 0, its width along +Y from y =
/// 1 in, level with the girder at y = 6 in, its 2 in thickness centred up
/// the girder from z = 5 in. The joist comes away along +Y, and the camera
/// sees the tail's flare and the socket face on.
fn picture(
    kind: &DropInDovetail,
    stocks: [&kerf_core::Stock; 2],
) -> Result<kerf_core::Document, String> {
    let [joist, girder] = stocks;
    let along_minus_x = lying(plus(Axis::Y), made_up::minus(Axis::X)).ok_or("no facing")?;
    let parts = vec![
        part_at(
            1,
            "Joist",
            joist,
            inches_64(768),
            along_minus_x,
            Point3::new(inches_64(-768), inches_64(64), inches_64(320)),
        ),
        part_at(
            2,
            "Girder",
            girder,
            inches_64(768),
            lying(plus(Axis::Y), plus(Axis::Z)).ok_or("no facing")?,
            Point3::default(),
        ),
    ];
    made_up::joined(kind, vec![joist.clone(), girder.clone()], parts, Vec::new())
}

/// The made-up joints of this kind. The first is its picture
/// ([`picture`]).
fn cases(kind: &DropInDovetail) -> Vec<Case> {
    let joist = stock("joist", inches_64(320), inches_64(128));
    let girder = stock("girder", inches_64(384), inches_64(256));
    let deep_joist = stock("deep-joist", inches_64(384), inches_64(128));
    let odd_joist = stock("odd-joist", inches_64(319), inches_64(127));
    let odd_girder = stock("odd-girder", inches_64(383), inches_64(255));
    let heavy = stock("heavy-beam", inches_64(640), inches_64(384));
    let heavy_girder = stock("heavy-girder", inches_64(768), inches_64(512));
    let rail = stock("rail", inches_64(128), inches_64(48));
    let apron = stock("apron", inches_64(256), inches_64(64));
    let set = |key: &str, value: Value| kerf_core::Setting::new(key, value);
    let length = |sixty_fourths| Value::Length(inches_64(sixty_fourths));
    vec![
        case(
            "a 2x5 joist into a 4x6 girder, turned so that the face it drops from looks at the camera",
            picture(kind, [&joist, &girder]),
        ),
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
            "no housing: the joist hung on its dovetail",
            joist_on_girder(
                kind,
                [&joist, &girder],
                [768, 768],
                384,
                vec![set(HOUSING, Value::Length(Length::ZERO))],
            ),
        ),
        case(
            "odd sizes, off centre by half a nanometre",
            joist_on_girder(kind, [&odd_joist, &odd_girder], [767, 769], 383, Vec::new()),
        ),
        case(
            "heavy timbers, housed 3/4 in",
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
            "the longest dovetail, the joist's whole depth",
            joist_on_girder(
                kind,
                [&joist, &girder],
                [768, 768],
                384,
                vec![set(LENGTH, length(255)), set(DEPTH, length(320))],
            ),
        ),
        case(
            "a dovetail the joist's whole depth, through the girder",
            joist_on_girder(
                kind,
                [&deep_joist, &girder],
                [768, 768],
                384,
                vec![set(DEPTH, length(384))],
            ),
        ),
        case(
            "a rail lying flat, dovetailed its whole thickness into an apron",
            joist_at(
                kind,
                [&rail, &apron],
                [768, 1536],
                [inches_64(704), inches_64(256)],
                false,
                vec![set(DEPTH, length(48))],
            ),
        ),
        case(
            "a joist flush with the end of the girder",
            joist_at(
                kind,
                [&joist, &girder],
                [768, 768],
                [Length::ZERO, inches_64(384)],
                true,
                Vec::new(),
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
    // A joist on edge passing right through the girder, from 4 in before
    // its left face to 4 in past its right.
    let crossed = made_up::joined(
        kind,
        vec![joist.clone(), girder.clone()],
        vec![
            part_at(
                1,
                "Joist",
                &joist,
                inches_64(768),
                along_x,
                Point3::new(inches_64(-256), inches_64(320), inches_64(64)),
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
            "a dovetail deeper than the joint",
            at(pair, 384, vec![set(DEPTH, length(321))]),
            "The dovetail is 5 1/64\" deep, but Joist meets Girder over only 5\": make it no \
             deeper than that.",
        ),
        refusal(
            "a dovetail through the girder",
            at(
                pair,
                384,
                vec![set(LENGTH, length(224)), set(HOUSING, length(32))],
            ),
            "The dovetail reaches 4\" into Girder, which is only 4\" thick there: make it shorter.",
        ),
        refusal(
            "a dovetail as wide at its end as the joist",
            at(pair, 384, vec![set(NECK, length(96))]),
            "The dovetail is 2\" wide at its end, its neck and the slope's flare each side, and \
             Joist is only 2\" wide: make the neck narrower, the dovetail shorter or its slope \
             gentler, to leave a shoulder each side.",
        ),
        refusal(
            "a neck of nothing",
            at(pair, 384, vec![set(NECK, Value::Length(Length::ZERO))]),
            "The dovetail's neck must be more than nothing wide.",
        ),
        refusal(
            "two timbers crossing",
            crossed,
            "Joist and Girder pass through each other. A drop-in dovetail needs the end of one \
             against the side of the other: move them apart so that they touch, or for two \
             timbers that cross, choose the half lap's Cross-lap housing.",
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
