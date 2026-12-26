// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Pictures of the app's own window, taken by the app.
//!
//! A start-up check asks on the command line for a picture of the window, a
//! drag, and a second picture. The app takes each picture by asking egui
//! for a screenshot of its own viewport: egui draws the frame once more
//! into a texture of its own and hands the pixels back. The app never looks
//! at the screen, the desktop or another window.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::error::{AppError, one_line};
use crate::orbit::Drag;
use crate::viewport::Viewport;

/// How many frames in a row the view must be shown at one size, after the
/// first at that size, before the first picture is taken.
///
/// A window may be given its size by the window manager a frame or two
/// after it opens. A picture taken sooner would show a size the user never
/// sees.
const SETTLED_FRAMES: u32 = 3;

/// How long the app waits for a picture it has asked for.
///
/// egui reads the pixels back on a thread of its own, and on a busy machine
/// that takes a good many frames. If egui cannot take the picture at all it
/// says so only in a log, and nothing ever comes; this is how the app finds
/// out.
const PATIENCE: Duration = Duration::from_secs(20);

/// What the command line asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PicturePlan {
    /// Where to save a picture of the window before the drag.
    pub before: Option<PathBuf>,
    /// The drag to make, as the pointer would.
    pub drag: Option<Drag>,
    /// Where to save a picture of the window after the drag.
    pub after: Option<PathBuf>,
}

/// How far the plan has got. Each stage waits for one thing.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Stage {
    /// Waiting for the view to keep one size.
    Settling,
    /// The first picture has been asked for and has not come yet.
    AwaitingBefore {
        /// When it was asked for.
        since: Instant,
    },
    /// Nothing is awaited: the drag is next.
    Dragging,
    /// The second picture has been asked for and has not come yet.
    AwaitingAfter {
        /// When it was asked for.
        since: Instant,
    },
    /// Everything that was asked for is done.
    Done,
}

/// Carries out a [`PicturePlan`], a step each frame.
pub struct Pictures {
    plan: PicturePlan,
    stage: Stage,
    /// egui hands a screenshot over on a thread of its own. It comes back
    /// to the app through this channel.
    arrivals: Receiver<Arc<egui::ColorImage>>,
    deliver: Sender<Arc<egui::ColorImage>>,
    /// How long to wait for a picture. [`PATIENCE`], except in a test.
    patience: Duration,
    /// A test's way to have a picture never come.
    #[cfg(test)]
    lost_in_the_post: bool,
}

impl Pictures {
    /// Ready to carry out `plan`.
    #[must_use]
    pub fn new(plan: PicturePlan) -> Self {
        let nothing_to_do = plan == PicturePlan::default();
        let (deliver, arrivals) = channel();
        Self {
            plan,
            stage: if nothing_to_do {
                Stage::Done
            } else {
                Stage::Settling
            },
            arrivals,
            deliver,
            patience: PATIENCE,
            #[cfg(test)]
            lost_in_the_post: false,
        }
    }

    /// Whether everything the plan asked for has been done.
    #[must_use]
    pub fn done(&self) -> bool {
        self.stage == Stage::Done
    }

    /// The first picture that was asked for and is not yet in its file.
    #[must_use]
    pub fn unsaved(&self) -> Option<&Path> {
        let before = matches!(self.stage, Stage::Settling | Stage::AwaitingBefore { .. });
        let after = !self.done();
        match (&self.plan.before, &self.plan.after) {
            (Some(path), _) if before => Some(path),
            (_, Some(path)) if after => Some(path),
            _ => None,
        }
    }

