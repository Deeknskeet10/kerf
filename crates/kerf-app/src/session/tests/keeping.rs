// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where a project lives on the disk, and how the copy of unsaved work
//! keeps in step with it.
//!
//! No test here writes outside its own folder. A test that names a file
//! from the folder the tests run in either only reads it, or names its own
//! folder that way.

use std::path::{Path, PathBuf};

use super::*;

/// The copies of unsaved work under a test's folder.
fn copy_files(folder: &TestFolder) -> Vec<PathBuf> {
    fs::read_dir(folder.path().join("copies")).map_or_else(
        |_| Vec::new(),
        |entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|ext| ext == "kerf"))
                .collect()
        },
    )
}

/// The one copy under a test's folder, read as a project.
fn the_copy(folder: &TestFolder) -> Document {
    let copies = copy_files(folder);
    assert_eq!(copies.len(), 1, "{copies:?}");
    kerf_io::load(&copies[0]).expect("the copy reads as a project")
}

/// `kerf bench.kerf` in a terminal names the file from the folder the
/// terminal is in. The session keeps it from the root, and so does the note
/// in the copy of unsaved work: a later run, started in some other folder,
/// then saves the recovered work where the project lives and nowhere else.
///
/// Cargo runs a crate's tests in the crate's folder, and the samples are
/// two folders up from there. The sample is only read.
#[test]
fn a_project_named_from_the_folder_kerf_runs_in_is_kept_from_the_root() {
    let named = Path::new("../../samples/workbench.kerf");
    assert!(named.is_relative());
    let here = std::env::current_dir().expect("the tests run in a folder");
    let by_hand = here.join(named);
    assert!(
        by_hand.is_file(),
        "the sample is two folders up from where the tests run: {}",
        by_hand.display()
    );

    let folder = TestFolder::new("session-named-from-here");
    let mut session = session_in(&folder);
    session
        .open(named)
        .expect("the sample opens by a name from this folder");
    let held = session.path().expect("the project has a file").to_owned();
    assert!(
        held.is_absolute(),
        "the session holds {}, which is good only in the folder this run started in",
        held.display()
    );
    // Both ways of naming it lead to one file on the disk.
    assert_eq!(
        fs::canonicalize(&held).expect("the file the session holds"),
        fs::canonicalize(&by_hand).expect("the sample")
    );
    assert_eq!(session.name(), "workbench.kerf");
    // Open and Save As start in the project's folder, which must be one
    // that can be listed. The folder of `bench.kerf` alone is no folder.
    let its_folder = held.parent().expect("a file is in a folder");
    assert!(
        fs::read_dir(its_folder).is_ok(),
        "{} cannot be listed",
        its_folder.display()
    );

    // The copy notes where the project lives, as the session holds it.
    add(&mut session, "2x4");
    assert!(
        session
            .autosave_if_due(Duration::from_secs(1))
            .expect("the copy is written")
    );
    drop(session);
    let later = session_in(&folder);
    let copies = later.left_behind().expect("the folder is listed");
    assert_eq!(copies.len(), 1);
    assert_eq!(copies[0].project.as_deref(), Some(held.as_path()));

    // Nothing is looked up: a name that leads nowhere is still from the
    // root, and one that already is stays as it was.
    let nowhere = from_the_root(Path::new("no such folder/bench.kerf")).expect("a path");
    assert_eq!(nowhere, here.join("no such folder").join("bench.kerf"));
    assert_eq!(
        from_the_root(&by_hand).expect("a path"),
        std::path::absolute(&by_hand).expect("a path")
    );
    assert!(from_the_root(Path::new("")).is_err(), "no name is no file");
}

/// A name for `target` that starts from the folder the tests run in and
/// not from the root: as many steps up as that folder is deep, and then
/// down to the target.
#[cfg(unix)]
fn named_from_here(target: &Path) -> PathBuf {
    use std::path::Component;

    let is_a_name = |part: &Component<'_>| matches!(part, Component::Normal(_));
    let here = std::env::current_dir().expect("the tests run in a folder");
    let mut named = PathBuf::new();
    for _ in here.components().filter(is_a_name) {
        named.push("..");
    }
    named.extend(target.components().filter(is_a_name));
    named
}

/// Save As with a name from the folder the app runs in: the file is
/// written there, and the session keeps its path from the root.
///
/// The name leads to the test's own folder. On Windows that folder may be
/// on another drive than the one the tests run on, which no such name
/// reaches, so the test is for Linux and macOS.
#[cfg(unix)]
#[test]
fn a_project_saved_under_a_name_from_the_folder_kerf_runs_in_is_kept_from_the_root() {
    let folder = TestFolder::new("session-saved-from-here");
    let file = folder.path().join("shelf.kerf");
    let named = named_from_here(&file);
    assert!(named.is_relative(), "{}", named.display());

    let mut session = session_in(&folder);
    add(&mut session, "2x4");
    session
        .save_as(&named)
        .expect("saved under a name from this folder");
    assert!(file.is_file(), "the file is where the name leads");
    let held = session.path().expect("the project has a file").to_owned();
    assert!(held.is_absolute(), "the session holds {}", held.display());
    assert_eq!(
        fs::canonicalize(&held).expect("the file the session holds"),
        file
    );
    assert_eq!(session.name(), "shelf.kerf");

    // Save goes to the same file.
    add(&mut session, "1x6");
    session.save().expect("saved again");
    assert_eq!(&kerf_io::load(&file).expect("the file"), session.document());
}

