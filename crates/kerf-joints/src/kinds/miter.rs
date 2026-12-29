// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The miter: two parts that end at a square corner, each cut on the line
//! from the inside corner to the outside corner.
//!
//! The part that meets (the first) stands with its end on the side of the
//! other, and its far side is level with the other's end: the corner the
//! detection calls a corner. Seen across the corner, the square where the
//! two would overlap if each ran to the outside is split by its diagonal,
//! from the inside corner to the outside corner. The first part grows
//! past its end to the outside corner, as far as the other part is deep,
//! and keeps the wedge on its side of the diagonal; the other part loses
//! that wedge from its end (`docs/adr/0013-what-a-joint-does-to-a-part.md`).
//! Both wedges are prisms with whole-nanometre corners
//! (`docs/adr/0001-frames-and-the-grid.md`), so the two cut faces are one
//! plane, exactly.
//!
//! # How it is laid out
//!
//! In the first part's frame its end looks along `n`; the other part's
//! end at the corner looks along `towards`, the *width axis*; the third
//! axis, across both parts' faces, is the *thickness axis*, along which
//! the wedges are pushed. On the plane of `n` and `towards`:
//!
//! - the inside corner `I` is on the first part's inner side, at its end;
//! - `P` is on its outer side, at its end;
//! - the outside corner `O` is on its outer side, at the other part's far
//!   side.
//!
//! The kept wedge is the triangle `I P O`. The other part's cut is the
//! same triangle, made larger along the diagonal both ways and out past
//! `P` (a triangle twice the size each way, with the diagonal on its long
//! side), cut down to that part's box grown [`crate::REACH`] past every
//! face: so it reaches past the faces it runs out through, never lies in
//! one, and keeps its cut face on the diagonal.
//!
//! The line is at 45 degrees only where the two parts are as wide as each
//! other across the corner. Where they are not it is still the line from
//! corner to corner, so that both cut faces are as long as each other and
//! meet at both corners. Kumiki's miter
//! (`kumiki/joints/workshop/corner/plain_miter_joint.py`, MPL-2.0, as
//! studied in Kerf's research notes `kumiki/03-milestone2-joints.md`,
//! section 2.2) bisects the angle through the centrelines instead, which
//! for unequal parts leaves the cut faces of different lengths; no code
//! is ported.
//!
//! # Both ways a corner lies
//!
//! A frame laid flat has its corner across the parts' widths, and the
//! wedges are pushed through their thickness. A box corner has it across
//! the boards' thicknesses, and the wedges are pushed along the boards'
//! widths. Both are the same layout here: whichever axes the corner lies
//! across, the two parts must be level on both faces along the thickness
//! axis.
//!
//! # A plain glued miter is weak
//!
//! "Truth is, the end-grain-to-end-grain connection of a glued miter
//! joint offers almost no strength on its own" ("Build Strong Miter
//! Joints with Splines", Rockler Learning Center, 2 May 2020, read on 27
//! December 2026 at
//! <https://rockler.com/learn/build-strong-miter-joints-splines>). That is
//! true of every glued miter, so it is a note on every miter, not a
//! warning (`docs/adr/0013-what-a-joint-does-to-a-part.md`), and it asks
//! for nothing Kerf cannot draw: the note names the splined miter below,
//! keys, or nails for a picture frame. Where the two parts are not as wide as each other
//! the cut is not at 45 degrees, and the note says how to mark it by
//! lengths: each cut crosses its own part while it runs the other part's
//! width along it. A miter has nothing to set, and nothing holds it as it
//! is drawn: it comes apart at once.
//!
//! # The splined miter
//!
//! A setting, off unless it is set, and the library's entry "Splined
//! miter": a slot is sawn into each mitered face and a thin strip of wood,
//! the spline, is glued into both, bridging the joint. Kerf draws it for a
//! box corner of boards as thick as each other, the case the sources
//! describe:
//!
//! - **The slot.** "tilt the saw blade to 45°", and the slots are "square
//!   to the mitered faces"; "the slot is cut near the heel of the mitered
//!   face" and "place the slot about 1⁄8" from the edge of the heel."
//!   ("Super-Strong Splined Miter Joints", Woodsmith, 30 August 2025, read
//!   for Kerf on 28 December 2026 at
//!   <https://www.woodsmith.com/article/super-strong-splined-miter-joints/>).
//!   Woodcraft says the same of the inside: "position the slot close to
//!   the inside edge, or root" ("Splined Miter Joint", Joe
//!   Hurst-Wajszczuk, Woodcraft, 5 December 2015, read for Kerf on 28
//!   December 2026 at
//!   <https://www.woodcraft.com/blogs/shop-knowledge-guides/splined-miters>).
//!   So the slot's near side is 1/8 in from the inside corner along the
//!   miter, it runs square to the miter into both parts, and it runs the
//!   whole length of the joint, out through both edges, as a table saw cuts
//!   it.
//! - **Its width**, the spline's thickness: a saw's kerf, "A full KERF
//!   blade typically has a thickness of about 1/8 inch (3.175 mm)"
//!   (ToolsToday, "What is the difference between full KERF and thin
//!   KERF?", 29 July 2026, read for Kerf on 28 December 2026 at
//!   <https://questions.toolstoday.com/7299755/What-is-the-difference-between-full-KERF-and-thin-KERF>).
//! - **Its depth.** "Most often I cut a slot that extends through about
//!   one half to two thirds the thickness of the workpiece." (Woodsmith,
//!   as above). Kerf's own reading: the slot's deepest corner stops two
//!   thirds of the way across each board's thickness from its inside face,
//!   and the depth, measured square to the miter, is rounded down to a
//!   whole 1/16 in.
//! - **The spline's grain** runs across the joint: "the spline itself
//!   should be made with the grain running across the joint." (Woodsmith,
//!   as above), and Holton's frames have splines "with the grain running
//!   perpendicular to the miter" (Timothy Holton, "A Joiner's Art: Frame
//!   Making as Woodworking, Part 4", Picture Frame Magazine, January 2026,
//!   read for Kerf on 28 December 2026 at
//!   <https://www.holtonframes.com/wp-content/uploads/2026/02/PFM-2601-JoinersArt-IV.pdf>).
//!   Grain along the slot would split along the joint line; grain across
//!   it is long grain that bridges the two boards. So the spline's
//!   `Size::Flat` length, along its grain, is its size across the miter
//!   line, into both boards, and its width is its size along the slot.
//!
//! On the grid: the miter is at 45 degrees only where the boards are as
//! thick as each other, and only then are the slot's corners sums of the
//! parts' faces and of whole nanometres along both axes. Each of the
//! three sizes on the slant is held as its share along each axis, the
//! size over the square root of two, to the nearest nanometre, so the
//! spline as drawn is within 1.5 nm of its listed size each way, and a
//! mirror turns every corner over exactly. Where the boards differ in
//! thickness, a splined miter is refused rather than drawn off the grid.
//! A frame laid flat is refused as well. Kerf's spline runs across the
//! boards' thickness, out through both edges, and in a flat frame those
//! edges are its face and its back, where the spline would show. A frame's
//! miter is splined otherwise: with keys across the corner, "thin
//! triangles of wood fit in slots cut in to the corners from the back of
//! the frame" (Holton, as above, who says "the “back” means the outside"
//! of the frame), or with a spline square to the mitered face but
//! parallel to the frame's face, hidden inside it. Kerf draws neither
//! yet.
//!
//! What the spline holds: it bridges the miter line, so the miter cannot
//! open, and it keeps the two boards' faces level. It does not stop them
//! sliding along the slot; only the glue does that. In the model it is
//! drawn out first, along the slot, its whole length, as a lock is
//! (`docs/adr/0020-what-a-joint-brings-with-it.md`); then the boards come
//! apart as a plain miter does. The step that parts them is as long as a
//! board is thick, which, while the spline is in, runs the board into it.

