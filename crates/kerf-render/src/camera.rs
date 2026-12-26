// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where a picture is taken from, as plain numbers.
//!
//! The world is right-handed with Z up (ADR 0001). A part's faces are named
//! from the part's own side: Right is +X, Left is -X, Front is +Y, Back is
//! -Y, Top is +Z and Bottom is -Z. So a viewer standing in front of a part
//! has its Right face on their left, as with a person who faces them.

use glam::{DMat4, DVec3, DVec4};

use crate::RenderError;
use crate::drawable::Ball;
use crate::light::TOWARD_LIGHT;

mod pointer;

/// The home view looks from 60 degrees round from +X towards +Y: more at the
/// Front face than at the Right one.
const HOME_YAW_DEGREES: f64 = 60.0;
/// The home view looks down from 30 degrees above level.
const HOME_PITCH_DEGREES: f64 = 30.0;
/// The home view takes in 35 degrees across the picture's shorter side.
const HOME_FIELD_OF_VIEW_DEGREES: f64 = 35.0;
/// How much farther back the home view stands than the distance at which
/// the ball round the box would just touch the picture's edges.
const HOME_MARGIN: f64 = 1.1;
/// The smallest ball the home view frames, in millimetres, so that a box
/// with no size still gets a camera that can be used.
const SMALLEST_RADIUS_MM: f64 = 0.5;
/// The most that the farthest depth drawn may be times the nearest. The
/// depth buffer is at its coarsest at the far end, by about this factor
/// times one part in sixteen million of the far depth.
const DEPTH_RATIO: f64 = 1000.0;

/// Where a picture is taken from.
///
/// The eye stands `distance_mm` from the target and looks at it, so the
/// target is always the middle of the picture. Turning the view changes
/// `yaw_degrees` and `pitch_degrees` and nothing else; the eye then moves
/// on a ball round the target.
///
/// There is no near or far distance here. The renderer sets them for each
/// picture from where the eye is and how large the drawn solid is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// The point the eye looks at and turns about, in millimetres in the
    /// world.
    pub target_mm: [f64; 3],
    /// From the target to the eye, in millimetres. More than zero.
    pub distance_mm: f64,
    /// Where the eye stands round the target, in degrees, counter-clockwise
    /// seen from above. At 0 the eye is out along +X and looks at the part's
    /// Right face; at 90 it is out along +Y and looks at the Front face.
    pub yaw_degrees: f64,
    /// How far the eye is above the target's level, in degrees. At 0 it
    /// looks level, at 90 straight down, and below 0 it looks up from
    /// underneath. Past 90 either way the picture is upside down.
    pub pitch_degrees: f64,
    /// The angle the picture takes in across its shorter side, in degrees:
    /// from top to bottom for a picture that is wider than it is tall. More
    /// than 0 and less than 180.
    ///
    /// Measured across the shorter side, a thing that fits the view fits it
    /// in a picture of any shape.
    pub field_of_view_degrees: f64,
}

impl Camera {
    /// The home view of a box: from in front of it, to the side of its Right
    /// face and above, so that the Front, Right and Top faces show.
    ///
    /// `lowest` and `highest` are two opposite corners of the box round
    /// what is to be shown, in millimetres; either order will do. The eye
    /// looks at the middle of the box from far enough away that the whole
    /// box is in the picture with a margin, whatever the picture's shape and
    /// however the view is turned afterwards: the ball round the box takes
    /// up nine tenths of the picture's shorter side.
    #[must_use]
    pub fn home(lowest: [f64; 3], highest: [f64; 3]) -> Self {
        let (lowest, highest) = (DVec3::from_array(lowest), DVec3::from_array(highest));
        let radius = ((highest - lowest).length() / 2.0).max(SMALLEST_RADIUS_MM);
        let half_angle = (HOME_FIELD_OF_VIEW_DEGREES / 2.0).to_radians();
        Self {
            target_mm: ((lowest + highest) / 2.0).to_array(),
            // At radius / sin(half angle) the ball touches the edges.
            distance_mm: HOME_MARGIN * radius / half_angle.sin(),
            yaw_degrees: HOME_YAW_DEGREES,
            pitch_degrees: HOME_PITCH_DEGREES,
            field_of_view_degrees: HOME_FIELD_OF_VIEW_DEGREES,
        }
    }

    /// Where the eye is, in millimetres in the world.
    #[must_use]
    pub fn eye_mm(&self) -> [f64; 3] {
        (DVec3::from_array(self.target_mm) + self.frame().back * self.distance_mm).to_array()
    }

