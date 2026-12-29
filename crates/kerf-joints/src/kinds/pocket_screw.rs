// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The pocket screw: pockets drilled on a slant into one face of the part
//! that meets, and a bought screw driven through each into the other part.
//!
//! The parts meet face to face as `super::fastened` lays them out: an end
//! or an edge of the first against a face of the other, or two edges side
//! by side. The pockets stand in a row along the joint, all in one of the
//! two broad faces of the first part (a setting). The layout is for a
//! Kreg-style jig, which drills every pocket at the same slant and depth;
//! a pocket drilled by hand or with another jig is not what Kerf draws.
//!
//! # What is modelled, and what is not
//!
//! Kerf draws where each pocket goes and how far in it reaches, and counts
//! the screws by their length and thread. It does not model the bit's
//! round or the screw's thread (`docs/adr/0022-round-and-slanted-cuts.md`):
//! the pocket is a band, a slot with flat sides along the plane it slants
//! in (`kerf_geom::band`), as wide as the bit and as wide again along the
//! joint; the way through for the screw is a narrower band from the
//! pocket's bottom out through the face that meets. Both are voids: nothing
//! fills them. The screw has no solid (ADR 0020). It locks the joint, so it
//! is drawn out first, and then the first part comes away at once.
//!
//! - **The slant.** "As you drill, the stepped drill bit enters the wood at
//!   a 15° angle." (Kreg, "How Pocket Holes Work – A Visual Guide",
//!   published 14 July 2020, updated 29 June 2026, read on 28 December
//!   2026 at <https://learn.kregtool.com/learn/how-pocket-hole-joints-work/>.)
//!   The slope is written as a rise of 267,949 in a run of 1,000,000, 15
//!   degrees to within a millionth of a degree.
//! - **The bit.** "The Easy-Set Pocket-Hole Drill Bit is the same
//!   3⁄8"-diameter stepped bit that comes with Kreg® 300-Series
//!   Pocket-Hole Jigs." and "This bit works with materials from 1⁄2" to
//!   1 1⁄2" thick." (Kreg, "Kreg® Easy-Set Pocket-Hole Drill Bit", read on
//!   28 December 2026 at
//!   <https://www.kregtool.com/shop/pocket-hole-joinery/pocket-hole-jig-accessories/kreg-easy-set-pocket-hole-drill-bit/KPHA300.html>.)
//!   So a pocket is 3/8 in wide. A part thinner than 1/2 in or thicker
//!   than 1 1/2 in is refused in the page's words: the bit is not made for
//!   it. The page gives no size for the bit's smaller step, "the smaller
//!   tip drills a pilot hole for the screw" (the visual guide, as above),
//!   so the way through is drawn 1/8 in wide: that figure is Kerf's own,
//!   only so that it shows.
//! - **Where the screw goes.** "For a strong joint, the screw should exit
//!   close to the center of the workpiece." (Kreg Jig K5 owner's manual,
//!   NK8814 version 3, January 2018, printed page 5, read for Kerf on 28
//!   December 2026 at
//!   <https://www.manualslib.fr/manual/31283/Kreg-Jig-K5.html?page=6>; the
//!   copy at manualsdir.com this module first cited would not load that
//!   day.) So the screw's line comes out of the face that meets at the
//!   middle of the first part's thickness. "The pilot hole continues
//!   almost—but not quite all the way—to the end of the board." (the visual
//!   guide, as above), and Kreg gives no distance: half the screw is on
//!   each side of that point, and its head sits at the pocket's bottom,
//!   which is Kerf's own reading. The way through is drawn on out of that
//!   face, since the model has no tip to stop it at.
//! - **Wood past the point.** A screw whose point comes out of the part it
//!   is driven into is warned about, and so is one that leaves less than
//!   1/8 in of wood past its point, along the joint's normal or across it.
//!   The 1/8 in is Kerf's own reading; no source read gives a figure.
//!
//! # The screw
//!
//! The length is by the thickness of the part the pockets are in, from
//! Kreg's chart ("How To Use a Kreg Pocket Hole Jig – Official Guide",
//! published 16 October 2024, updated 29 June 2026, read on 28 December
//! 2026 at <https://learn.kregtool.com/learn/how-to-use-kreg-pocket-hole-jig/>):
//! "1/2″ and 5/8″ material: 1″ screw", "3/4″ material: 1 1/4″ screw",
//! "7/8″ and 1″ material: 1 1/2″ screw", "1 1/4″ and 1 3/8″ material: 2″
//! screw", "1-1/2″ material: 2-1/2″ screw". The guide has no line for
//! 1 1/8 in; the Kreg Jig K5 owner's manual's chart gives 1 1/2 in for it,
//! as this module first quoted it from the manualsdir.com copy ("1 1/8"
//! (29 mm) | 1 1/2" (38 mm)"; the copy read on 28 December 2026, printed
//! page 6 of the manual named above, runs "5/8" - 1 1/8"" and "1", 1 1/4",
//! 1 1/2"" together in its text), and Kerf follows it there. A thickness
//! between two lines takes the line below it, and one under 1/2 in the
//! first line: Kerf's own reading.
//!
//! In thin wood the guide's 1 in screw nearly comes through: in a box
//! corner of 1/2 in boards it ends 0.017 in short of the side's far face.
//! The K5 manual's chart (as above, printed page 6) gives a 3/4 in screw
//! for 1/2 in (13 mm) material, marked "**Use a panhead pocket screw.",
//! and Kreg's answers page (below) says of 1/2 in plywood "you need to use
//! shorter screws, ¾” or 1″, to avoid breaking through the surface." So
//! where the part met is met on its face and is thinner there than 5/8 in,
//! the screw is 3/4 in, or the guide's figure where that is shorter:
//! Kerf's own reading of the two.
//!
//! The thread is a setting. Its worked-out default is by the sort of wood
//! the screw is driven into, the part met: "Fine-thread screws are best for
//! hardwoods." and "Coarse-thread screws are ideal for softwoods and sheet
//! goods like plywood and MDF." (the guide, as above). Going by the part
//! met, where the thread holds, is Kerf's own reading. The K5 manual (as
//! above, printed page 5) names the woods, and the gauges: "Due to the
//! large diameter and thread pitch, our #8 coarse-thread screws offer a
//! strong hold in softwoods and composite materials. Use in woods such as:
//! • Pine • Cedar • Basswood • Poplar • Plywood • Melamine • Particle
//! Board", and "Because the smaller diameter and thread pitch of our #7
//! fine-thread screws reduce the chance of splitting the material, we
//! recommend them for hardwoods. Use in woods such as: • Ash • Oak • Maple
//! • Walnut • Hickory • Cherry • Mahogany • Birch". Basswood and poplar
//! are hardwoods by their trees, and a kind is told only the sort of wood,
//! not the species (ADR 0020): so where the part met is a hardwood and the
//! thread is fine, a note names the two and says to set the thread to
//! coarse for them.
//!
//! The head is as Kreg's chart of indoor screws names it ("Spec Chart Zinc
//! Pocket Hole Screws", read on 28 December 2026 at
//! <https://www.kregtool.com/spec-chart-screws-zinc.html>): "Zinc, Coarse
//! Thread, Maxi-Loc Head" in 1, 1 1/4, 1 1/2, 2 and 2 1/2 in; "Zinc, Fine
//! Thread, Maxi-Loc Head" in 1 1/4 and 1 1/2 in; "Zinc, Fine Thread,
//! Pan-Head" in 3/4, 1, 1 1/4 and 1 1/2 in; and "Zinc, Coarse Thread,
//! Pan-Head" in 1 in, which Kerf never counts, since the chart has the
//! coarse thread 1 in long with a Maxi-Loc head. The chart lists every one
//! of them for "Kreg® Pocket-Hole Jigs", the pan heads for the Micro jig
//! as well, and gives no gauge: the #7 and #8 of the Maxi-Loc screws are
//! the K5 manual's words for the fine and the coarse thread, and the pan
//! heads are named without one. A screw takes the Maxi-Loc head where the
//! chart has both. Where the chart has no screw of the length in the
//! thread set, Kerf counts the other thread if the chart has that length,
//! and says so in a note; if neither, the thread set, and a note says the
//! chart has no such screw.
//!
//! # How many, and where
//!
//! "– For boards up to 3″ wide, use one pocket hole.", "– For boards 3″ to
//! 5″ wide, use two pocket holes.", "For panels or boards up to 10 inches
//! wide, use 3 pocket holes – one 1 inch from each end and one in the
//! center." and "For larger panels, start with a pocket hole 1 inch from
//! each end, then space the remaining holes 6 to 8 inches apart." (Kreg,
//! "Answers To Common Pocket-Hole Questions", published 23 February 2022,
//! updated 6 October 2025, read on 28 December 2026 at
//! <https://learn.kregtool.com/learn/answers-to-pocket-hole-questions/>.)
//! So the count is by the joint's length: one up to 3 in, two up to 5 in,
//! and past that as many as keep them no more than 8 in apart, three at
//! least; the end ones 1 in from the ends. The jig guide (as above) says
//! instead "Keep holes at least 2″ from the edge of your workpiece to
//! prevent splitting."; the two pages disagree, Kerf follows the answers
//! page, which gives a layout, and does not warn under 2 in.
//!
//! # Which face, and a mirror
//!
//! The pockets are in one of the first part's broad faces, its own -Y
//! ("one face") or +Y ("the other face"; -X and +X for a square part met
//! on its side). Those are the part's own faces: the joint is not told
//! which side of the furniture shows, so the panel does not call them
//! front and back, and its help says to look at the view and switch if
//! the pockets come out on the side that shows. A mirrored copy's own X
//! and Y are the images of the original's
//! (`docs/adr/0017-a-mirrored-copy.md`), so the setting stays as it is and
//! the pockets are the image of the original's. Where nothing is set they
//! go in the face past which the other part runs on, the inside of a
//! corner, where they do not show; where it runs past neither or both, in
//! the first face.
//!
//! "Strength is really equal in both orientations", except in plywood:
//! "If you’re building with low-cost plywood, though, you’ll probably want
//! to have the pocket holes on the outside facing in. That’s because
//! low-cost plywood can have voids in the plies, or plies that are brittle
//! or soft. When you drive pocket-hole screws from the inside, the screw
//! tip may actually break away those soft plies and push them out the
//! edge of the plywood." (the answers page, as above, "Which way should
//! pocket holes face?"). Where the part met is a panel and the pockets are
//! on the inside of a corner, a note says so.
//!
//! # Clamps
//!
//! "Using clamps to hold your two boards in place while you drive in your
//! pocket-hole screws will prevent the joint from shifting in most cases."
//! and "once the screws are in place, the clamps can be removed right away
//! even if you're waiting for glue to dry." (the answers page, as above). The
//! kind's description says both.
//!
//! # Across the grain
//!
//! Of a solid board met on its face, the rule of `super::fastened`
//! ([`fastened::across_grain`]).

