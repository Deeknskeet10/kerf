// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Between the pointer and the world: the line of sight through a pixel,
//! the pixel a point is seen at, and sliding and zooming the view.
//!
//! A place in the picture is counted in pixels from its top left corner, X
//! to the right and Y down, and need not be a whole number. The picture's
//! size is given in the same unit, so the app may count both in its own
//! points or both in the screen's pixels.

use glam::DVec3;

use super::Camera;
use crate::pick::Ray;

/// The nearest the eye may come to its target by zooming, in millimetres:
/// near enough to see a sixty-fourth of an inch plainly.
const NEAREST_MM: f64 = 10.0;
/// The farthest the eye may go from its target by zooming, in millimetres:
/// 200 m, which takes in any building a woodworker frames.
const FARTHEST_MM: f64 = 200_000.0;

/// Half of what a picture takes in at a depth of one: across, then up.
///
/// The camera's field of view is that of the picture's shorter side, as in
/// [`Camera::sight`], which the adapter draws with.
fn half_reach(camera: &Camera, [width, height]: [f64; 2]) -> Option<[f64; 2]> {
    let has_pixels = width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0;
    if !has_pixels || camera.check().is_err() {
        return None;
    }
    let half = (camera.field_of_view_degrees / 2.0).to_radians().tan();
    let shape = width / height;
    Some(if shape >= 1.0 {
        [half * shape, half]
    } else {
        [half, half / shape]
    })
}

impl Camera {
    /// The line of sight through a place in the picture: from the eye,
    /// through the point `at_px`, onward into the scene. Its direction has
    /// length one. [`crate::Scene::pick`] follows it to an item, and
    /// [`Ray::meets_plane`] to the ground or a face.
    ///
    /// `at_px` may lie outside the picture, as the pointer does when a drag
    /// leaves the view. `None` if the camera cannot give a picture, if the
    /// picture has no size, or if a number here is not one.
    #[must_use]
    pub fn ray(&self, at_px: [f64; 2], viewport_px: [f64; 2]) -> Option<Ray> {
        let [half_across, half_up] = half_reach(self, viewport_px)?;
        let frame = self.frame();
        // From -1 at the left and the bottom to 1 at the right and the top.
        let across = 2.0 * at_px[0] / viewport_px[0] - 1.0;
        let up = 1.0 - 2.0 * at_px[1] / viewport_px[1];
        let direction = (frame.right * (across * half_across) + frame.up * (up * half_up)
            - frame.back)
            .normalize_or_zero();
        (direction != DVec3::ZERO).then(|| Ray {
            origin_mm: self.eye_mm(),
            direction: direction.to_array(),
        })
    }

    /// The place in the picture where a point of the world is seen, in
    /// pixels from the top left corner. The app draws handles and snap marks
    /// there, over the picture.
    ///
    /// The place may lie outside the picture. `None` for a point that is
    /// level with the eye or behind it, and if the camera cannot give a
    /// picture, the picture has no size, or a number here is not one.
    ///
    /// This is the opposite of [`Camera::ray`]: any point on the ray through
    /// a pixel is seen at that pixel.
    #[must_use]
    pub fn project(&self, point_mm: [f64; 3], viewport_px: [f64; 2]) -> Option<[f64; 2]> {
        let [half_across, half_up] = half_reach(self, viewport_px)?;
        let frame = self.frame();
        let from_eye = DVec3::from_array(point_mm) - DVec3::from_array(self.eye_mm());
        let depth = -from_eye.dot(frame.back);
        // Written this way round so that a depth that is not a number is
        // not in front either.
        let in_front = depth > 0.0;
        if !in_front {
            return None;
        }
        let across = from_eye.dot(frame.right) / (depth * half_across);
        let up = from_eye.dot(frame.up) / (depth * half_up);
        let place = [
            (across + 1.0) / 2.0 * viewport_px[0],
            (1.0 - up) / 2.0 * viewport_px[1],
        ];
        place.iter().all(|value| value.is_finite()).then_some(place)
    }

