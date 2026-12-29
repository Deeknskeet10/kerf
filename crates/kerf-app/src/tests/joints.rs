// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Joints in the window: the chooser, the marks in the view, the joint's
//! panel, a part's two lengths, and the worker that meshes joined parts.
//!
//! The parts are those of a kind's own made-up cases, with the joint taken
//! away. Which parameter a flow types into is read from the kind's
//! declaration. Each flow ends with a picture of the window, kept if
//! `KERF_TEST_IMAGE_DIR` names a folder, to be looked at by eye.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use kerf_core::{Document, JointId, Length, PartId};
use kerf_joints::{JointState, ParamKind, Registry};

use super::{Bench, Setup, keep};
use crate::app::Dialog;
use crate::chooser::{self, DOES_NOT_FIT};
use crate::files::in_app::NAME_FIELD;
use crate::offers::Offer;
use crate::panels::{joint, menu, properties};
use crate::shaper::ShaperFault;
use crate::test_folder::TestFolder;
use crate::test_kinds::{
    GLUE_SETS_FAST, NEVER, SIZES, TOO_MANY_PINS, made_up_registry, session_on, unjoined_case,
    unjoined_case_where,
};
use crate::viewport::Fit;

const MORTISE: &str = "mortise-and-tenon";

/// The app on `document`, with these kinds of joint.
fn bench_on(test: &str, document: &Document, registry: Registry) -> (Bench, [PartId; 2]) {
    let folder = TestFolder::new(test);
    let (session, parts) = session_on(&folder, document, registry);
    let mut bench = Bench::start(folder, session, Setup::default());
    bench.harness.run();
    (bench, parts)
}

/// Keeps a picture of the whole window as it now is.
fn picture(bench: &mut Bench, name: &str) {
    bench.harness.run();
    let window = bench.window();
    if let Some(path) = keep(&format!("joints-{name}"), &window) {
        println!("kerf-app picture: {}", path.display());
    }
}

/// Runs frames until `done` says so, giving the worker time between them,
/// for at most a minute.
fn wait_for(bench: &mut Bench, what: &str, done: impl Fn(&Bench) -> bool) {
    let started = Instant::now();
    while !done(bench) {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "waited a minute for {what}"
        );
        std::thread::sleep(Duration::from_millis(10));
        bench.harness.step();
    }
    bench.harness.run();
}

/// Selects both parts by the keyboard's way round them.
fn select_both(bench: &mut Bench) {
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    bench.press_with(egui::Modifiers::SHIFT, egui::Key::PageDown);
    assert_eq!(bench.session().selection().len(), 2);
}

/// Joins the two parts through the chooser, with the kind called `name`.
fn join_with(bench: &mut Bench, name: &str) -> JointId {
    select_both(bench);
    bench.press(egui::Key::J);
    assert!(matches!(bench.dialog(), Dialog::Join { .. }));
    // With seven kinds the list is longer than the window, so the kind is
    // scrolled to first, as a hand would with the wheel.
    bench.click_in_list(&chooser::kind_button(name));
    assert_eq!(bench.dialog(), &Dialog::None);
    bench
        .session()
        .current_joint()
        .expect("the new joint is current")
}

/// The label of the first length the kind `key` declares.
fn first_length_label(bench: &Bench, key: &str) -> &'static str {
    bench
        .session()
        .registry()
        .kind(key)
        .expect("the kind")
        .params()
        .iter()
        .find(|param| param.kind == ParamKind::Length)
        .expect("a length to set")
        .label
}

/// The marks of the joints as last painted.
fn marks(bench: &Bench) -> Vec<(JointId, egui::Pos2, Fit)> {
    bench
        .app()
        .view()
        .marks_shown()
        .iter()
        .map(|(joint, at, fit)| (*joint, egui::pos2(at[0], at[1]), *fit))
        .collect()
}

/// Whether the view draws `part` with a mesh the worker made.
fn drawn_cut(bench: &Bench, part: PartId) -> bool {
    bench.app().view().shapes_shown().meshes.contains_key(&part)
}

/// Two parts are joined through the chooser by the keyboard's J, as one
/// step named for them, the joint is current and its mark is shown, the
/// worker's mesh comes and is drawn, and Undo takes it all away.
#[test]
fn two_parts_are_joined_through_the_chooser_and_undone() {
    let (mut bench, [rail, post]) =
        bench_on("joints-join", &unjoined_case(MORTISE), Registry::builtin());
    assert!(marks(&bench).is_empty());
    let joint = join_with(&mut bench, "Mortise and tenon");
    assert_eq!(
        bench.session().undo_label(),
        Some("Join Rail and Post: mortise and tenon")
    );
    assert!(
        bench
            .status()
            .starts_with("Joined Rail and Post: mortise and tenon.")
    );
    assert!(bench.says(&joint::heading("Mortise and tenon")));
    let shown = marks(&bench);
    assert_eq!(shown.len(), 1);
    assert_eq!((shown[0].0, shown[0].2), (joint, Fit::Fits));

    // A late answer is kept and shown: the cut parts come from the worker.
    wait_for(&mut bench, "the cut parts", |bench| {
        drawn_cut(bench, rail) && drawn_cut(bench, post)
    });
    assert!(bench.app().view().shapes_shown().troubled.is_empty());
    let cut = &bench.app().view().shapes_shown().meshes[&rail];
    assert!(cut.triangles.len() > 12, "the rail is drawn with its tenon");
    picture(&mut bench, "1-mortise-and-tenon-joined");

    bench.press_with(egui::Modifiers::COMMAND, egui::Key::Z);
    assert!(bench.session().document().joints().is_empty());
    assert!(marks(&bench).is_empty());
    assert!(
        !drawn_cut(&bench, rail),
        "a part with no joint is drawn as its box"
    );
    bench.press_with(
        egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
        egui::Key::Z,
    );
    assert_eq!(bench.session().document().joints().len(), 1);
}

/// With the late answers dropped, the flow above would never see its cut
/// parts: the planted fault the worker's test is shown to catch.
#[test]
fn a_late_answer_that_is_dropped_is_caught() {
    let (mut bench, [rail, _]) = bench_on(
        "joints-late-dropped",
        &unjoined_case(MORTISE),
        Registry::builtin(),
    );
    bench.harness.state_mut().shaper_mut().fault = ShaperFault::DropLate;
    join_with(&mut bench, "Mortise and tenon");
    for _ in 0..50 {
        std::thread::sleep(Duration::from_millis(20));
        bench.harness.step();
    }
    assert!(
        !drawn_cut(&bench, rail),
        "the dropped answer is never drawn"
    );
}

