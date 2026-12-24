// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The view of the part: a picture that fills its panel and turns when it
//! is dragged.
//!
//! The picture is drawn by `kerf_render::SceneRenderer` into a texture on
//! the graphics device that egui draws the window with, and egui shows that
//! texture. It is drawn again only when it would come out different: when
//! the view has been turned or the panel has changed size. A frame in which
//! neither happened shows the texture as it is.

use eframe::egui;
use eframe::egui_wgpu::RenderState;
use eframe::wgpu;
use kerf_render::{Camera, SceneRenderer};

use crate::demo_part::DemoPart;
use crate::error::AppError;
use crate::orbit::{Drag, Gesture, TurnTool};

/// What a screen reader calls the view, and how a test finds it.
pub const VIEW_LABEL: &str =
    "View of the part. Drag it or press the arrow keys to turn it. Home turns it back.";

/// An arrow key turns the view as a drag of this many pixels that way
/// would: 15 degrees, at half a degree a pixel.
pub const KEY_STEP_PIXELS: f64 = 30.0;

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
    /// The part is never handed to the renderer, so the picture is all
    /// background.
    BlankView,
    /// The pointer moves and the view does not turn.
    DeadDrag,
    /// The view turns and the picture is not drawn again.
    StaleTexture,
}

/// The texture that is on show.
struct Shown {
    texture: wgpu::Texture,
    /// The name egui knows the texture by.
    id: egui::TextureId,
    /// Width and height in pixels.
    size: [u32; 2],
    /// The camera the picture in the texture was drawn from. `None` for a
    /// texture that has not been drawn into yet.
    drawn_from: Option<Camera>,
}

/// The view of the part.
pub struct PartView {
    /// The device egui draws the window with, its queue, and egui's own
    /// renderer, which is told about the texture.
    gpu: RenderState,
    scene: SceneRenderer,
    /// The longest side of a texture the device allows, in pixels.
    longest_side: u32,
    /// The view the app opens with.
    home: Camera,
    /// The view as it is now.
    camera: Camera,
    tool: TurnTool,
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

impl PartView {
    /// A view of `part` from its home camera, drawn on `gpu`.
    ///
    /// # Errors
    ///
    /// [`AppError::Render`] if the device refuses the renderer or the
    /// part's mesh.
    pub fn new(gpu: RenderState, part: &DemoPart) -> Result<Self, AppError> {
        let mut scene = SceneRenderer::new(&gpu.device, &gpu.queue)?;
        scene.set_mesh(&part.mesh)?;
        Ok(Self {
            longest_side: gpu.device.limits().max_texture_dimension_2d,
            gpu,
            scene,
            home: part.home,
            camera: part.home,
            tool: TurnTool::Idle,
            shown: None,
            steady_frames: 0,
            #[cfg(test)]
            draws: 0,
            #[cfg(test)]
            fault: Fault::None,
        })
    }

    /// [`PartView::new`] with a fault planted.
    #[cfg(test)]
    pub fn with_fault(gpu: RenderState, part: &DemoPart, fault: Fault) -> Result<Self, AppError> {
        let mut view = Self::new(gpu, part)?;
        view.fault = fault;
        if fault == Fault::BlankView {
            // A renderer that was never handed the part.
            view.scene = SceneRenderer::new(&view.gpu.device, &view.gpu.queue)?;
        }
        Ok(view)
    }

    /// The one way the view is turned. The pointer's presses, moves and
    /// releases come through here, and so does anything that stands in for
    /// the pointer.
    pub fn gesture(&mut self, gesture: Gesture) {
        #[cfg(test)]
        {
            if self.fault == Fault::DeadDrag && matches!(gesture, Gesture::Moved(_)) {
                return;
            }
        }
        (self.tool, self.camera) = self.tool.step(self.camera, gesture);
    }

    /// A whole drag at once: the button goes down, the pointer moves by
    /// `drag`, the button comes up.
    ///
    /// This is how an arrow key and the command line's `--drag` turn the
    /// view. It makes the same three calls a drag by hand makes.
    pub fn drag(&mut self, drag: Drag) {
        for gesture in [Gesture::Pressed, Gesture::Moved(drag), Gesture::Released] {
            self.gesture(gesture);
        }
    }

