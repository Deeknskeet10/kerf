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
//! 3. A [`Kernel`] evaluates a [`SolidMm`] to a [`Mesh`]. Other crates get
//!    one from [`default_kernel`] and name no library. The adapter behind
//!    it is [`ManifoldKernel`]. Any adapter first runs [`check_tree`], and
//!    gets its boxes and prisms as meshes from [`cuboid_mesh`] and
//!    [`prism_mesh`]: those three are building blocks for adapters.
//! 4. [`check_mesh`] says whether a mesh is a sound closed solid, and is the
//!    yardstick every geometry test uses.
//!
//! And the pieces that say where parts are, which milestone 1 added
//! (`docs/adr/0009-placement.md`):
//!
//! - [`part_mesh`] is the mesh of a part in its own frame, and [`rigid_mm`]
//!   the matrix that places it: where `kerf-core`'s exact placement becomes
//!   floats. [`turned_about`] turns a placement by any angle about a point.
//! - [`extent`] is the exact box, in whole nanometres, of a part that stands
//!   square to the world. [`bounds_mm`] is a float box for any part, for
//!   framing a camera, and [`middle`] the point a part is turned about.
//! - [`contact`] and [`overlaps`] say whether two such boxes touch or
//!   collide, and [`snap_move`] and [`snap_face`] where a dragged part or a
//!   dragged face snaps. These compare whole nanometres and have no
//!   tolerance. There is one contact test, and it is this one: snapping and
//!   the arrangement of joints must agree about what touches.
//!
//! And what milestone 2 added for joints
//! (`docs/adr/0013-what-a-joint-does-to-a-part.md`,
//! `docs/adr/0014-the-joint-contract.md`):
//!
//! - A [`Stance`] is how one frame stands square in another, and
//!   [`Solid::moved`] carries a solid from one part's frame to another's in
//!   whole nanometres: a tenon in one part is the mortise in the other.
//! - [`solid_mesh`] is the mesh of any solid by the default kernel. A
//!   [`Solid`] can be hashed, so a mesh can be kept under its solid, and
//!   [`Meshes`] keeps them: equal solids are worked out once.
//! - [`measure`] gives a solid's [`Volume`] as the kernel sees it, with the
//!   contract's two judgements, nothing and equal. [`box_volume`] gives the
//!   volume of a tree of boxes exactly, in cubic nanometres, and
//!   [`Solid::bounds`] a box the solid lies within.

//!
//! And what milestone 4 added (`docs/adr/0022-round-and-slanted-cuts.md`):
//!
//! - [`round`] is a round, a 32-sided prism on the nanometre grid, for a
//!   dowel, a peg and their holes, and [`round_area`] its area exactly.
//!   [`round_slice`] is the part of a round beyond a line, for a biscuit's
//!   slot, and [`slice_area`] its area; [`lens`] is two slices back to
//!   back, for the biscuit, and [`lens_area`] its area.
//! - [`band`] is a straight cut on a slant, for a screw's pocket.

mod kept;
mod kernel;
mod manifold;
mod measure;
mod mesh;
mod mirror;
mod mm;
mod part;
mod place;
mod prepare;
mod round;
mod slant;
mod snap;
mod solid;
mod stance;
mod touch;
mod world_box;

pub use kept::{Meshed, Meshes};
pub use kernel::{Kernel, KernelError};
pub use manifold::ManifoldKernel;
pub use measure::{Measured, Volume, box_volume, measure, solid_mesh};
pub use mesh::{Mesh, MeshReport, check_mesh};
pub use mm::{RigidMm, SolidMm, outline_point, point_mm};
pub use part::{PartMeshError, part_blank, part_mesh};
pub use place::{length_from_mm, mirrored_placement, point_from_mm, rigid_mm, turned_about};
pub use prepare::{MAX_COORDINATE_MM, MAX_DEPTH, check_tree, cuboid_mesh, prism_mesh};
pub use round::{
    ROUND_CORNERS, Slice, lens, lens_area, lens_outline, round, round_area, round_outline,
    round_slice, slice_area, slice_outline,
};
pub use slant::{band, band_outline};
pub use snap::{AxisSnap, SnapKind, SnapTarget, Snapped, snap_face, snap_move};
pub use solid::{Cuboid, MAX_COORDINATE, Prism, Solid, SolidError, stock_blank};
pub use stance::Stance;
pub use touch::{Contact, Which, contact, overlaps};
pub use world_box::{Extent, bounds_mm, extent, middle};

/// The kernel Kerf evaluates solids with.
///
/// This is the one way another crate gets a kernel. Which library is behind
/// it is decided here and nowhere else (`docs/adr/0003-boolean-kernel.md`),
/// so no other crate names an adapter such as [`ManifoldKernel`].
///
/// The kernel holds no state: make one wherever one is needed. It can be
/// moved to another thread, which is where heavy geometry runs.
#[must_use]
pub fn default_kernel() -> impl Kernel {
    ManifoldKernel
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cube of 2 mm holds 8 mm3. The kernel is used on another thread,
    /// as the app will use it.
    #[test]
    fn the_default_kernel_is_manifold_and_crosses_threads() {
        let kernel = default_kernel();
        assert_eq!(kernel.name(), "manifold");
        let cube = SolidMm::Cuboid {
            min: [0.0; 3],
            max: [2.0; 3],
        };
        let mesh = std::thread::spawn(move || kernel.evaluate(&cube))
            .join()
            .unwrap()
            .unwrap();
        let report = check_mesh(&mesh);
        assert!(report.is_valid());
        assert_eq!((report.volume_mm3, report.bodies), (8.0, 1));
    }
}
