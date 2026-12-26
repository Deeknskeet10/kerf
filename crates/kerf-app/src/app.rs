// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The app's one window: a central panel that holds the view of the part.
//!
//! The window is drawn only when something has changed. egui calls the app
//! when the pointer or a key does something, and the app asks for a frame
//! of its own accord in two cases only, both from the command line: while
//! it counts frames for `--exit-after-frames`, and while it waits to take a
//! picture of the window.

use std::sync::Arc;

use eframe::egui;
use eframe::egui::mutex::Mutex;
use eframe::wgpu;
use kerf_render::AdapterReport;

use crate::demo_part::DemoPart;
use crate::error::{AppError, one_line};
use crate::outcome::Outcome;
use crate::pictures::{PicturePlan, Pictures};
use crate::view::PartView;

/// What the command line asked of the running app.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    /// Close the window once this many frames have been shown.
    pub exit_after_frames: Option<u64>,
    /// Pictures of the window to save, and a drag to make between them.
    pub pictures: PicturePlan,
}

/// What the graphics device has reported since the app last looked. The
/// device reports on whichever thread it likes, between frames.
type DeviceReport = Arc<Mutex<Option<AppError>>>;

/// The app.
pub struct KerfApp {
    view: PartView,
    pictures: Pictures,
    exit_after_frames: Option<u64>,
    /// How many frames have been drawn.
    frames_shown: u64,
    /// The last frame counted, by egui's own number for it. egui may run
    /// the app's `ui` more than once for one frame.
    counted_frame: Option<u64>,
    /// Whether the app has asked its window to close because the command
    /// line's frames are up.
    asked_to_close: bool,
    device_report: DeviceReport,
    outcome: Outcome,
}