    /// How many frames in a row the view has been shown at the size it has
    /// now, not counting the first at that size. Nought until it has been
    /// shown twice.
    ///
    /// These are frames that were drawn. A window the compositor is not
    /// showing is not drawn, however often the app's logic runs.
    #[must_use]
    pub fn frames_at_one_size(&self) -> u32 {
        self.steady_frames
    }

    /// Shows the view in all the room `ui` has left, and takes the
    /// pointer and the keys.
    ///
    /// # Errors
    ///
    /// [`AppError::Render`] if the picture cannot be drawn.
    pub fn show(&mut self, ui: &mut egui::Ui) -> Result<(), AppError> {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), egui::Sense::drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, VIEW_LABEL));
        // Escape comes first. egui ends a drag itself when Escape is pressed,
        // so in that frame the pointer reports the drag as over: the tool
        // has to hear "give up" before it hears "released", or it would
        // keep the turn.
        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.gesture(Gesture::Cancelled);
        }
        self.take_pointer(&response);
        self.take_keys(ui, &response);

        // A window that is minimised has no room, and nothing to draw.
        let Some(size) = pixel_size(rect.size(), ui.pixels_per_point(), self.longest_side) else {
            return Ok(());
        };
        self.draw_if_changed(size)?;
        if let Some(shown) = &self.shown {
            let all_of_it = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter()
                .image(shown.id, rect, all_of_it, egui::Color32::WHITE);
        }
        Ok(())
    }

    /// Turns what the pointer did to the view this frame into gestures.
    fn take_pointer(&mut self, response: &egui::Response) {
        if response.drag_started_by(egui::PointerButton::Primary) {
            // How far the pointer moved in the frame the button went down
            // is not counted: some of it was before the press.
            self.gesture(Gesture::Pressed);
        } else if response.dragged() {
            let moved = response.drag_delta();
            if moved != egui::Vec2::ZERO {
                self.gesture(Gesture::Moved(Drag {
                    right: f64::from(moved.x),
                    down: f64::from(moved.y),
                }));
            }
        }
        if response.drag_stopped() {
            self.gesture(Gesture::Released);
        }
    }

    /// The keyboard's way to do what the pointer does: an arrow key is a
    /// short drag that way, and Home goes back to the opening view.
    fn take_keys(&mut self, ui: &egui::Ui, response: &egui::Response) {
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
        // The keys turn the view unless they are being typed into
        // something else, or a drag by hand is under way.
        let keys_are_ours = ui.memory(|memory| {
            memory
                .focused()
                .is_none_or(|focused| focused == response.id)
        });
        if !keys_are_ours || self.tool != TurnTool::Idle {
            return;
        }
        for (key, drag) in KEY_DRAGS {
            if ui.input(|input| input.key_pressed(key)) {
                self.drag(drag);
            }
        }
        if ui.input(|input| input.key_pressed(egui::Key::Home)) {
            self.camera = self.home;
        }
    }

    /// Makes the texture on show hold the picture for the camera as it is
    /// now, at `size`. Does nothing if it already does.
    fn draw_if_changed(&mut self, size: [u32; 2]) -> Result<(), AppError> {
        if self.shown.as_ref().is_none_or(|shown| shown.size != size) {
            let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("kerf part view"),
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
            #[cfg_attr(
                not(test),
                expect(unused_mut, reason = "only a planted fault changes it")
            )]
            let mut out_of_date = shown.drawn_from != Some(self.camera);
            #[cfg(test)]
            {
                if self.fault == Fault::StaleTexture && shown.drawn_from.is_some() {
                    out_of_date = false;
                }
            }
            if out_of_date {
                self.scene.draw(&self.camera, &shown.texture)?;
                shown.drawn_from = Some(self.camera);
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
impl PartView {
    /// The view as it is now.
    pub fn camera(&self) -> Camera {
        self.camera
    }

    /// The view the app opened with.
    pub fn home(&self) -> Camera {
        self.home
    }

    /// The state of the tool that turns the view.
    pub fn tool(&self) -> TurnTool {
        self.tool
    }

    /// How many times the scene has been drawn.
    pub fn draws(&self) -> u64 {
        self.draws
    }

    /// The texture on show.
    pub fn texture(&self) -> Option<&wgpu::Texture> {
        self.shown.as_ref().map(|shown| &shown.texture)
    }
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
}