/// The chooser lists every kind in the registry's order: one that fits can
/// be chosen, one that does not is greyed out with its reason. A kind that
/// is not built in gets its line from its declaration alone.
#[test]
fn the_chooser_offers_what_fits_and_says_why_the_rest_do_not() {
    let (mut bench, _) = bench_on(
        "joints-chooser-made-up",
        &unjoined_case(MORTISE),
        made_up_registry(),
    );
    select_both(&mut bench);
    bench.choose("Edit", menu::JOIN);
    assert!(bench.says(&chooser::heading(
        bench.session(),
        [PartId::new(1), PartId::new(2)]
    )));
    let enabled = |bench: &Bench, name: &str| {
        !bench
            .harness
            .get_by_label(&chooser::kind_button(name))
            .accesskit_node()
            .is_disabled()
    };
    assert!(enabled(&bench, "Made-up anything"));
    // What does not fit is folded away under one line, until it is opened.
    assert!(!bench.unfit_open());
    assert!(
        bench
            .harness
            .query_by_label(&chooser::kind_button("Made-up never"))
            .is_none()
    );
    bench.click_unfit();
    assert!(!enabled(&bench, "Made-up never"));
    assert!(bench.says(&format!("{DOES_NOT_FIT} {NEVER}")));
    assert!(bench.says("A made-up joint for the tests, which fits anything and cuts nothing."));
    // Escape closes it with nothing done.
    bench.press(egui::Key::Escape);
    assert_eq!(bench.dialog(), &Dialog::None);
    assert!(bench.session().document().joints().is_empty());
}

/// With the built-in kinds and two boards edge to edge, a butt fits and a
/// mortise and tenon does not; the chooser says so, with each kind's
/// picture once it is drawn.
#[test]
fn the_chooser_shows_the_kinds_with_their_pictures() {
    let edge_to_edge = unjoined_case_where("butt", |name| name.contains("edge to edge"));
    let (mut bench, _) = bench_on("joints-chooser", &edge_to_edge, Registry::builtin());
    select_both(&mut bench);
    bench.press(egui::Key::J);
    assert!(bench.mentions("lie side by side, edge to edge"));
    let disabled = |bench: &Bench, name: &str| {
        bench
            .harness
            .get_by_label(&chooser::kind_button(name))
            .accesskit_node()
            .is_disabled()
    };
    assert!(!disabled(&bench, "Butt"));
    bench.click_unfit();
    assert!(disabled(&bench, "Mortise and tenon"));
    assert!(bench.mentions(DOES_NOT_FIT));
    let keys: Vec<&'static str> = bench
        .session()
        .registry()
        .kinds()
        .map(|kind| kind.key())
        .collect();
    wait_for(&mut bench, "the pictures of the kinds", |bench| {
        keys.iter().all(|key| bench.app().has_joint_picture(key))
    });
    picture(&mut bench, "2-the-chooser");
}

/// A parameter declared to be shown only where it applies has a row only
/// there. The mortise and tenon's "Set back from the other edge" means
/// something only where the rail stands exactly midway along the post and
/// its set-back is set: worked out, the set-back centres the tenon and the
/// edge moves nothing. So it has no row until a set-back is typed, a row
/// then, and none again once the set-back is worked out; and none for a
/// rail into a post higher up, where "Stands proud", which also does not
/// apply but is declared as most are, still has its greyed row.
#[test]
fn a_parameter_shown_only_where_it_applies_has_a_row_only_there() {
    let other_edge = "Set back from the other edge";
    let set_back = "Set back from the end";
    let (mut bench, _) = bench_on(
        "joints-panel-midway",
        &unjoined_case_where(MORTISE, |name| name == "rail midway up a post, defaults"),
        Registry::builtin(),
    );
    join_with(&mut bench, "Mortise and tenon");
    assert!(
        !bench.mentions(other_edge),
        "the rail is midway, but the set-back is worked out"
    );
    bench.enter(set_back, "1/4\"");
    assert!(bench.says(joint::SET_BY_YOU));
    assert!(
        bench.mentions(other_edge),
        "the rail is midway and the set-back is set"
    );
    assert!(bench.mentions("Stands proud"));
    picture(&mut bench, "3b-a-rail-midway");
    bench.click(&joint::work_out_button(set_back));
    assert!(
        !bench.mentions(other_edge),
        "the set-back is worked out again"
    );

    let (mut bench, _) = bench_on(
        "joints-panel-not-midway",
        &unjoined_case(MORTISE),
        Registry::builtin(),
    );
    join_with(&mut bench, "Mortise and tenon");
    assert!(!bench.mentions(other_edge), "the rail is nearer the top");
    assert!(bench.mentions("Stands proud"));
    assert!(bench.says(joint::DOES_NOT_APPLY));
}

