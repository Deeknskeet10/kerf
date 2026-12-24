// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One evaluation measured, and what the plan calls valid and agreeing.

use std::time::Instant;

use kerf_geom::{Kernel, KernelError, RigidMm, Solid, SolidMm, check_mesh};

use super::cuts::{CUTS, Form, Sequence, cuboid, in_nm};
use super::dice::{Dice, Hash};
use super::grid::{Grid, Pairing};
use super::{SEED, VOLUME_RULE, mm3};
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
    /// What an error or a panic said.
    pub message: Option<String>,
    pub seconds: f64,
    /// A hash of every bit of the mesh: each coordinate and each index.
    pub bits: u64,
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
        Err(error @ KernelError::Library { .. }) if handed_back(&error) => (
            Class::HandBack,
            kerf_geom::Mesh::default(),
            Some(error.to_string()),
        ),
        Err(error @ KernelError::Panicked { .. }) => (
            Class::Panic,
            kerf_geom::Mesh::default(),
            Some(error.to_string()),
        ),
        Err(error) => (
            Class::Error,
            kerf_geom::Mesh::default(),
            Some(error.to_string()),
        ),
    };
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
        message,
        seconds,
        bits: bits.finish(),
    }
}

/// What the exact reference says a solid is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Expected {
    pub volume_mm3: f64,
    /// By the reference's rule ([`Pairing::AroundWood`]).
    pub shells: usize,
    /// By the other pairing. Only for telling a difference of that kind
    /// from any other; nothing is judged by it.
    pub shells_around_air: usize,
}

impl Expected {
    pub fn class(&self) -> Class {
        if self.volume_mm3 == 0.0 {
            Class::Empty
        } else {
            Class::Solid
        }
    }

    /// True if the two pairings give different counts: the solid has an
    /// edge along which wood touches wood, and it matters.
    pub const fn turns_on_an_edge(&self) -> bool {
        self.shells != self.shells_around_air
    }
}

/// The reference for a sequence of box cuts: the solid after each cut.
pub fn reference(sequence: &Sequence) -> Vec<Expected> {
    let boxes: Vec<_> = sequence
        .cuts
        .iter()
        .map(|cut| cut.grid.expect("the reference is for box cuts"))
        .collect();
    let grid = Grid::through(boxes.iter().chain([&sequence.stock]));
    (1..=boxes.len())
        .map(|cuts| {
            let wood = grid.fill(|cell| {
                sequence.stock.holds(cell) && !boxes[..cuts].iter().any(|cut| cut.holds(cell))
            });
            Expected {
                volume_mm3: mm3(wood.volume()),
                shells: wood.shells(Pairing::AroundWood),
                shells_around_air: wood.shells(Pairing::AroundAir),
            }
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
    /// Another number of shells than the reference's.
    pub shells: bool,
    /// A solid with a negative volume.
    pub inside_out: bool,
    /// A volume further from the reference's than the rule allows.
    pub volume: bool,
}

impl Faults {
    pub const fn clean(&self) -> bool {
        !(self.hand_back
            || self.no_answer
            || self.class
            || self.unsound
            || self.inside_out
            || self.shells
            || self.volume)
    }
}

/// Judges one result against the reference, by the plan's "valid" and its
/// volume rule.
pub fn against_reference(measured: &Measured, expected: &Expected, stock_mm3: f64) -> Faults {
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
    let off = (measured.volume_mm3 - expected.volume_mm3).abs();
    Faults {
        hand_back: false,
        no_answer: false,
        class: measured.class != expected.class(),
        unsound: !measured.sound(),
        inside_out: measured.inside_out(),
        shells: measured.shells != expected.shells,
        // A volume that is not a number is within nothing: a fault.
        volume: !within(off, VOLUME_RULE * stock_mm3),
    }
}

/// The faults in words, with the numbers.
pub fn describe(faults: &Faults, measured: &Measured, expected: &Expected) -> String {
    let mut parts = Vec::new();
    if faults.hand_back || faults.no_answer {
        parts.push(measured.brief());
    }
    if faults.class {
        parts.push(format!(
            "{} where the reference is {}",
            measured.class.name(),
            expected.class().name()
        ));
    }
    if faults.unsound {
        parts.push(format!("mesh not sound ({})", measured.flags()));
    }
    if faults.inside_out {
        parts.push(inside_out_words(measured));
    }
    if faults.shells {
        let edge = if measured.shells == expected.shells_around_air {
            ", which is the count with edges paired around the air"
        } else {
            ""
        };
        parts.push(format!(
            "{} shells where the reference has {}{edge}",
            measured.shells, expected.shells
        ));
    }
    if faults.volume {
        parts.push(format!(
            "volume {:.9} where the reference has {:.9} ({:+.3e})",
            measured.volume_mm3,
            expected.volume_mm3,
            measured.volume_mm3 - expected.volume_mm3
        ));
    }
    parts.join("; ")
}

/// The plan's "agree", for two results of the same solid: the same class
/// with no panic or error, both meshes sound with equal shell counts, and
/// volumes within the rule of each other. Gives the reason if they do not.
pub fn disagreement(one: &Measured, other: &Measured, stock_mm3: f64) -> Option<String> {
    let reason = if !one.class.answered() || !other.class.answered() {
        "one gave no answer"
    } else if one.class != other.class {
        "one solid, one empty"
    } else if !one.sound() || !other.sound() {
        "a mesh is not sound"
    } else if one.inside_out() || other.inside_out() {
        "a solid has a negative volume"
    } else if one.shells != other.shells {
        "shell counts differ"
    } else if !within(
        (one.volume_mm3 - other.volume_mm3).abs(),
        VOLUME_RULE * stock_mm3,
    ) {
        "volumes differ"
    } else {
        return None;
    };
    Some(format!("{reason}: {} | {}", one.brief(), other.brief()))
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
