// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The `boolmesh` library as a [`Kernel`]: the second opinion in tests.
//!
//! The library offers one function, a boolean of two solids, and its solids
//! can only be made from a mesh. So this adapter does the rest:
//!
//! - **Nothing is a value here.** The library reports an empty result as an
//!   error and cannot be handed an empty solid, so "nothing" never reaches
//!   it.
//! - **A move is done on the corners.** The library has no move. A simple
//!   shape is moved before the library sees it. A result that is moved is
//!   taken out as a mesh, moved, and handed back only if another operation
//!   needs it.
//! - **The hand-back can fail where the boolean did not.** The library
//!   builds a solid from a mesh by joining corners whose coordinates are
//!   the same bits. A result in which two shells touch along an edge then
//!   has an edge with four faces, and the library refuses it. That failure
//!   is this adapter's and not a boolean's, so it says so:
//!   [`HAND_BACK_FAILED`].
//! - **A panic is caught.** The library asserts in release builds too.
//!
//! A difference with several cuts removes the union of the cuts in one
//! operation, which is what Manifold's batch difference does, so that one
//! tree is the same experiment on both kernels. A union and an intersection
//! go through their list in order, two at a time; Manifold's batch
//! operations choose their own order.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

use boolmesh::prelude::{Manifold, OpType, compute_boolean};
use kerf_geom::{Kernel, KernelError, Mesh, RigidMm, SolidMm, check_tree, cuboid_mesh, prism_mesh};

const NAME: &str = "boolmesh";

/// How the message of a [`KernelError::Library`] begins when a result that
/// was moved could not be given back to the library for the next operation.
/// What the library said follows after a colon.
///
/// The boolean that made the result worked. It is this adapter's way of
/// moving, out as a mesh and in again, that failed. A harness tells this
/// apart from a boolean that failed by this beginning.
pub const HAND_BACK_FAILED: &str = "a moved result could not be handed back to the library";

/// The `boolmesh` library, version 0.2.3.
pub struct BoolmeshKernel;

impl Kernel for BoolmeshKernel {
    fn name(&self) -> &'static str {
        NAME
    }

    fn evaluate(&self, solid: &SolidMm) -> Result<Mesh, KernelError> {
        check_tree(solid)?;
        // Nothing is shared with the closure but `solid`, which it only
        // reads, so there is no half-changed state to see after a panic.
        catch_unwind(AssertUnwindSafe(|| match evaluate(solid)? {
            Some(shape) => shape.into_mesh(),
            None => Ok(Mesh::default()),
        }))
        .unwrap_or_else(|payload| {
            Err(KernelError::Panicked {
                kernel: NAME,
                message: panic_message(payload.as_ref()),
            })
        })
    }
}

