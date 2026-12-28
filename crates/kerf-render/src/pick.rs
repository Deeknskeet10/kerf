// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Finding what is under the pointer.
//!
//! [`crate::Camera::ray`] gives the line of sight through a pixel, and
//! [`Scene::pick`] follows it to the nearest item. This is plain arithmetic
//! on the scene's own meshes: it needs no adapter, so a tool can ask it
//! between pictures and a test can ask it with no picture at all.

use glam::{DMat3, DVec3};

use crate::camera::Camera;
use crate::scene::{Item, Scene};

/// How close to the edge of a triangle a ray may pass outside it and still
/// count as a hit, as a share of the triangle's size. Without it a ray aimed
/// exactly at the line between two triangles of one face could slip between
/// them through a rounding error.
const EDGE_SLACK: f64 = 1e-9;

/// A triangle counts as edge-on to a ray, and is passed over, when the sine
/// of the angle between them is at most this.
const EDGE_ON: f64 = 1e-12;

/// A line of sight: from a point, onward in one direction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    /// Where the ray starts, in millimetres in the world.
    pub origin_mm: [f64; 3],
    /// The way it points. [`crate::Camera::ray`] gives a direction of length
    /// one; any length but zero will do.
    pub direction: [f64; 3],
}

/// Where a ray met an item.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// The [`Item::id`] of the item that was met.
    pub id: u64,
    /// The place on the item's surface, in millimetres in the world.
    pub point_mm: [f64; 3],
    /// The way the face that was met points, outward from the item, in the
    /// world, of length one.
    pub normal: [f64; 3],
    /// From the ray's origin to that place, in millimetres.
    pub distance_mm: f64,
}

impl Ray {
    /// Where the ray meets a plane, in millimetres in the world: the plane
    /// through `point_mm` that faces along `normal`. A tool that drags a
    /// part over the ground or across a face asks this.
    ///
    /// The plane has two sides and the ray may come from either. `None` if
    /// the ray runs along the plane, if the plane is behind the ray's
    /// origin, or if any number here is not one.
    #[must_use]
    pub fn meets_plane(&self, point_mm: [f64; 3], normal: [f64; 3]) -> Option<[f64; 3]> {
        let origin = DVec3::from_array(self.origin_mm);
        let direction = DVec3::from_array(self.direction);
        let normal = DVec3::from_array(normal);
        let towards = direction.dot(normal);
        // Compared with the sine of the angle between the ray and the plane.
        // Written this way round so that a number that is not one fails.
        let crosses = towards.abs() > EDGE_ON * direction.length() * normal.length();
        if !crosses {
            return None;
        }
        let along = (DVec3::from_array(point_mm) - origin).dot(normal) / towards;
        let met = origin + direction * along;
        (along >= 0.0 && met.is_finite()).then(|| met.to_array())
    }
}

impl Scene {
    /// The nearest item a ray meets, among those that can be picked.
    ///
    /// The ray is tried against every triangle of every pickable item where
    /// it stands. A triangle is met from its outer side only, which is the
    /// side that is drawn, so a ray that starts inside an item passes out of
    /// it. An item with [`Item::pickable`] off is passed through as if it
    /// were not there.
    ///
    /// Of two hits at the same distance the item that comes first in the
    /// scene wins. `None` if the ray meets nothing, or if its numbers give
    /// no line.
    #[must_use]
    pub fn pick(&self, ray: &Ray) -> Option<Hit> {
        let origin = DVec3::from_array(ray.origin_mm);
        let direction = DVec3::from_array(ray.direction).normalize_or_zero();
        if !origin.is_finite() || direction == DVec3::ZERO {
            return None;
        }
        let mut nearest: Option<Hit> = None;
        for item in self.items.iter().filter(|item| item.pickable) {
            let within = nearest.map_or(f64::INFINITY, |hit| hit.distance_mm);
            if let Some(hit) = meet(item, origin, direction, within) {
                nearest = Some(hit);
            }
        }
        nearest
    }
}