use kerf_core::{Axis, Direction, Face, Joint, Length, Meeting, Point3, Setting, Value};
use kerf_geom::{Cuboid, Extent, Prism, Solid};

use crate::boxes::{beyond, face, size};
use crate::made_up::{self, inches_64, lying, part_at, plus, stock};
use crate::{
    Accessory, Case, Finding, Growth, JointKind, JointResult, Level, Limits, Param, ParamKind,
    PartCut, Piece, Refusal, Resolved, Says, Site, Size, Source, Step, Values, Variant, says,
};

use super::{SIXTEENTH, WHOLE, case, down_to_sixteenth, refusal, set_length, set_toggle};

/// The miter.
#[derive(Debug, Clone, Copy, Default)]
pub struct Miter;

/// The keys of the parameters. They never change once a released Kerf
/// has written them.
const SPLINED: &str = "splined";
const SPLINE_THICKNESS: &str = "spline-thickness";
const SLOT_DEPTH: &str = "slot-depth";

const PARAMS: &[Param] = &[
    Param {
        key: SPLINED,
        label: "Spline",
        help: "A slot sawn into both mitered faces and a strip of wood glued into them, its \
               grain across the joint. It keeps the miter from opening; the glue keeps the \
               boards from sliding along the slot. For a box corner.",
        group: "",
        kind: ParamKind::Toggle,
        only_where_it_applies: false,
    },
    Param {
        key: SPLINE_THICKNESS,
        label: "Spline thickness",
        help: "How wide the slot is sawn and how thick the spline is planed: a full-kerf \
               blade's 1/8\" by default.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: true,
    },
    Param {
        key: SLOT_DEPTH,
        label: "Slot depth",
        help: "How deep the slot goes into each board, square to the mitered face. The spline \
               is twice as wide across the joint.",
        group: "",
        kind: ParamKind::Length,
        only_where_it_applies: true,
    },
];

/// Which of the cases is the splined entry's picture.
const SPLINED_CASE: usize = 14;

/// 1/8 in: the spline's thickness, and how far the slot stands from the
/// inside corner.
const EIGHTH: Length = inches_64(8);

/// `size` over the square root of two, to the nearest nanometre: the
/// share along each axis of a size on the 45-degree slant.
fn over_root_two(size: i64) -> i64 {
    let twice = 2 * i128::from(size) * i128::from(size);
    // The whole below size / sqrt 2 is the whole below sqrt(size^2 / 2).
    let below = (twice / 4).isqrt();
    // Up when (below + 1/2)^2 < size^2 / 2, that is (2 below + 1)^2 <
    // 2 size^2.
    let up = (2 * below + 1) * (2 * below + 1) < twice;
    i64::try_from(below + i128::from(up)).unwrap_or(i64::MAX)
}

