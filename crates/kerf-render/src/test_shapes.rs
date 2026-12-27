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

/// A solid, unmarked, untroubled item that can be picked, in [`PALE`].
pub(crate) fn item(id: u64, mesh: &Arc<Mesh>, placement: RigidMm) -> Item {
    Item {
        id,
        mesh: Arc::clone(mesh),
        placement,
        colour: PALE,
        look: Look::Solid,
        mark: Mark::None,
        troubled: false,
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

/// A box with a pocket cut into its Front face, the one that points along
/// +Y: the shape of a part with a blind mortise in it, built by hand.
///
/// The pocket's opening reaches from `across[0]` to `across[1]` along X and
/// from `up[0]` to `up[1]` along Z, and its floor is `deep` behind the face.
/// The opening must lie inside the face and the floor inside the box.
///
/// Corners 0 to 7 are the box's, as in [`box_mesh`]. Corners 8 to 11 are the
/// opening's, in the face, and 12 to 15 the floor's: bit 0 for the higher X,
/// bit 1 for the higher Z. That is 10 triangles for the five whole faces, 8
/// for the face round the opening, 8 for the pocket's four walls and 2 for
/// its floor: 28.
pub(crate) fn pocketed_box(
    min: [f64; 3],
    max: [f64; 3],
    across: [f64; 2],
    up: [f64; 2],
    deep: f64,
) -> Mesh {
    let mut mesh = box_mesh(min, max);
    for y in [max[1], max[1] - deep] {
        for corner in 0..4 {
            mesh.positions
                .push([across[corner & 1], y, up[corner >> 1]]);
        }
    }
    // Drop the Front face's two triangles: the pocket opens in it.
    mesh.triangles
        .retain(|triangle| *triangle != [2, 6, 3] && *triangle != [3, 6, 7]);

    // Round the Front face, counter-clockwise seen from in front of it:
    // low X and low Z, low X and high Z, high X and high Z, high X and low
    // Z. The opening's corners and the floor's go round the same way.
    let face = [2, 6, 7, 3];
    let opening = [8, 10, 11, 9];
    let floor = [12, 14, 15, 13];
    for side in 0..4 {
        let next = (side + 1) % 4;
        // The face between its own edge and the opening's.
        mesh.triangles.push([face[side], face[next], opening[next]]);
        mesh.triangles
            .push([face[side], opening[next], opening[side]]);
        // The wall from the opening down to the floor. It faces into the
        // pocket, which is outside the solid.
        mesh.triangles
            .push([opening[side], opening[next], floor[next]]);
        mesh.triangles
            .push([opening[side], floor[next], floor[side]]);
    }
    // The floor faces out through the opening, as the face does.
    mesh.triangles.push([floor[0], floor[1], floor[2]]);
    mesh.triangles.push([floor[0], floor[2], floor[3]]);
    mesh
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

    /// A box of 100 x 40 x 300 mm is 1,200,000 mm3. The pocket is 70 - 30 =
    /// 40 mm across, 200 - 100 = 100 mm up and 25 mm deep: 100,000 mm3. What
    /// is left is 1,100,000 mm3, in one piece, and closed.
    ///
    /// The box round it is still the whole box, and a volume that comes out
    /// right means every triangle faces outward: one that faced inward would
    /// take its share away twice.
    #[test]
    fn the_pocketed_box_is_a_sound_solid_less_its_pocket() {
        let pocketed = pocketed_box(
            [0.0, 0.0, 0.0],
            [100.0, 40.0, 300.0],
            [30.0, 70.0],
            [100.0, 200.0],
            25.0,
        );
        assert_eq!(pocketed.positions.len(), 16);
        assert_eq!(pocketed.triangles.len(), 28);
        let report = check_mesh(&pocketed);
        assert!(report.is_valid(), "{report:?}");
        assert_eq!(report.bodies, 1);
        assert_eq!(report.volume_mm3, 1_100_000.0);
        assert_eq!(
            pocketed.bounds(),
            Some(([0.0, 0.0, 0.0], [100.0, 40.0, 300.0]))
        );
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
