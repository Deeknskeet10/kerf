// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Meshes kept under the solids they were worked out from.
//!
//! A part's finished solid is exact and quick to work out; its mesh needs
//! the kernel and is not quick (`docs/adr/0013-what-a-joint-does-to-a-part.md`,
//! "Who works it out"). Equal solids have equal meshes, so a mesh is kept
//! under its solid and worked out once. Nothing here can be out of date: a
//! part that changes has another solid, and the mesh of the old one is
//! simply not asked for again.
//!
//! The app asks [`Meshes::get`] on its own thread, has what is missing
//! worked out by [`crate::solid_mesh`] on another, and hands each answer to
//! [`Meshes::keep`] when it comes, however late. `kerf-cli` has no other
//! thread and calls [`Meshes::mesh`], which works out what is missing on
//! the spot.

use std::collections::HashMap;
use std::sync::Arc;

use crate::{KernelError, Mesh, Solid, solid_mesh};

/// What working out the mesh of a solid came to: the mesh, or why there is
/// none.
pub type Meshed = Result<Arc<Mesh>, KernelError>;

/// Meshes kept under their solids.
///
/// A failure is kept as a mesh is, so that a solid the kernel cannot work
/// out is not tried again on every change.
#[derive(Debug, Clone, Default)]
pub struct Meshes {
    kept: HashMap<Solid, Meshed>,
}

impl Meshes {
    /// With nothing kept.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// What is kept for `solid`, if it has been worked out.
    #[must_use]
    pub fn get(&self, solid: &Solid) -> Option<&Meshed> {
        self.kept.get(solid)
    }

    /// Keeps what working `solid` out came to. This is how an answer from
    /// another thread comes in. An answer for a solid that is already kept
    /// replaces it: the two are equal.
    pub fn keep(&mut self, solid: Solid, meshed: Meshed) {
        self.kept.insert(solid, meshed);
    }

    /// The mesh of `solid`: the one kept, or worked out now by the default
    /// kernel and kept.
    ///
    /// # Errors
    ///
    /// Why the solid has no mesh. The failure is kept too.
    pub fn mesh(&mut self, solid: &Solid) -> Meshed {
        if let Some(kept) = self.kept.get(solid) {
            return kept.clone();
        }
        let meshed = solid_mesh(solid).map(Arc::new);
        self.kept.insert(solid.clone(), meshed.clone());
        meshed
    }

    /// Lets go of every solid that `wanted` does not say yes to, so that
    /// what is kept does not grow with every change ever made.
    pub fn keep_only(&mut self, wanted: impl Fn(&Solid) -> bool) {
        self.kept.retain(|solid, _| wanted(solid));
    }

    /// How many solids something is kept for.
    #[must_use]
    pub fn len(&self) -> usize {
        self.kept.len()
    }

    /// Whether nothing is kept.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use kerf_core::Point3;

    use super::*;
    use crate::Cuboid;

    /// A box from the origin to (x, 20 mm, 30 mm).
    fn plank(x_mm: i64) -> Solid {
        let mm = 1_000_000;
        Cuboid::new(
            Point3::default(),
            Point3::from_nm(x_mm * mm, 20 * mm, 30 * mm),
        )
        .unwrap()
        .into()
    }

    /// A plank with a notch out of one end, so that its mesh needs the
    /// kernel and is not one a box would have.
    fn notched() -> Solid {
        let mm = 1_000_000;
        let notch = Cuboid::new(
            Point3::from_nm(-mm, 5 * mm, 10 * mm),
            Point3::from_nm(10 * mm, 15 * mm, 20 * mm),
        )
        .unwrap();
        Solid::Difference(Box::new(plank(100)), vec![notch.into()])
    }

    #[test]
    fn a_mesh_is_worked_out_once_and_shared_by_equal_solids() {
        let mut meshes = Meshes::new();
        assert!(meshes.is_empty());
        assert!(meshes.get(&notched()).is_none());

        let first = meshes.mesh(&notched()).unwrap();
        // A solid built again is equal, and is handed the same mesh.
        let again = meshes.mesh(&notched()).unwrap();
        assert!(Arc::ptr_eq(&first, &again));
        assert!(Arc::ptr_eq(
            meshes.get(&notched()).unwrap().as_ref().unwrap(),
            &first
        ));
        assert_eq!(meshes.len(), 1);
        // The notch took twelve triangles' worth of box and gave more.
        assert!(first.triangles.len() > 12);

        // Another solid has another mesh.
        let other = meshes.mesh(&plank(100)).unwrap();
        assert!(!Arc::ptr_eq(&first, &other));
        assert_eq!(meshes.len(), 2);
    }

    /// An answer that comes in from elsewhere is the one handed out: the
    /// solid is not worked out again here. The mesh kept is deliberately
    /// not the solid's own, so that the test can tell.
    #[test]
    fn an_answer_kept_from_elsewhere_is_the_one_handed_out() {
        let mut meshes = Meshes::new();
        let stand_in = Arc::new(Mesh::default());
        meshes.keep(notched(), Ok(Arc::clone(&stand_in)));
        assert!(Arc::ptr_eq(&meshes.mesh(&notched()).unwrap(), &stand_in));
    }

    #[test]
    fn a_failure_is_kept_as_a_mesh_is() {
        let mut meshes = Meshes::new();
        // An intersection of nothing has no meaning.
        let nothing = Solid::Intersection(Vec::new());
        let failed = meshes.mesh(&nothing).unwrap_err();
        assert!(matches!(failed, KernelError::InvalidTree(_)), "{failed}");
        assert_eq!(meshes.get(&nothing), Some(&Err(failed)));
        assert_eq!(meshes.len(), 1);
    }

    #[test]
    fn what_is_no_longer_wanted_is_let_go() {
        let mut meshes = Meshes::new();
        for length in [100, 200, 300] {
            meshes.mesh(&plank(length)).unwrap();
        }
        let wanted = plank(200);
        meshes.keep_only(|solid| *solid == wanted);
        assert_eq!(meshes.len(), 1);
        assert!(meshes.get(&wanted).is_some());
        assert!(meshes.get(&plank(100)).is_none());
    }
}
