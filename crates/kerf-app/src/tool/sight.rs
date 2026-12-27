// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! From the pointer to the world: what a tool is given to work with, and
//! the few sums that turn a place in the picture into a place in the shop.
//!
//! Everything here is float millimetres, as the camera and the pointer are.
//! A tool turns its answer into whole nanometres with `kerf-geom` before it
//! writes a command.

use kerf_core::Length;
use kerf_geom::length_from_mm;
use kerf_render::{Camera, Ray, Scene};

use crate::session::Session;

/// How near counts for a snap, in points on the screen. It is turned into a
/// length at the depth of whatever is being dragged, so that a snap is as
/// easy to find from across the shop as from close by.
pub const SNAP_REACH_POINTS: f64 = 12.0;

/// The farthest a tool follows the pointer from where the drag began, in
/// millimetres: 50 m. A ray that runs nearly along the ground meets it a
/// long way off, and a part must not jump there.
pub const FARTHEST_MM: f64 = 50_000.0;

/// Where the pointer is, and what is held down with it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pointer {
    /// In points from the top left corner of the view. It may lie outside
    /// the view, as the pointer does when a drag leaves it.
    pub at: [f64; 2],
    /// Whether Shift is held.
    pub shift: bool,
}

/// What a tool sees when a gesture reaches it.
#[derive(Debug, Clone, Copy)]
pub struct Sight<'a> {
    /// The project. Without one only the tools that turn and slide the
    /// view can work, which is all the command line's `--drag` asks for.
    pub session: Option<&'a Session>,
    /// The scene on show, for finding the face under the pointer.
    pub scene: Option<&'a Scene>,
    /// The size of the view, in points.
    pub view_points: [f64; 2],
}

impl Sight<'_> {
    /// The sight of a view with no project behind it.
    #[cfg(test)]
    #[must_use]
    pub const fn of_view(view_points: [f64; 2]) -> Self {
        Self {
            session: None,
            scene: None,
            view_points,
        }
    }

    /// The line of sight through the pointer.
    #[must_use]
    pub fn ray(&self, camera: &Camera, pointer: Pointer) -> Option<Ray> {
        camera.ray(pointer.at, self.view_points)
    }

    /// How many millimetres of the world one point of the screen covers at
    /// the depth of `at_mm`: the distance between what is seen at that
    /// place in the picture and what is seen one point to its right, in the
    /// plane through `at_mm` that faces the eye.
    #[must_use]
    pub fn mm_per_point(&self, camera: &Camera, at_mm: [f64; 3]) -> Option<f64> {
        let [across, down] = camera.project(at_mm, self.view_points)?;
        let toward_eye = sub(camera.eye_mm(), at_mm);
        let beside = camera
            .ray([across + 1.0, down], self.view_points)?
            .meets_plane(at_mm, toward_eye)?;
        let apart = length(sub(beside, at_mm));
        (apart.is_finite() && apart > 0.0).then_some(apart)
    }

    /// How near counts for a snap of something at `at_mm`:
    /// [`SNAP_REACH_POINTS`] on the screen, as a length there. Nothing, so
    /// that nothing snaps, where the place cannot be seen.
    #[must_use]
    pub fn reach(&self, camera: &Camera, at_mm: [f64; 3]) -> Length {
        self.mm_per_point(camera, at_mm)
            .and_then(|mm| length_from_mm(mm * SNAP_REACH_POINTS))
            .unwrap_or(Length::ZERO)
    }
}

/// `to` less `from`.
#[must_use]
pub fn sub(to: [f64; 3], from: [f64; 3]) -> [f64; 3] {
    [to[0] - from[0], to[1] - from[1], to[2] - from[2]]
}

/// `one` and `other` added.
#[must_use]
pub fn add(one: [f64; 3], other: [f64; 3]) -> [f64; 3] {
    [one[0] + other[0], one[1] + other[1], one[2] + other[2]]
}

/// `step`, `times` over.
#[must_use]
pub fn scaled(step: [f64; 3], times: f64) -> [f64; 3] {
    [step[0] * times, step[1] * times, step[2] * times]
}

