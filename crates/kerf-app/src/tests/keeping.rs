// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Keeping the work: saving by the keys wherever the keyboard is, a save
//! that fails, the copy of unsaved work when the app stops itself and when
//! every change has been undone, and a project named from the folder the
//! app was started in.
//!
//! No size of any stock is written here. A length the test types is one of
//! the test's own.

use std::path::Path;

use eframe::egui;
use egui_kittest::kittest::Queryable as _;
use kerf_core::{Units, units};
use kerf_io::Autosave;

use super::turning::{CTRL, CTRL_SHIFT, NONE, part};
use super::{Bench, Setup, copies_in, session_in};
use crate::app::{CHANGED_MARK, Dialog, KerfApp};
use crate::dialogs::{self, Intent};
use crate::error::AppError;
use crate::fields::NOT_CHANGED;
use crate::files::in_app::NAME_FIELD;
use crate::panels::properties;
use crate::panels::status::NOT_DONE;
use crate::test_folder::TestFolder;
use crate::tool::Tool;

/// The project as its file would hold it.
fn text(bench: &Bench) -> String {
    kerf_io::to_text(bench.session().document())
}

/// Save by its keys while a field has the keyboard. What is typed in the
/// field is entered first and is in the file. If it does not read, the
/// project is saved as it stands and the field keeps its text and the
/// reason. The keyboard stays in the field either way.
///
/// By hand: `28 1/2` in a project in fractional inches is 28.5 x 25,400,000
/// = 723,900,000 nm, and `30` is 30 x 25,400,000 = 762,000,000 nm.
#[test]
fn save_by_its_keys_in_a_field_enters_what_is_typed_and_saves() {
    let mut bench = Bench::with_parts("keeping-save-in-a-field", &["2x4"]);
    let file = bench.folder.path().join("bench.kerf");
    let on_disk = || kerf_io::load(&file).expect("the project's file");
    let id = bench.parts()[0];
    bench.press(egui::Key::PageDown);
    assert_eq!(bench.selected(), [id.get()]);
    let before = part(&bench, id).length;
    assert_ne!(before.nm(), 723_900_000);

    // Typed, and not entered: the keyboard is still in the field.
    bench.type_into(properties::LENGTH, "28 1/2");
    assert!(bench.field(properties::LENGTH).is_focused());
    assert_eq!(part(&bench, id).length, before, "nothing is entered yet");

    bench.press_with(CTRL, egui::Key::S);
    assert_eq!(part(&bench, id).length.nm(), 723_900_000);
    assert_eq!(on_disk(), *bench.session().document());
    assert!(!bench.session().is_changed());
    assert_eq!(bench.status(), "Saved bench.kerf.");
    assert_eq!(*bench.dialog(), Dialog::None);
    assert!(
        bench.field(properties::LENGTH).is_focused(),
        "the keyboard stays where it was"
    );
    assert_eq!(bench.shown_in(properties::LENGTH), "28 1/2\"");
    assert!(!bench.mentions(NOT_CHANGED));

    // Something to save, and then a length that does not read.
    bench
        .harness
        .state_mut()
        .session_mut()
        .rename_part(id, "Leg")
        .expect("a name");
    bench.harness.run();
    assert!(bench.session().is_changed());
    bench.type_into(properties::LENGTH, "junk");
    bench.press_with(CTRL, egui::Key::S);
    let why = units::read("junk", Units::FractionalInches)
        .expect_err("junk is no length")
        .to_string();
    assert!(
        bench.says(&format!("{NOT_CHANGED} {why}")),
        "the field keeps its refusal"
    );
    assert_eq!(bench.shown_in(properties::LENGTH), "junk");
    assert_eq!(part(&bench, id).length.nm(), 723_900_000);
    assert!(
        !bench.session().is_changed(),
        "the project was saved as it stands"
    );
    assert_eq!(on_disk(), *bench.session().document());
    assert_eq!(part(&bench, id).name, "Leg");
    assert_eq!(bench.status(), "Saved bench.kerf.");

    // Save As by its keys: the field is entered, and then the dialog asks.
    bench.type_into(properties::LENGTH, "30");
    bench.press_with(CTRL_SHIFT, egui::Key::S);
    assert_eq!(part(&bench, id).length.nm(), 762_000_000);
    assert_eq!(*bench.dialog(), Dialog::SaveFile { then: None });
    bench.press(egui::Key::Escape);
    assert_eq!(*bench.dialog(), Dialog::None);
    assert!(bench.session().is_changed());

    // No other shortcut is taken from a field: Ctrl+N there asks nothing.
    bench.type_into(properties::LENGTH, "31");
    bench.press_with(CTRL, egui::Key::N);
    assert_eq!(*bench.dialog(), Dialog::None);
    assert_eq!(bench.parts(), [id]);
}