/// A kind that is not built in gets its whole panel from its declaration:
/// a control for each of the five sorts of value, under its heading, with
/// worked-out values, a hint of its range, one that does not apply, and a
/// finding beside the value it is about, shown before Enter.
#[test]
fn a_kind_that_is_not_built_in_gets_its_whole_panel() {
    let (mut bench, _) = bench_on(
        "joints-panel-made-up",
        &unjoined_case(MORTISE),
        made_up_registry(),
    );
    let joint = join_with(&mut bench, "Made-up anything");
    for label in [
        "Made-up gap",
        "Made-up pins",
        "Made-up glue",
        "Made-up finish",
        "Made-up lean",
    ] {
        assert!(bench.mentions(label), "{label} has its row");
    }
    assert!(bench.says(SIZES));
    assert!(bench.says(joint::WORKED_OUT));
    assert!(
        bench.says(joint::DOES_NOT_APPLY),
        "the lean means nothing unglued"
    );
    assert!(bench.says("From 1 to 9."));
    assert_eq!(bench.shown_in("Made-up pins"), "2");
    assert_eq!(bench.shown_in("Made-up lean"), "1 in 6");

    // Five pins, typed and not entered: the warning is shown first.
    bench.type_into("Made-up pins", "5");
    assert!(bench.says(joint::SHOWN_FIRST));
    assert!(bench.mentions(TOO_MANY_PINS));
    assert!(bench.app().joint_change().is_some());
    assert!(
        bench
            .session()
            .document()
            .joint(joint)
            .expect("joint")
            .settings
            .is_empty()
    );
    bench.press(egui::Key::Enter);
    assert_eq!(bench.session().undo_label(), Some("Change made-up pins"));
    assert!(bench.says(joint::SET_BY_YOU));
    assert!(bench.mentions(TOO_MANY_PINS));
    picture(&mut bench, "3-a-made-up-kinds-panel");

    // Back to worked out, as one step.
    bench.click(&joint::work_out_button("Made-up pins"));
    assert_eq!(
        bench.session().undo_label(),
        Some("Work out made-up pins again")
    );
    assert!(!bench.mentions(TOO_MANY_PINS));

    // A yes or no is ticked, and the lean then applies.
    bench.click("Made-up glue");
    assert_eq!(bench.session().undo_label(), Some("Change made-up glue"));
    assert!(!bench.says(joint::DOES_NOT_APPLY));
    // Glued, the kind has a note for it. A note is advice and no fault: it
    // is shown as a note, and the joint is still marked as one that fits.
    assert!(bench.says(&format!("Note: {GLUE_SETS_FAST}")));
    assert!(!bench.mentions("Warning:"));
    assert_eq!(
        marks(&bench)
            .iter()
            .map(|(_, _, fit)| *fit)
            .collect::<Vec<_>>(),
        [Fit::Fits]
    );
    // A slope is typed as a rise in a run; one that cannot be read is said
    // beside its field and changes nothing.
    bench.enter("Made-up lean", "1 in");
    assert!(bench.mentions("type a slope as a rise in a run"));
    bench.enter("Made-up lean", "1:8");
    assert_eq!(bench.shown_in("Made-up lean"), "1 in 8");
    assert_eq!(bench.session().undo_label(), Some("Change made-up lean"));
}

/// A typed value is shown before it is made: the view shows the parts cut
/// as it says, the document is as it was, Escape drops it, and Enter makes
/// it as one step.
#[test]
fn a_typed_value_is_shown_before_it_is_made() {
    let (mut bench, [rail, _]) = bench_on(
        "joints-preview",
        &unjoined_case(MORTISE),
        Registry::builtin(),
    );
    let joint = join_with(&mut bench, "Mortise and tenon");
    wait_for(&mut bench, "the cut rail", |bench| drawn_cut(bench, rail));
    let before = bench.session().document().clone();
    let first_mesh = std::sync::Arc::clone(&bench.app().view().shapes_shown().meshes[&rail]);
    let label = first_length_label(&bench, MORTISE);
    let shown = bench.shown_in(label);
    // An eighth of an inch less than worked out, typed and not entered.
    let was = kerf_core::units::read(&shown, kerf_core::Units::FractionalInches)
        .expect("the field shows a length")
        .length;
    let less = kerf_core::Length::from_nm(was.nm() - 3_175_000);
    let typed = kerf_core::units::show(less, kerf_core::Units::FractionalInches).to_string();
    bench.type_into(label, &typed);
    assert!(bench.says(joint::SHOWN_FIRST));
    assert_eq!(bench.session().document(), &before, "nothing is made yet");
    wait_for(&mut bench, "the rail cut as typed", |bench| {
        bench
            .app()
            .view()
            .shapes_shown()
            .meshes
            .get(&rail)
            .is_some_and(|mesh| !std::sync::Arc::ptr_eq(mesh, &first_mesh))
    });
    picture(&mut bench, "4-a-typed-value-shown-before-it-is-made");

    bench.press(egui::Key::Escape);
    assert!(!bench.says(joint::SHOWN_FIRST));
    assert_eq!(bench.session().document(), &before);
    assert!(bench.app().joint_change().is_none());

    bench.type_into(label, &typed);
    bench.press(egui::Key::Enter);
    let lower = crate::session::joints::lower_first(label);
    assert_eq!(
        bench.session().undo_label(),
        Some(format!("Change {lower}").as_str())
    );
    let set = bench.session().document().joint(joint).expect("joint");
    assert_eq!(set.settings.len(), 1);
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::Z);
    assert_eq!(bench.session().document(), &before);
}

/// A click on a joint's mark selects both its parts and makes it current;
/// a click on a part selects only that part. With the joint current,
/// Delete removes the joint and leaves the parts.
#[test]
fn a_click_on_a_mark_picks_the_joint_and_delete_removes_it() {
    let (mut bench, [rail, post]) =
        bench_on("joints-mark", &unjoined_case(MORTISE), Registry::builtin());
    let joint = join_with(&mut bench, "Mortise and tenon");
    bench.press(egui::Key::Escape);
    assert!(bench.session().selection().is_empty());
    assert_eq!(bench.session().current_joint(), None);

    let at = marks(&bench)[0].1;
    bench.harness.hover_at(at);
    bench.harness.run();
    let words = bench
        .app()
        .view()
        .hot_mark_words()
        .expect("the pointer is on the mark");
    assert_eq!(words, "Mortise and tenon: Rail and Post.");
    bench.click_at(at, egui::Modifiers::NONE);
    assert_eq!(bench.selected(), [rail.get(), post.get()]);
    assert_eq!(bench.session().current_joint(), Some(joint));

    bench.click_at(bench.place_of(post), egui::Modifiers::NONE);
    assert_eq!(bench.selected(), [post.get()]);
    assert_eq!(bench.session().current_joint(), None);

    // Back to the joint, and Delete.
    bench.click_at(at, egui::Modifiers::NONE);
    assert_eq!(bench.session().current_joint(), Some(joint));
    bench.click("Edit");
    // With a joint current the Edit menu offers Remove joint in Delete's
    // place: one name for one action (it was "Delete the joint").
    assert_eq!(bench.entry_is_offered(menu::REMOVE_JOINT), Some(true));
    assert_eq!(bench.entry_is_offered(menu::DELETE), None);
    bench.close_menu();
    bench.click_at(at, egui::Modifiers::NONE);
    bench.press(egui::Key::Delete);
    assert!(bench.session().document().joints().is_empty());
    assert_eq!(bench.session().document().parts().len(), 2);
    assert_eq!(
        bench.status(),
        "Removed the joint. Its parts are as they were."
    );
    assert!(marks(&bench).is_empty());
}

