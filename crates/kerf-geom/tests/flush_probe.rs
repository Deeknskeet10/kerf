// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Milestone 0, probe (d): both kernels on pairs of boxes whose faces are
//! flush, or a few of the smallest float steps away from flush.
//!
//! Flush faces are where mesh booleans go wrong, and joinery is made of
//! them: a rabbet is flush with two faces of its board, and every joint that
//! closes puts two faces in one plane. This probe asks the two kernels the
//! plainest such questions and writes down what each one says. To see the
//! table:
//!
//! ```text
//! cargo test -p kerf-geom --test flush_probe -- --nocapture
//! ```
//!
//! **The cases.** Four pairs of boxes, under every operation that makes
//! sense for the pair, with the one touching face of the second box moved by
//! -4 to +4 float steps (`f64::next_down` and `f64::next_up` on its
//! coordinate), as built and with both boxes turned together.
//!
//! **What is expected.** Sizes are in eighths of an inch, so that the hand
//! arithmetic is short; 3 1/2 in is 88.9 mm, which no float holds exactly,
//! so the kernels still get awkward numbers. One cubic inch is 25.4^3 =
//! 16,387.064 mm3 exactly. Four float steps at these sizes are at most
//! 1.2e-13 mm, and the largest touching face is 7,903.21 mm2, so moving the
//! face changes the true volume by less than 1e-9 mm3. The plan's rule
//! allows 1e-9 of the stock volume, about 5e-4 mm3, so one expected volume
//! serves all nine offsets.
//!
//! What is *not* the same for all nine offsets is the shape. With the
//! cutter of a pocket one float step short of the face, exact arithmetic
//! leaves a skin over the pocket: a closed hole. Kerf wants the pocket. So
//! each case states two answers: the one for flush faces, which is what a
//! few float steps should also give, and the one exact arithmetic gives for
//! a face moved either way. The table says which of the two a kernel gave.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::fmt::Write as _;

use kerf_core::{Axis, Length, Point3};
use kerf_geom::{
    Cuboid, Kernel, KernelError, ManifoldKernel, Mesh, RigidMm, Solid, SolidMm, check_mesh,
    stock_blank,
};

use common::watchdog::Watchdog;
use common::{HANG_AFTER, evaluate_watched, kernels, rotation_about};

/// The plan's rule for a right volume (section 6, spike A): within 1e-9 of
/// the stock volume.
const VOLUME_RULE: f64 = 1e-9;

/// The plan: "offset by 0 and by 1 to 4 of the smallest float steps each
/// way".
const MOST_STEPS: i32 = 4;

/// The plan: "the same pairs after a 37.123 degree turn". About the axis
/// (1, 2, 3) through the origin, which lies along no edge, face or diagonal
/// of a box, so no face stays square to an axis and every corner is rounded
/// along all three.
fn turn() -> RigidMm {
    RigidMm {
        rotation: rotation_about([1.0, 2.0, 3.0], 37.123),
        translation: [0.0; 3],
    }
}

/// A corner at so many eighths of an inch along X, Y and Z. An eighth of an
/// inch is 25,400,000 / 8 = 3,175,000 nm exactly.
fn eighths(x: i64, y: i64, z: i64) -> Point3 {
    const EIGHTH_NM: i64 = 3_175_000;
    Point3::from_nm(x * EIGHTH_NM, y * EIGHTH_NM, z * EIGHTH_NM)
}

fn cuboid(min: Point3, max: Point3) -> Cuboid {
    Cuboid::new(min, max).unwrap()
}

/// The first box of every pair: a blank 3 1/2 in wide, 1 1/2 in thick and
/// 6 in long, in a part's own frame. In eighths of an inch it runs from
/// (-14, -6, 0) to (14, 6, 48). It holds 3.5 x 1.5 x 6 = 31.5 in3: 31 x
/// 16,387.064 = 507,998.984 and half of 16,387.064 is 8,193.532, together
/// 516,192.516 mm3.
fn stock() -> Cuboid {
    let length = |text: &str| text.parse::<Length>().unwrap();
    stock_blank(length("3 1/2 in"), length("1 1/2 in"), length("6 in")).unwrap()
}

