// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One evaluation measured, and what the plan calls valid and agreeing.
//!
//! The rule is the plan's section 6A as amended on 2026-12-24. Against the
//! exact reference a result is clean if all of this holds:
//!
//! - the kernel answered, with a solid where the reference has wood and
//!   with nothing where it has none;
//! - the mesh is closed, consistently oriented and finite, and its volume
//!   is not negative;
//! - its volume is within 1e-9 of the stock's volume of the reference's;
//! - at every unit segment of a four-way edge of the reference it joins the
//!   four faces round the wood or round the air, and its number of shells
//!   is the reference's counted with those pairings;
//! - the centre of every cell of the reference is inside the mesh if the
//!   cell is wood and outside it if the cell is air;
//! - its area is within 1e-9, relative, of the exact area of the wood's
//!   surface.

use std::time::Instant;

use kerf_geom::{Kernel, KernelError, Mesh, RigidMm, Solid, SolidMm, check_mesh};

use super::cuts::{CUTS, Form, Sequence, Shape, cuboid, in_nm};
use super::dice::{Dice, Hash};
use super::grid::{Filled, FourWay, GBox, Grid, Pairing};
use super::surface::{Shown, Winding, area, moved_back, pairings_shown};
use super::{AREA_RULE, GRID_NM, SEED, VOLUME_RULE, mm2, mm3};
use crate::common::boolmesh::HAND_BACK_FAILED;
use crate::common::watchdog::Watchdog;
use crate::common::{evaluate_watched, rotation_about};

/// What a kernel came back with: a mesh with triangles, a mesh with none,
/// an error, a panic that the adapter caught, or an adapter that could not
/// hand a moved result back to its library for the next operation. A hang
/// ends the process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Solid,
    Empty,
    Error,
    Panic,
    /// No boolean failed: see [`HAND_BACK_FAILED`]. Counted on its own.
    HandBack,
}

impl Class {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Empty => "empty",
            Self::Error => "ERROR",
            Self::Panic => "PANIC",
            Self::HandBack => "HAND-BACK",
        }
    }

    pub const fn answered(self) -> bool {
        matches!(self, Self::Solid | Self::Empty)
    }
}

/// One evaluation by one kernel, measured.
#[derive(Clone, Debug)]
pub struct Measured {
    pub class: Class,
    pub closed: bool,
    pub oriented: bool,
    pub finite: bool,
    pub shells: usize,
    pub zero_area: usize,
    pub triangles: usize,
    pub volume_mm3: f64,
    /// How far rounding can have moved the volume sum: see [`sum_rounding`].
    pub rounding_mm3: f64,
    /// The area of the mesh: see [`area`].
    pub area_mm2: f64,
    /// What an error or a panic said.
    pub message: Option<String>,
    pub seconds: f64,
    /// A hash of every bit of the mesh: each coordinate and each index.
    pub bits: u64,
    /// The mesh itself. Empty if there was no answer.
    pub mesh: Mesh,
}

impl Measured {
    /// The plan's "closed, consistently oriented, finite".
    pub const fn sound(&self) -> bool {
        self.closed && self.oriented && self.finite
    }

    /// A solid whose volume is negative: closed and consistently oriented,
    /// with its triangles facing inwards. The plan's three flags do not
    /// see this; only the sign does.
    pub fn inside_out(&self) -> bool {
        self.class == Class::Solid && self.volume_mm3 < 0.0
    }

    /// For an inside-out result: whether the volume is further below zero
    /// than rounding can have moved the sum. If it is not, the sign says
    /// nothing dependable about which way the triangles face.
    pub fn beyond_rounding(&self) -> bool {
        -self.volume_mm3 > self.rounding_mm3
    }

    /// "C" closed, "O" consistently oriented, "F" finite; a dash for a flag
    /// that is not set.
    pub fn flags(&self) -> String {
        [(self.closed, 'C'), (self.oriented, 'O'), (self.finite, 'F')]
            .iter()
            .map(|(set, letter)| if *set { *letter } else { '-' })
            .collect()
    }

    /// Class, flags, shells and volume in a few words.
    pub fn brief(&self) -> String {
        match &self.message {
            Some(message) => format!("{}: {message}", self.class.name()),
            None => format!(
                "{} {} shells {} volume {:.9}",
                self.class.name(),
                self.flags(),
                self.shells,
                self.volume_mm3
            ),
        }
    }
}