/// Where a ray first meets one item, if that is nearer than `within`.
///
/// The ray is taken into the item's own frame, so that the mesh is used as
/// it is. A rigid move keeps lengths, so a distance along the ray is the
/// same in both frames.
fn meet(item: &Item, origin: DVec3, direction: DVec3, within: f64) -> Option<Hit> {
    // The placement turns, then shifts. It holds the turn as rows; taken as
    // columns they are the turn's transpose, which is the turn back.
    let back = DMat3::from_cols_array_2d(&item.placement.rotation);
    let turn = back.transpose();
    let local_origin = back * (origin - DVec3::from_array(item.placement.translation));
    let local_direction = back * direction;

    let corner = |index: u32| {
        usize::try_from(index)
            .ok()
            .and_then(|index| item.mesh.positions.get(index))
            .map(|position| DVec3::from_array(*position))
    };
    let mut nearest: Option<(f64, DVec3)> = None;
    for &[a, b, c] in &item.mesh.triangles {
        // A triangle that names a corner the mesh lacks is passed over.
        // Drawing the scene reports it.
        let (Some(a), Some(b), Some(c)) = (corner(a), corner(b), corner(c)) else {
            continue;
        };
        let limit = nearest.map_or(within, |(distance, _)| distance);
        if let Some(distance) = meet_triangle(local_origin, local_direction, [a, b, c])
            && distance < limit
        {
            nearest = Some((distance, (b - a).cross(c - a)));
        }
    }
    nearest.map(|(distance_mm, normal)| Hit {
        id: item.id,
        point_mm: (origin + direction * distance_mm).to_array(),
        normal: (turn * normal).normalize_or_zero().to_array(),
        distance_mm,
    })
}

/// How far along a ray it meets a triangle from the triangle's outer side,
/// the side its corners run counter-clockwise on. `direction` has length
/// one.
///
/// This is the Möller–Trumbore method: the meeting point is written as `a +
/// u (b - a) + v (c - a)`, and it lies in the triangle when `u`, `v` and
/// `1 - u - v` are all at least zero.
fn meet_triangle(origin: DVec3, direction: DVec3, [a, b, c]: [DVec3; 3]) -> Option<f64> {
    let (first, second) = (b - a, c - a);
    let across = direction.cross(second);
    // This is minus the direction's share along the triangle's normal times
    // twice the triangle's area: above zero when the ray comes at the outer
    // side.
    let facing = first.dot(across);
    let from_outside = facing > EDGE_ON * first.length() * second.length();
    if !from_outside {
        return None;
    }
    let from_corner = origin - a;
    let u = from_corner.dot(across) / facing;
    let around = from_corner.cross(first);
    let v = direction.dot(around) / facing;
    if u < -EDGE_SLACK || v < -EDGE_SLACK || u + v > 1.0 + EDGE_SLACK {
        return None;
    }
    let distance = second.dot(around) / facing;
    (distance >= 0.0).then_some(distance)
}

/// A corner of an item that the pointer has caught.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    /// The [`Item::id`] of the item the corner is a corner of.
    pub id: u64,
    /// The corner, in millimetres in the world.
    pub point_mm: [f64; 3],
    /// Where it is seen in the picture, in pixels from the top left.
    pub at_px: [f64; 2],
}

