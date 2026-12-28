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
//!          Pressed(Turn)                          Released
//!   Idle ------------------> Turning ---------------------------> Idle
//!     |    Pressed(Slide)
//!     +--------------------> Sliding      Cancelled, from either: the
//!     |                                   view goes back to where the
//!     |                                   drag began, and the tool to Over
//!     |
//!     |    Grabbed(Part)                  Released: the move is made
//!     +--------------------> Moving  ---------------------------> Idle
//!     |    Grabbed(End)                   Released: the length is set
//!     +--------------------> Resizing --------------------------> Idle
//!     |    Carried(stock)                 Released: the part is added
//!     +--------------------> Placing ---------------------------> Idle
//!     |
//!     |    a tool that may not start      Cancelled, or Typed and done,
//!     |    says why and goes straight     from Moving, Resizing, Placing
//!     |    to Over                                  |
//!     |                                             v     Released
//!     +------------------------------------------> Over --------> Idle
//! ```
//!
//! # The tools that change the project
//!
//! `Moving`, `Resizing` and `Placing` each hold a [`Preview`] while they
//! are active: the one command they would run, and the project as it would
//! be with that command run. The view shows that project in place of the
//! real one, so what is seen before the button comes up is what is got
//! after it. Nothing in the project changes until then.
//!
//! - **Released** hands the previewed change over ([`Said::Run`]) to be
//!   made as one step, so one gesture is one entry in Undo. If the tool has
//!   nothing it can do where the pointer is, it runs nothing and says why.
//! - **Cancelled** (Escape) runs nothing. The project was never touched, so
//!   there is nothing to put back.
//! - **Typed** finishes a move or a pull at exactly the size that was
//!   typed, as the same one step, while the button is still down.
//!
//! After Escape or a typed size the tool is `Over`: whatever the hand does
//! next is ignored until the button comes up.
//!
//! A tool refuses to start on a part that cannot be changed, as when its
//! layer is locked, and says so in the document's own words
//! ([`Said::Refused`]).
//!
//! Hovering and clicking are not states: a click is over in the frame it
//! is seen, and the view handles both while the tool is `Idle`. Turning and
//! sliding the view change no part, so neither is an undo step.

pub mod measuring;
pub mod moving;
pub mod placing;
pub mod resizing;
pub mod sight;
pub mod snaps;

use std::collections::BTreeSet;

use kerf_core::{Document, Length, PartId};
use kerf_render::Camera;

use self::moving::Moving;
use self::placing::Placing;
use self::resizing::{End, Resizing};
use self::sight::{Pointer, Sight};
use crate::orbit::{Drag, orbit};
use crate::session::Change;

/// What a drag does to the view, which is a matter of which button began
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// The main button, pressed on nothing: the view turns about what it
    /// looks at.
    Turn,
    /// The middle or the other button: the view slides sideways and up and
    /// down.
    Slide,
}

/// What the main button went down on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Grab {
    /// A part, at this point on its surface, in millimetres in the world.
    Part {
        /// The part under the pointer.
        part: PartId,
        /// Where on it the pointer is.
        at_mm: [f64; 3],
    },
    /// The handle on one end of a part.
    End {
        /// The part the handle belongs to.
        part: PartId,
        /// Which of its ends.
        end: End,
    },
}

/// What the hand, or anything standing in for it, does in the view.
#[derive(Debug, Clone, PartialEq)]
pub enum Gesture {
    /// A button went down on the view where there is nothing to take hold
    /// of, and a drag began.
    Pressed(Hold),
    /// The main button went down on a part or a handle, and a drag began.
    Grabbed(Grab, Pointer),
    /// A stock is being dragged out of the library.
    Carried(crate::session::Offered),
    /// The pointer is here, with a part, an end or a stock in hand.
    Pointed(Pointer),
    /// The pointer has left the view with a stock in hand.
    Away,
    /// The pointer moved this far, for the tools that turn and slide the
    /// view.
    Moved(Drag),
    /// A size was typed and Enter pressed in the middle of a drag.
    Typed(Length),
    /// The button came up.
    Released,
    /// Escape: give the drag up.
    Cancelled,
}

/// What a tool shows before its change is made.
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    /// The change the tool makes if the button comes up now.
    pub change: Change,
    /// The project with that change made. The view shows this.
    pub document: Document,
    /// The parts drawn as selected.
    pub selected: BTreeSet<PartId>,
    /// The parts drawn as ghosts: those that are not in the project yet.
    pub ghosted: BTreeSet<PartId>,
    /// Where a snap holds, in millimetres in the world: a mark is painted
    /// at each.
    pub marks: Vec<[f64; 3]>,
    /// A plumb line to paint, from a place in the world to the ground under
    /// it: how high a lifted part hangs.
    pub plumb: Option<([f64; 3], [f64; 3])>,
    /// A size to write beside a place in the world.
    pub label: Option<([f64; 3], String)>,
}

