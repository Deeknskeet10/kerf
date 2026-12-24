// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The bridge to the C++ shim over OpenCASCADE. Built only with the `step`
//! feature.
//!
//! Three rules keep a failure inside OpenCASCADE from ending the process:
//!
//! - **Every bridge function returns a `Result`.** `cxx` then wraps the call
//!   in a C++ `try`, and what is thrown comes back as an error. An exception
//!   through a function declared without `Result` ends the process.
//! - **The `try` catches everything**, through the handler in `cpp/shim.h`.
//!   `cxx`'s own handler catches `std::exception` only, and OpenCASCADE 7.9
//!   throws `Standard_Failure`, which is not one.
//! - **Every number is checked before it gets here**, by `crate::check`. A
//!   crash or a hang inside C++ that is not an exception cannot be caught at
//!   all. That is also why export runs in `kerf-cli` and not in the app.
//!
//! There is one bridge function, and one call of it writes a whole file.
//! Each part's tree of solids is flattened here into a list of nodes in
//! postfix order, which C++ works off without recursion.

use std::sync::{Mutex, PoisonError};

use kerf_geom::{RigidMm, SolidMm, outline_point};

use crate::{PartReport, StepError, StepFile, StepHeader, StepPart, text};

// The one place in Kerf where `unsafe` code is allowed, and only inside this
// module. The `cxx::bridge` macro writes the `unsafe` calls into C++ itself,
// from the declarations below, and checks at compile time that both sides
// agree on every type. No `unsafe` is written by hand here.
//
// `allow` and not the workspace's usual `expect`: cxx 1.0.206 refuses
// `expect` on a bridge module as an unsupported attribute.
#[allow(
    unsafe_code,
    reason = "the cxx::bridge macro expands to an `unsafe extern` block and `unsafe` calls"
)]
#[cxx::bridge(namespace = "kerf_step")]
mod ffi {
    /// What a node of a tree makes.
    #[derive(Debug)]
    #[repr(u8)]
    enum NodeKind {
        /// A box. Six numbers: the corner with the lowest X, Y and Z, then
        /// the opposite corner.
        Cuboid,
        /// An outline pushed along a line. `count` is the number of corners.
        /// Three numbers for each corner, as a point in space, then three
        /// for the push that carries the outline to the far end. The corners
        /// run counter-clockwise seen from the end they are pushed toward.
        Prism,
        /// The last `count` solids made, joined. None at all is the empty
        /// solid.
        Union,
        /// The solid made before the last `count`, with those cut out of it.
        Difference,
        /// What the last `count` solids made all share.
        Intersection,
        /// The last solid made, moved. Twelve numbers: the three rows of the
        /// rotation, each followed by that row's part of the shift.
        Moved,
    }

    /// One node of a part's tree. A tree is in postfix order: a node comes
    /// after the nodes it combines.
    #[derive(Debug)]
    struct Node {
        kind: NodeKind,
        /// What [`NodeKind`] says it is; unused by the other kinds.
        count: usize,
        /// Where this node's numbers start among all the numbers.
        numbers: usize,
    }