    /// The camera after the pointer has dragged the view by `by_px`: the
    /// target and the eye slide together, the other way, so that what was
    /// under the pointer stays under it.
    ///
    /// That holds exactly for anything as far from the eye as the target
    /// is, which is the ground or the part the view was last framed on.
    /// What is nearer slides farther than the pointer, and what is beyond
    /// slides less, as a landscape does from a train window.
    ///
    /// The angles and the distance stay. A drag that is not a number, or a
    /// picture with no size, leaves the camera as it was.
    #[must_use]
    pub fn panned(&self, by_px: [f64; 2], viewport_px: [f64; 2]) -> Self {
        let Some([_, half_up]) = half_reach(self, viewport_px) else {
            return *self;
        };
        // The world's millimetres to one pixel, at the target's distance.
        let per_pixel = 2.0 * self.distance_mm * half_up / viewport_px[1];
        let frame = self.frame();
        let slide = (frame.up * by_px[1] - frame.right * by_px[0]) * per_pixel;
        let target = DVec3::from_array(self.target_mm) + slide;
        if !target.is_finite() {
            return *self;
        }
        Self {
            target_mm: target.to_array(),
            ..*self
        }
    }

    /// The camera `factor` times as far from its target: nearer for a factor
    /// below one, farther for one above. The target and the angles stay, so
    /// the middle of the picture stays where it is.
    ///
    /// The eye comes no nearer than 10 mm and goes no farther than 200 m. A
    /// factor that is not above zero, or not a number, leaves the camera as
    /// it was.
    #[must_use]
    pub fn zoomed(&self, factor: f64) -> Self {
        let usable = factor.is_finite() && factor > 0.0;
        if !usable {
            return *self;
        }
        let distance = self.distance_mm * factor;
        // A distance that was never a number comes out as the nearest:
        // `clamp` would hand it back as it came.
        let distance_mm = if distance.is_nan() {
            NEAREST_MM
        } else {
            distance.clamp(NEAREST_MM, FARTHEST_MM)
        };
        Self {
            distance_mm,
            ..*self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;

    /// A tall thin box, 40 x 90 x 600 mm, as in the camera's own tests.
    const TALL: ([f64; 3], [f64; 3]) = ([0.0, 0.0, 0.0], [40.0, 90.0, 600.0]);

    fn close(found: f64, expected: f64, within: f64) -> bool {
        (found - expected).abs() <= within
    }

    /// Several cameras: the home view, one turned a long way round and
    /// looking up from below, one that looks straight down through a wide
    /// lens, and one close in with a narrow one.
    fn cameras() -> [Camera; 4] {
        let home = Camera::home(TALL.0, TALL.1);
        [
            home,
            Camera {
                yaw_degrees: 215.0,
                pitch_degrees: -40.0,
                ..home
            },
            Camera {
                target_mm: [-300.0, 20.0, 5.0],
                distance_mm: 2500.0,
                yaw_degrees: 10.0,
                pitch_degrees: 90.0,
                field_of_view_degrees: 100.0,
            },
            Camera {
                target_mm: [1.0, 2.0, 3.0],
                distance_mm: 80.0,
                yaw_degrees: -75.0,
                pitch_degrees: 12.0,
                field_of_view_degrees: 8.0,
            },
        ]
    }

    /// Pictures that are wide, tall and square, and one of an odd size.
    const VIEWPORTS: [[f64; 2]; 4] = [
        [1280.0, 720.0],
        [720.0, 1280.0],
        [600.0, 600.0],
        [333.5, 211.25],
    ];

    /// The ray through the middle of the picture starts at the eye and
    /// points at the target, by hand for the home view of the tall box
    /// (`camera.rs` works the eye out): the eye is 1,112.1045 mm from the
    /// target (20, 45, 300) along (0.4330127, 0.75, 0.5), so the ray points
    /// along (-0.4330127, -0.75, -0.5).
    #[test]
    fn the_ray_through_the_middle_points_at_the_target() {
        let camera = Camera::home(TALL.0, TALL.1);
        let ray = camera.ray([640.0, 360.0], [1280.0, 720.0]).unwrap();
        assert_eq!(ray.origin_mm, camera.eye_mm());
        for (found, expected) in ray.direction.iter().zip([-0.433_012_7, -0.75, -0.5]) {
            assert!(close(*found, expected, 1e-6), "{:?}", ray.direction);
        }
    }

    /// The ray through a place off the middle, by hand.
    ///
    /// The eye is at (1000, 0, 0) and looks level along -X at the origin
    /// (yaw 0, pitch 0), taking in 90 degrees across the shorter side of a
    /// picture of 200 x 100. The picture's right is +Y and its up is +Z. At
    /// 90 degrees the picture reaches as far up as it is deep, and twice as
    /// far across.
    ///
    /// The place (150, 25) is half way from the middle to the right edge
    /// and half way from the middle to the top. So at a depth of 1 it is 0.5
    /// x 2 = 1 to the right and 0.5 x 1 = 0.5 up: the ray points along (-1,
    /// 1, 0.5), which has length 1.5, so (-2/3, 2/3, 1/3).
    #[test]
    fn the_ray_through_a_pixel_follows_hand_arithmetic() {
        let camera = Camera {
            target_mm: [0.0, 0.0, 0.0],
            distance_mm: 1000.0,
            yaw_degrees: 0.0,
            pitch_degrees: 0.0,
            field_of_view_degrees: 90.0,
        };
        let ray = camera.ray([150.0, 25.0], [200.0, 100.0]).unwrap();
        assert_eq!(ray.origin_mm.map(f64::round), [1000.0, 0.0, 0.0]);
        for (found, expected) in ray.direction.iter().zip([-2.0 / 3.0, 2.0 / 3.0, 1.0 / 3.0]) {
            assert!(close(*found, expected, 1e-12), "{:?}", ray.direction);
        }

        // And back: the point 1.5 mm along that ray is seen at (150, 25).
        let place = camera.project([999.0, 1.0, 0.5], [200.0, 100.0]).unwrap();
        assert!(
            close(place[0], 150.0, 1e-9) && close(place[1], 25.0, 1e-9),
            "{place:?}"
        );
    }

    /// `project` puts a point where the adapter draws it: the same pixel as
    /// the matrix that is handed to the shader, for every camera and every
    /// shape of picture here. A picture's size is whole pixels on the
    /// adapter, so the odd size is left out.
    #[test]
    fn a_point_is_seen_where_the_adapter_draws_it() {
        let points = [
            [20.0, 45.0, 600.0],
            [0.0, 0.0, 0.0],
            [-130.0, 310.0, 75.0],
            [40.0, 90.0, 300.0],
        ];
        for camera in cameras() {
            for viewport in &VIEWPORTS[..3] {
                let (width, height) = (viewport[0] as u32, viewport[1] as u32);
                let sight = camera.sight(width, height, None).unwrap();
                for point in points {
                    let Some(place) = camera.project(point, *viewport) else {
                        // Behind the eye for this camera: nothing to compare.
                        continue;
                    };
                    let (x, y) = sight.place(point, width, height);
                    assert!(
                        close(place[0], x, 1e-6) && close(place[1], y, 1e-6),
                        "{camera:?}, {viewport:?}, {point:?}: {place:?} and ({x}, {y})"
                    );
                }
            }
        }
        // The target is in front of every camera, in the middle.
        for camera in cameras() {
            let place = camera.project(camera.target_mm, [1280.0, 720.0]).unwrap();
            assert!(
                close(place[0], 640.0, 1e-9) && close(place[1], 360.0, 1e-9),
                "{place:?}"
            );
        }
    }

    /// `ray` and `project` are each other's opposite: a point on the ray
    /// through a place is seen at that place, to within a hundredth of a
    /// pixel, near the eye and far from it, for places in the picture, on
    /// its corners and outside it.
    #[test]
    fn projecting_a_point_on_a_ray_gives_the_pixel_back() {
        for camera in cameras() {
            for viewport in VIEWPORTS {
                let [width, height] = viewport;
                let places = [
                    [0.0, 0.0],
                    [width, height],
                    [width / 2.0, height / 2.0],
                    [0.3 * width, 0.9 * height],
                    [17.25, 3.5],
                    [-40.0, height + 25.0],
                ];
                for at in places {
                    let ray = camera.ray(at, viewport).unwrap();
                    let direction = DVec3::from_array(ray.direction);
                    assert!(close(direction.length(), 1.0, 1e-12));
                    for along in [1.0, camera.distance_mm, 40.0 * camera.distance_mm] {
                        let point = DVec3::from_array(ray.origin_mm) + direction * along;
                        let back = camera.project(point.to_array(), viewport).unwrap();
                        assert!(
                            close(back[0], at[0], 0.01) && close(back[1], at[1], 0.01),
                            "{camera:?}, {viewport:?}: {at:?} came back as {back:?} \
                             from {along} mm along the ray"
                        );
                    }
                }
            }
        }
    }

    /// A point behind the eye, and one level with it, is seen nowhere.
    #[test]
    fn a_point_behind_the_eye_is_seen_nowhere() {
        let camera = Camera {
            target_mm: [0.0, 0.0, 0.0],
            distance_mm: 1000.0,
            yaw_degrees: 0.0,
            pitch_degrees: 0.0,
            field_of_view_degrees: 90.0,
        };
        let viewport = [200.0, 100.0];
        // The eye is at x = 1000 and looks along -X.
        assert!(camera.project([999.0, 0.0, 0.0], viewport).is_some());
        assert_eq!(camera.project([1000.0, 5.0, 5.0], viewport), None);
        assert_eq!(camera.project([1500.0, 0.0, 0.0], viewport), None);
        assert_eq!(camera.project([f64::NAN, 0.0, 0.0], viewport), None);
    }

    /// What was under the pointer before a pan is under the moved pointer
    /// after it.
    ///
    /// For each camera and picture the pointer starts at a place, and the
    /// point under it is taken on the plane through the target that faces
    /// the eye. After a drag by (37, -52.5) pixels that point is seen 37
    /// pixels to the right and 52.5 pixels up from where it was, to within a
    /// hundredth of a pixel. The angles and the distance are as they were.
    #[test]
    fn what_was_under_the_pointer_stays_under_it_after_a_pan() {
        let drag = [37.0, -52.5];
        for camera in cameras() {
            for viewport in VIEWPORTS {
                let start = [0.3 * viewport[0], 0.6 * viewport[1]];
                let ray = camera.ray(start, viewport).unwrap();
                let towards_eye = (DVec3::from_array(camera.eye_mm())
                    - DVec3::from_array(camera.target_mm))
                .to_array();
                let under = ray.meets_plane(camera.target_mm, towards_eye).unwrap();

                let panned = camera.panned(drag, viewport);
                let after = panned.project(under, viewport).unwrap();
                assert!(
                    close(after[0], start[0] + drag[0], 0.01)
                        && close(after[1], start[1] + drag[1], 0.01),
                    "{camera:?}, {viewport:?}: {start:?} went to {after:?}"
                );
                assert_eq!(
                    (
                        panned.distance_mm,
                        panned.yaw_degrees,
                        panned.pitch_degrees,
                        panned.field_of_view_degrees
                    ),
                    (
                        camera.distance_mm,
                        camera.yaw_degrees,
                        camera.pitch_degrees,
                        camera.field_of_view_degrees
                    )
                );
            }
        }
    }

    /// A pan by hand. The eye is at (1000, 0, 0) and looks level along -X,
    /// taking in 90 degrees across the shorter side of a picture 200 x 100.
    /// At the target's distance the picture is 2 x 1000 = 2,000 mm tall over
    /// 100 pixels: 20 mm to the pixel. Right in the picture is +Y and up is
    /// +Z.
    ///
    /// A drag 10 pixels to the right and 5 down moves the scene 200 mm
    /// along +Y and 100 mm along -Z in the picture, so the target goes the
    /// other way: to (0, -200, 100).
    #[test]
    fn a_pan_moves_the_target_against_the_drag() {
        let camera = Camera {
            target_mm: [0.0, 0.0, 0.0],
            distance_mm: 1000.0,
            yaw_degrees: 0.0,
            pitch_degrees: 0.0,
            field_of_view_degrees: 90.0,
        };
        let panned = camera.panned([10.0, 5.0], [200.0, 100.0]);
        for (found, expected) in panned.target_mm.iter().zip([0.0, -200.0, 100.0]) {
            assert!(close(*found, expected, 1e-9), "{:?}", panned.target_mm);
        }
    }

    /// Zooming multiplies the distance and holds it between 10 mm and 200
    /// m. The home view of the tall box is 1,112.1045 mm out (`camera.rs`).
    #[test]
    fn zooming_keeps_within_its_limits() {
        let home = Camera::home(TALL.0, TALL.1);
        let nearer = home.zoomed(0.5);
        assert!(close(nearer.distance_mm, 556.052_25, 1e-3));
        let farther = home.zoomed(4.0);
        assert!(close(farther.distance_mm, 4448.418, 1e-3));
        // Everything but the distance stays.
        assert_eq!(
            Camera {
                distance_mm: home.distance_mm,
                ..farther
            },
            home
        );

        // A hundred steps in and a hundred steps out stop at the limits.
        let (mut near, mut far) = (home, home);
        for _ in 0..100 {
            near = near.zoomed(0.8);
            far = far.zoomed(1.25);
        }
        assert_eq!(near.distance_mm, 10.0);
        assert_eq!(far.distance_mm, 200_000.0);
        assert_eq!(home.zoomed(1e-300).distance_mm, 10.0);
        assert_eq!(home.zoomed(1e300).distance_mm, 200_000.0);
        // Both ends still give a picture.
        assert!(near.sight(1280, 720, None).is_ok());
        assert!(far.sight(1280, 720, None).is_ok());
    }

    fn every_number_is_one(camera: &Camera) -> bool {
        camera.target_mm.iter().all(|value| value.is_finite())
            && camera.distance_mm.is_finite()
            && camera.yaw_degrees.is_finite()
            && camera.pitch_degrees.is_finite()
            && camera.field_of_view_degrees.is_finite()
    }

    /// Neither a pan nor a zoom hands back anything that is not a number,
    /// whatever it is asked: a drag or a factor that is not one, a picture
    /// with no size, and a drag too long to hold.
    #[test]
    fn a_pan_or_a_zoom_never_gives_something_that_is_not_a_number() {
        let home = Camera::home(TALL.0, TALL.1);
        let viewport = [1280.0, 720.0];
        for drag in [
            [f64::NAN, 0.0],
            [0.0, f64::INFINITY],
            [f64::NEG_INFINITY, f64::NAN],
            [1e308, 1e308],
        ] {
            let panned = home.panned(drag, viewport);
            assert!(every_number_is_one(&panned), "{drag:?}: {panned:?}");
        }
        assert_eq!(home.panned([f64::NAN, 0.0], viewport), home);
        for viewport in [[0.0, 720.0], [1280.0, 0.0], [f64::NAN, 720.0], [-5.0, 5.0]] {
            assert_eq!(home.panned([10.0, 10.0], viewport), home, "{viewport:?}");
            assert_eq!(home.ray([1.0, 1.0], viewport), None, "{viewport:?}");
            assert_eq!(home.project(home.target_mm, viewport), None, "{viewport:?}");
        }
        for factor in [f64::NAN, f64::INFINITY, 0.0, -2.0, f64::NEG_INFINITY] {
            assert_eq!(home.zoomed(factor), home, "{factor}");
        }

        // A camera whose distance was never a number comes out of a zoom
        // with one.
        let lost = Camera {
            distance_mm: f64::NAN,
            ..home
        };
        assert_eq!(lost.zoomed(2.0).distance_mm, 10.0);
        assert!(every_number_is_one(&lost.zoomed(2.0)));
        // It gives no ray and sees no point, and a pan leaves it alone.
        assert_eq!(lost.ray([1.0, 1.0], viewport), None);
        assert_eq!(lost.project([0.0, 0.0, 0.0], viewport), None);
        assert!(lost.panned([5.0, 5.0], viewport).distance_mm.is_nan());
        assert_eq!(home.ray([f64::NAN, 1.0], viewport), None);
    }
}
