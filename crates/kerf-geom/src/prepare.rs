// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What every kernel adapter does before its library sees a tree.
//!
//! A [`SolidMm`] is unchecked: any number may be in it. A crash inside a C++
//! library cannot be caught, so a tree is checked here first, and every
//! adapter refuses the same trees for the same reasons.
//!
//! The simple shapes become meshes here too. Every kernel then starts from
//! the same corners and the same triangles, and a corner keeps exactly the
//! float [`crate::Solid::to_mm`] gave it. Two faces that are flush in the
//! tree are bit for bit flush in what the library is handed.

use kerf_core::Axis;

use crate::{KernelError, Mesh, RigidMm, SolidMm, outline_point};

/// How deep a tree may be nested, counting the tree itself as level one.
///
/// Adapters walk a tree by recursion, and a stack that runs out ends the
/// process without an error. What a stack holds depends on the build: in
/// a debug build the Manifold adapter overflows the 2 MiB stack of a
/// default thread at some hundreds of levels, and in a release build at
/// some thousands. So the limit is set where a debug build on a default
/// thread has room to spare, and `tests/kernel_contract.rs` evaluates
/// trees of exactly this depth on each kernel, nested each of the five
/// ways a tree can be, on a default test thread: every debug run of the
/// tests proves the limit. Raise it only with that test passing.
///
/// What the limit needs was measured on those five trees in a debug build,
/// each run on threads with smaller and smaller stacks. The smallest stack,
/// in steps of 16 KiB, on which a tree 128 levels deep is evaluated:
///
/// | Nested through | Manifold | boolmesh (tests only) |
/// | --- | --- | --- |
/// | a member of a union | 592 KiB | 656 KiB |
/// | a member of an intersection | 592 KiB | 656 KiB |
/// | a cut | 576 KiB | 656 KiB |
/// | the stock of a difference | 400 KiB | 512 KiB |
/// | what a move moves | 400 KiB | 480 KiB |
///
/// So the adapter Kerf ships needs about 0.6 MiB at the limit, and a 2 MiB
/// thread has about 3.4 times that. A caller on a smaller stack has less:
/// 1 MiB is about 1.7 times the need, and no test runs on a stack smaller
/// than 2 MiB. The review of milestone 0 measured the same to within one
/// step, and found that Manifold's need does not grow with the size of the
/// meshes at the bottom of the tree.
///
/// A part with every cut nested inside the one before is as deep as it
/// has cuts, a few dozen.
pub const MAX_DEPTH: usize = 128;

/// The largest size any one number in a tree may have, as the float a
/// kernel is handed: 2^40 nanometres in millimetres, about 1.1 km. It is
/// [`crate::MAX_COORDINATE`] as [`crate::Solid::to_mm`] writes it, and the
/// one place this number is written as a float.
///
/// No corner of a [`crate::Solid`] is further from the origin along an
/// axis. Up to here two corners a nanometre apart are different floats, and
/// no product of three sizes comes near the largest float, so nothing a
/// library works out from the corners can overflow.
///
/// **It bounds each number, not where a move puts a corner.** The corners
/// of a shape and the shift of a move are each held to it, one number at a
/// time. A shape at the edge under a move to the edge passes
/// [`check_tree`] and ends up twice as far out, and each further move can
/// add as much again. A tree has at most [`MAX_DEPTH`] - 1 = 127 moves
/// above a shape. A corner is at most sqrt(3) x 1.1 km from the origin, a
/// turn keeps that distance to within the slack of a move, and a shift
/// adds at most sqrt(3) x 1.1 km, so no corner ends up more than 128 x
/// sqrt(3) x 1.1 km, about 244 km, from the origin. A float step there is
/// 2^-25 mm, a thirtieth of a nanometre, so two corners a nanometre apart
/// are still different floats.
///
/// **What a float tells apart is not what a kernel tells apart.** The
/// default kernel works to about 1e-12 of the largest coordinate in an
/// operation (`src/manifold.rs`). At this limit that is 1.1e-6 mm, one
/// nanometre, where a float step is 2.3e-10 mm. The review of milestone 0
/// measured what that does. A pocket 1 nm deep in the face of a 100 mm
/// cube is cut with the cube 0.1 m, 10 m, 100 m and 500 m from the
/// origin; at this limit the default kernel hands back the cube whole, as
/// a sound mesh and with no error. A pocket 2 nm deep is cut there too.
/// And of 400 random trees of boxes on a grid of 0.95 nm, placed 1,048 m
/// from the origin, 108 came back wrong with no error, 68 as nothing where
/// wood should be left and 40 with the wrong volume; on a grid of 1 mm in
/// the same place all 400 were right. No part is a
/// kilometre from the origin and no cut is a nanometre deep, so nothing a
/// user does meets this. The kernels are tested out to 10 m from the
/// origin, not out to this limit.
pub const MAX_COORDINATE_MM: f64 = 1_099_511.627_776;

/// How far a move may be from a rotation. The rows of a rotation written in
/// floats miss length one and a right angle by about 1e-16, and a product of
/// many rotations by a little more. A matrix that misses by 1e-9 would change
/// a size by a nanometre in every metre, which is a whole step of the grid,
/// so it is not a rotation that went slightly wrong: it is something else.
const ROTATION_SLACK: f64 = 1e-9;

