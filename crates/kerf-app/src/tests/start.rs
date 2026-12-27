// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Starting the app on a project file, as the packaged app's start checks
//! do: `kerf FILE --exit-after-frames N`.
//!
//! No window is opened here. The tests take the same steps as `main` does
//! before it opens one (`open_session`, `opened_line`), show the session in
//! the test harness, and end the run as `main` ends it (`finish`).

use super::{Bench, Setup, keep};
use crate::error::{AppError, one_line};
use crate::test_folder::TestFolder;

/// Where the repository's sample workbench is.
pub(super) fn workbench() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/workbench.kerf")
}

/// The sample workbench opens in the app as the command line opens it: 15
/// parts on show in two layers, nothing to save, and the line a run that
/// counts its frames says before it says what it showed.
#[test]
fn the_sample_workbench_opens_with_its_15_parts() {
    let folder = TestFolder::new("start-workbench");
    let copies = kerf_io::Autosave::in_folder(folder.path().join("copies"));
    let file = workbench();
    let (session, not_opened) =
        crate::open_session(Some(&file), Some(copies)).expect("the app's session");
    assert_eq!(not_opened, None);
    assert_eq!(
        crate::opened_line(Some(&file), true, &session, None).expect("the file opened"),
        Some("kerf: opened workbench.kerf, 15 parts".to_owned())
    );
    assert_eq!(
        crate::opened_line(Some(&file), false, &session, None).expect("no line"),
        None,
        "only a run that counts its frames says it"
    );
    assert_eq!(
        crate::opened_line(None, true, &session, None).expect("no line"),
        None,
        "and only one that was given a file"
    );

    let mut bench = Bench::start(folder, session, Setup::default());
    bench.harness.run();
    assert_eq!(bench.parts_on_show().len(), 15);
    assert_eq!(bench.session().document().parts().len(), 15);
    assert_eq!(bench.session().document().layers().len(), 2);
    assert!(!bench.session().is_changed());
    if let Some(path) = keep("start-the-sample-workbench", &bench.window()) {
        println!("kerf-app picture: {}", path.display());
    }
}

/// The line a counted run says counts the parts as a person would: `1 part`
/// for a project with one, and `N parts` for any other number, none
/// included.
#[test]
fn a_counted_run_says_1_part_for_one_and_parts_for_any_other_number() {
    let folder = TestFolder::new("start-one-part");
    let copies = || kerf_io::Autosave::in_folder(folder.path().join("copies"));
    let mut session = super::session_in(&folder);
    let mut said = Vec::new();
    for (name, add) in [
        ("none.kerf", None),
        ("one.kerf", Some("2x4")),
        ("two.kerf", Some("1x6")),
    ] {
        if let Some(key) = add {
            session
                .add_from_library(&kerf_core::StockId::new(key))
                .expect("a part is added");
        }
        let file = folder.path().join(name);
        session.save_as(&file).expect("the project is saved");
        let (opened, not_opened) =
            crate::open_session(Some(&file), Some(copies())).expect("the app's session");
        assert_eq!(not_opened, None);
        said.push(
            crate::opened_line(Some(&file), true, &opened, None)
                .expect("the file opened")
                .expect("a line"),
        );
    }
    assert_eq!(
        said,
        [
            "kerf: opened none.kerf, 0 parts",
            "kerf: opened one.kerf, 1 part",
            "kerf: opened two.kerf, 2 parts"
        ]
    );
}

/// A run that counts its frames and was given a file that cannot be opened
/// ends before any window with status 1 and the reader's message on one
/// line of standard error: a check that reads only the status must not
/// take an empty project for the file it named. A run that does not count
/// its frames says no line and does not fail: it opens on an empty project.
#[test]
fn a_broken_file_fails_a_run_that_counts_its_frames() {
    let folder = TestFolder::new("start-broken-file");
    let file = folder.path().join("broken.kerf");
    std::fs::write(&file, "this is not a project\n").expect("the file is written");
    let (session, not_opened) = crate::open_session(Some(&file), None).expect("the app's session");
    let why = not_opened.expect("the reader refuses the file");
    assert!(session.document().parts().is_empty());

    let failed = crate::opened_line(Some(&file), true, &session, Some(&why))
        .expect_err("a run that counts its frames fails");
    assert_eq!(failed, AppError::NotOpened(why.clone()));
    let (mut out, mut complaints) = (Vec::new(), Vec::new());
    assert_eq!(crate::finish(Err(failed), &mut out, &mut complaints), 1);
    assert!(out.is_empty(), "nothing on standard output");
    let complaint = String::from_utf8(complaints).expect("text");
    assert_eq!(complaint, format!("kerf: {}\n", one_line(&why)));
    assert_eq!(complaint.lines().count(), 1, "one line");
    assert!(complaint.contains("broken.kerf"), "{complaint}");

    assert_eq!(
        crate::opened_line(Some(&file), false, &session, Some(&why)).expect("no failure"),
        None
    );
}

/// The line about the file comes before the line about the frames, each on
/// a line of its own, and never without it: a run that showed nothing to
/// count says nothing at all.
#[test]
fn the_line_about_the_file_comes_before_the_line_about_the_frames() {
    let opened = || Some("kerf: opened workbench.kerf, 15 parts".to_owned());
    let showed = || Some("kerf: showed 3 frames".to_owned());
    assert_eq!(
        crate::both_lines(opened(), showed()).as_deref(),
        Some("kerf: opened workbench.kerf, 15 parts\nkerf: showed 3 frames")
    );
    assert_eq!(
        crate::both_lines(None, showed()).as_deref(),
        Some("kerf: showed 3 frames")
    );
    assert_eq!(crate::both_lines(opened(), None), None);

    // Printed as `main` prints it: two lines on standard output, status 0.
    let (mut out, mut complaints) = (Vec::new(), Vec::new());
    let ended = Ok(crate::both_lines(opened(), showed()));
    assert_eq!(crate::finish(ended, &mut out, &mut complaints), 0);
    assert_eq!(
        String::from_utf8(out).expect("text"),
        "kerf: opened workbench.kerf, 15 parts\nkerf: showed 3 frames\n"
    );
    assert!(complaints.is_empty());
}
