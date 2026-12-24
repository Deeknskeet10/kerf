// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Solids, the boolean kernel trait and its adapters.
//!
//! This is the only crate that names a boolean library, and one of the two
//! (with `kerf-render`) that converts a length to floating-point millimetres.
//!
//! The pieces, in the order data flows through them:
//!
//! 1. [`Solid`]: a tree of simple shapes with whole-nanometre corners. This
//!    is what a joint produces and what is kept; a mesh never is.
//! 2. [`Solid::to_mm`] turns it into a [`SolidMm`], the same tree in
//!    floating-point millimetres. This is the one place lengths become
//!    floats.
//! 3. A [`Kernel`] evaluates a [`SolidMm`] to a [`Mesh`]. [`ManifoldKernel`]
//!    is the one this crate ships. Any adapter first runs [`check_tree`], and
//!    gets its boxes and prisms as meshes from [`cuboid_mesh`] and
//!    [`prism_mesh`].
//! 4. [`check_mesh`] says whether a mesh is a sound closed solid, and is the
//!    yardstick every geometry test uses.

mod kernel;
mod manifold;
mod mesh;
mod mm;
mod prepare;
mod solid;

pub use kernel::{Kernel, KernelError};
pub use manifold::ManifoldKernel;
pub use mesh::{Mesh, MeshReport, check_mesh};
pub use mm::{RigidMm, SolidMm, outline_point};
pub use prepare::{check_tree, cuboid_mesh, prism_mesh};
pub use solid::{Cuboid, MAX_COORDINATE, Prism, Solid, SolidError, stock_blank};