fn invalid(why: impl Into<String>) -> KernelError {
    KernelError::InvalidTree(why.into())
}

/// Refuses a number that is not finite or is out of reach. `what` starts the
/// message, and names the thing the numbers belong to.
fn check_numbers(what: &str, values: impl IntoIterator<Item = f64>) -> Result<(), KernelError> {
    for value in values {
        if !value.is_finite() {
            return Err(invalid(format!("{what} that is not a finite number")));
        }
        if value.abs() > MAX_COORDINATE_MM {
            return Err(invalid(format!("{what} more than 2^40 nm from the origin")));
        }
    }
    Ok(())
}

/// Checks that `solid` means something.
///
/// A building block for kernel adapters; nothing else needs it.
///
/// An adapter calls this before anything else, so that no library is handed
/// a tree it was not written for.
///
/// # Errors
///
/// Returns [`KernelError::InvalidTree`] if the tree holds a number that is
/// not finite or is larger than [`MAX_COORDINATE_MM`] either way, a box
/// with no size along an axis, a prism with no length or with an outline
/// that fails the test below, an intersection of nothing, a move that is
/// not a rotation and a shift, or more than [`MAX_DEPTH`] levels of
/// nesting.
///
/// # The test an outline has to pass
///
/// At every corner the outline must turn left, and it must go around once.
/// The turn at a corner is worked out in floats from that corner and its
/// two neighbours as they are given: two differences along each axis, two
/// products and their difference, each rounded. It has to come out above
/// zero. Going around once is judged from the signs of the steps along
/// each axis, which is exact.
///
/// Where every difference and product is exact, as with corners on whole
/// millimetres, that is the rule "convex, counter-clockwise, no three
/// corners in a line". Elsewhere the rounding goes both ways:
///
/// - An outline that is convex by less than the rounding can be refused.
///   See the sliver below.
/// - An outline with three corners exactly in a line can pass, because the
///   turn there comes out a little above zero instead of zero. The corners
///   (0.1, 0), (0.4, 1.2), (0.1, 0.3) and (0, 0) do: the second is four
///   times the third, as floats too, so those two and the last are in a
///   line, and the turn at the third comes out at 1.4e-17, one step of a
///   float the size of the two products. A kernel is then handed a corner
///   in the middle of a straight side. The review of milestone 0 ran both
///   kernels on this outline, alone, cut from a cube and joined to one,
///   and each gave a sound mesh of the right volume; no test here holds
///   that. The same corners in whole nanometres are refused by
///   [`crate::Prism::new`], which works exactly.
///
/// So what is refused is an outline whose turn, as worked out here, is
/// zero or below at some corner, or that does not go around once. That is
/// not every outline an exact rule would refuse, and it is some that an
/// exact rule would take.
///
/// # A `Solid` that does not pass
///
/// A [`crate::Solid`] made by the checked constructors and turned into
/// millimetres by [`crate::Solid::to_mm`] passes, with three exceptions.
/// Each is refused here with the typed error, and none can panic:
///
/// - **Too deep.** Nothing limits how deep a `Solid` is nested. Trees are
///   built by Kerf's own code from a part and its joints, a few levels
///   deep, and are never read from a file; the limit is enforced here,
///   where a tree is evaluated. A tree some thousand levels deep does not
///   get this far: [`crate::Solid::to_mm`] goes down it by recursion and
///   runs out of stack first (see [`crate::Solid`]).
/// - **An intersection of nothing.** `Solid::Intersection` can hold an
///   empty list, which has no meaning.
/// - **A sliver of a prism.** [`crate::Prism::new`] judges an outline
///   exactly, in whole nanometres. Here it is judged as the kernel will
///   see it, in floats, with products that are rounded. An outline that
///   is convex by less than that rounding can be refused.
pub fn check_tree(solid: &SolidMm) -> Result<(), KernelError> {
    check_node(solid, 1)
}

fn check_node(solid: &SolidMm, depth: usize) -> Result<(), KernelError> {
    if depth > MAX_DEPTH {
        return Err(invalid(format!(
            "it is nested more than {MAX_DEPTH} levels deep"
        )));
    }
    let check_all = |solids: &[SolidMm]| {
        solids
            .iter()
            .try_for_each(|inner| check_node(inner, depth + 1))
    };
    match solid {
        SolidMm::Cuboid { min, max } => check_cuboid(*min, *max),
        SolidMm::Prism {
            outline, from, to, ..
        } => check_prism(outline, *from, *to).map(|_corners| ()),
        SolidMm::Union(solids) => check_all(solids),
        SolidMm::Difference(from, cuts) => {
            check_node(from, depth + 1)?;
            check_all(cuts)
        }
        SolidMm::Intersection(solids) => {
            if solids.is_empty() {
                return Err(invalid("it has an intersection of nothing"));
            }
            check_all(solids)
        }
        SolidMm::Moved(inner, rigid) => {
            check_rigid(rigid)?;
            check_node(inner, depth + 1)
        }
    }
}

