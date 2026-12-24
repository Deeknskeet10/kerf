// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The near-coincident sweep: fixed pairs whose touching faces are moved a
//! little either way.
//!
//! Each pair is two parts. A part is a box of stock, with box cuts if it
//! has any. Sizes are in grid steps of 1/64 in. The touching faces are a
//! list of faces of those boxes, each with the way it moves for a positive
//! offset. The offsets are the plan's: none, 1 to 4 float steps, and 1e-13
//! to 1e-3 mm, each way. The placements are the plan's too. Ten metres from
//! the origin there are eight offsets more, by the plan's amendment of
//! 2026-12-24: 1 to 4 float steps each way of the coordinate as it is after
//! the move. A step taken before the move is far smaller than a step of the
//! moved coordinate, and the move rounds it away.
//!
//! In the three joints, every cutter reaches 1 mm past the open faces of its
//! own stock, so the only faces that coincide are the ones that mate. In
//! the two "box minus a flush box" pairs the coincidence is the point.
//!
//! The bound is the plan's: the volume is within 2 x contact area x offset,
//! plus 1e-9 of the stock volume, of the volume with no offset, and the
//! mesh is sound. The volume with no offset is the exact one from
//! [`super::grid`], not a kernel's. For a metric offset, "offset" is the
//! number asked for; for float steps it is the furthest any face moved. With
//! no offset the class and the shell count must also be the reference's.

use kerf_geom::{Kernel, RigidMm, Solid, SolidMm};

use super::cuts::{cuboid, in_nm, past};
use super::grid::{GBox, Grid, Pairing};
use super::judge::{Class, Measured, inside_out_words, measure, moved_results_fed_on, within};
use super::{VOLUME_RULE, mm2, mm3};
use crate::common::rotation_about;
use crate::common::watchdog::Watchdog;

/// A box of stock and the boxes cut from it, in grid steps.
pub struct Part {
    pub stock: GBox,
    pub cuts: Vec<GBox>,
}

/// One touching face: a face of one box of one part.
pub struct Moving {
    /// 0 for the first part, 1 for the second.
    pub part: usize,
    /// 0 for the stock, `n` for cut `n`.
    pub leaf: usize,
    pub axis: usize,
    pub high: bool,
    /// The way the face moves for a positive offset: 1.0 up the axis, -1.0
    /// down it.
    pub direction: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Union,
    Difference,
    Intersection,
}

impl Op {
    pub const ALL: [Self; 3] = [Self::Union, Self::Difference, Self::Intersection];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Union => "union",
            Self::Difference => "difference",
            Self::Intersection => "intersection",
        }
    }
}

/// How the contact area of a pair is found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contact {
    /// The second part is a cutter inside the first: the area of the
    /// cutter's moving faces, which lie in faces of the stock.
    OpenFaces,
    /// The parts do not overlap: the area over which they touch.
    BetweenParts,
}

pub struct Pair {
    pub name: &'static str,
    pub about: &'static str,
    pub parts: [Part; 2],
    pub moving: Vec<Moving>,
    /// What a positive offset does, and a negative one.
    pub plus: &'static str,
    pub minus: &'static str,
    pub ops: Vec<Op>,
    pub contact: Contact,
    /// True if every cutter reaches 1 mm past the open faces of its stock.
    pub cutters_reach_past: bool,
}

const fn plain(min: [i64; 3], max: [i64; 3]) -> Part {
    Part {
        stock: GBox::new(min, max),
        cuts: Vec::new(),
    }
}

fn cut(stock: ([i64; 3], [i64; 3]), cuts: &[([i64; 3], [i64; 3])]) -> Part {
    Part {
        stock: GBox::new(stock.0, stock.1),
        cuts: cuts
            .iter()
            .map(|(min, max)| GBox::new(*min, *max))
            .collect(),
    }
}

const fn face(part: usize, leaf: usize, axis: usize, high: bool, direction: f64) -> Moving {
    Moving {
        part,
        leaf,
        axis,
        high,
        direction,
    }
}

const X: usize = 0;
const Y: usize = 1;
const Z: usize = 2;