    /// Does whatever the plan can do now. Called before each frame is
    /// drawn, and also from time to time while the window is hidden and no
    /// frame is drawn at all.
    ///
    /// # Errors
    ///
    /// [`AppError::SavePicture`] if a picture cannot be written, and
    /// [`AppError::PictureNeverCame`] if one that was asked for has not
    /// come in the time the app allows.
    pub fn advance(&mut self, ctx: &egui::Context, view: &mut Viewport) -> Result<(), AppError> {
        loop {
            self.stage = match self.stage {
                Stage::Settling => {
                    if view.frames_at_one_size() < SETTLED_FRAMES {
                        // Nothing else is making frames come.
                        ctx.request_repaint();
                        return Ok(());
                    }
                    if self.plan.before.is_some() {
                        self.ask_for_a_picture(ctx);
                        Stage::AwaitingBefore {
                            since: Instant::now(),
                        }
                    } else {
                        Stage::Dragging
                    }
                }
                Stage::AwaitingBefore { since } => {
                    if !self.save_if_it_has_come(ctx, since, self.plan.before.as_deref())? {
                        return Ok(());
                    }
                    Stage::Dragging
                }
                Stage::Dragging => {
                    if let Some(drag) = self.plan.drag {
                        view.drag(drag);
                    }
                    if self.plan.after.is_some() {
                        // The picture is of the next frame, which shows
                        // the view as the drag left it.
                        self.ask_for_a_picture(ctx);
                        Stage::AwaitingAfter {
                            since: Instant::now(),
                        }
                    } else {
                        Stage::Done
                    }
                }
                Stage::AwaitingAfter { since } => {
                    if !self.save_if_it_has_come(ctx, since, self.plan.after.as_deref())? {
                        return Ok(());
                    }
                    Stage::Done
                }
                Stage::Done => return Ok(()),
            };
        }
    }

    /// Asks egui for a screenshot of this window's next frame. Asking also
    /// makes that frame come.
    fn ask_for_a_picture(&self, ctx: &egui::Context) {
        #[cfg(test)]
        {
            if self.lost_in_the_post {
                return;
            }
        }
        let deliver = self.deliver.clone();
        let wake = ctx.clone();
        ctx.request_screenshot(move |picture| {
            // The app may have closed by the time the picture comes.
            let _ = deliver.send(picture);
            // The picture arrives between frames. Without this the app
            // would not look for it until something else made a frame.
            wake.request_repaint();
        });
    }

    /// Saves the picture that was asked for at `since` to `path`, if it has
    /// come. Returns whether it had.
    fn save_if_it_has_come(
        &self,
        ctx: &egui::Context,
        since: Instant,
        path: Option<&Path>,
    ) -> Result<bool, AppError> {
        // A stage that waits for a picture is only entered with a file to
        // save it to.
        let Some(path) = path else {
            return Ok(true);
        };
        if let Ok(picture) = self.arrivals.try_recv() {
            save_picture(path, &picture)?;
            return Ok(true);
        }
        let waited = since.elapsed();
        if waited >= self.patience {
            return Err(AppError::PictureNeverCame {
                path: path.to_owned(),
                seconds: self.patience.as_secs(),
            });
        }
        // The picture wakes the app when it comes. If it never does, this
        // wakes the app to say so.
        ctx.request_repaint_after(self.patience - waited);
        Ok(false)
    }
}

/// What a test may change.
#[cfg(test)]
impl Pictures {
    /// Has every picture asked for from now on never come, and the app
    /// wait this long for it.
    pub fn lose_pictures_and_wait(&mut self, patience: Duration) {
        self.lost_in_the_post = true;
        self.patience = patience;
    }
}

/// Writes a screenshot to `path` as a PNG file.
fn save_picture(path: &Path, picture: &egui::ColorImage) -> Result<(), AppError> {
    let rgb: Vec<u8> = picture
        .pixels()
        .iter()
        .flat_map(|pixel| [pixel.r(), pixel.g(), pixel.b()])
        .collect();
    save_png(path, picture.resolution(), &rgb)
}

