// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The 3D view of the project: a picture that fills its panel, turns when
//! it is dragged, and lets a part be pointed at and clicked.
//!
//! The picture is drawn by `kerf_render::SceneRenderer` into a texture on
//! the graphics device that egui draws the window with, and egui shows that
//! texture. Two things are kept from one frame to the next so that a frame
//! in which nothing changed costs nothing:
//!
//! - **The scene.** It is built from the project again only when the
//!   project, the selection, the part under the pointer or the grid has
//!   changed ([`Shows`]). One `SceneBuilder` lives as long as the view, so
//!   a part whose size did not change keeps its mesh.
//! - **The picture.** It is drawn again only when the scene, the camera,
//!   the panel's size or the weight of the lines has changed.
//!
//! What the pointer does goes through [`Tool`], a state machine. The view
//! changes nothing in the project: a click asks for a selection, and a
//! drag that is let go asks for its change, each as an [`Action`], which
//! the app carries out.
//!
//! # What a press takes hold of
//!
//! When a drag with the main button begins, the place where the button
//! went down decides what it does, in this order:
//!
//! 1. **A handle**: the end of the selected part is pulled.
//! 2. **A part** that can be picked: it is moved, with the rest of the
//!    selection if it is selected.
//! 3. **Nothing**: the view turns.
//!
//! A drag with the middle or the other button always slides the view, and
//! a stock dragged out of the library is carried in by egui's own
//! drag-and-drop ([`egui::DragAndDrop`]) and placed.
//!
//! # The change is shown before it is made
//!
//! A tool that changes the project holds a preview: the project as it would
//! be with the change made. While there is one,
//! [`Viewport::sync_scene`] builds the scene from it in place of the
//! session's document (`Showing::ghosted` marks a part that is still being
//! placed). When the button comes up, the change that is handed over is the
//! one whose preview was on show in the frame before: the pointer's place
//! in the frame of the release itself is not looked at, so nothing is made
//! that was not seen first.
//!
//! Handles, snap marks, the length beside a pulled end, the plumb line under
//! a lifted part and the compass that names the axes are drawn over
//! the picture with egui's painter, at `Camera::project` of their place,
//! after the picture is painted in [`Viewport::show`].
//!
//! # Typing a size in the middle of a drag
//!
//! While a part is being moved or an end pulled, what is typed is kept as a
//! size, shown in the status line, and on Enter read with
//! `kerf_core::units::read` and given to the tool, which finishes the drag
//! at exactly that size.

use std::collections::BTreeSet;

use eframe::egui;
use eframe::egui::emath::GuiRounding as _;
use eframe::egui_wgpu::RenderState;
use eframe::wgpu;
use kerf_core::{Axis, Command, Document, JointId, PartId, Point3, Visibility};
use kerf_geom::{point_from_mm, point_mm};
use kerf_joints::{Derived, JointState, Level};
use kerf_render::{Camera, Ground, RenderError, Scene, SceneBuilder, SceneRenderer, Showing};

use crate::action::{Action, Actions};
use crate::error::AppError;
use crate::offers::Now;
use crate::orbit::Drag;
use crate::panels::context::{self, Target};
use crate::panels::plate;
use crate::session::{Offered, Revision, Session, axis_name};
use crate::shaper::Shaper;
use crate::tool::measuring::{self, Measuring};
use crate::tool::resizing::{self, End};
use crate::tool::sight::{Pointer, Sight};
use crate::tool::snaps::place_of;
use crate::tool::{Gesture, Grab, Hold, Said, Tool};

/// What a screen reader calls the view, and how a test finds it.
pub const VIEW_LABEL: &str = "3D view of the project. Drag a part to move it, with Shift to lift \
                              it. Drag the round handle on an end of the selected part to change \
                              its length. Drag empty space to turn the view, or press the arrow \
                              keys. Click a part to select it. Home shows everything.";

/// How far from the middle of a handle a press still takes hold of it, in
/// points: a target 24 points across.
pub const HANDLE_REACH: f32 = 12.0;

/// The radius a handle is painted with, in points, and with the pointer on
/// it or while it is pulled.
const HANDLE_RADIUS: f32 = 7.0;
const HANDLE_RADIUS_HOT: f32 = 10.0;

/// What is written beside a handle the pointer is on.
pub const HANDLE_HINT: &str = "Drag to change the length";

/// Half the width of the mark painted where a snap holds, in points.
const SNAP_MARK: f32 = 7.0;
/// How near the pointer must come to a corner, in points, for the tape
/// measure to catch it.
const CATCH_REACH: f32 = 10.0;

/// The compass: how long its longest line is, how far its middle is from
/// the left and the bottom of the view, and how far beyond the end of a
/// line its letter stands, in points.
pub const COMPASS_ARM: f32 = 26.0;
const COMPASS_INSET: f32 = 48.0;
const COMPASS_LETTER: f32 = 10.0;

/// The colour of a handle and of a snap mark, the outline round them, and
/// the colour a handle takes with the pointer on it. A handle is told from
/// the part behind it by its shape and its outline, and a hot one by its
/// size and the words beside it: the colour only helps.
const MARK_FILL: egui::Color32 = egui::Color32::WHITE;
const MARK_LINE: egui::Color32 = egui::Color32::from_rgb(20, 24, 28);
const MARK_HOT: egui::Color32 = egui::Color32::from_rgb(255, 200, 40);

/// What the view has to say for the status line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// Something that happened, or is happening.
    Did(String),
    /// Something that was refused, in the refusal's own words.
    Refused(String),
}

/// An arrow key turns the view as a drag of this many pixels that way
/// would: 15 degrees, at half a degree a pixel. With Shift it slides the
/// view as a drag of this many pixels with the other button would.
pub const KEY_STEP_PIXELS: f64 = 30.0;

/// The plus key brings the eye this many times as far from what it looks
/// at, which is nearer; the minus key takes it back by as much.
pub const KEY_ZOOM: f64 = 0.8;

/// The wheel brings the eye nearer by a factor of `e` for this many points
/// of scrolling. One notch of a wheel is about 50 points: an eighth nearer.
const WHEEL_POINTS_PER_E: f64 = 400.0;

/// The box the view frames while the project is empty, in millimetres: two
/// opposite corners. About four feet of floor round the place where the
/// first part is put down, which lies along +X from the origin.
const EMPTY_FROM_MM: [f64; 3] = [-150.0, -450.0, 0.0];
const EMPTY_TO_MM: [f64; 3] = [1050.0, 750.0, 300.0];

/// The arrow keys, each with the drag it stands for.
const KEY_DRAGS: [(egui::Key, Drag); 4] = [
    (
        egui::Key::ArrowLeft,
        Drag {
            right: -KEY_STEP_PIXELS,
            down: 0.0,
        },
    ),
    (
        egui::Key::ArrowRight,
        Drag {
            right: KEY_STEP_PIXELS,
            down: 0.0,
        },
    ),
    (
        egui::Key::ArrowUp,
        Drag {
            right: 0.0,
            down: -KEY_STEP_PIXELS,
        },
    ),
    (
        egui::Key::ArrowDown,
        Drag {
            right: 0.0,
            down: KEY_STEP_PIXELS,
        },
    ),
];

/// A fault a test plants in the view, to prove that the test would notice
/// it. No fault can be planted outside the tests.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fault {
    /// The view as it is built.
    #[default]
    None,
    /// The scene is never handed to the renderer, so the picture is all
    /// background.
    BlankView,
    /// The pointer moves and the view does not turn.
    DeadDrag,
    /// The view turns and the picture is not drawn again.
    StaleTexture,
}

/// Everything a scene is built from. Two equal values give equal scenes.
#[derive(Debug, Clone, PartialEq)]
struct Shows {
    revision: Revision,
    /// The change a tool, or the joint's panel, is showing before it is
    /// made, if one is: the scene is then built from the project with this
    /// command run.
    change: Option<Command>,
    showing: Showing,
    ground: Ground,
    /// How many meshes the worker had answered with: a part may have one
    /// it did not have.
    kept: u64,
}

/// Whether a joint fits, as its mark in the view shows it: by its shape,
/// and not by its colour alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// It is cut, with nothing to warn of: a tick, the quietest of the
    /// three, as this is the ordinary case.
    Fits,
    /// It is cut, with a warning: a triangle.
    Warns,
    /// It cuts nothing: a square with a cross in it.
    Fails,
}

/// A joint's mark in the view.
#[derive(Debug, Clone, PartialEq)]
struct JointMark {
    joint: JointId,
    /// The joint's two parts.
    parts: [PartId; 2],
    /// Where the joint is, in millimetres in the world. The mark stands a
    /// short way off it, on a leader.
    at_mm: [f64; 3],
    fit: Fit,
    /// What the pointer resting on it says.
    words: String,
    /// Whether a click picks it: both its parts can be picked.
    pickable: bool,
}

/// How far from the middle of a joint's mark a click still picks it, in
/// points: a target 24 points across.
pub const MARK_REACH: f32 = 12.0;

/// The size of a joint's mark, in points, and of the ring round the
/// current one.
const JOINT_MARK: f32 = 8.0;
const CURRENT_RING: f32 = 14.0;

/// Where a joint's mark stands from the joint's point, in points: up and to
/// the right, on a thin leader, so that it never covers a length handle at
/// that point. Far enough that a handle and a mark do not touch, near
/// enough that the leader reads as belonging to the point.
const MARK_LEADER: egui::Vec2 = egui::vec2(16.0, -16.0);

/// How much nearer than a joint's point a part may be met along the line
/// of sight and still not count as standing in front of it, in
/// millimetres: the point lies on the faces where the parts meet.
const SEEN_SLACK_MM: f64 = 1.0;

/// The colour of a mark of a joint that does not fit. The cross in it says
/// so; the colour only draws the eye.
const MARK_WRONG: egui::Color32 = egui::Color32::from_rgb(220, 60, 50);

/// Everything a picture is drawn from, the panel's size apart.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Drawn {
    camera: Camera,
    /// Which scene, by its count.
    scene: u64,
    /// How many pixels wide a line of width one is.
    line_scale: f32,
}