/// The stock of the probe: 3 1/2 in wide, 1 1/2 in thick, 6 in long, in its
/// own frame. In grid steps of 1/64 in: 224 x 96 x 384.
const STOCK: ([i64; 3], [i64; 3]) = ([-112, -48, 0], [112, 48, 384]);

/// The fixed pairs of the plan. `tests/kernel_spike.rs` works their volumes
/// and contact areas by hand.
pub fn pairs() -> Vec<Pair> {
    let face_to_face = "the faces overlap";
    let gap = "there is a gap";
    vec![
        // A pocket 1 1/2 in wide, 1/2 in deep and 2 in long in the front
        // face. Its open side lies in that face.
        Pair {
            name: "pocket",
            about: "a box minus a flush box: a pocket whose open side lies in a face",
            parts: [
                plain(STOCK.0, STOCK.1),
                plain([-32, 16, 128], [64, 48, 256]),
            ],
            moving: vec![face(1, 0, Y, true, 1.0)],
            plus: "the cutter reaches past the face",
            minus: "the cutter stops short of the face",
            ops: vec![Op::Difference],
            contact: Contact::OpenFaces,
            cutters_reach_past: false,
        },
        // A half lap at the top end: the full width, half the thickness,
        // 3 1/2 in long. Flush with both sides, the front and the end.
        Pair {
            name: "end lap",
            about: "a box minus a flush box: a half lap, flush with four faces",
            parts: [
                plain(STOCK.0, STOCK.1),
                plain([-112, 0, 160], [112, 48, 384]),
            ],
            moving: vec![
                face(1, 0, X, false, -1.0),
                face(1, 0, X, true, 1.0),
                face(1, 0, Y, true, 1.0),
                face(1, 0, Z, true, 1.0),
            ],
            plus: "the cutter reaches past the faces",
            minus: "the cutter stops short of the faces",
            ops: vec![Op::Difference],
            contact: Contact::OpenFaces,
            cutters_reach_past: false,
        },
        // A second box of the same section, 4 in long, on the top end.
        Pair {
            name: "end to end",
            about: "two boxes of one section, end to end",
            parts: [
                plain(STOCK.0, STOCK.1),
                plain([-112, -48, 384], [112, 48, 640]),
            ],
            moving: vec![face(1, 0, Z, false, -1.0)],
            plus: face_to_face,
            minus: gap,
            ops: Op::ALL.to_vec(),
            contact: Contact::BetweenParts,
            cutters_reach_past: false,
        },
        // A box 3/4 in by 2 in, 2 1/2 in long, its end against the right
        // face of the first and inside that face.
        Pair {
            name: "butt",
            about: "a small box with its end against a face of a larger one",
            parts: [
                plain(STOCK.0, STOCK.1),
                plain([112, -24, 128], [272, 24, 256]),
            ],
            moving: vec![face(1, 0, X, false, -1.0)],
            plus: face_to_face,
            minus: gap,
            ops: Op::ALL.to_vec(),
            contact: Contact::BetweenParts,
            cutters_reach_past: false,
        },
        // Two boards 3/4 in thick and 3 1/2 in wide meet at a corner with
        // seven fingers of 1/2 in. The first runs along X and keeps fingers
        // 0, 2, 4 and 6; the second runs along Y and keeps 1, 3 and 5. The
        // fingers are stacked along Z, the width of both boards.
        Pair {
            name: "finger comb",
            about: "two boards meeting at a corner with seven interlocking fingers",
            parts: [
                cut(
                    ([0, 0, 0], [240, 48, 224]),
                    &[
                        ([0, 0, 32], [48, 48, 64]),
                        ([0, 0, 96], [48, 48, 128]),
                        ([0, 0, 160], [48, 48, 192]),
                    ],
                ),
                cut(
                    ([0, 0, 0], [48, 240, 224]),
                    &[
                        ([0, 0, 0], [48, 48, 32]),
                        ([0, 0, 64], [48, 48, 96]),
                        ([0, 0, 128], [48, 48, 160]),
                        ([0, 0, 192], [48, 48, 224]),
                    ],
                ),
            ],
            moving: vec![
                // The sides of the second board's fingers: the faces of its
                // slots across Z, at 32, 64, 96, 128, 160 and 192.
                face(1, 1, Z, true, -1.0),
                face(1, 2, Z, false, 1.0),
                face(1, 2, Z, true, -1.0),
                face(1, 3, Z, false, 1.0),
                face(1, 3, Z, true, -1.0),
                face(1, 4, Z, false, 1.0),
                // The bottoms of the first board's slots, against the inside
                // face of the second board's fingers.
                face(0, 1, X, true, -1.0),
                face(0, 2, X, true, -1.0),
                face(0, 3, X, true, -1.0),
                // The bottoms of the second board's slots, against the
                // inside face of the first board's fingers.
                face(1, 1, Y, true, -1.0),
                face(1, 2, Y, true, -1.0),
                face(1, 3, Y, true, -1.0),
                face(1, 4, Y, true, -1.0),
            ],
            plus: "the fit is tight: wood overlaps wood",
            minus: "the fit is loose: gaps",
            ops: Op::ALL.to_vec(),
            contact: Contact::BetweenParts,
            cutters_reach_past: true,
        },
        // Two boards of the probe's section spliced end to end with half
        // laps 3 1/2 in long. The first keeps its back half in the lap, the
        // second its front half. Together they are one straight board.
        Pair {
            name: "lap pair",
            about: "two boards spliced end to end with mating half laps",
            parts: [
                cut(STOCK, &[([-112, 0, 160], [112, 48, 384])]),
                cut(
                    ([-112, -48, 160], [112, 48, 544]),
                    &[([-112, -48, 160], [112, 0, 384])],
                ),
            ],
            moving: vec![
                // The cheeks, in the plane y = 0.
                face(1, 1, Y, true, -1.0),
                // The first board's shoulder, against the second's end.
                face(0, 1, Z, false, 1.0),
                // The second board's shoulder, against the first's end.
                face(1, 1, Z, true, -1.0),
            ],
            plus: "the fit is tight: wood overlaps wood",
            minus: "the fit is loose: gaps",
            ops: Op::ALL.to_vec(),
            contact: Contact::BetweenParts,
            cutters_reach_past: true,
        },
        // A blind mortise 1/2 in wide, 2 in long and 1 in deep in the right
        // edge of the probe's stock, and a rail 3 in wide with a tenon that
        // fills it, as assembled: cheeks, edges, end and shoulders all touch.
        Pair {
            name: "mortise and tenon",
            about: "a blind mortise and the tenon that fills it, as assembled",
            parts: [
                cut(STOCK, &[([48, -16, 128], [112, 16, 256])]),
                cut(
                    ([48, -48, 96], [368, 48, 288]),
                    &[
                        ([48, 16, 96], [112, 48, 288]),
                        ([48, -48, 96], [112, -16, 288]),
                        ([48, -48, 256], [112, 48, 288]),
                        ([48, -48, 96], [112, 48, 128]),
                    ],
                ),
            ],
            moving: vec![
                // The tenon's two cheeks and two edges.
                face(1, 1, Y, false, 1.0),
                face(1, 2, Y, true, -1.0),
                face(1, 3, Z, false, 1.0),
                face(1, 4, Z, true, -1.0),
                // The bottom of the mortise, against the tenon's end.
                face(0, 1, X, false, 1.0),
                // The shoulders, which all four cuts of the rail make.
                face(1, 1, X, true, -1.0),
                face(1, 2, X, true, -1.0),
                face(1, 3, X, true, -1.0),
                face(1, 4, X, true, -1.0),
            ],
            plus: "the fit is tight: wood overlaps wood",
            minus: "the fit is loose: gaps",
            ops: Op::ALL.to_vec(),
            contact: Contact::BetweenParts,
            cutters_reach_past: true,
        },
    ]
}

