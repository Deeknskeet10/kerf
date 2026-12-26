// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Opening a project file, and writing any file in one step.
//!
//! A save must never leave half a file. So the bytes are first written
//! under another name beside the place they are to go, and only when all of
//! them are on the disk is that file moved onto the target, which the
//! system does in one step. A crash at any moment leaves the old file whole
//! or the new one whole (`docs/adr/0010-the-project-file.md`). The method
//! is the one `kerf-cli` has used since milestone 0, and this crate owns it
//! from here on.
//!
//! [`write_in_one_step`] is the whole of it, and what nearly every caller
//! wants. [`write_beside`] is its first half alone, for a command that makes
//! several files and wants all of them or none: it writes every one beside
//! its place first, and moves them only when the last is written.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use kerf_core::Document;

use crate::{ProjectError, from_text, to_text};

/// Saves `document` as the project file `path`, replacing what is there in
/// one step.
///
/// # Errors
///
/// [`ProjectError::Write`], naming the file and what the system said. The
/// file that was there before is then as it was, and nothing is left beside
/// it.
pub fn save(path: &Path, document: &Document) -> Result<(), ProjectError> {
    write_in_one_step(path, to_text(document).as_bytes())
}

/// Opens the project file `path`.
///
/// # Errors
///
/// An error that names the file: [`ProjectError::Read`] if it cannot be
/// read, [`ProjectError::NotText`] if it is not text, and
/// [`ProjectError::Unreadable`] with the line and the fault if the text is
/// not a project this Kerf can open.
pub fn load(path: &Path) -> Result<Document, ProjectError> {
    let bytes = fs::read(path).map_err(|source| ProjectError::Read {
        file: path.to_owned(),
        source,
    })?;
    let text = String::from_utf8(bytes).map_err(|_| ProjectError::NotText {
        file: path.to_owned(),
    })?;
    from_text(&text).map_err(|error| error.in_file(path))
}

/// Writes `bytes` to the file `path`, replacing what is there in one step:
/// a reader sees the old file or the new one, never half of either. For
/// the other files the tools write, such as a picture or an export.
///
/// If `path` is a link to another file, the link is replaced and the other
/// file is left as it was.
///
/// # Errors
///
/// [`ProjectError::Write`], naming the file and what the system said. The
/// file that was there before is then as it was, and nothing is left beside
/// it.
pub fn write_in_one_step(path: &Path, bytes: &[u8]) -> Result<(), ProjectError> {
    write_beside(path, bytes)?.move_into_place()
}

/// Writes `bytes` under another name beside `path`, in the same folder, and
/// leaves `path` itself as it is. [`Beside::move_into_place`] then puts the
/// bytes where they belong, and dropping the [`Beside`] takes them away
/// again.
///
/// This is [`write_in_one_step`] in two steps, for a command that writes
/// several files and must not leave some of them new and some old. It
/// writes each beside its place, and moves them only when every one is
/// written. A file that cannot be written then costs nothing: those written
/// before it are removed as they are dropped, and every file that was there
/// is as it was.
///
/// The moves themselves come one after another. If the first works and the
/// system refuses the second, the first file is new and the second is as it
/// was: nothing can take a move back.
///
/// # Errors
///
/// [`ProjectError::Write`], naming `path` and what the system said. Nothing
/// is then left beside `path`.
pub fn write_beside(path: &Path, bytes: &[u8]) -> Result<Beside, ProjectError> {
    Beside::write(path, bytes)
}

/// A file's bytes, written under another name beside the place they are to
/// go, and not yet moved there. [`write_beside`] makes one.
///
/// Dropped before [`Beside::move_into_place`] has worked, it removes what
/// it wrote. So every way a save can fail leaves no half-written file
/// behind, and leaves the file that was there as it was.
#[derive(Debug)]
#[must_use = "the bytes are not in place until `move_into_place`, and are removed again on drop"]
pub struct Beside {
    target: PathBuf,
    written_as: PathBuf,
    in_place: bool,
}

/// How many names [`Beside::write`] tries. Each after the first is taken
/// only if a file of the name before it is already there, left by a run
/// with the same process number that was killed.
const NAMES_TRIED: u32 = 16;

