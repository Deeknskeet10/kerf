// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tool in the 3D view, as a state machine.
//!
//! What a press, a move, a release and Escape each do depends on what the
//! hand is in the middle of, and that is the tool's state. The view turns
//! what the pointer did into [`Gesture`]s and hands them to [`Tool::step`];
//! nothing else changes the tool. It knows nothing about the window, so it
//! is tested with plain numbers.
//!
//! ```text
//!           Pressed(Turn)                 Released
//!   Idle ------------------> Turning -----------------> Idle
//!     |                         |
//!     |     Pressed(Slide)      |  Cancelled: the view goes back to
//!     +--------------------> Sliding    where the drag began
//!                               |
//!                               v         Released
//!                            GivenUp -----------------> Idle
//! ```
//!
//! A move changes the view only while `Turning` or `Sliding`. Escape always
//! leaves the view where it was before the drag, and what the hand does
//! after that is ignored until the button comes up.
//!
//! Hovering and clicking are not states: a click is over in the frame it
//! is seen, and the view handles both while the tool is `Idle`. Turning and
//! sliding the view change no part, so neither is an undo step.
//!
//! The tools that do change parts (placing a part from the library, moving
//! one, pulling an end) are further states of this enum. Each holds what it
//! needs to put things back, runs one command when the button comes up, so
//! that one gesture is one undo step, and goes to `GivenUp` on Escape
//! having run none.

use kerf_render::Camera;

use crate::orbit::{Drag, orbit};

/// What a drag does to the view, which is a matter of which button began
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// The main button: the view turns about what it looks at.
    Turn,
    /// The middle or the other button: the view slides sideways and up and
    /// down.
    Slide,
}

/// What the hand, or anything standing in for it, does in the view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    /// A button went down on the view and a drag began.
    Pressed(Hold),
    /// The pointer moved this far.
    Moved(Drag),
    /// The button came up.
    Released,
    /// Escape: give the drag up.
    Cancelled,
}

/// The tool in the 3D view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tool {
    /// No drag is under way. The pointer marks what it is over, and a click
    /// selects.
    Idle,
    /// The view turns with the pointer.
    Turning {
        /// The view when the button went down, to go back to on Escape.
        from: Camera,
    },
    /// The view slides with the pointer.
    Sliding {
        /// The view when the button went down, to go back to on Escape.
        from: Camera,
    },
    /// Escape was pressed with the button still down.
    GivenUp,
}

impl Tool {
    /// The tool and the camera after `gesture`. `view_points` is the size
    /// of the view, in the units the drag is measured in.
    #[must_use]
    pub fn step(self, camera: Camera, gesture: Gesture, view_points: [f64; 2]) -> (Self, Camera) {
        match (self, gesture) {
            (Self::Idle, Gesture::Pressed(Hold::Turn)) => (Self::Turning { from: camera }, camera),
            (Self::Idle, Gesture::Pressed(Hold::Slide)) => (Self::Sliding { from: camera }, camera),
            (Self::Turning { .. }, Gesture::Moved(drag)) => (self, orbit(camera, drag)),
            (Self::Sliding { .. }, Gesture::Moved(drag)) => {
                (self, camera.panned([drag.right, drag.down], view_points))
            }
            (Self::Turning { from } | Self::Sliding { from }, Gesture::Cancelled) => {
                (Self::GivenUp, from)
            }
            (Self::Turning { .. } | Self::Sliding { .. } | Self::GivenUp, Gesture::Released) => {
                (Self::Idle, camera)
            }
            // A move with no button down, a second press, Escape with no
            // drag under way: nothing to do.
            (Self::Idle | Self::Turning { .. } | Self::Sliding { .. } | Self::GivenUp, _) => {
                (self, camera)
            }
        }
    }