fn dot(one: [f64; 3], other: [f64; 3]) -> f64 {
    one[0] * other[0] + one[1] * other[1] + one[2] * other[2]
}

/// How long a step is.
#[must_use]
pub fn length(step: [f64; 3]) -> f64 {
    dot(step, step).sqrt()
}

/// Where a ray meets the level plane through `through_mm`: the plane a part
/// slides in when it is dragged across the floor.
#[must_use]
pub fn on_level(ray: &Ray, through_mm: [f64; 3]) -> Option<[f64; 3]> {
    near_enough(ray.meets_plane(through_mm, [0.0, 0.0, 1.0])?, through_mm)
}

/// Where a ray meets the upright plane through `through_mm` that faces the
/// camera: the plane a part rises and falls in when it is dragged with
/// Shift held. `None` when the camera looks straight down, where no upright
/// plane faces it.
#[must_use]
pub fn on_upright(ray: &Ray, through_mm: [f64; 3], camera: &Camera) -> Option<[f64; 3]> {
    let toward_eye = sub(camera.eye_mm(), through_mm);
    let level = [toward_eye[0], toward_eye[1], 0.0];
    // Less than a thousandth of the way off plumb is as good as plumb.
    if length(level) <= 1e-3 * length(toward_eye) {
        return None;
    }
    near_enough(ray.meets_plane(through_mm, level)?, through_mm)
}

fn near_enough(met: [f64; 3], from: [f64; 3]) -> Option<[f64; 3]> {
    (length(sub(met, from)) <= FARTHEST_MM).then_some(met)
}