    /// The camera's own three directions, in the world, each of length one.
    fn frame(&self) -> Frame {
        let (sin_yaw, cos_yaw) = self.yaw_degrees.to_radians().sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch_degrees.to_radians().sin_cos();
        Frame {
            right: DVec3::new(-sin_yaw, cos_yaw, 0.0),
            up: DVec3::new(-sin_pitch * cos_yaw, -sin_pitch * sin_yaw, cos_pitch),
            back: DVec3::new(cos_pitch * cos_yaw, cos_pitch * sin_yaw, sin_pitch),
        }
    }

    /// Says what is wrong with a camera that cannot give a picture.
    fn check(&self) -> Result<(), RenderError> {
        let problem = if !self.target_mm.iter().all(|value| value.is_finite()) {
            format!("its target is {:?}, which is not a place", self.target_mm)
        } else if !(self.distance_mm.is_finite() && self.distance_mm > 0.0) {
            format!(
                "its distance is {} mm, and it must be more than 0",
                brief(self.distance_mm)
            )
        } else if !(self.yaw_degrees.is_finite() && self.pitch_degrees.is_finite()) {
            format!(
                "it is turned to {} and {} degrees, which are not angles",
                self.yaw_degrees, self.pitch_degrees
            )
        } else if !(self.field_of_view_degrees > 0.0 && self.field_of_view_degrees < 180.0) {
            format!(
                "its field of view is {} degrees, and it must be more than 0 and less than 180",
                brief(self.field_of_view_degrees)
            )
        } else {
            return Ok(());
        };
        Err(RenderError::BadCamera(problem))
    }

    /// The nearest and the farthest depth to draw, in millimetres in front
    /// of the eye, so that everything in `drawn` lies between them.
    ///
    /// The caller of the renderer never chooses these, so cannot get them
    /// wrong: too wide a span wastes the depth buffer and lets a far face
    /// show through a near one. The span is the ball round what is drawn,
    /// and a hundredth more at each end for rounding.
    fn depths(&self, drawn: Option<Ball>) -> (f64, f64) {
        // With nothing to draw, or everything behind the eye, any span will
        // do. This one is the widest that is allowed.
        let fallback = (self.distance_mm / 10.0, self.distance_mm * 100.0);
        let Some(ball) = drawn else {
            return fallback;
        };
        let eye = DVec3::from_array(self.eye_mm());
        let middle = (eye - ball.centre).dot(self.frame().back);
        let far = (middle + ball.radius) * 1.01;
        if far.is_nan() || far <= 0.0 {
            return fallback;
        }
        // With the eye inside the ball the near end would be at or behind
        // the eye. It is held at a thousandth of the far end.
        let near = ((middle - ball.radius) * 0.99).max(far / DEPTH_RATIO);
        (near, far)
    }

    /// Everything the shader needs to draw from this camera into a picture
    /// `width` by `height` pixels that shows `drawn`.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::BadCamera`] if the camera's numbers give no
    /// picture.
    pub(crate) fn sight(
        &self,
        width: u32,
        height: u32,
        drawn: Option<Ball>,
    ) -> Result<Sight, RenderError> {
        self.check()?;
        let frame = self.frame();
        let eye = DVec3::from_array(self.eye_mm());

        // Into the camera's frame: X to the right, Y up, Z back towards the
        // viewer, with the eye at the origin. What is in view has Z below 0.
        let camera_from_world = DMat4::from_cols(
            DVec4::new(frame.right.x, frame.up.x, frame.back.x, 0.0),
            DVec4::new(frame.right.y, frame.up.y, frame.back.y, 0.0),
            DVec4::new(frame.right.z, frame.up.z, frame.back.z, 0.0),
            DVec4::new(
                -frame.right.dot(eye),
                -frame.up.dot(eye),
                -frame.back.dot(eye),
                1.0,
            ),
        );

        // Half of what the picture takes in at a depth of one, across and
        // up. The field of view is that of the shorter side.
        let half = (self.field_of_view_degrees / 2.0).to_radians().tan();
        let shape = f64::from(width.max(1)) / f64::from(height.max(1));
        let (half_across, half_up) = if shape >= 1.0 {
            (half * shape, half)
        } else {
            (half, half / shape)
        };
        // After the divide by the fourth coordinate, X and Y run from -1 to
        // 1 across the picture, and depth from 0 at `near` to 1 at `far`.
        let (near, far) = self.depths(drawn);
        let clip_from_camera = DMat4::from_cols(
            DVec4::new(1.0 / half_across, 0.0, 0.0, 0.0),
            DVec4::new(0.0, 1.0 / half_up, 0.0, 0.0),
            DVec4::new(0.0, 0.0, far / (near - far), -1.0),
            DVec4::new(0.0, 0.0, near * far / (near - far), 0.0),
        );

        let clip_from_world = clip_from_camera * camera_from_world;
        // The adapter gets 32-bit numbers. A camera a long way out, or a
        // very narrow view, can overflow them. Any of the three numbers
        // named here can be the cause.
        if !clip_from_world
            .to_cols_array()
            .iter()
            .all(|value| (*value as f32).is_finite())
        {
            let [x, y, z] = self.target_mm.map(brief);
            return Err(RenderError::BadCamera(format!(
                "its numbers are too large to draw with: distance {} mm, target [{x}, {y}, {z}] \
                 mm, field of view {} degrees",
                brief(self.distance_mm),
                brief(self.field_of_view_degrees)
            )));
        }

        // The size of one pixel at a depth of one: the shorter side takes in
        // twice `half` over its pixels.
        let pixel = 2.0 * half / f64::from(width.min(height).max(1));

        let [right, up, back] = TOWARD_LIGHT;
        Ok(Sight {
            clip_from_world,
            toward_light: frame.right * right + frame.up * up + frame.back * back,
            depth_per_pixel: near * far / (far - near) * pixel,
        })
    }
}

