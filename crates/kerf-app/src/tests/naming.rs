// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A kind's words that name the joint's parts: `{first}` and `{second}` in
//! a setting's label, its help and its choices, filled in by
//! `kerf_joints::naming` everywhere the window shows them.

use eframe::egui;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use kerf_core::{Document, JointId};
use kerf_joints::Registry;

use super::{Bench, Setup, keep};
use crate::app::Dialog;
use crate::chooser;
use crate::panels::joint;
use crate::test_folder::TestFolder;
use crate::test_kinds::{NAMED, named_registry, session_on, unjoined_case};

/// The app on `document`, with these kinds of joint.
fn bench_on(test: &str, document: &Document, registry: Registry) -> Bench {
    let folder = TestFolder::new(test);
    let (session, _) = session_on(&folder, document, registry);
    let mut bench = Bench::start(folder, session, Setup::default());
    bench.harness.run();
    bench
}

/// Keeps a picture of the whole window as it now is.
fn picture(bench: &mut Bench, name: &str) {
    bench.harness.run();
    let window = bench.window();
    if let Some(path) = keep(&format!("naming-{name}"), &window) {
        println!("kerf-app picture: {}", path.display());
    }
}

/// The butt case's two parts, renamed: the one its meeting names first
/// `first`, the other `second`. By the case's own order (a butt is found
/// with the part whose end meets first, and that is the case's first
/// part), the first in the file is the first of the meeting; the tests
/// hold it so once the joint is made.
fn named_parts(first: &str, second: &str) -> Document {
    let document = unjoined_case("butt");
    let mut contents = document.contents().clone();
    contents.parts[0].name = first.to_owned();
    contents.parts[1].name = second.to_owned();
    Document::new(contents).expect("the case with its parts renamed is a project")
}

/// Selects both parts by the keyboard, presses J and makes the joint of
/// the kind called `name`.
fn join_with(bench: &mut Bench, name: &str) -> JointId {
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    bench.press_with(egui::Modifiers::SHIFT, egui::Key::PageDown);
    assert_eq!(bench.session().selection().len(), 2);
    bench.press(egui::Key::J);
    bench.click_in_list(&chooser::kind_button(name));
    assert_eq!(bench.dialog(), &Dialog::None, "{name}");
    bench
        .session()
        .current_joint()
        .expect("the new joint is current")
}

/// The names of the joint's two parts in the order of its meeting.
fn meeting_names(bench: &Bench, joint: JointId) -> [String; 2] {
    let held = bench.session().document().joint(joint).expect("the joint");
    held.meeting
        .parts()
        .map(|part| bench.session().part_name(part))
}

/// Opens or closes the choice box of the setting with this label.
fn click_box(bench: &mut Bench, label: &str) {
    bench
        .harness
        .get_by_role_and_label(egui::Role::ComboBox, label)
        .click();
    bench.harness.run();
}

/// What the closed choice box of the setting with this label shows.
fn box_shows(bench: &Bench, label: &str) -> String {
    bench
        .harness
        .get_by_role_and_label(egui::Role::ComboBox, label)
        .value()
        .unwrap_or_default()
}

/// Every label, value and description in the window, as a screen reader
/// is given them.
fn all_words(bench: &Bench) -> Vec<String> {
    bench
        .harness
        .query_all(egui_kittest::kittest::By::new().predicate(|_| true))
        .flat_map(|node| {
            let node = node.accesskit_node();
            [node.label(), node.value(), node.description()]
        })
        .flatten()
        .collect()
}

/// Rests the pointer on the widget with these words until its tooltip
/// shows, and returns every word then in the window.
///
/// More than one thing in the window can carry the same words: a setting
/// named "Pegs" and the pegs in the lists' table. The pointer rests on each
/// in turn, and the words of all of them come back.
fn hover_words(bench: &mut Bench, name: &str) -> Vec<String> {
    let labelled = || {
        egui_kittest::kittest::By::new()
            .role(egui::Role::Label)
            .label(name)
    };
    let count = bench.harness.query_all(labelled()).count();
    assert!(count > 0, "nothing in the window is labelled {name:?}");
    let mut words = Vec::new();
    for place in 0..count {
        if let Some(node) = bench.harness.query_all(labelled()).nth(place) {
            node.hover();
        }
        for _ in 0..4 {
            bench.harness.step();
        }
        bench.harness.run();
        words.extend(all_words(bench));
        bench.harness.remove_cursor();
        bench.harness.run();
    }
    words
}