fn check_cuboid(min: [f64; 3], max: [f64; 3]) -> Result<(), KernelError> {
    check_numbers("a box has a corner", min.into_iter().chain(max))?;
    for (index, axis) in [Axis::X, Axis::Y, Axis::Z].into_iter().enumerate() {
        if max[index] <= min[index] {
            return Err(invalid(format!("a box has no size along {axis:?}")));
        }
    }
    Ok(())
}

/// Which way two steps turn: positive for left, negative for right, zero for
/// straight on. Judged in floats, as the library will see the corners.
fn turn(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    let (first, second) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
    first[0] * second[1] - first[1] * second[0]
}

/// How often a cycle of numbers changes sign, leaving zeros out.
fn sign_changes(values: impl Iterator<Item = f64>) -> usize {
    let positive: Vec<bool> = values
        .filter(|value| *value != 0.0)
        .map(|value| value > 0.0)
        .collect();
    (0..positive.len())
        .filter(|index| positive[*index] != positive[(index + 1) % positive.len()])
        .count()
}

/// The rules of [`crate::Prism::new`], judged on floats and so with
/// rounding: [`check_tree`] says what that lets through and what it keeps
/// out. Returns the number of corners: a prism's two rings of them are
/// indexed with 32 bits, which bounds the outline.
fn check_prism(outline: &[[f64; 2]], from: f64, to: f64) -> Result<u32, KernelError> {
    check_numbers(
        "a prism has a coordinate",
        outline.iter().flatten().copied().chain([from, to]),
    )?;
    let corners = outline.len();
    if corners < 3 {
        return Err(invalid(format!(
            "an outline has {corners} corners and needs at least three"
        )));
    }
    let count = u32::try_from(corners)
        .ok()
        .filter(|count| *count <= u32::MAX / 2)
        .ok_or_else(|| {
            invalid(format!(
                "an outline has {corners} corners, which is too many"
            ))
        })?;
    if to <= from {
        return Err(invalid("a prism ends at or before where it starts"));
    }

    let corner = |index: usize| outline[index % corners];
    let turns_left =
        (0..corners).all(|index| turn(corner(index), corner(index + 1), corner(index + 2)) > 0.0);
    // Turning left at every corner is not enough: a five-pointed star drawn
    // in one stroke does that too, and goes around twice. An outline that
    // goes around once heads back exactly twice along each axis.
    let step_along = |coordinate: usize| {
        (0..corners).map(move |index| corner(index + 1)[coordinate] - corner(index)[coordinate])
    };
    let once_around = sign_changes(step_along(0)) == 2 && sign_changes(step_along(1)) == 2;
    if turns_left && once_around {
        Ok(count)
    } else {
        Err(invalid(
            "an outline is not convex and counter-clockwise, or has three corners in a line",
        ))
    }
}

fn check_rigid(rigid: &RigidMm) -> Result<(), KernelError> {
    let rows = rigid.rotation;
    check_numbers(
        "a move has a number",
        rows.into_iter().flatten().chain(rigid.translation),
    )?;
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let rows_are_square = (0..3).all(|first| {
        (0..3).all(|second| {
            let wanted = if first == second { 1.0 } else { 0.0 };
            (dot(rows[first], rows[second]) - wanted).abs() <= ROTATION_SLACK
        })
    });
    // Rows of length one at right angles leave two cases: a rotation, where
    // the third row is the cross product of the first two, and a mirror
    // image, where it is the opposite.
    let cross = [
        rows[0][1] * rows[1][2] - rows[0][2] * rows[1][1],
        rows[0][2] * rows[1][0] - rows[0][0] * rows[1][2],
        rows[0][0] * rows[1][1] - rows[0][1] * rows[1][0],
    ];
    if rows_are_square && dot(cross, rows[2]) > 0.0 {
        Ok(())
    } else {
        Err(invalid("a move is not a rotation and a shift"))
    }
}

/// An axis-aligned box as eight corners and twelve triangles.
///
/// A building block for kernel adapters; nothing else needs it.
///
/// Corner `i` is at `max` along X if bit 0 of `i` is set, along Y for bit 1
/// and along Z for bit 2, and at `min` otherwise. Every coordinate of the
/// mesh is one of the six numbers given, unchanged.
///
/// # Errors
///
/// Returns [`KernelError::InvalidTree`] if a corner is not finite or is out
/// of reach, or the box has no size along an axis.
pub fn cuboid_mesh(min: [f64; 3], max: [f64; 3]) -> Result<Mesh, KernelError> {
    check_cuboid(min, max)?;
    let positions = (0..8)
        .map(|corner| {
            [
                if corner & 1 == 0 { min[0] } else { max[0] },
                if corner & 2 == 0 { min[1] } else { max[1] },
                if corner & 4 == 0 { min[2] } else { max[2] },
            ]
        })
        .collect();
    let triangles = vec![
        // Z low, seen from below
        [0, 2, 1],
        [1, 2, 3],
        // Z high
        [4, 5, 6],
        [5, 7, 6],
        // Y low
        [0, 1, 4],
        [1, 5, 4],
        // Y high
        [2, 6, 3],
        [3, 6, 7],
        // X low
        [0, 4, 2],
        [2, 4, 6],
        // X high
        [1, 3, 5],
        [3, 7, 5],
    ];
    Ok(Mesh {
        positions,
        triangles,
    })
}

