// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Why the app stopped.
//!
//! Everything that can stop the app ends up as an [`AppError`]. `main`
//! prints it as one line and exits with status 1. Nothing here panics.

use std::fmt::Display;
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::mutex::Mutex;
use eframe::egui_wgpu::WgpuError;

/// Why the app stopped.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AppError {
    /// The built-in stock data would not load.
    #[error("the stock catalogue cannot be used: {0}")]
    Catalog(#[from] kerf_catalog::CatalogError),
    /// The catalogue loaded, but the demo part's stock is not in it.
    #[error("the stock catalogue has no \"{0}\", which the demo part is cut from")]
    NoDemoStock(&'static str),
    /// The demo part's sizes do not make a board.
    #[error("the demo part cannot be made: {0}")]
    Solid(#[from] kerf_geom::SolidError),
    /// The geometry kernel gave no mesh for the demo part.
    #[error("the demo part's shape could not be worked out: {0}")]
    Kernel(#[from] kerf_geom::KernelError),
    /// The kernel gave a mesh with nothing in it.
    #[error("the demo part came out with nothing to show")]
    EmptyPart,

    /// The windowing system would not give a window.
    #[error("the window could not be opened: {0}")]
    Window(String),
    /// No graphics adapter that can draw into the window.
    #[error("no graphics adapter can draw the window: {0}")]
    NoAdapter(String),
    /// An adapter was found but would not start.
    #[error("the graphics adapter would not start: {0}")]
    NoDevice(String),
    /// No graphics backend could make a surface for the window. A machine
    /// with no usable graphics driver ends up here, before any adapter is
    /// asked for.
    #[error("no graphics driver could make a surface for the window: {0}")]
    Surface(String),
    /// The window opened without the graphics device the view is drawn on.
    #[error("the window opened without a graphics device to draw the view on")]
    NoRenderState,

    /// The graphics device went away while the window was open, as when a
    /// driver restarts.
    #[error("the graphics adapter was lost while the window was open: {0}")]
    DeviceLost(String),
    /// The graphics device reported an error that nothing was waiting for.
    #[error("the graphics adapter reported an error: {0}")]
    Gpu(String),
    /// The view could not be drawn.
    #[error("the view could not be drawn: {0}")]
    Render(#[from] kerf_render::RenderError),

    /// A picture of the window could not be written to its file.
    #[error("the picture of the window could not be saved to {}: {reason}", path.display())]
    SavePicture {
        /// The file that was asked for.
        path: PathBuf,
        /// What went wrong.
        reason: String,
    },
    /// A picture of the window was asked for and egui never handed it over.
    #[error(
        "the picture of the window for {} had not come {seconds} seconds after it was asked for",
        path.display()
    )]
    PictureNeverCame {
        /// The file the picture was for.
        path: PathBuf,
        /// How long the app waited.
        seconds: u64,
    },
    /// The window closed with a picture of it still to save.
    #[error(
        "the window closed after {frames} frames, before the picture of it could be saved to {}",
        path.display()
    )]
    PictureNotSaved {
        /// How many frames had been shown.
        frames: u64,
        /// The first file that was asked for and not written.
        path: PathBuf,
    },
}

impl AppError {
    /// The message with every line break and indent turned into one space.
    ///
    /// The catalogue's messages and the graphics library's run over several
    /// lines. On the command line an error is one line.
    #[must_use]
    pub fn one_line(&self) -> String {
        one_line(self)
    }
}

/// `message` on one line.
pub fn one_line(message: &impl Display) -> String {
    message
        .to_string()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

impl From<eframe::Error> for AppError {
    /// Sorts what the window library reports at start-up.
    fn from(error: eframe::Error) -> Self {
        match error {
            // What this app's own start-up returned comes back in a box.
            eframe::Error::AppCreation(inner) => match inner.downcast::<Self>() {
                Ok(own) => *own,
                Err(other) => Self::Window(one_line(&other)),
            },
            eframe::Error::Wgpu(
                WgpuError::RequestAdapterError(_) | WgpuError::CustomNativeAdapterSelectionError(_),
            ) => Self::NoAdapter(one_line(&error)),
            eframe::Error::Wgpu(WgpuError::RequestDeviceError(_)) => {
                Self::NoDevice(one_line(&error))
            }
            eframe::Error::Wgpu(_) => Self::Surface(one_line(&error)),
            other => Self::Window(one_line(&other)),
        }
    }
}

/// Where the running app leaves the reason it stopped, for `main` to read
/// once the window has closed.
///
/// The window library runs the app and hands nothing back when the window
/// closes, so the app and `main` each hold one of these.
#[derive(Clone, Default)]
pub struct Outcome(Arc<Mutex<Option<AppError>>>);

impl Outcome {
    /// Records why the app is stopping. The first reason is the one kept:
    /// what goes wrong afterwards usually follows from it.
    pub fn fail(&self, error: AppError) {
        self.0.lock().get_or_insert(error);
    }

    /// Whether a reason has been recorded.
    #[must_use]
    pub fn failed(&self) -> bool {
        self.0.lock().is_some()
    }

    /// `Ok` if the app ran and closed with nothing wrong.
    ///
    /// # Errors
    ///
    /// The reason the app stopped, if it recorded one.
    pub fn result(&self) -> Result<(), AppError> {
        self.0.lock().clone().map_or(Ok(()), Err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The catalogue's reader reports a fault over several lines. Printed by
    /// the app it is one line, with the words in order.
    #[test]
    fn an_error_is_printed_on_one_line() {
        let fault = kerf_catalog::Catalog::from_toml_str("schema = \n\tnot toml")
            .expect_err("this text is not a stock data file");
        assert!(
            fault.to_string().contains('\n'),
            "the test needs a message of several lines, and got: {fault}"
        );

        let line = AppError::from(fault).one_line();
        assert!(!line.contains('\n') && !line.contains('\t'), "{line:?}");
        assert!(!line.contains("  "), "{line:?}");
        assert!(
            line.starts_with(
                "the stock catalogue cannot be used: the stock data file cannot be read. "
            ),
            "{line:?}"
        );
    }

    /// An error from this app's own start-up goes into the window library
    /// in a box and must come out as itself, not as "the window could not
    /// be opened".
    #[test]
    fn the_apps_own_start_up_error_comes_back_as_itself() {
        let own = AppError::NoDemoStock("a name");
        let boxed = eframe::Error::AppCreation(Box::new(own.clone()));
        assert_eq!(AppError::from(boxed), own);
    }

    /// Anything else in that box is still an error with its message kept.
    #[test]
    fn a_strangers_start_up_error_keeps_its_message() {
        let boxed = eframe::Error::AppCreation("no such\n  thing".into());
        assert_eq!(
            AppError::from(boxed),
            AppError::Window("no such thing".to_owned())
        );
    }

    #[test]
    fn the_first_reason_for_stopping_is_the_one_kept() {
        let outcome = Outcome::default();
        assert_eq!(outcome.result(), Ok(()));
        assert!(!outcome.failed());

        outcome.fail(AppError::DeviceLost("first".to_owned()));
        outcome.clone().fail(AppError::Gpu("second".to_owned()));
        assert!(outcome.failed());
        assert_eq!(
            outcome.result(),
            Err(AppError::DeviceLost("first".to_owned()))
        );
    }
}
