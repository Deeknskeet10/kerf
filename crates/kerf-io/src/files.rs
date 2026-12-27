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
//! Two things go with the bytes on a system of the Unix kind. The new file
//! has the permissions of the file it replaces, so a project kept private
//! stays private. And after the move the folder is written through to the
//! disk as well, so that the move itself outlasts a power cut. Elsewhere
//! neither is done.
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
/// On a system of the Unix kind, the new file has the permissions of the
/// file it replaces ([`write_beside`]), and the folder is written through
/// to the disk after the move ([`Beside::move_into_place`]).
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
/// # Permissions
///
/// On a system of the Unix kind, what is written has the permissions of the
/// file at `path`, if a plain file is there: who may read it, write it and
/// run it, for its owner, its group and everyone else. So a project kept
/// readable by its owner alone (mode 0600) is still that after a save, and
/// is at no moment readable by anyone else under the other name. The
/// set-user, set-group and sticky bits are not carried over, and the owner
/// and group are those of whoever saves.
///
/// Where no file is there yet, the new file gets what the system gives any
/// new file. The same holds where `path` is a link: the link is replaced,
/// as [`write_in_one_step`] says, and neither the link's own permissions
/// nor those of the file it pointed to are looked at. On other systems
/// permissions are left as the system sets them.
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
        let keep = mode_to_keep(target);
        let mut tried = 0;
        let (written_as, mut file) = loop {
            let mut beside = OsString::from(".");
            beside.push(name);
            beside.push(format!(".kerf-{}-{tried}", std::process::id()));
            let written_as = target.with_file_name(beside);
            // `create_new` fails if the name is taken, so nothing that is
            // already there is written over or followed.
            match open_new(&written_as, keep) {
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
        // The permissions come before the bytes, so that the bytes are
        // never readable by more people than the file they replace.
        set_mode(&file, keep)
            .and_then(|()| file.write_all(bytes))
            .and_then(|()| file.sync_all())
            .map_err(failed)?;
        Ok(beside)
    }

    /// Moves what was written onto the target, replacing what is there in
    /// one step: a reader sees the old file or the new one, never half of
    /// either.
    ///
    /// # After the move
    ///
    /// On a system of the Unix kind, the folder the target is in is then
    /// written through to the disk. The bytes were already written through
    /// before the move, but the move itself is a change to the folder, and
    /// on a slow disk it can still be on its way when the power goes. Then
    /// the name would hold the old file again, whole. With the folder
    /// written through, a save that was reported is still there afterwards.
    /// On other systems this step is left out.
    ///
    /// **If the folder cannot be written through, this still returns `Ok`
    /// and reports nothing.** By then the move has happened: the target is
    /// the new file, whole, and every reader sees it. The one error this
    /// function has says "cannot write", which would be false, and a caller
    /// told so would keep a document marked as not saved, or take away
    /// other files of the same export, for a file that is in place. What is
    /// not known in that case is only whether the move would outlast a
    /// power cut in the next moments, and the worst that follows is the old
    /// file, whole: what a save without this step always risked. Some
    /// folders, on network disks among others, cannot be written through at
    /// all, and a save there must not fail every time.
    ///
    /// # Errors
    ///
    /// [`ProjectError::Write`], naming the target and what the system said,
    /// if the move itself is refused. The file that was there is then as it
    /// was, and what was written beside it is removed.
    pub fn move_into_place(self) -> Result<(), ProjectError> {
        self.move_and_then(sync_folder)
    }

    /// [`Beside::move_into_place`], with what is done to the target's
    /// folder after the move given by the caller, so that a test can see it
    /// done and can make it fail.
    fn move_and_then(
        mut self,
        make_sure_of: impl FnOnce(&Path) -> io::Result<()>,
    ) -> Result<(), ProjectError> {
        fs::rename(&self.written_as, &self.target).map_err(|source| ProjectError::Write {
            file: self.target.clone(),
            source,
        })?;
        self.in_place = true;
        // Not an error: see "After the move" above.
        let _ = make_sure_of(folder_of(&self.target));
        Ok(())
    }
}

/// The folder a file is in, as a path that can be opened. A bare file name
/// has an empty parent, which names no folder: it is in the current one.
fn folder_of(file: &Path) -> &Path {
    match file.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    }
}