/// A convex outline pushed along `axis`, as a mesh.
///
/// A building block for kernel adapters; nothing else needs it.
///
/// An outline of `n` corners gives `2n` corners: the outline at `from`, then
/// the outline at `to`, each placed by [`outline_point`]. The two ends are
/// fans of `n - 2` triangles from the first corner, and each side is two
/// triangles.
///
/// # Errors
///
/// Returns [`KernelError::InvalidTree`] if a number is not finite or is out
/// of reach, the outline has fewer than three corners or fails the test
/// that [`check_tree`] describes, or `to` is not above `from`. That test is
/// made in floats: the outline must turn left at every corner, seen from
/// the positive end of `axis`, and go around once. It refuses an outline
/// that is not convex or is clockwise. Three corners in a line are refused
/// where the arithmetic is exact, and can pass where it is rounded; the
/// mesh then has a corner in the middle of a straight side, and two of its
/// side faces lie in one plane.
pub fn prism_mesh(
    axis: Axis,
    outline: &[[f64; 2]],
    from: f64,
    to: f64,
) -> Result<Mesh, KernelError> {
    let count = check_prism(outline, from, to)?;
    let ring = |along: f64| {
        outline
            .iter()
            .map(move |corner| outline_point(axis, *corner, along))
    };
    let positions = ring(from).chain(ring(to)).collect();

    // Corner `i` of the outline is `i` at the low end and `count + i` at the
    // high end. The outline is counter-clockwise seen from the high end, so
    // the high fan keeps that order and the low fan reverses it.
    let high_end = (1..count - 1).map(|index| [count, count + index, count + index + 1]);
    let low_end = (1..count - 1).map(|index| [0, index + 1, index]);
    // Walking the outline counter-clockwise keeps the inside on the left, so
    // the outside of each side is on the right.
    let sides = (0..count).flat_map(|index| {
        let next = (index + 1) % count;
        [
            [index, next, count + next],
            [index, count + next, count + index],
        ]
    });
    Ok(Mesh {
        positions,
        triangles: low_end.chain(high_end).chain(sides).collect(),
    })
}

#[cfg(test)]
mod tests {
    use kerf_core::{Length, Point3};

    use super::*;
    use crate::{Cuboid, Kernel, MAX_COORDINATE, Prism, Solid, check_mesh};

    fn reason(result: Result<(), KernelError>) -> String {
        match result {
            Err(KernelError::InvalidTree(why)) => why,
            other => panic!("expected an invalid tree, got {other:?}"),
        }
    }

    fn unit_box() -> SolidMm {
        SolidMm::Cuboid {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        }
    }

    fn prism_along_z(outline: Vec<[f64; 2]>) -> SolidMm {
        SolidMm::Prism {
            axis: Axis::Z,
            outline,
            from: 0.0,
            to: 1.0,
        }
    }

    /// A turn of `degrees` about Z, and a shift.
    fn about_z(degrees: f64) -> RigidMm {
        let (sin, cos) = degrees.to_radians().sin_cos();
        RigidMm {
            rotation: [[cos, -sin, 0.0], [sin, cos, 0.0], [0.0, 0.0, 1.0]],
            translation: [5.0, -6.0, 7.0],
        }
    }

    /// From -19 to -9, from 0.5 to 20.5 and from 0 to 30: 10 x 20 x 30 mm =
    /// 6,000 mm3. Every number here is exact in a float, so the volume is
    /// too.
    #[test]
    fn a_box_mesh_is_one_sound_body() {
        let mesh = cuboid_mesh([-19.0, 0.5, 0.0], [-9.0, 20.5, 30.0]).unwrap();
        assert_eq!(mesh.positions.len(), 8);
        assert_eq!(mesh.triangles.len(), 12);
        let report = check_mesh(&mesh);
        assert!(report.is_valid());
        assert_eq!(report.bodies, 1);
        assert_eq!(report.zero_area_triangles, 0);
        assert_eq!(report.volume_mm3, 6000.0);
    }

    /// 19.05, 0.1 and 88.9 are not exact in a float. Whatever float each
    /// became, the mesh must carry those same bits: this is what keeps a
    /// flush face flush.
    #[test]
    fn a_box_mesh_keeps_the_bits_of_its_corners() {
        let (min, max) = ([-19.05, 0.1, 0.0], [19.05, 88.9, 609.6]);
        let mesh = cuboid_mesh(min, max).unwrap();
        for (corner, position) in mesh.positions.iter().enumerate() {
            for axis in 0..3 {
                let wanted = if (corner >> axis) & 1 == 0 {
                    min[axis]
                } else {
                    max[axis]
                };
                assert_eq!(position[axis].to_bits(), wanted.to_bits());
            }
        }
    }