const STOCK_MM3: f64 = 516_192.516;

/// Two boxes, and the one face of the second that lies in a face of the
/// first. That face is the one the probe moves.
struct Pair {
    name: &'static str,
    about: &'static str,
    first: Cuboid,
    second: Cuboid,
    /// The axis the touching face is square to.
    axis: Axis,
    /// True if it is the second box's high face along that axis.
    high: bool,
    /// What moving that face down and up does, for the table.
    below: &'static str,
    above: &'static str,
}

/// A pocket in the front face: 1 1/2 in wide, 1/2 in deep, 2 in long. Its
/// open side is in the stock's front face, at y = 3/4 in, and nothing else
/// of it touches the surface.
fn pocket() -> Pair {
    Pair {
        name: "pocket",
        about: "a box with a pocket in one face; the cutter's open side lies in that face",
        first: stock(),
        second: cuboid(eighths(-4, 2, 16), eighths(8, 6, 32)),
        axis: Axis::Y,
        high: true,
        below: "cutter short of the face",
        above: "cutter past the face",
    }
}

/// A half lap at the top end: the full width, half the thickness, 3 1/2 in
/// long. The cutter is flush with four faces of the stock: left, right,
/// front and the top end. The front face, at y = 3/4 in, is the one moved;
/// the other three stay exactly flush.
fn end_lap() -> Pair {
    Pair {
        name: "end lap",
        about: "a box with a half lap at one end; the cutter is flush with four faces",
        first: stock(),
        second: cuboid(eighths(-14, 0, 20), eighths(14, 6, 48)),
        axis: Axis::Y,
        high: true,
        below: "cutter short of the front face",
        above: "cutter past the front face",
    }
}

/// A second box of the same section standing on the top end of the first,
/// 4 in long. The two touching faces are the same rectangle, corner for
/// corner, at z = 6 in.
fn end_to_end() -> Pair {
    Pair {
        name: "end to end",
        about: "two boxes of one section end to end; the touching faces are one rectangle",
        first: stock(),
        second: cuboid(eighths(-14, -6, 48), eighths(14, 6, 80)),
        axis: Axis::Z,
        high: false,
        below: "overlap",
        above: "gap",
    }
}

/// A smaller box, 3/4 in by 2 in and 2 1/2 in long, with its end against
/// the right face of the first, at x = 1 3/4 in. Its end lies inside that
/// face and shares no edge with it.
fn butt() -> Pair {
    Pair {
        name: "butt",
        about: "a small box with its end against a face of a larger one, inside that face",
        first: stock(),
        second: cuboid(eighths(14, -3, 16), eighths(34, 3, 32)),
        axis: Axis::X,
        high: false,
        below: "overlap",
        above: "gap",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operation {
    Union,
    Difference,
    Intersection,
}

/// What a kernel came back with: a mesh with triangles, a mesh with none,
/// an error, or a panic that the adapter caught.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Solid,
    Empty,
    Error,
    Panic,
}

/// A shape without its size: solid or empty, and in how many closed shells.
/// `MeshReport::bodies` counts shells, so a closed hole inside a part is a
/// second one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shape {
    class: Class,
    shells: usize,
}

const fn solid(shells: usize) -> Shape {
    Shape {
        class: Class::Solid,
        shells,
    }
}

const EMPTY: Shape = Shape {
    class: Class::Empty,
    shells: 0,
};

/// One pair under one operation, with its answers worked by hand.
struct Case {
    pair: Pair,
    operation: Operation,
    /// The answer for flush faces, and the one wanted at every offset.
    flush: Shape,
    /// The volume of that answer.
    volume_mm3: f64,
    /// The answer in exact arithmetic with the touching face moved down.
    exact_below: Shape,
    /// The same with the face moved up.
    exact_above: Shape,
}