/// A number for a message. A very large or a very small one is written with
/// an exponent, as 1e300, so that the message stays one short line: written
/// out in full that number has 301 digits.
fn brief(value: f64) -> String {
    let size = value.abs();
    if size >= 1e9 || (size > 0.0 && size < 1e-3) {
        format!("{value:e}")
    } else {
        format!("{value}")
    }
}

/// A camera's own three directions, in the world, each of length one.
struct Frame {
    /// To the right in the picture.
    right: DVec3,
    /// Up in the picture.
    up: DVec3,
    /// Out of the picture, from the target towards the eye.
    back: DVec3,
}

/// What the shader needs to draw from one camera into one shape of picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Sight {
    /// Takes a point in the world, in millimetres, to clip space. After the
    /// divide, X runs from -1 at the left to 1 at the right, Y from -1 at
    /// the bottom to 1 at the top, and depth from 0 at the nearest point
    /// that is drawn to 1 at the farthest.
    pub(crate) clip_from_world: DMat4,
    /// The direction towards the light, in the world, of length one.
    pub(crate) toward_light: DVec3,
    /// What to take from a point's depth in clip space, before the divide,
    /// to draw it as if it were one pixel nearer the eye: at its distance
    /// divided by one plus the size of a pixel at a depth of one. It is the
    /// same number for every point, near or far.
    ///
    /// A line that lies on a face is drawn a few of these nearer than the
    /// face, so that the face cannot hide it by a rounding error. Counted in
    /// pixels, the nudge is as large on the screen at any distance: a line
    /// can only show through something thinner than those few pixels.
    pub(crate) depth_per_pixel: f64,
}

