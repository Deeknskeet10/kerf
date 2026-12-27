// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Keeping the work: a project named from the folder the app was started
//! in.

use std::path::Path;

use kerf_io::Autosave;

use crate::app::KerfApp;
use crate::test_folder::TestFolder;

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