/// A mesh measured as a kernel's answer would be. For the tests of the
/// judge, which plant faults in meshes.
pub fn measured_mesh(mesh: Mesh) -> Measured {
    let class = if mesh.is_empty() {
        Class::Empty
    } else {
        Class::Solid
    };
    measured(class, mesh, None, 0.0)
}

fn measured(class: Class, mesh: Mesh, message: Option<String>, seconds: f64) -> Measured {
    let report = check_mesh(&mesh);
    let mut bits = Hash::new();
    mesh.positions
        .iter()
        .flatten()
        .for_each(|value| bits.bits(value.to_bits()));
    mesh.triangles
        .iter()
        .flatten()
        .for_each(|index| bits.bits(u64::from(*index)));
    Measured {
        class,
        closed: report.closed,
        oriented: report.consistently_oriented,
        finite: report.finite,
        shells: report.bodies,
        zero_area: report.zero_area_triangles,
        triangles: mesh.triangles.len(),
        volume_mm3: report.volume_mm3,
        rounding_mm3: sum_rounding(&mesh),
        area_mm2: area(&mesh),
        message,
        seconds,
        bits: bits.finish(),
        mesh,
    }
}

/// Evaluates `solid` with `kernel` under the watchdog and measures the
/// result. `what` names the case for the message of a hang.
pub fn measure(
    watchdog: &mut Watchdog,
    kernel: &dyn Kernel,
    what: &str,
    solid: &SolidMm,
) -> Measured {
    let start = Instant::now();
    let result = evaluate_watched(watchdog, kernel, what, solid);
    let seconds = start.elapsed().as_secs_f64();
    let (class, mesh, message) = match result {
        Ok(mesh) if mesh.is_empty() => (Class::Empty, mesh, None),
        Ok(mesh) => (Class::Solid, mesh, None),
        Err(error @ KernelError::Library { .. }) if handed_back(&error) => {
            (Class::HandBack, Mesh::default(), Some(error.to_string()))
        }
        Err(error @ KernelError::Panicked { .. }) => {
            (Class::Panic, Mesh::default(), Some(error.to_string()))
        }
        Err(error) => (Class::Error, Mesh::default(), Some(error.to_string())),
    };
    measured(class, mesh, message, seconds)
}

/// What the exact reference says a solid is: a solid made of boxes on the
/// grid of 1/64 in, by whole-number arithmetic.
pub struct Reference {
    pub volume_mm3: f64,
    /// The area of the wood's surface.
    pub area_mm2: f64,
    /// The shells with every four-way edge paired round the wood, and with
    /// every one paired round the air. A sound mesh of the solid may have
    /// either number or one between: nothing is judged by these two. They
    /// are equal if the solid has no four-way edge.
    pub shells_around_wood: usize,
    pub shells_around_air: usize,
    /// Every unit segment of every four-way edge.
    pub four_way: Vec<FourWay>,
    /// The cells, for counting shells with a mesh's own pairings.
    pub filled: Filled,
    /// The planes of the grid in millimetres.
    planes_mm: [Vec<f64>; 3],
    /// The centre of every cell, in millimetres, and whether it is wood.
    cells: Vec<([f64; 3], bool)>,
}

impl Reference {
    /// The reference for cells filled on a grid whose unit is the grid step
    /// of 1/64 in.
    pub fn of(filled: Filled) -> Self {
        let four_way = filled.four_way();
        // The same sum as `Solid::to_mm` makes of a length in nanometres.
        let planes_mm = [0, 1, 2].map(|axis| {
            filled.planes()[axis]
                .iter()
                .map(|plane| (plane * GRID_NM) as f64 / 1e6)
                .collect()
        });
        let cells = filled
            .sized_cells()
            .map(|(cell, wood)| {
                let centre = [0, 1, 2]
                    .map(|axis| ((cell.min[axis] + cell.max[axis]) * GRID_NM) as f64 / 2e6);
                (centre, wood)
            })
            .collect();
        let shells_around_wood = filled.shells_as(&vec![Pairing::AroundWood; four_way.len()]);
        // With no four-way edge there is nothing to pair, and one count.
        let shells_around_air = if four_way.is_empty() {
            shells_around_wood
        } else {
            filled.shells_as(&vec![Pairing::AroundAir; four_way.len()])
        };
        Self {
            volume_mm3: mm3(filled.volume()),
            area_mm2: mm2(filled.area()),
            shells_around_wood,
            shells_around_air,
            four_way,
            filled,
            planes_mm,
            cells,
        }
    }