impl Scene {
    /// The corner of a pickable item nearest to `at_px` in the picture,
    /// within `reach_px` of it: one of the mesh's own corners, so of the
    /// shape as it is drawn, which for a part is the shape it will be cut
    /// to. The measuring tool catches on it.
    ///
    /// A corner hidden behind an item nearer the eye is passed over, unless
    /// `see_through` says the items are drawn so that it can be seen. Of
    /// two corners at the same place in the picture the nearer the eye is
    /// taken. `None` if no corner is in reach.
    #[must_use]
    pub fn corner_near(
        &self,
        camera: &Camera,
        viewport_px: [f64; 2],
        at_px: [f64; 2],
        reach_px: f64,
        see_through: bool,
    ) -> Option<Corner> {
        let eye = DVec3::from_array(camera.eye_mm());
        let pointer = DVec3::new(at_px[0], at_px[1], 0.0);
        let mut best: Option<(f64, f64, Corner)> = None;
        for item in self.items.iter().filter(|item| item.pickable) {
            let back = DMat3::from_cols_array_2d(&item.placement.rotation);
            let turn = back.transpose();
            let shift = DVec3::from_array(item.placement.translation);
            for position in &item.mesh.positions {
                let world = turn * DVec3::from_array(*position) + shift;
                let Some(seen) = camera.project(world.to_array(), viewport_px) else {
                    continue;
                };
                let off = DVec3::new(seen[0], seen[1], 0.0).distance(pointer);
                // A distance that is not a number is out of reach too.
                let in_reach = off <= reach_px;
                if !in_reach {
                    continue;
                }
                let depth = world.distance(eye);
                let better = best.as_ref().is_none_or(|(best_off, best_depth, _)| {
                    off < best_off - 1e-6 || (off - best_off).abs() <= 1e-6 && depth < *best_depth
                });
                if !better {
                    continue;
                }
                if !see_through && !self.in_sight(camera, viewport_px, seen, depth) {
                    continue;
                }
                best = Some((
                    off,
                    depth,
                    Corner {
                        id: item.id,
                        point_mm: world.to_array(),
                        at_px: seen,
                    },
                ));
            }
        }
        best.map(|(_, _, corner)| corner)
    }