/// The slot, as shares along each axis on the corner's plane, counted
/// from the inside corner (`Layout::slot`).
#[derive(Debug, Clone, Copy)]
struct Slot {
    /// From the inside corner to the slot's middle, along the miter.
    centre: i64,
    /// Half the slot's width, along the miter.
    half: i64,
    /// The slot's depth into each part, square to the miter.
    depth: i64,
}

impl Slot {
    fn of(thickness: Length, depth: Length) -> Self {
        Self {
            centre: over_root_two(EIGHTH.nm() + thickness.nm() / 2),
            half: over_root_two(thickness.nm() / 2),
            depth: over_root_two(depth.nm()),
        }
    }

    /// How far the slot's deepest corner reaches across either board's
    /// thickness from its inside face.
    const fn reach(&self) -> i64 {
        self.centre + self.half + self.depth
    }
}

/// The deepest slot by this module's rule, for boards `across` thick and
/// a spline `thickness` thick: its deepest corner two thirds of the way
/// across, the depth rounded down to a whole 1/16 in. Nothing where no
/// slot fits.
fn deepest(across: Length, thickness: Length) -> Length {
    let start = Slot::of(thickness, Length::ZERO);
    let room = 2 * across.nm() / 3 - start.centre - start.half;
    if room <= 0 {
        return Length::ZERO;
    }
    // The depth square to the miter is room x sqrt 2, to the whole below.
    let depth = (2 * i128::from(room) * i128::from(room)).isqrt();
    down_to_sixteenth(Length::from_nm(i64::try_from(depth).unwrap_or(i64::MAX)))
}

/// The spline's settings, as numbers, where it is set.
#[derive(Debug, Clone, Copy)]
struct Spline {
    thickness: Length,
    depth: Length,
}

impl Spline {
    fn of(values: &Values) -> Option<Self> {
        if values.toggle(SPLINED) != Some(true) {
            return None;
        }
        Some(Self {
            thickness: values.length(SPLINE_THICKNESS)?,
            depth: values.length(SLOT_DEPTH)?,
        })
    }
}

/// The corner laid out in the first part's frame.
#[derive(Debug, Clone, Copy)]
struct Layout {
    /// The way the first part's end looks.
    n: Direction,
    /// The width axis, along which the other part's grain runs.
    w: Axis,
    /// The thickness axis.
    t: Axis,
    /// The first part's inner side and its outer side, along `w`.
    inner: Length,
    outer: Length,
    /// The first part's end, and the other part's far side, along `n`.
    shoulder: Length,
    far: Length,
    /// The two parts' extent along `t`, where they are level.
    from: Length,
    to: Length,
    /// The other part's box, in the first part's frame.
    other: Extent,
}

/// How the parts make a corner for a miter, or why they do not.
fn layout(site: &Site) -> Result<Layout, Says> {
    let (one, other) = (site.parts[0].part, site.parts[1].part);
    let joins = "A miter joins two ends at a square corner.";
    let (meets, end) = match site.meeting {
        Meeting::Corner { meets, end, .. } => (meets, Some(end)),
        Meeting::Butt { meets, .. } => (meets, None),
        Meeting::Splice { .. } => {
            return Err(says![one, " and ", other, " meet end to end. ", joins]);
        }
        Meeting::EdgeToEdge { .. } => {
            return Err(says![one, " and ", other, " lie side by side. ", joins]);
        }
        Meeting::Cross { .. } => {
            return Err(says![
                one,
                " and ",
                other,
                " pass through each other. ",
                joins,
                " Move them apart so that they touch."
            ]);
        }
    };
    if !meets.face.is_end() {
        return Err(says![
            one,
            " meets ",
            other,
            " with its side, not its end. ",
            joins
        ]);
    }
    let Some(end) = end else {
        // Not at a corner as the parts stand: say how far the far side of
        // the first part is from the nearer end of the other.
        let (mine, theirs) = (site.own_box(0), site.box_in(1, 0));
        let nearest = [Face::Top, Face::Bottom]
            .into_iter()
            .map(|end| site.face_in(1, end, 0))
            .filter(|towards| towards.axis != Axis::Z)
            .map(|towards| beyond(face(theirs, towards), face(mine, towards), towards))
            .min_by_key(|off| off.nm().unsigned_abs());
        let needs = " A miter needs a corner.";
        return Err(match nearest {
            Some(off) if off.is_positive() => says![
                one,
                " does not end level with the end of ",
                other,
                ": it stops ",
                off,
                " short of it.",
                needs
            ],
            Some(off) if off < Length::ZERO => says![
                one,
                " does not end level with the end of ",
                other,
                ": it stands ",
                Length::from_nm(-off.nm()),
                " past it.",
                needs
            ],
            _ => says![
                one,
                " meets ",
                other,
                " away from its end. A miter needs both parts to end at the corner: make the end \
             of ",
                other,
                " level with the far side of ",
                one,
                "."
            ],
        });
    };
    let n = meets.face.outward();
    let towards = site.face_in(1, end, 0);
    let w = towards.axis;
    let t = Axis::ALL
        .into_iter()
        .find(|axis| *axis != n.axis && *axis != w)
        .unwrap_or(Axis::Y);
    let mine = site.own_box(0);
    let theirs = site.box_in(1, 0);
    for outward in [Direction::plus(t), Direction::minus(t)] {
        let off = beyond(face(mine, outward), face(theirs, outward), outward);
        if off != Length::ZERO {
            return Err(says![
                "The faces of ",
                one,
                " and ",
                other,
                " are not level across the corner: they are ",
                Length::from_nm(off.nm().abs()),
                " out on one side. A miter needs them level on both sides."
            ]);
        }
    }
    let inside = towards.reversed();
    let short = beyond(face(mine, inside), face(theirs, inside), inside);
    if short.is_positive() {
        return Err(says![
            other,
            " is ",
            short,
            " shorter than ",
            one,
            " is wide, so it does not reach the inside corner. Make ",
            other,
            " longer."
        ]);
    }
    Ok(Layout {
        n,
        w,
        t,
        inner: face(mine, inside),
        outer: face(mine, towards),
        shoulder: face(mine, n),
        far: face(theirs, n),
        from: mine.min.along(t),
        to: mine.max.along(t),
        other: theirs,
    })
}