/// How far the touching faces are moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Offset {
    /// So many float steps of each face's own coordinate, as built.
    Steps(i32),
    /// So many float steps of each face's coordinate as it is after the
    /// placement has moved it. Only for a placement that moves and does
    /// not turn.
    StepsThere(i32),
    /// So many millimetres.
    Mm(f64),
}

impl Offset {
    pub fn label(self) -> String {
        match self {
            Self::Steps(0) => "0".to_owned(),
            Self::Steps(steps) => format!("{steps:+} steps"),
            Self::StepsThere(steps) => format!("{steps:+} steps there"),
            Self::Mm(mm) => format!("{mm:+.0e} mm"),
        }
    }

    pub fn is_none(self) -> bool {
        self == Self::Steps(0)
    }
}

/// The plan's offsets: "by 0, by 1 to 4 float steps, and by 1e-13 to 1e-3 mm
/// each way". From the largest negative one to the largest positive one.
pub fn offsets() -> Vec<Offset> {
    const DECADES: [f64; 11] = [
        1e-13, 1e-12, 1e-11, 1e-10, 1e-9, 1e-8, 1e-7, 1e-6, 1e-5, 1e-4, 1e-3,
    ];
    let mut offsets: Vec<Offset> = DECADES.iter().rev().map(|mm| Offset::Mm(-mm)).collect();
    offsets.extend((-4..=4).map(Offset::Steps));
    offsets.extend(DECADES.iter().map(|mm| Offset::Mm(*mm)));
    offsets
}