use kerf_core::{Axis, Document, Joint, Length, Setting, SpeciesKind, Value};

use crate::made_up::{inches_64, stock};
use crate::{
    Accessory, Case, Choice, Finding, JointKind, JointResult, Level, Limits, Param, ParamKind,
    PartCut, Piece, Refusal, Resolved, Says, Site, Size, Source, Step, Values, Void, says,
};

use super::case_corner::boxed;
use super::fastened::{self, Faces, TIE, TIE_PARAM, faces, row, scenes, tied};
use super::{case, refusal, set_length};

/// The pocket screw.
#[derive(Debug, Clone, Copy, Default)]
pub struct PocketScrew;

/// What the joint is called in its refusals.
const WORD: &str = "pocket-screw joint";

/// The keys of the parameters. They never change once a released Kerf
/// has written them.
const FACE: &str = "pocket-face";
const FRONT: &str = "front";
const BACK: &str = "back";
const LENGTH: &str = "screw-length";
const THREAD: &str = "thread";
const COARSE_KEY: &str = "coarse";
const FINE_KEY: &str = "fine";
const COUNT: &str = "count";
const MARGIN: &str = "margin";

const FACE_CHOICES: &[Choice] = &[
    Choice {
        key: BACK,
        label: "In one face of the part with the pockets",
    },
    Choice {
        key: FRONT,
        label: "In the other face of the part with the pockets",
    },
];