impl Layout {
    /// The corner of an outline across `t` at `along_w` and `along_n`.
    fn corner(&self, along_w: i64, along_n: i64) -> [Length; 2] {
        let point = Point3::default()
            .with(self.w, Length::from_nm(along_w))
            .with(self.n.axis, Length::from_nm(along_n));
        [
            point.along(self.t.next()),
            point.along(self.t.next().next()),
        ]
    }

    /// The wedge the first part keeps: the triangle from the inside
    /// corner, along its end to its outer side, and out to the outside
    /// corner.
    fn kept(&self) -> Result<Prism, kerf_geom::SolidError> {
        let (inner, outer) = (self.inner.nm(), self.outer.nm());
        let (shoulder, far) = (self.shoulder.nm(), self.far.nm());
        Prism::new(
            self.t,
            vec![
                self.corner(inner, shoulder),
                self.corner(outer, shoulder),
                self.corner(outer, far),
            ],
            self.from,
            self.to,
        )
    }

    /// The wedge made larger: the diagonal carried on past both corners by
    /// its own length, and the corner beyond `P` as far out. Every corner
    /// is a sum of the parts' faces, on the grid. Its other two sides lie
    /// wholly outside the other part, so cut down to that part's box it is
    /// the wedge again with its faces past the part's faces.
    fn larger(&self) -> Result<Prism, kerf_geom::SolidError> {
        let (inner, outer) = (self.inner.nm(), self.outer.nm());
        let (shoulder, far) = (self.shoulder.nm(), self.far.nm());
        let (across, deep) = (outer - inner, far - shoulder);
        Prism::new(
            self.t,
            vec![
                self.corner(inner - across, shoulder - deep),
                self.corner(outer + across, shoulder - deep),
                self.corner(outer + across, far + deep),
            ],
            Length::from_nm(self.from.nm() - crate::REACH.nm()),
            Length::from_nm(self.to.nm() + crate::REACH.nm()),
        )
    }

    /// How wide the first part is across the corner, and the other.
    fn widths(&self) -> (Length, Length) {
        (
            Length::from_nm((self.outer.nm() - self.inner.nm()).abs()),
            Length::from_nm((self.far.nm() - self.shoulder.nm()).abs()),
        )
    }

    /// Whether the corner lies across the parts' thickness, a box corner,
    /// and not across their widths, a frame laid flat: the first part is
    /// no wider across the corner than it is along the joint.
    fn boxed(&self) -> bool {
        self.widths().0.nm() <= self.to.nm() - self.from.nm()
    }

    /// The slot's outline across `t`. Counted from the inside corner `I`
    /// in shares along `w` towards the outer side and along `n` towards
    /// the far side, the miter runs along (1, 1), and (1, -1) runs square
    /// to it into the first part. The slot's middle is `centre` along the
    /// miter, and its corners are `half` along the miter and `depth`
    /// square to it either way from there.
    fn slot_outline(&self, slot: Slot) -> Vec<[Length; 2]> {
        let sw = (self.outer.nm() - self.inner.nm()).signum();
        let sn = (self.far.nm() - self.shoulder.nm()).signum();
        let at = |along_w: i64, along_n: i64| {
            self.corner(
                self.inner.nm() + sw * along_w,
                self.shoulder.nm() + sn * along_n,
            )
        };
        let Slot {
            centre: m,
            half: a,
            depth: b,
        } = slot;
        vec![
            at(m - a + b, m - a - b),
            at(m + a + b, m + a - b),
            at(m + a - b, m + a + b),
            at(m - a - b, m - a + b),
        ]
    }

    /// The slot cut in both parts, out past both ends of the joint.
    fn slot(&self, slot: Slot) -> Result<Prism, kerf_geom::SolidError> {
        Prism::new(
            self.t,
            self.slot_outline(slot),
            Length::from_nm(self.from.nm() - crate::REACH.nm()),
            Length::from_nm(self.to.nm() + crate::REACH.nm()),
        )
    }

    /// The spline, the length of the joint.
    fn spline(&self, slot: Slot) -> Result<Prism, kerf_geom::SolidError> {
        Prism::new(self.t, self.slot_outline(slot), self.from, self.to)
    }
}