impl Sight {
    /// Where a point of the world lands in a picture `width` by `height`
    /// pixels: pixels from the left edge and pixels down from the top edge.
    /// The pixel in column `i` and row `j` covers `i..i + 1` by `j..j + 1`.
    #[cfg(test)]
    pub(crate) fn place(&self, world: [f64; 3], width: u32, height: u32) -> (f64, f64) {
        let clip = self
            .clip_from_world
            .project_point3(DVec3::from_array(world));
        (
            (clip.x + 1.0) / 2.0 * f64::from(width),
            (1.0 - clip.y) / 2.0 * f64::from(height),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tall thin box, 40 x 90 x 600 mm, with its lowest corner at the
    /// origin. Round numbers on purpose: no lumber size is written here.
    const TALL: ([f64; 3], [f64; 3]) = ([0.0, 0.0, 0.0], [40.0, 90.0, 600.0]);
    /// A flat wide box, 600 x 400 x 20 mm, lying on the ground about the
    /// Z axis.
    const FLAT: ([f64; 3], [f64; 3]) = ([-300.0, -200.0, 0.0], [300.0, 200.0, 20.0]);

    fn close(found: f64, expected: f64, within: f64) -> bool {
        (found - expected).abs() <= within
    }

    fn corners_of((lowest, highest): ([f64; 3], [f64; 3])) -> Vec<[f64; 3]> {
        (0..8)
            .map(|corner| {
                [
                    if corner & 1 == 0 {
                        lowest[0]
                    } else {
                        highest[0]
                    },
                    if corner & 2 == 0 {
                        lowest[1]
                    } else {
                        highest[1]
                    },
                    if corner & 4 == 0 {
                        lowest[2]
                    } else {
                        highest[2]
                    },
                ]
            })
            .collect()
    }

    /// The ball round a box: about its middle, out to its corners. What the
    /// renderer works out from a mesh of the box.
    fn ball_of((lowest, highest): ([f64; 3], [f64; 3])) -> Ball {
        let (lowest, highest) = (DVec3::from_array(lowest), DVec3::from_array(highest));
        Ball {
            centre: (lowest + highest) / 2.0,
            radius: (highest - lowest).length() / 2.0,
        }
    }

    /// Where a point lands, with X and Y each from -1 to 1 across the
    /// picture, Y upwards.
    fn across_and_up(sight: &Sight, world: [f64; 3]) -> (f64, f64) {
        let clip = sight
            .clip_from_world
            .project_point3(DVec3::from_array(world));
        (clip.x, clip.y)
    }

    /// The home view of the tall box, by hand.
    ///
    /// - The target is the middle of the box: (20, 45, 300).
    /// - The box's diagonal is the root of 40^2 + 90^2 + 600^2 = 1,600 +
    ///   8,100 + 360,000 = 369,700, which is 608.0296. The ball round the
    ///   box has half of that for its radius: 304.0148.
    /// - sin 17.5 degrees = 0.3007058, so the distance is 1.1 x 304.0148 /
    ///   0.3007058 = 1,112.1045.
    /// - The eye is out along (cos 30 cos 60, cos 30 sin 60, sin 30) =
    ///   (0.4330127, 0.75, 0.5), so it is at (20 + 481.5554, 45 + 834.0784,
    ///   300 + 556.0523).
    #[test]
    fn the_home_view_looks_at_the_middle_from_in_front_to_the_right_and_above() {
        let camera = Camera::home(TALL.0, TALL.1);
        assert_eq!(camera.target_mm, [20.0, 45.0, 300.0]);
        assert!(
            close(camera.distance_mm, 1112.1045, 1e-3),
            "{}",
            camera.distance_mm
        );
        assert_eq!(camera.yaw_degrees, 60.0);
        assert_eq!(camera.pitch_degrees, 30.0);
        assert_eq!(camera.field_of_view_degrees, 35.0);

        let eye = camera.eye_mm();
        for (found, expected) in eye.iter().zip([501.5554, 879.0784, 856.0523]) {
            assert!(close(*found, expected, 1e-3), "{eye:?}");
        }
        // In front is +Y, the side of the Right face is +X, above is +Z: the
        // eye is beyond the box on all three.
        assert!(eye[0] > 40.0 && eye[1] > 90.0 && eye[2] > 600.0);

        // Either order of the two corners gives the same camera.
        assert_eq!(Camera::home(TALL.1, TALL.0), camera);
    }

    /// The top of the tall box's middle line, (20, 45, 600), in the home
    /// view, by hand. It is 300 mm straight above the target.
    ///
    /// - To the right: the camera's right is level, so 0. The point is in
    ///   the middle column.
    /// - Up: the camera's up has a Z part of cos 30 = 0.8660254, so 300 x
    ///   0.8660254 = 259.8076.
    /// - Depth: the direction back to the eye has a Z part of sin 30 = 0.5,
    ///   so the point is 150 nearer than the target: 1,112.1045 - 150 =
    ///   962.1045.
    /// - tan 17.5 degrees = 0.3152988. The picture's top edge is at 962.1045
    ///   x 0.3152988 = 303.3504 at that depth, so the point is 259.8076 /
    ///   303.3504 = 0.856460 of the way from the middle to the top.
    /// - In a picture 720 pixels tall that is 360 x (1 - 0.856460) = 51.67
    ///   pixels below the top edge. The middle column of 1,280 is at 640.
    ///
    /// In a square picture the same point is at the same height, because
    /// the field of view is that of the shorter side and both are 720.
    #[test]
    fn a_point_lands_where_hand_arithmetic_puts_it() {
        let camera = Camera::home(TALL.0, TALL.1);
        for (width, middle) in [(1280, 640.0), (720, 360.0)] {
            let sight = camera.sight(width, 720, Some(ball_of(TALL))).unwrap();
            let (x, y) = sight.place([20.0, 45.0, 600.0], width, 720);
            assert!(close(x, middle, 1e-6), "{width}: x = {x}");
            assert!(close(y, 51.67, 0.01), "{width}: y = {y}");
            // The target is the middle of the picture.
            let (x, y) = sight.place(camera.target_mm, width, 720);
            assert!(
                close(x, middle, 1e-6) && close(y, 360.0, 1e-6),
                "({x}, {y})"
            );
        }
    }

    /// The home view frames a tall thin box and a flat wide one, in a wide
    /// picture, a square one and a tall one.
    ///
    /// The bound, by hand: the eye is 1.1 / sin 17.5 = 3.658 radii from the
    /// middle of the ball round the box. The ball's outline is where a line
    /// from the eye touches it, at an angle whose sine is 1 / 3.658 =
    /// 0.273369: 15.865 degrees off the middle, with tangent 0.284194. The
    /// shorter side of the picture reaches to tan 17.5 = 0.315299. So
    /// nothing in the ball is farther from the middle of the picture than
    /// 0.284194 / 0.315299 = 0.9013 of the way to the nearer edges, and the
    /// eight corners of the box are in the ball.
    ///
    /// That the box is not lost in the picture either, by hand for one
    /// corner of each:
    ///
    /// - Tall box, the corner (0, 0, 600), which is (-20, -45, 300) from the
    ///   target. Up: -20 x -0.25 + -45 x -0.4330127 + 300 x 0.8660254 = 5 +
    ///   19.4856 + 259.8076 = 284.2932. Depth: 1,112.1045 - (-20 x
    ///   0.4330127 - 45 x 0.75 + 300 x 0.5) = 1,112.1045 - 107.5897 =
    ///   1,004.5148. So it is 284.2932 / (1,004.5148 x 0.3152988) = 0.8976
    ///   of the way up a picture that is not taller than it is wide.
    /// - Flat box, the corner (-300, 200, 20), which is (-300, 200, 10) from
    ///   its target (0, 0, 10). The diagonal is the root of 600^2 + 400^2 +
    ///   20^2 = 520,400, which is 721.3876; the radius 360.6938; the
    ///   distance 1.1 x 360.6938 / 0.3007058 = 1,319.4396. To the right:
    ///   -300 x -0.8660254 + 200 x 0.5 = 359.8076. Depth: 1,319.4396 - (-300
    ///   x 0.4330127 + 200 x 0.75 + 10 x 0.5) = 1,319.4396 - 25.0962 =
    ///   1,294.3434. So it is 359.8076 / (1,294.3434 x 0.3152988) = 0.8817
    ///   of the way across a picture that is not wider than it is tall, and
    ///   0.8817 x 9 / 16 = 0.4959 of the way across one of 16 to 9.
    #[test]
    fn the_home_view_frames_a_tall_thin_box_and_a_flat_wide_one() {
        for (name, shown) in [("tall", TALL), ("flat", FLAT)] {
            let camera = Camera::home(shown.0, shown.1);
            for (width, height) in [(1280, 720), (720, 720), (720, 1280), (2000, 100)] {
                let sight = camera.sight(width, height, Some(ball_of(shown))).unwrap();
                for corner in corners_of(shown) {
                    let (x, y) = across_and_up(&sight, corner);
                    assert!(
                        x.abs() <= 0.9014 && y.abs() <= 0.9014,
                        "{name} box, {width} x {height}: {corner:?} lands at ({x}, {y})"
                    );
                }
            }
        }

        let tall = Camera::home(TALL.0, TALL.1);
        for (width, height, up) in [(1280, 720, 0.8976), (720, 720, 0.8976)] {
            let sight = tall.sight(width, height, Some(ball_of(TALL))).unwrap();
            let (_, y) = across_and_up(&sight, [0.0, 0.0, 600.0]);
            assert!(close(y, up, 1e-4), "{width} x {height}: {y}");
        }
        let flat = Camera::home(FLAT.0, FLAT.1);
        for (width, height, across) in
            [(720, 720, 0.8817), (720, 1280, 0.8817), (1280, 720, 0.4959)]
        {
            let sight = flat.sight(width, height, Some(ball_of(FLAT))).unwrap();
            let (x, _) = across_and_up(&sight, [-300.0, 200.0, 20.0]);
            assert!(close(x, across, 1e-4), "{width} x {height}: {x}");
        }
    }

    /// A box with no size still gets a camera that draws.
    #[test]
    fn a_box_with_no_size_is_framed_as_a_small_ball() {
        let camera = Camera::home([7.0, 8.0, 9.0], [7.0, 8.0, 9.0]);
        assert_eq!(camera.target_mm, [7.0, 8.0, 9.0]);
        // 1.1 x 0.5 / 0.3007058 = 1.8290.
        assert!(
            close(camera.distance_mm, 1.8290, 1e-4),
            "{}",
            camera.distance_mm
        );
        assert!(camera.sight(64, 64, None).is_ok());
    }

    /// Turning the view moves the eye on a ball round the target: the
    /// target and the distance stay, at any angle, straight down included.
    #[test]
    fn turning_keeps_the_target_and_the_distance() {
        let home = Camera::home(TALL.0, TALL.1);
        for yaw in [-720.0, -45.0, 0.0, 60.0, 90.0, 180.0, 359.0] {
            for pitch in [-90.0, -30.0, 0.0, 30.0, 89.0, 90.0, 135.0] {
                let turned = Camera {
                    yaw_degrees: yaw,
                    pitch_degrees: pitch,
                    ..home
                };
                let eye = DVec3::from_array(turned.eye_mm());
                let target = DVec3::from_array(turned.target_mm);
                assert!(
                    close(eye.distance(target), home.distance_mm, 1e-9),
                    "yaw {yaw}, pitch {pitch}"
                );
                let sight = turned.sight(1280, 720, Some(ball_of(TALL))).unwrap();
                let (x, y) = sight.place(turned.target_mm, 1280, 720);
                assert!(
                    close(x, 640.0, 1e-6) && close(y, 360.0, 1e-6),
                    "yaw {yaw}, pitch {pitch}: the target lands at ({x}, {y})"
                );
            }
        }
    }

    /// Which way the picture's sides point, at four plain angles.
    ///
    /// - Yaw 90, level: the eye is out along +Y looking at the Front face.
    ///   The part's Right, +X, is on the viewer's left, and +Z is up.
    /// - Yaw 0, level: the eye is out along +X. +Y is to the right.
    /// - Straight down with yaw 90: the eye is above. +X is still to the
    ///   left, and the far side of the part, -Y, is at the top.
    #[test]
    fn the_picture_is_the_right_way_round() {
        let look = |yaw_degrees, pitch_degrees| Camera {
            target_mm: [0.0, 0.0, 0.0],
            distance_mm: 1000.0,
            yaw_degrees,
            pitch_degrees,
            field_of_view_degrees: 35.0,
        };
        let lands = |camera: &Camera, world: [f64; 3]| {
            let sight = camera.sight(100, 100, None).unwrap();
            across_and_up(&sight, world)
        };

        let front = look(90.0, 0.0);
        assert_eq!(front.eye_mm().map(f64::round), [0.0, 1000.0, 0.0]);
        let (x, y) = lands(&front, [10.0, 0.0, 0.0]);
        assert!(x < -0.01 && y.abs() < 1e-9, "+X lands at ({x}, {y})");
        let (x, y) = lands(&front, [0.0, 0.0, 10.0]);
        assert!(x.abs() < 1e-9 && y > 0.01, "+Z lands at ({x}, {y})");

        let right = look(0.0, 0.0);
        assert_eq!(right.eye_mm().map(f64::round), [1000.0, 0.0, 0.0]);
        let (x, y) = lands(&right, [0.0, 10.0, 0.0]);
        assert!(x > 0.01 && y.abs() < 1e-9, "+Y lands at ({x}, {y})");

        let above = look(90.0, 90.0);
        assert_eq!(above.eye_mm().map(f64::round), [0.0, 0.0, 1000.0]);
        let (x, y) = lands(&above, [10.0, 0.0, 0.0]);
        assert!(x < -0.01 && y.abs() < 1e-9, "+X lands at ({x}, {y})");
        let (x, y) = lands(&above, [0.0, -10.0, 0.0]);
        assert!(x.abs() < 1e-9 && y > 0.01, "-Y lands at ({x}, {y})");
    }

    /// The depths that are drawn hold the whole solid and little more.
    ///
    /// For the home view of the tall box the ball is about the target, so
    /// its middle is 1,112.1045 in front of the eye and its radius is
    /// 304.0148. Nearest: (1,112.1045 - 304.0148) x 0.99 = 800.0088.
    /// Farthest: (1,112.1045 + 304.0148) x 1.01 = 1,430.2805.
    #[test]
    fn near_and_far_follow_what_is_drawn() {
        let camera = Camera::home(TALL.0, TALL.1);
        let (near, far) = camera.depths(Some(ball_of(TALL)));
        assert!(
            close(near, 800.0088, 1e-3) && close(far, 1430.2805, 1e-3),
            "{near} to {far}"
        );

        // Every corner of the box comes out between depth 0 and depth 1.
        let sight = camera.sight(1280, 720, Some(ball_of(TALL))).unwrap();
        for corner in corners_of(TALL) {
            let depth = sight
                .clip_from_world
                .project_point3(DVec3::from_array(corner))
                .z;
            assert!(depth > 0.0 && depth < 1.0, "{corner:?} is at depth {depth}");
        }

        // With the eye inside the ball, 100 from its middle: the far end is
        // (100 + 304.0148) x 1.01 = 408.0549, and the near end a thousandth
        // of that and not behind the eye.
        let inside = Camera {
            distance_mm: 100.0,
            ..camera
        };
        let (near, far) = inside.depths(Some(ball_of(TALL)));
        assert!(
            close(far, 408.0549, 1e-3) && close(near, 0.408_054_9, 1e-6),
            "{near} to {far}"
        );

        // A ball off to one side. The eye is at (0, 1000, 0) and looks level
        // along -Y. The ball is about (-2000, 0, 0) with a radius of 100, so
        // its middle is 1,000 in front of the eye; the 2,000 to the side
        // does not count. Nearest: 900 x 0.99 = 891. Farthest: 1,100 x 1.01
        // = 1,111. The straight line from the eye to the ball's middle is
        // 2,236 long, and a span worked from that would leave the ball out.
        let level = Camera {
            target_mm: [0.0, 0.0, 0.0],
            distance_mm: 1000.0,
            yaw_degrees: 90.0,
            pitch_degrees: 0.0,
            field_of_view_degrees: 35.0,
        };
        let to_one_side = Ball {
            centre: DVec3::new(-2000.0, 0.0, 0.0),
            radius: 100.0,
        };
        let (near, far) = level.depths(Some(to_one_side));
        assert!(
            close(near, 891.0, 1e-6) && close(far, 1111.0, 1e-6),
            "a ball to one side: {near} to {far}"
        );

        // Nothing to draw: any span, as long as it is one.
        let (near, far) = camera.depths(None);
        assert!(near > 0.0 && far > near);
        // A ball wholly behind the eye: the same.
        let behind = Ball {
            centre: DVec3::from_array(camera.eye_mm()) * 3.0,
            radius: 1.0,
        };
        let (near, far) = camera.depths(Some(behind));
        assert!(near > 0.0 && far > near);
    }

    /// The depth of one pixel, by hand for the home view of the tall box in
    /// a picture of 1,280 x 720.
    ///
    /// - The depths drawn are 800.0088 to 1,430.2805 (worked out above), so
    ///   nearest times farthest over their difference is 800.0088 x
    ///   1,430.2805 / 630.2717 = 1,144,237.0 / 630.2717 = 1,815.466.
    /// - A pixel at a depth of one: the shorter side takes in 2 x tan 17.5
    ///   degrees = 0.6305976 over 720 pixels, so 0.000875830.
    /// - Together: 1,815.466 x 0.000875830 = 1.59004.
    ///
    /// And what it means: taking `k` of these from a point's depth before
    /// the divide gives the depth of the point on the same line of sight at
    /// its distance divided by 1 + `k` pixels. That is checked for points
    /// near and far, without hand numbers: it is an identity.
    #[test]
    fn the_depth_of_a_pixel_moves_a_point_towards_the_eye() {
        let camera = Camera::home(TALL.0, TALL.1);
        let sight = camera.sight(1280, 720, Some(ball_of(TALL))).unwrap();
        assert!(
            close(sight.depth_per_pixel, 1.59004, 1e-4),
            "{}",
            sight.depth_per_pixel
        );

        // In a tall picture the shorter side is the width, and the number
        // is the same: 720 pixels take in the same angle.
        let tall = camera.sight(720, 1280, Some(ball_of(TALL))).unwrap();
        assert!(close(tall.depth_per_pixel, sight.depth_per_pixel, 1e-12));

        let eye = DVec3::from_array(camera.eye_mm());
        let pixel = 2.0 * 17.5_f64.to_radians().tan() / 720.0;
        assert!(close(pixel, 0.000_875_830, 1e-9), "{pixel}");
        for corner in corners_of(TALL) {
            let corner = DVec3::from_array(corner);
            for pixels in [1.0, 2.5, -3.0] {
                let clip = sight.clip_from_world * corner.extend(1.0);
                let nudged = (clip.z - pixels * sight.depth_per_pixel) / clip.w;
                let nearer = eye + (corner - eye) / (1.0 + pixels * pixel);
                let depth = sight.clip_from_world.project_point3(nearer).z;
                assert!(
                    close(nudged, depth, 1e-9),
                    "{corner:?} by {pixels} pixels: {nudged} and {depth}"
                );
            }
        }
    }

    /// The light comes over the viewer's right shoulder, and in the home
    /// view it meets the Top face most squarely, then the Front, then the
    /// Right.
    ///
    /// By hand, with the camera's right (-0.8660254, 0.5, 0), up (-0.25,
    /// -0.4330127, 0.8660254) and back (0.4330127, 0.75, 0.5), the light's
    /// direction in the world is (right + 4 up + 8 back) / 9:
    ///
    /// - X: (-0.8660254 - 1 + 3.4641016) / 9 = 0.177564
    /// - Y: (0.5 - 1.7320508 + 6) / 9 = 0.529772
    /// - Z: (0 + 3.4641016 + 4) / 9 = 0.829345
    ///
    /// The Right face points along +X, the Front along +Y and the Top along
    /// +Z, so these three numbers are also the cosines of the light's angle
    /// to those faces: 79.8, 58.0 and 34.0 degrees.
    #[test]
    fn the_light_comes_over_the_viewers_right_shoulder() {
        let camera = Camera::home(TALL.0, TALL.1);
        let sight = camera.sight(1280, 720, None).unwrap();
        let light = sight.toward_light;
        assert!(close(light.length(), 1.0, 1e-12));
        for (found, expected) in light
            .to_array()
            .iter()
            .zip([0.177_564, 0.529_772, 0.829_345])
        {
            assert!(close(*found, expected, 1e-6), "{light:?}");
        }

        // The light keeps its place beside the viewer when the view turns:
        // a quarter turn of the camera is a quarter turn of the light.
        let turned = Camera {
            yaw_degrees: 150.0,
            ..camera
        };
        let light = turned.sight(1280, 720, None).unwrap().toward_light;
        for (found, expected) in light
            .to_array()
            .iter()
            .zip([-0.529_772, 0.177_564, 0.829_345])
        {
            assert!(close(*found, expected, 1e-6), "{light:?}");
        }
    }

    #[test]
    fn a_camera_that_gives_no_picture_is_an_error() {
        let home = Camera::home(TALL.0, TALL.1);
        let cases = [
            (
                Camera {
                    target_mm: [0.0, f64::NAN, 0.0],
                    ..home
                },
                "its target is",
            ),
            (
                Camera {
                    distance_mm: 0.0,
                    ..home
                },
                "its distance is 0 mm, and it must be more than 0",
            ),
            (
                Camera {
                    distance_mm: f64::INFINITY,
                    ..home
                },
                "its distance is inf mm",
            ),
            (
                Camera {
                    yaw_degrees: f64::NAN,
                    ..home
                },
                "it is turned to NaN and 30 degrees",
            ),
            (
                Camera {
                    field_of_view_degrees: 180.0,
                    ..home
                },
                "its field of view is 180 degrees",
            ),
            (
                Camera {
                    field_of_view_degrees: f64::NAN,
                    ..home
                },
                "its field of view is NaN degrees",
            ),
            // The lower end of the field of view: none at all, and less
            // than none.
            (
                Camera {
                    field_of_view_degrees: 0.0,
                    ..home
                },
                "its field of view is 0 degrees",
            ),
            (
                Camera {
                    field_of_view_degrees: -35.0,
                    ..home
                },
                "its field of view is -35 degrees",
            ),
            (
                Camera {
                    distance_mm: 1e300,
                    ..home
                },
                "its numbers are too large to draw with",
            ),
        ];
        for (camera, expected) in cases {
            let found = camera.sight(1280, 720, None);
            assert!(
                matches!(&found, Err(RenderError::BadCamera(message)) if message.starts_with(expected)),
                "a camera that must be refused with \"{expected}\" gave {found:?}"
            );
        }
        // The home view of a box with a corner that is not a number is such
        // a camera: an error when it is used, and not a panic when made.
        let broken = Camera::home([0.0, 0.0, f64::NAN], [1.0, 1.0, 1.0]);
        assert!(matches!(
            broken.sight(1280, 720, None),
            Err(RenderError::BadCamera(_))
        ));
    }

    /// A message is shown in a status line, so it never writes a huge or a
    /// tiny number out in full: 1e300 has 301 digits that way. And the
    /// message about numbers too large to draw with names all three numbers
    /// that can be the cause, the field of view among them: one of 1e-40
    /// degrees overflows with a distance and a target that are fine.
    #[test]
    fn a_message_about_a_huge_number_is_one_short_line() {
        let plain = Camera {
            target_mm: [0.0, 0.0, 0.0],
            distance_mm: 1000.0,
            yaw_degrees: 0.0,
            pitch_degrees: 0.0,
            field_of_view_degrees: 35.0,
        };
        let cases = [
            (
                Camera {
                    distance_mm: 1e300,
                    ..plain
                },
                "its numbers are too large to draw with: distance 1e300 mm, target [0, 0, 0] mm, \
                 field of view 35 degrees",
            ),
            (
                Camera {
                    target_mm: [0.0, -2.5e200, 0.0],
                    ..plain
                },
                "its numbers are too large to draw with: distance 1000 mm, target [0, -2.5e200, \
                 0] mm, field of view 35 degrees",
            ),
            (
                Camera {
                    field_of_view_degrees: 1e-40,
                    ..plain
                },
                "its numbers are too large to draw with: distance 1000 mm, target [0, 0, 0] mm, \
                 field of view 1e-40 degrees",
            ),
            (
                Camera {
                    distance_mm: -1e300,
                    ..plain
                },
                "its distance is -1e300 mm, and it must be more than 0",
            ),
            (
                Camera {
                    field_of_view_degrees: 1e300,
                    ..plain
                },
                "its field of view is 1e300 degrees, and it must be more than 0 and less than 180",
            ),
        ];
        for (camera, expected) in cases {
            assert_eq!(
                camera.sight(1280, 720, None),
                Err(RenderError::BadCamera(expected.to_owned()))
            );
        }
    }
}