const THREAD_CHOICES: &[Choice] = &[
    Choice {
        key: COARSE_KEY,
        label: "Coarse thread",
    },
    Choice {
        key: FINE_KEY,
        label: "Fine thread",
    },
];

const PARAMS: &[Param] = &[
    Param {
        key: FACE,
        label: "Pockets",
        help: "Which broad face of the part that meets the pockets are drilled in. The two are \
               the part's own faces, not the furniture's front and back. Kerf puts them on the \
               inside of a corner, where they do not show; look at the view, and choose the \
               other face if the pockets come out on the side that shows.",
        group: "",
        kind: ParamKind::Choice(FACE_CHOICES),
        only_where_it_applies: false,
    },
    Param {
        key: THREAD,
        label: "Screw thread",
        help: "Kreg: fine thread for hardwoods, coarse for softwoods, plywood and MDF. Worked \
               out from the wood of the part the screws go into. Kreg's manual puts basswood \
               and poplar with the coarse thread: set it to coarse for them.",
        group: "",
        kind: ParamKind::Choice(THREAD_CHOICES),
        only_where_it_applies: false,
    },
    Param {
        key: LENGTH,
        label: "Screw length",
        help: "How long the screws are, from under the head to the tip. Kreg's chart gives the \
               length for the thickness of the part with the pockets.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: COUNT,
        label: "How many",
        help: "How many pockets and screws in the row, spread evenly from the first to the \
               last. Kreg's rule: one for a joint up to 3\" long, two up to 5\", and more no \
               more than 8\" apart past that.",
        group: "",
        kind: ParamKind::Count,
        only_where_it_applies: false,
    },
    Param {
        key: MARGIN,
        label: "In from the ends",
        help: "How far the first and the last pocket stand in from the ends of the joint. \
               Kreg's figure is 1\".",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: true,
    },
    TIE_PARAM,
];

/// The slant, a run and a rise: 15 degrees to within a millionth of one.
const RUN: i64 = 1_000_000;
const RISE: i64 = 267_949;

/// The bit, 3/8 in, and the way through, 1/8 in (Kerf's own).
const POCKET: Length = inches_64(24);
const PILOT: Length = inches_64(8);

/// The thinnest and the thickest material the bit is made for.
const THINNEST: Length = inches_64(32);
const THICKEST: Length = inches_64(96);

/// 1 in, the end pockets from the ends; 3 in and 5 in, the joints for one
/// and for two; 8 in, the most between.
const MARGIN_DEFAULT: Length = inches_64(64);
const ONE_UP_TO: Length = inches_64(192);
const TWO_UP_TO: Length = inches_64(320);
const MOST_APART: Length = inches_64(512);