/// Why `spline` cannot go in the corner `layout`, or nothing.
fn spline_wrong(site: &Site, layout: &Layout, spline: Spline) -> Option<(Says, &'static str)> {
    let (one, other) = (site.parts[0].part, site.parts[1].part);
    let (mine, theirs) = layout.widths();
    if !layout.boxed() {
        return Some((
            says![
                one,
                " and ",
                other,
                " make a frame laid flat. Kerf's spline runs across the boards' thickness and \
                 would show on the face and the back of a flat frame. For a frame, cut keys \
                 across the corner or a spline parallel to the frame's face, which Kerf does not \
                 draw yet."
            ],
            SPLINED,
        ));
    }
    if mine != theirs {
        return Some((
            says![
                one,
                " is ",
                mine,
                " thick and ",
                other,
                " ",
                theirs,
                ". Kerf draws a splined miter only for boards as thick as each other, where \
                 the miter is at 45 degrees."
            ],
            SPLINED,
        ));
    }
    if !spline.thickness.is_positive() {
        return Some((
            says!["The spline must be thicker than nothing."],
            SPLINE_THICKNESS,
        ));
    }
    if !spline.depth.is_positive() {
        if deepest(mine, spline.thickness) == Length::ZERO {
            return Some((
                says![
                    one,
                    " and ",
                    other,
                    " are ",
                    mine,
                    " thick: too thin for a slot ",
                    spline.thickness,
                    " wide standing 1/8\" from the inside corner."
                ],
                SPLINED,
            ));
        }
        return Some((says!["The slots must be deeper than nothing."], SLOT_DEPTH));
    }
    let slot = Slot::of(spline.thickness, spline.depth);
    if slot.reach() >= mine.nm() {
        return Some((
            says![
                "A slot ",
                spline.depth,
                " deep, 1/8\" from the inside corner, comes out through the outside of ",
                one,
                " and ",
                other,
                ", which are ",
                mine,
                " thick: make it shallower."
            ],
            SLOT_DEPTH,
        ));
    }
    None
}

