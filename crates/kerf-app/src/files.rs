// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Asking the user for a project file to open or to save to, or for a file
//! to save a list to.
//!
//! The app asks through [`FileDialog`] and does not know what answers. The
//! one answer there is today is [`InAppDialog`], a dialog drawn with egui
//! inside the app's own window. It needs no library of its own, is the
//! same on Linux, Windows and macOS, and a test can work it as a user
//! does. A dialog of the desktop's own can take its place later by
//! implementing the same three methods.

mod browser;
pub mod in_app;

use std::path::{Path, PathBuf};

use eframe::egui;

pub use browser::has_extension;
pub use in_app::InAppDialog;

/// What the user is asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// A project that exists, to open.
    Open,
    /// A place and a name to save the project under.
    Save {
        /// The name the dialog starts with, such as `Untitled.kerf`.
        name: String,
    },
    /// A place and a name to save something other than the project under,
    /// such as a list for a spreadsheet. It is never a project file.
    Export {
        /// The name the dialog starts with, such as `bench-cut-list.csv`.
        name: String,
        /// What the file's name ends with, without its dot: `csv`.
        extension: &'static str,
        /// The dialog's heading.
        heading: &'static str,
    },
}

/// How far the user has got with a dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// No dialog is open.
    Closed,
    /// The dialog is open and the user has not answered yet.
    Waiting,
    /// The user gave it up. The dialog has closed.
    Cancelled,
    /// The user chose this file. The dialog has closed. For a save, the
    /// user has already agreed to replace it if it is there.
    Chosen(PathBuf),
}

/// A dialog that asks for a project file.
pub trait FileDialog {
    /// Opens the dialog, looking in `folder` first.
    fn ask(&mut self, request: Request, folder: &Path);

    /// Draws the dialog if it is one the app draws itself, and says how far
    /// the user has got. Called once a frame.
    fn show(&mut self, ctx: &egui::Context) -> Reply;

    /// Whether the dialog is open.
    fn is_open(&self) -> bool;
}

/// The folder a dialog starts in when the project has no folder of its own
/// and none has been used yet: the user's home, or failing that the folder
/// the app was started in, or failing that the top of the disk.
#[must_use]
pub fn starting_folder() -> PathBuf {
    std::env::home_dir()
        .filter(|home| home.is_dir())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from(std::path::MAIN_SEPARATOR_STR))
}
