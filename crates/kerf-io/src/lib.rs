// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Project files: writing, reading, saving in one step, and copies of
//! unsaved work. Exports, cut lists and stock packing come in milestone 3.
//!
//! A project is one TOML file (`docs/adr/0010-the-project-file.md`). This
//! crate owns its layout. `kerf-core` holds what a project is and has no
//! code for files: [`to_text`] writes a `kerf_core::Document` out, and
//! [`from_text`] builds one through `Document::new`, so a file that breaks
//! one of the document's rules is refused with that rule's own message.
//!
//! - [`to_text`] and [`from_text`] turn a document into the text of a file
//!   and back. The same document always gives the same bytes.
//! - [`save`] and [`load`] do the same with a file on the disk. A save is
//!   written beside the target and moved into place, so a crash leaves the
//!   old file whole. [`write_in_one_step`] does that for any bytes, and
//!   [`write_beside`] does the first half alone, for a command that writes
//!   several files and wants all of them in place or none.
//! - [`Autosave`] keeps a copy of unsaved work in the user's state folder,
//!   and finds the copies that a run which ended badly left behind.
//!
//! # The format's number
//!
//! The first line of a file is `kerf = 1`: the number of the format,
//! [`FORMAT`]. Any change to what a file holds raises the number, adds a
//! step that brings a file of the old number up to date (in `read.rs`), and
//! keeps a file of the old number under `tests/files/` with a test that
//! opens it. A file with a higher number than this Kerf knows is refused
//! with a message that says a newer Kerf wrote it.

mod autosave;
mod error;
mod files;
mod read;
mod spelling;
mod write;

#[cfg(test)]
mod test_folder;

pub use autosave::{AUTOSAVE_INTERVAL, Autosave, Recovered};
pub use error::{Fault, Place, ProjectError};
pub use files::{Beside, load, save, write_beside, write_in_one_step};
pub use read::from_text;
pub use write::to_text;

/// What the name of a project file ends in, after the dot.
pub const EXTENSION: &str = "kerf";

/// The MIME type of a project file. The desktop entry installs it, so that
/// a file manager opens a project in Kerf.
pub const MIME_TYPE: &str = "application/x-kerf";

/// The number of the file format this Kerf writes, and the newest it
/// reads. It is the value of the `kerf` key on a file's first line.
pub const FORMAT: u32 = 1;