impl JointKind for Miter {
    fn key(&self) -> &'static str {
        "miter"
    }

    fn rules(&self) -> u32 {
        1
    }

    fn name(&self) -> &'static str {
        "Miter"
    }

    fn about(&self) -> &'static str {
        "Both ends cut on the line from the inside to the outside corner, so that no end \
         grain shows. For frames and box corners; glue alone holds it poorly."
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
        let splined = set_toggle(joint, SPLINED);
        let on = splined == Some(true);
        let thickness = set_length(joint, SPLINE_THICKNESS).unwrap_or(EIGHTH);
        let across = layout.widths().0;
        let depth = set_length(joint, SLOT_DEPTH).unwrap_or_else(|| deepest(across, thickness));
        Values(vec![
            Resolved {
                key: SPLINED,
                value: Value::Toggle(on),
                set: splined.is_some(),
                limits: Limits::None,
                applies: true,
            },
            Resolved {
                key: SPLINE_THICKNESS,
                value: Value::Length(thickness),
                set: set_length(joint, SPLINE_THICKNESS).is_some(),
                limits: Limits::Length {
                    least: Length::from_nm(SIXTEENTH.nm() / 2),
                    most: across,
                },
                applies: on,
            },
            Resolved {
                key: SLOT_DEPTH,
                value: Value::Length(depth),
                set: set_length(joint, SLOT_DEPTH).is_some(),
                limits: Limits::Length {
                    least: SIXTEENTH,
                    most: across,
                },
                applies: on,
            },
        ])
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        let (one, other) = (site.parts[0].part, site.parts[1].part);
        if let (Some(spline), Ok(layout)) = (Spline::of(values), layout(site)) {
            if let Some((says, about)) = spline_wrong(site, &layout, spline) {
                return vec![Finding {
                    level: Level::Wrong,
                    says,
                    about,
                }];
            }
            return vec![Finding {
                level: Level::Note,
                says: says![
                    if spline.thickness == EIGHTH {
                        "Saw the slots with a full-kerf blade tilted to 45 degrees, square to \
                         the mitered faces, "
                    } else {
                        "Saw the slots with the blade tilted to 45 degrees, square to the \
                         mitered faces, "
                    },
                    spline.thickness,
                    " wide and ",
                    spline.depth,
                    " deep, 1/8\" from the inside corner, and make the spline with its grain \
                     across the joint."
                ],
                about: WHOLE,
            }];
        }
        let mut bits = says![
            "Glue alone holds a miter poorly: the end grain of ",
            one,
            " meets the end grain of ",
            other,
            ", which takes almost no glue. ",
            if layout(site).is_ok_and(|layout| layout.boxed()) {
                "Set a spline to hold it, or plan keys."
            } else {
                "Plan keys across the corner, or nails for a picture frame."
            }
        ]
        .bits()
        .to_vec();
        // Where the two are not as wide across the corner the cut is not
        // at 45 degrees. Each cut crosses its own part while it runs the
        // other part's width along it, from the inside corner to the
        // outside: lengths a woodworker can mark without an angle.
        if let Ok(layout) = layout(site) {
            let (mine, theirs) = layout.widths();
            if mine != theirs {
                bits.extend(
                    says![
                        " The two are not as wide as each other, so the cut is not at 45 \
                         degrees: mark it by lengths. On ",
                        one,
                        " it crosses its ",
                        mine,
                        " while it runs ",
                        theirs,
                        " along it; on ",
                        other,
                        " it crosses its ",
                        theirs,
                        " while it runs ",
                        mine,
                        " along it."
                    ]
                    .bits()
                    .iter()
                    .cloned(),
                );
            }
        }
        vec![Finding {
            level: Level::Note,
            says: Says::of(bits),
            about: WHOLE,
        }]
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let layout = layout(site)?;
        let fault = |_| says!["Kerf could not build the shape of the miter. Please report it."];
        let spline = Spline::of(values);
        if let Some((says, _)) = spline.and_then(|spline| spline_wrong(site, &layout, spline)) {
            return Err(says);
        }
        let kept: Solid = layout.kept().map_err(fault)?.into();
        let larger = site
            .stance(0)
            .solid(&layout.larger().map_err(fault)?.into())
            .map_err(fault)?;
        // The other part's box, in its own frame, grown past every face.
        let own = site.own_box(1);
        let reach = crate::REACH.nm();
        let grown = Cuboid::new(
            Point3::from_nm(
                own.min.x.nm() - reach,
                own.min.y.nm() - reach,
                own.min.z.nm() - reach,
            ),
            Point3::from_nm(
                own.max.x.nm() + reach,
                own.max.y.nm() + reach,
                own.max.z.nm() + reach,
            ),
        )
        .map_err(fault)?;
        let mut result = JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face: Face::looking(layout.n),
                        by: size(layout.other, layout.n.axis),
                        keeps: vec![Piece {
                            label: "miter",
                            solid: kept.clone(),
                        }],
                    }],
                    removes: Vec::new(),
                },
                PartCut {
                    grows: Vec::new(),
                    removes: vec![Piece {
                        label: "miter",
                        solid: Solid::Intersection(vec![larger, grown.into()]),
                    }],
                },
            ],
            voids: Vec::new(),
            accessories: Vec::new(),
            steps: vec![Step {
                moves: 0,
                along: layout.n.reversed(),
                travel: Length::ZERO,
            }],
        };
        let Some(spline) = spline else {
            return Ok(result);
        };
        // The slot is cut through the wedge the first part keeps, the
        // first part's own wood behind its end, and the other part; the
        // spline fills it, the length of the joint.
        let slot = Slot::of(spline.thickness, spline.depth);
        let cut: Solid = layout.slot(slot).map_err(fault)?.into();
        result.cuts[0].grows[0].keeps[0].solid =
            Solid::Difference(Box::new(kept), vec![cut.clone()]);
        result.cuts[0].removes.push(Piece {
            label: "spline slot",
            solid: cut.clone(),
        });
        result.cuts[1].removes.push(Piece {
            label: "spline slot",
            solid: site.stance(0).solid(&cut).map_err(fault)?,
        });
        let along = Length::from_nm(layout.to.nm() - layout.from.nm());
        result.accessories.push(Accessory {
            label: "spline",
            source: Source::Made,
            size: Size::Flat {
                width: along,
                thickness: spline.thickness,
                length: Length::from_nm(2 * spline.depth.nm()),
            },
            trimmed: false,
            within: 0,
            solid: Some(layout.spline(slot).map_err(fault)?.into()),
            out: Direction::plus(layout.t),
            travel: along,
            locks: true,
        });
        // Drawn back as far as the other board is thick: with the spline
        // in, that runs the first board into it.
        result.steps[0].travel = layout.widths().1;
        Ok(result)
    }

    fn cases(&self) -> Vec<Case> {
        cases(self)
    }

    fn refusals(&self) -> Vec<Refusal> {
        refusals(self)
    }

    fn variants(&self) -> Vec<Variant> {
        vec![Variant {
            name: "Splined miter",
            about: "A box corner mitered and splined: a slot sawn into both mitered faces with \
                    the blade tilted, and a thin strip glued in with its grain across the joint, \
                    much stronger than the miter alone.",
            settings: vec![Setting::new(SPLINED, Value::Toggle(true))],
            case: SPLINED_CASE,
        }]
    }
}

/// A frame laid flat: a stile lying along the world's Y, its box from the
/// origin, and a rail lying along +X with its bottom end on the stile's
/// right edge, its width along Y from `y` and its thickness up Z from
/// `z`. Where `y` puts the rail's far side at the stile's length, the two
/// make a corner.
fn flat(
    kind: &Miter,
    stocks: [&kerf_core::Stock; 2],
    lengths: [i64; 2],
    y: i64,
    z: i64,
) -> Result<kerf_core::Document, String> {
    flat_with(kind, stocks, lengths, [y, z], Vec::new())
}

/// The frame of [`flat`], with `settings`.
fn flat_with(
    kind: &Miter,
    stocks: [&kerf_core::Stock; 2],
    lengths: [i64; 2],
    [y, z]: [i64; 2],
    settings: Vec<Setting>,
) -> Result<kerf_core::Document, String> {
    let [rail, stile] = stocks;
    let along_x = lying(plus(Axis::Y), plus(Axis::X)).ok_or("no facing")?;
    let along_y = lying(plus(Axis::X), plus(Axis::Y)).ok_or("no facing")?;
    let parts = vec![
        part_at(
            1,
            "Rail",
            rail,
            inches_64(lengths[0]),
            along_x,
            Point3::new(stile.width.starting(), inches_64(y), inches_64(z)),
        ),
        part_at(
            2,
            "Stile",
            stile,
            inches_64(lengths[1]),
            along_y,
            Point3::default(),
        ),
    ];
    made_up::joined(kind, both(rail, stile), parts, settings)
}