/// Every case, with the arithmetic. Volumes are worked in cubic inches and
/// multiplied by 16,387.064.
fn cases() -> Vec<Case> {
    use Operation::{Difference, Intersection, Union};
    vec![
        // The pocket removes 1.5 x 0.5 x 2 = 1.5 in3 from 31.5 in3:
        // 30 in3 = 491,611.92 mm3.
        // A cutter that stops short leaves a skin over the pocket, so the
        // hole is closed: an outer shell and an inner one.
        Case {
            pair: pocket(),
            operation: Difference,
            flush: solid(1),
            volume_mm3: 491_611.92,
            exact_below: solid(2),
            exact_above: solid(1),
        },
        // The lap removes 3.5 x 0.75 x 3.5 = 9.1875 in3 from 31.5 in3:
        // 22.3125 in3. 22 x 16,387.064 = 360,515.408 and 0.3125 x
        // 16,387.064 = 5,120.9575, together 365,636.3655 mm3.
        // A cutter that stops short leaves a skin on the front face. The
        // lap is still open at both sides and the end, and the skin joins
        // the rest at the shoulder, so it is one shell either way.
        Case {
            pair: end_lap(),
            operation: Difference,
            flush: solid(1),
            volume_mm3: 365_636.365_5,
            exact_below: solid(1),
            exact_above: solid(1),
        },
        // The second box holds 3.5 x 1.5 x 4 = 21 in3. Together 52.5 in3:
        // 50 x 16,387.064 = 819,353.2 and 2.5 x 16,387.064 = 40,967.66,
        // together 860,320.86 mm3, in one piece. With a gap they are two.
        Case {
            pair: end_to_end(),
            operation: Union,
            flush: solid(1),
            volume_mm3: 860_320.86,
            exact_below: solid(1),
            exact_above: solid(2),
        },
        // Removing a box that only touches removes nothing: 31.5 in3.
        // An overlap shortens the first box by the overlap.
        Case {
            pair: end_to_end(),
            operation: Difference,
            flush: solid(1),
            volume_mm3: STOCK_MM3,
            exact_below: solid(1),
            exact_above: solid(1),
        },
        // Two boxes that only touch share nothing. With an overlap they
        // share a sheet as thick as the overlap: a solid, of no volume to
        // speak of.
        Case {
            pair: end_to_end(),
            operation: Intersection,
            flush: EMPTY,
            volume_mm3: 0.0,
            exact_below: solid(1),
            exact_above: EMPTY,
        },
        // The small box holds 2.5 x 0.75 x 2 = 3.75 in3. Together 35.25
        // in3: 35 x 16,387.064 = 573,547.24 and 0.25 x 16,387.064 =
        // 4,096.766, together 577,644.006 mm3.
        Case {
            pair: butt(),
            operation: Union,
            flush: solid(1),
            volume_mm3: 577_644.006,
            exact_below: solid(1),
            exact_above: solid(2),
        },
        // As end to end: nothing removed, or a recess as deep as the
        // overlap.
        Case {
            pair: butt(),
            operation: Difference,
            flush: solid(1),
            volume_mm3: STOCK_MM3,
            exact_below: solid(1),
            exact_above: solid(1),
        },
        Case {
            pair: butt(),
            operation: Intersection,
            flush: EMPTY,
            volume_mm3: 0.0,
            exact_below: solid(1),
            exact_above: EMPTY,
        },
    ]
}

const fn index(axis: Axis) -> usize {
    match axis {
        Axis::X => 0,
        Axis::Y => 1,
        Axis::Z => 2,
    }
}

/// `steps` float steps from `value`: up if positive, down if negative.
fn stepped(value: f64, steps: i32) -> f64 {
    (0..steps.abs()).fold(value, |at, _| {
        if steps > 0 {
            at.next_up()
        } else {
            at.next_down()
        }
    })
}

/// The two boxes of `pair` in millimetres, with the touching face moved by
/// `steps` float steps.
fn operands(pair: &Pair, steps: i32) -> (SolidMm, SolidMm) {
    let first = Solid::from(pair.first).to_mm();
    let SolidMm::Cuboid { mut min, mut max } = Solid::from(pair.second).to_mm() else {
        panic!("a box stays a box");
    };
    let face = if pair.high {
        &mut max[index(pair.axis)]
    } else {
        &mut min[index(pair.axis)]
    };
    *face = stepped(*face, steps);
    (first, SolidMm::Cuboid { min, max })
}

