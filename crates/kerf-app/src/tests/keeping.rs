// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Keeping the work: the copy of unsaved work when the app stops itself
//! and when every change has been undone, and a project named from the
//! folder the app was started in.

use std::path::Path;

use eframe::egui;
use kerf_io::Autosave;

use super::turning::CTRL;
use super::{Bench, Setup, copies_in, session_in};
use crate::app::{Dialog, KerfApp};
use crate::error::AppError;
use crate::test_folder::TestFolder;

/// The app stops itself when the graphics device reports an error. Nobody
/// is asked about unsaved changes on that way out, so the app writes a copy
/// at once, however lately it wrote the last, and the next start offers it.
#[test]
fn a_stop_for_a_fault_writes_a_last_copy_of_the_unsaved_work() {
    let mut bench = Bench::new("keeping-stop");
    // The first copy is written at once, and the next is not due for a
    // minute: the second part is not in it.
    bench.add("2x4");
    bench.add("1x6");
    let copies = bench.copies();
    assert_eq!(copies.len(), 1);
    let project = bench.session().document().clone();
    assert_ne!(
        kerf_io::load(&copies[0]).expect("the copy"),
        project,
        "the copy is behind the project"
    );

    super::view::ask_for_a_texture_the_device_refuses(&bench);
    bench.harness.step();
    let stopped = bench.outcome.result().expect_err("the app stops");
    assert!(matches!(stopped, AppError::Gpu(_)), "{stopped:?}");
    assert!(bench.asked_to_close(), "the window is asked to close");
    assert_eq!(bench.copies(), copies, "one copy for one run");
    assert_eq!(
        kerf_io::load(&copies[0]).expect("the copy"),
        project,
        "the last copy holds the project as it was when the app stopped"
    );

    // The window goes, and a later start is offered the work.
    let Bench {
        harness, folder, ..
    } = bench;
    drop(harness);
    let session = session_in(&folder);
    let bench = Bench::start(folder, session, Setup::default());
    assert_eq!(*bench.dialog(), Dialog::Recovery);
}

/// Undo back to the project as it was saved: nothing is unsaved, the copy
/// of the undone changes is removed, and a later start offers nothing.
#[test]
fn undoing_back_to_the_saved_project_removes_the_copy_of_unsaved_work() {
    let mut bench = Bench::with_parts("keeping-undo-to-saved", &["2x4"]);
    bench.add("1x6");
    assert!(bench.session().is_changed());
    assert_eq!(bench.copies().len(), 1);

    bench.press_with(CTRL, egui::Key::Z);
    assert!(!bench.session().is_changed());
    assert_eq!(bench.parts().len(), 1);
    assert!(
        bench.copies().is_empty(),
        "the copy holds changes that were undone"
    );

    let Bench {
        harness, folder, ..
    } = bench;
    drop(harness);
    assert!(copies_in(&folder).is_empty());
    let session = session_in(&folder);
    let bench = Bench::start(folder, session, Setup::default());
    assert_eq!(*bench.dialog(), Dialog::None, "nothing is offered");
}

/// `kerf ../../samples/workbench.kerf`, as from a terminal in this crate's
/// folder, where cargo runs the tests: the project opens, and the path the
/// app holds is from the root. The sample is only read.
#[test]
fn a_file_named_at_the_start_from_the_folder_kerf_runs_in_is_kept_from_the_root() {
    let named = Path::new("../../samples/workbench.kerf");
    assert!(named.is_relative() && named.is_file(), "the sample");
    let folder = TestFolder::new("keeping-named-from-here");
    let copies = Autosave::in_folder(folder.path().join("copies"));
    let (session, not_opened) =
        crate::open_session(Some(named), Some(copies)).expect("the app starts");
    assert_eq!(not_opened, None);
    let held = session.path().expect("the project has a file");
    assert!(held.is_absolute(), "{}", held.display());
    assert_eq!(
        std::fs::canonicalize(held).expect("the file"),
        std::fs::canonicalize(named).expect("the sample")
    );
    assert_eq!(
        KerfApp::window_title(&session),
        "workbench.kerf \u{2014} Kerf"
    );
}
