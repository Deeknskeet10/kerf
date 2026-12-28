// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Asking the user for a project file to open or to save to, or for a file
//! to save a list to.
//!
//! The app asks through [`FileDialog`] and does not know what answers.
//!
//! - [`InAppDialog`] is a dialog drawn with egui inside the app's own
//!   window. It needs no library of its own, is the same on Linux, Windows
//!   and macOS, and a test can work it as a user does.
//! - On Linux, `portal::PortalDialog` asks the desktop for its own file
//!   chooser through the XDG desktop portal, and hands the request to an
//!   [`InAppDialog`] when the desktop cannot be reached (ADR 0019).
//!
//! [`Chooser`] says which the app starts with.

mod browser;
pub mod in_app;
#[cfg(target_os = "linux")]
pub mod portal;

use std::path::{Path, PathBuf};

use eframe::egui;

pub use browser::has_extension;
pub use in_app::InAppDialog;

/// Which file dialog the app asks through.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Chooser {
    /// Kerf's own, drawn in the window. The tests' dialog, and the only
    /// one on Windows and macOS.
    #[default]
    Own,
    /// The desktop's, through the XDG desktop portal on this bus, with
    /// Kerf's own behind it.
    #[cfg(target_os = "linux")]
    Desktop(portal::Reach),
}

impl Chooser {
    /// The dialog this choice names. `ctx` is woken when the desktop's
    /// chooser answers.
    #[must_use]
    pub fn dialog(self, ctx: &egui::Context) -> Box<dyn FileDialog> {
        match self {
            Self::Own => {
                // Only the desktop's dialog needs the window's context.
                let _ = ctx;
                Box::new(InAppDialog::default())
            }
            #[cfg(target_os = "linux")]
            Self::Desktop(reach) => Box::new(portal::PortalDialog::new(ctx.clone(), reach)),
        }
    }
}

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

    /// What the dialog has to tell the user in the status line, once: that
    /// the desktop's chooser is open outside the window, say, or that it
    /// could not be reached. Kerf's own dialog says all it has to say
    /// inside itself.
    fn take_news(&mut self) -> Option<News> {
        None
    }

    /// Whether every request goes to Kerf's own dialog: `Some` where the
    /// user has a choice of dialog, as the File menu's switch shows it, and
    /// `None` where Kerf's own is all there is.
    fn own_only(&self) -> Option<bool> {
        None
    }

    /// Sets the File menu's switch. A dialog with no choice ignores it.
    fn set_own_only(&mut self, own: bool) {
        let _ = own;
    }
}

/// A sentence for the status line from the file dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    not(target_os = "linux"),
    expect(dead_code, reason = "only the desktop's chooser on Linux has news")
)]
pub enum News {
    /// Something that happened.
    Said(String),
    /// Something the desktop would not do, and why.
    Refused(String),
}

/// What Kerf's own dialog shows when it opens on `request` in `folder`, for
/// a test to compare an open dialog with.
#[cfg(all(test, target_os = "linux"))]
#[must_use]
pub fn in_app_browser(request: &Request, folder: &Path) -> browser::Browser {
    browser::Browser::new(request, folder)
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