/// What a tool has to say after a gesture.
#[derive(Debug, Clone, PartialEq)]
pub enum Said {
    /// Make this change: it is the one that was on show.
    Run(Box<Preview>),
    /// The tool could not do what was asked, and this is why.
    Refused(String),
    /// Nothing was changed, and this says so.
    Told(String),
}

/// A tool after a gesture.
#[derive(Debug, Clone, PartialEq)]
pub struct Stepped {
    /// The state the tool is in now.
    pub tool: Tool,
    /// The view as it is now.
    pub camera: Camera,
    /// What the tool has to say, if anything.
    pub said: Option<Said>,
}

/// The tool in the 3D view.
#[derive(Debug, Clone, PartialEq)]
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
    /// The selected parts follow the pointer.
    Moving(Box<Moving>),
    /// One end of a part follows the pointer.
    Resizing(Box<Resizing>),
    /// A part that is not in the project yet follows the pointer.
    Placing(Box<Placing>),
    /// The drag is over and the button is still down: Escape was pressed,
    /// a typed size finished the drag, or the tool could not start.
    Over,
}

impl Tool {
    /// The tool and the camera after `gesture`, and what the tool has to
    /// say.
    #[must_use]
    pub fn step(self, camera: Camera, gesture: Gesture, sight: &Sight<'_>) -> Stepped {
        let quiet = |tool: Self| Stepped {
            tool,
            camera,
            said: None,
        };
        let saying = |tool: Self, said: Said| Stepped {
            tool,
            camera,
            said: Some(said),
        };
        match (self, gesture) {
            (Self::Idle, Gesture::Pressed(Hold::Turn)) => quiet(Self::Turning { from: camera }),
            (Self::Idle, Gesture::Pressed(Hold::Slide)) => quiet(Self::Sliding { from: camera }),
            (Self::Idle, Gesture::Grabbed(grab, pointer)) => {
                let Some(session) = sight.session else {
                    return quiet(Self::Idle);
                };
                let started = match grab {
                    Grab::Part { part, at_mm } => {
                        Moving::start(session, part, at_mm, pointer, &camera, sight)
                            .map(|moving| Self::Moving(Box::new(moving)))
                    }
                    Grab::End { part, end } => {
                        Resizing::start(session, part, end, pointer, &camera, sight)
                            .map(|resizing| Self::Resizing(Box::new(resizing)))
                    }
                };
                match started {
                    Ok(tool) => quiet(tool),
                    Err(why) => saying(Self::Over, Said::Refused(why)),
                }
            }
            (Self::Idle, Gesture::Carried(stock)) => {
                let Some(session) = sight.session else {
                    return quiet(Self::Idle);
                };
                match Placing::start(session, &stock) {
                    Ok(placing) => quiet(Self::Placing(Box::new(placing))),
                    Err(why) => saying(Self::Over, Said::Refused(why)),
                }
            }

            (Self::Turning { from }, Gesture::Moved(drag)) => Stepped {
                tool: Self::Turning { from },
                camera: orbit(camera, drag),
                said: None,
            },
            (Self::Sliding { from }, Gesture::Moved(drag)) => Stepped {
                tool: Self::Sliding { from },
                camera: camera.panned([drag.right, drag.down], sight.view_points),
                said: None,
            },
            (Self::Moving(mut moving), Gesture::Pointed(pointer)) => {
                moving.point(pointer, &camera, sight);
                quiet(Self::Moving(moving))
            }
            (Self::Resizing(mut resizing), Gesture::Pointed(pointer)) => {
                resizing.point(pointer, &camera, sight);
                quiet(Self::Resizing(resizing))
            }
            (Self::Placing(mut placing), Gesture::Pointed(pointer)) => {
                placing.point(pointer, &camera, sight);
                quiet(Self::Placing(placing))
            }
            (Self::Placing(mut placing), Gesture::Away) => {
                placing.away();
                quiet(Self::Placing(placing))
            }

            (Self::Moving(moving), Gesture::Typed(distance)) => {
                match sight.session.map(|session| moving.typed(session, distance)) {
                    Some(Ok(preview)) => saying(Self::Over, Said::Run(Box::new(preview))),
                    Some(Err(why)) => saying(Self::Moving(moving), Said::Refused(why)),
                    None => quiet(Self::Moving(moving)),
                }
            }
            (Self::Resizing(resizing), Gesture::Typed(length)) => {
                match sight.session.map(|session| resizing.typed(session, length)) {
                    Some(Ok(preview)) => saying(Self::Over, Said::Run(Box::new(preview))),
                    Some(Err(why)) => saying(Self::Resizing(resizing), Said::Refused(why)),
                    None => quiet(Self::Resizing(resizing)),
                }
            }

            (Self::Turning { from } | Self::Sliding { from }, Gesture::Cancelled) => Stepped {
                tool: Self::Over,
                camera: from,
                said: None,
            },
            (Self::Moving(_), Gesture::Cancelled) => {
                saying(Self::Over, Said::Told("Nothing was moved.".to_owned()))
            }
            (Self::Resizing(_), Gesture::Cancelled) => saying(
                Self::Over,
                Said::Told("The length was left as it was.".to_owned()),
            ),
            (Self::Placing(_), Gesture::Cancelled) => {
                saying(Self::Over, Said::Told("Nothing was added.".to_owned()))
            }

            (Self::Moving(mut moving), Gesture::Released) => {
                finished(moving.take(), moving.note(), camera)
            }
            (Self::Resizing(mut resizing), Gesture::Released) => {
                finished(resizing.take(), resizing.note(), camera)
            }
            (Self::Placing(mut placing), Gesture::Released) => {
                finished(placing.take(), &placing.nothing_placed(), camera)
            }
            (Self::Turning { .. } | Self::Sliding { .. } | Self::Over, Gesture::Released) => {
                quiet(Self::Idle)
            }

            // A move with no button down, a second press, Escape with no
            // drag under way: nothing to do.
            (tool, _) => quiet(tool),
        }
    }