    /// What is left of `stock` after `cuts`, all in grid steps.
    pub fn after(stock: &GBox, cuts: &[GBox]) -> Self {
        let grid = Grid::through(cuts.iter().chain([stock]));
        Self::of(grid.fill(|cell| stock.holds(cell) && !cuts.iter().any(|cut| cut.holds(cell))))
    }

    pub fn class(&self) -> Class {
        if self.volume_mm3 == 0.0 {
            Class::Empty
        } else {
            Class::Solid
        }
    }

    /// True if the two pairings give different counts.
    pub const fn turns_on_an_edge(&self) -> bool {
        self.shells_around_wood != self.shells_around_air
    }

    /// How many cells the grid has.
    pub const fn cells(&self) -> usize {
        self.cells.len()
    }
}

/// The reference for a sequence of box cuts: the solid after each cut.
pub fn reference(sequence: &Sequence) -> Vec<Reference> {
    let boxes: Vec<_> = sequence
        .cuts
        .iter()
        .map(|cut| cut.grid.expect("the reference is for box cuts"))
        .collect();
    let grid = Grid::through(boxes.iter().chain([&sequence.stock]));
    (1..=boxes.len())
        .map(|cuts| {
            Reference::of(grid.fill(|cell| {
                sequence.stock.holds(cell) && !boxes[..cuts].iter().any(|cut| cut.holds(cell))
            }))
        })
        .collect()
}

/// The stock volume of a sequence in cubic millimetres.
pub fn stock_mm3(sequence: &Sequence) -> f64 {
    mm3(sequence.stock.volume())
}

/// What is wrong with a result, against the reference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Faults {
    /// The adapter could not hand a moved result back to its library. No
    /// boolean failed, so this is not an error of the kernel's.
    pub hand_back: bool,
    /// An error or a panic.
    pub no_answer: bool,
    /// Solid where the reference is empty, or the other way round.
    pub class: bool,
    /// Not closed, not consistently oriented, or not finite.
    pub unsound: bool,
    /// A solid with a negative volume.
    pub inside_out: bool,
    /// A volume further from the reference's than the rule allows.
    pub volume: bool,
    /// At a four-way segment the mesh joins the faces neither round the
    /// wood nor round the air.
    pub pairing: bool,
    /// Another number of shells than the reference has with the mesh's own
    /// pairings. Not judged if `pairing` is set: there is then no count to
    /// hold the mesh to.
    pub shells: bool,
    /// The centre of a cell is on the wrong side of the mesh, or so near it
    /// that the side cannot be told.
    pub position: bool,
    /// An area further from the exact one than the rule allows.
    pub area: bool,
}

impl Faults {
    pub const fn clean(&self) -> bool {
        !(self.hand_back
            || self.no_answer
            || self.class
            || self.unsound
            || self.inside_out
            || self.volume
            || self.pairing
            || self.shells
            || self.position
            || self.area)
    }
}

/// One result judged against the reference: the faults, and the numbers
/// behind the ones that are read from the mesh.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Judged {
    pub faults: Faults,
    /// At how many four-way segments the mesh joins the faces round the
    /// wood, round the air, both ways, with a sheet straight through, and
    /// not at all, in that order.
    pub shown: [usize; 5],
    /// The reference's shells with the mesh's own pairings. Nothing if the
    /// mesh shows neither pairing somewhere, or gave no answer.
    pub shells_expected: Option<usize>,
    /// Cells whose centre is on the wrong side, of how many, and the first.
    pub cells_wrong: usize,
    pub cells: usize,
    pub first_wrong: Option<String>,
}

impl Judged {
    pub const fn clean(&self) -> bool {
        self.faults.clean()
    }

    /// True if the mesh pairs every four-way segment round the wood, and
    /// there is one.
    pub const fn all_around_wood(&self) -> bool {
        self.shown[0] > 0 && self.shown[1] + self.shown[2] + self.shown[3] + self.shown[4] == 0
    }

