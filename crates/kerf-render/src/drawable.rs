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
    /// Millimetres in the mesh's own frame. Where the mesh stands in the
    /// world is sent beside it, once for each item that shows it.
    pub(crate) position: [f32; 3],
    /// The direction the corner's triangle faces, of length one. All zero
    /// for a triangle with no area, which covers no pixel anyway.
    pub(crate) normal: [f32; 3],
}

/// A ball that holds everything that is drawn: about the middle of the box
/// round it, out to the box's corners. The camera sets the nearest and
/// farthest depth from it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ball {
    /// The middle, in millimetres in the world.
    pub(crate) centre: DVec3,
    /// From the middle to the surface, in millimetres.
    pub(crate) radius: f64,
}

impl Ball {
    /// The ball round a box, given the box's lowest and highest corner:
    /// about its middle, out to its corners.
    pub(crate) fn round((lowest, highest): (DVec3, DVec3)) -> Self {
        Self {
            centre: (lowest + highest) / 2.0,
            radius: (highest - lowest).length() / 2.0,
        }
    }
}

/// A box in millimetres: its lowest corner, then its highest.
pub(crate) type Reach = (DVec3, DVec3);

/// The smallest box that holds both boxes.
pub(crate) fn joined(first: Option<Reach>, second: Option<Reach>) -> Option<Reach> {
    match (first, second) {
        (Some((low, high)), Some((lowest, highest))) => Some((low.min(lowest), high.max(highest))),
        (one, other) => one.or(other),
    }
}

/// A mesh made ready to draw.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Drawable {
    /// Three corners for each triangle.
    pub(crate) corners: Vec<Corner>,
    /// The box round the corners that a triangle uses, in the mesh's own
    /// frame. `None` if there are no triangles: an empty solid is nowhere.
    pub(crate) reach: Option<Reach>,
}

impl Drawable {
    /// The ball round the mesh where it lies in its own frame.
    #[cfg(test)]
    pub(crate) fn around(&self) -> Option<Ball> {
        self.reach.map(Ball::round)
    }
}

/// Turns a mesh into three corners per triangle, each with the triangle's
/// normal, and finds the box round them.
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
    let mut reach: Option<Reach> = None;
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
    Ok(Drawable { corners, reach })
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
        let ball = drawable(&mesh).unwrap().around().unwrap();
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
        assert_eq!(ready.reach, None);
        assert_eq!(ready.around(), None);
    }

    /// Two boxes become the one box that holds both, and a box joined with
    /// nothing is itself.
    #[test]
    fn two_boxes_join_into_the_box_that_holds_both() {
        let low = (DVec3::new(0.0, 5.0, -1.0), DVec3::new(2.0, 6.0, 0.0));
        let high = (DVec3::new(1.0, -3.0, 0.0), DVec3::new(9.0, 5.5, 4.0));
        assert_eq!(
            joined(Some(low), Some(high)),
            Some((DVec3::new(0.0, -3.0, -1.0), DVec3::new(9.0, 6.0, 4.0)))
        );
        assert_eq!(joined(Some(low), None), Some(low));
        assert_eq!(joined(None, Some(high)), Some(high));
        assert_eq!(joined(None, None), None);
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
