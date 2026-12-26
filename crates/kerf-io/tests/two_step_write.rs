// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Writing several files so that all of them are in place or none, as a
//! caller outside this crate does it.
//!
//! `kerf-cli`'s STEP export writes two files, the export and what it should
//! hold, and must not leave a new one beside an old one. It writes each
//! with [`write_beside`] and moves them only when both are written. These
//! tests hold that use to what the doc comments promise.

// The helpers below are not `#[test]` functions, so clippy.toml's exemption
// for tests does not reach them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use kerf_io::{Beside, ProjectError, write_beside};

/// A folder of one test's own, removed when the test ends.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("kerf-io-two-step-{}-{test}", std::process::id()));
        // Left over from a run that was killed.
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// The names of everything in the folder, in order.
    fn holds(&self) -> Vec<OsString> {
        let mut names: Vec<_> = fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Every file of `files` beside its place, or the first failure, with what
/// was written before it removed again: the way a command writes several.
fn all_beside(files: &[(&Path, &[u8])]) -> Result<Vec<Beside>, ProjectError> {
    files
        .iter()
        .map(|(path, bytes)| write_beside(path, bytes))
        .collect()
}

/// Two files, one that replaces an old one and one that is new. Until the
/// moves, the old file holds what it held and the new one is not there;
/// after them both hold the new bytes and nothing is left beside them.
#[test]
fn two_files_are_written_first_and_moved_after() {
    let folder = Folder::new("both");
    let (export, expected) = (folder.file("out.step"), folder.file("out.json"));
    fs::write(&export, "the export before this one").unwrap();

    let waiting =
        all_beside(&[(&export, b"new export"), (&expected, b"new expectations")]).unwrap();
    assert_eq!(fs::read(&export).unwrap(), b"the export before this one");
    assert!(!expected.exists());
    // The old export and the two files written beside their places.
    assert_eq!(folder.holds().len(), 3, "{:?}", folder.holds());

    for beside in waiting {
        beside.move_into_place().unwrap();
    }
    assert_eq!(fs::read(&export).unwrap(), b"new export");
    assert_eq!(fs::read(&expected).unwrap(), b"new expectations");
    assert_eq!(folder.holds(), ["out.json", "out.step"]);
}

/// No system Kerf is built for allows a file name of 300 letters, so the
/// second file cannot be written. The failure names that file, the first
/// file's new bytes are removed again, and the export that was there is as
/// it was.
#[test]
fn a_second_file_that_cannot_be_written_leaves_the_first_as_it_was() {
    let folder = Folder::new("second-fails");
    let export = folder.file("out.step");
    fs::write(&export, "the export before this one").unwrap();
    let name_too_long = folder.file(&format!("{}.json", "a".repeat(300)));

    let error = all_beside(&[
        (&export, b"new export"),
        (&name_too_long, b"new expectations"),
    ])
    .unwrap_err();
    assert!(
        matches!(&error, ProjectError::Write { file, .. } if *file == name_too_long),
        "{error:?}"
    );
    assert!(error.to_string().starts_with("cannot write "), "{error}");
    assert_eq!(fs::read(&export).unwrap(), b"the export before this one");
    assert_eq!(folder.holds(), ["out.step"]);
}

/// What is written beside a file is all of it, under a name of its own in
/// the same folder, before anything is moved. A caller may read it there,
/// and giving it up removes it.
#[test]
fn what_is_written_beside_is_whole_and_is_removed_when_given_up() {
    let folder = Folder::new("whole");
    let file = folder.file("out.txt");
    fs::write(&file, "old").unwrap();

    let beside = write_beside(&file, b"new and whole").unwrap();
    let names = folder.holds();
    let others: Vec<_> = names.iter().filter(|name| *name != "out.txt").collect();
    assert_eq!(others.len(), 1, "{names:?}");
    assert_eq!(
        fs::read(folder.0.join(others[0])).unwrap(),
        b"new and whole"
    );
    assert_eq!(fs::read(&file).unwrap(), b"old");

    drop(beside);
    assert_eq!(fs::read(&file).unwrap(), b"old");
    assert_eq!(folder.holds(), ["out.txt"]);
}