    /// The same, round the air.
    pub const fn all_around_air(&self) -> bool {
        self.shown[1] > 0 && self.shown[0] + self.shown[2] + self.shown[3] + self.shown[4] == 0
    }
}

/// The part of the rule that needs only numbers: an answer of the right
/// class, a sound mesh, a volume that is not negative and is within the
/// rule of `volume_mm3`.
pub fn by_the_numbers(
    measured: &Measured,
    class: Class,
    volume_mm3: f64,
    stock_mm3: f64,
) -> Faults {
    if measured.class == Class::HandBack {
        return Faults {
            hand_back: true,
            ..Faults::default()
        };
    }
    if !measured.class.answered() {
        return Faults {
            no_answer: true,
            ..Faults::default()
        };
    }
    let off = (measured.volume_mm3 - volume_mm3).abs();
    Faults {
        class: measured.class != class,
        unsound: !measured.sound(),
        inside_out: measured.inside_out(),
        // A volume that is not a number is within nothing: a fault.
        volume: !within(off, VOLUME_RULE * stock_mm3),
        ..Faults::default()
    }
}

/// Judges one result against the reference by the whole rule. `placement`
/// is where the tree put the part, if it moved it: the mesh is moved back
/// before it is read, because the reference is in the part's own frame.
pub fn against_reference(
    measured: &Measured,
    reference: &Reference,
    stock_mm3: f64,
    placement: Option<&RigidMm>,
) -> Judged {
    let mut judged = Judged {
        faults: by_the_numbers(measured, reference.class(), reference.volume_mm3, stock_mm3),
        ..Judged::default()
    };
    if !measured.class.answered() {
        return judged;
    }
    let back;
    let mesh = match placement {
        Some(rigid) => {
            back = moved_back(&measured.mesh, rigid);
            &back
        }
        None => &measured.mesh,
    };

    // The shells, with the pairing the mesh itself shows at each four-way
    // segment. With no such segment there is one count and nothing to read.
    let shown = pairings_shown(mesh, &reference.planes_mm, &reference.four_way);
    let mut pairings = Vec::with_capacity(shown.len());
    for one in &shown {
        let which = match one {
            Shown::Joined(Pairing::AroundWood) => 0,
            Shown::Joined(Pairing::AroundAir) => 1,
            Shown::Joined(Pairing::Both) => 2,
            Shown::StraightThrough => 3,
            Shown::NotJoined => 4,
        };
        judged.shown[which] += 1;
        if let Shown::Joined(pairing) = one {
            pairings.push(*pairing);
        }
    }
    if pairings.len() == shown.len() {
        let expected = if shown.is_empty() {
            reference.shells_around_wood
        } else {
            reference.filled.shells_as(&pairings)
        };
        judged.shells_expected = Some(expected);
        judged.faults.shells = measured.shells != expected;
    } else {
        judged.faults.pairing = true;
    }

    // Where the wood is.
    let winding = Winding::of(mesh);
    judged.cells = reference.cells.len();
    for (centre, wood) in &reference.cells {
        let round = winding.round(*centre);
        if round == Some(i32::from(*wood)) {
            continue;
        }
        judged.cells_wrong += 1;
        if judged.first_wrong.is_none() {
            let found = round.map_or_else(
                || "is too near the mesh to tell".to_owned(),
                |times| format!("has the mesh round it {times} times"),
            );
            judged.first_wrong = Some(format!(
                "({:.6}, {:.6}, {:.6}) mm is {} and {found}",
                centre[0],
                centre[1],
                centre[2],
                if *wood { "wood" } else { "air" }
            ));
        }
    }
    judged.faults.position = judged.cells_wrong > 0;

    // An area that is not a number is within nothing: a fault.
    let off = (measured.area_mm2 - reference.area_mm2).abs();
    judged.faults.area = !within(off, AREA_RULE * reference.area_mm2);
    judged
}

