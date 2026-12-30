// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The chooser holds still while its pictures come.
//!
//! Each kind's picture is drawn on the shapes worker and comes when it
//! comes, a frame or many after the chooser opens; until then "Drawing…"
//! stands in its frame. Nothing that comes may move a button or change
//! which button it is: a button that moved would be missed by a hand aimed
//! at it, and a button that became another widget under a hand pressing
//! it would lose the press, since a click is a press and a let-go on the
//! same widget. egui knows a widget by its id, and an id given by the
//! order of what is drawn before it changes when a picture takes the
//! place of the words in its frame.

use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use kerf_core::Document;
use kerf_joints::Registry;

use super::{Bench, Setup};
use crate::app::Dialog;
use crate::chooser;
use crate::test_folder::TestFolder;
use crate::test_kinds::{legs_and_aprons, session_on, unjoined_case};

const NONE: egui::Modifiers = egui::Modifiers::NONE;

/// The app on `document`, with the built-in kinds of joint, once the shapes
/// worker has answered everything the first frame asked of it: the check
/// for clashes, above all. A test here then holds the worker and counts on
/// nothing but the pictures waking the window; a check that answered after
/// the window settled, as it can on a loaded machine, would wake it in
/// their place.
fn bench_on(test: &str, document: &Document) -> Bench {
    let folder = TestFolder::new(test);
    let (session, _) = session_on(&folder, document, Registry::builtin());
    let mut bench = Bench::start(folder, session, Setup::default());
    bench.wait_for_the_shaper();
    bench
}

/// Every kind's and entry's button in the chooser: its name, the id egui
/// knows it by, and where it is.
fn buttons(bench: &Bench) -> Vec<(String, String, egui::Rect)> {
    let mut found: Vec<_> = bench
        .harness
        .query_all_by(|node| {
            node.role() == egui::Role::Button
                && node
                    .label()
                    .is_some_and(|label| label.starts_with(&chooser::kind_button("")))
        })
        .map(|node| {
            let inner = node.accesskit_node();
            (
                inner.label().unwrap_or_default(),
                format!("{:?}", inner.id()),
                node.rect(),
            )
        })
        .collect();
    found.sort_by(|one, other| one.0.cmp(&other.0));
    found
}

/// Runs frames until every picture the chooser shows has come and no frame
/// says "Drawing…", giving the worker time between them, for at most a
/// minute.
fn wait_for_every_picture(bench: &mut Bench) {
    let started = Instant::now();
    while !bench.app().every_joint_picture_is_in() || bench.mentions(chooser::DRAWING) {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "waited a minute for the pictures of the kinds"
        );
        std::thread::sleep(Duration::from_millis(5));
        bench.harness.step();
    }
    bench.harness.run();
}

/// Selects both parts of a two-part project by the keyboard and opens the
/// chooser for them, with the shapes worker held, so that no picture has
/// come. Returns what lets the worker go.
fn open_for_the_pair(bench: &mut Bench) -> std::sync::mpsc::Sender<()> {
    let release = bench.app().shaper().hold();
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    bench.press_with(egui::Modifiers::SHIFT, egui::Key::PageDown);
    bench.press(egui::Key::J);
    assert!(matches!(bench.dialog(), Dialog::Join { .. }));
    release
}

/// Selects every part and opens the chooser for them, with the shapes
/// worker held, and waits for where the joints fit, which another worker
/// finds. Returns what lets the shapes worker go.
fn open_for_all(bench: &mut Bench) -> std::sync::mpsc::Sender<()> {
    let release = bench.app().shaper().hold();
    bench.press(egui::Key::Escape);
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::A);
    bench.press(egui::Key::J);
    bench.wait_for_the_places();
    release
}

/// Holds every button to where it was, and to what it was, before any
/// picture came.
fn every_button_stays(bench: &mut Bench, release: std::sync::mpsc::Sender<()>) {
    assert!(
        bench.mentions(chooser::DRAWING),
        "no picture has come while the worker is held"
    );
    let before = buttons(bench);
    assert!(before.len() > 3, "the chooser lists the kinds: {before:?}");
    drop(release);
    wait_for_every_picture(bench);
    let after = buttons(bench);
    for (one, other) in before.iter().zip(&after) {
        assert_eq!(one, other, "the button stays as it was");
    }
    assert_eq!(before.len(), after.len());
}

/// The chooser for two parts: every button is where it was, and is the
/// same widget, once every picture has come.
#[test]
fn no_button_moves_in_the_chooser_for_a_pair_as_its_pictures_come() {
    let mut bench = bench_on("steady-pair", &unjoined_case("mortise-and-tenon"));
    let release = open_for_the_pair(&mut bench);
    every_button_stays(&mut bench, release);
}

/// The chooser for eight parts, the same.
#[test]
fn no_button_moves_in_the_chooser_for_several_as_its_pictures_come() {
    let mut bench = bench_on("steady-several", &legs_and_aprons());
    let release = open_for_all(&mut bench);
    // The fold of what does not fit is opened, so that its rows are drawn
    // and held too.
    if bench.unfit_line().is_some() && !bench.unfit_open() {
        bench.click_unfit();
    }
    every_button_stays(&mut bench, release);
}