/// The made-up named kind, between a "Rail" and a "Stile". Its words,
/// filled by hand: the label "Glue on" holds neither word and stays; the
/// label "{first} to {second}" is "Rail to Stile"; the choices "Spread on
/// {first}" and "Spread on {second}" are "Spread on Rail" and "Spread on
/// Stile", the first shown in the closed box as the one worked out; the
/// help "Which board takes the glue, {first} or {second}." is "Which
/// board takes the glue, Rail or Stile."; the other help "The gap left
/// between Rail and Stile."; its Work out button "Work out Rail to
/// Stile again" once set (the label lowered before the names go in, so
/// that a label's first word is lowered and a part's name, here "Rail" at
/// the label's start, keeps its capital); the undo step of a choice
/// "Change glue on", and of the gap "Change Rail to Stile".
#[test]
fn a_kinds_words_name_the_joints_parts() {
    let mut bench = bench_on(
        "naming-by-hand",
        &named_parts("Rail", "Stile"),
        named_registry(),
    );
    let joint = join_with(&mut bench, NAMED);
    assert_eq!(meeting_names(&bench, joint), ["Rail", "Stile"]);
    picture(&mut bench, "1-the-made-up-panel");

    assert!(bench.says("Glue on"));
    assert!(bench.says("Rail to Stile"));
    assert_eq!(
        box_shows(&bench, "Glue on"),
        "Spread on Rail",
        "the closed box"
    );
    assert!(!bench.mentions("{"), "no brace in the panel");
    assert!(!bench.mentions("}"), "no brace in the panel");

    // The tooltips.
    let words = hover_words(&mut bench, "Glue on");
    assert!(
        words
            .iter()
            .any(|words| words == "Which board takes the glue, Rail or Stile."),
        "{words:?}"
    );
    let words = hover_words(&mut bench, "Rail to Stile");
    assert!(
        words
            .iter()
            .any(|words| words == "The gap left between Rail and Stile."),
        "{words:?}"
    );

    // The box opened shows both choices named.
    click_box(&mut bench, "Glue on");
    assert!(bench.says("Spread on Stile"), "the open box");
    assert!(!bench.mentions("{"), "no brace in the open box");
    picture(&mut bench, "2-the-box-open");
    bench.click("Spread on Stile");
    assert_eq!(bench.session().undo_label(), Some("Change glue on"));
    assert_eq!(box_shows(&bench, "Glue on"), "Spread on Stile", "chosen");

    // A length set: its undo step and its Work out button.
    bench.enter("Rail to Stile", "1/8");
    assert_eq!(bench.session().undo_label(), Some("Change Rail to Stile"));
    assert!(bench.says("Work out Rail to Stile again"));
    bench.click("Work out Rail to Stile again");
    assert_eq!(
        bench.session().undo_label(),
        Some("Work out Rail to Stile again")
    );
    assert!(!bench.mentions("{"), "no brace after the changes");
}

