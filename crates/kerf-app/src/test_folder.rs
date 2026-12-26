// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A folder of a test's own, for the tests that write files. No test
//! writes anywhere else: not beside the project, and never in the user's
//! own folders.

use std::fs;
use std::path::{Path, PathBuf};

/// An empty folder that one test owns. It is removed when the test ends.
pub struct TestFolder(PathBuf);

impl TestFolder {
    /// A new, empty folder for the test called `test`. The name holds this
    /// process's number, so two runs of the tests do not meet.
    pub fn new(test: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("kerf-app-{}-{test}", std::process::id()));
        // Left over from a run that was killed.
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        // The system may reach its temporary folder through a link, and a
        // path that was typed is compared with one that was listed.
        Self(folder.canonicalize().unwrap())
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
