// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Plain meshes for this crate's tests, built by hand so that a test of the
//! drawing does not depend on a boolean kernel, and plain items to show
//! them with.

use std::sync::Arc;

use kerf_geom::{Mesh, RigidMm};

use crate::scene::{Item, Look, Mark};

/// The colour of [`item`]: the pale softwood of the plain picture.
pub(crate) const PALE: [u8; 3] = [230, 205, 160];

/// A solid, unmarked item that can be picked, in [`PALE`].
pub(crate) fn item(id: u64, mesh: &Arc<Mesh>, placement: RigidMm) -> Item {
    Item {
        id,
        mesh: Arc::clone(mesh),
        placement,
        colour: PALE,
        look: Look::Solid,
        mark: Mark::None,
        pickable: true,
    }
}

/// The move that shifts everything by `by` millimetres and turns nothing.
pub(crate) fn shifted(by: [f64; 3]) -> RigidMm {
    RigidMm {
        translation: by,
        ..RigidMm::IDENTITY
    }
}

/// A quarter turn about Z, counter-clockwise seen from above: it takes
/// (x, y) to (-y, x), so +X goes to +Y.
pub(crate) fn quarter_turn_about_z() -> RigidMm {
    RigidMm {
        rotation: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        translation: [0.0; 3],
    }
}

/// A box as eight corners and twelve triangles, counter-clockwise seen from
/// outside. Corner `i` has bit 0 for X, bit 1 for Y, bit 2 for Z.
pub(crate) fn box_mesh(min: [f64; 3], max: [f64; 3]) -> Mesh {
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
        // -Z, seen from below
        [0, 2, 1],
        [1, 2, 3],
        // +Z
        [4, 5, 6],
        [5, 7, 6],
        // -Y
        [0, 1, 4],
        [1, 5, 4],
        // +Y
        [2, 6, 3],
        [3, 6, 7],
        // -X
        [0, 4, 2],
        [2, 4, 6],
        // +X
        [1, 3, 5],
        [3, 7, 5],
    ];
    Mesh {
        positions,
        triangles,
    }
}

/// Two meshes as one, the second's indices shifted past the first's. The
/// first mesh's triangles come first.
pub(crate) fn together(mut first: Mesh, second: &Mesh) -> Mesh {
    let offset = u32::try_from(first.positions.len()).unwrap();
    first.positions.extend(&second.positions);
    first.triangles.extend(
        second
            .triangles
            .iter()
            .map(|triangle| triangle.map(|index| index + offset)),
    );
    first
}

#[cfg(test)]
mod tests {
    use super::*;
    use kerf_geom::check_mesh;

    /// 300 x 200 x 100 mm = 6,000,000 mm3. A positive volume means the
    /// triangles really are counter-clockwise seen from outside.
    #[test]
    fn the_test_box_is_a_sound_solid() {
        let report = check_mesh(&box_mesh([-150.0, -100.0, -50.0], [150.0, 100.0, 50.0]));
        assert!(report.is_valid());
        assert_eq!(report.bodies, 1);
        assert_eq!(report.volume_mm3, 6_000_000.0);
    }

    /// 6,000,000 mm3 and 450 x 100 x 400 = 18,000,000 mm3.
    #[test]
    fn two_boxes_together_are_two_sound_bodies() {
        let both = together(
            box_mesh([-150.0, -100.0, -50.0], [150.0, 100.0, 50.0]),
            &box_mesh([-350.0, 200.0, -250.0], [100.0, 300.0, 150.0]),
        );
        let report = check_mesh(&both);
        assert!(report.is_valid());
        assert_eq!(report.bodies, 2);
        assert_eq!(report.volume_mm3, 24_000_000.0);
    }
}