    /// Whether no drag is under way.
    #[must_use]
    pub const fn is_idle(&self) -> bool {
        matches!(self, Self::Idle)
    }

    /// Whether the tool is one that changes the project, with a part, an
    /// end or a stock in hand.
    #[must_use]
    pub const fn is_changing(&self) -> bool {
        matches!(self, Self::Moving(_) | Self::Resizing(_) | Self::Placing(_))
    }

    /// Whether a size typed now would finish the drag: a move or a pull is
    /// under way.
    #[must_use]
    pub const fn takes_a_size(&self) -> bool {
        matches!(self, Self::Moving(_) | Self::Resizing(_))
    }

    /// What the tool shows in place of the project, if it has a change in
    /// hand.
    #[must_use]
    pub fn preview(&self) -> Option<&Preview> {
        match self {
            Self::Moving(moving) => moving.preview(),
            Self::Resizing(resizing) => resizing.preview(),
            Self::Placing(placing) => placing.preview(),
            Self::Idle | Self::Turning { .. } | Self::Sliding { .. } | Self::Over => None,
        }
    }

    /// What is going on, for the status line, while a tool that changes the
    /// project is active: what it is doing, and what the hand can do next.
    #[must_use]
    pub fn note(&self) -> Option<Note<'_>> {
        match self {
            Self::Moving(moving) => Some(Note {
                doing: moving.note(),
                next: moving.next(),
                typed: moving::TYPED,
            }),
            Self::Resizing(resizing) => Some(Note {
                doing: resizing.note(),
                next: resizing::NEXT,
                typed: resizing::TYPED,
            }),
            Self::Placing(placing) => Some(Note {
                doing: placing.note(),
                next: placing::NEXT,
                typed: "",
            }),
            Self::Idle | Self::Turning { .. } | Self::Sliding { .. } | Self::Over => None,
        }
    }

    /// The end being pulled, if one is.
    #[must_use]
    pub fn pulled(&self) -> Option<(PartId, End)> {
        match self {
            Self::Resizing(resizing) => Some(resizing.pulled()),
            _ => None,
        }
    }
}

/// What a tool says while it is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note<'a> {
    /// What is happening: `Moving Leg: 3 1/2" along X. Snapped: against
    /// Rail.`
    pub doing: &'a str,
    /// What the hand can do next.
    pub next: &'static str,
    /// What Enter does with a size that has been typed. Empty for a tool
    /// that takes none.
    pub typed: &'static str,
}