/// What the view is shown with besides the session.
pub struct Extras<'a> {
    /// The meshes of joined parts, and the worker that works them out.
    pub shaper: &'a mut Shaper,
    /// The change the joint's panel shows before it is made: a value that
    /// is typed and not yet entered.
    pub joint_change: Option<&'a Command>,
    /// The table of offers as things stand, for the menu of a right
    /// click, and the switches that change what a click does.
    pub now: &'a Now<'a>,
    /// The tape measure: whether it is in use, and its points.
    pub measuring: Measuring,
    /// Parts drawn as ghosts over the project, as the array's copies are
    /// before they are made. They are in `joint_change`'s project.
    pub ghosted: Option<&'a BTreeSet<PartId>>,
    /// The project with `joint_change` made, when the caller has already
    /// worked it out, so that it is not worked out again in every frame.
    pub made: Option<&'a Document>,
}

/// A point the tape measure has caught.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caught {
    /// The point, in the project.
    pub point: Point3,
    /// Where it is seen in the window.
    pub at: egui::Pos2,
    /// Whether it is a corner of a part, and not a point on a face.
    pub corner: bool,
}

/// What the window's switches and Join ask of a click in the view, and how
/// the view draws the parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Picking {
    /// Every click adds a part to the selection or takes it away.
    several: bool,
    /// Every drag on a part lifts it, as with Shift held.
    lift: bool,
    /// Join is asking for its parts by clicks.
    joining: bool,
    /// The joints' marks are shown, and can be clicked.
    joint_marks: bool,
    /// Parts are drawn see-through, with all their edges.
    xray: bool,
    /// The tape measure is in use: a click takes a point, and a drag on a
    /// part turns the view.
    measure: bool,
}

impl Default for Picking {
    fn default() -> Self {
        Self {
            several: false,
            lift: false,
            joining: false,
            joint_marks: true,
            xray: false,
            measure: false,
        }
    }
}

/// The texture that is on show.
struct Shown {
    texture: wgpu::Texture,
    /// The name egui knows the texture by.
    id: egui::TextureId,
    /// Width and height in pixels.
    size: [u32; 2],
    /// What the picture in the texture was drawn from. `None` for a
    /// texture that has not been drawn into yet.
    drawn_from: Option<Drawn>,
}

/// The 3D view.
pub struct Viewport {
    /// The device egui draws the window with, its queue, and egui's own
    /// renderer, which is told about the texture.
    gpu: RenderState,
    renderer: SceneRenderer,
    builder: SceneBuilder,
    /// The longest side of a texture the device allows, in pixels.
    longest_side: u32,
    /// The view as it is now.
    camera: Camera,
    tool: Tool,
    /// The scene on show, and what it was built from. The renderer holds
    /// the same scene; this copy is what the pointer is tried against.
    scene: Option<(Shows, Scene)>,
    /// The scene on show with the parts alone, without what their joints
    /// bring with them: what the tape measure catches corners and faces
    /// on, since its snapping stays on parts.
    parts_scene: Scene,
    /// How many scenes have been handed to the renderer.
    scenes: u64,
    /// What the last scene that could not be shown was built from, so that
    /// it is not tried again every frame.
    refused: Option<Shows>,
    /// The part under the pointer.
    hovered: Option<PartId>,
    /// Whether the next scene is to be framed whole: at the start, and
    /// when another project is opened.
    frame_wanted: bool,
    /// A part that is to be in the picture once the scene holds it: one
    /// that has just been added.
    reveal: Option<PartId>,
    /// Why the project could not be shown as it is, for the status line.
    problem: Option<String>,
    /// What a tool said since the app last asked.
    told: Option<Told>,
    /// What a tool asked for since the view was last shown: the change of
    /// a drag that was let go.
    asked: Vec<Action>,
    /// Whether a tool handed its change over in this frame. The scene then
    /// stays the tool's preview until the app has made the change, so that
    /// the part does not flick back to where it was for one frame.
    handed_over: bool,
    /// The state of the project the active tool started on. A tool that
    /// changes the project is given up if the project changes under it.
    tool_began_at: Option<Revision>,
    /// Whether a stock from the library is being carried by the pointer.
    carrying: bool,
    /// What has been typed as a size in the middle of a drag.
    typed: String,
    /// Why what was typed could not be used, until it is typed over.
    typing_problem: Option<String>,
    /// The handle the pointer is on.
    hot_handle: Option<End>,
    /// The marks of the joints of what is on show.
    marks: Vec<JointMark>,
    /// The joint whose mark the pointer is on.
    hot_mark: Option<JointId>,
    /// What the window's switches and Join ask of a click, as the app
    /// last said.
    picking: Picking,
    /// What the last right click landed on, while its menu is open.
    menu_target: Option<Target>,
    /// A right click's menu waits a frame to open, so that it is drawn
    /// for the selection the click made and not the one before.
    menu_waiting: bool,
    /// Where the right click was that the menu opens at.
    menu_at: Option<egui::Pos2>,
    /// The tape measure as the app last said.
    measuring: Measuring,
    /// The point the tape measure has caught under the pointer.
    caught: Option<Caught>,
    /// Where the view stood in the window when it was last shown.
    room: Option<egui::Rect>,
    shown: Option<Shown>,
    /// How many frames in a row the view has been shown at the size it has
    /// now, not counting the first at that size.
    steady_frames: u32,
    /// How many times the scene has been drawn.
    #[cfg(test)]
    draws: u64,
    #[cfg(test)]
    fault: Fault,
    /// The project a tool last showed in place of the real one.
    #[cfg(test)]
    previewed: Option<kerf_core::Document>,
    /// Where the handles were last painted, in points in the window.
    #[cfg(test)]
    handles_shown: Vec<(End, [f32; 2])>,
    /// Where the marks of the snaps were last painted, in points in the
    /// window.
    #[cfg(test)]
    snap_marks_shown: Vec<[f32; 2]>,
    /// The plumb line as it was last painted: its top and its foot.
    #[cfg(test)]
    plumb_shown: Option<[[f32; 2]; 2]>,
    /// The lines of the compass as they were last painted, each from the
    /// compass's middle.
    #[cfg(test)]
    compass_shown: Vec<(Axis, [f32; 2])>,
    /// The marks of the joints as they were last painted: which joint,
    /// where in the window, and the shape it was given.
    #[cfg(test)]
    marks_shown: Vec<(JointId, [f32; 2], Fit)>,
    /// The point the tape measure had caught when it was last painted.
    #[cfg(test)]
    caught_shown: Option<Caught>,
    /// Whether a joint's label was painted beside its mark.
    #[cfg(test)]
    mark_label_shown: bool,
    /// The shapes the last scene was built with.
    #[cfg(test)]
    shapes_shown: kerf_render::Shapes,
}

impl Viewport {
    /// A view drawn on `gpu`. It frames the project whole the first time
    /// it is shown.
    ///
    /// # Errors
    ///
    /// [`AppError::Render`] if the device refuses the renderer.
    pub fn new(gpu: RenderState) -> Result<Self, AppError> {
        let renderer = SceneRenderer::new(&gpu.device, &gpu.queue)?;
        Ok(Self {
            longest_side: gpu.device.limits().max_texture_dimension_2d,
            gpu,
            renderer,
            builder: SceneBuilder::new(),
            camera: empty_view(),
            tool: Tool::Idle,
            scene: None,
            parts_scene: Scene::default(),
            scenes: 0,
            refused: None,
            hovered: None,
            frame_wanted: true,
            reveal: None,
            problem: None,
            told: None,
            asked: Vec::new(),
            handed_over: false,
            tool_began_at: None,
            carrying: false,
            typed: String::new(),
            typing_problem: None,
            hot_handle: None,
            marks: Vec::new(),
            hot_mark: None,
            picking: Picking::default(),
            menu_target: None,
            menu_waiting: false,
            menu_at: None,
            measuring: Measuring::Off,
            caught: None,
            room: None,
            shown: None,
            steady_frames: 0,
            #[cfg(test)]
            draws: 0,
            #[cfg(test)]
            fault: Fault::None,
            #[cfg(test)]
            previewed: None,
            #[cfg(test)]
            handles_shown: Vec::new(),
            #[cfg(test)]
            snap_marks_shown: Vec::new(),
            #[cfg(test)]
            plumb_shown: None,
            #[cfg(test)]
            compass_shown: Vec::new(),
            #[cfg(test)]
            marks_shown: Vec::new(),
            #[cfg(test)]
            caught_shown: None,
            #[cfg(test)]
            mark_label_shown: false,
            #[cfg(test)]
            shapes_shown: kerf_render::Shapes::default(),
        })
    }

    /// [`Viewport::new`] with a fault planted.
    #[cfg(test)]
    pub fn with_fault(gpu: RenderState, fault: Fault) -> Result<Self, AppError> {
        let mut view = Self::new(gpu)?;
        view.fault = fault;
        Ok(view)
    }

    /// The one way a drag changes the view. The pointer's presses, moves
    /// and releases come through here, and so does anything that stands in
    /// for the pointer. `view_points` is the size of the view.
    ///
    /// `session` is the project the tools that change parts work on. With
    /// none, as for the command line's `--drag`, only the view moves.
    pub fn gesture(&mut self, gesture: Gesture, session: Option<&Session>, view_points: [f64; 2]) {
        #[cfg(test)]
        {
            if self.fault == Fault::DeadDrag && matches!(gesture, Gesture::Moved(_)) {
                return;
            }
        }
        let sight = Sight {
            session,
            scene: self.scene.as_ref().map(|(_, scene)| scene),
            view_points,
        };
        let was_changing = self.tool.is_changing();
        let tool = std::mem::replace(&mut self.tool, Tool::Idle);
        let stepped = tool.step(self.camera, gesture, &sight);
        self.tool = stepped.tool;
        self.camera = stepped.camera;
        if !was_changing {
            self.tool_began_at = session
                .filter(|_| self.tool.is_changing())
                .map(Session::revision);
        }
        if !self.tool.takes_a_size() {
            self.typed.clear();
            self.typing_problem = None;
        }
        match stepped.said {
            Some(Said::Run(preview)) => {
                self.asked.push(Action::Commit(Box::new(preview.change)));
                self.handed_over = true;
            }
            // The drag goes on: the refusal is about the size that was
            // typed, and stays in the status line until it is typed over.
            Some(Said::Refused(why)) if self.tool.takes_a_size() => {
                self.typing_problem = Some(why);
            }
            Some(Said::Refused(why)) => self.told = Some(Told::Refused(why)),
            Some(Said::Told(what)) => self.told = Some(Told::Did(what)),
            None => {}
        }
    }

    /// A whole drag with the main button at once: the button goes down,
    /// the pointer moves by `drag`, the button comes up.
    ///
    /// This is how an arrow key and the command line's `--drag` turn the
    /// view. It makes the same three calls a drag by hand makes. Turning
    /// does not depend on the size of the view, so none is given.
    pub fn drag(&mut self, drag: Drag) {
        self.whole_drag(Hold::Turn, drag, [1.0, 1.0]);
    }