/// The tree for one row of the table. Turned, each box is moved on its own
/// and the operation is done on the moved boxes: the kernel sees faces that
/// are flush only as far as the rounding of the turn allows.
fn tree(case: &Case, steps: i32, turned: bool) -> SolidMm {
    let (first, second) = operands(&case.pair, steps);
    let placed = |solid: SolidMm| {
        if turned {
            SolidMm::Moved(Box::new(solid), turn())
        } else {
            solid
        }
    };
    let (first, second) = (placed(first), placed(second));
    match case.operation {
        Operation::Union => SolidMm::Union(vec![first, second]),
        Operation::Difference => SolidMm::Difference(Box::new(first), vec![second]),
        Operation::Intersection => SolidMm::Intersection(vec![first, second]),
    }
}

/// What one kernel gave for one row.
struct Outcome {
    class: Class,
    closed: bool,
    oriented: bool,
    finite: bool,
    zero_area: usize,
    shells: usize,
    triangles: usize,
    volume_mm3: f64,
    /// What an error or a panic said.
    message: Option<String>,
}

impl Outcome {
    fn of(result: Result<Mesh, KernelError>) -> Self {
        let (class, mesh, message) = match result {
            Ok(mesh) if mesh.is_empty() => (Class::Empty, mesh, None),
            Ok(mesh) => (Class::Solid, mesh, None),
            Err(error @ KernelError::Panicked { .. }) => {
                (Class::Panic, Mesh::default(), Some(error.to_string()))
            }
            Err(error) => (Class::Error, Mesh::default(), Some(error.to_string())),
        };
        let report = check_mesh(&mesh);
        Self {
            class,
            closed: report.closed,
            oriented: report.consistently_oriented,
            finite: report.finite,
            zero_area: report.zero_area_triangles,
            shells: report.bodies,
            triangles: mesh.triangles.len(),
            volume_mm3: report.volume_mm3,
            message,
        }
    }

    fn shape(&self) -> Shape {
        Shape {
            class: self.class,
            shells: self.shells,
        }
    }
}

/// How an outcome compares with the two answers worked by hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    /// The answer for flush faces: sound, the right shells, the right volume.
    Flush,
    /// Sound and the right volume, with the shells exact arithmetic gives
    /// for a face moved this way, which are not those of flush faces.
    Exact,
    /// Sound and the right volume, but neither of those shapes.
    Other,
    /// An error, a panic, a mesh that is not sound, a volume off by more
    /// than the rule allows, or a solid with a negative volume: inside out.
    Bad,
}

impl Verdict {
    const fn word(self) -> &'static str {
        match self {
            Self::Flush => "flush",
            Self::Exact => "exact",
            Self::Other => "OTHER",
            Self::Bad => "BAD",
        }
    }
}

fn verdict(case: &Case, steps: i32, turned: bool, outcome: &Outcome) -> Verdict {
    let answered = matches!(outcome.class, Class::Solid | Class::Empty);
    let sound = outcome.closed && outcome.oriented && outcome.finite;
    let volume_off = (outcome.volume_mm3 - case.volume_mm3).abs();
    if !(answered && sound && volume_off <= VOLUME_RULE * STOCK_MM3) {
        return Verdict::Bad;
    }
    // A solid with a negative volume is inside out. The three flags do not
    // see that, and where nothing or next to nothing is wanted the volume
    // rule does not either: only the sign shows it.
    if outcome.class == Class::Solid && outcome.volume_mm3 < 0.0 {
        return Verdict::Bad;
    }
    // After the turn, the rounding of the turn is as large as the steps, so
    // exact arithmetic has no one answer there. At no steps it has the
    // flush answer.
    let exact = if turned || steps == 0 {
        None
    } else if steps < 0 {
        Some(case.exact_below)
    } else {
        Some(case.exact_above)
    };
    if outcome.shape() == case.flush {
        Verdict::Flush
    } else if exact == Some(outcome.shape()) {
        Verdict::Exact
    } else {
        Verdict::Other
    }
}