/// A copy written by a Kerf from before paths were kept from the root may
/// name its project from a folder it does not say. Opened, such a project
/// has no file: Save asks where it goes, and does not write to a file of
/// that name in whatever folder this run started in.
#[test]
fn a_copy_that_names_its_project_from_an_unknown_folder_opens_with_no_file() {
    let folder = TestFolder::new("session-copy-named-from-nowhere");
    let lost = {
        let mut session = session_in(&folder);
        add(&mut session, "2x4");
        session
            .save_as(&folder.path().join("bench.kerf"))
            .expect("saved once");
        add(&mut session, "1x6");
        assert!(
            session
                .autosave_if_due(Duration::from_secs(1))
                .expect("the copy is written")
        );
        session.document().clone()
    };

    // The note, rewritten as the earlier Kerf wrote it for `kerf bench.kerf`.
    let copy = copy_files(&folder).pop().expect("one copy");
    let text = fs::read_to_string(&copy).expect("the copy");
    let noted = text
        .lines()
        .find(|line| line.starts_with("# project = "))
        .expect("the copy notes where the project lives")
        .to_owned();
    fs::write(
        &copy,
        text.replacen(&noted, "# project = \"bench.kerf\"", 1),
    )
    .expect("the test's folder");

    let mut session = session_in(&folder);
    let copies = session.left_behind().expect("the folder is listed");
    assert_eq!(copies.len(), 1);
    assert_eq!(copies[0].project.as_deref(), Some(Path::new("bench.kerf")));
    session.open_recovered(&copies[0]).expect("the copy opens");
    assert_eq!(session.document(), &lost);
    assert!(session.is_changed());
    assert_eq!(
        session.path(),
        None,
        "a name from an unknown folder is no place to save to"
    );
    assert_eq!(session.name(), "Untitled");
}

/// Undoing back to the saved project leaves nothing unsaved, and the copy
/// of the undone changes goes: the next start is offered nothing. Work done
/// again afterwards is copied when the next copy is due.
///
/// By hand: the first copy is written at 1 s. The change is undone and the
/// copy removed at 2 s. Done again at 3 s, the next copy is due a minute
/// after the last, at 61 s, which is 58 s away.
#[test]
fn undoing_back_to_what_was_saved_removes_the_copy_of_the_undone_changes() {
    let folder = TestFolder::new("session-undo-to-saved");
    let at = Duration::from_secs;
    let mut session = session_in(&folder);
    add(&mut session, "2x4");
    session
        .save_as(&folder.path().join("bench.kerf"))
        .expect("saved");
    assert!(copy_files(&folder).is_empty());

    add(&mut session, "1x6");
    assert!(session.autosave_if_due(at(1)).expect("the copy is written"));
    assert_eq!(the_copy(&folder).parts().len(), 2);

    session.undo().expect("undo");
    assert!(!session.is_changed(), "the project is as it was saved");
    assert!(!session.autosave_if_due(at(2)).expect("nothing to write"));
    assert!(
        copy_files(&folder).is_empty(),
        "the copy still holds the changes that were undone"
    );
    assert_eq!(session.next_copy_due_in(at(2)), None);

    // Done again: unsaved once more, and copied when a minute is up.
    session.redo().expect("redo");
    assert!(session.is_changed());
    assert_eq!(session.next_copy_due_in(at(3)), Some(at(58)));
    assert!(!session.autosave_if_due(at(3)).expect("not yet"));
    assert!(copy_files(&folder).is_empty());
    assert!(
        session
            .autosave_if_due(at(61))
            .expect("the copy is written")
    );
    assert_eq!(&the_copy(&folder), session.document());

    // Undone again and the run ends: a later start finds nothing.
    session.undo().expect("undo");
    assert!(!session.autosave_if_due(at(62)).expect("nothing to write"));
    drop(session);
    let later = session_in(&folder);
    assert!(
        later
            .left_behind()
            .expect("the folder is listed")
            .is_empty()
    );
}

/// When the app stops for a fault it asks for a copy at once. One is
/// written however lately the last was, if there is anything the last does
/// not hold.
#[test]
fn a_copy_is_written_at_once_when_asked_for_whatever_the_minute_says() {
    let folder = TestFolder::new("session-copy-now");
    let at = Duration::from_secs;
    let mut session = session_in(&folder);
    assert!(!session.copy_now(at(1)).expect("nothing is unsaved"));
    assert!(copy_files(&folder).is_empty());

    let part = add(&mut session, "2x4");
    assert!(session.autosave_if_due(at(10)).expect("the first copy"));
    session
        .set_length(part, Length::from_nm(30 * INCH))
        .expect("a length");
    assert!(!session.autosave_if_due(at(11)).expect("not for a minute"));
    assert_ne!(
        &the_copy(&folder),
        session.document(),
        "the copy is behind the project"
    );

    assert!(session.copy_now(at(11)).expect("the last copy"));
    assert_eq!(&the_copy(&folder), session.document());
    assert!(
        !session.copy_now(at(12)).expect("nothing new"),
        "the copy holds the project as it is"
    );

    session
        .save_as(&folder.path().join("bench.kerf"))
        .expect("saved");
    assert!(!session.copy_now(at(13)).expect("nothing is unsaved"));
    assert!(copy_files(&folder).is_empty());

    // With nowhere to keep copies there is none to write.
    let mut without = Session::new(catalog(), None).expect("an empty project");
    add(&mut without, "2x4");
    assert!(!without.copy_now(at(1)).expect("no copies are kept"));
}