/// Kreg's chart: the material, then the screw, in sixty-fourths of an
/// inch.
const CHART: [(i64, i64); 9] = [
    (32, 64),
    (40, 64),
    (48, 80),
    (56, 96),
    (64, 96),
    (72, 96),
    (80, 128),
    (88, 128),
    (96, 160),
];

/// The words the lists use for each screw (ADR 0020: the word says which
/// box to buy), and the lengths Kreg's chart of indoor screws has each in,
/// in sixty-fourths of an inch.
const COARSE: &str = "pocket screw, #8 coarse thread, Maxi-Loc head";
const FINE: &str = "pocket screw, #7 fine thread, Maxi-Loc head";
const FINE_PAN: &str = "pocket screw, fine thread, pan head";
const COARSE_SOLD: &[i64] = &[64, 80, 96, 128, 160];
const FINE_SOLD: &[i64] = &[80, 96];
const FINE_PAN_SOLD: &[i64] = &[48, 64, 80, 96];

/// 3/4 in, the K5 manual's screw for 1/2 in material, taken where the part
/// met is thinner than 5/8 in on its face; 1/8 in, the least wood Kerf
/// leaves past a screw's point.
const THIN_SCREW: Length = inches_64(48);
const THIN_MET: Length = inches_64(40);
const PAST_POINT: Length = inches_64(8);

/// The screw for material `thick`, by the chart.
fn chart_screw(thick: Length) -> Length {
    let line = CHART
        .iter()
        .rev()
        .find(|(material, _)| inches_64(*material) <= thick)
        .unwrap_or(&CHART[0]);
    inches_64(line.1)
}

/// Which screw is counted for `length` in wood that wants fine thread or
/// not, and whether the chart has that length in that thread (`None`),
/// only in the other (`Some(true)`), or not at all (`Some(false)`).
fn screw(length: Length, fine: bool) -> (&'static str, Option<bool>) {
    let sold = |lengths: &[i64]| lengths.iter().any(|at| inches_64(*at) == length);
    let fine_word = if sold(FINE_SOLD) {
        Some(FINE)
    } else if sold(FINE_PAN_SOLD) {
        Some(FINE_PAN)
    } else {
        None
    };
    let coarse_word = sold(COARSE_SOLD).then_some(COARSE);
    let (wanted, other, fallback) = if fine {
        (fine_word, coarse_word, FINE)
    } else {
        (coarse_word, fine_word, COARSE)
    };
    match (wanted, other) {
        (Some(word), _) => (word, None),
        (None, Some(word)) => (word, Some(true)),
        (None, None) => (fallback, Some(false)),
    }
}

/// The first part's thickness across `u`, where the pockets are.
fn material(site: &Site, faces: &Faces) -> Length {
    crate::boxes::size(site.own_box(0), faces.u)
}

/// Whether the first part's face at the high end of `u` (`high`) or at
/// the low end is the inside of a corner: the other part runs on past
/// that face and not past the other.
fn inside(site: &Site, faces: &Faces, high: bool) -> bool {
    let (mine, theirs) = (site.own_box(0), site.box_in(1, 0));
    let past_high = theirs.max.along(faces.u) > mine.max.along(faces.u);
    let past_low = theirs.min.along(faces.u) < mine.min.along(faces.u);
    if high {
        past_high && !past_low
    } else {
        past_low && !past_high
    }
}

/// Every value of one joint, as numbers.
struct Set {
    front: bool,
    length: Length,
    fine: bool,
    count: u32,
    margin: Length,
    low: bool,
}

impl Set {
    fn of(values: &Values, faces: &Faces) -> Option<Self> {
        Some(Self {
            front: values.choice(FACE)? == FRONT,
            length: values.length(LENGTH)?,
            fine: values.choice(THREAD)? == FINE_KEY,
            count: values.count(COUNT)?,
            margin: values.length(MARGIN)?,
            low: fastened::low(faces, values.toggle(TIE)),
        })
    }
}

/// `whole` times `part` over `of`, to the nearest whole, half away from
/// nothing; the same for a value and its negative, so a mirror that turns
/// a heading over turns the point over to the nanometre.
fn share(whole: i64, part: i64, of: i128) -> i64 {
    let product = i128::from(whole) * i128::from(part);
    let size = (product.abs() * 2 + of) / (2 * of);
    let signed = if product < 0 { -size } else { size };
    i64::try_from(signed).unwrap_or(i64::MAX)
}

/// The screw's line in the first part's frame, in the two coordinates
/// `n` and `u`.
struct Line {
    /// Where it comes out of the face that meets.
    exit: [i64; 2],
    /// The heading from there back into the first part and towards the
    /// pocket's face, along `n` and `u`.
    heading: [i64; 2],
    /// The heading's length, a million times over, for [`share`].
    size: i128,
}