/// The faults in words, with the numbers.
pub fn describe(judged: &Judged, measured: &Measured, reference: &Reference) -> String {
    let faults = &judged.faults;
    let mut parts = Vec::new();
    if faults.hand_back || faults.no_answer {
        parts.push(measured.brief());
    }
    if faults.class {
        parts.push(format!(
            "{} where the reference is {}",
            measured.class.name(),
            reference.class().name()
        ));
    }
    if faults.unsound {
        parts.push(format!("mesh not sound ({})", measured.flags()));
    }
    if faults.inside_out {
        parts.push(inside_out_words(measured));
    }
    if faults.volume {
        parts.push(format!(
            "volume {:.9} where the reference has {:.9} ({:+.3e})",
            measured.volume_mm3,
            reference.volume_mm3,
            measured.volume_mm3 - reference.volume_mm3
        ));
    }
    let [wood, air, both, through, apart] = judged.shown;
    if faults.pairing {
        parts.push(format!(
            "neither pairing at a four-way edge: of {} unit segments, a sheet runs straight through at {through} and the faces are not joined two and two at {apart}",
            reference.four_way.len()
        ));
    }
    if faults.shells {
        let expected = judged.shells_expected.unwrap_or(0);
        parts.push(if reference.four_way.is_empty() {
            format!(
                "{} shells where the reference has {expected}",
                measured.shells
            )
        } else {
            format!(
                "{} shells where the reference has {expected} with the mesh's own pairings (round the wood at {wood} unit segments, round the air at {air}, both at {both}; all round the wood gives {}, all round the air {})",
                measured.shells, reference.shells_around_wood, reference.shells_around_air
            )
        });
    }
    if faults.position {
        parts.push(format!(
            "the wood is not where the reference has it: {} of {} cell centres are on the wrong side, the first: {}",
            judged.cells_wrong,
            judged.cells,
            judged.first_wrong.as_deref().unwrap_or("none")
        ));
    }
    if faults.area {
        parts.push(format!(
            "area {:.9} where the reference has {:.9} ({:+.3e} of it)",
            measured.area_mm2,
            reference.area_mm2,
            (measured.area_mm2 - reference.area_mm2) / reference.area_mm2
        ));
    }
    parts.join("; ")
}

/// The plan's "agree", for two results of the same solid where there is no
/// reference: the same class with no panic, error or failed hand-back, both
/// meshes sound with equal shell counts, and volumes within the rule of
/// each other. Gives the reason if they do not.
pub fn disagreement(one: &Measured, other: &Measured, stock_mm3: f64) -> Option<String> {
    let reason = if let Some(reason) = no_agreement_yet(one, other) {
        reason
    } else if one.shells != other.shells {
        "shell counts differ"
    } else if volumes_differ(one, other, stock_mm3) {
        "volumes differ"
    } else {
        return None;
    };
    Some(format!("{reason}: {} | {}", one.brief(), other.brief()))
}

/// The plan's "agree" where there is an exact reference (corpus 1 and
/// corpus 3): as [`disagreement`], but in place of equal shell counts, each
/// mesh's count is the reference's with that mesh's own pairings.
pub fn disagreement_by_reference(
    one: (&Measured, &Judged),
    other: (&Measured, &Judged),
    stock_mm3: f64,
) -> Option<String> {
    let off = |judged: &Judged| judged.faults.pairing || judged.faults.shells;
    let reason = if let Some(reason) = no_agreement_yet(one.0, other.0) {
        reason
    } else if off(one.1) || off(other.1) {
        "a shell count is not the reference's with that mesh's own pairings"
    } else if volumes_differ(one.0, other.0, stock_mm3) {
        "volumes differ"
    } else {
        return None;
    };
    Some(format!("{reason}: {} | {}", one.0.brief(), other.0.brief()))
}

fn no_agreement_yet(one: &Measured, other: &Measured) -> Option<&'static str> {
    if one.class == Class::HandBack || other.class == Class::HandBack {
        Some("a result could not be handed back to its library")
    } else if !one.class.answered() || !other.class.answered() {
        Some("one gave no answer")
    } else if one.class != other.class {
        Some("one solid, one empty")
    } else if !one.sound() || !other.sound() {
        Some("a mesh is not sound")
    } else if one.inside_out() || other.inside_out() {
        Some("a solid has a negative volume")
    } else {
        None
    }
}

fn volumes_differ(one: &Measured, other: &Measured, stock_mm3: f64) -> bool {
    !within(
        (one.volume_mm3 - other.volume_mm3).abs(),
        VOLUME_RULE * stock_mm3,
    )
}

