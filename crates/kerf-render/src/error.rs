// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Why a picture could not be drawn.

use std::fmt::Display;

/// What the graphics library said, on one line.
///
/// Its messages come with line breaks and indents ("Validation Error",
/// "Caused by:", and so on). An error is shown in a status line or printed
/// as one line by the command-line program, so the breaks become spaces.
pub(crate) fn one_line(message: &impl Display) -> String {
    message
        .to_string()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Why a picture could not be drawn.
///
/// Every failure of the graphics adapter ends up here, so the app and the
/// command-line program can show it. Nothing in this crate panics on a
/// machine without a usable adapter.
///
/// The messages from the graphics library are kept as text. That keeps its
/// types out of this crate's interface, which `kerf-cli` uses without naming
/// a GPU crate.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RenderError {
    /// The machine offers no graphics adapter that this crate may use.
    #[error("no graphics adapter is available to draw with: {0}")]
    NoAdapter(String),
    /// An adapter was found but would not start.
    #[error("the graphics adapter \"{adapter}\" would not start: {message}")]
    NoDevice {
        /// The adapter's name.
        adapter: String,
        /// What the graphics library said.
        message: String,
    },
    /// The picture has no pixels, or more than the adapter can hold.
    #[error(
        "a picture of {width} x {height} pixels cannot be drawn: \
         each side must be from 1 to {largest} pixels"
    )]
    BadSize {
        /// The width that was asked for.
        width: u32,
        /// The height that was asked for.
        height: u32,
        /// The longest side the adapter allows.
        largest: u32,
    },
    /// The solid's mesh cannot be drawn as it is.
    #[error("the solid cannot be drawn: {0}")]
    BadMesh(String),
    /// The camera's numbers give no picture.
    #[error("the camera cannot be used: {0}")]
    BadCamera(String),
    /// The texture that was handed over cannot be drawn into.
    #[error("the texture to draw into cannot be used: {0}")]
    BadTarget(String),
    /// The adapter reported an error while drawing.
    #[error("the graphics adapter reported an error while {doing}: {message}")]
    Gpu {
        /// What was being done, to finish the sentence "an error while ...".
        doing: &'static str,
        /// What the graphics library said.
        message: String,
    },
    /// The picture was drawn but could not be brought back from the adapter.
    #[error("the picture could not be read back from the graphics adapter: {0}")]
    ReadBack(String),
}