/// Save by its keys in the middle of a drag. The file is the project as it
/// stands, without the change in hand, the status line says so in front of
/// what the drag says, and the drag goes on. If the save has to ask where,
/// the drag is given up: what is typed next is a name for the file.
#[test]
fn save_by_its_keys_in_the_middle_of_a_drag_saves_the_project_as_it_stands() {
    let mut bench = Bench::with_parts("keeping-save-in-a-drag", &["2x4"]);
    let file = bench.folder.path().join("bench.kerf");
    let id = bench.parts()[0];
    bench
        .harness
        .state_mut()
        .session_mut()
        .rename_part(id, "Rail")
        .expect("a name");
    bench.harness.run();
    assert!(bench.session().is_changed());
    let standing = bench.session().document().clone();

    let from = bench.place_of(id);
    let to = from + egui::vec2(90.0, 40.0);
    bench.hold_and_move(from, &[to], NONE);
    assert!(matches!(bench.app().view().tool(), Tool::Moving(_)));

    bench.press_with(CTRL, egui::Key::S);
    assert!(
        matches!(bench.app().view().tool(), Tool::Moving(_)),
        "the drag goes on"
    );
    assert_eq!(kerf_io::load(&file).expect("the file"), standing);
    assert!(!bench.session().is_changed());
    assert_eq!(*bench.session().document(), standing);
    assert!(
        bench
            .status()
            .starts_with("Saved bench.kerf, without the change in hand. Moving Rail: "),
        "{}",
        bench.status()
    );

    bench.let_go(to);
    assert_eq!(*bench.app().view().tool(), Tool::Idle);
    assert_ne!(*bench.session().document(), standing, "the move was made");
    assert!(bench.session().is_changed());
    assert!(
        bench.status().starts_with("Moved Rail: "),
        "{}",
        bench.status()
    );
    assert_eq!(kerf_io::load(&file).expect("the file"), standing);

    // A project with no file: the save asks where, and the drag is given up.
    let mut bench = Bench::new("keeping-save-in-a-drag-untitled");
    bench.add("2x4");
    let id = bench.parts()[0];
    let standing = bench.session().document().clone();
    let from = bench.place_of(id);
    let to = from + egui::vec2(90.0, 40.0);
    bench.hold_and_move(from, &[to], NONE);
    assert!(matches!(bench.app().view().tool(), Tool::Moving(_)));
    bench.press_with(CTRL, egui::Key::S);
    assert_eq!(*bench.dialog(), Dialog::SaveFile { then: None });
    assert_eq!(
        *bench.app().view().tool(),
        Tool::Over,
        "the drag is given up"
    );
    // What is typed is the file's name, and not a distance for the move.
    bench.field(NAME_FIELD).type_text("7");
    bench.harness.run();
    assert_eq!(bench.shown_in(NAME_FIELD), "7");
    bench.let_go(to);
    assert_eq!(*bench.app().view().tool(), Tool::Idle);
    assert_eq!(*bench.session().document(), standing, "nothing was moved");
    assert_eq!(*bench.dialog(), Dialog::SaveFile { then: None });
}

/// A save that fails: the reason is shown in the writer's own words, the
/// project still counts as changed and keeps its copy, and Quit answered
/// with Save does not close the window on work that is not on the disk.
#[test]
fn a_save_that_fails_says_why_and_keeps_the_project_changed_and_the_window_open() {
    let mut bench = Bench::with_parts("keeping-save-fails", &["2x4"]);
    let file = bench.folder.path().join("bench.kerf");
    bench.add("1x6");
    let changed = text(&bench);
    assert_eq!(bench.copies().len(), 1);

    // A folder stands where the file was: nothing can be moved onto it.
    std::fs::remove_file(&file).expect("the bench's file");
    std::fs::create_dir(&file).expect("the test's folder");
    std::fs::write(file.join("in the way"), "").expect("the test's folder");
    let why = kerf_io::save(&file, bench.session().document())
        .expect_err("a folder is in the way")
        .to_string();
    assert!(
        why.starts_with(&format!("cannot write {}: ", file.display())),
        "{why}"
    );

    bench.press_with(CTRL, egui::Key::S);
    assert_eq!(bench.status(), format!("{NOT_DONE} {why}"));
    assert!(bench.app().status().is_refusal());
    assert!(
        bench.says(&format!("{NOT_DONE} {why}")),
        "the window shows the writer's words"
    );
    assert!(bench.session().is_changed(), "the work is not on the disk");
    assert_eq!(text(&bench), changed);
    assert_eq!(
        KerfApp::window_title(bench.session()),
        format!("bench.kerf{CHANGED_MARK} \u{2014} Kerf")
    );
    assert_eq!(bench.copies().len(), 1, "the copy of the work is kept");
    assert_eq!(*bench.dialog(), Dialog::None);

    // Quit, and Save in answer to the question: the window stays.
    bench.choose("File", "Quit");
    assert_eq!(*bench.dialog(), Dialog::Unsaved { then: Intent::Quit });
    bench.harness.get_by_label(dialogs::SAVE).click();
    let mut closed = false;
    for _ in 0..6 {
        bench.harness.step();
        closed |= bench.asked_to_close();
    }
    assert!(!closed, "the window closed on work that was not saved");
    assert_eq!(*bench.dialog(), Dialog::None);
    assert_eq!(bench.status(), format!("{NOT_DONE} {why}"));
    assert!(bench.session().is_changed());
    assert_eq!(bench.copies().len(), 1);

    // And the window's own close button is still asked about.
    bench.ask_to_close();
    assert!(bench.put_the_close_off());
    assert_eq!(*bench.dialog(), Dialog::Unsaved { then: Intent::Quit });
}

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