/// Writes a folder's own entries through to the disk: the names in it, and
/// so a move that has just put a file under one of them.
#[cfg(unix)]
fn sync_folder(folder: &Path) -> io::Result<()> {
    // The tests see which folder was asked about, whatever the system then
    // answers: not every system writes every folder through.
    #[cfg(test)]
    tests::FOLDERS_SYNCED.with(|synced| synced.borrow_mut().push(folder.to_owned()));
    fs::File::open(folder)?.sync_all()
}

/// Elsewhere a folder is not opened as a file, and nothing is done.
#[cfg(not(unix))]
const fn sync_folder(_folder: &Path) -> io::Result<()> {
    Ok(())
}

/// The permissions a file written in place of `target` is to have: those of
/// the plain file that is there now, for its owner, its group and everyone
/// else. `None` if nothing is there, or a link, or a folder: then the new
/// file gets what the system gives any new file.
#[cfg(unix)]
fn mode_to_keep(target: &Path) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt as _;

    // Not `fs::metadata`: a link is replaced, not followed.
    let found = fs::symlink_metadata(target).ok()?;
    found
        .file_type()
        .is_file()
        // The set-user, set-group and sticky bits stay behind: they were
        // given to the old bytes, not to these.
        .then(|| found.permissions().mode() & 0o777)
}

/// Elsewhere permissions are left as the system sets them.
#[cfg(not(unix))]
const fn mode_to_keep(_target: &Path) -> Option<u32> {
    None
}

/// Makes the new file `written_as`, failing if the name is taken. With
/// permissions to keep, the file is made with no more than those from its
/// first moment: the system may take some away (the process's mask), and
/// [`set_mode`] then sets them exactly.
fn open_new(written_as: &Path, keep: Option<u32>) -> io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if let Some(mode) = keep {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(mode);
    }
    #[cfg(not(unix))]
    let _ = keep;
    options.open(written_as)
}

/// Gives an open file exactly the permissions `keep`, if there are any to
/// keep.
#[cfg(unix)]
fn set_mode(file: &fs::File, keep: Option<u32>) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;

    match keep {
        Some(mode) => file.set_permissions(fs::Permissions::from_mode(mode)),
        None => Ok(()),
    }
}