fn describe(shape: Shape) -> String {
    match (shape.class, shape.shells) {
        (Class::Empty, _) => "empty".to_owned(),
        (_, 1) => "solid in 1 shell".to_owned(),
        (_, shells) => format!("solid in {shells} shells"),
    }
}

/// The names of the columns of one kernel's half of a row, spaced as
/// [`cell`] spaces them.
const COLUMNS: &str = "class COF zero shells tris      volume_mm3     dV_mm3 verdict";

/// One kernel's half of a row. An error or a panic is given a number, and
/// what it said goes to `notes`.
fn cell(
    outcome: &Outcome,
    expected_mm3: f64,
    verdict: Verdict,
    notes: &mut Vec<String>,
    what: &str,
) -> String {
    let word = verdict.word();
    if let Some(message) = &outcome.message {
        notes.push(format!("[{}] {what}: {message}", notes.len() + 1));
        let class = if outcome.class == Class::Panic {
            "PANIC"
        } else {
            "ERROR"
        };
        return format!("{class:<53} {word} [{}]", notes.len());
    }
    let class = if outcome.class == Class::Empty {
        "empty"
    } else {
        "solid"
    };
    let flag = |set: bool, letter: char| if set { letter } else { '-' };
    let flags: String = [
        flag(outcome.closed, 'C'),
        flag(outcome.oriented, 'O'),
        flag(outcome.finite, 'F'),
    ]
    .into_iter()
    .collect();
    format!(
        "{class:<5} {flags} {:>4} {:>6} {:>4} {:>15.6} {:>+10.2e} {word}",
        outcome.zero_area,
        outcome.shells,
        outcome.triangles,
        outcome.volume_mm3,
        outcome.volume_mm3 - expected_mm3,
    )
}

/// The eight corners of a box.
fn corners(min: [f64; 3], max: [f64; 3]) -> Vec<[f64; 3]> {
    (0..8)
        .map(|corner| {
            [
                if corner & 1 == 0 { min[0] } else { max[0] },
                if corner & 2 == 0 { min[1] } else { max[1] },
                if corner & 4 == 0 { min[2] } else { max[2] },
            ]
        })
        .collect()
}

fn sorted_bits(positions: &[[f64; 3]]) -> Vec<[u64; 3]> {
    let mut bits: Vec<[u64; 3]> = positions
        .iter()
        .map(|position| position.map(f64::to_bits))
        .collect();
    bits.sort_unstable();
    bits
}

/// Whether Manifold, which turns a box with its own arithmetic, ends up
/// with the same bits as [`RigidMm::apply`], which is what `boolmesh` is
/// given. If so, the two kernels work from identical corners in the turned
/// rows.
fn turned_corners_are_the_same_bits() -> bool {
    let SolidMm::Cuboid { min, max } = Solid::from(stock()).to_mm() else {
        panic!("a box stays a box");
    };
    let turned = SolidMm::Moved(Box::new(SolidMm::Cuboid { min, max }), turn());
    let found = ManifoldKernel.evaluate(&turned).unwrap().positions;
    let wanted: Vec<[f64; 3]> = corners(min, max)
        .into_iter()
        .map(|corner| turn().apply(corner))
        .collect();
    sorted_bits(&found) == sorted_bits(&wanted)
}

/// How many rows of each verdict one kernel has.
#[derive(Debug, Default, PartialEq, Eq)]
struct Tally {
    flush: usize,
    exact: usize,
    other: usize,
    bad: usize,
}

impl Tally {
    fn count(&mut self, verdict: Verdict) {
        match verdict {
            Verdict::Flush => self.flush += 1,
            Verdict::Exact => self.exact += 1,
            Verdict::Other => self.other += 1,
            Verdict::Bad => self.bad += 1,
        }
    }
}

