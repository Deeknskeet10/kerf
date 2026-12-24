// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Manifold library as a [`Kernel`], through the `manifold3d` crate.
//!
//! Three things here are choices and not the library's defaults:
//!
//! - **A simple shape goes in as a mesh of doubles**, never through the
//!   library's own `cube` or `extrude`. Those give a solid the precision of a
//!   32-bit float: 1.2e-7 of the largest coordinate, so on a part 2.4 m
//!   long two faces 0.3 thousandths of a millimetre apart count as one. A
//!   mesh of doubles gets the finest precision the library has, 1e-12, and
//!   its corners are the floats in the tree, unchanged.
//! - **Every node is evaluated where it stands.** The library is lazy: left
//!   alone it merges nested operations of one kind into a single one and
//!   pushes a move down onto the shapes inside, so `(a - b) - c` would be
//!   computed as `a - (b + c)`, and a part moved and then joined to another
//!   would be combined in world coordinates. Here the shape of the tree is
//!   the order of the work, and a [`SolidMm::Moved`] node means "evaluate
//!   what is inside, in its own frame, then move the result"
//!   (`docs/adr/0001-frames-and-the-grid.md`).
//! - **The tree is checked first** ([`check_tree`]). A crash inside C++
//!   cannot be caught.

use std::any::Any;
use std::num::TryFromIntError;
use std::panic::catch_unwind;

use manifold3d::{Manifold, OpType};

use crate::{Kernel, KernelError, Mesh, RigidMm, SolidMm, check_tree, cuboid_mesh, prism_mesh};

const NAME: &str = "manifold";

/// The Manifold library, version 4.0.0.
///
/// Other crates do not name this type: they call [`crate::default_kernel`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ManifoldKernel;

impl Kernel for ManifoldKernel {
    fn name(&self) -> &'static str {
        NAME
    }

    fn evaluate(&self, solid: &SolidMm) -> Result<Mesh, KernelError> {
        check_tree(solid)?;
        // The wrapper crate panics if the library hands back a null pointer.
        // That cannot be provoked from here, but "no panic on any tree" is
        // this trait's promise, so it is caught and not assumed.
        catch_unwind(|| export(&build(solid)?)).unwrap_or_else(|payload| {
            Err(KernelError::Panicked {
                kernel: NAME,
                message: panic_message(payload.as_ref()),
            })
        })
    }
}

fn library(message: impl ToString) -> KernelError {
    KernelError::Library {
        kernel: NAME,
        message: message.to_string(),
    }
}

/// What a panic said, if it said it in words.
fn panic_message(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic with no message".to_owned())
}

/// Evaluates `solid`, which [`check_tree`] has passed, to the library's own
/// solid. Nothing is left pending in the result.
fn build(solid: &SolidMm) -> Result<Manifold, KernelError> {
    let build_all = |solids: &[SolidMm]| solids.iter().map(build).collect::<Result<Vec<_>, _>>();
    let built = match solid {
        SolidMm::Cuboid { min, max } => import(&cuboid_mesh(*min, *max)?)?,
        SolidMm::Prism {
            axis,
            outline,
            from,
            to,
        } => import(&prism_mesh(*axis, outline, *from, *to)?)?,
        // The library gives an empty solid for an empty list.
        SolidMm::Union(solids) => Manifold::batch_union(&build_all(solids)?),
        SolidMm::Difference(from, cuts) => {
            let mut operands = vec![build(from)?];
            operands.append(&mut build_all(cuts)?);
            Manifold::batch_difference(&operands)
        }
        // `check_tree` has refused an empty list, for which the library
        // would give an empty solid.
        SolidMm::Intersection(solids) => {
            Manifold::batch_boolean(&build_all(solids)?, OpType::Intersect)
        }
        SolidMm::Moved(inner, rigid) => build(inner)?.transform(&column_major(rigid)),
    };
    // Asking for the status makes the library do the work now. See the
    // module documentation for why that matters.
    built.status().map_err(library)?;
    Ok(built)
}