    /// Whether no drag is under way.
    #[must_use]
    pub const fn is_idle(self) -> bool {
        matches!(self, Self::Idle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A camera with easy numbers.
    fn start() -> Camera {
        Camera {
            target_mm: [10.0, 20.0, 30.0],
            distance_mm: 500.0,
            yaw_degrees: 60.0,
            pitch_degrees: 30.0,
            field_of_view_degrees: 35.0,
        }
    }

    const VIEW: [f64; 2] = [800.0, 600.0];

    const MOVE: Gesture = Gesture::Moved(Drag {
        right: 90.0,
        down: 40.0,
    });

    /// Press, move, release: the view has turned by the move (yaw 60 - 45,
    /// pitch 30 + 20) and the tool is idle again.
    #[test]
    fn a_whole_drag_turns_the_view_and_leaves_the_tool_idle() {
        let (tool, camera) = Tool::Idle.step(start(), Gesture::Pressed(Hold::Turn), VIEW);
        assert_eq!(tool, Tool::Turning { from: start() });
        assert_eq!(camera, start());

        let (tool, camera) = tool.step(camera, MOVE, VIEW);
        assert_eq!(tool, Tool::Turning { from: start() });
        assert_eq!((camera.yaw_degrees, camera.pitch_degrees), (15.0, 50.0));

        let (tool, camera) = tool.step(camera, Gesture::Released, VIEW);
        assert_eq!(tool, Tool::Idle);
        assert_eq!((camera.yaw_degrees, camera.pitch_degrees), (15.0, 50.0));
    }

    /// A drag with the other button slides the view as `Camera::panned`
    /// says, and turns nothing: the angles and the distance stay.
    #[test]
    fn a_drag_with_the_other_button_slides_the_view() {
        let (tool, camera) = Tool::Idle.step(start(), Gesture::Pressed(Hold::Slide), VIEW);
        assert_eq!(tool, Tool::Sliding { from: start() });

        let (tool, camera) = tool.step(camera, MOVE, VIEW);
        assert_eq!(camera, start().panned([90.0, 40.0], VIEW));
        assert_ne!(camera.target_mm, start().target_mm);
        assert_eq!(
            (camera.yaw_degrees, camera.pitch_degrees, camera.distance_mm),
            (60.0, 30.0, 500.0)
        );

        let (tool, after) = tool.step(camera, Gesture::Released, VIEW);
        assert_eq!((tool, after), (Tool::Idle, camera));
    }

    /// Escape in the middle of a drag puts the view back where the drag
    /// began, whichever drag it was. Moves after that do nothing until the
    /// button comes up, and the next drag starts afresh.
    #[test]
    fn escape_gives_the_drag_up_and_puts_the_view_back() {
        for hold in [Hold::Turn, Hold::Slide] {
            let (tool, camera) = Tool::Idle.step(start(), Gesture::Pressed(hold), VIEW);
            let (tool, camera) = tool.step(camera, MOVE, VIEW);
            assert_ne!(camera, start(), "{hold:?}");

            let (tool, camera) = tool.step(camera, Gesture::Cancelled, VIEW);
            assert_eq!((tool, camera), (Tool::GivenUp, start()), "{hold:?}");

            let (tool, camera) = tool.step(camera, MOVE, VIEW);
            assert_eq!((tool, camera), (Tool::GivenUp, start()), "{hold:?}");

            let (tool, camera) = tool.step(camera, Gesture::Released, VIEW);
            assert_eq!((tool, camera), (Tool::Idle, start()), "{hold:?}");
        }

        let (tool, camera) = Tool::Idle.step(start(), Gesture::Pressed(Hold::Turn), VIEW);
        let (_, camera) = tool.step(camera, MOVE, VIEW);
        assert_eq!((camera.yaw_degrees, camera.pitch_degrees), (15.0, 50.0));
    }

    /// With no button down, nothing the hand does moves the view, and a
    /// second press in the middle of a drag does not start another.
    #[test]
    fn nothing_moves_the_view_while_the_tool_is_idle() {
        for gesture in [MOVE, Gesture::Released, Gesture::Cancelled] {
            assert_eq!(
                Tool::Idle.step(start(), gesture, VIEW),
                (Tool::Idle, start()),
                "{gesture:?}"
            );
        }
        let turning = Tool::Turning { from: start() };
        assert_eq!(
            turning.step(start(), Gesture::Pressed(Hold::Slide), VIEW),
            (turning, start())
        );
        assert!(Tool::Idle.is_idle());
        assert!(!turning.is_idle());
    }
}