/// A part's name that is long, or holds a brace of its own, does not break
/// the panel. The brace is shown as typed, and not filled in: "{second}"
/// as the first part's name is not the second part's name. A long name
/// wraps in its box and its label, which stop at their widths (a choice
/// two fields wide, a name 130 points): a longer name makes the
/// panel no wider, and the view keeps its size.
#[test]
fn a_long_name_or_a_brace_in_a_name_does_not_break_the_panel() {
    let long = "Long apron along the front of the base cabinet, left of the drawer";
    let mut longer = bench_on(
        "naming-longer",
        &named_parts("{second} board", &format!("{long}, by the back door")),
        named_registry(),
    );
    join_with(&mut longer, NAMED);
    picture(&mut longer, "3-a-longer-name");
    let view = longer.view_rect();

    let mut bench = bench_on(
        "naming-long",
        &named_parts("{second} board", long),
        named_registry(),
    );
    let joint = join_with(&mut bench, NAMED);
    assert_eq!(meeting_names(&bench, joint), ["{second} board", long]);
    picture(&mut bench, "3-a-long-name-and-a-brace");
    assert_eq!(
        box_shows(&bench, "Glue on"),
        "Spread on {second} board",
        "shown as typed"
    );
    assert!(bench.says(&format!("{{second}} board to {long}")));
    assert_eq!(bench.view_rect(), view, "the panel is no wider");
    click_box(&mut bench, "Glue on");
    assert!(bench.says(&format!("Spread on {long}")));
    picture(&mut bench, "4-a-long-name-in-the-open-box");
    let width = bench.harness.ctx.content_rect().width();
    let open: Vec<egui::Rect> = bench
        .harness
        .query_all_by_label(&format!("Spread on {long}"))
        .map(|node| node.rect())
        .collect();
    assert!(!open.is_empty());
    for rect in open {
        assert!(rect.right() <= width, "{rect:?} past {width}");
    }
}

/// Every kind in the registry, on its first case and on the case of each
/// of its named entries, joint made current: no word of the panel holds a
/// brace, nor any choice's box opened, nor the tooltip of any setting
/// whose words hold `{first}` or `{second}`. The tongue and groove and the
/// bridle are pictured to be looked at.
#[test]
fn no_kind_shows_a_brace() {
    let registry = Registry::builtin();
    for kind in registry.kinds() {
        let cases = kind.cases();
        let mut wanted = vec![0];
        wanted.extend(kind.variants().iter().map(|variant| variant.case));
        wanted.sort_unstable();
        wanted.dedup();
        for place in wanted {
            let case = &cases[place];
            let mut bench = bench_on(
                &format!("naming-walk-{}-{place}", kind.key()),
                &case.document,
                Registry::builtin(),
            );
            let joint = bench.session().document().joints()[0].id;
            bench
                .harness
                .state_mut()
                .session_mut()
                .select_joint(joint)
                .expect("the case's joint can be picked");
            bench.harness.run();
            let what = format!("{} / {}", kind.key(), case.name);
            assert!(
                bench.says(&joint::heading(kind.name())),
                "{what}: its panel"
            );
            let braced = |words: &[String]| {
                words
                    .iter()
                    .find(|words| words.contains(['{', '}']))
                    .cloned()
            };
            assert_eq!(braced(&all_words(&bench)), None, "{what}");
            let names = meeting_names(&bench, joint);
            let named = |text: &str| kerf_joints::naming(text, [&names[0], &names[1]]).into_owned();
            for param in kind.params() {
                let choices = match param.kind {
                    kerf_joints::ParamKind::Choice(choices) => choices,
                    _ => &[],
                };
                let holds = |text: &str| text.contains(['{', '}']);
                if !(holds(param.label)
                    || holds(param.help)
                    || choices.iter().any(|choice| holds(choice.label)))
                {
                    continue;
                }
                let label = named(param.label);
                if !bench.says(&label) {
                    // Not shown where it does not apply.
                    assert!(param.only_where_it_applies, "{what}: {label}");
                    continue;
                }
                let words = hover_words(&mut bench, &label);
                assert_eq!(braced(&words), None, "{what}: {label}'s tooltip");
                assert!(
                    words.contains(&named(param.help)),
                    "{what}: {label}'s tooltip: {words:?}"
                );
                if !choices.is_empty() {
                    click_box(&mut bench, &label);
                    let words = all_words(&bench);
                    assert_eq!(braced(&words), None, "{what}: {label}'s box");
                    for choice in choices {
                        assert!(words.contains(&named(choice.label)), "{what}: {label}");
                    }
                    if matches!(kind.key(), "tongue-and-groove" | "bridle") {
                        picture(&mut bench, &format!("5-{}-{place}-open", kind.key()));
                    }
                    click_box(&mut bench, &label);
                }
            }
            if matches!(kind.key(), "tongue-and-groove" | "bridle") {
                picture(&mut bench, &format!("5-{}-{place}", kind.key()));
            }
        }
    }
}