    /// Whether a point `depth` from the eye, seen at `seen_px`, is the
    /// first thing the line of sight through it meets: nothing pickable
    /// stands nearer, give or take a hundredth of a millimetre and a
    /// millionth of the distance, for the rounding of floats.
    fn in_sight(
        &self,
        camera: &Camera,
        viewport_px: [f64; 2],
        seen_px: [f64; 2],
        depth: f64,
    ) -> bool {
        let Some(ray) = camera.ray(seen_px, viewport_px) else {
            return false;
        };
        self.pick(&ray)
            .is_none_or(|hit| hit.distance_mm >= depth - 0.01 - depth * 1e-6)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use kerf_geom::RigidMm;

    use super::*;
    use crate::test_shapes::{box_mesh, item, pocketed_box, quarter_turn_about_z, shifted};

    fn close(found: [f64; 3], expected: [f64; 3]) -> bool {
        found
            .iter()
            .zip(expected)
            .all(|(found, expected)| (found - expected).abs() < 1e-9)
    }

    /// A ray along -Y from (5, 100, 5).
    fn down_y() -> Ray {
        Ray {
            origin_mm: [5.0, 100.0, 5.0],
            direction: [0.0, -1.0, 0.0],
        }
    }

    /// A cube of 10 mm with its lowest corner at its own origin.
    fn cube() -> Arc<kerf_geom::Mesh> {
        Arc::new(box_mesh([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]))
    }

    /// Two cubes in line along Y: one from y = 0 to 10, one from y = 40 to
    /// 50. The ray starts at y = 100 and runs along -Y through the middle of
    /// both, so it meets the far cube's Front face first, at y = 50: 50 mm
    /// from its origin, at (5, 50, 5), on a face that points along +Y.
    ///
    /// The order of the items in the scene must not matter.
    #[test]
    fn the_nearest_of_two_items_in_line_is_hit() {
        let mesh = cube();
        let near = item(1, &mesh, shifted([0.0, 40.0, 0.0]));
        let far = item(2, &mesh, RigidMm::IDENTITY);
        for items in [
            vec![near.clone(), far.clone()],
            vec![far.clone(), near.clone()],
        ] {
            let scene = Scene {
                items,
                ground: None,
            };
            let hit = scene.pick(&down_y()).unwrap();
            assert_eq!(hit.id, 1);
            assert!((hit.distance_mm - 50.0).abs() < 1e-9, "{hit:?}");
            assert!(close(hit.point_mm, [5.0, 50.0, 5.0]), "{hit:?}");
            assert!(close(hit.normal, [0.0, 1.0, 0.0]), "{hit:?}");
        }
    }

    /// The same two cubes with the nearer one not pickable: the ray passes
    /// through it and meets the other at y = 10, 90 mm away.
    #[test]
    fn an_item_that_cannot_be_picked_is_passed_through() {
        let mesh = cube();
        let mut near = item(1, &mesh, shifted([0.0, 40.0, 0.0]));
        near.pickable = false;
        let scene = Scene {
            items: vec![near, item(2, &mesh, RigidMm::IDENTITY)],
            ground: None,
        };
        let hit = scene.pick(&down_y()).unwrap();
        assert_eq!(hit.id, 2);
        assert!((hit.distance_mm - 90.0).abs() < 1e-9, "{hit:?}");
        assert!(close(hit.point_mm, [5.0, 10.0, 5.0]), "{hit:?}");

        // With nothing left that can be picked, nothing is hit.
        let mut scene = scene;
        scene.items[1].pickable = false;
        assert_eq!(scene.pick(&down_y()), None);
    }

    /// A ray that comes down at a slant onto the top of a box, by hand.
    ///
    /// The box is 30 x 20 x 10 mm from its own origin. The ray starts at
    /// (3, 4, 50) and points along (3, 4, -12), which has length 13. It
    /// reaches the top, z = 10, after 40 of its 12 parts down: 40 / 12 =
    /// 10 / 3 of the direction, so at (3 + 10, 4 + 13.3333, 10) = (13,
    /// 17.3333, 10), which is on the top face (x up to 30, y up to 20). The
    /// distance is 13 x 10 / 3 = 43.3333 mm. The top points along +Z.
    #[test]
    fn the_hit_point_lies_on_the_face_and_the_normal_is_that_faces() {
        let scene = Scene {
            items: vec![item(
                9,
                &Arc::new(box_mesh([0.0, 0.0, 0.0], [30.0, 20.0, 10.0])),
                RigidMm::IDENTITY,
            )],
            ground: None,
        };
        let ray = Ray {
            origin_mm: [3.0, 4.0, 50.0],
            direction: [3.0, 4.0, -12.0],
        };
        let hit = scene.pick(&ray).unwrap();
        assert_eq!(hit.id, 9);
        assert!(
            close(hit.point_mm, [13.0, 4.0 + 40.0 / 3.0, 10.0]),
            "{hit:?}"
        );
        assert!(close(hit.normal, [0.0, 0.0, 1.0]), "{hit:?}");
        assert!((hit.distance_mm - 130.0 / 3.0).abs() < 1e-9, "{hit:?}");
    }

    /// Rays that meet nothing: one that passes beside the cube, one that
    /// points away from it, and one in an empty scene.
    #[test]
    fn a_ray_that_misses_gives_none() {
        let scene = Scene {
            items: vec![item(1, &cube(), RigidMm::IDENTITY)],
            ground: None,
        };
        // 0.5 mm past the cube's side at x = 10.
        let beside = Ray {
            origin_mm: [10.5, 100.0, 5.0],
            direction: [0.0, -1.0, 0.0],
        };
        assert_eq!(scene.pick(&beside), None);
        let away = Ray {
            direction: [0.0, 1.0, 0.0],
            ..down_y()
        };
        assert_eq!(scene.pick(&away), None);
        assert_eq!(Scene::default().pick(&down_y()), None);
    }

    /// A box turned by its placement is hit where it stands, and not where
    /// its mesh lies.
    ///
    /// The mesh is 30 x 4 x 10 mm from its own origin: long along X. A
    /// quarter turn about Z takes (x, y) to (-y, x), so the box then spans
    /// x from -4 to 0 and y from 0 to 30, and a shift by (100, 0, 0) puts
    /// it at x from 96 to 100.
    ///
    /// - A ray along -Y at x = 98, z = 5 meets it at y = 30, 70 mm from y
    ///   = 100. That face is the mesh's +X end, which now points along +Y.
    /// - The same ray at x = 20 would meet the mesh where it lies in its own
    ///   frame, and must meet nothing.
    /// - A ray down the world's -X from (200, 15, 5) meets the face at x =
    ///   100, 100 mm away. That is the mesh's Back face, -Y, which the turn
    ///   points along +X.
    #[test]
    fn an_item_turned_by_its_placement_is_hit_where_it_stands() {
        let mut placement = quarter_turn_about_z();
        placement.translation = [100.0, 0.0, 0.0];
        let scene = Scene {
            items: vec![item(
                3,
                &Arc::new(box_mesh([0.0, 0.0, 0.0], [30.0, 4.0, 10.0])),
                placement,
            )],
            ground: None,
        };

        let hit = scene
            .pick(&Ray {
                origin_mm: [98.0, 100.0, 5.0],
                direction: [0.0, -1.0, 0.0],
            })
            .unwrap();
        assert!(close(hit.point_mm, [98.0, 30.0, 5.0]), "{hit:?}");
        assert!(close(hit.normal, [0.0, 1.0, 0.0]), "{hit:?}");
        assert!((hit.distance_mm - 70.0).abs() < 1e-9, "{hit:?}");

        let where_the_mesh_lies = Ray {
            origin_mm: [20.0, 100.0, 5.0],
            direction: [0.0, -1.0, 0.0],
        };
        assert_eq!(scene.pick(&where_the_mesh_lies), None);

        let hit = scene
            .pick(&Ray {
                origin_mm: [200.0, 15.0, 5.0],
                direction: [-1.0, 0.0, 0.0],
            })
            .unwrap();
        assert!(close(hit.point_mm, [100.0, 15.0, 5.0]), "{hit:?}");
        assert!(close(hit.normal, [1.0, 0.0, 0.0]), "{hit:?}");
        assert!((hit.distance_mm - 100.0).abs() < 1e-9, "{hit:?}");
    }

    /// What is picked is the mesh that is drawn, joints and all: a ray
    /// through the opening of a mortise does not meet the face the mortise
    /// was cut in. It goes on to the mortise's floor, or to one of its walls.
    ///
    /// The part is 100 x 40 x 300 mm from its own origin, with a pocket in
    /// its Front face, at y = 40: from x = 30 to 70 and z = 100 to 200, and
    /// 25 mm deep, so its floor is at y = 15.
    ///
    /// - Straight in through the middle of the opening, from (50, 200, 150)
    ///   along -Y: past the face at y = 40 to the floor at y = 15, which is
    ///   185 mm on. The floor points out through the opening, along +Y.
    /// - Beside the opening, from (10, 200, 150): the face itself, 160 mm
    ///   on, at (10, 40, 150).
    /// - In at a slant, from (10, 90, 150) along (1, -1, 0): it is at the
    ///   face's height, y = 40, after 50 mm each way, at x = 60, which is in
    ///   the opening. It goes on to the wall at x = 70 after 60 mm each way,
    ///   at y = 30, between the face and the floor: (70, 30, 150), which is
    ///   60 x root 2 = 84.853 mm from where it began. That wall points into
    ///   the pocket, along -X.
    ///
    /// The same three rays at the box the part was before the mortise was
    /// cut all meet its Front face. That is what a pick that went by the
    /// part's three sizes would say.
    #[test]
    fn a_ray_through_the_opening_of_a_mortise_does_not_meet_the_face() {
        let (min, max) = ([0.0, 0.0, 0.0], [100.0, 40.0, 300.0]);
        let mortised = Arc::new(pocketed_box(min, max, [30.0, 70.0], [100.0, 200.0], 25.0));
        let blank = Arc::new(box_mesh(min, max));
        let scene_of = |mesh: &Arc<kerf_geom::Mesh>| Scene {
            items: vec![item(5, mesh, RigidMm::IDENTITY)],
            ground: None,
        };
        let straight_in = Ray {
            origin_mm: [50.0, 200.0, 150.0],
            direction: [0.0, -1.0, 0.0],
        };
        let beside = Ray {
            origin_mm: [10.0, 200.0, 150.0],
            direction: [0.0, -1.0, 0.0],
        };
        let slanted = Ray {
            origin_mm: [10.0, 90.0, 150.0],
            direction: [1.0, -1.0, 0.0],
        };

        let scene = scene_of(&mortised);
        let hit = scene.pick(&straight_in).unwrap();
        assert_eq!(hit.id, 5);
        assert!(close(hit.point_mm, [50.0, 15.0, 150.0]), "{hit:?}");
        assert!(close(hit.normal, [0.0, 1.0, 0.0]), "{hit:?}");
        assert!((hit.distance_mm - 185.0).abs() < 1e-9, "{hit:?}");

        let hit = scene.pick(&beside).unwrap();
        assert!(close(hit.point_mm, [10.0, 40.0, 150.0]), "{hit:?}");
        assert!(close(hit.normal, [0.0, 1.0, 0.0]), "{hit:?}");
        assert!((hit.distance_mm - 160.0).abs() < 1e-9, "{hit:?}");

        let hit = scene.pick(&slanted).unwrap();
        assert!(close(hit.point_mm, [70.0, 30.0, 150.0]), "{hit:?}");
        assert!(close(hit.normal, [-1.0, 0.0, 0.0]), "{hit:?}");
        assert!(
            (hit.distance_mm - 60.0 * 2.0_f64.sqrt()).abs() < 1e-9,
            "{hit:?}"
        );

        // The box: every one of the three meets the face at y = 40.
        let scene = scene_of(&blank);
        for (ray, distance) in [
            (straight_in, 160.0),
            (beside, 160.0),
            (slanted, 50.0 * 2.0_f64.sqrt()),
        ] {
            let hit = scene.pick(&ray).unwrap();
            assert!((hit.point_mm[1] - 40.0).abs() < 1e-9, "{hit:?}");
            assert!(close(hit.normal, [0.0, 1.0, 0.0]), "{hit:?}");
            assert!((hit.distance_mm - distance).abs() < 1e-9, "{hit:?}");
        }
    }

    /// A ray that starts inside a cube passes out of it: faces are met from
    /// outside only, as they are drawn. And a ray aimed exactly at the line
    /// between the two triangles of a face meets the face.
    #[test]
    fn faces_are_met_from_outside_and_never_slipped_between() {
        let scene = Scene {
            items: vec![item(1, &cube(), RigidMm::IDENTITY)],
            ground: None,
        };
        let from_inside = Ray {
            origin_mm: [5.0, 5.0, 5.0],
            direction: [0.0, -1.0, 0.0],
        };
        assert_eq!(scene.pick(&from_inside), None);

        // The +Y face's two triangles meet along a diagonal of the square,
        // and the middle of the face, (5, 10, 5), is on it.
        let at_the_diagonal = Ray {
            origin_mm: [5.0, 100.0, 5.0],
            direction: [0.0, -3.0, 0.0],
        };
        let hit = scene.pick(&at_the_diagonal).unwrap();
        assert!(close(hit.point_mm, [5.0, 10.0, 5.0]), "{hit:?}");
        // The distance is in millimetres whatever the direction's length.
        assert!((hit.distance_mm - 90.0).abs() < 1e-9, "{hit:?}");
    }

    /// Numbers that give no line give no hit, and nothing panics. Neither
    /// does a mesh whose triangle names a corner it lacks.
    #[test]
    fn a_ray_that_is_no_line_and_a_broken_mesh_give_none() {
        let mut broken = box_mesh([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        for triangle in &mut broken.triangles {
            triangle[0] = 99;
        }
        let scene = Scene {
            items: vec![
                item(1, &Arc::new(broken), RigidMm::IDENTITY),
                item(2, &cube(), shifted([0.0, -30.0, 0.0])),
            ],
            ground: None,
        };
        // The broken item is passed over and the sound one behind it is hit.
        assert_eq!(scene.pick(&down_y()).map(|hit| hit.id), Some(2));

        for direction in [
            [0.0, 0.0, 0.0],
            [f64::NAN, -1.0, 0.0],
            [0.0, f64::NEG_INFINITY, 0.0],
        ] {
            let ray = Ray {
                direction,
                ..down_y()
            };
            assert_eq!(scene.pick(&ray), None, "{direction:?}");
        }
        let nowhere = Ray {
            origin_mm: [f64::NAN, 100.0, 5.0],
            ..down_y()
        };
        assert_eq!(scene.pick(&nowhere), None);
    }

    /// Where a ray meets the ground, by hand: from (0, 0, 100) along (3, 4,
    /// -5) it comes down 100 mm in 20 of its steps, so it lands at (60, 80,
    /// 0). The plane's two sides are alike, and so are a long and a short
    /// normal.
    #[test]
    fn a_ray_meets_a_plane_where_hand_arithmetic_puts_it() {
        let ray = Ray {
            origin_mm: [0.0, 0.0, 100.0],
            direction: [3.0, 4.0, -5.0],
        };
        for normal in [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 0.0, 250.0]] {
            let met = ray.meets_plane([7.0, -3.0, 0.0], normal).unwrap();
            assert!(close(met, [60.0, 80.0, 0.0]), "{normal:?}: {met:?}");
        }
        // An upright face at x = 30: the ray is there after 10 steps, at
        // (30, 40, 50).
        let met = ray.meets_plane([30.0, 0.0, 0.0], [1.0, 0.0, 0.0]).unwrap();
        assert!(close(met, [30.0, 40.0, 50.0]), "{met:?}");
    }

    /// No meeting point: a ray that runs along the plane, a plane behind the
    /// ray, and numbers that are not numbers.
    #[test]
    fn a_ray_that_never_reaches_a_plane_gives_none() {
        let level = Ray {
            origin_mm: [0.0, 0.0, 100.0],
            direction: [1.0, 2.0, 0.0],
        };
        assert_eq!(level.meets_plane([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), None);
        let upward = Ray {
            origin_mm: [0.0, 0.0, 100.0],
            direction: [0.0, 0.0, 1.0],
        };
        assert_eq!(upward.meets_plane([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), None);
        let down = Ray {
            origin_mm: [0.0, 0.0, 100.0],
            direction: [0.0, 0.0, -1.0],
        };
        assert_eq!(down.meets_plane([0.0, 0.0, 0.0], [0.0, 0.0, 0.0]), None);
        assert_eq!(
            down.meets_plane([0.0, 0.0, f64::NAN], [0.0, 0.0, 1.0]),
            None
        );
        let nowhere = Ray {
            origin_mm: [0.0, f64::NAN, 100.0],
            direction: [0.0, 0.0, -1.0],
        };
        assert_eq!(nowhere.meets_plane([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), None);
    }

    /// The pointer near a corner of a box catches that corner, as the box
    /// stands; one hidden behind the box is passed over, unless the view is
    /// see-through; and far from every corner nothing is caught.
    #[test]
    fn the_pointer_catches_the_corner_it_is_near_and_not_a_hidden_one() {
        let mesh = Arc::new(box_mesh([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]));
        let scene = Scene {
            items: vec![item(1, &mesh, shifted([0.0, 0.0, 0.0]))],
            ground: None,
        };
        let camera = Camera::home([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        let view = [400.0, 300.0];
        let eye = DVec3::from_array(camera.eye_mm());
        let corners: Vec<[f64; 3]> = [0.0, 10.0]
            .iter()
            .flat_map(|x| {
                [0.0, 10.0]
                    .iter()
                    .flat_map(move |y| [0.0, 10.0].map(|z| [*x, *y, z]))
            })
            .collect();
        let by_distance = |a: &&[f64; 3], b: &&[f64; 3]| {
            DVec3::from_array(**a)
                .distance(eye)
                .total_cmp(&DVec3::from_array(**b).distance(eye))
        };
        // The corner nearest the eye, with the pointer a few pixels off it.
        let nearest = *corners.iter().min_by(by_distance).unwrap();
        let seen = camera.project(nearest, view).unwrap();
        let caught = scene
            .corner_near(&camera, view, [seen[0] + 3.0, seen[1] - 2.0], 8.0, false)
            .expect("a corner in reach");
        assert_eq!(caught.id, 1);
        assert!(close(caught.point_mm, nearest), "{caught:?}");

        // Far from every corner.
        assert_eq!(
            scene.corner_near(&camera, view, [1.0, 1.0], 8.0, false),
            None
        );

        // The corner farthest from the eye is behind the box itself.
        let farthest = *corners.iter().max_by(by_distance).unwrap();
        let behind = camera.project(farthest, view).unwrap();
        let hidden = scene.corner_near(&camera, view, behind, 0.5, false);
        assert!(
            hidden.is_none_or(|corner| !close(corner.point_mm, farthest)),
            "{hidden:?}"
        );
        let through = scene
            .corner_near(&camera, view, behind, 0.5, true)
            .expect("seen through");
        assert!(close(through.point_mm, farthest), "{through:?}");
    }
}