/// The end of a drag that changes the project: the change that was on show
/// is handed over, or, with none in hand, the tool says why not.
fn finished(preview: Option<Preview>, note: &str, camera: Camera) -> Stepped {
    Stepped {
        tool: Tool::Idle,
        camera,
        said: Some(match preview {
            Some(preview) => Said::Run(Box::new(preview)),
            None => Said::Told(note.to_owned()),
        }),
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

    /// One step of a tool in a view with no project behind it. Such a tool
    /// has nothing to say.
    fn step(tool: Tool, camera: Camera, gesture: Gesture) -> (Tool, Camera) {
        let stepped = tool.step(camera, gesture, &Sight::of_view(VIEW));
        assert_eq!(stepped.said, None);
        (stepped.tool, stepped.camera)
    }

    /// Press, move, release: the view has turned by the move (yaw 60 - 45,
    /// pitch 30 + 20) and the tool is idle again.
    #[test]
    fn a_whole_drag_turns_the_view_and_leaves_the_tool_idle() {
        let (tool, camera) = step(Tool::Idle, start(), Gesture::Pressed(Hold::Turn));
        assert_eq!(tool, Tool::Turning { from: start() });
        assert_eq!(camera, start());

        let (tool, camera) = step(tool, camera, MOVE);
        assert_eq!(tool, Tool::Turning { from: start() });
        assert_eq!((camera.yaw_degrees, camera.pitch_degrees), (15.0, 50.0));

        let (tool, camera) = step(tool, camera, Gesture::Released);
        assert_eq!(tool, Tool::Idle);
        assert_eq!((camera.yaw_degrees, camera.pitch_degrees), (15.0, 50.0));
    }

    /// A drag with the other button slides the view as `Camera::panned`
    /// says, and turns nothing: the angles and the distance stay.
    #[test]
    fn a_drag_with_the_other_button_slides_the_view() {
        let (tool, camera) = step(Tool::Idle, start(), Gesture::Pressed(Hold::Slide));
        assert_eq!(tool, Tool::Sliding { from: start() });

        let (tool, camera) = step(tool, camera, MOVE);
        assert_eq!(camera, start().panned([90.0, 40.0], VIEW));
        assert_ne!(camera.target_mm, start().target_mm);
        assert_eq!(
            (camera.yaw_degrees, camera.pitch_degrees, camera.distance_mm),
            (60.0, 30.0, 500.0)
        );

        let (tool, after) = step(tool, camera, Gesture::Released);
        assert_eq!((tool, after), (Tool::Idle, camera));
    }

    /// Escape in the middle of a drag puts the view back where the drag
    /// began, whichever drag it was. Moves after that do nothing until the
    /// button comes up, and the next drag starts afresh.
    #[test]
    fn escape_gives_the_drag_up_and_puts_the_view_back() {
        for hold in [Hold::Turn, Hold::Slide] {
            let (tool, camera) = step(Tool::Idle, start(), Gesture::Pressed(hold));
            let (tool, camera) = step(tool, camera, MOVE);
            assert_ne!(camera, start(), "{hold:?}");

            let (tool, camera) = step(tool, camera, Gesture::Cancelled);
            assert_eq!((&tool, camera), (&Tool::Over, start()), "{hold:?}");

            let (tool, camera) = step(tool, camera, MOVE);
            assert_eq!((&tool, camera), (&Tool::Over, start()), "{hold:?}");

            let (tool, camera) = step(tool, camera, Gesture::Released);
            assert_eq!((tool, camera), (Tool::Idle, start()), "{hold:?}");
        }

        let (tool, camera) = step(Tool::Idle, start(), Gesture::Pressed(Hold::Turn));
        let (_, camera) = step(tool, camera, MOVE);
        assert_eq!((camera.yaw_degrees, camera.pitch_degrees), (15.0, 50.0));
    }

    /// With no button down, nothing the hand does moves the view, and a
    /// second press in the middle of a drag does not start another.
    #[test]
    fn nothing_moves_the_view_while_the_tool_is_idle() {
        let pointer = Pointer {
            at: [400.0, 300.0],
            shift: false,
        };
        for gesture in [
            MOVE,
            Gesture::Released,
            Gesture::Cancelled,
            Gesture::Pointed(pointer),
            Gesture::Away,
            Gesture::Typed(Length::from_nm(Length::NM_PER_INCH)),
        ] {
            assert_eq!(
                step(Tool::Idle, start(), gesture.clone()),
                (Tool::Idle, start()),
                "{gesture:?}"
            );
        }
        let turning = Tool::Turning { from: start() };
        assert_eq!(
            step(turning.clone(), start(), Gesture::Pressed(Hold::Slide)),
            (turning.clone(), start())
        );
        assert!(Tool::Idle.is_idle());
        assert!(!turning.is_idle());
        assert!(!turning.is_changing());
        assert_eq!(turning.preview(), None);
        assert_eq!(turning.note(), None);
    }

    /// A view with no project behind it has nothing to take hold of: a grab
    /// and a carried stock leave the tool idle. This is the view the
    /// command line's `--drag` turns.
    #[test]
    fn with_no_project_there_is_nothing_to_take_hold_of() {
        let pointer = Pointer {
            at: [400.0, 300.0],
            shift: false,
        };
        let grab = Grab::Part {
            part: PartId::new(1),
            at_mm: [0.0; 3],
        };
        assert_eq!(
            step(Tool::Idle, start(), Gesture::Grabbed(grab, pointer)),
            (Tool::Idle, start())
        );
        let stock = crate::session::Offered {
            stock: kerf_core::StockId::new("2x4"),
            wood: None,
        };
        assert_eq!(
            step(Tool::Idle, start(), Gesture::Carried(stock)),
            (Tool::Idle, start())
        );
    }
}