/// "Remove joint" in the panel and the menu, and "Select everything
/// joined" by its key.
#[test]
fn a_joint_is_removed_from_the_panel_and_the_menu() {
    let (mut bench, [rail, post]) = bench_on(
        "joints-remove",
        &unjoined_case(MORTISE),
        Registry::builtin(),
    );
    join_with(&mut bench, "Mortise and tenon");
    bench.click(menu::REMOVE_JOINT);
    assert!(bench.session().document().joints().is_empty());
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::Z);
    assert_eq!(bench.session().document().joints().len(), 1);

    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    assert_eq!(bench.selected(), [rail.get()]);
    bench.press_with(egui::Modifiers::SHIFT, egui::Key::J);
    assert_eq!(bench.selected(), [rail.get(), post.get()]);

    // Picked from the part's list of joints, and removed from the menu.
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    bench.click(&properties::joint_entry("Mortise and tenon", "Post", true));
    assert!(bench.session().current_joint().is_some());
    bench.choose("Edit", menu::REMOVE_JOINT);
    assert!(bench.session().document().joints().is_empty());
}

/// A joint whose parts no longer meet the way it says is marked so, by its
/// shape; the panel and the mark say why; its parts are troubled; and Fit
/// again fits it to how they now meet.
#[test]
fn a_joint_that_does_not_fit_says_why_and_is_fitted_again() {
    let (mut bench, [rail, post]) = bench_on(
        "joints-does-not-fit",
        &unjoined_case(MORTISE),
        Registry::builtin(),
    );
    let joint = join_with(&mut bench, "Mortise and tenon");
    // The post turned a quarter turn where it stands, by its key.
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    bench.press(egui::Key::PageDown);
    assert_eq!(bench.selected(), [post.get()]);
    bench.press(egui::Key::Z);
    let worked = bench.session().worked(joint).expect("worked out");
    let JointState::DoesNotFit(why) = &worked.state else {
        panic!("the joint no longer fits");
    };
    let why = bench.session().show_says(why);
    assert_eq!(marks(&bench)[0].2, Fit::Fails);
    assert!(bench.app().view().shapes_shown().troubled.contains(&rail));

    bench.harness.hover_at(marks(&bench)[0].1);
    bench.harness.run();
    let words = bench
        .app()
        .view()
        .hot_mark_words()
        .expect("on the mark")
        .to_owned();
    assert_eq!(
        words,
        format!("Mortise and tenon: Rail and Post. Does not fit: {why}")
    );
    bench.click_at(marks(&bench)[0].1, egui::Modifiers::NONE);
    assert!(bench.says(&format!("Does not fit: {why}")));
    picture(&mut bench, "5-a-joint-that-does-not-fit");

    // The rail's length to cut is not known while it does not fit.
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    assert!(bench.says(properties::NOT_KNOWN));
    bench.click(&properties::joint_entry("Mortise and tenon", "Post", false));
    // The panel's button and the menu's entry read the one offer.
    let offered = |bench: &Bench| {
        Offer::FitAgain(joint)
            .entry(&bench.app().now())
            .why_not
            .is_none()
    };
    assert!(offered(&bench));
    assert!(bench.harness.query_by_label(joint::FIT_AGAIN).is_some());
    bench.click(joint::FIT_AGAIN);
    assert_eq!(
        bench.session().worked(joint).expect("again").state,
        JointState::Fits
    );
    assert!(!offered(&bench));
    assert!(bench.harness.query_by_label(joint::FIT_AGAIN).is_none());
    assert_eq!(marks(&bench)[0].2, Fit::Fits);
}

/// A part a joint grows shows the length between its shoulders, which is
/// typed, and the length to cut, each by name.
#[test]
fn a_joined_part_shows_both_its_lengths() {
    let (mut bench, [rail, _]) = bench_on(
        "joints-two-lengths",
        &unjoined_case(MORTISE),
        Registry::builtin(),
    );
    join_with(&mut bench, "Mortise and tenon");
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    assert_eq!(bench.selected(), [rail.get()]);
    assert!(bench.says(properties::BETWEEN_SHOULDERS));
    assert!(bench.says(properties::LENGTH_TO_CUT));
    let document = bench.session().document();
    let stored = document.size_of(rail).expect("a size").length;
    let blank = bench
        .session()
        .shaped(rail)
        .expect("worked out")
        .blank
        .length;
    assert!(blank > stored);
    assert_eq!(
        bench.shown_in(properties::LENGTH),
        kerf_core::units::show(stored, document.units()).to_string()
    );
    assert!(bench.says(&kerf_core::units::show(blank, document.units()).to_string()));
    assert!(bench.says(&properties::joint_entry("Mortise and tenon", "Post", true)));
    picture(&mut bench, "6-a-parts-two-lengths");
}

/// Joined parts are copied with their joint, in one step.
#[test]
fn joined_parts_are_duplicated_with_their_joint() {
    let (mut bench, _) = bench_on(
        "joints-duplicate",
        &unjoined_case(MORTISE),
        Registry::builtin(),
    );
    join_with(&mut bench, "Mortise and tenon");
    select_both(&mut bench);
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::D);
    assert_eq!(bench.session().document().joints().len(), 2);
    assert_eq!(marks(&bench).len(), 2);
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::Z);
    assert_eq!(bench.session().document().joints().len(), 1);
}