    fn whole_drag(&mut self, hold: Hold, drag: Drag, view_points: [f64; 2]) {
        for gesture in [
            Gesture::Pressed(hold),
            Gesture::Moved(drag),
            Gesture::Released,
        ] {
            self.gesture(gesture, None, view_points);
        }
    }

    /// Frames the whole project, from the angle the app opens at, the next
    /// time the view is shown. With nothing in the project it is the floor
    /// round the origin.
    pub const fn frame_all(&mut self) {
        self.frame_wanted = true;
    }

    /// Brings the eye nearer what it looks at (`factor` below one) or takes
    /// it farther (above one).
    pub fn zoom(&mut self, factor: f64) {
        self.camera = self.camera.zoomed(factor);
    }

    /// Makes sure `part` is in the picture the next time the view is
    /// shown. If it is not wholly in view, the view backs off to take in
    /// the whole project, at the angle it has.
    pub const fn reveal(&mut self, part: PartId) {
        self.reveal = Some(part);
    }

    /// Whether a drag is under way in the view.
    #[must_use]
    pub const fn is_dragging(&self) -> bool {
        !self.tool.is_idle()
    }

    /// Whether a change to the project is in hand: a part is being moved,
    /// an end pulled, or a stock carried.
    #[must_use]
    pub const fn is_changing(&self) -> bool {
        self.tool.is_changing()
    }

    /// Gives up a change that is in hand, as Escape does: a dialog has
    /// opened over the view, and what is typed from now on is the dialog's
    /// and not a size for the drag. A drag that only turns or slides the
    /// view goes on.
    pub fn give_up(&mut self) {
        if self.tool.is_changing() {
            self.gesture(Gesture::Cancelled, None, [1.0, 1.0]);
        }
    }

    /// Ends whatever drag is under way, as Escape does, a turn of the view
    /// included: the view is going out of sight, and a drag that went on
    /// there could not be seen or let go of.
    pub fn let_go(&mut self) {
        if !self.tool.is_idle() {
            self.gesture(Gesture::Cancelled, None, [1.0, 1.0]);
        }
        // After Escape a tool waits for the button to come up, and the
        // view that would see it is out of sight: it is taken as up.
        if !self.tool.is_idle() {
            self.gesture(Gesture::Released, None, [1.0, 1.0]);
        }
    }

    /// Why the project could not be shown as it is, if that has not been
    /// said yet.
    pub const fn take_problem(&mut self) -> Option<String> {
        self.problem.take()
    }

    /// What a tool said since this was last asked: a refusal, or that
    /// nothing was changed.
    pub const fn take_told(&mut self) -> Option<Told> {
        self.told.take()
    }

    /// What is going on in the view just now, for the status line, while a
    /// part, an end or a stock is in hand: what the tool is doing, then
    /// either what the hand can do next or the size typed so far.
    ///
    /// A size that was typed and could not be used is a refusal, with the
    /// reader's or the document's own words, until it is typed over.
    #[must_use]
    pub fn note(&self) -> Option<Told> {
        let note = self.tool.note()?;
        Some(match &self.typing_problem {
            Some(problem) => Told::Refused(format!(
                "{problem}. Typed: {}. Type it again, or press Esc to put it back.",
                self.typed
            )),
            None if self.typed.is_empty() || note.typed.is_empty() => {
                // With the Lift switch on, it is the switch and not Shift
                // that lifts.
                let next = if self.picking.lift && note.next == crate::tool::moving::NEXT_LIFTING {
                    crate::tool::moving::NEXT_LIFT_SWITCH
                } else {
                    note.next
                };
                Told::Did(format!("{} {next}", note.doing))
            }
            None => Told::Did(format!(
                "{} Typed: {}. {}",
                note.doing, self.typed, note.typed
            )),
        })
    }

    /// How many frames in a row the view has been shown at the size it has
    /// now, not counting the first at that size. Nought until it has been
    /// shown twice.
    ///
    /// These are frames that were drawn. A window the compositor is not
    /// showing is not drawn, however often the app's logic runs.
    #[must_use]
    pub const fn frames_at_one_size(&self) -> u32 {
        self.steady_frames
    }

