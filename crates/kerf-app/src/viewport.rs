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
//! changes nothing in the project: a click asks for a selection as an
//! [`Action`], which the app carries out.
//!
//! A tool that shows a change before it is made builds its scene here from
//! a copy of the document with the change applied (`Showing::ghosted` marks
//! the parts still being placed), in place of the session's document in
//! [`Viewport::sync_scene`]. Handles and snap marks are drawn over the
//! picture with egui's painter, at `Camera::project` of their place, after
//! the picture is painted in [`Viewport::show`].

use std::collections::BTreeSet;

use eframe::egui;
use eframe::egui::emath::GuiRounding as _;
use eframe::egui_wgpu::RenderState;
use eframe::wgpu;
use kerf_core::{PartId, Units};
use kerf_render::{Camera, Ground, RenderError, Scene, SceneBuilder, SceneRenderer, Showing};

use crate::action::{Action, Actions};
use crate::error::AppError;
use crate::orbit::Drag;
use crate::session::{Revision, Session};
use crate::tool::{Gesture, Hold, Tool};

/// What a screen reader calls the view, and how a test finds it.
pub const VIEW_LABEL: &str = "3D view of the project. Drag to turn it, or press the arrow keys. \
                              Click a part to select it. Home shows everything.";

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

/// The ground grid for a project shown in `units`: a line every inch with
/// every twelfth stronger, a foot, or a line every 10 mm with every tenth
/// stronger, 100 mm. Not a length of any part: only where lines are drawn.
#[must_use]
pub const fn ground_for(units: Units) -> Ground {
    match units {
        Units::FractionalInches | Units::DecimalInches => Ground {
            spacing_mm: 25.4,
            major_every: 12,
        },
        Units::Millimetres => Ground {
            spacing_mm: 10.0,
            major_every: 10,
        },
    }
}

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
    showing: Showing,
    ground: Ground,
}

