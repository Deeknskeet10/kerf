// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Turning the view round the part.
//!
//! [`orbit`] is the arithmetic: a camera and a drag in, a camera out.
//! [`TurnTool`] is the tool round it: what a press, a move, a release and
//! Escape each do. Neither knows about the window, so both are tested with
//! plain numbers.

use kerf_render::Camera;

/// How far the view turns for each pixel the pointer is dragged, in degrees.
///
/// A drag of 180 pixels is a quarter turn.
pub const DEGREES_PER_PIXEL: f64 = 0.5;

/// The steepest the view may look down on the part or up at it, in degrees
/// from level.
///
/// One degree short of straight down and straight up. Past 90 degrees the
/// picture would be upside down, and at 90 exactly a sideways drag would
/// spin the picture about its middle, which does not feel like turning the
/// part.
pub const STEEPEST_PITCH_DEGREES: f64 = 89.0;

/// How far the pointer moved, in pixels as the pointer counts them: the
/// same on a screen of any scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drag {
    /// Towards the right of the window. Less than zero is to the left.
    pub right: f64,
    /// Towards the bottom of the window. Less than zero is upwards.
    pub down: f64,
}

/// The camera after the pointer has dragged the part by `drag`.
///
/// The part follows the pointer, as if it were held by its near side.
/// Dragging right brings round what was out of sight at the left of the
/// picture, so the eye goes the other way: [`DEGREES_PER_PIXEL`] less yaw
/// for each pixel. Dragging down tips the top of the part towards the eye,
/// so the eye rises: [`DEGREES_PER_PIXEL`] more pitch for each pixel, and
/// never past [`STEEPEST_PITCH_DEGREES`] either way.
///
/// Only the two angles change. The eye stays as far from the same point as
/// it was. Yaw is kept from 0 up to 360. A drag that is not a number leaves
/// the camera as it was.
#[must_use]
pub fn orbit(camera: Camera, drag: Drag) -> Camera {
    if !(drag.right.is_finite() && drag.down.is_finite()) {
        return camera;
    }
    let yaw = (camera.yaw_degrees - drag.right * DEGREES_PER_PIXEL).rem_euclid(360.0);
    // A hair below zero comes out of the line above as 360 exactly, because
    // the nearest number to "360 less a hair" is 360.
    let yaw = if yaw < 360.0 { yaw } else { 0.0 };
    Camera {
        yaw_degrees: yaw,
        pitch_degrees: (camera.pitch_degrees + drag.down * DEGREES_PER_PIXEL)
            .clamp(-STEEPEST_PITCH_DEGREES, STEEPEST_PITCH_DEGREES),
        ..camera
    }
}

/// What the hand, or anything standing in for it, does to the view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    /// The button went down on the view.
    Pressed,
    /// The pointer moved this far.
    Moved(Drag),
    /// The button came up.
    Released,
    /// Escape: give the drag up.
    Cancelled,
}

/// The tool that turns the view, as a state machine.
///
/// ```text
///   Idle --Pressed--> Following --Released--> Idle
///                         |
///                     Cancelled (the view goes back to where the drag began)
///                         v
///                     GivenUp --Released--> Idle
/// ```
///
/// A move turns the view only while `Following`. Escape always leaves the
/// view where it was before the drag, and what the hand does after that is
/// ignored until the button comes up.
///
/// Turning the view changes no part, so a drag is not an undo step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TurnTool {
    /// No drag is under way.
    Idle,
    /// The view follows the pointer.
    Following {
        /// The view when the button went down, to go back to on Escape.
        from: Camera,
    },
    /// Escape was pressed with the button still down.
    GivenUp,
}