    /// Shows the view in all the room `ui` has left, and takes the pointer
    /// and, if `keys` says so, the keys. A selection the user asks for is
    /// added to `actions`.
    ///
    /// # Errors
    ///
    /// [`AppError::Render`] if the picture cannot be drawn.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        session: &Session,
        extras: Extras<'_>,
        actions: &mut Actions,
        keys: bool,
    ) -> Result<(), AppError> {
        let Extras {
            shaper,
            joint_change,
            now,
            measuring,
            ghosted,
            made,
        } = extras;
        self.measuring = measuring;
        self.picking = Picking {
            several: now.switches.several,
            lift: now.switches.lift,
            joining: now.joining,
            joint_marks: now.switches.joint_marks,
            xray: now.switches.xray,
            measure: measuring.is_on(),
        };
        if !measuring.is_on() {
            self.caught = None;
        }
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, VIEW_LABEL));
        // The picture is drawn pixel for pixel, so it has to start and end
        // on whole pixels. The panels round it may leave it between two on
        // a screen with a pixel and a half to the point.
        let rect = rect.round_to_pixels(ui.pixels_per_point());
        self.room = Some(rect);
        let view_points = [f64::from(rect.width()), f64::from(rect.height())];
        self.handed_over = false;

        // A change is worked out for the project as it was when the tool
        // took hold. If the project is another one now, the tool lets go.
        if self.tool.is_changing() && self.tool_began_at != Some(session.revision()) {
            self.gesture(Gesture::Cancelled, Some(session), view_points);
        }

        // The scene the pointer is tried against is the project as it is
        // now, with the mark of the last frame's pointer.
        self.sync_scene(session, shaper, joint_change, ghosted, made)?;

        // Escape comes first. egui ends a drag itself when Escape is pressed,
        // so in that frame the pointer reports the drag as over: the tool
        // has to hear "give up" before it hears "released", or it would
        // keep the turn, or make the move.
        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.gesture(Gesture::Cancelled, Some(session), view_points);
        }
        self.take_carried(ui, &response, rect, session);
        self.take_pointer(ui, &response, rect, session, actions);
        self.take_right_click(&response, rect, now, actions);
        self.take_typing(ui, session, view_points);
        if keys {
            self.take_keys(ui, &response, view_points);
        }
        for action in self.asked.drain(..) {
            actions.push(action);
        }
        // The pointer may be over another part now, or a tool may have
        // another change to show. A change that was just handed over stays
        // on show as it is: the app makes it once the frame is drawn.
        if !self.handed_over {
            self.sync_scene(session, shaper, joint_change, ghosted, made)?;
        }
        self.settle_camera(view_points);

        // A window that is minimised has no room, and nothing to draw.
        let Some(size) = pixel_size(rect.size(), ui.pixels_per_point(), self.longest_side) else {
            return Ok(());
        };
        self.draw_if_changed(size, ui.pixels_per_point())?;
        if let Some(shown) = &self.shown {
            let all_of_it = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter()
                .image(shown.id, rect, all_of_it, egui::Color32::WHITE);
        }
        self.paint_over(ui, rect, session);
        Ok(())
    }

    /// Follows a stock that is being dragged out of the library. egui
    /// carries it: the library's row sets it down as the payload of a
    /// drag-and-drop, and this reads it.
    ///
    /// egui takes the payload away itself when Escape is pressed, and at
    /// the end of the frame in which the button comes up. A payload that
    /// has gone without being let go over the view is a drag given up.
    fn take_carried(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        rect: egui::Rect,
        session: &Session,
    ) {
        let view_points = [f64::from(rect.width()), f64::from(rect.height())];
        let give_up = |view: &mut Self| {
            view.carrying = false;
            view.gesture(Gesture::Cancelled, Some(session), view_points);
            view.gesture(Gesture::Released, Some(session), view_points);
        };
        let Some(stock) = egui::DragAndDrop::payload::<Offered>(ui.ctx()) else {
            if self.carrying {
                give_up(self);
            }
            return;
        };
        if !self.carrying {
            self.carrying = true;
            self.gesture(
                Gesture::Carried((*stock).clone()),
                Some(session),
                view_points,
            );
        }
        let over_the_view = response.contains_pointer();
        if ui.input(|input| input.pointer.any_released()) {
            // What is put down is what was on show: the pointer's place in
            // this frame is not looked at.
            if over_the_view && response.dnd_release_payload::<Offered>().is_some() {
                self.carrying = false;
                self.gesture(Gesture::Released, Some(session), view_points);
            } else {
                give_up(self);
            }
        } else if let Some(pointer) =
            pointer_in(ui, rect, self.picking.lift).filter(|_| over_the_view)
        {
            self.gesture(Gesture::Pointed(pointer), Some(session), view_points);
        } else {
            self.gesture(Gesture::Away, Some(session), view_points);
        }
    }

    /// What is typed while a part is being moved or an end pulled is a
    /// size, and Enter finishes the drag at exactly that size.
    fn take_typing(&mut self, ui: &egui::Ui, session: &Session, view_points: [f64; 2]) {
        if !self.tool.takes_a_size() {
            return;
        }
        let events = ui.input(|input| input.events.clone());
        for event in events {
            match event {
                egui::Event::Text(text) => {
                    self.typed
                        .extend(text.chars().filter(|letter| !letter.is_control()));
                    self.typing_problem = None;
                }
                egui::Event::Key {
                    key: egui::Key::Backspace,
                    pressed: true,
                    ..
                } => {
                    self.typed.pop();
                    self.typing_problem = None;
                }
                egui::Event::Key {
                    key: egui::Key::Enter,
                    pressed: true,
                    ..
                } if !self.typed.trim().is_empty() => {
                    match kerf_core::units::read(&self.typed, session.document().units()) {
                        Ok(read) => {
                            self.gesture(Gesture::Typed(read.length), Some(session), view_points);
                        }
                        Err(error) => self.typing_problem = Some(error.to_string()),
                    }
                }
                _ => {}
            }
        }
    }

    /// Turns what the pointer did to the view this frame into gestures,
    /// the part it is over, and the selection a click asks for.
    fn take_pointer(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        rect: egui::Rect,
        session: &Session,
        actions: &mut Actions,
    ) {
        let view_points = [f64::from(rect.width()), f64::from(rect.height())];
        if response.drag_started() {
            let (slide, origin, now) = ui.input(|input| {
                let pointer = &input.pointer;
                let slide = pointer.button_down(egui::PointerButton::Middle)
                    || pointer.button_down(egui::PointerButton::Secondary);
                (slide, pointer.press_origin(), pointer.interact_pos())
            });
            // What the button went down on decides what the drag does.
            // With the tape measure in use nothing is moved: a drag turns
            // the view.
            let grab = origin
                .filter(|_| !slide && !self.picking.measure)
                .and_then(|at| self.grab_at(at, rect, session));
            match grab.zip(pointer_in(ui, rect, self.picking.lift)) {
                Some((grab, pointer)) => {
                    self.gesture(Gesture::Grabbed(grab, pointer), Some(session), view_points);
                }
                None => {
                    let hold = if slide { Hold::Slide } else { Hold::Turn };
                    self.gesture(Gesture::Pressed(hold), Some(session), view_points);
                    // egui holds a drag back until the pointer has gone far
                    // enough to tell it from a click. How far it went by
                    // then is part of the drag.
                    let travelled = origin
                        .zip(now)
                        .map_or(egui::Vec2::ZERO, |(from, to)| to - from);
                    self.moved(travelled, session, view_points);
                }
            }
            // The keys go to the view once it has been touched, and a
            // field that was being typed in is left.
            response.request_focus();
        } else if response.dragged() {
            self.moved(response.drag_delta(), session, view_points);
            // In the frame the button comes up the pointer is not followed:
            // what is made is what was on show.
            if self.tool.takes_a_size()
                && !response.drag_stopped()
                && let Some(pointer) = pointer_in(ui, rect, self.picking.lift)
            {
                self.gesture(Gesture::Pointed(pointer), Some(session), view_points);
            }
        }
        if response.drag_stopped() {
            self.gesture(Gesture::Released, Some(session), view_points);
        }

        if let Some(at) = response.hover_pos() {
            let (scroll, pinch) =
                ui.input(|input| (input.smooth_scroll_delta.y, input.zoom_delta()));
            let mut factor = 1.0;
            if scroll != 0.0 {
                factor *= (-f64::from(scroll) / WHEEL_POINTS_PER_E).exp();
            }
            if pinch != 1.0 && pinch > 0.0 {
                factor /= f64::from(pinch);
            }
            if factor != 1.0 {
                let at = at - rect.min;
                self.camera = zoomed_about(
                    &self.camera,
                    factor,
                    [f64::from(at.x), f64::from(at.y)],
                    view_points,
                );
            }
        }

        // While a drag is under way the marks stay where they were: they
        // would only flicker as parts pass under the pointer.
        if self.tool.is_idle() && self.picking.measure {
            // The tape measure catches a point; nothing else lights up.
            self.caught = response.hover_pos().and_then(|at| self.catch_at(at, rect));
            self.hot_handle = None;
            self.hot_mark = None;
            self.hovered = None;
        } else if self.tool.is_idle() {
            let at = response.hover_pos();
            self.hot_handle = at
                .and_then(|at| self.handle_at(at, rect, session))
                .map(|(_, end)| end);
            // Only a mark a click would pick lights up: hover and click
            // agree.
            self.hot_mark = at
                .filter(|_| self.hot_handle.is_none())
                .and_then(|at| self.mark_at(at, rect));
            self.hovered = at
                .filter(|_| self.hot_mark.is_none())
                .and_then(|at| self.part_at(at, rect));
        }
        if self.hot_handle.is_some() && self.tool.is_idle() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        } else if self.hot_mark.is_some() && self.tool.is_idle() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        } else if self.tool.takes_a_size() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }

        // Enter and the space bar count as a click on whatever has the
        // keyboard. Only a click of the pointer selects.
        if response.clicked_by(egui::PointerButton::Primary) && self.picking.measure {
            response.request_focus();
            // The point under the click, caught again where the button
            // came up. Empty space is no point: nothing is taken.
            let caught = response
                .interact_pointer_pos()
                .and_then(|at| self.catch_at(at, rect));
            if let Some(caught) = caught {
                actions.push(Action::MeasureAt(caught.point));
            }
        } else if response.clicked_by(egui::PointerButton::Primary) {
            response.request_focus();
            let adding = ui.input(|input| {
                input.modifiers.command || input.modifiers.ctrl || input.modifiers.shift
            });
            let at = response.interact_pointer_pos();
            // A click on a handle is a drag that did not happen.
            let on_a_handle = at.is_some_and(|at| self.handle_at(at, rect, session).is_some());
            // A click on a joint's mark picks the joint: both its parts,
            // to be moved together.
            let mark = at
                .filter(|_| !on_a_handle)
                .and_then(|at| self.mark_at(at, rect));
            let part = at.and_then(|at| self.part_at(at, rect));
            // With Select several on, every click adds or takes away, as
            // with Ctrl held.
            let adding = adding || self.picking.several;
            match (part, adding) {
                _ if on_a_handle => {}
                // Join is asking for its parts: a click on a part gives it
                // one, and a click on nothing stops it asking.
                _ if self.picking.joining => match part {
                    Some(part) => actions.push(Action::PickToJoin(part)),
                    None => actions.push(Action::StopJoining),
                },
                _ if mark.is_some() => {
                    if let Some(joint) = mark {
                        actions.push(Action::SelectJoint(joint));
                    }
                }
                // By the rule of groups (ADR 0018): the session says what
                // a click on a part of a group selects.
                (Some(part), adding) => actions.push(Action::ClickPart { part, adding }),
                // A click on nothing with Ctrl or Shift held was most
                // likely a miss, and the selection is kept.
                (None, true) => {}
                (None, false) => actions.push(Action::ClearSelection),
            }
        }
    }

    /// A right click opens a menu of what can be done to what it landed
    /// on: a part, a joint's mark, or nothing. A right drag slides the view
    /// and opens none, since egui counts no click once the pointer has
    /// moved. On a part that is not selected the click selects it alone
    /// first, and on a mark it picks the joint, so that the menu acts on
    /// what is seen to be selected.
    ///
    /// While Join is asking for its parts a right click stops it asking,
    /// and opens no menu.
    fn take_right_click(
        &mut self,
        response: &egui::Response,
        rect: egui::Rect,
        now: &Now<'_>,
        actions: &mut Actions,
    ) {
        let right = response.secondary_clicked();
        let mut open = None;
        if right && self.picking.joining {
            actions.push(Action::StopJoining);
            open = Some(egui::SetOpenCommand::Bool(false));
        } else if right && self.tool.is_idle() {
            let at = response.interact_pointer_pos();
            let mark = at.and_then(|at| self.mark_at(at, rect));
            let part = at.and_then(|at| self.part_at(at, rect));
            let target = match (mark, part) {
                (Some(joint), _) => {
                    actions.push(Action::SelectJoint(joint));
                    Target::Joint(joint)
                }
                (None, Some(part)) => {
                    // A part of a group brings its group (ADR 0018).
                    actions.push(Action::SelectForMenu(part));
                    Target::Part(part)
                }
                (None, None) => Target::Empty,
            };
            self.menu_target = Some(target);
            self.menu_at = at;
            // The menu opens in the next frame, once the app has made the
            // selection this click asks for: drawn now, it would offer
            // what the selection before the click could do.
            self.menu_waiting = true;
            response.ctx.request_repaint();
            return;
        } else if right || response.clicked() {
            open = Some(egui::SetOpenCommand::Bool(false));
        }
        let Some(target) = self.menu_target else {
            return;
        };
        if std::mem::take(&mut self.menu_waiting) && open.is_none() {
            open = Some(egui::SetOpenCommand::Bool(true));
        }
        let mut popup = egui::Popup::context_menu(response).open_memory(open);
        if let Some(at) = self.menu_at {
            popup = popup.at_position(at);
        }
        let shown = popup.show(|ui| {
            context::show(ui, target, now, actions);
        });
        if shown.is_none() {
            self.menu_target = None;
            self.menu_at = None;
        }
    }

    fn moved(&mut self, by: egui::Vec2, session: &Session, view_points: [f64; 2]) {
        if by != egui::Vec2::ZERO {
            self.gesture(
                Gesture::Moved(Drag {
                    right: f64::from(by.x),
                    down: f64::from(by.y),
                }),
                Some(session),
                view_points,
            );
        }
    }

    /// What is met first along the line of sight through a place in the
    /// window, if anything that can be picked is there. A ghosted part is
    /// passed through, and a hidden one is not in the scene.
    /// The point the tape measure takes at a place in the window: the
    /// corner of a part's finished shape within [`CATCH_REACH`] of it, as
    /// the scene finds it, or else the point where the line of sight meets
    /// a part's face. What a joint brings with it, a dowel or a peg, is
    /// passed through: the tape is laid on parts. Empty space gives nothing.
    /// In the X-ray look a corner behind a part can be caught, since it can
    /// be seen.
    fn catch_at(&self, at: egui::Pos2, rect: egui::Rect) -> Option<Caught> {
        self.scene.as_ref()?;
        let scene = &self.parts_scene;
        let view = [f64::from(rect.width()), f64::from(rect.height())];
        let local = at - rect.min;
        let corner = scene.corner_near(
            &self.camera,
            view,
            [f64::from(local.x), f64::from(local.y)],
            f64::from(CATCH_REACH),
            self.picking.xray,
        );
        if let Some(corner) = corner {
            return Some(Caught {
                point: point_from_mm(corner.point_mm)?,
                at: rect.min + egui::vec2(corner.at_px[0] as f32, corner.at_px[1] as f32),
                corner: true,
            });
        }
        let hit = scene.pick(&self.ray_at(at, rect)?)?;
        Some(Caught {
            point: point_from_mm(hit.point_mm)?,
            at,
            corner: false,
        })
    }

    fn hit_at(&self, at: egui::Pos2, rect: egui::Rect) -> Option<kerf_render::Hit> {
        let (_, scene) = self.scene.as_ref()?;
        scene.pick(&self.ray_at(at, rect)?)
    }

    /// The line of sight through a place in the window.
    fn ray_at(&self, at: egui::Pos2, rect: egui::Rect) -> Option<kerf_render::Ray> {
        let at = at - rect.min;
        self.camera.ray(
            [f64::from(at.x), f64::from(at.y)],
            [f64::from(rect.width()), f64::from(rect.height())],
        )
    }

    /// Whether a joint's point is in sight, not behind another part: the
    /// first part met along the line of sight to it is one of the joint's
    /// own, or is no nearer than the point, or nothing is met.
    fn in_sight(&self, mark: &JointMark, rect: egui::Rect) -> bool {
        let Some(point) = self.seen_at(mark.at_mm, rect) else {
            return false;
        };
        let (Some(ray), Some(hit)) = (self.ray_at(point, rect), self.hit_at(point, rect)) else {
            return true;
        };
        if mark.parts.contains(&PartId::new(hit.id)) {
            return true;
        }
        let length = ray.direction.iter().map(|d| d * d).sum::<f64>().sqrt();
        if length == 0.0 {
            return true;
        }
        let along: f64 = (0..3)
            .map(|axis| (mark.at_mm[axis] - ray.origin_mm[axis]) * ray.direction[axis])
            .sum::<f64>()
            / length;
        hit.distance_mm >= along - SEEN_SLACK_MM
    }

    /// Where each joint's mark is drawn, in points in the window, with the
    /// joint's point its leader starts from: a short way off the point, up
    /// and to the right. Where that would lie on a mark already placed,
    /// such as at a leg with two rails, the leader turns to another corner
    /// that is clear, so that two marks never sit one on the other.
    fn mark_places(&self, rect: egui::Rect) -> Vec<(&JointMark, egui::Pos2, egui::Pos2)> {
        // With the marks switched off there is none to see or to click.
        if !self.picking.joint_marks {
            return Vec::new();
        }
        let ways = [
            MARK_LEADER,
            egui::vec2(-MARK_LEADER.x, MARK_LEADER.y),
            egui::vec2(MARK_LEADER.x, -MARK_LEADER.y),
            -MARK_LEADER,
        ];
        // Far enough apart that their reaches do not meet.
        let clear = 2.0 * MARK_REACH;
        let mut placed: Vec<(&JointMark, egui::Pos2, egui::Pos2)> = Vec::new();
        for mark in &self.marks {
            let Some(point) = self.seen_at(mark.at_mm, rect) else {
                continue;
            };
            let at = ways
                .iter()
                .map(|way| point + *way)
                .find(|at| {
                    placed
                        .iter()
                        .all(|(_, _, other)| other.distance(*at) >= clear)
                })
                .unwrap_or(point + MARK_LEADER);
            placed.push((mark, point, at));
        }
        placed
    }

    /// The part seen at a place in the window.
    fn part_at(&self, at: egui::Pos2, rect: egui::Rect) -> Option<PartId> {
        self.hit_at(at, rect).map(|hit| PartId::new(hit.id))
    }

    /// What a press at a place in the window takes hold of: a handle if one
    /// is within reach, and otherwise the part seen there.
    fn grab_at(&self, at: egui::Pos2, rect: egui::Rect, session: &Session) -> Option<Grab> {
        if let Some((part, end)) = self.handle_at(at, rect, session) {
            return Some(Grab::End { part, end });
        }
        let hit = self.hit_at(at, rect)?;
        Some(Grab::Part {
            part: PartId::new(hit.id),
            at_mm: hit.point_mm,
        })
    }

    /// Where a place in the world is seen, in points in the window.
    fn seen_at(&self, at_mm: [f64; 3], rect: egui::Rect) -> Option<egui::Pos2> {
        let [across, down] = self
            .camera
            .project(at_mm, [f64::from(rect.width()), f64::from(rect.height())])?;
        let place = rect.min + egui::vec2(across as f32, down as f32);
        (place.x.is_finite() && place.y.is_finite()).then_some(place)
    }

    /// The handles on show, each with the part it belongs to and where it
    /// is in the window.
    ///
    /// There are handles when exactly one part is selected and its layer is
    /// not locked, while no drag is under way; and while an end is being
    /// pulled there is that end's handle, where the tool shows the end.
    fn handles(&self, session: &Session, rect: egui::Rect) -> Vec<(PartId, End, egui::Pos2)> {
        let pulled = self.tool.pulled();
        if self.picking.measure || !self.tool.is_idle() && pulled.is_none() {
            return Vec::new();
        }
        let mut selected = session.selection().iter();
        let (Some(part), None) = (selected.next(), selected.next()) else {
            return Vec::new();
        };
        if session.is_locked(*part) {
            return Vec::new();
        }
        let document = self
            .tool
            .preview()
            .map_or_else(|| session.document(), |preview| &preview.document);
        resizing::handles(document, *part)
            .into_iter()
            .filter(|handle| pulled.is_none_or(|(_, end)| end == handle.end))
            .filter_map(|handle| Some((*part, handle.end, self.seen_at(handle.at_mm, rect)?)))
            .collect()
    }

    /// The handle within reach of a place in the window, the nearest if
    /// both are.
    fn handle_at(
        &self,
        at: egui::Pos2,
        rect: egui::Rect,
        session: &Session,
    ) -> Option<(PartId, End)> {
        self.handles(session, rect)
            .into_iter()
            .map(|(part, end, place)| (part, end, place.distance(at)))
            .filter(|(_, _, away)| *away <= HANDLE_REACH)
            .min_by(|one, other| one.2.total_cmp(&other.2))
            .map(|(part, end, _)| (part, end))
    }

    /// The joint whose mark is within reach of a place in the window, the
    /// nearest if several are. Only a mark a click can pick counts: one
    /// whose parts can both be picked and whose point is in sight. The
    /// pointer on any other passes through to the part under it, for the
    /// hover and the click alike.
    fn mark_at(&self, at: egui::Pos2, rect: egui::Rect) -> Option<JointId> {
        self.mark_places(rect)
            .into_iter()
            .filter(|(mark, _, _)| mark.pickable)
            .map(|(mark, _, place)| (mark, place.distance(at)))
            .filter(|(_, away)| *away <= MARK_REACH)
            .filter(|(mark, _)| self.in_sight(mark, rect))
            .min_by(|one, other| one.1.total_cmp(&other.1))
            .map(|(mark, _)| mark.joint)
    }

    /// Paints the mark of each joint, a short way off its point on a thin
    /// leader: a tick for one that fits, a triangle for one that fits with
    /// a warning, a square with a cross for one that does not fit, and a
    /// ring round the current one. A mark that cannot be picked, or whose
    /// point is behind another part, is faded. The words of the one under
    /// the pointer are written beside it.
    fn paint_marks(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        rect: egui::Rect,
        session: &Session,
    ) {
        let outline = egui::Stroke::new(2.0, MARK_LINE);
        let mut shown = Vec::new();
        let places = self.mark_places(rect);
        for &(mark, point, at) in &places {
            let lit = mark.pickable && self.in_sight(mark, rect);
            let faded = |colour: egui::Color32| {
                if lit {
                    colour
                } else {
                    colour.gamma_multiply(0.45)
                }
            };
            // The leader, from a dot on the joint's point to the mark: dark
            // under light, so that it shows on wood and on the floor.
            let foot = at - (at - point).normalized() * JOINT_MARK;
            painter.line_segment([point, foot], egui::Stroke::new(3.0, faded(MARK_LINE)));
            painter.line_segment([point, foot], egui::Stroke::new(1.0, faded(MARK_FILL)));
            painter.circle(
                point,
                2.0,
                faded(MARK_FILL),
                egui::Stroke::new(1.0, MARK_LINE),
            );
            let size = if self.hot_mark == Some(mark.joint) {
                JOINT_MARK + 2.0
            } else {
                JOINT_MARK
            };
            match mark.fit {
                Fit::Fits => {
                    // A tick, light on dark: no fill, so it is the quietest
                    // of the three.
                    let tick = [
                        at + egui::vec2(-size * 0.8, 0.0),
                        at + egui::vec2(-size * 0.2, size * 0.65),
                        at + egui::vec2(size * 0.9, -size * 0.7),
                    ];
                    painter.add(egui::Shape::line(
                        tick.to_vec(),
                        egui::Stroke::new(5.0, faded(MARK_LINE)),
                    ));
                    painter.add(egui::Shape::line(
                        tick.to_vec(),
                        egui::Stroke::new(2.5, faded(MARK_FILL)),
                    ));
                }
                Fit::Warns => {
                    let corners = vec![
                        at + egui::vec2(0.0, -size * 1.2),
                        at + egui::vec2(size * 1.1, size * 0.8),
                        at + egui::vec2(-size * 1.1, size * 0.8),
                    ];
                    painter.add(egui::Shape::convex_polygon(
                        corners,
                        faded(MARK_HOT),
                        outline,
                    ));
                    painter.line_segment(
                        [
                            at + egui::vec2(0.0, -size * 0.5),
                            at + egui::vec2(0.0, size * 0.15),
                        ],
                        egui::Stroke::new(2.0, MARK_LINE),
                    );
                    painter.circle_filled(at + egui::vec2(0.0, size * 0.45), 1.5, MARK_LINE);
                }
                Fit::Fails => {
                    let square = egui::Rect::from_center_size(at, egui::vec2(size, size) * 2.0);
                    painter.rect(
                        square,
                        2.0,
                        faded(MARK_WRONG),
                        outline,
                        egui::StrokeKind::Middle,
                    );
                    let arm = size * 0.6;
                    let cross = egui::Stroke::new(2.5, MARK_FILL);
                    painter.line_segment(
                        [at + egui::vec2(-arm, -arm), at + egui::vec2(arm, arm)],
                        cross,
                    );
                    painter.line_segment(
                        [at + egui::vec2(-arm, arm), at + egui::vec2(arm, -arm)],
                        cross,
                    );
                }
            }
            if session.current_joint() == Some(mark.joint) {
                painter.circle_stroke(at, CURRENT_RING, egui::Stroke::new(4.0, MARK_LINE));
                painter.circle_stroke(at, CURRENT_RING, egui::Stroke::new(2.0, MARK_FILL));
            }
            shown.push((mark.joint, at, mark.fit));
        }
        // No label while a menu is open: it would lie over the menu.
        let mut labelled = false;
        if self.tool.is_idle()
            && !egui::Popup::is_any_open(ui.ctx())
            && let Some((mark, _, at)) = places
                .iter()
                .find(|(mark, _, _)| self.hot_mark == Some(mark.joint))
        {
            plate(
                ui,
                painter,
                *at + egui::vec2(16.0, -14.0),
                &mark.words,
                rect,
            );
            labelled = true;
        }
        drop(places);
        #[cfg(test)]
        {
            self.mark_label_shown = labelled;
            self.marks_shown = shown
                .iter()
                .map(|(joint, at, fit)| (*joint, [at.x, at.y], *fit))
                .collect();
        }
        let _ = (shown, labelled);
    }

    /// Paints the tape measure: the point caught under the pointer, a
    /// hollow square on a corner and a ring on a face, so that which it is
    /// shows by its shape; the tape from the first point to the pointer;
    /// and once both points are taken, the tape between them with its
    /// reading beside its middle.
    fn paint_tape(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        rect: egui::Rect,
        session: &Session,
    ) {
        if !self.picking.measure {
            return;
        }
        let units = session.document().units();
        let seen = |point: Point3| self.seen_at(point_mm(point), rect);
        let outline = egui::Stroke::new(2.0, MARK_LINE);
        let tape = |from: egui::Pos2, to: egui::Pos2| {
            painter.line_segment([from, to], egui::Stroke::new(4.0, MARK_LINE));
            painter.line_segment([from, to], egui::Stroke::new(2.0, MARK_HOT));
        };
        let end = |at: egui::Pos2| painter.circle(at, 3.5, MARK_FILL, outline);
        let (from, to) = match self.measuring {
            Measuring::From(first) => (Some(first), self.caught.map(|caught| caught.point)),
            Measuring::Between(first, second) => (Some(first), Some(second)),
            Measuring::Off | Measuring::First => (None, None),
        };
        let mut reading = None;
        if let Some(first) = from.and_then(|first| seen(first).map(|at| (first, at))) {
            if let Some(second) = to.and_then(|second| seen(second).map(|at| (second, at))) {
                tape(first.1, second.1);
                end(second.1);
                reading = Some((
                    first.1 + (second.1 - first.1) / 2.0,
                    measuring::plate_words(first.0, second.0, units),
                ));
            }
            end(first.1);
        }
        if let Some(caught) = self.caught {
            if caught.corner {
                let square = egui::Rect::from_center_size(caught.at, egui::vec2(12.0, 12.0));
                painter.rect_stroke(
                    square,
                    0.0,
                    egui::Stroke::new(4.0, MARK_LINE),
                    egui::StrokeKind::Middle,
                );
                painter.rect_stroke(
                    square,
                    0.0,
                    egui::Stroke::new(2.0, MARK_HOT),
                    egui::StrokeKind::Middle,
                );
            } else {
                painter.circle_stroke(caught.at, 5.0, egui::Stroke::new(4.0, MARK_LINE));
                painter.circle_stroke(caught.at, 5.0, egui::Stroke::new(2.0, MARK_FILL));
            }
        }
        if let Some((at, words)) = reading {
            plate(ui, painter, at + egui::vec2(12.0, -12.0), &words, rect);
        }
        #[cfg(test)]
        {
            self.caught_shown = self.caught;
        }
    }

    /// Paints what lies over the picture: the joints' marks, a mark where
    /// each snap holds, the handles on the ends of the selected part, and
    /// the length beside an end that is being pulled.
    fn paint_over(&mut self, ui: &egui::Ui, rect: egui::Rect, session: &Session) {
        let painter = ui.painter_at(rect);
        let outline = egui::Stroke::new(2.0, MARK_LINE);
        self.paint_marks(ui, &painter, rect, session);
        self.paint_tape(ui, &painter, rect, session);

        let preview = self.tool.preview();
        let marks: Vec<egui::Pos2> = preview
            .iter()
            .flat_map(|preview| &preview.marks)
            .filter_map(|mark| self.seen_at(*mark, rect))
            .collect();
        for at in &marks {
            // A diamond: a square on its corner, which no part of a box
            // drawn in perspective looks like.
            let corners = vec![
                *at + egui::vec2(0.0, -SNAP_MARK),
                *at + egui::vec2(SNAP_MARK, 0.0),
                *at + egui::vec2(0.0, SNAP_MARK),
                *at + egui::vec2(-SNAP_MARK, 0.0),
            ];
            painter.add(egui::Shape::convex_polygon(corners, MARK_HOT, outline));
        }

        let handles = self.handles(session, rect);
        let pulled = self.tool.pulled().map(|(_, end)| end);
        for (_, end, at) in &handles {
            let hot = pulled == Some(*end) || self.hot_handle == Some(*end);
            let (radius, fill) = if hot {
                (HANDLE_RADIUS_HOT, MARK_HOT)
            } else {
                (HANDLE_RADIUS, MARK_FILL)
            };
            painter.circle(*at, radius, fill, outline);
            painter.circle_filled(*at, 2.0, MARK_LINE);
            if hot && pulled.is_none() {
                plate(
                    ui,
                    &painter,
                    *at + egui::vec2(16.0, -30.0),
                    HANDLE_HINT,
                    rect,
                );
            }
        }

        // The plumb line under a lifted part: a light line with a dark edge,
        // which shows against the wood and against the ground alike, and a
        // dot where it meets the ground.
        let plumb = preview
            .and_then(|preview| preview.plumb)
            .and_then(|(from, to)| self.seen_at(from, rect).zip(self.seen_at(to, rect)));
        if let Some((from, foot)) = plumb {
            painter.line_segment([from, foot], egui::Stroke::new(4.0, MARK_LINE));
            painter.line_segment([from, foot], egui::Stroke::new(2.0, MARK_FILL));
            painter.circle(foot, 3.5, MARK_FILL, outline);
        }

        if let Some((at_mm, text)) = preview.and_then(|preview| preview.label.as_ref())
            && let Some(at) = self.seen_at(*at_mm, rect)
        {
            plate(ui, &painter, at + egui::vec2(16.0, -30.0), text, rect);
        }

        let compass = self.compass(rect);
        let centre = rect.left_bottom() + egui::vec2(COMPASS_INSET, -COMPASS_INSET);
        for (axis, arm) in &compass {
            painter.line_segment([centre, centre + *arm], egui::Stroke::new(4.0, MARK_LINE));
            painter.line_segment([centre, centre + *arm], egui::Stroke::new(2.0, MARK_FILL));
            // The letter stands just beyond the end of its line. An axis
            // that points at the eye has no line to speak of, and its
            // letter stands on the middle.
            let beyond = if arm.length() > 1.0 {
                arm.normalized() * COMPASS_LETTER
            } else {
                egui::Vec2::ZERO
            };
            let at = centre + *arm + beyond;
            let letter = painter.layout_no_wrap(
                axis_name(*axis).to_owned(),
                egui::FontId::proportional(13.0),
                MARK_FILL,
            );
            let corner = at - letter.size() / 2.0;
            painter.rect_filled(
                egui::Rect::from_min_size(corner, letter.size()).expand(1.0),
                2.0,
                MARK_LINE.gamma_multiply(0.6),
            );
            painter.galley(corner, letter, MARK_FILL);
        }

        #[cfg(test)]
        {
            self.handles_shown = handles
                .iter()
                .map(|(_, end, at)| (*end, [at.x, at.y]))
                .collect();
            self.snap_marks_shown = marks.iter().map(|at| [at.x, at.y]).collect();
            self.plumb_shown = plumb.map(|(from, foot)| [[from.x, from.y], [foot.x, foot.y]]);
            self.compass_shown = compass
                .iter()
                .map(|(axis, arm)| (*axis, [arm.x, arm.y]))
                .collect();
        }
    }

    /// The compass in the corner of the view: for each of the world's axes,
    /// the way it runs as the camera sees it, as a line on the screen from
    /// one middle point. "About X" and "along Y" mean nothing to someone
    /// who cannot see which way X and Y run.
    ///
    /// The lines are those of three equal lengths at the place the camera
    /// looks at, so an axis seen end on is short and one seen from the side
    /// is long, and the longest is [`COMPASS_ARM`] points.
    fn compass(&self, rect: egui::Rect) -> Vec<(Axis, egui::Vec2)> {
        let view = [f64::from(rect.width()), f64::from(rect.height())];
        let target = self.camera.target_mm;
        // Short beside the distance to the eye, so that the far end of an
        // arm is not drawn smaller than the near end to any degree that
        // shows.
        let unit = self.camera.distance_mm * 0.02;
        let Some(middle) = self.camera.project(target, view) else {
            return Vec::new();
        };
        let arms: Vec<(Axis, egui::Vec2)> = Axis::ALL
            .into_iter()
            .filter_map(|axis| {
                let mut tip = target;
                tip[place_of(axis)] += unit;
                let [across, down] = self.camera.project(tip, view)?;
                let arm = egui::vec2((across - middle[0]) as f32, (down - middle[1]) as f32);
                Some((axis, arm))
            })
            .collect();
        let longest = arms
            .iter()
            .map(|(_, arm)| arm.length())
            .fold(0.0_f32, f32::max);
        if !(longest.is_finite() && longest > 0.0) {
            return Vec::new();
        }
        arms.into_iter()
            .map(|(axis, arm)| (axis, arm * (COMPASS_ARM / longest)))
            .collect()
    }

    /// The keyboard's way to do what the pointer does: an arrow key is a
    /// short drag that way, with Shift a short drag with the other button,
    /// plus and minus are the wheel, and Home shows everything.
    fn take_keys(&mut self, ui: &egui::Ui, response: &egui::Response, view_points: [f64; 2]) {
        if response.has_focus() {
            // egui would otherwise take the arrow keys to move the focus
            // to another widget, and Escape to drop it.
            ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    response.id,
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                        tab: false,
                    },
                );
            });
        }
        // The keys move the view unless they are being typed into
        // something else, or a drag by hand is under way.
        let keys_are_ours = ui.memory(|memory| {
            memory
                .focused()
                .is_none_or(|focused| focused == response.id)
        });
        if !keys_are_ours || !self.tool.is_idle() {
            return;
        }
        let (shift, plain) = ui.input(|input| {
            let modifiers = input.modifiers;
            (
                modifiers.shift_only(),
                modifiers.is_none() || modifiers.shift_only(),
            )
        });
        if !plain {
            return;
        }
        let hold = if shift { Hold::Slide } else { Hold::Turn };
        for (key, drag) in KEY_DRAGS {
            if ui.input(|input| input.key_pressed(key)) {
                self.whole_drag(hold, drag, view_points);
            }
        }
        let pressed = |key: egui::Key| ui.input(|input| input.key_pressed(key));
        // Plus is Shift and the equals key on most keyboards, so equals
        // alone will do as well.
        if pressed(egui::Key::Plus) || pressed(egui::Key::Equals) {
            self.zoom(KEY_ZOOM);
        }
        if pressed(egui::Key::Minus) {
            self.zoom(1.0 / KEY_ZOOM);
        }
        if pressed(egui::Key::Home) {
            self.frame_all();
        }
    }

    /// Makes the scene on show the one for the project as it is now, with
    /// its selection and the part under the pointer marked. Does nothing if
    /// it already is.
    ///
    /// A scene that cannot be shown leaves the last one on show and a
    /// reason for the status line.
    ///
    /// While a tool has a change to show, the scene is the project with
    /// that change made, and the tool says which parts are marked.
    fn sync_scene(
        &mut self,
        session: &Session,
        shaper: &mut Shaper,
        joint_change: Option<&Command>,
        ghosted: Option<&BTreeSet<PartId>>,
        made: Option<&Document>,
    ) -> Result<(), AppError> {
        let preview = self.tool.preview();
        // A tool's change is the one on show while it is in hand. A value
        // typed in the joint's panel is shown otherwise, if the project
        // takes it; one it refuses shows the project as it is.
        let joint_change = joint_change.filter(|_| preview.is_none());
        let joint_document = match (joint_change, made) {
            (Some(_), Some(made)) => Some(std::borrow::Cow::Borrowed(made)),
            (Some(command), None) => session.preview(command).ok().map(std::borrow::Cow::Owned),
            (None, _) => None,
        };
        let joint_change = joint_change.filter(|_| joint_document.is_some());
        let document = preview.map_or_else(
            || {
                joint_document
                    .as_deref()
                    .unwrap_or_else(|| session.document())
            },
            |preview| &preview.document,
        );
        let wanted = Shows {
            revision: session.revision(),
            kept: shaper.kept(),
            change: preview
                .map(|preview| preview.change.command.clone())
                .or_else(|| joint_change.cloned()),
            showing: match preview {
                Some(preview) => Showing {
                    selected: preview.selected.clone(),
                    hovered: None,
                    ghosted: preview.ghosted.clone(),
                    out_of_sight: session.out_of_sight().clone(),
                    xray: self.picking.xray,
                },
                None => Showing {
                    selected: session.selection().clone(),
                    hovered: self.hovered,
                    // The array's copies, while its dialog shows them.
                    ghosted: joint_change.and(ghosted).cloned().unwrap_or_default(),
                    out_of_sight: session.out_of_sight().clone(),
                    xray: self.picking.xray,
                },
            },
            ground: Ground::for_units(document.units()),
        };
        let on_show = self
            .scene
            .as_ref()
            .is_some_and(|(shows, _)| *shows == wanted);
        if on_show || self.refused.as_ref() == Some(&wanted) {
            return Ok(());
        }
        // What the project on show comes to: the session's own for the
        // project as it is, and worked out here for a change on show.
        let worked_here;
        let derived = if wanted.change.is_some() {
            worked_here = session.derive(document);
            &worked_here
        } else {
            session.derived()
        };
        let shapes = shaper.shapes(document, derived);
        shaper.let_go(session.document(), &[session.derived(), derived]);
        let marks = joint_marks(session, document, derived, &wanted.showing.ghosted);
        let scene = match self.builder.build_with_shapes(
            document,
            &wanted.showing,
            &shapes,
            Some(wanted.ground),
        ) {
            Ok(scene) => scene,
            Err(no_shape) => {
                self.problem = Some(no_shape.to_string());
                self.refused = Some(wanted);
                return Ok(());
            }
        };
        #[cfg(test)]
        let previewed = preview.map(|preview| preview.document.clone());
        match self.hand_over(&scene) {
            Ok(()) => {
                #[cfg(test)]
                {
                    if previewed.is_some() {
                        self.previewed = previewed;
                    }
                }
                self.parts_scene = Scene {
                    items: scene
                        .items
                        .iter()
                        .filter(|item| {
                            !shapes.accessories.iter().any(|accessory| {
                                accessory.part.get() == item.id
                                    && std::sync::Arc::ptr_eq(&accessory.mesh, &item.mesh)
                            })
                        })
                        .cloned()
                        .collect(),
                    ground: None,
                };
                self.scene = Some((wanted, scene));
                self.scenes += 1;
                self.refused = None;
                self.marks = marks;
                #[cfg(test)]
                {
                    self.shapes_shown = shapes;
                }
                Ok(())
            }
            // The renderer keeps the scene it had.
            Err(error @ (RenderError::BadMesh(_) | RenderError::BadScene(_))) => {
                self.problem = Some(error.to_string());
                self.refused = Some(wanted);
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    }

    fn hand_over(&mut self, scene: &Scene) -> Result<(), RenderError> {
        #[cfg(test)]
        {
            if self.fault == Fault::BlankView {
                return Ok(());
            }
        }
        self.renderer.set_scene(scene)
    }

    /// Carries out what was asked of the camera for when the scene is
    /// ready: framing the project, and bringing a new part into view.
    fn settle_camera(&mut self, view_points: [f64; 2]) {
        let Some((_, scene)) = &self.scene else {
            return;
        };
        if std::mem::take(&mut self.frame_wanted) {
            self.camera = framing(scene);
            self.reveal = None;
            return;
        }
        let Some(part) = self.reveal else {
            return;
        };
        let Some(item) = scene.items.iter().find(|item| item.id == part.get()) else {
            // Not in the scene yet, or in a hidden layer. Wait for it.
            return;
        };
        self.reveal = None;
        let alone = Scene {
            items: vec![item.clone()],
            ground: None,
        };
        if !wholly_in_view(&self.camera, &alone, view_points) {
            let whole = framing(scene);
            self.camera = Camera {
                yaw_degrees: self.camera.yaw_degrees,
                pitch_degrees: self.camera.pitch_degrees,
                ..whole
            };
        }
    }

    /// Makes the texture on show hold the picture of the scene from the
    /// camera as it is now, at `size`. Does nothing if it already does.
    fn draw_if_changed(&mut self, size: [u32; 2], pixels_per_point: f32) -> Result<(), AppError> {
        if self.shown.as_ref().is_none_or(|shown| shown.size != size) {
            let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("kerf 3D view"),
                size: wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: kerf_render::TARGET_FORMAT,
                // Drawn into by the scene, shown by egui, and copied out
                // when a picture of it is wanted.
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            // One pixel of the texture is one pixel of the window, so the
            // nearest pixel is the right one and nothing is blurred.
            let nearest = wgpu::FilterMode::Nearest;
            let mut egui_renderer = self.gpu.renderer.write();
            let id = match self.shown.take() {
                // egui keeps the name it had for the old texture.
                Some(old) => {
                    egui_renderer.update_egui_texture_from_wgpu_texture(
                        &self.gpu.device,
                        &view,
                        nearest,
                        old.id,
                    );
                    old.id
                }
                None => egui_renderer.register_native_texture(&self.gpu.device, &view, nearest),
            };
            self.shown = Some(Shown {
                texture,
                id,
                size,
                drawn_from: None,
            });
            self.steady_frames = 0;
        } else {
            self.steady_frames = self.steady_frames.saturating_add(1);
        }

        if let Some(shown) = &mut self.shown {
            let now = Drawn {
                camera: self.camera,
                scene: self.scenes,
                line_scale: pixels_per_point,
            };
            #[cfg_attr(
                not(test),
                expect(unused_mut, reason = "only a planted fault changes it")
            )]
            let mut out_of_date = shown.drawn_from != Some(now);
            #[cfg(test)]
            {
                if self.fault == Fault::StaleTexture && shown.drawn_from.is_some() {
                    out_of_date = false;
                }
            }
            if out_of_date {
                // Lines keep their weight to the eye on a screen with more
                // pixels to the point.
                self.renderer.set_line_scale(f64::from(pixels_per_point));
                self.renderer.draw(&self.camera, &shown.texture)?;
                shown.drawn_from = Some(now);
                #[cfg(test)]
                {
                    self.draws += 1;
                }
            }
        }
        Ok(())
    }
}