    /// A right triangle with legs 3 and 4 has area 6. Pushed 10 along the
    /// axis it holds 60 mm3: positive whichever axis, so the triangles face
    /// outwards for all three.
    #[test]
    fn a_prism_mesh_is_sound_along_every_axis() {
        let outline = [[0.0, 0.0], [3.0, 0.0], [0.0, 4.0]];
        for axis in [Axis::X, Axis::Y, Axis::Z] {
            let mesh = prism_mesh(axis, &outline, -2.0, 8.0).unwrap();
            assert_eq!(mesh.positions.len(), 6);
            // One triangle at each end and two on each of three sides.
            assert_eq!(mesh.triangles.len(), 8);
            let report = check_mesh(&mesh);
            assert!(report.is_valid(), "{axis:?}");
            assert_eq!(report.bodies, 1);
            assert_eq!(report.volume_mm3, 60.0, "{axis:?}");
        }
        // The outline lies across the axis: along X it is in Y and Z.
        let along_x = prism_mesh(Axis::X, &outline, -2.0, 8.0).unwrap();
        assert_eq!(along_x.positions[1], [-2.0, 3.0, 0.0]);
        assert_eq!(along_x.positions[5], [8.0, 0.0, 4.0]);
    }

    /// A regular hexagon with corners 2 from its centre is six triangles of
    /// side 2, each of area sqrt(3), so 6 x 1.7320508076 = 10.3923048454.
    /// Pushed 5 along the axis: 51.961524227.
    #[test]
    fn a_six_sided_prism_has_fans_at_both_ends() {
        let outline: Vec<[f64; 2]> = (0..6)
            .map(|corner| {
                let (sin, cos) = (f64::from(corner) * 60.0).to_radians().sin_cos();
                [2.0 * cos, 2.0 * sin]
            })
            .collect();
        let mesh = prism_mesh(Axis::Y, &outline, 0.0, 5.0).unwrap();
        assert_eq!(mesh.positions.len(), 12);
        // Four triangles at each end and two on each of six sides.
        assert_eq!(mesh.triangles.len(), 20);
        let report = check_mesh(&mesh);
        assert!(report.is_valid());
        assert_eq!(report.bodies, 1);
        assert!((report.volume_mm3 - 51.961_524_227).abs() < 1e-9);
    }