    /// One part to write.
    struct Part<'a> {
        /// What OpenCASCADE is to call the part. From [`export`] this is a
        /// stand-in for the name, and never the name itself: see
        /// `crate::text`.
        name: &'a str,
        /// Where this part's tree starts among all the nodes.
        first_node: usize,
        /// How many nodes its tree has.
        nodes: usize,
        /// Where the part stands, as twelve numbers like those of
        /// [`NodeKind::Moved`].
        placement: [f64; 12],
    }

    /// What became of the export.
    #[derive(Debug)]
    #[repr(u8)]
    enum Verdict {
        /// Every part is one valid solid, and the file was written.
        Written,
        /// Nothing is left of the part numbered `part`.
        Empty,
        /// That part is in `pieces` pieces.
        Split,
        /// OpenCASCADE calls that part invalid, for `reason`.
        Invalid,
    }

    /// What OpenCASCADE measures of one part, where it stands.
    #[derive(Debug)]
    struct Report {
        volume_mm3: f64,
        faces: usize,
        min_mm: [f64; 3],
        max_mm: [f64; 3],
        centre_of_mass_mm: [f64; 3],
    }

    #[derive(Debug)]
    struct Outcome {
        verdict: Verdict,
        /// The part the verdict is about, counted from zero.
        part: usize,
        pieces: usize,
        reason: String,
        /// The whole file. Empty unless the verdict is `Written`.
        text: String,
        /// One for each part, in order. Empty unless the verdict is
        /// `Written`.
        reports: Vec<Report>,
    }

    unsafe extern "C++" {
        include!("kerf-step/cpp/shim.h");

        /// Builds every part, checks that each is one valid solid, and
        /// writes them all into one STEP file, which comes back as text.
        fn export_step(
            parts: &[Part<'_>],
            nodes: &[Node],
            numbers: &[f64],
            assembly_name: &str,
            time_stamp: &str,
        ) -> Result<Outcome>;
    }
}

/// The name of the assembly that holds the parts.
///
/// A STEP file says where each of several parts stands by making them the
/// components of an assembly, and the assembly is a product that needs a
/// name. A reader shows it as the folder the parts are in. The caller has
/// no say in it yet: [`StepHeader`] carries the time and nothing else.
const ASSEMBLY_NAME: &str = "Assembly";