/// Elsewhere permissions are left as the system sets them.
#[cfg(not(unix))]
const fn set_mode(_file: &fs::File, _keep: Option<u32>) -> io::Result<()> {
    Ok(())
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
    #[cfg(unix)]
    use std::cell::RefCell;

    use super::*;
    use crate::test_folder::{TestFolder, names_in};

    #[cfg(unix)]
    thread_local! {
        /// The folders `sync_folder` was asked to write through to the disk
        /// on this thread, in order. Each test runs on a thread of its own.
        pub(super) static FOLDERS_SYNCED: RefCell<Vec<PathBuf>> =
            const { RefCell::new(Vec::new()) };
    }

    /// The folders written through on this thread so far.
    #[cfg(unix)]
    fn folders_synced() -> Vec<PathBuf> {
        FOLDERS_SYNCED.with(|synced| synced.borrow().clone())
    }

    /// The permissions of a file, for its owner, its group and everyone
    /// else, with the set-user, set-group and sticky bits as well.
    #[cfg(unix)]
    fn mode_of(file: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt as _;
        fs::symlink_metadata(file).unwrap().permissions().mode() & 0o7777
    }

    #[cfg(unix)]
    fn set_mode_of(file: &Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(file, fs::Permissions::from_mode(mode)).unwrap();
    }

    /// After the move, the folder the file is in is written through to the
    /// disk, once: that folder and no other. Without it the move can be
    /// lost in a power cut after the save was reported. What was written
    /// and then given up moves nothing, and writes no folder through.
    #[cfg(unix)]
    #[test]
    fn a_save_writes_the_folder_through_after_the_move() {
        let folder = TestFolder::new("files-folder-synced");
        let file = folder.path().join("out.txt");
        assert_eq!(folders_synced(), Vec::<PathBuf>::new());

        drop(write_beside(&file, b"given up").unwrap());
        assert_eq!(folders_synced(), Vec::<PathBuf>::new());

        write_in_one_step(&file, b"new").unwrap();
        assert_eq!(folders_synced(), [folder.path().to_owned()]);

        // A save over the file does it again, and so does a project saved.
        write_in_one_step(&file, b"newer").unwrap();
        let inside = folder.path().join("inside");
        fs::create_dir(&inside).unwrap();
        write_in_one_step(&inside.join("deep.txt"), b"deep").unwrap();
        assert_eq!(
            folders_synced(),
            [folder.path().to_owned(), folder.path().to_owned(), inside]
        );
    }

    /// On Linux a folder that is there is written through without a fault,
    /// and one that is not there is a fault that says so. Other systems of
    /// the Unix kind are asked the same and may answer otherwise, which a
    /// save does not hold against the file it wrote.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_is_written_through_and_a_missing_one_is_a_fault() {
        let folder = TestFolder::new("files-folder-sync");
        sync_folder(folder.path()).unwrap();
        let missing = folder.path().join("not-there");
        let fault = sync_folder(&missing).unwrap_err();
        assert_eq!(fault.kind(), io::ErrorKind::NotFound);
        assert_eq!(folders_synced(), [folder.path().to_owned(), missing]);
    }

    /// The folder is written through only after the move: when it is, the
    /// target already holds the new bytes and the other name is gone. And
    /// it is the target's folder that is named.
    #[test]
    fn the_folder_is_made_sure_of_after_the_move_and_not_before() {
        let folder = TestFolder::new("files-folder-after");
        let file = folder.path().join("out.txt");
        fs::write(&file, "old").unwrap();
        let beside = write_beside(&file, b"new").unwrap();
        let mut seen = Vec::new();
        beside
            .move_and_then(|asked| {
                seen.push((
                    asked.to_owned(),
                    fs::read(&file).unwrap(),
                    names_in(folder.path()),
                ));
                Ok(())
            })
            .unwrap();
        assert_eq!(
            seen,
            [(
                folder.path().to_owned(),
                b"new".to_vec(),
                vec![OsString::from("out.txt")]
            )]
        );
    }

    /// A folder that cannot be written through does not turn a save that
    /// happened into an error that says it did not: the file is in place,
    /// whole, nothing is left beside it, and the answer is `Ok`.
    #[test]
    fn a_folder_that_cannot_be_written_through_does_not_undo_a_save() {
        let folder = TestFolder::new("files-folder-refuses");
        let file = folder.path().join("out.txt");
        fs::write(&file, "old").unwrap();
        let beside = write_beside(&file, b"new").unwrap();
        let mut asked = 0;
        let answer = beside.move_and_then(|_| {
            asked += 1;
            Err(io::Error::other("the disk would not say"))
        });
        assert!(answer.is_ok(), "{answer:?}");
        assert_eq!(asked, 1);
        assert_eq!(fs::read(&file).unwrap(), b"new");
        assert_eq!(names_in(folder.path()), ["out.txt"]);

        // A move the system refuses is still an error, and then the folder
        // is not asked about at all: nothing moved.
        let target = folder.path().join("a-folder");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("inside.txt"), "kept").unwrap();
        let beside = write_beside(&target, b"new").unwrap();
        let mut asked = 0;
        let answer = beside.move_and_then(|_| {
            asked += 1;
            Ok(())
        });
        assert!(
            matches!(answer, Err(ProjectError::Write { .. })),
            "{answer:?}"
        );
        assert_eq!(asked, 0);
        assert_eq!(names_in(folder.path()), ["a-folder", "out.txt"]);
    }

    /// A bare file name is in the current folder, which is opened as ".":
    /// its parent as a path is empty and names nothing.
    #[test]
    fn the_folder_of_a_bare_file_name_is_the_current_one() {
        assert_eq!(folder_of(Path::new("out.txt")), Path::new("."));
        assert_eq!(folder_of(Path::new("a/out.txt")), Path::new("a"));
        assert_eq!(folder_of(Path::new("/a/b/out.txt")), Path::new("/a/b"));
        assert_eq!(folder_of(Path::new("/out.txt")), Path::new("/"));
        assert_eq!(folder_of(Path::new("/")), Path::new("."));
    }

    /// A save keeps the permissions of the file it replaces. Before, the
    /// new file had what the system gives any new file, so a project kept
    /// at 0600, readable by its owner alone, became readable by everyone.
    ///
    /// Each mode here is kept as it is: one narrower than a new file
    /// usually gets (0600, 0640, and 0444, which is read-only), and one
    /// wider (0664), which the process's mask would cut down if the
    /// permissions were only asked for when the file is made.
    #[cfg(unix)]
    #[test]
    fn a_save_keeps_the_permissions_of_the_file_it_replaces() {
        let folder = TestFolder::new("files-permissions");
        let file = folder.path().join("project.kerf");
        for mode in [0o600, 0o640, 0o664, 0o444, 0o644] {
            fs::write(&file, "old").unwrap();
            set_mode_of(&file, mode);
            write_in_one_step(&file, b"new").unwrap();
            assert_eq!(fs::read(&file).unwrap(), b"new");
            assert_eq!(mode_of(&file), mode, "{mode:o}");
            fs::remove_file(&file).unwrap();
        }
        assert_eq!(names_in(folder.path()), Vec::<OsString>::new());
    }

    /// What is written beside a private file is private from its first
    /// moment, before it is moved into place: the bytes are never readable
    /// under the other name by more people than the file they replace.
    #[cfg(unix)]
    #[test]
    fn what_is_written_beside_a_private_file_is_private_too() {
        let folder = TestFolder::new("files-permissions-beside");
        let file = folder.path().join("project.kerf");
        fs::write(&file, "old").unwrap();
        set_mode_of(&file, 0o600);
        let beside = write_beside(&file, b"new").unwrap();
        assert_eq!(mode_of(&beside.written_as), 0o600);
        beside.move_into_place().unwrap();
        assert_eq!(mode_of(&file), 0o600);
    }

    /// The set-user, set-group and sticky bits were given to the old bytes
    /// and are not carried over to new ones: a file at 0750 with one of
    /// them is replaced by a file at 0750 alone.
    ///
    /// Not every system lets a test give its own file each of these bits. A
    /// Nix build refuses set-user and set-group to anything it makes, and
    /// Linux drops set-group for a group the user is not in. So each bit is
    /// tried, the rule is held for every one the system took, and at least
    /// one must have been taken, so that the test cannot pass on nothing.
    /// Linux takes the sticky bit, in a Nix build as well.
    #[cfg(unix)]
    #[test]
    fn the_special_bits_of_a_replaced_file_are_not_kept() {
        use std::os::unix::fs::PermissionsExt as _;

        let folder = TestFolder::new("files-permissions-special");
        let mut held_for = Vec::new();
        for (name, bit) in [
            ("set-user", 0o4000),
            ("set-group", 0o2000),
            ("sticky", 0o1000),
        ] {
            let file = folder.path().join(format!("{name}.txt"));
            fs::write(&file, "old").unwrap();
            let asked = bit | 0o750;
            let taken = fs::set_permissions(&file, fs::Permissions::from_mode(asked)).is_ok()
                && mode_of(&file) == asked;
            if !taken {
                continue;
            }
            write_in_one_step(&file, b"new").unwrap();
            assert_eq!(mode_of(&file), 0o750, "{name}");
            held_for.push(name);
        }
        assert!(
            !held_for.is_empty(),
            "this system took none of the special bits, so nothing was tested"
        );
    }

    /// Where no file is replaced, the new file has what the system gives
    /// any new file here, whatever that is: the same as a file made the
    /// plain way in the same folder.
    #[cfg(unix)]
    #[test]
    fn a_new_file_has_the_permissions_of_any_new_file() {
        let folder = TestFolder::new("files-permissions-new");
        let plain = folder.path().join("plain.txt");
        fs::write(&plain, "plain").unwrap();
        let file = folder.path().join("out.txt");
        write_in_one_step(&file, b"new").unwrap();
        assert_eq!(mode_of(&file), mode_of(&plain));
    }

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
        // The file pointed to is private. That is its own business: the
        // link is replaced, not followed, so the new file gets what any
        // new file gets and the other keeps what it had.
        set_mode_of(&pointed_to, 0o600);
        let plain = folder.path().join("plain.txt");
        fs::write(&plain, "plain").unwrap();
        write_in_one_step(&link, b"new").unwrap();
        assert_eq!(fs::read(&link).unwrap(), b"new");
        assert!(
            !fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read(&pointed_to).unwrap(), b"elsewhere");
        assert_eq!(mode_of(&pointed_to), 0o600);
        assert_eq!(mode_of(&link), mode_of(&plain));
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