/// The key of the picture of the registry's first kind, and the name of
/// that kind's button. The worker draws the pictures in the registry's
/// order, so this one comes first.
fn first_kind(bench: &Bench) -> (String, String) {
    let first = bench
        .session()
        .registry()
        .kinds()
        .next()
        .expect("the registry has kinds");
    (first.key().to_owned(), chooser::kind_button(first.name()))
}

/// Lets the held worker go, and waits, with no frame run, until it wakes
/// the window with its first answer: the first kind's picture `key`, which
/// the next frame takes.
fn let_the_first_picture_come(bench: &Bench, key: &str, release: std::sync::mpsc::Sender<()>) {
    assert!(!bench.app().has_joint_picture(key));
    assert!(
        !bench.harness.ctx.has_requested_repaint(),
        "nothing but the worker will wake the window"
    );
    drop(release);
    let started = Instant::now();
    while !bench.harness.ctx.has_requested_repaint() {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "waited a minute for the worker"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A hand clicks a kind's button, and the kind's picture comes in the
/// frame the button goes down in: the parts are joined. The button under
/// the hand is the same button after its picture came as before.
#[test]
fn a_picture_that_comes_between_press_and_let_go_loses_no_click() {
    let mut bench = bench_on("steady-press", &unjoined_case("mortise-and-tenon"));
    let release = open_for_the_pair(&mut bench);
    let (key, button) = first_kind(&bench);
    let at = bench.harness.get_by_label(&button).rect().center();
    bench.move_to(at);
    let_the_first_picture_come(&bench, &key, release);
    for pressed in [true, false] {
        bench.harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: NONE,
        });
        bench.harness.step();
        if pressed {
            assert!(
                bench.app().has_joint_picture(&key),
                "the picture came in the frame of the press"
            );
        }
    }
    bench.harness.run();
    assert!(
        bench.status().starts_with("Joined "),
        "the click joins: {}",
        bench.status()
    );
}

/// Tab brings a kind's button the focus, the kind's picture comes, and
/// Enter presses the button: the parts are joined. The focus stays on the
/// button as its picture comes.
#[test]
fn a_picture_that_comes_while_its_button_has_the_focus_keeps_the_focus() {
    let mut bench = bench_on("steady-focus", &unjoined_case("mortise-and-tenon"));
    let release = open_for_the_pair(&mut bench);
    let (key, button) = first_kind(&bench);
    let focused = |bench: &Bench| {
        bench
            .harness
            .query_by_label(&button)
            .is_some_and(|node| node.is_focused())
    };
    for _ in 0..50 {
        if focused(&bench) {
            break;
        }
        bench.press(egui::Key::Tab);
    }
    assert!(focused(&bench), "Tab reaches {button}");
    let_the_first_picture_come(&bench, &key, release);
    bench.harness.step();
    assert!(bench.app().has_joint_picture(&key), "the picture came");
    assert!(focused(&bench), "the button keeps the focus");
    bench.press(egui::Key::Enter);
    assert!(
        bench.status().starts_with("Joined "),
        "Enter joins: {}",
        bench.status()
    );
}

/// Every entry of the open menus, by its words: its words, the id egui
/// knows it by, and where it is.
fn menu_entries(bench: &Bench) -> Vec<(String, String, egui::Rect)> {
    let mut found: Vec<_> = bench
        .harness
        .query_all_by(|node| super::in_a_menu(node) && node.label().is_some())
        .map(|node| {
            let inner = node.accesskit_node();
            (
                inner.label().unwrap_or_default(),
                format!("{:?}", inner.id()),
                node.rect(),
            )
        })
        .collect();
    found.sort_by(|one, other| (&one.0, &one.1).cmp(&(&other.0, &other.1)));
    found
}

/// A right-click menu's submenu of woods, the longest submenu there is,
/// in a scroll area as the chooser's list is: every entry is where it was,
/// and is the same widget, in the first frame it is drawn as after the
/// window has settled and been woken again and again. The chooser's list,
/// given only a most height inside a box that centred itself, grew in
/// every frame and moved every button in it.
#[test]
fn no_entry_moves_in_a_submenu_as_frames_come() {
    let mut bench = Bench::with_parts("steady-woods", &["2x4", "1x6"]);
    bench.wait_for_the_shaper();
    let board = bench.parts()[0];
    bench.right_click_at(bench.place_of(board));
    let woods = crate::offers::wood_choices(bench.session()).len();
    let outside = menu_entries(&bench).len();
    bench.entry(crate::panels::menu::WOOD).hover();
    // The first frame the submenu is drawn in.
    let mut frames = 0;
    while menu_entries(&bench).len() < outside + woods {
        frames += 1;
        assert!(frames < 10, "the submenu of woods opens");
        bench.harness.step();
    }
    let before = menu_entries(&bench);
    bench.harness.run();
    for _ in 0..30 {
        bench.harness.step();
    }
    let after = menu_entries(&bench);
    assert_eq!(before.len(), after.len());
    for (one, other) in before.iter().zip(&after) {
        assert_eq!(one, other, "the entry stays as it was");
    }
    if let Some(path) = super::keep("steady-woods-submenu", &bench.window()) {
        println!("kerf-app picture: {}", path.display());
    }
    bench.close_menu();
    bench.close_menu();
}