/// OpenCASCADE's STEP writer keeps its settings in variables shared by the
/// whole process, and so is the printer the shim takes away. Only one thread
/// may be inside the shim at a time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Calls the shim with exactly what it is given.
///
/// Nothing is checked here: `crate::check` does that first. The tests below
/// call this directly, to see what happens when bad input does reach
/// OpenCASCADE.
fn call(
    parts: &[ffi::Part<'_>],
    nodes: &[ffi::Node],
    numbers: &[f64],
    time_stamp: &str,
) -> Result<ffi::Outcome, StepError> {
    // The lock guards no data of ours, so a panic in another thread that
    // held it leaves nothing half-changed.
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    ffi::export_step(parts, nodes, numbers, ASSEMBLY_NAME, time_stamp)
        .map_err(|exception| StepError::OpenCascade(exception.what().to_owned()))
}

/// The twelve numbers of a move: each row of the rotation, followed by that
/// row's part of the shift.
fn rows(rigid: &RigidMm) -> [f64; 12] {
    let [a, b, c] = rigid.rotation;
    let [x, y, z] = rigid.translation;
    [
        a[0], a[1], a[2], x, b[0], b[1], b[2], y, c[0], c[1], c[2], z,
    ]
}

/// Adds `solid` to `nodes` in postfix order, and its coordinates to
/// `numbers`.
///
/// This goes down the tree by recursion. The tree has passed
/// [`kerf_geom::check_tree`] before it gets here, so it is no deeper than
/// [`kerf_geom::MAX_DEPTH`].
fn flatten(solid: &SolidMm, nodes: &mut Vec<ffi::Node>, numbers: &mut Vec<f64>) {
    let (kind, count) = match solid {
        SolidMm::Cuboid { .. } => (ffi::NodeKind::Cuboid, 0),
        SolidMm::Prism { outline, .. } => (ffi::NodeKind::Prism, outline.len()),
        SolidMm::Union(solids) => {
            for inner in solids {
                flatten(inner, nodes, numbers);
            }
            (ffi::NodeKind::Union, solids.len())
        }
        SolidMm::Difference(from, cuts) => {
            flatten(from, nodes, numbers);
            for cut in cuts {
                flatten(cut, nodes, numbers);
            }
            (ffi::NodeKind::Difference, cuts.len())
        }
        SolidMm::Intersection(solids) => {
            for inner in solids {
                flatten(inner, nodes, numbers);
            }
            (ffi::NodeKind::Intersection, solids.len())
        }
        SolidMm::Moved(inner, _) => {
            flatten(inner, nodes, numbers);
            (ffi::NodeKind::Moved, 0)
        }
    };

    // The node's own numbers come after those of the nodes it combines.
    let first_number = numbers.len();
    match solid {
        SolidMm::Cuboid { min, max } => {
            numbers.extend(min);
            numbers.extend(max);
        }
        SolidMm::Prism {
            axis,
            outline,
            from,
            to,
        } => {
            // The outline becomes points in space here, so that the rule for
            // which coordinates an outline has is kerf-geom's alone.
            for corner in outline {
                numbers.extend(outline_point(*axis, *corner, *from));
            }
            // OpenCASCADE adds the push to the near end, and in floats that
            // sum can miss `to` by one step of the last digit. That is far
            // below the 1e-7 mm within which OpenCASCADE calls two points
            // the same.
            numbers.extend(outline_point(*axis, [0.0, 0.0], to - from));
        }
        SolidMm::Moved(_, rigid) => numbers.extend(rows(rigid)),
        SolidMm::Union(_) | SolidMm::Difference(..) | SolidMm::Intersection(_) => {}
    }
    nodes.push(ffi::Node {
        kind,
        count,
        numbers: first_number,
    });
}

/// Writes `parts` into one STEP file and returns its text.
///
/// The input must have passed `crate::check` first.
pub fn export(parts: &[StepPart<'_>], header: &StepHeader<'_>) -> Result<StepFile, StepError> {
    // OpenCASCADE is handed a stand-in for each name, and the names are
    // written into its text afterwards: see `crate::text` for why.
    let stand_ins: Vec<String> = (0..parts.len()).map(text::stand_in).collect();
    let mut nodes = Vec::new();
    let mut numbers = Vec::new();
    let mut flat_parts = Vec::with_capacity(parts.len());
    for (part, stand_in) in parts.iter().zip(&stand_ins) {
        let first_node = nodes.len();
        flatten(part.solid, &mut nodes, &mut numbers);
        flat_parts.push(ffi::Part {
            name: stand_in.as_str(),
            first_node,
            nodes: nodes.len() - first_node,
            placement: rows(&part.placement),
        });
    }

    let outcome = call(&flat_parts, &nodes, &numbers, header.time_stamp)?;

    // The name of the part a verdict is about.
    let named = || {
        parts.get(outcome.part).map_or_else(
            || {
                Err(StepError::OpenCascade(format!(
                    "the shim reported on part {}, and there are only {}",
                    outcome.part,
                    parts.len()
                )))
            },
            |part| Ok(part.name.to_owned()),
        )
    };
    match outcome.verdict {
        ffi::Verdict::Written => {}
        ffi::Verdict::Empty => return Err(StepError::EmptyPart { part: named()? }),
        ffi::Verdict::Split => {
            return Err(StepError::SplitPart {
                part: named()?,
                pieces: outcome.pieces,
            });
        }
        ffi::Verdict::Invalid => {
            return Err(StepError::InvalidSolid {
                part: named()?,
                reason: outcome.reason,
            });
        }
        other => {
            return Err(StepError::OpenCascade(format!(
                "the shim gave a verdict this program does not know: {other:?}"
            )));
        }
    }

    if outcome.reports.len() != parts.len() {
        return Err(StepError::OpenCascade(format!(
            "the shim reported on {} parts, and was given {}",
            outcome.reports.len(),
            parts.len()
        )));
    }
    let reports = parts
        .iter()
        .zip(&outcome.reports)
        .map(|(part, report)| part_report(part.name, report))
        .collect::<Result<Vec<_>, _>>()?;

    let names: Vec<&str> = parts.iter().map(|part| part.name).collect();
    let text = text::put_names(&outcome.text, &names).map_err(StepError::OpenCascade)?;
    Ok(StepFile {
        text,
        parts: reports,
    })
}

/// One part's measurements, refused if they cannot be those of a solid.
///
/// OpenCASCADE has already called the solid valid. A measurement that is not
/// a number, or a volume that is not above zero, would mean it was wrong
/// about that, and a report must not carry such a number onward.
fn part_report(name: &str, report: &ffi::Report) -> Result<PartReport, StepError> {
    let numbers = [report.volume_mm3]
        .into_iter()
        .chain(report.min_mm)
        .chain(report.max_mm)
        .chain(report.centre_of_mass_mm);
    let all_finite = numbers.into_iter().all(f64::is_finite);
    if !all_finite || report.volume_mm3 <= 0.0 || report.faces == 0 {
        return Err(StepError::OpenCascade(format!(
            "OpenCASCADE's measurements of the part `{name}` cannot be those of a solid: {report:?}"
        )));
    }
    Ok(PartReport {
        name: name.to_owned(),
        volume_mm3: report.volume_mm3,
        faces: report.faces,
        bounds_mm: (report.min_mm, report.max_mm),
        centre_of_mass_mm: report.centre_of_mass_mm,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIME: &str = "2026-01-02T03:04:05";

    /// A move that moves nothing.
    const STAY: [f64; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

    fn node(kind: ffi::NodeKind, count: usize, numbers: usize) -> ffi::Node {
        ffi::Node {
            kind,
            count,
            numbers,
        }
    }

    /// One part made of all of `nodes`, straight to the shim with nothing
    /// checked.
    fn raw(nodes: &[ffi::Node], numbers: &[f64]) -> Result<ffi::Outcome, StepError> {
        let part = ffi::Part {
            name: "Raw",
            first_node: 0,
            nodes: nodes.len(),
            placement: STAY,
        };
        call(&[part], nodes, numbers, TIME)
    }

    fn message(result: Result<ffi::Outcome, StepError>) -> String {
        match result {
            Err(StepError::OpenCascade(message)) => message,
            other => panic!("expected an error from OpenCASCADE, got {other:?}"),
        }
    }

    /// The failure this design exists to rule out. A box with no thickness
    /// makes OpenCASCADE throw `Standard_DomainError`, which is not a
    /// `std::exception`. If the handler in `cpp/shim.h` were not in use, this
    /// test would not fail: the whole test program would be ended by
    /// `std::terminate`.
    ///
    /// `crate::check` refuses such a box, so it is handed to the shim
    /// directly here.
    #[test]
    fn an_opencascade_exception_becomes_an_error() {
        let flat = [0.0, 0.0, 0.0, 40.0, 60.0, 0.0];

        let text = message(raw(&[node(ffi::NodeKind::Cuboid, 0, 0)], &flat));
        assert!(
            text.contains("Standard_DomainError"),
            "the error does not name the exception: {text}"
        );

        // The process is still alive, and the next call works: the same
        // box with a thickness of 100 mm is written.
        let solid = [0.0, 0.0, 0.0, 40.0, 60.0, 100.0];
        let outcome = raw(&[node(ffi::NodeKind::Cuboid, 0, 0)], &solid).unwrap();
        assert_eq!(outcome.verdict, ffi::Verdict::Written);
        assert!(outcome.text.starts_with("ISO-10303-21;"));
    }

    /// A `std::exception` thrown by the shim itself takes the same road. A
    /// list of nodes that could not have come from a tree is refused by the
    /// shim's own checks, and reads no memory it was not given.
    #[test]
    fn nodes_that_are_not_a_tree_are_an_error() {
        let unit = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        let cuboid = || node(ffi::NodeKind::Cuboid, 0, 0);

        // A union of three solids where only one was made.
        assert_eq!(
            message(raw(&[cuboid(), node(ffi::NodeKind::Union, 3, 6)], &unit)),
            "a node combines more solids than were made before it"
        );
        // A cut with nothing to cut from.
        assert_eq!(
            message(raw(
                &[cuboid(), node(ffi::NodeKind::Difference, 1, 6)],
                &unit
            )),
            "a node cuts a solid that was not made before it"
        );
        // Two solids and nothing that combines them.
        assert_eq!(
            message(raw(&[cuboid(), cuboid()], &unit)),
            "a tree does not come down to one solid"
        );
        // No nodes at all.
        assert_eq!(
            message(raw(&[], &unit)),
            "a tree does not come down to one solid"
        );
        // A box whose numbers start one place too late, and one that names
        // numbers far past the end.
        for start in [1, usize::MAX] {
            assert_eq!(
                message(raw(&[node(ffi::NodeKind::Cuboid, 0, start)], &unit)),
                "a node names numbers that were not given"
            );
        }
        // An outline with more corners than there are numbers.
        assert_eq!(
            message(raw(&[node(ffi::NodeKind::Prism, usize::MAX, 0)], &unit)),
            "a prism's outline has too few corners, or more than were given"
        );
        // An intersection of nothing.
        assert_eq!(
            message(raw(&[node(ffi::NodeKind::Intersection, 0, 0)], &unit)),
            "a node is an intersection of nothing"
        );
        // A kind of node that does not exist.
        assert_eq!(
            message(raw(&[node(ffi::NodeKind { repr: 200 }, 0, 0)], &unit)),
            "a node is of a kind this shim does not know"
        );
        // A part that names more nodes than there are.
        let part = ffi::Part {
            name: "Raw",
            first_node: 1,
            nodes: 1,
            placement: STAY,
        };
        assert_eq!(
            message(call(&[part], &[cuboid()], &unit, TIME)),
            "a part names nodes that were not given"
        );
    }

    /// A move that is not a rotation is refused by `crate::check`. If one
    /// reached the shim all the same, it would not be applied: a mirror
    /// image and a doubling in size are both errors.
    #[test]
    fn a_move_that_is_not_a_rotation_is_an_error_in_the_shim_too() {
        let unit = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        let mirror = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0];
        let doubled = [2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0];
        let not_numbers = [f64::NAN; 12];

        for bad in [mirror, doubled, not_numbers] {
            let numbers: Vec<f64> = unit.iter().chain(&bad).copied().collect();
            let nodes = [
                node(ffi::NodeKind::Cuboid, 0, 0),
                node(ffi::NodeKind::Moved, 0, 6),
            ];
            assert_eq!(
                message(raw(&nodes, &numbers)),
                "a move is not a rotation and a shift"
            );

            let part = ffi::Part {
                name: "Raw",
                first_node: 0,
                nodes: 1,
                placement: bad,
            };
            assert_eq!(
                message(call(&[part], &nodes[..1], &unit, TIME)),
                "a move is not a rotation and a shift"
            );
        }
    }

    /// A shape OpenCASCADE builds and then calls invalid is `InvalidSolid`,
    /// with OpenCASCADE's own names for what is wrong, and no file.
    ///
    /// The outline here crosses itself: (0, 0), (10, 10), (10, 0), (0, 10)
    /// is a bow tie. `crate::check` refuses it, because kerf-geom allows
    /// only an outline that bulges outward everywhere, so it is handed to
    /// [`export`] directly. No input that passes the checks is known to end
    /// here: this is the net under them.
    ///
    /// The reason is pinned as OpenCASCADE 7.9.3 gives it, so that a change
    /// is noticed.
    #[test]
    fn a_shape_opencascade_calls_invalid_is_an_error() {
        let bow_tie = SolidMm::Prism {
            axis: kerf_core::Axis::Z,
            outline: vec![[0.0, 0.0], [10.0, 10.0], [10.0, 0.0], [0.0, 10.0]],
            from: 0.0,
            to: 20.0,
        };
        let part = StepPart {
            name: "Bow tie",
            solid: &bow_tie,
            placement: RigidMm::IDENTITY,
        };
        let header = StepHeader { time_stamp: TIME };

        assert_eq!(
            export(&[part], &header),
            Err(StepError::InvalidSolid {
                part: "Bow tie".to_owned(),
                reason: "BRepCheck_SelfIntersectingWire, BRepCheck_UnorientableShape".to_owned(),
            })
        );
        // The checks refuse it first when it comes in by the front door.
        assert!(matches!(
            crate::export_step(&[part], &header),
            Err(StepError::InvalidInput(_))
        ));

        // The process is still alive, and a good prism is written: the
        // right triangle (0, 0), (30, 0), (0, 60) pushed 40 mm is
        // 30 x 60 / 2 x 40 = 36,000 mm3.
        let triangle = SolidMm::Prism {
            axis: kerf_core::Axis::Z,
            outline: vec![[0.0, 0.0], [30.0, 0.0], [0.0, 60.0]],
            from: 0.0,
            to: 40.0,
        };
        let part = StepPart {
            name: "Triangle",
            solid: &triangle,
            placement: RigidMm::IDENTITY,
        };
        let file = export(&[part], &header).unwrap();
        assert!((file.parts[0].volume_mm3 - 36_000.0).abs() <= 1e-9 * 36_000.0);
    }

    /// The flattened form of a small tree, written out by hand.
    ///
    /// The tree is a box with a moved box cut out of it:
    ///
    /// ```text
    /// Difference(Cuboid A, [Moved(Cuboid B, M)])
    /// ```
    ///
    /// In postfix order that is A, B, the move, the cut. A's six numbers
    /// come first, then B's six, then the move's twelve; the cut has none,
    /// and points past the end.
    #[test]
    fn a_tree_is_flattened_in_postfix_order() {
        let quarter_turn = RigidMm {
            rotation: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            translation: [50.0, 60.0, 70.0],
        };
        let tree = SolidMm::Difference(
            Box::new(SolidMm::Cuboid {
                min: [0.0, 0.0, 0.0],
                max: [40.0, 40.0, 40.0],
            }),
            vec![SolidMm::Moved(
                Box::new(SolidMm::Cuboid {
                    min: [1.0, 2.0, 3.0],
                    max: [4.0, 5.0, 6.0],
                }),
                quarter_turn,
            )],
        );

        let (mut nodes, mut numbers) = (Vec::new(), Vec::new());
        flatten(&tree, &mut nodes, &mut numbers);

        let listed: Vec<(ffi::NodeKind, usize, usize)> = nodes
            .iter()
            .map(|node| (node.kind, node.count, node.numbers))
            .collect();
        assert_eq!(
            listed,
            [
                (ffi::NodeKind::Cuboid, 0, 0),
                (ffi::NodeKind::Cuboid, 0, 6),
                (ffi::NodeKind::Moved, 0, 12),
                (ffi::NodeKind::Difference, 1, 24),
            ]
        );
        assert_eq!(
            numbers,
            [
                0.0, 0.0, 0.0, 40.0, 40.0, 40.0, // A
                1.0, 2.0, 3.0, 4.0, 5.0, 6.0, // B
                0.0, -1.0, 0.0, 50.0, // the move's first row and its shift
                1.0, 0.0, 0.0, 60.0, //
                0.0, 0.0, 1.0, 70.0,
            ]
        );
    }

    /// A prism's outline becomes points in space by kerf-geom's table, and
    /// the push runs along the prism's axis.
    ///
    /// Along Y the outline's two coordinates are Z and X, in that order. So
    /// the corner (7, 9) of a prism from Y = 2 to Y = 5 is the point
    /// X = 9, Y = 2, Z = 7, and the push is 5 - 2 = 3 along Y.
    #[test]
    fn a_prism_is_flattened_into_points_and_a_push() {
        let tree = SolidMm::Prism {
            axis: kerf_core::Axis::Y,
            outline: vec![[7.0, 9.0], [17.0, 9.0], [7.0, 19.0]],
            from: 2.0,
            to: 5.0,
        };

        let (mut nodes, mut numbers) = (Vec::new(), Vec::new());
        flatten(&tree, &mut nodes, &mut numbers);

        assert_eq!(nodes.len(), 1);
        assert_eq!(
            (nodes[0].kind, nodes[0].count, nodes[0].numbers),
            (ffi::NodeKind::Prism, 3, 0)
        );
        assert_eq!(
            numbers,
            [
                9.0, 2.0, 7.0, // (7, 9)
                9.0, 2.0, 17.0, // (17, 9)
                19.0, 2.0, 7.0, // (7, 19)
                0.0, 3.0, 0.0, // the push
            ]
        );
    }
}