/// Writes `rgb`, three bytes a pixel in rows from the top, to `path` as a
/// PNG file. A window has nothing behind it to show through, so the file
/// has no alpha.
///
/// # Errors
///
/// [`AppError::SavePicture`] if the picture has no pixels, `rgb` is not
/// `width x height x 3` bytes, or the file cannot be written.
pub fn save_png(path: &Path, size: [usize; 2], rgb: &[u8]) -> Result<(), AppError> {
    let failed = |reason: String| AppError::SavePicture {
        path: path.to_owned(),
        reason,
    };
    let [width, height] = size;
    let (Ok(png_width), Ok(png_height)) = (u32::try_from(width), u32::try_from(height)) else {
        return Err(failed(format!(
            "{width} x {height} pixels is more than a PNG file holds"
        )));
    };
    let bytes = width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(3));
    if rgb.is_empty() || Some(rgb.len()) != bytes {
        return Err(failed(format!(
            "a picture of {width} x {height} pixels came as {} bytes",
            rgb.len()
        )));
    }

    // The file is put together in memory and written in one go, so a full
    // disk is reported and not lost in a buffer that is flushed too late.
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, png_width, png_height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| {
            writer.write_image_data(rgb)?;
            writer.finish()
        })
        .map_err(|error| failed(one_line(&error)))?;
    std::fs::write(path, file).map_err(|error| failed(one_line(&error)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(before: bool, drag: bool, after: bool) -> PicturePlan {
        PicturePlan {
            before: before.then(|| PathBuf::from("before.png")),
            drag: drag.then_some(Drag {
                right: 60.0,
                down: 20.0,
            }),
            after: after.then(|| PathBuf::from("after.png")),
        }
    }

    /// With nothing asked for there is nothing to wait for, and with
    /// anything asked for the first unsaved picture is named.
    #[test]
    fn a_new_plan_knows_which_picture_is_still_to_save() {
        let unsaved = |before, drag, after| {
            Pictures::new(plan(before, drag, after))
                .unsaved()
                .map(Path::to_owned)
        };
        assert_eq!(unsaved(false, false, false), None);
        assert_eq!(unsaved(false, true, false), None);
        assert_eq!(unsaved(true, false, false), Some("before.png".into()));
        assert_eq!(unsaved(true, true, true), Some("before.png".into()));
        assert_eq!(unsaved(false, true, true), Some("after.png".into()));

        assert_eq!(
            Pictures::new(plan(false, false, false)).stage,
            Stage::Done,
            "an empty plan must not keep the app drawing frames"
        );
    }

    /// The picture that is still to save, at each stage of a full plan.
    #[test]
    fn each_stage_names_the_picture_it_is_waiting_for() {
        let mut pictures = Pictures::new(plan(true, true, true));
        let mut at = |stage| {
            pictures.stage = stage;
            pictures.unsaved().map(Path::to_owned)
        };
        let since = Instant::now();
        assert_eq!(
            at(Stage::AwaitingBefore { since }),
            Some("before.png".into())
        );
        assert_eq!(at(Stage::Dragging), Some("after.png".into()));
        assert_eq!(at(Stage::AwaitingAfter { since }), Some("after.png".into()));
        assert_eq!(at(Stage::Done), None);
    }

    /// A picture of three pixels by two, written and read back: the same
    /// size and the same eighteen bytes.
    #[test]
    fn a_saved_picture_reads_back_as_it_was() {
        let rgb: Vec<u8> = (0..18).map(|byte| byte * 10).collect();
        let path =
            std::env::temp_dir().join(format!("kerf-app-save-png-{}.png", std::process::id()));
        save_png(&path, [3, 2], &rgb).expect("the temporary folder can be written to");

        let file = std::io::BufReader::new(std::fs::File::open(&path).expect("the file exists"));
        let mut reader = png::Decoder::new(file).read_info().expect("a PNG file");
        let mut read = vec![0; reader.output_buffer_size().expect("a small picture")];
        let info = reader.next_frame(&mut read).expect("one picture");
        std::fs::remove_file(&path).expect("the file can be removed");

        assert_eq!((info.width, info.height), (3, 2));
        assert_eq!(info.color_type, png::ColorType::Rgb);
        assert_eq!(read, rgb);
    }

    /// A folder that does not exist, and bytes that do not make the
    /// picture: each is an error that names the file, on one line.
    #[test]
    fn a_picture_that_cannot_be_saved_is_an_error_that_names_the_file() {
        let nowhere = std::env::temp_dir()
            .join(format!("kerf-app-no-such-folder-{}", std::process::id()))
            .join("picture.png");
        for (size, bytes) in [
            ([1, 1], vec![1, 2, 3]),
            ([2, 2], vec![0; 5]),
            ([0, 0], vec![]),
        ] {
            let error = save_png(&nowhere, size, &bytes).expect_err("this cannot be saved");
            assert!(
                matches!(&error, AppError::SavePicture { path, .. } if *path == nowhere),
                "{error:?}"
            );
            let line = error.one_line();
            assert!(
                line.contains("picture.png") && !line.contains('\n'),
                "{line}"
            );
        }
    }
}