/// How far along a line the point is that comes nearest to a ray: the line
/// through `through_mm` that runs the way `along` points, which has length
/// one. The answer is in millimetres from `through_mm`, and is below zero
/// behind it. This is how the pointer pulls an end along a part's length.
///
/// `None` if the ray runs along the line, where every point is as near as
/// every other.
#[must_use]
pub fn along_line(ray: &Ray, through_mm: [f64; 3], along: [f64; 3]) -> Option<f64> {
    // The nearest points of two lines: the step between them is square to
    // both. With the line as P + s a and the ray as Q + t b, that gives
    // two equations in s and t, solved here for s.
    let between = sub(through_mm, ray.origin_mm);
    let (line, sight) = (along, ray.direction);
    let (line_line, line_sight, sight_sight) =
        (dot(line, line), dot(line, sight), dot(sight, sight));
    let (line_between, sight_between) = (dot(line, between), dot(sight, between));
    let denominator = line_line * sight_sight - line_sight * line_sight;
    // The square of the sine of the angle between them, times both lengths
    // squared.
    if denominator <= 1e-12 * line_line * sight_sight {
        return None;
    }
    let far = (line_sight * sight_between - sight_sight * line_between) / denominator;
    (far.is_finite() && far.abs() <= FARTHEST_MM).then_some(far)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: [f64; 2] = [800.0, 600.0];

    fn camera() -> Camera {
        Camera {
            target_mm: [0.0, 0.0, 0.0],
            distance_mm: 2000.0,
            yaw_degrees: 30.0,
            pitch_degrees: 40.0,
            field_of_view_degrees: 35.0,
        }
    }

    fn close(one: [f64; 3], other: [f64; 3]) -> bool {
        length(sub(one, other)) < 1e-6
    }

    /// The ray through the place where a point is seen meets the level
    /// plane through that point at the point, and the upright plane too.
    #[test]
    fn a_point_is_found_again_through_the_place_it_is_seen_at() {
        let camera = camera();
        let sight = Sight::of_view(VIEW);
        for point in [[120.0, -340.0, 0.0], [-75.0, 60.0, 38.1], [0.0, 0.0, 500.0]] {
            let at = camera.project(point, VIEW).expect("in front of the eye");
            let ray = sight
                .ray(&camera, Pointer { at, shift: false })
                .expect("a line of sight");
            assert!(close(on_level(&ray, point).expect("level"), point));
            assert!(close(
                on_upright(&ray, point, &camera).expect("upright"),
                point
            ));
        }
    }

    /// A pointer that goes straight up the screen moves a point in the
    /// upright plane up, and leaves its X and Y nearly where they were
    /// compared with the climb: the plane faces the camera.
    #[test]
    fn the_upright_plane_turns_a_climb_on_the_screen_into_height() {
        let camera = camera();
        let sight = Sight::of_view(VIEW);
        let point = [100.0, 50.0, 0.0];
        let [across, down] = camera.project(point, VIEW).expect("seen");
        let higher = sight
            .ray(
                &camera,
                Pointer {
                    at: [across, down - 40.0],
                    shift: true,
                },
            )
            .expect("a line of sight");
        let met = on_upright(&higher, point, &camera).expect("upright");
        assert!(met[2] > 10.0, "{met:?}");
        // The plane holds the point and faces the eye across the floor.
        let toward_eye = sub(camera.eye_mm(), point);
        let off_plane = (met[0] - point[0]) * toward_eye[0] + (met[1] - point[1]) * toward_eye[1];
        assert!(off_plane.abs() < 1e-6, "{off_plane}");
    }

    /// Looking straight down there is no upright plane that faces the eye.
    #[test]
    fn straight_down_has_no_upright_plane() {
        let down = Camera {
            pitch_degrees: 90.0,
            ..camera()
        };
        let sight = Sight::of_view(VIEW);
        let ray = sight
            .ray(
                &down,
                Pointer {
                    at: [400.0, 300.0],
                    shift: true,
                },
            )
            .expect("a line of sight");
        assert_eq!(on_upright(&ray, [0.0, 0.0, 0.0], &down), None);
    }

    /// A point 250 mm along a line is found through the place it is seen
    /// at, and a ray that runs along the line finds nothing.
    #[test]
    fn the_pointer_finds_how_far_along_a_line_it_is() {
        let camera = camera();
        let sight = Sight::of_view(VIEW);
        let (through, along) = ([10.0, 20.0, 30.0], [1.0, 0.0, 0.0]);
        for far in [250.0, -80.0, 0.0] {
            let point = add(through, scaled(along, far));
            let at = camera.project(point, VIEW).expect("seen");
            let ray = sight
                .ray(&camera, Pointer { at, shift: false })
                .expect("a line of sight");
            let found = along_line(&ray, through, along).expect("the lines cross");
            assert!((found - far).abs() < 1e-6, "{found} for {far}");
        }
        let along_the_line = Ray {
            origin_mm: [-500.0, 20.0, 30.0],
            direction: [1.0, 0.0, 0.0],
        };
        assert_eq!(along_line(&along_the_line, through, along), None);
    }

    /// One point of the screen at the target's depth: the picture is 600
    /// points tall and takes in 35 degrees, so at 2000 mm it shows
    /// 2 x 2000 x tan(17.5 degrees) = 1261.2 mm, which is 2.102 mm a point.
    /// Twelve points is then 25.2 mm.
    #[test]
    fn the_reach_of_a_snap_is_twelve_points_at_the_parts_depth() {
        let camera = camera();
        let sight = Sight::of_view(VIEW);
        let mm = sight
            .mm_per_point(&camera, [0.0, 0.0, 0.0])
            .expect("the target is seen");
        let by_hand = 2.0 * 2000.0 * (17.5_f64).to_radians().tan() / 600.0;
        assert!((mm - by_hand).abs() < 1e-6, "{mm} and {by_hand}");
        let reach = sight.reach(&camera, [0.0, 0.0, 0.0]);
        assert!((reach.nm() - 25_224_000).abs() < 2_000, "{} nm", reach.nm());
        // Twice as far away, twice the reach.
        let farther = Camera {
            distance_mm: 4000.0,
            ..camera
        };
        let twice = sight.reach(&farther, [0.0, 0.0, 0.0]);
        assert!((twice.nm() - 2 * reach.nm()).abs() < 4, "{}", twice.nm());
    }
}
