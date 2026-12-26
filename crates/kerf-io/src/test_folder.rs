// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A folder of a test's own, for the tests that write files.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

/// An empty folder that one test owns. It is removed when the test ends.
pub(crate) struct TestFolder(PathBuf);

impl TestFolder {
    /// A new, empty folder for the test called `test`. The name holds this
    /// process's number, so two runs of the tests do not meet.
    pub(crate) fn new(test: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("kerf-io-{}-{test}", std::process::id()));
        // Left over from a run that was killed.
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The names of everything in `folder`, in order.
pub(crate) fn names_in(folder: &Path) -> Vec<OsString> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    names
}