/// What a test may look at.
impl Viewport {
    /// Where the view stood in the window when it was last shown, for a
    /// dialog that must leave the view in sight.
    #[must_use]
    pub const fn room(&self) -> Option<egui::Rect> {
        self.room
    }
}

#[cfg(test)]
impl Viewport {
    /// The view as it is now.
    pub fn camera(&self) -> Camera {
        self.camera
    }

    /// The state of the tool.
    pub fn tool(&self) -> &Tool {
        &self.tool
    }

    /// The project a tool last showed in place of the real one.
    pub fn previewed(&self) -> Option<&kerf_core::Document> {
        self.previewed.as_ref()
    }

    /// The handles as they were last painted: which end each pulls, and
    /// where it is, in points in the window.
    pub fn handles_shown(&self) -> &[(End, [f32; 2])] {
        &self.handles_shown
    }

    /// The marks of the snaps as they were last painted, in points in the
    /// window.
    pub fn snap_marks_shown(&self) -> &[[f32; 2]] {
        &self.snap_marks_shown
    }

    /// The plumb line under a lifted part as it was last painted: its top
    /// and its foot, in points in the window.
    pub fn plumb_shown(&self) -> Option<[[f32; 2]; 2]> {
        self.plumb_shown
    }

    /// The lines of the compass as they were last painted: for each axis,
    /// how far its line reaches from the compass's middle, in points.
    pub fn compass_shown(&self) -> &[(Axis, [f32; 2])] {
        &self.compass_shown
    }