/// Everything a picture is drawn from, the panel's size apart.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Drawn {
    camera: Camera,
    /// Which scene, by its count.
    scene: u64,
    /// How many pixels wide a line of width one is.
    line_scale: f32,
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
    shown: Option<Shown>,
    /// How many frames in a row the view has been shown at the size it has
    /// now, not counting the first at that size.
    steady_frames: u32,
    /// How many times the scene has been drawn.
    #[cfg(test)]
    draws: u64,
    #[cfg(test)]
    fault: Fault,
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
            scenes: 0,
            refused: None,
            hovered: None,
            frame_wanted: true,
            reveal: None,
            problem: None,
            shown: None,
            steady_frames: 0,
            #[cfg(test)]
            draws: 0,
            #[cfg(test)]
            fault: Fault::None,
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
    pub fn gesture(&mut self, gesture: Gesture, view_points: [f64; 2]) {
        #[cfg(test)]
        {
            if self.fault == Fault::DeadDrag && matches!(gesture, Gesture::Moved(_)) {
                return;
            }
        }
        (self.tool, self.camera) = self.tool.step(self.camera, gesture, view_points);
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
            self.gesture(gesture, view_points);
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

    /// Why the project could not be shown as it is, if that has not been
    /// said yet.
    pub const fn take_problem(&mut self) -> Option<String> {
        self.problem.take()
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
        actions: &mut Actions,
        keys: bool,
    ) -> Result<(), AppError> {
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, VIEW_LABEL));
        // The picture is drawn pixel for pixel, so it has to start and end
        // on whole pixels. The panels round it may leave it between two on
        // a screen with a pixel and a half to the point.
        let rect = rect.round_to_pixels(ui.pixels_per_point());
        let view_points = [f64::from(rect.width()), f64::from(rect.height())];

        // The scene the pointer is tried against is the project as it is
        // now, with the mark of the last frame's pointer.
        self.sync_scene(session)?;

        // Escape comes first. egui ends a drag itself when Escape is pressed,
        // so in that frame the pointer reports the drag as over: the tool
        // has to hear "give up" before it hears "released", or it would
        // keep the turn.
        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.gesture(Gesture::Cancelled, view_points);
        }
        self.take_pointer(ui, &response, rect, actions);
        if keys {
            self.take_keys(ui, &response, view_points);
        }
        // The pointer may be over another part now.
        self.sync_scene(session)?;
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
        Ok(())
    }

    /// Turns what the pointer did to the view this frame into gestures,
    /// the part it is over, and the selection a click asks for.
    fn take_pointer(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        rect: egui::Rect,
        actions: &mut Actions,
    ) {
        let view_points = [f64::from(rect.width()), f64::from(rect.height())];
        if response.drag_started() {
            let (slide, travelled) = ui.input(|input| {
                let pointer = &input.pointer;
                let slide = pointer.button_down(egui::PointerButton::Middle)
                    || pointer.button_down(egui::PointerButton::Secondary);
                // egui holds a drag back until the pointer has gone far
                // enough to tell it from a click. How far it went by then
                // is part of the drag.
                let travelled = pointer
                    .press_origin()
                    .zip(pointer.interact_pos())
                    .map_or(egui::Vec2::ZERO, |(from, to)| to - from);
                (slide, travelled)
            });
            let hold = if slide { Hold::Slide } else { Hold::Turn };
            self.gesture(Gesture::Pressed(hold), view_points);
            self.moved(travelled, view_points);
            // The keys go to the view once it has been touched, and a
            // field that was being typed in is left.
            response.request_focus();
        } else if response.dragged() {
            self.moved(response.drag_delta(), view_points);
        }
        if response.drag_stopped() {
            self.gesture(Gesture::Released, view_points);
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

        // While a drag is under way the mark stays where it was: it would
        // only flicker as parts pass under the pointer.
        if self.tool.is_idle() {
            self.hovered = response.hover_pos().and_then(|at| self.part_at(at, rect));
        }

        if response.clicked() {
            response.request_focus();
            let adding = ui.input(|input| {
                input.modifiers.command || input.modifiers.ctrl || input.modifiers.shift
            });
            let part = response
                .interact_pointer_pos()
                .and_then(|at| self.part_at(at, rect));
            match (part, adding) {
                (Some(part), true) => actions.push(Action::Toggle(part)),
                (Some(part), false) => actions.push(Action::SelectOnly(part)),
                // A click on nothing with Ctrl or Shift held was most
                // likely a miss, and the selection is kept.
                (None, true) => {}
                (None, false) => actions.push(Action::ClearSelection),
            }
        }
    }

    fn moved(&mut self, by: egui::Vec2, view_points: [f64; 2]) {
        if by != egui::Vec2::ZERO {
            self.gesture(
                Gesture::Moved(Drag {
                    right: f64::from(by.x),
                    down: f64::from(by.y),
                }),
                view_points,
            );
        }
    }

    /// The part seen at a place in the window, if one that can be picked is
    /// there. A ghosted part is passed through, and a hidden one is not in
    /// the scene.
    fn part_at(&self, at: egui::Pos2, rect: egui::Rect) -> Option<PartId> {
        let (_, scene) = self.scene.as_ref()?;
        let at = at - rect.min;
        let ray = self.camera.ray(
            [f64::from(at.x), f64::from(at.y)],
            [f64::from(rect.width()), f64::from(rect.height())],
        )?;
        scene.pick(&ray).map(|hit| PartId::new(hit.id))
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
    fn sync_scene(&mut self, session: &Session) -> Result<(), AppError> {
        let wanted = Shows {
            revision: session.revision(),
            showing: Showing {
                selected: session.selection().clone(),
                hovered: self.hovered,
                ghosted: BTreeSet::new(),
            },
            ground: ground_for(session.document().units()),
        };
        let on_show = self
            .scene
            .as_ref()
            .is_some_and(|(shows, _)| *shows == wanted);
        if on_show || self.refused.as_ref() == Some(&wanted) {
            return Ok(());
        }
        let scene =
            match self
                .builder
                .build(session.document(), &wanted.showing, Some(wanted.ground))
            {
                Ok(scene) => scene,
                Err(no_shape) => {
                    self.problem = Some(no_shape.to_string());
                    self.refused = Some(wanted);
                    return Ok(());
                }
            };
        match self.hand_over(&scene) {
            Ok(()) => {
                self.scene = Some((wanted, scene));
                self.scenes += 1;
                self.refused = None;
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
#[cfg(test)]
impl Viewport {
    /// The view as it is now.
    pub fn camera(&self) -> Camera {
        self.camera
    }

    /// The state of the tool.
    pub fn tool(&self) -> Tool {
        self.tool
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

    /// The grid has a line every inch and a strong one every foot in the
    /// inch settings, and every 10 mm and 100 mm in millimetres.
    #[test]
    fn the_grid_follows_the_units() {
        let inch = Ground {
            spacing_mm: 25.4,
            major_every: 12,
        };
        assert_eq!(ground_for(Units::FractionalInches), inch);
        assert_eq!(ground_for(Units::DecimalInches), inch);
        assert_eq!(
            ground_for(Units::Millimetres),
            Ground {
                spacing_mm: 10.0,
                major_every: 10
            }
        );
    }
}