/// The plan's placements: as built, "10 m from the origin, after exact
/// quarter turns, and after a 37.123 degree turn".
pub fn placements() -> Vec<(&'static str, Option<RigidMm>)> {
    let turned = |rotation: [[f64; 3]; 3]| {
        Some(RigidMm {
            rotation,
            translation: [0.0; 3],
        })
    };
    vec![
        ("as built", None),
        // 3,600^2 + 4,800^2 + 8,000^2 = 12,960,000 + 23,040,000 + 64,000,000
        // = 100,000,000 = 10,000^2: exactly 10 m, and along no axis.
        (
            FAR,
            Some(RigidMm {
                translation: [3600.0, 4800.0, 8000.0],
                ..RigidMm::IDENTITY
            }),
        ),
        (
            "quarter turn about Z",
            turned([[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]),
        ),
        (
            "quarter turn about X",
            turned([[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]]),
        ),
        // The product of the two above, X first: (x, y, z) goes to (z, x, y).
        (
            "quarter turns about X, then Z",
            turned([[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]),
        ),
        (
            "turned 37.123 degrees about (1, 2, 3)",
            turned(rotation_about([1.0, 2.0, 3.0], 37.123)),
        ),
    ]
}

/// The eight offsets more for a placement that only moves: 1 to 4 float
/// steps each way of the moved coordinate.
pub fn offsets_there() -> Vec<Offset> {
    (-4..=4)
        .filter(|steps| *steps != 0)
        .map(Offset::StepsThere)
        .collect()
}

/// The offsets of one placement: the plan's, and for the placement ten
/// metres from the origin the eight of [`offsets_there`] as well.
pub fn offsets_at(placement: &str) -> Vec<Offset> {
    let mut all = offsets();
    if placement == FAR {
        all.extend(offsets_there());
    }
    all
}

/// The name of the placement ten metres from the origin.
pub const FAR: &str = "10 m away";

/// `steps` float steps from `value`: up if positive, down if negative.
pub fn stepped(value: f64, steps: i32) -> f64 {
    (0..steps.abs()).fold(value, |at, _| {
        if steps > 0 {
            at.next_up()
        } else {
            at.next_down()
        }
    })
}

impl Part {
    /// The part as an exact solid, in nanometres.
    fn solid(&self, cutters_reach_past: bool) -> Solid {
        let stock: Solid = cuboid(&in_nm(&self.stock)).into();
        if self.cuts.is_empty() {
            return stock;
        }
        let cutters = self.cuts.iter().map(|one| {
            let reaching = if cutters_reach_past {
                past(one, &self.stock)
            } else {
                in_nm(one)
            };
            cuboid(&reaching).into()
        });
        Solid::Difference(Box::new(stock), cutters.collect())
    }

    fn is_wood(&self, cell: &GBox) -> bool {
        self.stock.holds(cell) && !self.cuts.iter().any(|one| one.holds(cell))
    }
}

/// One coordinate of one box of a part's tree.
fn coordinate<'a>(tree: &'a mut SolidMm, moving: &Moving) -> &'a mut f64 {
    let leaf = if let SolidMm::Difference(stock, cuts) = tree {
        if moving.leaf == 0 {
            stock.as_mut()
        } else {
            &mut cuts[moving.leaf - 1]
        }
    } else {
        tree
    };
    let SolidMm::Cuboid { min, max } = leaf else {
        panic!("a part of the sweep is a box, or a box with box cuts");
    };
    if moving.high {
        &mut max[moving.axis]
    } else {
        &mut min[moving.axis]
    }
}