    /// The joints' marks as they were last painted: which joint, where in
    /// the window, and the shape it was given.
    pub fn marks_shown(&self) -> &[(JointId, [f32; 2], Fit)] {
        &self.marks_shown
    }

    /// The point the tape measure had caught when it was last painted.
    pub fn caught_shown(&self) -> Option<Caught> {
        self.caught_shown
    }

    /// Whether a joint's label was painted beside its mark in the last
    /// frame.
    pub const fn mark_label_shown(&self) -> bool {
        self.mark_label_shown
    }

    /// The end whose handle the pointer is on, if it is on one.
    pub fn hot_handle(&self) -> Option<End> {
        self.hot_handle
    }

    /// The words of the joint's mark the pointer is on, if it is on one.
    pub fn hot_mark_words(&self) -> Option<&str> {
        let joint = self.hot_mark?;
        self.marks
            .iter()
            .find(|mark| mark.joint == joint)
            .map(|mark| mark.words.as_str())
    }

    /// The shapes the last scene was built with.
    pub fn shapes_shown(&self) -> &kerf_render::Shapes {
        &self.shapes_shown
    }

    /// What has been typed as a size in the middle of a drag.
    pub fn typed(&self) -> &str {
        &self.typed
    }

    /// How many times the scene has been drawn.
    pub fn draws(&self) -> u64 {
        self.draws
    }