/// A rigid move the way the library takes one: the three columns of the
/// rotation, then the shift.
fn column_major(rigid: &RigidMm) -> [f64; 12] {
    let rows = rigid.rotation;
    let shift = rigid.translation;
    [
        rows[0][0], rows[1][0], rows[2][0], rows[0][1], rows[1][1], rows[2][1], rows[0][2],
        rows[1][2], rows[2][2], shift[0], shift[1], shift[2],
    ]
}

/// A mesh as the library's solid, at the finest precision it has.
fn import(mesh: &Mesh) -> Result<Manifold, KernelError> {
    let positions: Vec<f64> = mesh.positions.iter().flatten().copied().collect();
    let triangles: Vec<u64> = mesh
        .triangles
        .iter()
        .flatten()
        .map(|index| u64::from(*index))
        .collect();
    Manifold::from_mesh_f64(&positions, 3, &triangles).map_err(library)
}

/// The library's solid as a mesh. An empty solid is an empty mesh.
fn export(manifold: &Manifold) -> Result<Mesh, KernelError> {
    let (properties, per_corner, indices) = manifold.to_mesh_f64();
    if indices.is_empty() {
        return Ok(Mesh::default());
    }
    if per_corner < 3 {
        return Err(library(format!(
            "a mesh came back with {per_corner} numbers for each corner"
        )));
    }
    let (triangles, left_over) = indices.as_chunks::<3>();
    if !left_over.is_empty() || properties.len() % per_corner != 0 {
        return Err(library(
            "a mesh came back with part of a triangle or corner",
        ));
    }
    let positions = properties
        .chunks_exact(per_corner)
        .map(|corner| [corner[0], corner[1], corner[2]])
        .collect();
    let triangles = triangles
        .iter()
        .map(|[a, b, c]| -> Result<[u32; 3], TryFromIntError> {
            Ok([u32::try_from(*a)?, u32::try_from(*b)?, u32::try_from(*c)?])
        })
        .collect::<Result<_, _>>()
        .map_err(|_| library("a mesh came back with more corners than 32 bits can count"))?;
    Ok(Mesh {
        positions,
        triangles,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `manifold3d` crate calls Manifold through hand-written declarations
    /// and cannot check the version of the library it is linked to. A library
    /// of another major version would link and then misbehave, so this test is
    /// the guard.
    #[test]
    fn links_manifold_4_0_0() {
        assert_eq!(manifold3d::manifold_version(), [4, 0, 0]);
    }

    #[test]
    fn a_move_is_handed_over_column_by_column() {
        let rigid = RigidMm {
            rotation: [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 9.0]],
            translation: [10.0, 11.0, 12.0],
        };
        assert_eq!(
            column_major(&rigid),
            [
                1.0, 4.0, 7.0, 2.0, 5.0, 8.0, 3.0, 6.0, 9.0, 10.0, 11.0, 12.0
            ]
        );
    }

    /// A mesh of doubles gets the library's finest relative precision,
    /// 1e-12, and a boolean keeps it. The library's own `cube` would give
    /// 1.2e-7, the spacing of 32-bit floats.
    #[test]
    fn a_solid_has_the_finest_precision() {
        let finest = Manifold::MIN_RELATIVE_PRECISION;
        assert_eq!(finest, 1e-12);
        let stock = SolidMm::Cuboid {
            min: [0.0, 0.0, 0.0],
            max: [10.0, 20.0, 30.0],
        };
        let cut = SolidMm::Cuboid {
            min: [2.0, 2.0, 2.0],
            max: [10.0, 20.0, 30.0],
        };
        assert_eq!(build(&stock).unwrap().precision(), finest);
        let part = SolidMm::Difference(Box::new(stock), vec![cut]);
        assert_eq!(build(&part).unwrap().precision(), finest);
    }

    fn cuboid(min: [f64; 3], max: [f64; 3]) -> SolidMm {
        SolidMm::Cuboid { min, max }
    }

    /// The corners of a mesh in a fixed order, as bits, so that two meshes
    /// can be compared exactly whatever order their corners come in.
    fn sorted_bits(mesh: &Mesh) -> Vec<[u64; 3]> {
        let mut bits: Vec<[u64; 3]> = mesh
            .positions
            .iter()
            .map(|position| position.map(f64::to_bits))
            .collect();
        bits.sort_unstable();
        bits
    }

    /// A turn of 60 degrees about the diagonal (1, 1, 1), then a shift. Its
    /// rows are (2, -1, 2) / 3, (2, 2, -1) / 3 and (-1, 2, 2) / 3: each has
    /// length sqrt(4 + 1 + 4) / 3 = 1, each pair is at right angles (for the
    /// first two, 4 - 2 - 2 = 0), and the third is the cross product of the
    /// first two. No row lies along an axis, so every corner it moves is
    /// rounded.
    fn skew_turn() -> RigidMm {
        let third = |row: [f64; 3]| row.map(|part| part / 3.0);
        RigidMm {
            rotation: [
                third([2.0, -1.0, 2.0]),
                third([2.0, 2.0, -1.0]),
                third([-1.0, 2.0, 2.0]),
            ],
            translation: [-40.0, 55.5, 12.25],
        }
    }

    /// Every node is evaluated where it stands: `build` asks each node for
    /// its status, which makes the library do the work then (module
    /// documentation). Left to itself the library puts work off, and when a
    /// moved solid is used in another operation it carries the move down to
    /// the boxes underneath, so the cuts are made in the turned frame and
    /// the corners they make are other floats.
    ///
    /// A 10 x 20 x 30 box with a slot 3.5 wide and 23 deep through it,
    /// 6,000 - 3.5 x 20 x 23 = 4,390 mm3, is turned by a skew turn. Used as
    /// it is, and used as the stock of a cut that misses it by hundreds of
    /// millimetres, it must come out with the same corners to the bit: both
    /// times it is cut in its own frame and then moved.
    #[test]
    fn a_moved_part_is_cut_in_its_own_frame_wherever_it_is_used() {
        let part = SolidMm::Difference(
            Box::new(cuboid([0.0, 0.0, 0.0], [10.0, 20.0, 30.0])),
            vec![cuboid([3.0, -1.0, 7.0], [6.5, 21.0, 31.0])],
        );
        let moved = SolidMm::Moved(Box::new(part), skew_turn());
        let misses = cuboid([500.0, 500.0, 500.0], [501.0, 501.0, 501.0]);
        let used = SolidMm::Difference(Box::new(moved.clone()), vec![misses]);

        let alone = ManifoldKernel.evaluate(&moved).unwrap();
        let cut = ManifoldKernel.evaluate(&used).unwrap();
        let report = crate::check_mesh(&alone);
        assert!(report.is_valid());
        assert_eq!(report.bodies, 1);
        assert!((report.volume_mm3 - 4390.0).abs() <= 1e-9 * 6000.0);
        assert_eq!(sorted_bits(&cut), sorted_bits(&alone));
    }

    /// A failure is reported at the node where it happens. The tree check
    /// refuses a move with a number that is not finite, so this one is
    /// handed to `build` past the check: the library is asked for the
    /// node's status there and then, and says what is wrong.
    #[test]
    fn a_node_that_fails_is_reported_at_that_node() {
        let mut turn = RigidMm::IDENTITY;
        turn.rotation[0][0] = f64::NAN;
        let moved = SolidMm::Moved(Box::new(cuboid([0.0, 0.0, 0.0], [10.0, 20.0, 30.0])), turn);
        assert!(matches!(
            check_tree(&moved),
            Err(KernelError::InvalidTree(_))
        ));
        match build(&moved) {
            Err(KernelError::Library { kernel, .. }) => assert_eq!(kernel, NAME),
            Err(other) => panic!("another error: {other}"),
            Ok(_) => panic!("the library was not asked at this node"),
        }
    }

    #[test]
    fn a_panic_says_what_it_said() {
        let caught = |payload: Box<dyn Any + Send>| panic_message(payload.as_ref());
        assert_eq!(caught(Box::new("in words")), "in words");
        assert_eq!(caught(Box::new(String::from("in a string"))), "in a string");
        assert_eq!(caught(Box::new(7_u8)), "a panic with no message");
    }
}