/// Points tested against the cutters as drawn: see [`points_by_the_cutters`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Points {
    /// Points whose side whole-number arithmetic decides, and how many of
    /// them the mesh has on the wrong side.
    pub tried: u64,
    pub wrong: u64,
    pub first_wrong: Option<String>,
    /// Points within a nanometre of a face of the stock or of a cutter,
    /// which decide nothing.
    pub skipped: u64,
}

fn cross_2(from: [i64; 2], to: [i64; 2], point: [i64; 2]) -> i128 {
    let d = |a: i64, b: i64| i128::from(a) - i128::from(b);
    d(to[0], from[0]) * d(point[1], from[1]) - d(to[1], from[1]) * d(point[0], from[0])
}

/// Whether a point in whole nanometres is inside a box or a prism given in
/// whole nanometres, by whole-number arithmetic. Nothing if the point is in
/// the plane of a face, or within a nanometre of the plane of a slanted
/// one: the kernel is handed the shape in floats, whose faces are not
/// exactly these, so such a point decides nothing.
pub fn inside_shape(shape: &Shape, point: [i64; 3]) -> Option<bool> {
    let between = |low: i64, at: i64, high: i64| {
        if at == low || at == high {
            None
        } else {
            Some(low < at && at < high)
        }
    };
    match shape {
        Shape::Box(one) => {
            let mut inside = true;
            for (axis, at) in point.iter().enumerate() {
                inside &= between(one.min[axis], *at, one.max[axis])?;
            }
            Some(inside)
        }
        Shape::Prism {
            axis,
            outline,
            from,
            to,
        } => {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let mut inside = between(*from, point[*axis], *to)?;
            let count = outline.len();
            // Which way the outline turns: its corners are convex.
            let turn: i128 = (0..count)
                .map(|i| {
                    cross_2(
                        outline[i],
                        outline[(i + 1) % count],
                        outline[(i + 2) % count],
                    )
                })
                .sum();
            for i in 0..count {
                let (a, b) = (outline[i], outline[(i + 1) % count]);
                let side = cross_2(a, b, [point[u], point[v]]);
                // `side` is the distance from the edge's line times the
                // edge's length, which is no more than the sum of its two
                // parts: at most that sum means within a nanometre or less.
                let reach = i128::from((b[0] - a[0]).abs()) + i128::from((b[1] - a[1]).abs());
                if side.abs() <= reach {
                    return None;
                }
                inside &= (side > 0) == (turn > 0);
            }
            Some(inside)
        }
    }
}

fn shape_corners(shape: &Shape) -> Vec<[i64; 3]> {
    match shape {
        Shape::Box(one) => (0..8)
            .map(|bits| {
                [0, 1, 2].map(|axis| {
                    if (bits >> axis) & 1 == 1 {
                        one.max[axis]
                    } else {
                        one.min[axis]
                    }
                })
            })
            .collect(),
        Shape::Prism {
            axis,
            outline,
            from,
            to,
        } => {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            outline
                .iter()
                .flat_map(|corner| {
                    [*from, *to].map(|along| {
                        let mut at = [0; 3];
                        at[u] = corner[0];
                        at[v] = corner[1];
                        at[*axis] = along;
                        at
                    })
                })
                .collect()
        }
    }
}

/// How far from a corner the points of [`points_by_the_cutters`] are, along
/// each axis, in nanometres: about a tenth of a millimetre, and about a
/// micrometre. Odd numbers that share nothing with the grid.
const POINT_OFFSETS_NM: [[i64; 3]; 2] = [[73_111, 119_317, 97_739], [731, 1_193, 977]];