/// Runs every row on both kernels. Returns the table and each kernel's
/// tally, in the order of [`kernels`].
fn run() -> (String, Vec<(&'static str, Tally)>) {
    let mut watchdog = Watchdog::start(HANG_AFTER);
    let kernels = kernels();
    let mut tallies: Vec<(&'static str, Tally)> = kernels
        .iter()
        .map(|kernel| (kernel.name(), Tally::default()))
        .collect();
    let mut notes = Vec::new();
    let mut not_flush = Vec::new();
    let mut table = String::new();
    let cases = cases();
    let rows = cases.len() * 2 * (2 * MOST_STEPS as usize + 1);

    writeln!(
        table,
        "Flush-face probe: {rows} rows on each kernel.\n\
         Stock {STOCK_MM3} mm3, so the volume rule allows {:.2e} mm3.\n\
         steps: float steps the touching face is moved by, down (-) or up (+).\n\
         turned: both boxes turned 37.123 degrees about the axis (1, 2, 3) through the origin,\n\
         each on its own, before the operation. Manifold's turned corners are bit for bit\n\
         those boolmesh is given: {}.\n\
         Columns: class; C closed, O consistently oriented, F finite; triangles of zero area;\n\
         closed shells; triangles; volume; volume less the expected volume; verdict.\n\
         Verdicts: flush = the answer for flush faces. exact = what exact arithmetic gives for\n\
         a face moved that way, where that differs. OTHER = sound and the right volume, but\n\
         neither shape. BAD = error, panic, unsound mesh, wrong volume, or a solid with a\n\
         negative volume (inside out).",
        VOLUME_RULE * STOCK_MM3,
        if turned_corners_are_the_same_bits() {
            "yes"
        } else {
            "NO"
        },
    )
    .unwrap();

    for case in &cases {
        for turned in [false, true] {
            let heading = format!(
                "{}, {:?}, {}",
                case.pair.name,
                case.operation,
                if turned { "turned" } else { "as built" }
            );
            writeln!(
                table,
                "\n== {heading}: {}\n   \
                 wanted: {}, {:.6} mm3. Exact arithmetic: steps < 0 ({}) {}; steps > 0 ({}) {}.\n   \
                 steps | {:<59} | {}\n         \
                 | {COLUMNS} | {COLUMNS}",
                case.pair.about,
                describe(case.flush),
                case.volume_mm3,
                case.pair.below,
                describe(case.exact_below),
                case.pair.above,
                describe(case.exact_above),
                kernels[0].name(),
                kernels[1].name(),
            )
            .unwrap();
            for steps in -MOST_STEPS..=MOST_STEPS {
                let solid = tree(case, steps, turned);
                let row = format!("{heading}, {steps:+} steps");
                let cells: Vec<String> = kernels
                    .iter()
                    .zip(&mut tallies)
                    .map(|(kernel, (name, tally))| {
                        let what = format!("{name} on {row}");
                        let outcome = Outcome::of(evaluate_watched(
                            &mut watchdog,
                            kernel.as_ref(),
                            &row,
                            &solid,
                        ));
                        let verdict = verdict(case, steps, turned, &outcome);
                        tally.count(verdict);
                        if verdict != Verdict::Flush {
                            not_flush.push(format!("{what}: {}", verdict.word()));
                        }
                        cell(&outcome, case.volume_mm3, verdict, &mut notes, &what)
                    })
                    .collect();
                writeln!(table, "   {steps:>+5} | {:<59} | {}", cells[0], cells[1]).unwrap();
            }
        }
    }

    writeln!(table, "\n== Totals, of {rows} rows each").unwrap();
    for (name, tally) in &tallies {
        writeln!(
            table,
            "   {name:<9} flush {:>3}   exact {:>3}   OTHER {:>3}   BAD {:>3}",
            tally.flush, tally.exact, tally.other, tally.bad
        )
        .unwrap();
    }
    if !not_flush.is_empty() {
        writeln!(table, "\n== Rows that are not the flush answer").unwrap();
        for line in &not_flush {
            writeln!(table, "   {line}").unwrap();
        }
    }
    if !notes.is_empty() {
        writeln!(table, "\n== What the errors and panics said").unwrap();
        for note in &notes {
            writeln!(table, "   {note}").unwrap();
        }
    }
    (table, tallies)
}

/// The size of a box along each axis, in nanometres.
fn sizes(cuboid: &Cuboid) -> [i128; 3] {
    [Axis::X, Axis::Y, Axis::Z]
        .map(|axis| i128::from(cuboid.max().along(axis).nm() - cuboid.min().along(axis).nm()))
}

/// How much two boxes share along each axis, in nanometres: nothing if they
/// only touch or are apart.
fn shared(first: &Cuboid, second: &Cuboid) -> [i128; 3] {
    [Axis::X, Axis::Y, Axis::Z].map(|axis| {
        let low = first.min().along(axis).max(second.min().along(axis));
        let high = first.max().along(axis).min(second.max().along(axis));
        i128::from((high.nm() - low.nm()).max(0))
    })
}

/// The hand arithmetic in [`cases`] against the boxes it is about. The
/// volumes there are decimal numbers typed in; here the same volumes come
/// from the corners in whole nanometres. A slip in either shows up as a
/// difference. No kernel is involved.
#[test]
fn the_hand_arithmetic_is_about_these_boxes() {
    assert_eq!(
        stock(),
        cuboid(eighths(-14, -6, 0), eighths(14, 6, 48)),
        "the stock is where the comments say"
    );
    // The volumes are typed with at most four decimals, so times 10,000
    // they are whole numbers; a cubic millimetre is 10^18 nm3.
    let typed_nm3 = |mm3: f64| (mm3 * 1e4).round() as i128 * 10_i128.pow(14);
    assert_eq!(
        sizes(&stock()).iter().product::<i128>(),
        typed_nm3(STOCK_MM3)
    );

    for case in cases() {
        let pair = &case.pair;
        let what = format!("{} {:?}", pair.name, case.operation);

        // The face that is moved lies in the first box's high face.
        let touching = if pair.high {
            pair.second.max().along(pair.axis)
        } else {
            pair.second.min().along(pair.axis)
        };
        assert_eq!(touching, pair.first.max().along(pair.axis), "{what}");

        let volume = |sizes: [i128; 3]| sizes.iter().product::<i128>();
        let (first, second) = (volume(sizes(&pair.first)), volume(sizes(&pair.second)));
        let both = volume(shared(&pair.first, &pair.second));
        let expected = match case.operation {
            Operation::Union => first + second - both,
            Operation::Difference => first - both,
            Operation::Intersection => both,
        };
        assert_eq!(expected, typed_nm3(case.volume_mm3), "{what}");
    }
}

/// The measure before the measured: made-up outcomes against the hand
/// answers, so that a bad row cannot pass for a good one. No kernel is
/// involved.
#[test]
fn the_verdicts_tell_outcomes_apart() {
    let cases = cases();
    // The pocket: one shell and 491,611.92 mm3 wanted; exact arithmetic
    // gives two shells for a cutter that stops short.
    let pocket = &cases[0];
    let (shells, volume_mm3) = (pocket.flush.shells, pocket.volume_mm3);
    assert_eq!((shells, pocket.exact_below.shells), (1, 2));
    let sound = |shells: usize, volume_mm3: f64| Outcome {
        class: Class::Solid,
        closed: true,
        oriented: true,
        finite: true,
        zero_area: 0,
        shells,
        triangles: 28,
        volume_mm3,
        message: None,
    };

    assert_eq!(
        verdict(pocket, 0, false, &sound(1, volume_mm3)),
        Verdict::Flush
    );
    assert_eq!(
        verdict(pocket, -1, false, &sound(1, volume_mm3)),
        Verdict::Flush
    );
    // Two shells are the exact answer only for a face moved down, as built.
    assert_eq!(
        verdict(pocket, -1, false, &sound(2, volume_mm3)),
        Verdict::Exact
    );
    assert_eq!(
        verdict(pocket, 0, false, &sound(2, volume_mm3)),
        Verdict::Other
    );
    assert_eq!(
        verdict(pocket, 1, false, &sound(2, volume_mm3)),
        Verdict::Other
    );
    assert_eq!(
        verdict(pocket, -1, true, &sound(2, volume_mm3)),
        Verdict::Other
    );
    assert_eq!(
        verdict(pocket, 0, false, &sound(3, volume_mm3)),
        Verdict::Other
    );

    // The rule allows 1e-9 x 516,192.516 = 5.16e-4 mm3 either way.
    for (off_by, wanted) in [
        (5.0e-4, Verdict::Flush),
        (-5.0e-4, Verdict::Flush),
        (5.3e-4, Verdict::Bad),
        (-5.3e-4, Verdict::Bad),
        (f64::NAN, Verdict::Bad),
    ] {
        let outcome = sound(1, volume_mm3 + off_by);
        assert_eq!(verdict(pocket, 0, false, &outcome), wanted, "{off_by}");
    }

    // A mesh that is not sound is bad whatever its volume.
    for flaw in 0..3 {
        let mut outcome = sound(1, volume_mm3);
        match flaw {
            0 => outcome.closed = false,
            1 => outcome.oriented = false,
            _ => outcome.finite = false,
        }
        assert_eq!(verdict(pocket, 0, false, &outcome), Verdict::Bad, "{flaw}");
    }

    // An error or a panic is bad even where nothing is the right answer,
    // and nothing is bad where a solid is wanted.
    let touching = &cases[4];
    assert_eq!((touching.flush, touching.volume_mm3), (EMPTY, 0.0));
    let nothing = Outcome::of(Ok(Mesh::default()));
    assert_eq!(nothing.class, Class::Empty);
    assert_eq!(verdict(touching, 0, false, &nothing), Verdict::Flush);
    assert_eq!(verdict(pocket, 0, false, &nothing), Verdict::Bad);

    // A solid with a negative volume is inside out, and bad however small
    // it is. Made up: the intersection with its faces one step into each
    // other, where exact arithmetic gives one shell; an answer of one
    // shell and -1e-10 mm3 is far inside the rule by size. The same shell
    // the right way round is the exact answer.
    assert_eq!(touching.exact_below, solid(1));
    assert_eq!(
        verdict(touching, -1, false, &sound(1, 1e-10)),
        Verdict::Exact
    );
    assert_eq!(
        verdict(touching, -1, false, &sound(1, -1e-10)),
        Verdict::Bad
    );
    assert_eq!(verdict(touching, -1, true, &sound(1, -1e-10)), Verdict::Bad);

    let error = Outcome::of(Err(KernelError::Library {
        kernel: "made up",
        message: "no".to_owned(),
    }));
    assert_eq!(error.class, Class::Error);
    assert_eq!(verdict(touching, 0, false, &error), Verdict::Bad);

    let panic = Outcome::of(Err(KernelError::Panicked {
        kernel: "made up",
        message: "no".to_owned(),
    }));
    assert_eq!(panic.class, Class::Panic);
    assert_eq!(verdict(touching, 0, false, &panic), Verdict::Bad);
}

/// The probe. It prints the table and keeps a copy beside the build output.
///
/// Manifold is the kernel Kerf is built on, and on every row it gave the
/// answer for flush faces. The test holds it to that, so that a new
/// Manifold which treats a flush face differently is noticed here. `boolmesh`
/// is only compared: what it does is in the table and is held to nothing.
#[test]
fn flush_and_nearly_flush_faces() {
    let (table, tallies) = run();
    println!("{table}");
    let kept = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("flush_probe.txt");
    std::fs::write(&kept, &table).unwrap();
    println!("\nThe table is also in {}", kept.display());

    // 8 cases x 2 orientations x 9 offsets.
    let (name, manifold) = &tallies[0];
    assert_eq!(*name, ManifoldKernel.name());
    assert_eq!(
        manifold,
        &Tally {
            flush: 144,
            exact: 0,
            other: 0,
            bad: 0
        },
        "Manifold no longer gives the flush answer on every row; see the table"
    );
}