    /// How many scenes have been built and handed to the renderer.
    pub fn scenes(&self) -> u64 {
        self.scenes
    }

    /// The scene on show.
    pub fn scene(&self) -> Option<&Scene> {
        self.scene.as_ref().map(|(_, scene)| scene)
    }

    /// The part under the pointer.
    pub fn hovered(&self) -> Option<PartId> {
        self.hovered
    }

    /// The texture on show.
    pub fn texture(&self) -> Option<&wgpu::Texture> {
        self.shown.as_ref().map(|shown| &shown.texture)
    }
}

/// The marks of the joints of `document`, which `derived` is worked out
/// from. A joint with a part in a hidden layer has none; one with a part
/// that is a ghost has one that cannot be picked.
fn joint_marks(
    session: &Session,
    document: &Document,
    derived: &Derived,
    ghosted: &BTreeSet<PartId>,
) -> Vec<JointMark> {
    let shown_as = |part: &PartId| document.layer_of(*part).map(|layer| layer.visibility);
    let name = |part: PartId| {
        document
            .part(part)
            .map_or_else(|| part.to_string(), |held| held.name.clone())
    };
    let mut marks = Vec::new();
    for joint in document.joints() {
        let Some(worked) = derived.joints.get(&joint.id) else {
            continue;
        };
        let parts = joint.meeting.parts();
        if parts.iter().any(|part| {
            session.out_of_sight().contains(part)
                || shown_as(part).is_none_or(|way| way == Visibility::Hidden)
        }) {
            continue;
        }
        let pickable = parts
            .iter()
            .all(|part| shown_as(part) == Some(Visibility::Shown) && !ghosted.contains(part));
        let (fit, first) = match &worked.state {
            JointState::DoesNotFit(why) => (
                Fit::Fails,
                Some(format!("Does not fit: {}", why.show(document))),
            ),
            JointState::Fits => match worked
                .findings
                .iter()
                .find(|finding| finding.level == Level::Warning)
            {
                Some(warning) => (
                    Fit::Warns,
                    Some(format!("Warning: {}", warning.says.show(document))),
                ),
                None => (Fit::Fits, None),
            },
        };
        let mut words = format!(
            "{}: {} and {}.",
            session.kind_name(&joint.kind),
            name(parts[0]),
            name(parts[1])
        );
        if let Some(first) = first {
            words.push(' ');
            words.push_str(&first);
        }
        marks.push(JointMark {
            joint: joint.id,
            parts,
            at_mm: point_mm(worked.at),
            fit,
            words,
            pickable,
        });
    }
    marks
}