/// What the exact reference says a pair is, with no offset, under one
/// operation.
pub struct Exact {
    pub volume_mm3: f64,
    /// The shells, which do not turn on a pairing if `four_way` is zero.
    pub shells: usize,
    /// Unit segments of four-way edges in the solid. A test holds every
    /// pair to none, so that the count above is the only one a sound
    /// mesh can have.
    pub four_way: usize,
    pub contact_mm2: f64,
    pub stock_mm3: f64,
}

impl Pair {
    /// The pair with no offset, by whole-number arithmetic.
    pub fn exact(&self, op: Op) -> Exact {
        let [first, second] = &self.parts;
        let boxes = [first, second]
            .into_iter()
            .flat_map(|part| part.cuts.iter().chain([&part.stock]));
        let grid = Grid::through(boxes);
        let both = grid.fill(|cell| match op {
            Op::Union => first.is_wood(cell) || second.is_wood(cell),
            Op::Difference => first.is_wood(cell) && !second.is_wood(cell),
            Op::Intersection => first.is_wood(cell) && second.is_wood(cell),
        });
        Exact {
            volume_mm3: mm3(both.volume()),
            shells: both.shells(Pairing::AroundWood),
            four_way: both.four_way().len(),
            contact_mm2: mm2(self.contact_steps()),
            stock_mm3: mm3(first.stock.volume()),
        }
    }

    /// The contact area in square grid steps.
    pub fn contact_steps(&self) -> i64 {
        let [first, second] = &self.parts;
        match self.contact {
            Contact::OpenFaces => self
                .moving
                .iter()
                .map(|moving| {
                    let (u, v) = ((moving.axis + 1) % 3, (moving.axis + 2) % 3);
                    second.stock.size(u) * second.stock.size(v)
                })
                .sum(),
            Contact::BetweenParts => {
                let boxes = [first, second]
                    .into_iter()
                    .flat_map(|part| part.cuts.iter().chain([&part.stock]));
                let grid = Grid::through(boxes);
                grid.fill(|cell| first.is_wood(cell))
                    .contact_area(&grid.fill(|cell| second.is_wood(cell)))
            }
        }
    }

    /// The two parts of one row, each in its own frame with its touching
    /// faces moved; how far the faces really moved, in millimetres; and for
    /// each touching face its axis and its coordinate before and after.
    pub fn parts_offset(
        &self,
        offset: Offset,
        placement: Option<&RigidMm>,
    ) -> ([SolidMm; 2], f64, Vec<(usize, f64, f64)>) {
        let mut parts = [0, 1].map(|part| self.parts[part].solid(self.cutters_reach_past).to_mm());
        let mut furthest: f64 = 0.0;
        let mut faces = Vec::new();
        for moving in &self.moving {
            let value = coordinate(&mut parts[moving.part], moving);
            let before = *value;
            *value = match offset {
                Offset::Steps(steps) => stepped(
                    before,
                    if moving.direction > 0.0 {
                        steps
                    } else {
                        -steps
                    },
                ),
                Offset::Mm(mm) => before + moving.direction * mm,
                Offset::StepsThere(steps) => {
                    let shift = placement.map_or(0.0, |rigid| rigid.translation[moving.axis]);
                    let signed = if moving.direction > 0.0 {
                        steps
                    } else {
                        -steps
                    };
                    // The moved coordinate, stepped, and moved back. The
                    // two are whole numbers of the same float step and
                    // their difference is small, so the subtraction is
                    // exact, and moving it again gives the stepped
                    // coordinate bit for bit. A test checks that.
                    stepped(before + shift, signed) - shift
                }
            };
            furthest = furthest.max((*value - before).abs());
            faces.push((moving.axis, before, *value));
        }
        (parts, furthest, faces)
    }

