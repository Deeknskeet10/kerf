// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Recovery after a Kerf that was killed, with a real second process.
//!
//! The unit tests in `src/autosave.rs` end a run by dropping its lock, as
//! the system does. This test does not take that on trust: it starts a
//! second process that keeps a copy of unsaved work, looks at what a Kerf
//! beside it is offered while that process lives, kills it, and looks
//! again.

// The helpers below are not `#[test]` functions, so clippy.toml's exemption
// for tests does not reach them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use kerf_core::{Colour, Document, Editor, Species, SpeciesId, SpeciesKind, Units};
use kerf_io::{Autosave, EXTENSION, load};

/// Set, for the second process only, to the folder its copy goes in.
const CHILD_FOLDER: &str = "KERF_IO_TEST_RECOVERY_FOLDER";

/// Where the second process says its project lives.
const PROJECT: &str = "/somewhere/bench.kerf";

/// How long the second process lives if nothing kills it, and the longest
/// the first waits for it to write its copy.
const PATIENCE: Duration = Duration::from_secs(60);

fn document() -> Document {
    Document::empty(
        Units::Millimetres,
        Species {
            id: SpeciesId::new("pine"),
            name: "Pine".to_owned(),
            kind: SpeciesKind::Softwood,
            colour: Colour::new(200, 170, 120),
        },
        "Parts",
    )
    .unwrap()
}

/// The copies in `folder`, by name: what a person would see there.
fn copies_in(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension().is_some_and(|ends| ends == EXTENSION)
                && !path.file_name().unwrap().to_string_lossy().starts_with('.')
        })
        .collect()
}

/// The second process and the folder it writes in. However the test ends,
/// the process is killed and the folder is removed.
struct Second {
    process: Child,
    folder: PathBuf,
}

impl Drop for Second {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// The second process's side of the test below. In an ordinary run the
/// folder is not set and this does nothing.
///
/// It writes a copy as the app does, and then waits to be killed, holding
/// what the app would hold while it runs.
#[test]
fn second_process_keeps_a_copy_until_it_is_killed() {
    let Some(folder) = std::env::var_os(CHILD_FOLDER) else {
        return;
    };
    let editor = Editor::new(document());
    let mut autosave = Autosave::in_folder(PathBuf::from(folder));
    assert!(autosave.is_due(true, editor.state(), Duration::ZERO));
    autosave
        .write(
            editor.document(),
            Some(Path::new(PROJECT)),
            editor.state(),
            Duration::ZERO,
        )
        .unwrap();
    // If the test that started this process is itself killed, do not stay
    // for ever.
    sleep(PATIENCE);
}

/// A Kerf is killed with unsaved work. While it lives, a Kerf beside it is
/// not offered its copy. Once it is killed, the copy is offered, with the
/// place the project lives, and it opens as the document that was copied.
#[test]
fn the_copy_of_a_kerf_that_was_killed_is_offered_and_not_before() {
    let folder =
        std::env::temp_dir().join(format!("kerf-io-recovery-{}-killed", std::process::id()));
    // Left over from a run that was killed.
    let _ = fs::remove_dir_all(&folder);
    let recovery = folder.join("recovery");

    // The second process is this test program, asked for the one test
    // above.
    let process = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "second_process_keeps_a_copy_until_it_is_killed",
            "--nocapture",
        ])
        .env(CHILD_FOLDER, &recovery)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut second = Second { process, folder };

    // A copy is moved into place whole, so once its name is there it is
    // written, and the lock was taken before it.
    let started = Instant::now();
    while copies_in(&recovery).is_empty() {
        assert!(
            second.process.try_wait().unwrap().is_none(),
            "the second process ended before it wrote a copy"
        );
        assert!(
            started.elapsed() < PATIENCE,
            "the second process wrote no copy"
        );
        sleep(Duration::from_millis(20));
    }
    let copies = copies_in(&recovery);
    assert_eq!(copies.len(), 1, "{copies:?}");

    // While it lives, its copy is its own.
    let here = Autosave::in_folder(recovery.clone());
    assert_eq!(here.left_behind().unwrap(), []);

    // Killed: no clean-up of its own runs.
    second.process.kill().unwrap();
    second.process.wait().unwrap();

    let found = here.left_behind().unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].copy, copies[0]);
    assert_eq!(found[0].project.as_deref(), Some(Path::new(PROJECT)));
    assert_eq!(load(&found[0].copy).unwrap(), document());

    // Once the user has taken it or turned it down, nothing is left.
    here.discard(&found[0]).unwrap();
    assert_eq!(here.left_behind().unwrap(), []);
    assert_eq!(fs::read_dir(&recovery).unwrap().count(), 0);
}