/// Where the pointer is, counted from the top left corner of the view, and
/// whether Shift is held or the Lift switch is on. `None` if the window has not seen the pointer.
fn pointer_in(ui: &egui::Ui, rect: egui::Rect, lift: bool) -> Option<Pointer> {
    ui.input(|input| {
        let at = input.pointer.latest_pos()? - rect.min;
        Some(Pointer {
            at: [f64::from(at.x), f64::from(at.y)],
            shift: input.modifiers.shift || lift,
        })
    })
}

/// The view of an empty project: the floor round the origin.
#[must_use]
pub fn empty_view() -> Camera {
    Camera::home(EMPTY_FROM_MM, EMPTY_TO_MM)
}

/// The view that takes in everything in `scene`, or the floor round the
/// origin if nothing stands in it.
fn framing(scene: &Scene) -> Camera {
    scene
        .bounds_mm()
        .map_or_else(empty_view, |(lowest, highest)| {
            Camera::home(lowest, highest)
        })
}

/// Whether every corner of the box round what stands in `scene` is in the
/// picture.
fn wholly_in_view(camera: &Camera, scene: &Scene, view_points: [f64; 2]) -> bool {
    let Some((lowest, highest)) = scene.bounds_mm() else {
        return true;
    };
    (0..8_u8).all(|corner| {
        let pick = |axis: usize| {
            if corner >> axis & 1 == 0 {
                lowest[axis]
            } else {
                highest[axis]
            }
        };
        camera
            .project([pick(0), pick(1), pick(2)], view_points)
            .is_some_and(|[across, down]| {
                (0.0..=view_points[0]).contains(&across) && (0.0..=view_points[1]).contains(&down)
            })
    })
}

/// The camera `factor` times as far from its target, slid so that what was
/// under the pointer at `at_points` stays under it.
///
/// `Camera::zoomed` keeps the middle of the picture still. A point `o` from
/// the middle, at the target's depth, is seen `o / factor` from the middle
/// afterwards, so the view is slid back by the difference: by
/// `o * (1 - 1 / factor)`, the way `Camera::panned` counts a drag.
#[must_use]
pub fn zoomed_about(
    camera: &Camera,
    factor: f64,
    at_points: [f64; 2],
    view_points: [f64; 2],
) -> Camera {
    let zoomed = camera.zoomed(factor);
    // The zoom may have stopped at its nearest or farthest.
    let factor = zoomed.distance_mm / camera.distance_mm;
    let usable = factor.is_finite() && factor > 0.0;
    if !usable {
        return zoomed;
    }
    let from_middle = [
        at_points[0] - view_points[0] / 2.0,
        at_points[1] - view_points[1] / 2.0,
    ];
    let back = 1.0 - 1.0 / factor;
    zoomed.panned([from_middle[0] * back, from_middle[1] * back], view_points)
}

/// The size of the texture for a panel of `points` at `pixels_per_point`:
/// one pixel of texture for each pixel of screen, and no side longer than
/// `longest`. `None` if the panel has no room.
fn pixel_size(points: egui::Vec2, pixels_per_point: f32, longest: u32) -> Option<[u32; 2]> {
    let side = |points: f32| {
        let pixels = (points * pixels_per_point).round();
        // Not true of a size that is not a number.
        (pixels >= 1.0).then(|| (pixels as u32).min(longest))
    };
    Some([side(points.x)?, side(points.y)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One pixel of texture for each pixel of screen:
    ///
    /// - 400 x 300 points at 1 pixel a point: 400 x 300.
    /// - at 2 pixels a point: 800 x 600.
    /// - at 1.5: 600 x 450.
    /// - 333 x 201 points at 1.25: 416.25 x 251.25, to the nearest pixel
    ///   416 x 251.
    #[test]
    fn the_texture_has_one_pixel_for_each_pixel_of_screen() {
        let size = |x, y, scale| pixel_size(egui::vec2(x, y), scale, 8192);
        assert_eq!(size(400.0, 300.0, 1.0), Some([400, 300]));
        assert_eq!(size(400.0, 300.0, 2.0), Some([800, 600]));
        assert_eq!(size(400.0, 300.0, 1.5), Some([600, 450]));
        assert_eq!(size(333.0, 201.0, 1.25), Some([416, 251]));
    }

    /// A panel with no room gets no texture, and a panel larger than the
    /// device's longest texture gets the longest there is.
    #[test]
    fn no_room_is_no_texture_and_too_much_room_is_the_most_there_is() {
        let size = |x, y| pixel_size(egui::vec2(x, y), 1.0, 8192);
        assert_eq!(size(0.0, 300.0), None);
        assert_eq!(size(400.0, 0.0), None);
        assert_eq!(size(0.4, 300.0), None);
        assert_eq!(size(-5.0, 300.0), None);
        assert_eq!(size(f32::NAN, 300.0), None);
        assert_eq!(size(20_000.0, 300.0), Some([8192, 300]));
        assert_eq!(size(f32::INFINITY, 1e12), Some([8192, 8192]));
    }

    const VIEW: [f64; 2] = [800.0, 600.0];

    fn start() -> Camera {
        Camera {
            target_mm: [100.0, 200.0, 50.0],
            distance_mm: 2000.0,
            yaw_degrees: 60.0,
            pitch_degrees: 30.0,
            field_of_view_degrees: 35.0,
        }
    }

    /// The point of the world that is seen at `at`, at the depth of the
    /// camera's target: where the line of sight meets the plane through
    /// the target that faces the eye.
    fn seen_at(camera: &Camera, at: [f64; 2]) -> [f64; 3] {
        let eye = camera.eye_mm();
        let toward_eye = [
            eye[0] - camera.target_mm[0],
            eye[1] - camera.target_mm[1],
            eye[2] - camera.target_mm[2],
        ];
        camera
            .ray(at, VIEW)
            .expect("a line of sight")
            .meets_plane(camera.target_mm, toward_eye)
            .expect("the line of sight meets the plane")
    }

    /// Zooming with the wheel keeps what is under the pointer under it:
    /// the point of the world seen at the pointer before is seen at the
    /// same place after, to a thousandth of a pixel, and the eye is nearer
    /// by the factor.
    #[test]
    fn zooming_keeps_what_is_under_the_pointer_under_it() {
        let camera = start();
        for at in [[650.0, 120.0], [400.0, 300.0], [10.0, 590.0]] {
            for factor in [0.5, 0.8, 1.25, 3.0] {
                let under_pointer = seen_at(&camera, at);
                let after = zoomed_about(&camera, factor, at, VIEW);
                assert_eq!(after.distance_mm, 2000.0 * factor, "{at:?} x{factor}");
                assert_eq!(
                    (after.yaw_degrees, after.pitch_degrees),
                    (60.0, 30.0),
                    "zooming does not turn the view"
                );
                let seen = after
                    .project(under_pointer, VIEW)
                    .expect("the point is still in front");
                assert!(
                    (seen[0] - at[0]).abs() < 1e-3 && (seen[1] - at[1]).abs() < 1e-3,
                    "at {at:?}, x{factor}: the point moved to {seen:?}"
                );
            }
        }
        // In the middle of the picture nothing slides at all.
        let middle = zoomed_about(&camera, 0.5, [400.0, 300.0], VIEW);
        assert_eq!(middle, camera.zoomed(0.5));
    }

    /// A zoom that is stopped at its nearest slides the view only by as
    /// much as the eye really moved, and a factor that is no factor leaves
    /// the camera alone.
    #[test]
    fn a_zoom_that_is_stopped_short_slides_no_further_than_it_zoomed() {
        let camera = Camera {
            distance_mm: 10.0,
            ..start()
        };
        // Already as near as the eye may come: nothing moves.
        assert_eq!(zoomed_about(&camera, 0.5, [650.0, 120.0], VIEW), camera);
        for no_factor in [0.0, -1.0, f64::NAN] {
            assert_eq!(
                zoomed_about(&start(), no_factor, [650.0, 120.0], VIEW),
                start()
            );
        }
    }
}
