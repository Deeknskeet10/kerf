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
//! for nothing Kerf cannot draw: Kerf does not draw splines yet (they are
//! milestone 4 joints), so the note says to plan splines or keys, or nails
//! for a picture frame. Where the two parts are not as wide as each other
//! the cut is not at 45 degrees, and the note says how to mark it by
//! lengths: each cut crosses its own part while it runs the other part's
//! width along it. A miter has nothing to set, and nothing holds it as it
//! is drawn: it comes apart at once.

use kerf_core::{Axis, Direction, Face, Joint, Length, Meeting, Point3};
use kerf_geom::{Cuboid, Extent, Prism, Solid};

use crate::boxes::{beyond, face, size};
use crate::made_up::{self, inches_64, lying, part_at, plus, stock};
use crate::{
    Case, Finding, Growth, JointKind, JointResult, Level, Param, PartCut, Piece, Refusal, Says,
    Site, Step, Values, says,
};

use super::{WHOLE, case, refusal};

/// The miter.
#[derive(Debug, Clone, Copy, Default)]
pub struct Miter;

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
        &[]
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        layout(site).map(|_| ())
    }

    fn resolve(&self, _site: &Site, _joint: &Joint) -> Values {
        Values::default()
    }

    fn check(&self, site: &Site, _values: &Values) -> Vec<Finding> {
        let (one, other) = (site.parts[0].part, site.parts[1].part);
        let mut bits = says![
            "Glue alone holds a miter poorly: the end grain of ",
            one,
            " meets the end grain of ",
            other,
            ", which takes almost no glue. Kerf does not draw splines yet: plan splines or \
             keys, or nails for a picture frame."
        ]
        .bits()
        .to_vec();
        // Where the two are not as wide across the corner the cut is not
        // at 45 degrees. Each cut crosses its own part while it runs the
        // other part's width along it, from the inside corner to the
        // outside: lengths a woodworker can mark without an angle.
        if let Ok(layout) = layout(site) {
            let mine = Length::from_nm((layout.outer.nm() - layout.inner.nm()).abs());
            let theirs = Length::from_nm((layout.far.nm() - layout.shoulder.nm()).abs());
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

    fn cut(&self, site: &Site, _values: &Values) -> Result<JointResult, Says> {
        let layout = layout(site)?;
        let fault = |_| says!["Kerf could not build the shape of the miter. Please report it."];
        let kept = layout.kept().map_err(fault)?;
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
        Ok(JointResult {
            cuts: [
                PartCut {
                    grows: vec![Growth {
                        face: Face::looking(layout.n),
                        by: size(layout.other, layout.n.axis),
                        keeps: vec![Piece {
                            label: "miter",
                            solid: kept.into(),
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
        })
    }

    fn cases(&self) -> Vec<Case> {
        cases(self)
    }

    fn refusals(&self) -> Vec<Refusal> {
        refusals(self)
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
    made_up::joined(kind, both(rail, stile), parts, Vec::new())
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
    made_up::joined(kind, both(front, side), parts, Vec::new())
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
    ]
}

/// The made-up joints of this kind that must not fit.
fn refusals(kind: &Miter) -> Vec<Refusal> {
    let frame = stock("frame", inches_64(192), inches_64(48));
    let wide = stock("wide-rail", inches_64(256), inches_64(48));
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
    ]
}