/// The window closes with the worker in the middle of its work, and the
/// worker stops.
#[test]
fn the_app_closes_with_work_outstanding() {
    let (mut bench, _) = bench_on("joints-close", &unjoined_case(MORTISE), Registry::builtin());
    join_with(&mut bench, "Mortise and tenon");
    let running = bench.app().shaper().running();
    assert!(running.load(Ordering::SeqCst));
    let started = Instant::now();
    drop(bench);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "closing waits for nothing"
    );
    while running.load(Ordering::SeqCst) {
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "the worker stops"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Parts that run into each other are said in plain sentences, once the
/// worker has checked; parts that do not are not.
#[test]
fn parts_that_run_into_each_other_are_said() {
    let (mut bench, [rail, post]) =
        bench_on("joints-clash", &unjoined_case(MORTISE), Registry::builtin());
    wait_for(&mut bench, "the first check", |bench| {
        bench.app().shaper().clashes().is_some()
    });
    assert!(!bench.says(crate::panels::notices::HEADING));
    // The rail is selected, so that the properties have a field to watch.
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    assert_eq!(bench.selected(), [rail.get()]);
    let length_field = bench.field(properties::LENGTH).rect();
    // The rail pushed an inch into the post.
    let x = bench.session().position_of(rail).expect("a place").0.x;
    let into = kerf_core::Length::from_nm(x.nm() - 25_400_000);
    bench
        .harness
        .state_mut()
        .session_mut()
        .set_position(rail, kerf_core::Axis::X, into)
        .expect("moved");
    wait_for(&mut bench, "the clash", |bench| {
        bench
            .app()
            .shaper()
            .clashes()
            .is_some_and(|found| !found.found.is_empty())
    });
    assert!(bench.says(crate::panels::notices::HEADING));
    assert!(bench.says("Clash: Rail and Post run into each other."));
    // A notice comes when the worker answers, whenever that is. It must
    // move no control of the properties: a click on its way to a button
    // would land on another. (It once stood above them, and did.)
    assert_eq!(bench.field(properties::LENGTH).rect(), length_field);
    picture(&mut bench, "15-a-clash-notice-under-the-properties");
    let _ = post;
}

/// Puts a 4x4 between the eye and the joint's point, halfway along the
/// line of sight, so that the point and the mark beside it are behind it.
/// Returns the block. Nothing is selected afterwards.
fn block_in_front(bench: &mut Bench, joint: JointId) -> PartId {
    let at = bench.session().worked(joint).expect("worked").at;
    let at_mm = [at.x, at.y, at.z].map(|length| length.nm() as f64 / 1e6);
    let ray = bench.ray_at(bench.seen_at(at_mm));
    let along: f64 = (0..3)
        .map(|axis| (at_mm[axis] - ray.origin_mm[axis]) * ray.direction[axis])
        .sum();
    let middle: [f64; 3] =
        std::array::from_fn(|axis| ray.origin_mm[axis] + ray.direction[axis] * along * 0.5);
    let block = bench
        .harness
        .state_mut()
        .session_mut()
        .add_from_library(&kerf_core::StockId::new("4x4"))
        .expect("a 4x4");
    // Whichever way it lies, a 4x4 holds the cube three and a half inches
    // on a side at its lowest corner: its middle is put on the line.
    let half = 44_450_000.0;
    for (axis, along) in [kerf_core::Axis::X, kerf_core::Axis::Y, kerf_core::Axis::Z]
        .into_iter()
        .zip(middle)
    {
        let corner = kerf_core::Length::from_nm((along * 1e6 - half).round() as i64);
        bench
            .harness
            .state_mut()
            .session_mut()
            .set_position(block, axis, corner)
            .expect("placed");
    }
    bench.press(egui::Key::Escape);
    bench.harness.run();
    block
}

/// A joint's mark behind a nearer part does not take the click or the
/// hover: a click on the block where the mark falls selects the block.
#[test]
fn a_mark_behind_a_nearer_part_does_not_take_the_click() {
    let (mut bench, _) = bench_on(
        "joints-mark-behind",
        &unjoined_case(MORTISE),
        Registry::builtin(),
    );
    let joint = join_with(&mut bench, "Mortise and tenon");
    let block = block_in_front(&mut bench, joint);
    let at = marks(&bench)[0].1;
    bench.harness.hover_at(at);
    bench.harness.run();
    assert_eq!(bench.app().view().hot_mark_words(), None);
    assert_eq!(bench.app().view().hovered(), Some(block));
    bench.click_at(at, egui::Modifiers::NONE);
    assert_eq!(bench.selected(), [block.get()]);
    assert_eq!(bench.session().current_joint(), None);
    picture(&mut bench, "9-a-mark-behind-a-block");

    // Taken away again, the mark takes the click.
    bench.press(egui::Key::Delete);
    bench.click_at(marks(&bench)[0].1, egui::Modifiers::NONE);
    assert_eq!(bench.session().current_joint(), Some(joint));
}

/// A mark that cannot be picked, its joint's part a ghost, does not light
/// up or show the hand: the pointer on it passes to the part under it, and
/// the click selects what the hover lit.
#[test]
fn a_mark_that_cannot_be_picked_does_not_take_the_hover() {
    let (mut bench, [rail, _]) = bench_on(
        "joints-mark-ghost",
        &unjoined_case(MORTISE),
        Registry::builtin(),
    );
    join_with(&mut bench, "Mortise and tenon");
    // The rail on a layer of its own, ghosted.
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    assert_eq!(bench.selected(), [rail.get()]);
    let session = bench.harness.state_mut().session_mut();
    let layer = session.add_layer().expect("a layer");
    session.move_selected_to_layer(layer).expect("moved");
    session
        .set_visibility(layer, kerf_core::Visibility::Ghosted)
        .expect("ghosted");
    bench.press(egui::Key::Escape);
    bench.harness.run();

    let at = marks(&bench)[0].1;
    bench.harness.hover_at(at);
    bench.harness.run();
    assert_eq!(bench.app().view().hot_mark_words(), None, "not lit");
    let lit = bench.app().view().hovered();
    bench.click_at(at, egui::Modifiers::NONE);
    assert_eq!(bench.session().current_joint(), None);
    assert_eq!(
        bench.selected(),
        lit.map(PartId::get).into_iter().collect::<Vec<_>>(),
        "the click selects what the hover lit"
    );
}

/// The mark of a joint that fits stands off the joint's point, so that it
/// does not cover the length handle at the rail's joined end; and where
/// the pointer is within reach of both, the handle wins the hover and the
/// click.
#[test]
fn a_handle_wins_over_a_mark() {
    let (mut bench, [rail, _]) = bench_on(
        "joints-mark-handle",
        &unjoined_case(MORTISE),
        Registry::builtin(),
    );
    let joint = join_with(&mut bench, "Mortise and tenon");
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    assert_eq!(bench.selected(), [rail.get()]);
    let mark = marks(&bench)[0].1;
    let handle = bench
        .app()
        .view()
        .handles_shown()
        .iter()
        .map(|(_, at)| egui::pos2(at[0], at[1]))
        .min_by(|one, other| one.distance(mark).total_cmp(&other.distance(mark)))
        .expect("the rail's handles");
    assert!(
        handle.distance(mark) > 15.0,
        "the mark stands clear of the handle"
    );
    picture(&mut bench, "10-a-fitting-mark-beside-a-length-handle");
    let between = handle + (mark - handle) * 0.5;
    assert!(between.distance(handle) <= crate::viewport::HANDLE_REACH);
    assert!(between.distance(mark) <= crate::viewport::MARK_REACH);
    bench.harness.hover_at(between);
    bench.harness.run();
    assert!(bench.app().view().hot_handle().is_some());
    assert_eq!(bench.app().view().hot_mark_words(), None);
    bench.click_at(between, egui::Modifiers::NONE);
    assert_eq!(bench.selected(), [rail.get()], "the click was the handle's");
    assert_eq!(bench.session().current_joint(), None);
    // On the mark itself, the joint.
    bench.click_at(mark, egui::Modifiers::NONE);
    assert_eq!(bench.session().current_joint(), Some(joint));
}

/// A bench whose rail is pushed an inch into its post, with the check's
/// answer for that on show.
fn clashing_bench(test: &str) -> (Bench, PartId) {
    let (mut bench, [rail, _]) = bench_on(test, &unjoined_case(MORTISE), Registry::builtin());
    let x = bench.session().position_of(rail).expect("a place").0.x;
    let into = kerf_core::Length::from_nm(x.nm() - 25_400_000);
    bench
        .harness
        .state_mut()
        .session_mut()
        .set_position(rail, kerf_core::Axis::X, into)
        .expect("moved");
    wait_for(&mut bench, "the clash", |bench| {
        bench.app().shaper().clashes_are_current()
            && bench
                .app()
                .shaper()
                .clashes()
                .is_some_and(|found| !found.found.is_empty())
    });
    (bench, rail)
}

/// A change that keeps a clash, a new name and then an undo and a redo,
/// keeps its notice in every frame until the new state's answer comes.
#[test]
fn a_clash_notice_stays_through_a_change_that_keeps_it() {
    let (mut bench, rail) = clashing_bench("joints-clash-stays");
    let clash = crate::panels::notices::CLASH;
    assert!(bench.mentions(clash));
    let changes: [&dyn Fn(&mut crate::session::Session); 3] = [
        &|session| session.rename_part(rail, "Top rail").expect("renamed"),
        &|session| {
            session.undo().expect("undone");
        },
        &|session| {
            session.redo().expect("done again");
        },
    ];
    for change in changes {
        change(bench.harness.state_mut().session_mut());
        let started = Instant::now();
        loop {
            bench.harness.step();
            assert!(bench.mentions(clash), "the notice is there in every frame");
            if bench.app().shaper().clashes_are_current() {
                break;
            }
            assert!(started.elapsed() < Duration::from_secs(60));
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    assert!(bench.says("Clash: Top rail and Post run into each other."));
}

/// The check that a late answer for a state that has passed is not shown:
/// with the clash on show, an answer from the round before saying there
/// is none is dropped, and the notice stays.
fn a_late_answer_for_a_passed_state_is_not_shown(bench: &mut Bench) -> bool {
    let round = bench.app().shaper().round();
    bench
        .harness
        .state_mut()
        .shaper_mut()
        .take(crate::shaper::Answer::Clashes(
            round - 1,
            kerf_joints::Clashes::default(),
        ));
    bench.harness.run();
    bench.mentions(crate::panels::notices::CLASH)
}

#[test]
fn a_late_answer_for_a_passed_state_is_dropped() {
    let (mut bench, _) = clashing_bench("joints-stale-dropped");
    assert!(a_late_answer_for_a_passed_state_is_not_shown(&mut bench));
}

/// With answers for passed states kept, the check above fails: the planted
/// fault it is shown to catch.
#[test]
fn a_late_answer_that_is_kept_is_caught() {
    let (mut bench, _) = clashing_bench("joints-stale-kept");
    bench.harness.state_mut().shaper_mut().fault = ShaperFault::KeepStale;
    assert!(!a_late_answer_for_a_passed_state_is_not_shown(&mut bench));
}

/// A fault in Kerf while a joined part's shape is worked out: the part has
/// the trouble mark and the notices say its shape could not be worked out.
/// Then the worker's thread ends: the notices say so, once, in plain words.
#[test]
fn a_fault_in_the_worker_is_said() {
    let (mut bench, [rail, _]) = bench_on(
        "joints-worker-fault",
        &unjoined_case(MORTISE),
        Registry::builtin(),
    );
    bench
        .app()
        .shaper()
        .plant(crate::shaper::WorkerFault::PanicInMeshes);
    join_with(&mut bench, "Mortise and tenon");
    bench.press(egui::Key::Escape);
    wait_for(&mut bench, "the fault", |bench| {
        bench.app().view().shapes_shown().troubled.contains(&rail)
    });
    assert!(bench.mentions("Rail is drawn as its plain box, because its shape"));
    assert!(bench.mentions("a fault in Kerf itself"));
    picture(&mut bench, "7-a-fault-in-working-out-a-shape");

    bench.app().shaper().plant(crate::shaper::WorkerFault::Die);
    wait_for(&mut bench, "the worker gone", |bench| {
        bench.app().shaper().gone()
    });
    assert_eq!(
        bench
            .harness
            .query_all_by_label(crate::shaper::WORKER_STOPPED)
            .count(),
        1,
        "said once"
    );
    // It is the first of the notices and wholly in sight: the strip grows
    // to hold what it says, as far as its limit, and what is under the
    // strip's lower edge is not read by anyone.
    let stopped = bench
        .harness
        .get_by_label(crate::shaper::WORKER_STOPPED)
        .rect();
    let heading = bench
        .harness
        .get_by_label(crate::panels::notices::HEADING)
        .rect();
    let layers = bench.harness.get_by_label("Layers").rect();
    assert!(
        heading.bottom() <= stopped.top() && stopped.top() - heading.bottom() < 8.0,
        "first under the heading: {heading:?}, {stopped:?}"
    );
    assert!(
        stopped.bottom() <= layers.top(),
        "in sight above the layers: {stopped:?}, {layers:?}"
    );
    for _ in 0..5 {
        bench.harness.step();
    }
    assert_eq!(
        bench
            .harness
            .query_all_by_label(crate::shaper::WORKER_STOPPED)
            .count(),
        1,
        "and only once, however many frames go by"
    );
    picture(&mut bench, "8-the-worker-has-stopped");
}

/// The sample workbench, with every joint's mark on its leader, its cut
/// parts drawn, and no mark lying on another.
#[test]
fn the_workbench_shows_a_mark_for_each_joint() {
    let mut bench = Bench::with_workbench("joints-workbench-marks");
    let joints = bench.session().document().joints().len();
    assert!(joints >= 2, "the sample is joined");
    wait_for(&mut bench, "the cut parts", |bench| {
        bench.app().shaper().waiting() == 0 && bench.app().view().shapes_shown().meshes.len() >= 2
    });
    let shown = marks(&bench);
    assert!(!shown.is_empty());
    assert!(
        shown.iter().all(|(_, _, fit)| *fit == Fit::Fits),
        "the sample's joints all fit"
    );
    picture(&mut bench, "11-the-workbench-with-its-marks");
}

/// A value typed and not yet made says so, not "set by you"; cleared, the
/// row says again what it said; made by Enter, it is set by you, and a new
/// value typed over it is only typed until Escape puts it back.
#[test]
fn a_typed_value_says_it_is_not_made_yet() {
    let (mut bench, _) = bench_on(
        "joints-typed-not-made",
        &unjoined_case(MORTISE),
        Registry::builtin(),
    );
    join_with(&mut bench, "Mortise and tenon");
    let label = first_length_label(&bench, MORTISE);
    let shown = bench.shown_in(label);
    let was = kerf_core::units::read(&shown, kerf_core::Units::FractionalInches)
        .expect("a length")
        .length;
    let typed = |less_64ths: i64| {
        kerf_core::units::show(
            kerf_core::Length::from_nm(was.nm() - less_64ths * 396_875),
            kerf_core::Units::FractionalInches,
        )
        .to_string()
    };
    assert!(!bench.says(joint::TYPED));
    bench.type_into(label, &typed(8));
    assert!(bench.says(joint::TYPED));
    assert!(!bench.says(joint::SET_BY_YOU), "not set until Enter");
    picture(&mut bench, "12-a-value-typed-and-not-made");
    bench.press(egui::Key::Escape);
    assert!(!bench.says(joint::TYPED));
    assert!(!bench.says(joint::SET_BY_YOU));

    bench.type_into(label, &typed(8));
    bench.press(egui::Key::Enter);
    assert!(bench.says(joint::SET_BY_YOU));
    assert!(!bench.says(joint::TYPED));
    bench.type_into(label, &typed(16));
    assert!(bench.says(joint::TYPED));
    assert!(!bench.says(joint::SET_BY_YOU));
    bench.press(egui::Key::Escape);
    assert!(bench.says(joint::SET_BY_YOU));
    assert!(!bench.says(joint::TYPED));
}

/// The panel says how the parts meet in words that fit them: the side of a
/// post of square section is a side, not an edge or a face.
#[test]
fn the_panel_says_how_the_parts_meet() {
    let (mut bench, _) = bench_on(
        "joints-meeting-words",
        &unjoined_case(MORTISE),
        Registry::builtin(),
    );
    join_with(&mut bench, "Mortise and tenon");
    assert!(bench.says("The end of Rail meets a side of Post, away from its ends."));
    picture(&mut bench, "13-how-a-rail-meets-a-square-post");
}

/// A half lap swapped through the panel's own button, as one step named
/// for it, and undone.
#[test]
fn a_joint_is_swapped_from_the_panel_and_undone() {
    let crossing = unjoined_case_where("half-lap", |name| name == "cross lap, two rails laid flat");
    let (mut bench, _) = bench_on("joints-swap", &crossing, Registry::builtin());
    let name = Registry::builtin().kind("half-lap").expect("a kind").name();
    let joint = join_with(&mut bench, name);
    let before = bench.session().document().clone();
    let meeting = |bench: &Bench| {
        bench
            .session()
            .document()
            .joint(joint)
            .expect("joint")
            .meeting
    };
    let first = meeting(&bench);
    assert!(bench.says(joint::SWAP));
    bench.click(joint::SWAP);
    assert_ne!(meeting(&bench), first, "read the other way round");
    assert!(
        bench
            .session()
            .undo_label()
            .is_some_and(|label| label.starts_with("Swap the parts of the joint")),
        "{:?}",
        bench.session().undo_label()
    );
    assert_eq!(
        bench.session().worked(joint).expect("worked").state,
        JointState::Fits
    );
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::Z);
    assert_eq!(bench.session().document(), &before);
    assert_eq!(meeting(&bench), first);
}

/// A joined pair selected by Shift+J and dragged moves together: both
/// parts by the same amount, the joint still fits, and one undo puts both
/// back.
#[test]
fn a_joined_pair_is_dragged_together() {
    let (mut bench, [rail, post]) = bench_on(
        "joints-drag-pair",
        &unjoined_case(MORTISE),
        Registry::builtin(),
    );
    let joint = join_with(&mut bench, "Mortise and tenon");
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    bench.press_with(egui::Modifiers::SHIFT, egui::Key::J);
    assert_eq!(bench.selected(), [rail.get(), post.get()]);
    let before = bench.session().document().clone();
    let place = |bench: &Bench, part| bench.session().position_of(part).expect("a place").0;
    let (rail_was, post_was) = (place(&bench, rail), place(&bench, post));

    let from = bench.place_of(post);
    let to = from + egui::vec2(60.0, 40.0);
    bench.hold_and_move(from, &[to], egui::Modifiers::NONE);
    bench.let_go(to);
    let (rail_now, post_now) = (place(&bench, rail), place(&bench, post));
    let by = |now: kerf_core::Point3, was: kerf_core::Point3| {
        [
            now.x.nm() - was.x.nm(),
            now.y.nm() - was.y.nm(),
            now.z.nm() - was.z.nm(),
        ]
    };
    assert_ne!(by(post_now, post_was), [0; 3], "the pair moved");
    assert_eq!(
        by(rail_now, rail_was),
        by(post_now, post_was),
        "by the same"
    );
    assert_eq!(
        bench.session().worked(joint).expect("worked").state,
        JointState::Fits
    );
    assert_eq!(bench.session().undo_label(), Some("Move 2 parts"));
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::Z);
    assert_eq!(bench.session().document(), &before, "one undo for both");
}

/// A part turned to a free angle is left out of the check for clashes,
/// and the notices say so.
#[test]
fn a_part_at_a_free_angle_is_said_to_be_left_out() {
    let (mut bench, [rail, _]) = bench_on(
        "joints-free-angle",
        &unjoined_case(MORTISE),
        Registry::builtin(),
    );
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    assert_eq!(bench.selected(), [rail.get()]);
    bench
        .harness
        .state_mut()
        .session_mut()
        .turn_selected(kerf_core::Axis::Z, kerf_core::Angle::from_degrees(30))
        .expect("turned");
    // The turn is the session's, not the window's: the check for it is asked
    // for in the next frame, and until it answers the last one is on show.
    bench.wait_for_the_shaper();
    assert_eq!(bench.app().shaper().clashes().expect("checked").left_out, 1);
    assert!(bench.says("One part turned to a free angle was not checked for clashes."));
}

/// The plan's flow for a leg. Joined, the post is made 6 in longer by its
/// Length field. The joint is worked out again from the post as it now is:
/// it still fits, its sizes are the ones it had (the rail meets the post
/// away from its ends, and 6 in more of post changes nothing about that),
/// the post's blank is 6 in longer, and the view draws a new mesh for it.
/// Then the project is saved and opened again through the dialog, and the
/// document, joint and all, is the one that was saved.
#[test]
fn a_leg_is_made_longer_and_the_joined_project_is_saved_and_opened() {
    let (mut bench, [rail, post]) = bench_on(
        "joints-leg-longer",
        &unjoined_case(MORTISE),
        Registry::builtin(),
    );
    let joint = join_with(&mut bench, "Mortise and tenon");
    wait_for(&mut bench, "the cut parts", |bench| {
        drawn_cut(bench, rail) && drawn_cut(bench, post)
    });
    let before = bench.session().worked(joint).expect("worked out").clone();
    assert_eq!(before.state, JointState::Fits);
    let first_mesh = bench.app().view().shapes_shown().meshes[&post].clone();
    let (was, units) = {
        let document = bench.session().document();
        (
            document.size_of(post).expect("a size").length,
            document.units(),
        )
    };
    let longer = Length::from_nm(was.nm() + 6 * Length::NM_PER_INCH);

    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    bench.press(egui::Key::PageDown);
    assert_eq!(bench.selected(), [post.get()]);
    bench.enter(
        properties::LENGTH,
        &kerf_core::units::show(longer, units).to_string(),
    );
    assert_eq!(
        bench
            .session()
            .document()
            .size_of(post)
            .expect("a size")
            .length,
        longer
    );
    let after = bench.session().worked(joint).expect("worked out");
    assert_eq!(after.state, JointState::Fits);
    assert_eq!(after.values, before.values);
    assert_eq!(
        bench
            .session()
            .shaped(post)
            .expect("worked out")
            .blank
            .length,
        longer
    );
    wait_for(&mut bench, "the longer post", |bench| {
        bench
            .app()
            .view()
            .shapes_shown()
            .meshes
            .get(&post)
            .is_some_and(|mesh| !Arc::ptr_eq(mesh, &first_mesh))
    });
    assert!(bench.app().view().shapes_shown().troubled.is_empty());
    picture(&mut bench, "14-a-leg-made-longer");

    // Saved to the file the project was opened from, which asks nothing; a
    // new project begun; and the file opened again through the dialog.
    assert!(bench.session().is_changed());
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::S);
    assert_eq!(bench.dialog(), &Dialog::None);
    assert!(!bench.session().is_changed());
    let file = bench
        .session()
        .path()
        .expect("opened from a file")
        .to_owned();
    let name = file
        .file_name()
        .and_then(|name| name.to_str())
        .expect("a name")
        .to_owned();
    let saved = bench.session().document().clone();
    assert_eq!(saved.joints().len(), 1);
    assert_eq!(kerf_io::load(&file).expect("the saved file opens"), saved);

    bench.choose("File", "New");
    assert!(bench.session().document().joints().is_empty());
    assert!(marks(&bench).is_empty());

    bench.choose("File", "Open\u{2026}");
    bench.click(&name);
    assert_eq!(bench.shown_in(NAME_FIELD), name);
    bench.click("Open");
    assert_eq!(bench.dialog(), &Dialog::None);
    assert_eq!(*bench.session().document(), saved);
    assert_eq!(
        bench.session().worked(joint).map(|worked| &worked.state),
        Some(&JointState::Fits)
    );
    let shown = marks(&bench);
    assert_eq!(shown.len(), 1);
    assert_eq!((shown[0].0, shown[0].2), (joint, Fit::Fits));
}

