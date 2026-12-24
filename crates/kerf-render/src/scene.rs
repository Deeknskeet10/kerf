// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A solid in the form it is handed to the adapter in.

use glam::DVec3;
use kerf_geom::Mesh;

use crate::RenderError;

/// One corner of one triangle, as the adapter gets it.
///
/// A corner that three faces share is sent three times, once with each
/// face's normal, so that a face is lit evenly and its edges stay sharp.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Corner {
    /// Millimetres in the world.
    pub(crate) position: [f32; 3],
    /// The direction the corner's triangle faces, of length one. All zero
    /// for a triangle with no area, which covers no pixel anyway.
    pub(crate) normal: [f32; 3],
}

/// A ball that holds everything that is drawn: about the middle of the box
/// round the solid, out to the box's corners. The camera sets the nearest
/// and farthest depth from it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ball {
    /// The middle, in millimetres in the world.
    pub(crate) centre: DVec3,
    /// From the middle to the surface, in millimetres.
    pub(crate) radius: f64,
}

/// A mesh made ready to draw.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Drawable {
    /// Three corners for each triangle.
    pub(crate) corners: Vec<Corner>,
    /// The ball round them. `None` if there are no triangles: an empty solid
    /// is nowhere.
    pub(crate) around: Option<Ball>,
}