impl Beside {
    /// Writes `bytes` beside `target`, in the same folder, without touching
    /// `target`.
    ///
    /// The name written under starts with a dot and holds this process's
    /// number, so two runs do not meet. It is in the same folder so that
    /// moving it into place stays on one disk, where the move is one step.
    fn write(target: &Path, bytes: &[u8]) -> Result<Self, ProjectError> {
        let failed = |source| ProjectError::Write {
            file: target.to_owned(),
            source,
        };
        let Some(name) = target.file_name() else {
            return Err(failed(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the path does not end in a file name",
            )));
        };
        let mut tried = 0;
        let (written_as, mut file) = loop {
            let mut beside = OsString::from(".");
            beside.push(name);
            beside.push(format!(".kerf-{}-{tried}", std::process::id()));
            let written_as = target.with_file_name(beside);
            // `create_new` fails if the name is taken, so nothing that is
            // already there is written over or followed.
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&written_as)
            {
                Ok(file) => break (written_as, file),
                Err(taken)
                    if taken.kind() == io::ErrorKind::AlreadyExists && tried < NAMES_TRIED =>
                {
                    tried += 1;
                }
                Err(source) => return Err(failed(source)),
            }
        };
        // From here on a failure removes the file again, through `Drop`.
        let beside = Self {
            target: target.to_owned(),
            written_as,
            in_place: false,
        };
        file.write_all(bytes)
            .and_then(|()| file.sync_all())
            .map_err(failed)?;
        Ok(beside)
    }

    /// Moves what was written onto the target, replacing what is there in
    /// one step: a reader sees the old file or the new one, never half of
    /// either.
    ///
    /// # Errors
    ///
    /// [`ProjectError::Write`], naming the target and what the system said.
    /// The file that was there is then as it was, and what was written
    /// beside it is removed.
    pub fn move_into_place(mut self) -> Result<(), ProjectError> {
        fs::rename(&self.written_as, &self.target).map_err(|source| ProjectError::Write {
            file: self.target.clone(),
            source,
        })?;
        self.in_place = true;
        Ok(())
    }
}

impl Drop for Beside {
    fn drop(&mut self) {
        if !self.in_place {
            // Nothing more can be done if this fails, and the failure that
            // brought us here is the one to report.
            let _ = fs::remove_file(&self.written_as);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folder::{TestFolder, names_in};

    /// No system allows a zero byte in a file name, so this write fails on
    /// all of them, and the failure names the file.
    #[test]
    fn a_write_that_the_system_refuses_names_the_file() {
        let file = std::env::temp_dir().join("kerf-io-\0-refused.kerf");
        let error = write_in_one_step(&file, b"project").unwrap_err();
        assert!(
            matches!(&error, ProjectError::Write { file: named, .. } if *named == file),
            "{error:?}"
        );
        assert!(error.to_string().starts_with("cannot write "), "{error}");
    }

    #[test]
    fn a_path_with_no_file_name_is_refused() {
        let error = write_in_one_step(Path::new("/"), b"project").unwrap_err();
        assert_eq!(
            error.to_string(),
            "cannot write /: the path does not end in a file name"
        );
    }

    #[test]
    fn a_write_makes_the_file_whole_and_leaves_nothing_beside_it() {
        let folder = TestFolder::new("files-new");
        let file = folder.path().join("out.txt");
        write_in_one_step(&file, b"new").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"new");
        assert_eq!(names_in(folder.path()), ["out.txt"]);
    }

    #[test]
    fn a_write_replaces_the_file_and_leaves_nothing_beside_it() {
        let folder = TestFolder::new("files-replaces");
        let file = folder.path().join("out.txt");
        fs::write(&file, "old and longer than the new").unwrap();
        write_in_one_step(&file, b"new").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"new");
        assert_eq!(names_in(folder.path()), ["out.txt"]);
    }