fn library(message: impl Into<String>) -> KernelError {
    KernelError::Library {
        kernel: NAME,
        message: message.into(),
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

/// A solid that is not empty, part-way through a tree. The empty solid is
/// `None` wherever one of these is optional.
enum Shape {
    /// A simple shape, moved or not. The library has not seen it.
    Mesh(Mesh),
    /// A result of the library that was taken out as a mesh and moved.
    MovedResult(Mesh),
    /// The library's own solid: the result of a boolean.
    Solid(Box<Manifold>),
}

impl Shape {
    fn into_mesh(self) -> Result<Mesh, KernelError> {
        let solid = match self {
            Self::Mesh(mesh) | Self::MovedResult(mesh) => return Ok(mesh),
            Self::Solid(solid) => solid,
        };
        let positions = solid
            .ps
            .iter()
            .map(|corner| [corner.x, corner.y, corner.z])
            .collect();
        // Three half-edges for each triangle, each starting at one corner.
        let (triangles, left_over) = solid.hs.as_chunks::<3>();
        if !left_over.is_empty() {
            return Err(library("a mesh came back with part of a triangle"));
        }
        let triangles = triangles
            .iter()
            .map(|[a, b, c]| -> Result<[u32; 3], std::num::TryFromIntError> {
                Ok([
                    u32::try_from(a.tail)?,
                    u32::try_from(b.tail)?,
                    u32::try_from(c.tail)?,
                ])
            })
            .collect::<Result<_, _>>()
            .map_err(|_| library("a mesh came back with a corner 32 bits cannot count"))?;
        Ok(Mesh {
            positions,
            triangles,
        })
    }

    fn into_solid(self) -> Result<Box<Manifold>, KernelError> {
        let (mesh, handed_back) = match self {
            Self::Solid(solid) => return Ok(solid),
            Self::Mesh(mesh) => (mesh, false),
            Self::MovedResult(mesh) => (mesh, true),
        };
        let positions: Vec<f64> = mesh.positions.iter().flatten().copied().collect();
        let triangles: Vec<usize> = mesh
            .triangles
            .iter()
            .flatten()
            .map(|index| *index as usize)
            .collect();
        Manifold::new(&positions, &triangles)
            .map(Box::new)
            .map_err(|message| {
                if handed_back {
                    library(format!("{HAND_BACK_FAILED}: {message}"))
                } else {
                    library(message)
                }
            })
    }
}

#[derive(Clone, Copy)]
enum Operation {
    Union,
    Difference,
    Intersection,
}

/// Evaluates `solid`, which [`check_tree`] has passed. `None` is the empty
/// solid.
fn evaluate(solid: &SolidMm) -> Result<Option<Shape>, KernelError> {
    // Every child is evaluated, also where the answer is already known to
    // be empty, so that a failure inside a child is never hidden.
    let fold = |operation: Operation, first: Option<Shape>, rest: &[SolidMm]| {
        rest.iter().try_fold(first, |so_far, next| {
            combine(operation, so_far, evaluate(next)?)
        })
    };
    match solid {
        SolidMm::Cuboid { min, max } => Ok(Some(Shape::Mesh(cuboid_mesh(*min, *max)?))),
        SolidMm::Prism {
            axis,
            outline,
            from,
            to,
        } => Ok(Some(Shape::Mesh(prism_mesh(*axis, outline, *from, *to)?))),
        SolidMm::Union(solids) => fold(Operation::Union, None, solids),
        SolidMm::Difference(from, cuts) => {
            let from = evaluate(from)?;
            let cuts = fold(Operation::Union, None, cuts)?;
            combine(Operation::Difference, from, cuts)
        }
        SolidMm::Intersection(solids) => match solids.split_first() {
            Some((first, rest)) => fold(Operation::Intersection, evaluate(first)?, rest),
            None => Err(KernelError::InvalidTree(
                "it has an intersection of nothing".to_owned(),
            )),
        },
        SolidMm::Moved(inner, rigid) => Ok(match evaluate(inner)? {
            None => None,
            // A simple shape that is moved is still a simple shape.
            Some(Shape::Mesh(mesh)) => Some(Shape::Mesh(moved(mesh, rigid))),
            Some(result) => Some(Shape::MovedResult(moved(result.into_mesh()?, rigid))),
        }),
    }
}

fn moved(mut mesh: Mesh, rigid: &RigidMm) -> Mesh {
    for position in &mut mesh.positions {
        *position = rigid.apply(*position);
    }
    mesh
}

fn combine(
    operation: Operation,
    left: Option<Shape>,
    right: Option<Shape>,
) -> Result<Option<Shape>, KernelError> {
    let (left, right, library_operation) = match (operation, left, right) {
        (Operation::Union, None, other) | (Operation::Union, other, None) => return Ok(other),
        (Operation::Difference, left, None) => return Ok(left),
        (Operation::Difference | Operation::Intersection, None, _)
        | (Operation::Intersection, _, None) => return Ok(None),
        (Operation::Union, Some(left), Some(right)) => (left, right, OpType::Add),
        (Operation::Difference, Some(left), Some(right)) => (left, right, OpType::Subtract),
        (Operation::Intersection, Some(left), Some(right)) => (left, right, OpType::Intersect),
    };
    match compute_boolean(
        &*left.into_solid()?,
        &*right.into_solid()?,
        library_operation,
    ) {
        Ok(result) if result.hs.is_empty() => Ok(None),
        Ok(result) => Ok(Some(Shape::Solid(Box::new(result)))),
        // How the library says that nothing is left: its last step is to
        // build the result, and it refuses to build from no corners or no
        // triangles.
        Err(message) if message == "empty pos matrix" || message == "empty idx matrix" => Ok(None),
        Err(message) => Err(library(message)),
    }
}