impl KerfApp {
    /// Sets the app up on the window `cc` describes.
    ///
    /// `outcome` is where the app leaves the reason it stopped, if it
    /// stops for a reason, and what it showed; `main` holds the other end.
    ///
    /// # Errors
    ///
    /// [`AppError::NoRenderState`] if the window has no graphics device,
    /// and [`AppError::Render`] if the device refuses the part.
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        part: &DemoPart,
        options: Options,
        outcome: Outcome,
    ) -> Result<Self, AppError> {
        let gpu = cc
            .wgpu_render_state
            .clone()
            .ok_or(AppError::NoRenderState)?;
        let device_report = listen_to_device(&gpu.device, &cc.egui_ctx);
        // The adapter the window library chose, which draws the window and
        // the view in it.
        outcome.drawn_by(AdapterReport::from(&gpu.adapter.get_info()));
        Ok(Self {
            view: PartView::new(gpu, part)?,
            pictures: Pictures::new(options.pictures),
            exit_after_frames: options.exit_after_frames,
            frames_shown: 0,
            counted_frame: None,
            asked_to_close: false,
            device_report,
            outcome,
        })
    }

    /// [`KerfApp::new`] with a fault planted in the view.
    #[cfg(test)]
    pub fn with_fault(
        cc: &eframe::CreationContext<'_>,
        part: &DemoPart,
        options: Options,
        outcome: Outcome,
        fault: crate::view::Fault,
    ) -> Result<Self, AppError> {
        let mut app = Self::new(cc, part, options, outcome)?;
        let gpu = cc
            .wgpu_render_state
            .clone()
            .ok_or(AppError::NoRenderState)?;
        app.view = PartView::with_fault(gpu, part, fault)?;
        Ok(app)
    }

    /// The view of the part.
    #[cfg(test)]
    pub fn view(&self) -> &PartView {
        &self.view
    }

    /// How many frames have been drawn.
    #[cfg(test)]
    pub fn frames_shown(&self) -> u64 {
        self.frames_shown
    }

    /// The plan for pictures of the window, for a test to meddle with.
    #[cfg(test)]
    pub fn pictures_mut(&mut self) -> &mut Pictures {
        &mut self.pictures
    }

    /// The first picture that was asked for and is not yet in its file.
    #[cfg(test)]
    pub fn unsaved_picture(&self) -> Option<&std::path::Path> {
        self.pictures.unsaved()
    }

    /// Records why the app is stopping and asks the window to close.
    /// `main` prints the reason once the window has gone.
    fn stop(&self, ctx: &egui::Context, error: AppError) {
        self.outcome.fail(error);
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// With `--exit-after-frames`: asks the window to close once that many
    /// frames have been shown and every picture that was asked for is in
    /// its file. A picture takes as long as it takes, so the window may
    /// stay open for more frames than were asked for, and never fewer.
    fn close_when_finished(&mut self, ctx: &egui::Context) {
        let Some(wanted) = self.exit_after_frames else {
            return;
        };
        if self.asked_to_close || self.frames_shown < wanted || !self.pictures.done() {
            return;
        }
        self.asked_to_close = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// If a picture of the window is still to save, that is why the app is
    /// stopping.
    fn fail_if_a_picture_is_unsaved(&self) {
        if let Some(path) = self.pictures.unsaved() {
            self.outcome.fail(AppError::PictureNotSaved {
                frames: self.frames_shown,
                path: path.to_owned(),
            });
        }
    }
}

impl eframe::App for KerfApp {
    /// Runs before each frame is drawn, and also while the window is
    /// hidden and no frame is drawn at all.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.outcome.failed() {
            // Already stopping. The window closes after this frame.
            return;
        }
        // A lost device draws nothing and says nothing more. Without this
        // the window would stay open with the last picture in it.
        if let Some(error) = self.device_report.lock().take() {
            self.stop(ctx, error);
            return;
        }
        if let Err(error) = self.pictures.advance(ctx, &mut self.view) {
            self.stop(ctx, error);
        }
        // A hidden window gets no frames, and may still be waiting for a
        // picture when its frames are up.
        self.close_when_finished(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // One panel, the whole window, with nothing round the view.
        let drawn = egui::CentralPanel::no_frame()
            .show(ui, |ui| self.view.show(ui))
            .inner;
        if let Err(error) = drawn {
            self.stop(ui.ctx(), error);
            return;
        }

        // A widget may ask for its first try at a frame to be thrown away,
        // and egui then runs this again for the same frame. Only one of
        // those reaches the window, so a frame is counted once.
        let frame = ui.ctx().cumulative_frame_nr();
        if self.counted_frame != Some(frame) {
            self.counted_frame = Some(frame);
            self.frames_shown += 1;
            self.outcome.frames_shown(self.frames_shown);
        }
        if self
            .exit_after_frames
            .is_some_and(|wanted| self.frames_shown < wanted)
        {
            // Nothing has changed, so egui would not draw again.
            ui.ctx().request_repaint();
        }
        self.close_when_finished(ui.ctx());
    }

    fn on_exit(&mut self) {
        // The last frame's own drawing may have made the device report an
        // error after `logic` last looked. This runs before the window
        // library takes the device down, so shutting down cannot set it off.
        if let Some(error) = self.device_report.lock().take() {
            self.outcome.fail(error);
        }
        // The window was closed by hand, or by the window manager.
        self.fail_if_a_picture_is_unsaved();
    }
}

/// Has the device tell the app when it is lost and when it reports an error
/// that no one was waiting for, and wakes the app to hear it.
///
/// A device has one place for each of these, and the app owns the device,
/// so they are set here and nowhere else. The graphics library's own answer
/// to an error no one waits for is to panic. Its answer to a lost device is
/// to say nothing: every call after that succeeds and draws nothing
/// (`kerf_render::SceneRenderer::draw`).
fn listen_to_device(device: &wgpu::Device, ctx: &egui::Context) -> DeviceReport {
    let report = DeviceReport::default();

    let (lost, wake) = (Arc::clone(&report), ctx.clone());
    device.set_device_lost_callback(move |reason, message| {
        let said = one_line(&message);
        let detail = match (reason, said.is_empty()) {
            (wgpu::DeviceLostReason::Destroyed, true) => "it was shut down".to_owned(),
            (_, true) => "the driver gave no reason".to_owned(),
            (_, false) => said,
        };
        lost.lock().get_or_insert(AppError::DeviceLost(detail));
        wake.request_repaint();
    });

    let (failed, wake) = (Arc::clone(&report), ctx.clone());
    device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
        failed.lock().get_or_insert(AppError::Gpu(one_line(&error)));
        wake.request_repaint();
    }));

    report
}