/// A notice goes between the press and the release of a click on a button
/// of the properties, and the click is not lost. The worker answers
/// whenever it is done, and a hand holds a button down for several frames,
/// so any click may meet this.
///
/// The answer that takes the notice away is handed to the app by hand,
/// after the frame of the press and before the frame of the release. egui
/// takes a click by the name of the widget that was pressed, and names a
/// widget by how many came before it. When the notices were counted before
/// the properties, the button had another name by the release, and the
/// click went to nothing.
#[test]
fn a_click_is_not_lost_when_a_notice_goes_while_the_button_is_down() {
    let (mut bench, rail) = clashing_bench("joints-click-as-a-notice-goes");
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    assert_eq!(bench.selected(), [rail.get()]);
    assert!(bench.mentions(crate::panels::notices::CLASH));
    assert_eq!(bench.parts().len(), 2);

    // With the notice in its strip the button may be partly under it, out
    // of the list's sight: a hand would scroll to it first. (Since the
    // toolbar took a row, it is.)
    bench
        .harness
        .get_by_label(&properties::delete_button(1))
        .scroll_to_me();
    bench.harness.run();
    let at = bench
        .harness
        .get_by_label(&properties::delete_button(1))
        .rect()
        .center();
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    bench.harness.hover_at(at);
    bench.harness.step();
    bench.harness.event(button(true));
    bench.harness.step();
    assert!(bench.mentions(crate::panels::notices::CLASH));

    let round = bench.app().shaper().round();
    bench
        .harness
        .state_mut()
        .shaper_mut()
        .take(crate::shaper::Answer::Clashes(
            round,
            kerf_joints::Clashes::default(),
        ));
    bench.harness.event(button(false));
    bench.harness.step();
    bench.harness.remove_cursor();
    bench.harness.run();

    assert!(
        !bench.mentions(crate::panels::notices::CLASH),
        "the notice went"
    );
    assert_eq!(bench.parts().len(), 1, "and the click was taken");
}