/// A box corner: a side standing on its edge along the world's Y, its box
/// from the origin with its thickness along X, and a front on its edge
/// along +X with its bottom end on the side's face and its back face
/// level with the side's far end. Both are as tall as their stock is
/// wide.
fn boxed(
    kind: &Miter,
    stocks: [&kerf_core::Stock; 2],
    lengths: [i64; 2],
) -> Result<kerf_core::Document, String> {
    boxed_with(kind, stocks, lengths, Vec::new())
}

/// The box corner of [`boxed`], with `settings`.
fn boxed_with(
    kind: &Miter,
    stocks: [&kerf_core::Stock; 2],
    lengths: [i64; 2],
    settings: Vec<Setting>,
) -> Result<kerf_core::Document, String> {
    let [front, side] = stocks;
    let along_x = lying(plus(Axis::Z), plus(Axis::X)).ok_or("no facing")?;
    let along_y = lying(plus(Axis::Z), plus(Axis::Y)).ok_or("no facing")?;
    let parts = vec![
        part_at(
            1,
            "Front",
            front,
            inches_64(lengths[0]),
            along_x,
            Point3::new(
                side.thickness.starting(),
                Length::from_nm(inches_64(lengths[1]).nm() - front.thickness.starting().nm()),
                Length::ZERO,
            ),
        ),
        part_at(
            2,
            "Side",
            side,
            inches_64(lengths[1]),
            along_y,
            Point3::default(),
        ),
    ];
    made_up::joined(kind, both(front, side), parts, settings)
}

/// The stock of two parts, once where they share it.
fn both(one: &kerf_core::Stock, other: &kerf_core::Stock) -> Vec<kerf_core::Stock> {
    if one.id == other.id {
        vec![one.clone()]
    } else {
        vec![one.clone(), other.clone()]
    }
}