/// Tests each of `meshes` at points whose side is known without any mesh:
/// for corpus 2, which has no exact reference.
///
/// The points are the eight octants round every corner of the stock, of
/// every cutter of the state as drawn, and of every mesh given, at two
/// distances. A corner of a mesh is rounded to the whole nanometre first.
/// Whether a point is wood is decided by [`inside_shape`] on the stock and
/// on each cutter: whole-number arithmetic on the boxes and prisms of the
/// tree, never `kerf_geom::prism_mesh`. A point is wood if the mesh winds
/// round it once and air if not at all.
pub fn points_by_the_cutters(
    sequence: &Sequence,
    form: Form,
    cuts: usize,
    meshes: &[&Mesh],
) -> Vec<Points> {
    let stock = Shape::Box(in_nm(&sequence.stock));
    let mut centres = shape_corners(&stock);
    for cut in &sequence.cuts[..cuts] {
        centres.extend(shape_corners(cut.shape(form)));
    }
    for mesh in meshes {
        for index in mesh.triangles.iter().flatten() {
            let Some(at) = mesh.positions.get(*index as usize) else {
                continue;
            };
            if at.iter().all(|value| value.abs() < 1e9) {
                centres.push(at.map(|value| (value * 1e6).round() as i64));
            }
        }
    }
    centres.sort_unstable();
    centres.dedup();

    let windings: Vec<Winding> = meshes.iter().map(|mesh| Winding::of(mesh)).collect();
    let mut points = vec![Points::default(); meshes.len()];
    for centre in &centres {
        for offset in &POINT_OFFSETS_NM {
            for octant in 0..8 {
                let point = [0, 1, 2].map(|axis| {
                    if (octant >> axis) & 1 == 1 {
                        centre[axis] + offset[axis]
                    } else {
                        centre[axis] - offset[axis]
                    }
                });
                let wood = inside_shape(&stock, point).and_then(|in_stock| {
                    let mut wood = in_stock;
                    for cut in &sequence.cuts[..cuts] {
                        wood &= !inside_shape(cut.shape(form), point)?;
                    }
                    Some(wood)
                });
                let Some(wood) = wood else {
                    points.iter_mut().for_each(|one| one.skipped += 1);
                    continue;
                };
                let at = point.map(|nm| nm as f64 / 1e6);
                for (one, winding) in points.iter_mut().zip(&windings) {
                    one.tried += 1;
                    let round = winding.round(at);
                    if round == Some(i32::from(wood)) {
                        continue;
                    }
                    one.wrong += 1;
                    if one.first_wrong.is_none() {
                        let found = round.map_or_else(
                            || "is too near the mesh to tell".to_owned(),
                            |times| format!("has the mesh round it {times} times"),
                        );
                        one.first_wrong = Some(format!(
                            "{point:?} nm is {} by the cutters and {found}",
                            if wood { "wood" } else { "air" }
                        ));
                    }
                }
            }
        }
    }
    points
}

/// The same cuts made one at a time: each difference is taken from the
/// result of the one before.
pub fn one_at_a_time(sequence: &Sequence, form: Form, order: &[usize]) -> Solid {
    order.iter().fold(
        cuboid(&in_nm(&sequence.stock)).into(),
        |so_far: Solid, cut| {
            Solid::Difference(
                Box::new(so_far),
                vec![sequence.cuts[*cut].shape(form).solid()],
            )
        },
    )
}

/// The same cuts removed as one difference, in the order given.
pub fn all_at_once(sequence: &Sequence, form: Form, order: &[usize]) -> Solid {
    Solid::Difference(
        Box::new(cuboid(&in_nm(&sequence.stock)).into()),
        order
            .iter()
            .map(|cut| sequence.cuts[*cut].shape(form).solid())
            .collect(),
    )
}

/// The cuts of a sequence in a drawn order. The order depends on the seed
/// and the sequence, and on nothing else.
pub fn shuffled_order(sequence: &Sequence) -> Vec<usize> {
    let mut order: Vec<usize> = (0..CUTS).collect();
    // A stream of its own, so that it does not follow the cuts' draws.
    Dice::for_sequence(SEED, sequence.corpus + 100, sequence.index).shuffle(&mut order);
    order
}