/// Turns a mesh into three corners per triangle, each with the triangle's
/// normal, and finds the ball round them.
///
/// The mesh is derived from what the user made, so nothing about it is
/// trusted: an index that points at no corner, or a coordinate that is not a
/// finite number, is an error and not a panic.
///
/// The adapter works in 32-bit floats, which hold 24 binary digits: at 10 m
/// from the origin that is still finer than 0.001 mm. The normal is worked
/// out from the 64-bit corners first.
pub(crate) fn drawable(mesh: &Mesh) -> Result<Drawable, RenderError> {
    let corner = |index: u32| -> Result<DVec3, RenderError> {
        let position = usize::try_from(index)
            .ok()
            .and_then(|index| mesh.positions.get(index))
            .ok_or_else(|| {
                RenderError::BadMesh(format!(
                    "a triangle uses corner {index}, but the mesh has only {} corners",
                    mesh.positions.len()
                ))
            })?;
        // Checked as the 32-bit value that is sent: a 64-bit number can be
        // finite and still too large for 32 bits.
        if position.iter().all(|value| (*value as f32).is_finite()) {
            Ok(DVec3::from_array(*position))
        } else {
            Err(RenderError::BadMesh(format!(
                "corner {index} is at {position:?}, which is not a place"
            )))
        }
    };

    let mut corners = Vec::with_capacity(mesh.triangles.len().saturating_mul(3));
    // The box round the corners that a triangle uses. A corner that is in
    // the mesh and in no triangle is not drawn and does not count.
    let mut reach: Option<(DVec3, DVec3)> = None;
    for &[a, b, c] in &mesh.triangles {
        let (a, b, c) = (corner(a)?, corner(b)?, corner(c)?);
        // Counter-clockwise seen from outside, so this points outward.
        let normal = (b - a).cross(c - a).normalize_or_zero().as_vec3();
        for position in [a, b, c] {
            corners.push(Corner {
                position: position.as_vec3().to_array(),
                normal: normal.to_array(),
            });
            let (lowest, highest) = reach.get_or_insert((position, position));
            *lowest = lowest.min(position);
            *highest = highest.max(position);
        }
    }
    Ok(Drawable {
        corners,
        around: reach.map(|(lowest, highest)| Ball {
            centre: (lowest + highest) / 2.0,
            radius: (highest - lowest).length() / 2.0,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_shapes::box_mesh;

    fn corners(mesh: &Mesh) -> Result<Vec<Corner>, RenderError> {
        drawable(mesh).map(|ready| ready.corners)
    }

    /// A box has six faces of two triangles, so 36 corners, six for each
    /// direction a face can point in. The box is 30 x 20 x 10 mm with its
    /// low corner at (1, 2, 3).
    #[test]
    fn a_box_becomes_36_corners_with_outward_normals() {
        let found = corners(&box_mesh([1.0, 2.0, 3.0], [31.0, 22.0, 13.0])).unwrap();
        assert_eq!(found.len(), 36);

        // Each face lies in the plane its normal names: the +X face is the
        // one at x = 31, the -X face the one at x = 1, and so on.
        let faces = [
            ([1.0, 0.0, 0.0], 0, 31.0),
            ([-1.0, 0.0, 0.0], 0, 1.0),
            ([0.0, 1.0, 0.0], 1, 22.0),
            ([0.0, -1.0, 0.0], 1, 2.0),
            ([0.0, 0.0, 1.0], 2, 13.0),
            ([0.0, 0.0, -1.0], 2, 3.0),
        ];
        for (normal, axis, plane) in faces {
            let on_face: Vec<&Corner> = found.iter().filter(|c| c.normal == normal).collect();
            assert_eq!(on_face.len(), 6, "corners facing {normal:?}");
            assert!(
                on_face.iter().all(|c| c.position[axis] == plane),
                "the face pointing {normal:?} is not at {plane}"
            );
        }
    }

    /// The ball round a box 40 x 90 x 600 mm with its lowest corner at (10,
    /// 20, 30), by hand: the middle is (10 + 20, 20 + 45, 30 + 300) = (30,
    /// 65, 330). The diagonal is the root of 1,600 + 8,100 + 360,000 =
    /// 369,700, which is 608.0296, and the radius is half of it: 304.0148.
    #[test]
    fn the_ball_round_a_box_reaches_its_corners() {
        let mut mesh = box_mesh([10.0, 20.0, 30.0], [50.0, 110.0, 630.0]);
        // A corner that no triangle uses is not drawn, and does not stretch
        // the ball.
        mesh.positions.push([9000.0, 9000.0, 9000.0]);
        let ball = drawable(&mesh).unwrap().around.unwrap();
        assert_eq!(ball.centre.to_array(), [30.0, 65.0, 330.0]);
        assert!((ball.radius - 304.0148).abs() < 1e-4, "{}", ball.radius);
        for corner in &mesh.positions[..8] {
            let away = DVec3::from_array(*corner).distance(ball.centre);
            assert!(away <= ball.radius + 1e-9, "{corner:?} is {away} away");
        }
    }

    #[test]
    fn an_empty_mesh_has_no_corners_and_no_ball() {
        let ready = drawable(&Mesh::default()).unwrap();
        assert_eq!(ready.corners, []);
        assert_eq!(ready.around, None);
    }

    #[test]
    fn an_index_past_the_last_corner_is_an_error() {
        let mut mesh = box_mesh([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
        mesh.triangles[3][1] = 8;
        assert_eq!(
            corners(&mesh),
            Err(RenderError::BadMesh(
                "a triangle uses corner 8, but the mesh has only 8 corners".to_owned()
            ))
        );
    }

    #[test]
    fn a_coordinate_that_is_not_a_number_is_an_error() {
        for bad in [f64::NAN, f64::INFINITY, 1e300] {
            let mut mesh = box_mesh([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
            mesh.positions[5][2] = bad;
            let error = corners(&mesh).unwrap_err();
            assert!(
                matches!(&error, RenderError::BadMesh(message) if message.starts_with("corner 5 is at")),
                "{bad}: {error}"
            );
        }
    }

    /// Two corners at the same place: no area, so no direction to face. The
    /// normal must be zero and not "not a number".
    #[test]
    fn a_triangle_without_area_gets_a_zero_normal() {
        let mesh = Mesh {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 0.0]],
            triangles: vec![[0, 1, 2]],
        };
        let found = corners(&mesh).unwrap();
        assert_eq!(found.len(), 3);
        assert!(found.iter().all(|c| c.normal == [0.0, 0.0, 0.0]));
    }
}