    #[test]
    fn a_sound_tree_passes() {
        let tree = SolidMm::Difference(
            Box::new(SolidMm::Moved(Box::new(unit_box()), about_z(37.123))),
            vec![
                SolidMm::Union(vec![]),
                SolidMm::Intersection(vec![unit_box()]),
                prism_along_z(vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]),
            ],
        );
        assert_eq!(check_tree(&tree), Ok(()));
        assert_eq!(
            check_tree(&SolidMm::Moved(Box::new(unit_box()), RigidMm::IDENTITY)),
            Ok(())
        );
    }

    #[test]
    fn a_number_that_is_not_finite_is_refused_wherever_it_is() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let in_a_box = SolidMm::Cuboid {
                min: [0.0, 0.0, 0.0],
                max: [1.0, bad, 1.0],
            };
            assert_eq!(
                reason(check_tree(&in_a_box)),
                "a box has a corner that is not a finite number"
            );
            // Deep in a tree, under every kind of node.
            let deep = SolidMm::Union(vec![SolidMm::Intersection(vec![SolidMm::Difference(
                Box::new(unit_box()),
                vec![SolidMm::Moved(Box::new(in_a_box), RigidMm::IDENTITY)],
            )])]);
            assert!(check_tree(&deep).is_err());

            let in_an_outline = prism_along_z(vec![[0.0, 0.0], [1.0, bad], [0.0, 1.0]]);
            assert_eq!(
                reason(check_tree(&in_an_outline)),
                "a prism has a coordinate that is not a finite number"
            );
            let in_a_length = SolidMm::Prism {
                axis: Axis::X,
                outline: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
                from: 0.0,
                to: bad,
            };
            assert!(check_tree(&in_a_length).is_err());

            let mut turned = RigidMm::IDENTITY;
            turned.rotation[1][2] = bad;
            let mut shifted = RigidMm::IDENTITY;
            shifted.translation[0] = bad;
            for rigid in [turned, shifted] {
                assert_eq!(
                    reason(check_tree(&SolidMm::Moved(Box::new(unit_box()), rigid))),
                    "a move has a number that is not a finite number"
                );
            }
        }
    }

    /// 2^40 nm is 1,099,511,627,776 nm, which is 1,099,511.627776 mm.
    #[test]
    fn the_limits_are_the_numbers_they_say() {
        assert_eq!(MAX_COORDINATE, 1_099_511_627_776);
        assert_eq!(MAX_COORDINATE_MM.to_bits(), 1_099_511.627_776_f64.to_bits());
        assert_eq!(MAX_DEPTH, 128);
    }

    /// At the limit two corners one nanometre apart are still two floats, so
    /// a box one nanometre thick out there is a solid and a tree, at either
    /// end of the range.
    ///
    /// The limit in millimetres lies between 2^20 and 2^21, and a float has
    /// 52 bits below its leading one, so one float step there is 2^-32 mm,
    /// about 2.3e-10 mm. A nanometre is 1e-6 mm. Each corner is rounded by
    /// at most half a step, so the two floats are a nanometre apart to
    /// within one step.
    #[test]
    fn two_adjacent_nanometres_at_the_limit_stay_distinct() {
        let step = 2.0_f64.powi(-32);
        assert_eq!(MAX_COORDINATE_MM.next_up() - MAX_COORDINATE_MM, step);
        let far = MAX_COORDINATE;
        for (low, high) in [(far - 1, far), (-far, 1 - far)] {
            let thin: Solid = Cuboid::new(
                Point3::from_nm(low, low, low),
                Point3::from_nm(high, high, high),
            )
            .unwrap()
            .into();
            let SolidMm::Cuboid { min, max } = thin.to_mm() else {
                panic!("a box stays a box");
            };
            for (low_mm, high_mm) in min.iter().zip(&max) {
                assert!(low_mm < high_mm, "{low} and {high} nm became one float");
                assert!(((high_mm - low_mm) - 1e-6).abs() <= step);
            }
            assert_eq!(check_tree(&thin.to_mm()), Ok(()));
        }
    }

    /// A triangle that is convex in whole nanometres and a sliver in floats.
    ///
    /// Its corners are (0, 0), (F59, F58) and (F58, F57) nanometres, where
    /// F57 = 365,435,296,162, F58 = 591,286,729,879 and F59 =
    /// 956,722,026,041 are three Fibonacci numbers in a row. Twice its area
    /// is F59 x F57 - F58 x F58, which is 1 by Cassini's identity: half a
    /// square nanometre, with sides of about 1.1 km and 0.7 km.
    ///
    /// `Prism::new` works that out exactly and takes the outline. In
    /// millimetres the two products are about 3.5e11 each and differ by
    /// 1e-12, far less than their rounding, so the check on floats cannot see
    /// that the outline is convex. It refuses it with the typed error, and
    /// so does the kernel: nothing panics.
    #[test]
    fn a_sliver_that_is_convex_in_nanometres_is_refused_in_floats() {
        let (f57, f58, f59): (i64, i64, i64) = (365_435_296_162, 591_286_729_879, 956_722_026_041);
        assert_eq!(f57 + f58, f59);
        assert_eq!(
            i128::from(f59) * i128::from(f57) - i128::from(f58) * i128::from(f58),
            1
        );
        assert!(f59 <= MAX_COORDINATE);
        let nm = Length::from_nm;
        let sliver: Solid = Prism::new(
            Axis::Z,
            vec![[nm(0), nm(0)], [nm(f59), nm(f58)], [nm(f58), nm(f57)]],
            nm(0),
            nm(1_000_000),
        )
        .unwrap()
        .into();
        let why = "an outline is not convex and counter-clockwise, or has three corners in a line";
        assert_eq!(reason(check_tree(&sliver.to_mm())), why);
        assert_eq!(
            crate::default_kernel().evaluate(&sliver.to_mm()),
            Err(KernelError::InvalidTree(why.to_owned()))
        );
    }

    /// The reach is written here as a float. It must be the float that the
    /// one conversion gives for the furthest corner a solid may have.
    #[test]
    fn the_reach_is_the_furthest_corner_of_a_solid_in_millimetres() {
        let furthest = Length::from_nm(MAX_COORDINATE);
        let solid: Solid =
            Cuboid::new(Point3::default(), Point3::new(furthest, furthest, furthest))
                .unwrap()
                .into();
        let SolidMm::Cuboid { max, .. } = solid.to_mm() else {
            panic!("a box stays a box");
        };
        assert_eq!(max.map(f64::to_bits), [MAX_COORDINATE_MM.to_bits(); 3]);
        assert_eq!(check_tree(&solid.to_mm()), Ok(()));
    }

    /// The next float past the reach is refused, and so is anything near the
    /// largest float, where the products a library forms would overflow.
    #[test]
    fn a_number_out_of_reach_is_refused() {
        for bad in [MAX_COORDINATE_MM.next_up(), 1e308] {
            let in_a_box = SolidMm::Cuboid {
                min: [-bad, 0.0, 0.0],
                max: [1.0, 1.0, 1.0],
            };
            assert_eq!(
                reason(check_tree(&in_a_box)),
                "a box has a corner more than 2^40 nm from the origin"
            );
            let in_an_outline = prism_along_z(vec![[0.0, 0.0], [bad, 0.0], [0.0, 1.0]]);
            assert_eq!(
                reason(check_tree(&in_an_outline)),
                "a prism has a coordinate more than 2^40 nm from the origin"
            );
            let mut shifted = RigidMm::IDENTITY;
            shifted.translation[2] = -bad;
            assert_eq!(
                reason(check_tree(&SolidMm::Moved(Box::new(unit_box()), shifted))),
                "a move has a number more than 2^40 nm from the origin"
            );
        }
        let at_the_edge = SolidMm::Cuboid {
            min: [-MAX_COORDINATE_MM; 3],
            max: [MAX_COORDINATE_MM; 3],
        };
        assert_eq!(check_tree(&at_the_edge), Ok(()));
    }

    #[test]
    fn a_box_needs_a_size_along_every_axis() {
        let flat = SolidMm::Cuboid {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 0.0],
        };
        assert_eq!(reason(check_tree(&flat)), "a box has no size along Z");
        let inside_out = SolidMm::Cuboid {
            min: [1.0, 0.0, 0.0],
            max: [0.0, 1.0, 1.0],
        };
        assert_eq!(reason(check_tree(&inside_out)), "a box has no size along X");
        assert!(cuboid_mesh([0.0, 2.0, 0.0], [1.0, 1.0, 1.0]).is_err());
    }

    #[test]
    fn an_outline_follows_the_rules_of_the_exact_prism() {
        let refused = |outline: &[[f64; 2]]| reason(check_tree(&prism_along_z(outline.to_vec())));
        let not_convex =
            "an outline is not convex and counter-clockwise, or has three corners in a line";

        assert_eq!(
            refused(&[[0.0, 0.0], [1.0, 0.0]]),
            "an outline has 2 corners and needs at least three"
        );
        // Clockwise: `Solid::to_mm` never gives this, and its triangles
        // would face inwards.
        assert_eq!(refused(&[[0.0, 1.0], [1.0, 0.0], [0.0, 0.0]]), not_convex);
        // An L turns right at its inside corner.
        assert_eq!(
            refused(&[
                [0.0, 0.0],
                [4.0, 0.0],
                [4.0, 2.0],
                [2.0, 2.0],
                [2.0, 4.0],
                [0.0, 4.0]
            ]),
            not_convex
        );
        // Three corners in a line.
        assert_eq!(
            refused(&[[0.0, 0.0], [2.0, 0.0], [4.0, 0.0], [0.0, 3.0]]),
            not_convex
        );
        // The same corner three times: no outline at all.
        assert_eq!(refused(&[[1.0, 1.0], [1.0, 1.0], [1.0, 1.0]]), not_convex);
        // A five-pointed star drawn in one stroke turns left at every corner
        // and goes around twice.
        let pentagon = [
            [100.0, 0.0],
            [31.0, 95.0],
            [-81.0, 59.0],
            [-81.0, -59.0],
            [31.0, -95.0],
        ];
        assert_eq!(check_tree(&prism_along_z(pentagon.to_vec())), Ok(()));
        let star = [
            pentagon[0],
            pentagon[2],
            pentagon[4],
            pentagon[1],
            pentagon[3],
        ];
        assert_eq!(refused(&star), not_convex);

        let no_length = SolidMm::Prism {
            axis: Axis::Y,
            outline: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
            from: 2.0,
            to: 2.0,
        };
        assert_eq!(
            reason(check_tree(&no_length)),
            "a prism ends at or before where it starts"
        );
        assert!(prism_mesh(Axis::Y, &[[0.0, 0.0], [1.0, 0.0]], 0.0, 1.0).is_err());
    }

    #[test]
    fn an_intersection_of_nothing_is_refused_and_a_union_of_nothing_is_not() {
        assert_eq!(check_tree(&SolidMm::Union(vec![])), Ok(()));
        assert_eq!(
            reason(check_tree(&SolidMm::Intersection(vec![]))),
            "it has an intersection of nothing"
        );
        // Also when it is a cut from an empty solid, which a kernel could
        // answer without ever looking at the cut.
        let hidden = SolidMm::Difference(
            Box::new(SolidMm::Union(vec![])),
            vec![SolidMm::Intersection(vec![])],
        );
        assert!(check_tree(&hidden).is_err());
    }

    #[test]
    fn a_move_must_be_a_rotation() {
        let moved = |rotation: [[f64; 3]; 3]| {
            check_tree(&SolidMm::Moved(
                Box::new(unit_box()),
                RigidMm {
                    rotation,
                    translation: [0.0, 0.0, 0.0],
                },
            ))
        };
        let refused = "a move is not a rotation and a shift";

        // A quarter turn about Z, and a turn by an angle that is not exact.
        assert_eq!(
            moved([[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]),
            Ok(())
        );
        assert_eq!(moved(about_z(37.123).rotation), Ok(()));
        // A mirror image: every row has length one and they are at right
        // angles, but it turns a solid inside out.
        assert_eq!(
            reason(moved([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]])),
            refused
        );
        // Twice the size.
        assert_eq!(
            reason(moved([[2.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 2.0]])),
            refused
        );
        // A shear: rows of length one that are not at right angles.
        assert_eq!(
            reason(moved([[1.0, 0.0, 0.0], [0.6, 0.8, 0.0], [0.0, 0.0, 1.0]])),
            refused
        );
        // Everything squashed flat.
        assert_eq!(reason(moved([[0.0; 3]; 3])), refused);
        // One part in a million too long is refused. One part in a million
        // million is the rounding of a real rotation, and passes.
        assert_eq!(
            reason(moved([
                [1.000_001, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0]
            ])),
            refused
        );
        assert_eq!(
            moved([[1.0 + 1e-12, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
            Ok(())
        );
    }

    /// The slack is 1e-9, held here from both sides: a miss of 0.999e-9
    /// passes and a miss of 1.001e-9 does not.
    ///
    /// **Rows off a right angle.** The rows (1, 0, 0), (e, 1, 0) and
    /// (0, 0, 1). The first two multiply to 1 x e + 0 x 1 + 0 x 0, which is
    /// e exactly, where rows at right angles give 0. The second row times
    /// itself is e x e + 1, and e x e is about 1e-18, far less than half a
    /// float step at one (1.1e-16), so in floats it is exactly 1. The
    /// matrix misses by e and by nothing else.
    ///
    /// **A row too long.** The first row (1 + d, 0, 0) times itself is
    /// 1 + 2 d + d x d: a miss of 2 d, to within the rounding of 1 + d and
    /// of the product, under two float steps at one, 4.4e-16. So d =
    /// 0.4995e-9 misses by 0.999e-9 and d = 0.5005e-9 by 1.001e-9, each
    /// 1e-12 from the slack: two thousand times that rounding.
    #[test]
    fn a_move_may_miss_a_rotation_by_the_slack_and_no_more() {
        let moved = |rotation: [[f64; 3]; 3]| {
            check_tree(&SolidMm::Moved(
                Box::new(unit_box()),
                RigidMm {
                    rotation,
                    translation: [0.0, 0.0, 0.0],
                },
            ))
        };
        let off_square = |e: f64| moved([[1.0, 0.0, 0.0], [e, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        let too_long = |d: f64| moved([[1.0 + d, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        let refused = Err(invalid("a move is not a rotation and a shift"));

        assert_eq!(off_square(0.999e-9), Ok(()));
        assert_eq!(off_square(1.001e-9), refused);
        // The other way off square misses by as much.
        assert_eq!(off_square(-0.999e-9), Ok(()));
        assert_eq!(off_square(-1.001e-9), refused);

        assert_eq!(too_long(0.4995e-9), Ok(()));
        assert_eq!(too_long(0.5005e-9), refused);
        // A row too short by the same.
        assert_eq!(too_long(-0.4995e-9), Ok(()));
        assert_eq!(too_long(-0.5005e-9), refused);
    }

    /// The reach holds each number in a tree, one at a time, and not where
    /// a move puts a corner.
    ///
    /// A 1 mm cube with its far corner at the reach along X, under a shift
    /// by the reach along X. Every number in the tree is within the reach,
    /// so the tree passes. The move puts the far corner at twice the reach,
    /// 2 x 1,099,511.627776 = 2,199,023.255552 mm, and the default kernel
    /// hands the cube back there. Taking 1 from the reach, and adding the
    /// reach to either, are exact in floats, so the cube is still exactly
    /// 1 mm3.
    #[test]
    fn the_reach_holds_each_number_and_not_where_a_move_puts_a_corner() {
        let reach = MAX_COORDINATE_MM;
        let twice = 2_199_023.255_552;
        assert_eq!(reach + reach, twice);

        let at_the_edge = SolidMm::Cuboid {
            min: [reach - 1.0, 0.0, 0.0],
            max: [reach, 1.0, 1.0],
        };
        let shift = RigidMm {
            translation: [reach, 0.0, 0.0],
            ..RigidMm::IDENTITY
        };
        assert_eq!(shift.apply([reach, 1.0, 1.0]), [twice, 1.0, 1.0]);

        let tree = SolidMm::Moved(Box::new(at_the_edge), shift);
        assert_eq!(check_tree(&tree), Ok(()));
        let mesh = crate::default_kernel().evaluate(&tree).unwrap();
        let report = check_mesh(&mesh);
        assert!(report.is_valid(), "{report:?}");
        assert_eq!(report.bodies, 1);
        assert_eq!(report.volume_mm3, 1.0);
        assert_eq!(
            mesh.bounds(),
            Some(([twice - 1.0, 0.0, 0.0], [twice, 1.0, 1.0]))
        );
    }

    /// A box under 127 nodes is 128 levels deep and passes. Under 128 nodes
    /// it is 129 deep and does not. A level counts the same along each of
    /// the five ways down a tree: into a member of a union, a member of an
    /// intersection, a cut, the stock of a difference, and what a move
    /// moves. A way that did not count would let a tree of any depth
    /// through to a kernel, which goes down it by recursion.
    #[test]
    fn a_tree_nested_too_deep_is_refused_whichever_way_it_is_nested() {
        type Wrap = fn(SolidMm) -> SolidMm;
        let ways: [(&str, Wrap); 5] = [
            ("a member of a union", |inner| SolidMm::Union(vec![inner])),
            ("a member of an intersection", |inner| {
                SolidMm::Intersection(vec![inner])
            }),
            ("a cut", |inner| {
                SolidMm::Difference(Box::new(unit_box()), vec![inner])
            }),
            // No cuts at all, so the stock is the only way down.
            ("the stock of a difference", |inner| {
                SolidMm::Difference(Box::new(inner), vec![])
            }),
            ("what a move moves", |inner| {
                SolidMm::Moved(Box::new(inner), RigidMm::IDENTITY)
            }),
        ];
        for (way, wrap) in ways {
            let nested = |levels: usize| (1..levels).fold(unit_box(), |inner, _| wrap(inner));
            assert_eq!(check_tree(&nested(MAX_DEPTH)), Ok(()), "through {way}");
            assert_eq!(
                check_tree(&nested(MAX_DEPTH + 1)),
                Err(invalid("it is nested more than 128 levels deep")),
                "through {way}"
            );
        }
    }
}