/// Where a part might stand in a project: moved only, or turned and moved.
/// The turn is 37.123 degrees about the axis (1, 2, 3).
pub fn placements() -> [(&'static str, RigidMm); 2] {
    let translation = [1234.5, -987.25, 456.125];
    [
        (
            "moved",
            RigidMm {
                translation,
                ..RigidMm::IDENTITY
            },
        ),
        (
            "turned and moved",
            RigidMm {
                rotation: rotation_about([1.0, 2.0, 3.0], 37.123),
                translation,
            },
        ),
    ]
}

/// The tree with every box and prism moved on its own, so that the kernel
/// does its work in world coordinates.
pub fn placed_piece_by_piece(tree: &SolidMm, rigid: &RigidMm) -> SolidMm {
    let all = |solids: &[SolidMm]| {
        solids
            .iter()
            .map(|solid| placed_piece_by_piece(solid, rigid))
            .collect()
    };
    match tree {
        SolidMm::Cuboid { .. } | SolidMm::Prism { .. } | SolidMm::Moved(..) => {
            SolidMm::Moved(Box::new(tree.clone()), *rigid)
        }
        SolidMm::Union(solids) => SolidMm::Union(all(solids)),
        SolidMm::Difference(from, cuts) => {
            SolidMm::Difference(Box::new(placed_piece_by_piece(from, rigid)), all(cuts))
        }
        SolidMm::Intersection(solids) => SolidMm::Intersection(all(solids)),
    }
}

/// The tree evaluated where it was built and moved afterwards, as a part is
/// in its own frame.
pub fn placed_whole(tree: &SolidMm, rigid: &RigidMm) -> SolidMm {
    SolidMm::Moved(Box::new(tree.clone()), *rigid)
}

/// True if a difference is no larger than what is allowed. A difference
/// that is not a number is within nothing.
pub fn within(difference: f64, allowed: f64) -> bool {
    difference <= allowed
}

/// True if `error` is an adapter saying that it could not hand a moved
/// result back to its library.
fn handed_back(error: &KernelError) -> bool {
    matches!(error, KernelError::Library { message, .. } if message.starts_with(HAND_BACK_FAILED))
}

/// An inside-out result in words, with the sign and what rounding allows.
pub fn inside_out_words(measured: &Measured) -> String {
    format!(
        "a solid with a negative volume, {:+.3e} mm3 in {} shells, which is {} what rounding can do to the sum ({:.1e})",
        measured.volume_mm3,
        measured.shells,
        if measured.beyond_rounding() {
            "more than"
        } else {
            "within"
        },
        measured.rounding_mm3
    )
}

/// How far rounding can have moved the volume that `check_mesh` sums, in
/// cubic millimetres: an allowance, generous and not a proof.
///
/// The volume is a sum over the triangles of `a . (b x c) / 6`, with `a`,
/// `b` and `c` the corners measured from one corner of the mesh. Each term
/// is three subtractions, nine products and five sums, each off by at most
/// half a float step of its result, and no partial result is larger than
/// `|a| |b| |c|`; adding `n` terms brings `n` more roundings of a partial
/// sum. So the allowance is `(16 + n)` float steps of the sum of
/// `|a| |b| |c| / 6` over the triangles.
pub fn sum_rounding(mesh: &kerf_geom::Mesh) -> f64 {
    let corner = |index: u32| mesh.positions.get(index as usize).copied();
    let Some(reference) = mesh
        .triangles
        .first()
        .and_then(|triangle| corner(triangle[0]))
    else {
        return 0.0;
    };
    let length = |at: [f64; 3]| {
        (0..3)
            .map(|axis| (at[axis] - reference[axis]).powi(2))
            .sum::<f64>()
            .sqrt()
    };
    let sum: f64 = mesh
        .triangles
        .iter()
        .filter_map(|[a, b, c]| {
            Some(length(corner(*a)?) * length(corner(*b)?) * length(corner(*c)?))
        })
        .sum();
    (16.0 + mesh.triangles.len() as f64) * f64::EPSILON * sum / 6.0
}

/// How many moved results in `tree` feed another operation: a move of
/// something that is not a simple shape, anywhere but at the top. That is
/// where an adapter without a move of its own must hand a result back.
pub fn moved_results_fed_on(tree: &SolidMm) -> usize {
    fn simple(tree: &SolidMm) -> bool {
        match tree {
            SolidMm::Cuboid { .. } | SolidMm::Prism { .. } => true,
            SolidMm::Moved(inner, _) => simple(inner),
            _ => false,
        }
    }
    fn below(tree: &SolidMm, top: bool) -> usize {
        match tree {
            SolidMm::Cuboid { .. } | SolidMm::Prism { .. } => 0,
            SolidMm::Moved(inner, _) => usize::from(!top && !simple(inner)) + below(inner, top),
            SolidMm::Union(solids) | SolidMm::Intersection(solids) => {
                solids.iter().map(|solid| below(solid, false)).sum()
            }
            SolidMm::Difference(from, cuts) => {
                below(from, false) + cuts.iter().map(|cut| below(cut, false)).sum::<usize>()
            }
        }
    }
    below(tree, true)
}