/// The made-up joints of this kind.
fn cases(kind: &Miter) -> Vec<Case> {
    // Made-up stock on the 1/64 in grid; the odd ones put a part off
    // centre by half a nanometre.
    let frame = stock("frame", inches_64(192), inches_64(48));
    let wide = stock("wide-rail", inches_64(256), inches_64(48));
    let narrow = stock("narrow-rail", inches_64(128), inches_64(48));
    let odd = stock("odd", inches_64(191), inches_64(47));
    let timber = stock("timber", inches_64(384), inches_64(384));
    let board = stock("box-board", inches_64(384), inches_64(32));
    let thick = stock("thick-board", inches_64(384), inches_64(48));
    let thin = stock("thin", inches_64(131), inches_64(13));
    let splined_board = stock("splined-board", inches_64(256), inches_64(48));
    let small = stock("small-box-board", inches_64(192), inches_64(32));
    let chest = stock("chest-board", inches_64(512), inches_64(96));
    let splined = || vec![Setting::new(SPLINED, Value::Toggle(true))];
    vec![
        case(
            "a frame laid flat, rails as wide as each other",
            flat(kind, [&frame, &frame], [1152, 1536], 1344, 0),
        ),
        case(
            "a frame laid flat, the rail wider than the stile",
            flat(kind, [&wide, &frame], [1152, 1536], 1280, 0),
        ),
        case(
            "a frame laid flat, the rail narrower than the stile",
            flat(kind, [&narrow, &frame], [1152, 1536], 1408, 0),
        ),
        case(
            "a frame laid flat, odd sizes",
            flat(kind, [&odd, &odd], [1151, 1535], 1344, 0),
        ),
        case(
            "a frame of heavy timbers",
            flat(kind, [&timber, &timber], [4000, 5000], 4616, 0),
        ),
        case(
            "a stile exactly as long as the rail is wide",
            flat(kind, [&frame, &frame], [1152, 192], 0, 0),
        ),
        case(
            "a box corner, boards as thick as each other",
            boxed(kind, [&board, &board], [1280, 768]),
        ),
        case(
            "a box corner, a thicker front",
            boxed(kind, [&thick, &board], [1280, 768]),
        ),
        case(
            "a box corner of thin odd boards",
            boxed(kind, [&thin, &thin], [641, 449]),
        ),
        case(
            "a splined box corner, defaults",
            boxed_with(
                kind,
                [&splined_board, &splined_board],
                [512, 384],
                splined(),
            ),
        ),
        case(
            "a splined box corner of 1/2 in boards",
            boxed_with(kind, [&small, &small], [384, 320], splined()),
        ),
        case(
            "a splined box corner of odd boards",
            boxed_with(kind, [&odd, &odd], [641, 449], splined()),
        ),
        case(
            "a splined box corner of heavy boards",
            boxed_with(kind, [&chest, &chest], [768, 640], splined()),
        ),
        case(
            "a splined box corner with a thin spline set",
            boxed_with(
                kind,
                [&splined_board, &splined_board],
                [512, 384],
                vec![
                    Setting::new(SPLINED, Value::Toggle(true)),
                    Setting::new(SPLINE_THICKNESS, Value::Length(inches_64(6))),
                    Setting::new(SLOT_DEPTH, Value::Length(inches_64(16))),
                ],
            ),
        ),
        case(
            "a splined box corner, turned to the view",
            to_the_view(kind, &splined_board, [512, 384], splined()),
        ),
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &Miter) -> Vec<Refusal> {
    let frame = stock("frame", inches_64(192), inches_64(48));
    let wide = stock("wide-rail", inches_64(256), inches_64(48));
    let board = stock("box-board", inches_64(384), inches_64(32));
    let thick = stock("thick-board", inches_64(384), inches_64(48));
    let thin = stock("thin", inches_64(131), inches_64(13));
    let splined = || vec![Setting::new(SPLINED, Value::Toggle(true))];
    let spliced = {
        let along_x = lying(plus(Axis::Y), plus(Axis::X)).unwrap_or_default();
        let parts = vec![
            part_at(
                1,
                "Left",
                &frame,
                inches_64(1152),
                along_x,
                Point3::default(),
            ),
            part_at(
                2,
                "Right",
                &frame,
                inches_64(1152),
                along_x,
                Point3::new(inches_64(1152), Length::ZERO, Length::ZERO),
            ),
        ];
        made_up::joined(kind, vec![frame.clone()], parts, Vec::new())
    };
    vec![
        refusal(
            "a rail into the middle of a stile",
            flat(kind, [&frame, &frame], [1152, 1536], 600, 0),
            // The rail's near side is 600/64 = 9 3/8 in from the stile's
            // bottom; its far side 24 - 12 3/8 = 11 5/8 in from the top.
            "Rail does not end level with the end of Stile: it stops 9 3/8\" short of it. A \
             miter needs a corner.",
        ),
        refusal(
            "a rail standing past the end of a stile",
            // The rail's far side is at 1344 + 192 = 1536/64 = 24 in, the
            // stile's top at 1408/64 = 22 in.
            flat(kind, [&frame, &frame], [1152, 1408], 1344, 0),
            "Rail does not end level with the end of Stile: it stands 2\" past it. A miter \
             needs a corner.",
        ),
        refusal(
            "a rail not level with the stile",
            flat(kind, [&frame, &frame], [1152, 1536], 1344, 8),
            "The faces of Rail and Stile are not level across the corner: they are 1/8\" out \
             on one side. A miter needs them level on both sides.",
        ),
        refusal(
            "a stile shorter than the rail is wide",
            flat(kind, [&wide, &frame], [1152, 192], -64, 0),
            "Stile is 1\" shorter than Rail is wide, so it does not reach the inside corner. \
             Make Stile longer.",
        ),
        refusal(
            "two rails end to end",
            spliced,
            "Left and Right meet end to end. A miter joins two ends at a square corner.",
        ),
        refusal(
            "a splined frame laid flat",
            flat_with(kind, [&frame, &frame], [1152, 1536], [1344, 0], splined()),
            "Rail and Stile make a frame laid flat. Kerf's spline runs across the boards' \
             thickness and would show on the face and the back of a flat frame. For a frame, cut \
             keys across the corner or a spline parallel to the frame's face, which Kerf does not \
             draw yet.",
        ),
        refusal(
            "a splined box corner of boards of two thicknesses",
            boxed_with(kind, [&thick, &board], [1280, 768], splined()),
            "Front is 3/4\" thick and Side 1/2\". Kerf draws a splined miter only for boards as \
             thick as each other, where the miter is at 45 degrees.",
        ),
        refusal(
            "a splined box corner of thin boards",
            boxed_with(kind, [&thin, &thin], [641, 449], splined()),
            "Front and Side are 13/64\" thick: too thin for a slot 1/8\" wide standing 1/8\" from \
             the inside corner.",
        ),
        refusal(
            "a spline slot too deep",
            boxed_with(
                kind,
                [&thick, &thick],
                [1280, 768],
                vec![
                    Setting::new(SPLINED, Value::Toggle(true)),
                    Setting::new(SLOT_DEPTH, Value::Length(inches_64(64))),
                ],
            ),
            "A slot 1\" deep, 1/8\" from the inside corner, comes out through the outside of \
             Front and Side, which are 3/4\" thick: make it shallower.",
        ),
    ]
}

/// The box corner of [`boxed_with`], turned for the chooser's picture,
/// whose camera stands at the world's +X and +Y and above: the front,
/// part 1, along X from the origin, its thickness along Y from the origin;
/// the side, part 2, along Y from the origin with its thickness along X
/// from the front's end. The corner is at the world's +X and -Y, so the
/// side's mitered face is turned to the camera, and the front's faces it.
fn to_the_view(
    kind: &Miter,
    board: &kerf_core::Stock,
    lengths: [i64; 2],
    settings: Vec<Setting>,
) -> Result<kerf_core::Document, String> {
    let along_x = lying(plus(Axis::Z), plus(Axis::X)).ok_or("no facing")?;
    let along_y = lying(plus(Axis::Z), plus(Axis::Y)).ok_or("no facing")?;
    let parts = vec![
        part_at(
            1,
            "Front",
            board,
            inches_64(lengths[0]),
            along_x,
            Point3::default(),
        ),
        part_at(
            2,
            "Side",
            board,
            inches_64(lengths[1]),
            along_y,
            Point3::new(inches_64(lengths[0]), Length::ZERO, Length::ZERO),
        ),
    ];
    made_up::joined(kind, vec![board.clone()], parts, settings)
}