impl TurnTool {
    /// The tool and the camera after `gesture`.
    #[must_use]
    pub fn step(self, camera: Camera, gesture: Gesture) -> (Self, Camera) {
        match (self, gesture) {
            (Self::Idle, Gesture::Pressed) => (Self::Following { from: camera }, camera),
            (Self::Following { .. }, Gesture::Moved(drag)) => (self, orbit(camera, drag)),
            (Self::Following { from }, Gesture::Cancelled) => (Self::GivenUp, from),
            (Self::Following { .. } | Self::GivenUp, Gesture::Released) => (Self::Idle, camera),
            // A move with no button down, a second press, Escape with no
            // drag under way: nothing to do.
            (Self::Idle | Self::Following { .. } | Self::GivenUp, _) => (self, camera),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A camera with easy numbers. Its target and distance are not those of
    /// any part: the test only needs them to stay as they are.
    fn start() -> Camera {
        Camera {
            target_mm: [10.0, 20.0, 30.0],
            distance_mm: 500.0,
            yaw_degrees: 60.0,
            pitch_degrees: 30.0,
            field_of_view_degrees: 35.0,
        }
    }

    fn turned(right: f64, down: f64) -> Camera {
        orbit(start(), Drag { right, down })
    }

    /// Yaw is kept from 0 up to 360 and never reaches it: a drag too small
    /// to turn the view at all, to the right from yaw 0, leaves yaw at 0.
    #[test]
    fn yaw_never_comes_out_as_a_whole_turn() {
        let facing = Camera {
            yaw_degrees: 0.0,
            ..start()
        };
        let after = orbit(
            facing,
            Drag {
                right: 1e-300,
                down: 0.0,
            },
        );
        assert_eq!(after.yaw_degrees, 0.0);
        // One pixel to the right is half a degree back from a whole turn.
        let after = orbit(
            facing,
            Drag {
                right: 1.0,
                down: 0.0,
            },
        );
        assert_eq!(after.yaw_degrees, 359.5);
    }

    /// Half a degree for each pixel:
    ///
    /// - 90 pixels right: yaw 60 - 90 x 0.5 = 15, pitch still 30.
    /// - 40 pixels down: pitch 30 + 40 x 0.5 = 50, yaw still 60.
    /// - 60 left and 20 up: yaw 60 + 30 = 90, pitch 30 - 10 = 20.
    #[test]
    fn a_drag_turns_the_view_half_a_degree_for_each_pixel() {
        let right = turned(90.0, 0.0);
        assert_eq!((right.yaw_degrees, right.pitch_degrees), (15.0, 30.0));

        let down = turned(0.0, 40.0);
        assert_eq!((down.yaw_degrees, down.pitch_degrees), (60.0, 50.0));

        let left_and_up = turned(-60.0, -20.0);
        assert_eq!(
            (left_and_up.yaw_degrees, left_and_up.pitch_degrees),
            (90.0, 20.0)
        );
    }

    /// Whatever the drag, the eye looks at the same point from the same
    /// distance with the same field of view. The eye is then 500 mm from
    /// the target, as it was.
    #[test]
    fn a_drag_changes_the_two_angles_and_nothing_else() {
        for (right, down) in [(90.0, 0.0), (0.0, 40.0), (-333.0, 77.0), (5000.0, -5000.0)] {
            let after = turned(right, down);
            assert_eq!(after.target_mm, [10.0, 20.0, 30.0]);
            assert_eq!(after.distance_mm, 500.0);
            assert_eq!(after.field_of_view_degrees, 35.0);

            let eye = after.eye_mm();
            let from_target = (0..3)
                .map(|axis| (eye[axis] - after.target_mm[axis]).powi(2))
                .sum::<f64>()
                .sqrt();
            assert!(
                (from_target - 500.0).abs() < 1e-9,
                "after a drag of ({right}, {down}) the eye is {from_target} mm from the target"
            );
        }
    }

    /// From pitch 30, the limit of 89 is 59 degrees away, which is 118
    /// pixels down. From there to the other limit is 178 degrees, or 356
    /// pixels up.
    ///
    /// - 118 pixels down: 30 + 59 = 89, exactly at the limit.
    /// - 120 pixels down: 30 + 60 = 90 would be straight down; held at 89.
    /// - 1000 pixels down: 530 would be upside down; held at 89.
    /// - 238 pixels up: 30 - 119 = -89, exactly at the limit.
    /// - 1000 pixels up: -470; held at -89.
    #[test]
    fn the_view_stops_short_of_straight_down_and_straight_up() {
        assert_eq!(turned(0.0, 118.0).pitch_degrees, 89.0);
        assert_eq!(turned(0.0, 120.0).pitch_degrees, 89.0);
        assert_eq!(turned(0.0, 1000.0).pitch_degrees, 89.0);
        assert_eq!(turned(0.0, -238.0).pitch_degrees, -89.0);
        assert_eq!(turned(0.0, -1000.0).pitch_degrees, -89.0);

        // Held at the limit, the view still turns sideways and comes back
        // down: 89 - 10 x 0.5 = 84.
        let at_the_limit = turned(40.0, 1000.0);
        assert_eq!(at_the_limit.yaw_degrees, 40.0);
        assert_eq!(
            orbit(
                at_the_limit,
                Drag {
                    right: 0.0,
                    down: -10.0
                }
            )
            .pitch_degrees,
            84.0
        );
    }

    /// Yaw goes all the way round and is kept from 0 up to 360:
    ///
    /// - 200 pixels right: 60 - 100 = -40, which is 320.
    /// - 640 pixels left: 60 + 320 = 380, which is 20.
    /// - 720 pixels either way is a full turn: back at 60.
    #[test]
    fn yaw_goes_all_the_way_round() {
        assert_eq!(turned(200.0, 0.0).yaw_degrees, 320.0);
        assert_eq!(turned(-640.0, 0.0).yaw_degrees, 20.0);
        assert_eq!(turned(720.0, 0.0).yaw_degrees, 60.0);
        assert_eq!(turned(-720.0, 0.0).yaw_degrees, 60.0);
    }

    /// The same drag the other way gives back the same camera, also across
    /// the 0/360 seam: 60 - 100 = 320, then 320 + 100 = 420 = 60.
    #[test]
    fn dragging_back_gives_back_the_same_view() {
        for (right, down) in [(60.0, 20.0), (200.0, -40.0), (-33.0, 7.0)] {
            let there = turned(right, down);
            let back = orbit(
                there,
                Drag {
                    right: -right,
                    down: -down,
                },
            );
            assert_eq!(back, start(), "after ({right}, {down}) and back");
        }
    }

    #[test]
    fn a_drag_that_is_not_a_number_changes_nothing() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(turned(bad, 0.0), start());
            assert_eq!(turned(0.0, bad), start());
        }
    }