    /// What was written and never moved into place is removed again, and
    /// the file that was there is as it was all along. Every failure after
    /// the first byte is written ends this way, through `Drop`.
    #[test]
    fn what_is_written_and_given_up_leaves_the_old_file() {
        let folder = TestFolder::new("files-given-up");
        let file = folder.path().join("out.txt");
        fs::write(&file, "old").unwrap();
        let beside = write_beside(&file, b"new").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"old");
        assert_eq!(
            names_in(folder.path()).len(),
            2,
            "the old file and the one written beside it"
        );
        drop(beside);
        assert_eq!(fs::read(&file).unwrap(), b"old");
        assert_eq!(names_in(folder.path()), ["out.txt"]);
    }

    /// A folder that holds something cannot be replaced by a file, on any
    /// system. So here the bytes are written beside the target, the move is
    /// refused, and what was written must be gone again with the target
    /// untouched.
    #[test]
    fn a_move_that_the_system_refuses_leaves_what_was_there() {
        let folder = TestFolder::new("files-refused-move");
        let target = folder.path().join("project.kerf");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("inside.txt"), "kept").unwrap();
        let error = write_in_one_step(&target, b"new").unwrap_err();
        assert!(
            matches!(&error, ProjectError::Write { file, .. } if *file == target),
            "{error:?}"
        );
        assert_eq!(names_in(folder.path()), ["project.kerf"]);
        assert_eq!(fs::read(target.join("inside.txt")).unwrap(), b"kept");
    }

    /// A run that was killed may have left the name this one would write
    /// under. That file is not ours to write over: the next name is taken.
    #[test]
    fn a_name_left_by_a_killed_run_is_stepped_over() {
        let folder = TestFolder::new("files-stepped-over");
        let file = folder.path().join("out.txt");
        fs::write(&file, "old").unwrap();
        let left = folder
            .path()
            .join(format!(".out.txt.kerf-{}-0", std::process::id()));
        fs::write(&left, "left behind").unwrap();
        write_in_one_step(&file, b"new").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"new");
        assert_eq!(fs::read(&left).unwrap(), b"left behind");
        assert_eq!(names_in(folder.path()).len(), 2);
    }

    /// The doc comment's promise: a link is replaced by the new file, and
    /// the file it pointed to keeps what it held.
    #[cfg(unix)]
    #[test]
    fn a_link_is_replaced_and_what_it_pointed_to_is_left() {
        let folder = TestFolder::new("files-link");
        let pointed_to = folder.path().join("elsewhere.txt");
        fs::write(&pointed_to, "elsewhere").unwrap();
        let link = folder.path().join("out.txt");
        std::os::unix::fs::symlink(&pointed_to, &link).unwrap();
        write_in_one_step(&link, b"new").unwrap();
        assert_eq!(fs::read(&link).unwrap(), b"new");
        assert!(
            !fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read(&pointed_to).unwrap(), b"elsewhere");
    }

    #[test]
    fn a_file_that_is_not_there_cannot_be_opened_and_is_named() {
        let folder = TestFolder::new("files-missing");
        let file = folder.path().join("missing.kerf");
        let error = load(&file).unwrap_err();
        assert!(
            matches!(&error, ProjectError::Read { file: named, .. } if *named == file),
            "{error:?}"
        );
        assert!(
            error
                .to_string()
                .starts_with(&format!("cannot open {}: ", file.display())),
            "{error}"
        );
    }

    /// 0xFF is a byte that text in UTF-8 never holds.
    #[test]
    fn a_file_that_is_not_text_is_refused_as_that() {
        let folder = TestFolder::new("files-not-text");
        let file = folder.path().join("picture.kerf");
        fs::write(&file, [b'k', b'e', b'r', b'f', 0xFF, 0xFE, 0x00]).unwrap();
        let error = load(&file).unwrap_err();
        assert!(
            matches!(&error, ProjectError::NotText { file: named } if *named == file),
            "{error:?}"
        );
        assert_eq!(
            error.to_string(),
            format!(
                "cannot open {}: it is not text, so it is not a Kerf project",
                file.display()
            )
        );
    }

    #[test]
    fn a_fault_in_a_file_names_the_file() {
        let folder = TestFolder::new("files-empty");
        let file = folder.path().join("empty.kerf");
        fs::write(&file, "").unwrap();
        let error = load(&file).unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("cannot open {}: the file is empty", file.display())
        );
    }
}