    /// The tree for one row, and how far the faces really moved, in
    /// millimetres.
    pub fn tree(&self, op: Op, offset: Offset, placement: Option<&RigidMm>) -> (SolidMm, f64) {
        let (parts, furthest, _) = self.parts_offset(offset, placement);
        let [first, second] = parts.map(|part| match placement {
            Some(rigid) => SolidMm::Moved(Box::new(part), *rigid),
            None => part,
        });
        let tree = match op {
            Op::Union => SolidMm::Union(vec![first, second]),
            Op::Difference => SolidMm::Difference(Box::new(first), vec![second]),
            Op::Intersection => SolidMm::Intersection(vec![first, second]),
        };
        (tree, furthest)
    }
}

/// One row of the sweep: one pair, operation, placement and offset, on each
/// kernel.
pub struct Row {
    /// The row in words, as the watchdog and the lists name it.
    pub what: String,
    /// How many moved results in the row's tree feed another operation.
    pub fed_on: usize,
    pub pair: &'static str,
    pub op: Op,
    pub placement: &'static str,
    pub offset: Offset,
    /// The volume with no offset, from the exact reference.
    pub exact_mm3: f64,
    /// What the plan's bound allows the volume to differ by.
    pub bound_mm3: f64,
    pub measured: Vec<Measured>,
    /// For each kernel: nothing if the row is inside the bound, or why not.
    pub outside: Vec<Option<String>>,
}

/// Runs the whole sweep on `kernels`.
pub fn run(watchdog: &mut Watchdog, kernels: &[Box<dyn Kernel>]) -> Vec<Row> {
    let mut rows = Vec::new();
    for pair in pairs() {
        for op in &pair.ops {
            let exact = pair.exact(*op);
            for (placement, rigid) in placements() {
                for offset in offsets_at(placement) {
                    let (tree, furthest) = pair.tree(*op, offset, rigid.as_ref());
                    let moved_mm = match offset {
                        Offset::Steps(_) | Offset::StepsThere(_) => furthest,
                        Offset::Mm(mm) => mm.abs(),
                    };
                    let bound_mm3 =
                        2.0 * exact.contact_mm2 * moved_mm + VOLUME_RULE * exact.stock_mm3;
                    let what = format!(
                        "sweep: {}, {}, {placement}, offset {}",
                        pair.name,
                        op.name(),
                        offset.label()
                    );
                    let measured: Vec<Measured> = kernels
                        .iter()
                        .map(|kernel| measure(watchdog, kernel.as_ref(), &what, &tree))
                        .collect();
                    let outside = measured
                        .iter()
                        .map(|one| outside(one, &exact, offset, bound_mm3))
                        .collect();
                    rows.push(Row {
                        what,
                        fed_on: moved_results_fed_on(&tree),
                        pair: pair.name,
                        op: *op,
                        placement,
                        offset,
                        exact_mm3: exact.volume_mm3,
                        bound_mm3,
                        measured,
                        outside,
                    });
                }
            }
        }
    }
    rows
}

