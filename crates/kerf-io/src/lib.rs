// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Project files: writing, reading, saving in one step, and copies of
//! unsaved work, and in [`shop`] the cut list, the cutting layout and the
//! shopping list.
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
//! - [`export`] makes the files Kerf writes for other programs: the model
//!   as STL and 3MF, and the lists as a PDF
//!   (`docs/adr/0016-files-for-other-programs.md`).
//! - [`Autosave`] keeps a copy of unsaved work in the user's state folder,
//!   and finds the copies that a run which ended badly left behind.
//!
//! # The format's number
//!
//! The first line of a file is `kerf = 4`: the number of the format,
//! [`FORMAT`]. Any change to what a file holds raises the number, adds a
//! step that brings a file of the old number up to date (in `read.rs`), and
//! keeps a file of the old number under `tests/files/` with a test that
//! opens it. A file with a higher number than this Kerf knows is refused
//! with a message that says a newer Kerf wrote it.
//!
//! The formats so far:
//!
//! 1. Milestone 1: the settings, species, stock, layers and parts
//!    (`docs/adr/0010-the-project-file.md`).
//! 2. Milestone 2: joints, one `[[joint]]` table each, after the parts
//!    (`docs/adr/0012-joints-in-the-document.md`). Nothing that format 1
//!    holds changed, so a file of format 1 is a file of format 2 with no
//!    joints, and the step between them changes the number alone.
//! 3. Milestone 3: the saw, as two settings written always straight after
//!    `default_species` (`saw_kerf = "1/8 in"`, `allow_saw_kerf = true`),
//!    and a stock's `rough_thickness`, written after its `thickness` where
//!    it has one (`docs/adr/0010-the-project-file.md`, 2026-12-27). The
//!    step from 2 gives a file the saw a new project starts with, and its
//!    stock stays without a rough thickness.
//! 4. Milestone 3A: a part's group, `group = 1`, written straight after
//!    its `layer` and only where the part is in a group
//!    (`docs/adr/0018-groups-and-what-the-view-leaves-out.md`). A group's
//!    number is a whole number that 64 bits hold, as a part's is. A file
//!    of format 3 has no group, so the step from 3 changes the number
//!    alone, and refuses a file of an older format that holds a `group`.
//!
//! # A joint in the file
//!
//! ```toml
//! [[joint]]
//! id = 1
//! kind = "mortise-and-tenon"
//! rules = 1
//! meeting = "corner"
//! parts = [5, 1]
//! faces = ["top", "right"]
//! end = "top"
//!
//! [joint.set]
//! length = "2 1/2 in"
//! through = true
//! fingers = 5
//! side = { choice = "upper" }
//! slope = { rise = 1, run = 6 }
//! ```
//!
//! `parts` and `faces` are the joint's two members in the order its meeting
//! names them: the part that meets and then the part that receives, or one
//! and then the other. `end` is there for a corner and for nothing else.
//! `[joint.set]` is there when the joint has settings, one line each, in
//! the order the joint holds them.
//!
//! This crate does not know what any kind of joint is, and a file must
//! keep a joint of a kind its reader has never heard of. So a setting's
//! value says what it is by its form alone: text is a length, a whole
//! number is a count, `true` or `false` is a toggle, `{ choice = "…" }` is
//! one of a list of choices, and `{ rise = 1, run = 6 }` is a slope.

mod autosave;
mod error;
pub mod export;
mod files;
mod read;
pub mod shop;
mod spelling;
mod write;

#[cfg(test)]
mod test_folder;

pub use autosave::{AUTOSAVE_INTERVAL, Autosave, Recovered};
pub use error::{Fault, JointRule, Place, ProjectError};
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
pub const FORMAT: u32 = 4;