impl Line {
    fn of(faces: &Faces, front: bool) -> Self {
        let back = if faces.n.positive { -RUN } else { RUN };
        let rise = if front { RISE } else { -RISE };
        let squared = (i128::from(RUN) * i128::from(RUN) + i128::from(RISE) * i128::from(RISE))
            * 1_000_000
            * 1_000_000;
        Self {
            exit: [faces.plane.nm(), faces.middle().nm()],
            heading: [back, rise],
            size: squared.isqrt(),
        }
    }

    /// The point `by` along the line from the exit, back into the first
    /// part for more than nothing.
    fn at(&self, by: i64) -> [i64; 2] {
        [
            self.exit[0] + share(by, self.heading[0] * 1_000_000, self.size),
            self.exit[1] + share(by, self.heading[1] * 1_000_000, self.size),
        ]
    }

    /// A band along the line from `from` to `to`, `width` across it and
    /// the same along the joint, centred at `along` on `t`.
    fn band(
        &self,
        faces: &Faces,
        [from, to]: [i64; 2],
        width: Length,
        along: i64,
    ) -> Result<kerf_geom::Solid, kerf_geom::SolidError> {
        let axis = faces.t;
        let start = self.at(from);
        // The outline's first coordinate is the one after `t`.
        let ordered = |pair: [i64; 2]| {
            if axis.next() == faces.n.axis {
                pair
            } else {
                [pair[1], pair[0]]
            }
        };
        let [s0, s1] = ordered(start);
        let low = along - width.nm() / 2;
        kerf_geom::band(
            axis,
            [Length::from_nm(s0), Length::from_nm(s1)],
            ordered(self.heading),
            Length::from_nm(to - from),
            width,
            Length::from_nm(low),
            Length::from_nm(low + width.nm()),
        )
    }
}

/// How far back from the joint the pocket opens on its face, with the bit
/// `width` wide in material `thick`: where the side of the bit nearer the
/// far face comes out, (thick / 2 + width / 2 x cos) / tan along `n`,
/// worked from the run and the rise. Kerf's own sum, to the nanometre
/// above.
fn opens_back(thick: Length, width: Length) -> Length {
    let (run, rise) = (i128::from(RUN), i128::from(RISE));
    let hyp = (run * run + rise * rise).isqrt();
    let half = i128::from(thick.nm()) * hyp + i128::from(width.nm()) * run;
    // (T/2 + W/2 run/hyp) run/rise = (T hyp + W run) run / (2 hyp rise).
    let over = 2 * hyp * rise;
    let found = (half * run + over - 1) / over;
    Length::from_nm(i64::try_from(found).unwrap_or(i64::MAX))
}