/// Why a result is outside the plan's bound, if it is.
pub fn outside(
    measured: &Measured,
    exact: &Exact,
    offset: Offset,
    bound_mm3: f64,
) -> Option<String> {
    if !measured.class.answered() {
        return Some(measured.brief());
    }
    if !measured.sound() {
        return Some(format!("mesh not sound ({})", measured.flags()));
    }
    if measured.inside_out() {
        return Some(inside_out_words(measured));
    }
    let off = measured.volume_mm3 - exact.volume_mm3;
    // A volume that is not a number is within nothing: outside.
    if !within(off.abs(), bound_mm3) {
        return Some(format!("volume off by {off:+.3e}, bound {bound_mm3:.3e}"));
    }
    if offset.is_none() {
        let class = if exact.volume_mm3 == 0.0 {
            Class::Empty
        } else {
            Class::Solid
        };
        if measured.class != class {
            return Some(format!(
                "{} where the reference is {}",
                measured.class.name(),
                class.name()
            ));
        }
        if measured.shells != exact.shells {
            return Some(format!(
                "{} shells where the reference has {}",
                measured.shells, exact.shells
            ));
        }
    }
    None
}

/// Where a kernel stops answering as if the faces were flush, for one pair
/// in one placement.
pub struct FlushEnds {
    pub pair: &'static str,
    pub op: Op,
    /// 1.0 if the offset was taken the positive way, -1.0 if the negative.
    pub sign: f64,
    pub placement: &'static str,
    /// The largest offset found at which the class and the shell count are
    /// still those of the row with no offset, and the smallest at which
    /// they are not, in millimetres. Nothing if the two ends of the search
    /// did not answer differently.
    pub between_mm: Option<(f64, f64)>,
    /// The largest coordinate of the two parts where they stand.
    pub largest_mm: f64,
}

/// The ends of the search of [`where_flush_ends`], in millimetres.
pub const FLUSH_SEARCH_MM: (f64, f64) = (1e-13, 1e-6);

/// Measures, for each pair as built and ten metres from the origin, the
/// offset below which `kernel` gives the class and the shell count it gives
/// with no offset.
///
/// The operation and the way are the ones in which an offset changes the
/// answer: for a cutter inside its stock, the difference with the cutter
/// drawn back from the face; for two parts side by side, the intersection
/// with the faces pushed into each other. The search halves the gap between
/// [`FLUSH_SEARCH_MM`]'s two ends forty times, on a scale of ratios.
pub fn where_flush_ends(watchdog: &mut Watchdog, kernel: &dyn Kernel) -> Vec<FlushEnds> {
    let mut found = Vec::new();
    for pair in pairs() {
        let (op, sign) = if pair.ops.len() == 1 {
            (Op::Difference, -1.0)
        } else {
            (Op::Intersection, 1.0)
        };
        for (placement, rigid) in placements().into_iter().take(2) {
            let mut answer = |mm: f64| {
                let offset = if mm == 0.0 {
                    Offset::Steps(0)
                } else {
                    Offset::Mm(sign * mm)
                };
                let what = format!(
                    "where flush ends: {}, {}, {placement}, offset {:e} mm",
                    pair.name,
                    op.name(),
                    sign * mm
                );
                let tree = pair.tree(op, offset, rigid.as_ref()).0;
                let measured = measure(watchdog, kernel, &what, &tree);
                (measured.class, measured.shells)
            };
            let flush = answer(0.0);
            let (mut low, mut high) = FLUSH_SEARCH_MM;
            let between_mm = if answer(low) == flush && answer(high) != flush {
                for _ in 0..40 {
                    let middle = (low * high).sqrt();
                    if answer(middle) == flush {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                Some((low, high))
            } else {
                None
            };
            // Each part alone, where it stands.
            let largest_mm = [0, 1]
                .into_iter()
                .filter_map(|part| {
                    let alone = pair.parts[part].solid(pair.cutters_reach_past).to_mm();
                    let placed = match &rigid {
                        Some(rigid) => SolidMm::Moved(Box::new(alone), *rigid),
                        None => alone,
                    };
                    let what = format!("where flush ends: {}, part {part}, {placement}", pair.name);
                    measure(watchdog, kernel, &what, &placed).mesh.bounds()
                })
                .flat_map(|(low, high)| low.into_iter().chain(high))
                .fold(0.0_f64, |most, value| most.max(value.abs()));
            found.push(FlushEnds {
                pair: pair.name,
                op,
                sign,
                placement,
                between_mm,
                largest_mm,
            });
        }
    }
    found
}