    const MOVE: Gesture = Gesture::Moved(Drag {
        right: 90.0,
        down: 40.0,
    });

    /// Press, move, release: the view has turned by the move (yaw 60 - 45,
    /// pitch 30 + 20) and the tool is idle again.
    #[test]
    fn a_whole_drag_turns_the_view_and_leaves_the_tool_idle() {
        let (tool, camera) = TurnTool::Idle.step(start(), Gesture::Pressed);
        assert_eq!(tool, TurnTool::Following { from: start() });
        assert_eq!(camera, start());

        let (tool, camera) = tool.step(camera, MOVE);
        assert_eq!(tool, TurnTool::Following { from: start() });
        assert_eq!((camera.yaw_degrees, camera.pitch_degrees), (15.0, 50.0));

        let (tool, camera) = tool.step(camera, Gesture::Released);
        assert_eq!(tool, TurnTool::Idle);
        assert_eq!((camera.yaw_degrees, camera.pitch_degrees), (15.0, 50.0));
    }

    /// Escape in the middle of a drag puts the view back where the drag
    /// began. Moves after that do nothing until the button comes up, and
    /// the next drag starts afresh.
    #[test]
    fn escape_gives_the_drag_up_and_puts_the_view_back() {
        let (tool, camera) = TurnTool::Idle.step(start(), Gesture::Pressed);
        let (tool, camera) = tool.step(camera, MOVE);
        assert_ne!(camera, start());

        let (tool, camera) = tool.step(camera, Gesture::Cancelled);
        assert_eq!((tool, camera), (TurnTool::GivenUp, start()));

        let (tool, camera) = tool.step(camera, MOVE);
        assert_eq!((tool, camera), (TurnTool::GivenUp, start()));

        let (tool, camera) = tool.step(camera, Gesture::Released);
        assert_eq!((tool, camera), (TurnTool::Idle, start()));

        let (tool, camera) = tool.step(camera, Gesture::Pressed);
        let (_, camera) = tool.step(camera, MOVE);
        assert_eq!((camera.yaw_degrees, camera.pitch_degrees), (15.0, 50.0));
    }

    /// With no button down, nothing the hand does turns the view.
    #[test]
    fn nothing_turns_the_view_while_the_tool_is_idle() {
        for gesture in [MOVE, Gesture::Released, Gesture::Cancelled] {
            assert_eq!(
                TurnTool::Idle.step(start(), gesture),
                (TurnTool::Idle, start()),
                "{gesture:?}"
            );
        }
    }
}