impl JointKind for PocketScrew {
    fn key(&self) -> &'static str {
        "pocket-screw"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Pocket screws"
    }

    fn about(&self) -> &'static str {
        "Pockets drilled on a slant into one face of a part, and screws driven through them \
         into the other: an end or an edge to a face, or two edges side by side. Quick: clamp \
         while you drive the screws; no clamps while the glue sets. Laid out for a Kreg-style \
         pocket-hole jig; Kerf shows where the pockets go and which screws to buy, not the \
         bit's round or the screw's thread."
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
        let long = faces.length();
        let set_face = match joint.setting(FACE) {
            Some(Value::Choice(key)) if key == FRONT || key == BACK => Some(key.clone()),
            _ => None,
        };
        let face = set_face.clone().unwrap_or_else(|| {
            if inside(site, &faces, true) {
                FRONT.to_owned()
            } else {
                BACK.to_owned()
            }
        });
        let set_thread = match joint.setting(THREAD) {
            Some(Value::Choice(key)) if key == COARSE_KEY || key == FINE_KEY => Some(key.clone()),
            _ => None,
        };
        let thread = set_thread.clone().unwrap_or_else(|| {
            if site.parts[1].wood == SpeciesKind::Hardwood {
                FINE_KEY.to_owned()
            } else {
                COARSE_KEY.to_owned()
            }
        });
        let length = set_length(joint, LENGTH).unwrap_or_else(|| {
            let chart = chart_screw(material(site, &faces));
            if !site.parts[1].face.is_end() && faces.beyond < THIN_MET {
                chart.min(THIN_SCREW)
            } else {
                chart
            }
        });
        let margin = set_length(joint, MARGIN).unwrap_or(MARGIN_DEFAULT);
        let worked_count = if long <= ONE_UP_TO {
            1
        } else if long <= TWO_UP_TO {
            2
        } else {
            let between = (long.nm() - 2 * margin.nm()).max(0);
            u32::try_from((between + MOST_APART.nm() - 1) / MOST_APART.nm() + 1)
                .unwrap_or(u32::MAX)
                .max(3)
        };
        let count = match joint.setting(COUNT) {
            Some(Value::Count(count)) => Some(*count),
            _ => None,
        };
        let count_now = count.unwrap_or(worked_count);
        let low = super::set_toggle(joint, TIE);
        Values(vec![
            Resolved {
                key: FACE,
                value: Value::Choice(face),
                set: set_face.is_some(),
                limits: Limits::None,
                applies: true,
            },
            Resolved {
                key: THREAD,
                value: Value::Choice(thread),
                set: set_thread.is_some(),
                limits: Limits::None,
                applies: true,
            },
            Resolved {
                key: LENGTH,
                value: Value::Length(length),
                set: set_length(joint, LENGTH).is_some(),
                limits: Limits::Length {
                    least: inches_64(16),
                    most: Length::from_nm(faces.behind.nm() + faces.beyond.nm()),
                },
                applies: true,
            },
            Resolved {
                key: COUNT,
                value: Value::Count(count_now),
                set: count.is_some(),
                limits: Limits::Count {
                    least: 1,
                    most: u32::try_from(long.nm() / POCKET.nm()).unwrap_or(1).max(1),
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
                key: TIE,
                value: Value::Toggle(low.unwrap_or(false)),
                set: low.is_some(),
                limits: Limits::None,
                applies: faces.t == Axis::Z && tied(faces.along, count_now, margin),
            },
        ])
    }

    #[allow(clippy::too_many_lines)] // One finding after another, in order.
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
        if set.count == 0 {
            return wrong(
                says!["A pocket-screw joint needs at least one screw."],
                COUNT,
            );
        }
        if !set.length.is_positive() {
            return wrong(says!["The screws must be longer than nothing."], LENGTH);
        }
        let thick = material(site, &faces);
        if thick < THINNEST || thick > THICKEST {
            return wrong(
                says![
                    one,
                    " is ",
                    thick,
                    " thick, and Kreg's pocket-hole bit works with material from 1/2\" to \
                     1 1/2\" thick: choose another joint."
                ],
                FACE,
            );
        }
        let back = opens_back(thick, POCKET);
        if back >= faces.behind {
            return wrong(
                says![
                    "The pockets open ",
                    back,
                    " back from the joint, and ",
                    one,
                    " reaches back only ",
                    faces.behind,
                    ": choose another joint."
                ],
                FACE,
            );
        }
        let Some(centres) = row(faces.along, set.count, set.margin, set.low) else {
            return wrong(
                says![
                    "Pockets ",
                    set.margin,
                    " in from both ends leave no room between them in the ",
                    faces.length(),
                    " of the joint."
                ],
                MARGIN,
            );
        };
        let half = POCKET.nm() / 2;
        let runs_out = centres
            .first()
            .zip(centres.last())
            .is_some_and(|(first, last)| {
                first - half < faces.along[0].nm()
                    || last - half + POCKET.nm() > faces.along[1].nm()
            });
        if runs_out {
            return wrong(
                says![
                    "A pocket is 3/8\" wide: pockets ",
                    set.margin,
                    " in from the ends run out past them."
                ],
                MARGIN,
            );
        }
        if centres
            .windows(2)
            .any(|pair| pair[1] - pair[0] < POCKET.nm())
        {
            return wrong(
                says![
                    format!(
                        "{} pockets 3/8\" wide do not fit side by side in the ",
                        set.count
                    ),
                    faces.length(),
                    " of the joint."
                ],
                COUNT,
            );
        }
        let mut findings = Vec::new();
        // The tip: half the screw on from the exit, into the other part
        // and across towards the face without the pockets.
        let line = Line::of(&faces, set.front);
        let tip = line.at(-(set.length.nm() - set.length.nm() / 2));
        let theirs = site.box_in(1, 0);
        let into = (tip[0] - faces.plane.nm()).abs();
        // The wood left past the point: on along the joint's normal to the
        // other part's far face, and across to its faces either side.
        let left = (faces.beyond.nm() - into)
            .min(tip[1] - theirs.min.along(faces.u).nm())
            .min(theirs.max.along(faces.u).nm() - tip[1]);
        if left <= 0 {
            findings.push(Finding {
                level: Level::Warning,
                says: says![
                    "Screws ",
                    set.length,
                    " long come out of ",
                    other,
                    ": choose shorter ones."
                ],
                about: LENGTH,
            });
        } else if left < PAST_POINT.nm() {
            findings.push(Finding {
                level: Level::Warning,
                says: says![
                    "Screws ",
                    set.length,
                    " long leave only ",
                    Length::from_nm(left),
                    " of ",
                    other,
                    " past their points, less than the 1/8\" Kerf leaves: choose shorter ones."
                ],
                about: LENGTH,
            });
        }
        let (wanted, instead) = if set.fine {
            ("fine", "coarse")
        } else {
            ("coarse", "fine")
        };
        let (_, sold) = screw(set.length, set.fine);
        match sold {
            Some(true) => findings.push(Finding {
                level: Level::Note,
                says: says![
                    format!("Kreg's chart has no {wanted}-thread pocket screw "),
                    set.length,
                    format!(" long, so Kerf counts {instead}-thread ones.")
                ],
                about: LENGTH,
            }),
            Some(false) => findings.push(Finding {
                level: Level::Note,
                says: says!["Kreg's chart has no pocket screw ", set.length, " long."],
                about: LENGTH,
            }),
            None => {}
        }
        if set.fine && site.parts[1].wood == SpeciesKind::Hardwood {
            findings.push(Finding {
                level: Level::Note,
                says: says![
                    "Kreg's manual lists basswood and poplar with the woods for coarse-thread \
                     screws: if ",
                    other,
                    " is one of those, set the thread to coarse."
                ],
                about: THREAD,
            });
        }
        let inside = if set.front {
            inside(site, &faces, true)
        } else {
            inside(site, &faces, false)
        };
        if inside && site.parts[1].wood == SpeciesKind::Panel {
            findings.push(Finding {
                level: Level::Note,
                says: says![
                    "The pockets are on the inside of the corner. Kreg: \"If you’re building \
                     with low-cost plywood, though, you’ll probably want to have the pocket \
                     holes on the outside facing in.\" From the inside the screw's tip may break \
                     away soft plies and push them out the edge of ",
                    other,
                    "."
                ],
                about: FACE,
            });
        }
        findings.extend(fastened::across_grain(site, &faces));
        findings
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let faces = faces(site, WORD, false)?;
        let fault = || says!["Kerf could not build the pocket-screw joint. Please report it."];
        let set = Set::of(values, &faces).ok_or_else(fault)?;
        let centres = row(faces.along, set.count, set.margin, set.low).ok_or_else(fault)?;
        let line = Line::of(&faces, set.front);
        let thick = material(site, &faces).nm();
        let reach = crate::REACH.nm();
        let bottom = set.length.nm() / 2;
        // On past the pocket's face: from the middle of the thickness to a
        // face the line runs 1 / sin 15 = 3.87 times as far as it crosses,
        // and the far side of the bit 1 / tan 15 = 3.74 times its half
        // width further; four times the thickness and the bit and the reach
        // carry both corners of the band's end past the face.
        let pocket_end = bottom + 4 * (thick + POCKET.nm() + reach);
        // On past the face that meets, both corners of the way through.
        let pilot_start = -(PILOT.nm() + reach);
        let (label, _) = screw(set.length, set.fine);
        let own_box = crate::boxes::solid(site.own_box(0)).map_err(|_| fault())?;
        let mut result = JointResult {
            cuts: [PartCut::default(), PartCut::default()],
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: faces.n.reversed(),
                travel: Length::ZERO,
            }],
        };
        let build = |result: &mut JointResult| -> Result<(), kerf_geom::SolidError> {
            for along in &centres {
                let pocket = line.band(&faces, [bottom, pocket_end], POCKET, *along)?;
                let pilot = line.band(&faces, [pilot_start, bottom], PILOT, *along)?;
                result.voids.push(Void {
                    within: 0,
                    solid: kerf_geom::Solid::Intersection(vec![
                        kerf_geom::Solid::Union(vec![pocket.clone(), pilot.clone()]),
                        own_box.clone(),
                    ]),
                });
                result.cuts[0].removes.push(Piece {
                    label: "pocket",
                    solid: pocket,
                });
                result.cuts[0].removes.push(Piece {
                    label: "pilot hole",
                    solid: pilot,
                });
                result.accessories.push(Accessory {
                    label,
                    source: Source::Bought,
                    size: Size::Long { length: set.length },
                    trimmed: false,
                    within: 0,
                    solid: None,
                    out: faces.n.reversed(),
                    travel: set.length,
                    locks: true,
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

/// The same project with its wood a softwood.
fn softwood(document: Result<Document, String>) -> Result<Document, String> {
    let mut contents = document?.contents().clone();
    for species in &mut contents.species {
        species.kind = SpeciesKind::Softwood;
    }
    Document::new(contents).map_err(|error| error.to_string())
}

/// The made-up joints of this kind.
fn cases(kind: &PocketScrew) -> Vec<Case> {
    // Made-up stock on the 1/64 in grid; the odd ones are an odd number
    // of nanometres.
    let rail = stock("face-frame-rail", inches_64(160), inches_64(48));
    let stile = stock("face-frame-stile", inches_64(128), inches_64(48));
    let board = stock("board", inches_64(352), inches_64(48));
    let half = stock("half-board", inches_64(256), inches_64(32));
    let heavy = stock("heavy", inches_64(352), inches_64(96));
    let post = stock("post", inches_64(224), inches_64(224));
    let odd = stock("odd", inches_64(255), inches_64(47));
    let wide = stock("wide", inches_64(640), inches_64(48));
    let set = |key: &str, value: Value| vec![Setting::new(key, value)];
    vec![
        case(
            "a face-frame rail into a stile, defaults",
            scenes::rail_into_post(kind, [&rail, &stile], [384, 768], 640, false, Vec::new()),
        ),
        case(
            "two pine boards edge to edge",
            softwood(scenes::edge_to_edge(kind, &board, 1280, Vec::new())),
        ),
        case(
            "a box corner of 1/2 in boards",
            boxed(kind, [&half, &half], [512, 384], Vec::new()),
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
            "the pockets in the other face",
            scenes::rail_into_post(
                kind,
                [&rail, &stile],
                [384, 768],
                640,
                false,
                set(FACE, Value::Choice(FRONT.to_owned())),
            ),
        ),
        case(
            "a divider on edge on a bottom",
            scenes::edge_on_face(kind, [&board, &board], 768, Vec::new()),
        ),
        case(
            "a rail flat into a post",
            scenes::rail_into_post(kind, [&rail, &post], [384, 768], 640, true, Vec::new()),
        ),
        case(
            "a box corner of 1/2 in plywood",
            scenes::panel(boxed(kind, [&half, &half], [512, 384], Vec::new()), &[1, 2]),
        ),
        case(
            "a face-frame rail into a stile, coarse thread",
            scenes::rail_into_post(
                kind,
                [&rail, &stile],
                [384, 768],
                640,
                false,
                set(THREAD, Value::Choice(COARSE_KEY.to_owned())),
            ),
        ),
        case(
            "a batten across a top",
            scenes::batten_across(kind, [&rail, &wide], 1536, Vec::new()),
        ),
        case(
            "a box corner of 1/2 in boards, 1 in screws",
            boxed(
                kind,
                [&half, &half],
                [512, 384],
                set(LENGTH, Value::Length(inches_64(64))),
            ),
        ),
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &PocketScrew) -> Vec<Refusal> {
    let rail = stock("face-frame-rail", inches_64(160), inches_64(48));
    let stile = stock("face-frame-stile", inches_64(128), inches_64(48));
    let thin = stock("thin", inches_64(192), inches_64(24));
    let thick = stock("thick", inches_64(256), inches_64(112));
    let set = |key: &str, value: Value| vec![Setting::new(key, value)];
    vec![
        refusal(
            "two rails end to end",
            scenes::end_to_end(kind, &rail),
            "Left rail and Right rail meet end to end. A pocket-screw joint joins an end or an \
             edge of one part to a face of another, or two edges side by side.",
        ),
        refusal(
            "boards too thin for the bit",
            scenes::edge_to_edge(kind, &thin, 768, Vec::new()),
            "Left board is 3/8\" thick, and Kreg's pocket-hole bit works with material from \
             1/2\" to 1 1/2\" thick: choose another joint.",
        ),
        refusal(
            "boards too thick for the bit",
            scenes::edge_to_edge(kind, &thick, 768, Vec::new()),
            "Left board is 1 3/4\" thick, and Kreg's pocket-hole bit works with material from \
             1/2\" to 1 1/2\" thick: choose another joint.",
        ),
        refusal(
            "no screws",
            scenes::rail_into_post(
                kind,
                [&rail, &stile],
                [384, 768],
                640,
                false,
                set(COUNT, Value::Count(0)),
            ),
            "A pocket-screw joint needs at least one screw.",
        ),
        refusal(
            "pockets too near the ends",
            scenes::edge_to_edge(
                kind,
                &stock("board", inches_64(352), inches_64(48)),
                768,
                set(MARGIN, Value::Length(inches_64(4))),
            ),
            "A pocket is 3/8\" wide: pockets 1/16\" in from the ends run out past them.",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kreg's chart, line by line, and a thickness between two lines.
    #[test]
    fn the_screw_is_by_the_chart() {
        for (material, screw) in [
            (32, 64),
            (40, 64),
            (47, 64),
            (48, 80),
            (56, 96),
            (64, 96),
            (72, 96),
            (80, 128),
            (88, 128),
            (96, 160),
            (112, 160),
            (16, 64),
        ] {
            assert_eq!(
                chart_screw(inches_64(material)),
                inches_64(screw),
                "{material}"
            );
        }
    }

    /// The words for each thread and length, by the chart of indoor
    /// screws.
    #[test]
    fn the_screw_is_named_as_kreg_names_it() {
        assert_eq!(screw(inches_64(80), true), (FINE, None));
        assert_eq!(screw(inches_64(64), true), (FINE_PAN, None));
        assert_eq!(screw(inches_64(128), true), (COARSE, Some(true)));
        assert_eq!(screw(inches_64(80), false), (COARSE, None));
        assert_eq!(screw(inches_64(48), false), (FINE_PAN, Some(true)));
        assert_eq!(screw(inches_64(200), false), (COARSE, Some(false)));
    }

    /// For 3/4 in material and the 3/8 in bit:
    /// hyp = isqrt(10^12 + 267,949^2) = isqrt(1,071,796,966,601) =
    /// 1,035,276 (1,035,276^2 = 1,071,796,396,176, and 1,035,277^2 =
    /// 1,071,798,466,729 is past it); (19,050,000 x 1,035,276 + 9,525,000 x
    /// 1,000,000) x 1,000,000 = 29,247,007,800,000,000,000, over 2 x
    /// 1,035,276 x 267,949 = 554,802,337,848, is 52,716,086 and
    /// 45,003,777,072 over; to the nanometre above 52,716,087, about
    /// 2 1/16 in.
    #[test]
    fn a_pocket_in_three_quarter_stock_opens_about_two_inches_back() {
        assert_eq!(opens_back(inches_64(48), POCKET).nm(), 52_716_087);
    }
}
