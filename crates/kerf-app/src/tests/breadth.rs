// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Milestone 4 in the window: what a joint brings with it drawn in the
//! view and said in its panel (`docs/adr/0020-what-a-joint-brings-with-it.md`),
//! a kind's named entries in the chooser, and joining several parts at once
//! (`docs/adr/0021-the-library-and-joining-several.md`).
//!
//! The kinds with entries and accessories are made up (`test_kinds`): the
//! built-in registry has none yet. Joining several parts uses the built-in
//! groove and mortise and tenon. Each flow ends with a picture of the
//! window, kept if `KERF_TEST_IMAGE_DIR` names a folder.

use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use kerf_core::{Document, PartId, Value};
use kerf_joints::Registry;

use super::{Bench, Setup, keep};
use crate::app::Dialog;
use crate::chooser::{self, DOES_NOT_FIT};
use crate::joint_pictures::picture_key;
use crate::panels::joint::BRINGS;
use crate::test_folder::TestFolder;
use crate::test_kinds::{
    FOUR_PEGS, FOUR_PEGS_ABOUT, PEGGED, WIDE_GAP, framed_panel, legs_and_aprons,
    panel_in_four_members, pegged_registry, session_on, unjoined_case,
};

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
    if let Some(path) = keep(&format!("breadth-{name}"), &window) {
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

/// Selects both parts of a two-part project by the keyboard.
fn select_both(bench: &mut Bench) {
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    bench.press_with(egui::Modifiers::SHIFT, egui::Key::PageDown);
    assert_eq!(bench.session().selection().len(), 2);
}

/// Waits until the worker has drawn the picture of every kind in the
/// registry, and of each of their named entries.
fn wait_for_the_kinds_pictures(bench: &mut Bench) {
    let keys: Vec<String> = bench
        .session()
        .registry()
        .kinds()
        .flat_map(crate::joint_pictures::pictures_of)
        .map(|(key, _)| key)
        .collect();
    wait_for(bench, "the pictures of the kinds", |bench| {
        keys.iter().all(|key| bench.app().has_joint_picture(key))
    });
    assert!(!bench.mentions(chooser::DRAWING));
}

/// Whether the chooser's button with these words can be pressed.
fn enabled(bench: &Bench, name: &str) -> bool {
    !bench
        .harness
        .get_by_label(&chooser::kind_button(name))
        .accesskit_node()
        .is_disabled()
}

/// How many accessories the view was last handed, and for which parts.
fn accessories_shown(bench: &Bench) -> Vec<PartId> {
    bench
        .app()
        .view()
        .shapes_shown()
        .accessories
        .iter()
        .map(|accessory| accessory.part)
        .collect()
}

/// The made-up pegged joint brings a peg for each of its pins, two by
/// default, in its first part, and a screw with no shape. Joined through
/// the chooser, the two pegs are meshed by the worker and drawn with that
/// part: two more items with its number, so a click on one is a click on
/// it. In X-ray they show inside it; hidden, they go with it; Undo takes
/// them away with the joint.
#[test]
fn pegs_are_drawn_with_the_part_they_sit_in() {
    let mut bench = bench_on("breadth-pegs", &unjoined_case("butt"), pegged_registry());
    select_both(&mut bench);
    bench.press(egui::Key::J);
    bench.click_in_list(&chooser::kind_button(PEGGED));
    let joint = bench
        .session()
        .current_joint()
        .expect("the new joint is current");
    let [first, second] = bench
        .session()
        .document()
        .joint(joint)
        .expect("the joint")
        .meeting
        .parts();
    wait_for(&mut bench, "the pegs' meshes", |bench| {
        accessories_shown(bench).len() == 2
    });
    assert_eq!(accessories_shown(&bench), [first, first]);
    let items = |bench: &Bench, part: PartId| {
        bench
            .scene()
            .items
            .iter()
            .filter(|item| item.id == part.get())
            .count()
    };
    assert_eq!((items(&bench, first), items(&bench, second)), (3, 1));
    // The screw is counted in the panel and not drawn.
    assert!(bench.says(BRINGS));
    assert!(bench.mentions("2 pegs, 3/8\" x 3/8\" x "));
    assert!(bench.says("1 screw, 1 1/4\" long, bought"));
    picture(&mut bench, "1-pegs-in-a-butt-joint");

    bench.press(egui::Key::R);
    picture(&mut bench, "2-pegs-in-x-ray");
    bench.press(egui::Key::R);

    // Hidden with their part.
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    if !bench.session().selection().contains(&first) {
        bench.press(egui::Key::PageDown);
    }
    assert_eq!(
        bench
            .session()
            .selection()
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [first]
    );
    bench.press(egui::Key::H);
    assert_eq!(items(&bench, first), 0);
    bench.press_with(egui::Modifiers::SHIFT, egui::Key::H);
    assert_eq!(items(&bench, first), 3);

    bench.press_with(egui::Modifiers::COMMAND, egui::Key::Z);
    assert!(bench.session().document().joints().is_empty());
    assert!(accessories_shown(&bench).is_empty());
    assert!(!bench.mentions(BRINGS));
}

/// The words of the one label in the window that starts with `start`.
fn label_starting(bench: &Bench, start: &str) -> String {
    let found: Vec<String> = bench
        .harness
        .query_all_by_label_contains(start)
        .filter_map(|node| {
            let node = node.accesskit_node();
            let words = if node.role() == egui::Role::Label {
                node.value()
            } else {
                node.label()
            }?;
            words.starts_with(start).then_some(words)
        })
        .collect();
    assert_eq!(found.len(), 1, "one label starts with {start:?}: {found:?}");
    found[0].clone()
}

/// What the made-up pegged joint brings is drawn under the lists: its two
/// pegs, made, under the cut list as "Also make", and its screw, bought,
/// under the shopping list as "Hardware", each with the notes `kerf-io`
/// gives. The size the joint's panel gives a peg is the very words the
/// cut list gives it, since both are `kerf-io`'s.
#[test]
fn the_lists_say_what_the_joints_bring() {
    use kerf_io::shop::words;

    use crate::shop::Page;

    let mut bench = bench_on("breadth-lists", &unjoined_case("butt"), pegged_registry());
    select_both(&mut bench);
    bench.press(egui::Key::J);
    bench.click_in_list(&chooser::kind_button(PEGGED));
    // The panel: "2 pegs, <size>, made from offcuts".
    let line = label_starting(&bench, "2 pegs, ");
    let size = line
        .strip_prefix("2 pegs, ")
        .and_then(|rest| rest.strip_suffix(", made from offcuts"))
        .expect("the panel's line of pegs")
        .to_owned();
    assert!(size.starts_with("3/8\" x 3/8\" x "), "{size}");
    assert!(
        bench.says(words::FLAT_SIZE),
        "the panel says which size is which"
    );

    bench.show_page(Page::CutList);
    assert!(bench.says(words::ALSO_MAKE));
    for heading in ["Quantity", "What", "Size", "Sits in"] {
        assert!(bench.reads(heading), "{heading}");
    }
    assert!(bench.reads(&words::named("peg", 2)));
    assert!(bench.reads(&size), "the cut list gives the panel's size");
    assert!(bench.reads(words::FROM_OFFCUTS));
    assert!(bench.reads(words::FLAT_SIZE));
    assert!(!bench.says(words::HARDWARE));
    picture(&mut bench, "11-also-make-under-the-cut-list");

    bench.show_page(Page::ShoppingList);
    assert!(bench.says(words::HARDWARE));
    assert!(bench.reads("Screw"));
    assert!(bench.reads("1 1/4\" long"));
    assert!(!bench.says(words::ALSO_MAKE));
    picture(&mut bench, "12-hardware-under-the-shopping-list");

    // Undo takes the joint away, and what it brought goes from the lists.
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::Z);
    assert!(!bench.says(words::HARDWARE));
    bench.show_page(Page::CutList);
    assert!(!bench.says(words::ALSO_MAKE));
}

/// At the window's smallest, 960 points across, the lists have the 320
/// points between the library's 300 and the properties' 340
/// (`gallery::the_window_at_its_smallest`). "Also make" fits in them: every
/// cell of it lies between 300 and 620, and the pegs' size wraps after an
/// `x`, each measure whole, rather than push the table out sideways.
#[test]
fn also_make_fits_a_narrow_window() {
    use kerf_io::shop::words;

    use crate::shop::Page;

    let mut bench = bench_on(
        "breadth-narrow-lists",
        &unjoined_case("butt"),
        pegged_registry(),
    );
    bench
        .harness
        .set_size(egui::Vec2::from(crate::SMALLEST_SIZE));
    bench.harness.run();
    select_both(&mut bench);
    bench.press(egui::Key::J);
    bench.click_in_list(&chooser::kind_button(PEGGED));
    let size = label_starting(&bench, "2 pegs, ")
        .strip_prefix("2 pegs, ")
        .and_then(|rest| rest.strip_suffix(", made from offcuts"))
        .expect("the panel's line of pegs")
        .to_owned();
    bench.show_page(Page::CutList);
    assert!(bench.says(words::ALSO_MAKE));
    picture(&mut bench, "13-also-make-in-a-narrow-window");

    let read = |node: &egui_kittest::kittest::AccessKitNode<'_>| {
        if node.role() == egui::Role::Label {
            node.value()
        } else {
            node.label()
        }
    };
    let cells: Vec<(String, egui::Rect)> = bench
        .harness
        .query_all(egui_kittest::kittest::By::new().predicate(move |node| {
            read(node).is_some_and(|words| {
                let plain = words.replace('\u{a0}', " ");
                ["Quantity", "Size", "Sits in", "Pegs"].contains(&plain.as_str())
                    || plain == size
                    || plain.starts_with("Rail (")
                    || plain == words::FROM_OFFCUTS
                    || plain == words::FLAT_SIZE
            })
        }))
        .map(|node| {
            (
                read(&node.accesskit_node()).unwrap_or_default(),
                node.rect(),
            )
        })
        // The joint's panel on the right says the flat size's note too.
        .filter(|(_, rect)| rect.left() < 620.0)
        .collect();
    // The headings, the peg's line of four cells, and the two notes under
    // it, which wrap to the panel's width though the cut list above it is
    // wider and scrolls sideways.
    assert!(cells.len() >= 8, "{cells:?}");
    for (words, rect) in &cells {
        assert!(
            rect.left() >= 300.0 && rect.right() <= 620.0,
            "{words:?} lies at {rect:?}"
        );
    }
}

/// The joint's panel for the kinds with the most settings, each joint made
/// through the chooser from the real registry: a through dovetail, pocket
/// screws, and a loose tenon bought. Each panel is pictured to be looked at,
/// and each shows every setting its kind declares with its label whole.
#[test]
fn the_panels_of_kinds_with_many_settings() {
    let registry = Registry::builtin();
    let wanted: [(&str, Option<usize>); 3] = [
        ("dovetail", None),
        ("pocket-screw", None),
        ("loose-tenon", Some(0)),
    ];
    for (key, entry) in wanted {
        let kind = registry.kind(key).expect("a built-in kind");
        let name = entry.map_or(kind.name(), |place| kind.variants()[place].name);
        let mut bench = bench_on(
            &format!("breadth-panel-{key}"),
            &unjoined_case(key),
            Registry::builtin(),
        );
        select_both(&mut bench);
        bench.press(egui::Key::J);
        bench.click_in_list(&chooser::kind_button(name));
        assert_eq!(bench.dialog(), &Dialog::None, "{name}");
        let joint = bench.session().current_joint().expect("a joint");
        let held = bench.session().document().joint(joint).expect("it").clone();
        assert_eq!(held.kind, key);
        picture(&mut bench, &format!("14-the-panel-of-{key}"));
        // What it brings is said in the panel as the shopping list says
        // it: where more than one of a label comes, its name, before any
        // comma, is made plural by the lists' own rule.
        let accessories = bench
            .session()
            .worked(joint)
            .and_then(|worked| worked.result.as_ref())
            .map(|result| result.accessories.clone())
            .unwrap_or_default();
        let units = bench.session().document().units();
        for line in crate::panels::joint::brought_lines(&accessories, units) {
            assert!(bench.says(&line), "{name}: {line}");
        }
        for accessory in &accessories {
            let count = accessories
                .iter()
                .filter(|other| other.label == accessory.label)
                .count();
            if count > 1 {
                let named = format!(
                    "{count} {}, ",
                    kerf_io::shop::words::plural(accessory.label)
                );
                assert!(bench.mentions(&named), "{name}: {named}");
            }
        }
        for param in kind.params() {
            if param.only_where_it_applies {
                continue;
            }
            assert!(bench.says(param.label), "{name}: {}", param.label);
        }
    }
}

/// Two pocket screws, typed into "How many": the panel names them by the
/// lists' rule, plural on the name before the first comma ("2 pocket
/// screws, #7 fine thread, Maxi-Loc head"), and not at the end of the
/// whole label, as the CSV's hardware row does; the window's shopping list
/// names the same label in its "What" column.
#[test]
fn two_pocket_screws_are_named_as_the_shopping_list_names_them() {
    use kerf_io::shop::words;

    use crate::shop::Page;

    let mut bench = bench_on(
        "breadth-two-screws",
        &unjoined_case("pocket-screw"),
        Registry::builtin(),
    );
    select_both(&mut bench);
    bench.press(egui::Key::J);
    bench.click_in_list(&chooser::kind_button("Pocket screws"));
    let joint = bench.session().current_joint().expect("a joint");
    bench.enter("How many", "2");
    let accessories = bench
        .session()
        .worked(joint)
        .and_then(|worked| worked.result.as_ref())
        .map(|result| result.accessories.clone())
        .unwrap_or_default();
    assert_eq!(accessories.len(), 2);
    let label = accessories[0].label;
    assert!(label.contains(", "), "a label with a comma: {label}");
    let line = label_starting(&bench, &format!("2 {}, ", words::plural(label)));
    assert!(line.starts_with("2 pocket screws, "), "{line}");
    assert!(!line.contains("heads,"), "{line}");
    picture(&mut bench, "15-two-pocket-screws-in-the-panel");

    bench.show_page(Page::ShoppingList);
    assert!(bench.says(words::HARDWARE));
    // The window's table counts in a column of its own and names the label
    // beside it as every list does, plural for two: "2", "Pocket screws, #7
    // fine thread, Maxi-Loc head". The words after the name are the panel's.
    assert!(
        bench.reads(&words::named(label, 2)),
        "the shopping list's row"
    );
    picture(&mut bench, "16-two-pocket-screws-on-the-shopping-list");
}

/// A click on a peg's end, where it stands proud of its part's face, is a
/// click on the part: the ray meets the peg first, and the part is
/// selected.
#[test]
fn a_click_on_a_peg_picks_its_part() {
    let mut bench = bench_on(
        "breadth-peg-click",
        &unjoined_case("butt"),
        pegged_registry(),
    );
    select_both(&mut bench);
    bench.press(egui::Key::J);
    bench.click_in_list(&chooser::kind_button(PEGGED));
    let joint = bench.session().current_joint().expect("a joint");
    let first = bench
        .session()
        .document()
        .joint(joint)
        .expect("it")
        .meeting
        .parts()[0];
    wait_for(&mut bench, "the pegs' meshes", |bench| {
        accessories_shown(bench).len() == 2
    });
    // And every other shape the joint changed, so that the scene the click
    // is aimed at is the one it lands in.
    bench.wait_for_the_shaper();
    // Each peg item is its part's item in all but its mesh: the ray to
    // the middle of a peg's mesh, where the view shows it, is picked as
    // the part.
    let scene = bench.scene().clone();
    let peg = scene
        .items
        .iter()
        .filter(|item| item.id == first.get())
        .nth(1)
        .expect("a peg");
    let (low, high) = peg.mesh.bounds().expect("the peg has a shape");
    // The middle of the end that faces the eye, in its part's frame: the
    // peg runs through the thickness, along the part's Y, and stands proud
    // of both faces. The pointer over that end meets the peg there, first,
    // and the peg is picked as its part.
    let (proud, world, at) = [low[1], high[1]]
        .into_iter()
        .find_map(|proud| {
            let end = [
                f64::midpoint(low[0], high[0]),
                proud,
                f64::midpoint(low[2], high[2]),
            ];
            let world = peg.placement.apply(end);
            let at = bench.seen_at(world);
            let hit = scene.pick(&bench.ray_at(at))?;
            let away = (0..3)
                .map(|axis| (hit.point_mm[axis] - world[axis]).powi(2))
                .sum::<f64>()
                .sqrt();
            (away < 0.5 && hit.id == first.get()).then_some((proud, world, at))
        })
        .expect("one end of the peg faces the eye and is picked as its part");
    bench.press(egui::Key::Escape);
    bench.click_at(at, egui::Modifiers::NONE);
    assert_eq!(
        bench
            .session()
            .selection()
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [first]
    );

    // The tape measure is laid on parts: over the peg's end it catches
    // the part, not the peg. Everything on the peg's proud end, its middle
    // and its four corners, stands 1/4 in proud of any face or corner of
    // the part, so the tape catches none of them.
    bench.press(egui::Key::M);
    bench.move_to(at);
    let caught = bench.app().view().caught_shown();
    let on_the_end: Vec<[f64; 3]> = [[low[0], low[2]], [low[0], high[2]], [high[0], low[2]]]
        .into_iter()
        .chain([[high[0], high[2]]])
        .map(|[x, z]| peg.placement.apply([x, proud, z]))
        .chain([world])
        .collect();
    if let Some(caught) = caught {
        let point = kerf_geom::point_mm(caught.point);
        for place in &on_the_end {
            let away = (0..3)
                .map(|axis| (point[axis] - place[axis]).powi(2))
                .sum::<f64>()
                .sqrt();
            assert!(away > 1.0, "the tape caught the peg at {point:?}");
        }
    }
    bench.press(egui::Key::Escape);
}

/// The chooser lists the made-up pegged kind and then its two named
/// entries, each with its own name, words and picture: four pegs fits,
/// and a wide gap does not, and says why. Choosing four pegs makes a
/// joint of the kind with four pins set, named for the entry, with four
/// pegs in the view and in its panel.
#[test]
fn the_chooser_lists_a_kinds_named_entries() {
    let mut bench = bench_on("breadth-entries", &unjoined_case("butt"), pegged_registry());
    select_both(&mut bench);
    bench.press(egui::Key::J);
    assert!(matches!(bench.dialog(), Dialog::Join { .. }));
    assert!(enabled(&bench, PEGGED));
    assert!(enabled(&bench, FOUR_PEGS));
    assert!(!enabled(&bench, WIDE_GAP));
    assert!(bench.says(FOUR_PEGS_ABOUT));
    // The kind's gap reaches at most an inch, so the entry's two inches is
    // wrong, in the kind's own words.
    assert!(bench.mentions(&format!("{DOES_NOT_FIT} The made-up gap is more than")));
    let keys = [
        picture_key("made-up-pegged", None),
        picture_key("made-up-pegged", Some(0)),
    ];
    wait_for(
        &mut bench,
        "the pictures of the kind and its entry",
        |bench| keys.iter().all(|key| bench.app().has_joint_picture(key)),
    );
    // The made-up anything and the made-up never give no case to draw:
    // their frames say they have no picture, and do not wait for one that
    // never comes. The pegged kind's frames hold their pictures, so these
    // are the only two. The made-up never does not fit, so it is in
    // the fold, which is opened to see it.
    bench.click_unfit();
    wait_for(&mut bench, "every frame to be answered", |bench| {
        !bench.mentions(chooser::DRAWING)
    });
    assert_eq!(
        bench
            .harness
            .query_all_by_label(chooser::NO_PICTURE)
            .count(),
        2
    );
    picture(&mut bench, "3-a-kinds-named-entries");

    bench.click_in_list(&chooser::kind_button(FOUR_PEGS));
    assert_eq!(bench.dialog(), &Dialog::None);
    let joint = bench.session().current_joint().expect("a joint");
    let held = bench.session().document().joint(joint).expect("it").clone();
    assert_eq!(held.kind, "made-up-pegged");
    assert_eq!(held.setting("pins"), Some(&Value::Count(4)));
    assert!(
        bench
            .session()
            .undo_label()
            .is_some_and(|label| label.ends_with(": made-up four pegs")),
        "{:?}",
        bench.session().undo_label()
    );
    assert!(bench.status().contains(": made-up four pegs."));
    wait_for(&mut bench, "four pegs", |bench| {
        accessories_shown(bench).len() == 4
    });
    assert!(bench.mentions("4 pegs, 3/8\" x 3/8\" x "));
    picture(&mut bench, "4-four-pegs-and-their-panel");
}

/// Selects every part, by Ctrl+A, opens the chooser for them all, and
/// waits until its worker has found where each joint fits.
fn join_all(bench: &mut Bench) {
    bench.press(egui::Key::Escape);
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::A);
    bench.press(egui::Key::J);
    assert!(
        matches!(bench.dialog(), Dialog::JoinSeveral { .. }),
        "{:?} with {} selected: {}",
        bench.dialog(),
        bench.session().selection().len(),
        bench.status()
    );
    bench.wait_for_the_places();
}

/// A panel with four members round it, every part selected: Join opens the
/// chooser for all of them, which says they meet in four places. The
/// groove fits all four; choosing it makes the four joints in one step,
/// says so, and one Undo takes all four away. Done again, the chooser
/// says the four are joined and the groove has nowhere left to go.
#[test]
fn a_panel_is_grooved_on_all_four_edges_in_one_step() {
    let mut bench = bench_on(
        "breadth-panel",
        &panel_in_four_members(),
        Registry::builtin(),
    );
    join_all(&mut bench);
    assert!(bench.says(&chooser::several_heading(5)));
    assert!(bench.mentions("These parts meet in 4 places with no joint yet."));
    assert!(enabled(&bench, "Groove"));
    assert!(bench.says(&chooser::fits_count(4, 4)));
    wait_for_the_kinds_pictures(&mut bench);
    picture(&mut bench, "5-joining-a-panel-and-four-members");
    bench.click_in_list(&chooser::kind_button("Groove"));
    assert_eq!(bench.dialog(), &Dialog::None);
    let joints = bench.session().document().joints();
    assert_eq!(joints.len(), 4);
    let panel = PartId::new(1);
    assert!(
        joints
            .iter()
            .all(|joint| joint.kind == "groove" && joint.meeting.parts().contains(&panel))
    );
    assert_eq!(
        bench.status(),
        "Made 4 joints: groove. Every place where two of them meet is joined. Undo \
         takes them all away."
    );
    assert_eq!(
        bench.session().undo_label(),
        Some("Join 5 parts: groove at 4 meetings")
    );
    picture(&mut bench, "6-a-panel-grooved-on-four-edges");

    bench.press_with(egui::Modifiers::COMMAND, egui::Key::Z);
    assert!(bench.session().document().joints().is_empty());
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::Y);
    assert_eq!(bench.session().document().joints().len(), 4);
    join_all(&mut bench);
    assert!(
        bench.mentions("Every place where two of these parts meet has a joint already, 4 in all.")
    );
    assert!(
        bench
            .harness
            .query_by_label(&chooser::kind_button("Groove"))
            .is_none(),
        "nothing is left to join, so no kind is listed"
    );
    bench.press(egui::Key::Escape);
    assert_eq!(bench.dialog(), &Dialog::None);
}

/// A panel in a door frame whose rails run between its stiles, every part
/// selected: eight places. The groove fits the panel on all four members,
/// four of the eight: its ends on the rails, and its long edges on the
/// stiles as a stopped groove, since along a stile the panel stops short of
/// the stile's ends. A rail's end on a stile's edge is open at the stile's
/// end, which is a rabbet. The chooser says "Fits 4 of 8" and quotes the
/// reason the other four give, the rabbet, with the place it is quoted from.
/// Joined, the four corners are left, and their parts, the stiles and the
/// rails and not the panel, are selected.
#[test]
fn a_kind_that_fits_some_places_says_why_not_at_the_others() {
    let mut bench = bench_on("breadth-door", &framed_panel(), Registry::builtin());
    join_all(&mut bench);
    assert!(bench.mentions("These parts meet in 8 places with no joint yet."));
    assert!(bench.says(&chooser::fits_count(4, 8)));
    assert!(bench.says(
        "At the other 4, as at Left stile and Bottom rail: This housing is open at the \
         end of Left stile: that is a rabbet."
    ));
    // The picture is taken once the worker has drawn every kind's: taken
    // before, the frames say they are being drawn.
    wait_for_the_kinds_pictures(&mut bench);
    picture(&mut bench, "5b-joining-a-door-frame");
    bench.click_in_list(&chooser::kind_button("Groove"));
    assert_eq!(bench.session().document().joints().len(), 4);
    assert_eq!(
        bench.status(),
        "Made 4 joints: groove. Undo takes them all away. 4 places where two of them \
         meet are left without a joint. The 4 parts at them are selected: press J to join \
         them another way."
    );
}

/// The panel in its four members, every part selected, joined with the
/// mortise and tenon: it fits the rails, whose ends meet the panel's, and
/// not the stiles, which meet the panel's edges. The two places left are
/// named, and their three parts, the panel and its stiles, are left
/// selected; J then offers what fits at just those two places.
#[test]
fn the_places_left_without_a_joint_are_named_and_selected() {
    let mut bench = bench_on(
        "breadth-left",
        &panel_in_four_members(),
        Registry::builtin(),
    );
    join_all(&mut bench);
    bench.click_in_list(&chooser::kind_button("Mortise and tenon"));
    assert_eq!(bench.session().document().joints().len(), 2);
    assert_eq!(
        bench.status(),
        "Made 2 joints: mortise and tenon. Undo takes them all away. Left without a \
         joint: Panel and Left stile; Panel and Right stile. Their 3 parts are selected: press \
         J to join them another way."
    );
    let names: Vec<String> = bench
        .session()
        .selection()
        .iter()
        .map(|part| bench.session().part_name(*part))
        .collect();
    assert_eq!(names, ["Panel", "Left stile", "Right stile"]);
    picture(&mut bench, "9-the-places-left-are-selected");

    bench.press(egui::Key::J);
    assert!(matches!(bench.dialog(), Dialog::JoinSeveral { .. }));
    bench.wait_for_the_places();
    assert!(bench.says(&chooser::several_heading(3)));
    assert!(bench.mentions("These parts meet in 2 places with no joint yet."));
    // A choice for other parts starts at the top of its list, though the
    // last one was scrolled down to the mortise and tenon: the first
    // kind's button stands below the words above the list, not scrolled
    // up behind them.
    let words = bench
        .harness
        .get_by_label_contains("These parts meet in 2 places")
        .rect();
    let first = bench
        .harness
        .get_by_label(&chooser::kind_button("Butt"))
        .rect();
    assert!(
        first.top() > words.bottom(),
        "the list starts at its top: {first:?} under {words:?}"
    );
    picture(&mut bench, "10-joining-what-is-left");
    bench.press(egui::Key::Escape);
}

/// The workbench's four legs and four aprons, every part selected: one
/// choice of the mortise and tenon makes all eight, as one step.
#[test]
fn four_legs_and_four_aprons_are_tenoned_by_one_choice() {
    let mut bench = bench_on("breadth-bench", &legs_and_aprons(), Registry::builtin());
    join_all(&mut bench);
    assert!(bench.mentions("These parts meet in 8 places with no joint yet."));
    assert!(bench.says(&chooser::fits_count(8, 8)));
    bench.click_in_list(&chooser::kind_button("Mortise and tenon"));
    let joints = bench.session().document().joints();
    assert_eq!(joints.len(), 8);
    assert!(joints.iter().all(|joint| joint.kind == "mortise-and-tenon"));
    assert_eq!(
        bench.status(),
        "Made 8 joints: mortise and tenon. Every place where two of them meet is \
         joined. Undo takes them all away."
    );
    picture(&mut bench, "7-eight-tenons-in-one-step");
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::Z);
    assert!(bench.session().document().joints().is_empty());
}

/// Parts where no two meet: the chooser says so, and no kind can be
/// chosen.
#[test]
fn parts_where_no_two_meet_offer_nothing_to_join() {
    let mut document = legs_and_aprons();
    let mut contents = document.contents().clone();
    contents.parts.retain(|part| part.name == "Leg");
    document = Document::new(contents).expect("four legs");
    let mut bench = bench_on("breadth-apart", &document, Registry::builtin());
    join_all(&mut bench);
    assert!(bench.says(&chooser::several_heading(4)));
    assert!(bench.mentions("No two of these parts meet, so there is nothing to join."));
    // No kind is listed, since none could be chosen: the words and Cancel
    // are all the dialog holds.
    for kind in bench.session().registry().kinds().map(|kind| kind.name()) {
        assert!(
            bench
                .harness
                .query_by_label(&chooser::kind_button(kind))
                .is_none(),
            "{kind} is listed"
        );
    }
    assert!(bench.mentions(chooser::CANCEL));
    picture(&mut bench, "8-no-two-parts-meet");
    bench.press(egui::Key::Escape);
    assert_eq!(bench.dialog(), &Dialog::None);
}

/// The legs and aprons with the first leg and the first short apron each
/// on a locked layer of its own: the sentence over the chooser names each
/// layer once, and the status line after joining says layers.
#[test]
fn parts_on_two_locked_layers_are_said_with_both_layers() {
    let folder = TestFolder::new("breadth-two-locks");
    let (mut session, _) = session_on(&folder, &legs_and_aprons(), Registry::builtin());
    // The first leg and the first short apron, each on a locked layer of
    // its own.
    let [leg, apron] = [PartId::new(1), PartId::new(7)];
    for (part, name) in [(leg, "Front legs"), (apron, "End aprons")] {
        let layer = session.add_layer().expect("a layer");
        session.rename_layer(layer, name).expect("named");
        session.select_only(part);
        session.move_selected_to_layer(layer).expect("moved");
        session.set_locked(layer, true).expect("locked");
    }
    let mut bench = Bench::start(folder, session, Setup::default());
    bench.harness.run();
    join_all(&mut bench);
    let among = bench.wait_for_the_places();
    let left = among.locked.as_ref().expect("places left").places;
    // By hand: each layer once, the leg's first, as part 1 is the lowest.
    let lock = "Leg is on the layer Front legs and Short apron on the layer End aprons, which \
                are locked: unlock them to join these parts.";
    assert!(bench.mentions(lock), "the two layers are named");
    picture(&mut bench, "17-two-locked-layers");
    bench.click_in_list(&chooser::kind_button("Mortise and tenon"));
    assert_eq!(bench.dialog(), &Dialog::None);
    assert!(
        bench.status().contains(&format!(
            "{left} places were left for locked layers: unlock them to join them."
        )),
        "{}",
        bench.status()
    );
}

/// The workbench's legs and aprons with one leg on a locked layer, every
/// part selected. The chooser says once, over its list, that the two places
/// at that leg are left out and why, in shop words, and counts each kind
/// at the other six only, with nothing of the lock under any kind; choosing
/// joins the six as one step, says why two were left, and one Undo takes
/// all six away.
///
/// By hand: eight places, two at each leg (see
/// `four_legs_and_four_aprons_are_tenoned_by_one_choice`); the mortise and
/// tenon fits all eight, so with one leg locked, two left out, it fits 6
/// of the other 6.
#[test]
fn a_leg_on_a_locked_layer_is_counted_as_left_and_the_rest_are_joined() {
    let folder = TestFolder::new("breadth-locked-leg");
    let (mut session, _) = session_on(&folder, &legs_and_aprons(), Registry::builtin());
    let leg = session
        .document()
        .parts()
        .iter()
        .find(|part| part.name == "Leg")
        .map(|part| part.id)
        .expect("a leg");
    let layer = session.add_layer().expect("a layer");
    session.rename_layer(layer, "Front legs").expect("named");
    session.select_only(leg);
    session.move_selected_to_layer(layer).expect("moved");
    session.set_locked(layer, true).expect("locked");
    let mut bench = Bench::start(folder, session, Setup::default());
    bench.harness.run();
    join_all(&mut bench);
    assert!(bench.mentions("These parts meet in 8 places with no joint yet."));
    assert!(bench.says(&chooser::fits_count(6, 6)));
    let lock = "Leg is on the layer Front legs, which is locked: unlock it to join this part.";
    let said: Vec<String> = bench
        .harness
        .query_all_by_label_contains(lock)
        .map(|node| node.accesskit_node().value().unwrap_or_default())
        .collect();
    assert_eq!(
        said,
        [format!(
            "2 of them are left out, because a part at each is on a locked layer. {lock} The \
             joints below are counted at the other 6."
        )],
        "the lock is said once"
    );
    assert!(!bench.mentions("At the other 2"));
    wait_for_the_kinds_pictures(&mut bench);
    picture(&mut bench, "17-a-leg-on-a-locked-layer");

    bench.click_in_list(&chooser::kind_button("Mortise and tenon"));
    assert_eq!(bench.dialog(), &Dialog::None);
    assert_eq!(bench.session().document().joints().len(), 6);
    assert!(
        bench.status().starts_with(
            "Made 6 joints: mortise and tenon. 2 places were left for a locked layer: \
             unlock it to join them. Undo takes them all away. Left without a joint: Leg and "
        ),
        "{}",
        bench.status()
    );
    picture(&mut bench, "18-six-tenons-and-the-locked-leg-left");
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::Z);
    assert!(bench.session().document().joints().is_empty());
}

/// Selects every part by Ctrl+A and presses J, with the worker that finds
/// where joints fit held: the chooser is open, and says it is working.
/// Returns what lets the worker go.
fn join_all_held(bench: &mut Bench) -> std::sync::mpsc::Sender<()> {
    let release = bench.app().places().hold();
    bench.press(egui::Key::Escape);
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::A);
    bench.press(egui::Key::J);
    assert!(
        matches!(
            bench.dialog(),
            Dialog::JoinSeveral {
                found: crate::places::Found::Working,
                ..
            }
        ),
        "{:?}",
        bench.dialog()
    );
    release
}

/// Waits, for at most a minute, until the worker that finds where joints
/// fit has finished with `ended` asks in all. No frame is run meanwhile, so
/// that the window has not yet taken what it answered.
fn wait_for_the_worker(bench: &Bench, ended: u64) {
    let started = Instant::now();
    while bench.app().places().done().0 < ended {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "waited a minute for the worker"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The chooser for several parts opens at once, before the worker has
/// found where each joint fits: it says it is working, lists no kind, so
/// none can be chosen, and Cancel is there. When the answer comes, the
/// list is drawn from it.
#[test]
fn the_chooser_for_several_parts_says_it_is_working_until_the_answer_comes() {
    let mut bench = bench_on(
        "breadth-working",
        &panel_in_four_members(),
        Registry::builtin(),
    );
    let release = join_all_held(&mut bench);
    assert!(bench.says(&chooser::several_heading(5)));
    assert!(bench.says(chooser::WORKING));
    assert!(bench.mentions(chooser::CANCEL));
    for kind in bench.session().registry().kinds().map(|kind| kind.name()) {
        assert!(
            bench
                .harness
                .query_by_label(&chooser::kind_button(kind))
                .is_none(),
            "{kind} is listed before the answer"
        );
    }
    picture(&mut bench, "19-the-chooser-working");

    drop(release);
    bench.wait_for_the_places();
    assert!(!bench.says(chooser::WORKING));
    assert!(bench.mentions("These parts meet in 4 places with no joint yet."));
    assert!(enabled(&bench, "Groove"));
    assert!(bench.says(&chooser::fits_count(4, 4)));
    bench.press(egui::Key::Escape);
}

/// The app on a panel in four members, each frame a fiftieth of a second
/// of the window's own time, so that the 150 ms the chooser waits before
/// it says it is working are counted out frame by frame. The harness holds
/// that time still between frames: it passes only as a frame is run.
///
/// A frame is also run whenever the window is woken, so an answer of the
/// shapes worker, a picture for the chooser, would let that time pass while
/// the test waits on something else. The shapes worker has answered all it
/// was asked, and is held until the end returned with the bench goes.
fn bench_in_fiftieths(test: &str) -> (Bench, std::sync::mpsc::Sender<()>) {
    let folder = TestFolder::new(test);
    let (session, _) = session_on(&folder, &panel_in_four_members(), Registry::builtin());
    let setup = Setup {
        seconds_a_frame: 0.02,
        ..Setup::default()
    };
    let mut bench = Bench::start(folder, session, setup);
    bench.wait_for_the_shaper();
    let shapes = bench.app().shaper().hold();
    (bench, shapes)
}

/// The window's own time, in seconds.
fn window_time(bench: &Bench) -> f64 {
    bench.harness.ctx.input(|input| input.time)
}

/// With the worker held, the chooser opens with its heading and Cancel
/// and no sentence; the sentence comes in the first frame at least
/// `SAY_WORKING_AFTER` (150 ms) after the chooser opened, and not in the
/// one before.
#[test]
fn the_chooser_says_it_is_working_only_after_a_moment() {
    let (mut bench, _shapes) = bench_in_fiftieths("breadth-working-late");
    let release = bench.app().places().hold();
    bench.press(egui::Key::Escape);
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::A);
    let before = window_time(&bench);
    bench.press(egui::Key::J);
    // The frame the chooser was first drawn in, the one J was pressed in
    // or the next.
    let opened = bench.app().working_since().expect("the chooser waits");
    assert!(
        opened - before <= 0.04 + 1e-9,
        "opened at {opened}, J at {before}"
    );
    assert!(bench.says(&chooser::several_heading(5)));
    assert!(bench.mentions(chooser::CANCEL));
    assert!(!bench.says(chooser::WORKING), "not at once");
    picture(&mut bench, "19-the-chooser-before-it-says-it-works");
    // The frames that settled the window for the picture are frames too.
    assert!(!bench.says(chooser::WORKING), "not by the picture's frames");
    let wait = crate::app::SAY_WORKING_AFTER.as_secs_f64();
    let mut last_without = window_time(&bench);
    while !bench.says(chooser::WORKING) {
        last_without = window_time(&bench);
        assert!(
            last_without - opened < 1.0,
            "a second of frames, and no sentence"
        );
        bench.harness.step();
    }
    let said_at = window_time(&bench);
    assert!(
        said_at - opened >= wait - 1e-9,
        "said at {said_at}, opened {opened}"
    );
    assert!(
        last_without - opened < wait,
        "not said at {last_without}, opened {opened}"
    );
    drop(release);
    bench.wait_for_the_places();
    assert!(!bench.says(chooser::WORKING));
    bench.press(egui::Key::Escape);
}

/// An answer that comes within the moment is shown with no sentence
/// before it: in no frame from the chooser's opening to its list does it
/// say it is working.
#[test]
fn a_quick_answer_comes_with_no_sentence() {
    let (mut bench, _shapes) = bench_in_fiftieths("breadth-working-quick");
    let release = join_all_held(&mut bench);
    assert!(!bench.says(chooser::WORKING));
    drop(release);
    // The answer comes on the worker, with no frame run meanwhile, so no
    // time passes in the window.
    wait_for_the_worker(&bench, 1);
    loop {
        bench.harness.step();
        assert!(!bench.says(chooser::WORKING), "said in passing");
        if matches!(
            bench.dialog(),
            Dialog::JoinSeveral {
                found: crate::places::Found::Ready(_),
                ..
            }
        ) {
            break;
        }
    }
    bench.harness.run();
    assert!(bench.says(&chooser::fits_count(4, 4)));
    bench.press(egui::Key::Escape);
}

/// The project changes under the chooser after the worker has answered and
/// before the window has taken the answer: that answer, for a state that
/// has passed, is dropped, and the chooser works again until the answer
/// for the present state comes.
///
/// By hand: a panel in four members meets them in four places. With the
/// panel grooved into its left stile under the chooser, three are without a
/// joint and one more is joined already.
#[test]
fn an_answer_for_a_state_that_has_passed_is_dropped() {
    let mut bench = bench_on(
        "breadth-stale",
        &panel_in_four_members(),
        Registry::builtin(),
    );
    let release = join_all_held(&mut bench);
    // Joined under the chooser, as an undo might change it, with no frame
    // run: the worker is to answer for the state that has passed.
    {
        let session = bench.harness.state_mut().session_mut();
        let selection = session.selection().clone();
        let [panel, stile] = [PartId::new(1), PartId::new(2)];
        session.select_only(panel);
        session.toggle(stile);
        session
            .join("groove")
            .expect("the panel is grooved into a stile");
        session.clear_selection();
        for part in selection {
            session.toggle(part);
        }
    }
    // The worker answers the first ask, for the state that has passed, and
    // is then held again, so that the window is seen working.
    drop(release);
    wait_for_the_worker(&bench, 1);
    assert_eq!(bench.app().places().done(), (1, 1));
    let release = bench.app().places().hold();
    bench.harness.step();
    assert!(
        matches!(
            bench.dialog(),
            Dialog::JoinSeveral {
                found: crate::places::Found::Working,
                ..
            }
        ),
        "the answer for the state that has passed is dropped: {:?}",
        bench.dialog()
    );
    assert!(!bench.mentions("These parts meet in 4 places"));
    drop(release);
    let among = bench.wait_for_the_places();
    assert_eq!(among.revision, bench.session().revision());
    assert_eq!(bench.app().places().done(), (2, 2));
    assert!(
        bench.mentions(
            "These parts meet in 3 places with no joint yet. One more is joined already."
        )
    );
    assert!(bench.says(&chooser::fits_count(3, 3)));
    bench.press(egui::Key::Escape);
}

/// A kind chosen in the frame the project changed under the chooser is not
/// joined by what the chooser showed, and the places are not worked out
/// again on the window's thread, which can take far longer than a frame:
/// the worker is asked again, the chooser says it is working, frames come
/// meanwhile with nothing joined, and the joints are made from the
/// worker's answer for the state that asked, in one step that one Undo
/// takes away.
///
/// By hand: a panel in four members meets them in four places, and the
/// groove fits all four. With the panel grooved into its left stile under
/// the chooser, three are left, and the groove fits them: 3 made, 1 + 3 =
/// 4 joints in all, and Undo leaves the 1 made by hand.
#[test]
fn a_choice_made_after_a_change_under_the_chooser_waits_for_the_worker() {
    let mut bench = bench_on(
        "breadth-chosen-stale",
        &panel_in_four_members(),
        Registry::builtin(),
    );
    join_all(&mut bench);
    {
        let session = bench.harness.state_mut().session_mut();
        let selection = session.selection().clone();
        let [panel, stile] = [PartId::new(1), PartId::new(2)];
        session.select_only(panel);
        session.toggle(stile);
        session
            .join("groove")
            .expect("the panel is grooved into a stile");
        session.clear_selection();
        for part in selection {
            session.toggle(part);
        }
    }
    let by_hand = bench.session().revision();
    let release = bench.app().places().hold();
    let ctx = bench.harness.ctx.clone();
    bench.harness.state_mut().carry_out_now(
        &ctx,
        crate::action::Action::JoinAll("groove".to_owned(), None),
    );
    assert_eq!(
        bench.session().document().joints().len(),
        1,
        "nothing is joined before the worker answers: {}",
        bench.status()
    );
    assert_eq!(
        bench.status(),
        "The project changed under the chooser. Finding again where this fits, and then \
         joining: groove."
    );
    // Frames come while the worker is held, and the chooser says it works.
    for _ in 0..3 {
        bench.harness.step();
    }
    assert!(
        matches!(
            bench.dialog(),
            Dialog::JoinSeveral {
                found: crate::places::Found::Working,
                ..
            }
        ),
        "{:?}",
        bench.dialog()
    );
    assert_eq!(bench.session().revision(), by_hand);
    picture(&mut bench, "19-a-choice-waiting-for-the-places");
    assert_eq!(bench.session().document().joints().len(), 1);
    drop(release);
    let started = Instant::now();
    while bench.dialog() != &Dialog::None {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "waited a minute for the worker"
        );
        std::thread::sleep(Duration::from_millis(5));
        bench.harness.step();
    }
    bench.harness.run();
    assert_eq!(bench.session().document().joints().len(), 4);
    assert!(
        bench.status().starts_with("Made 3 joints: groove."),
        "{}",
        bench.status()
    );
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::Z);
    assert_eq!(bench.session().revision(), by_hand, "one step");
    assert_eq!(bench.session().document().joints().len(), 1);
}

/// What joining uses is the answer that came, not one worked out again:
/// with the answer's places cut down to the first, the groove, which fits
/// all four, makes one joint.
#[test]
fn joining_uses_the_answer_that_arrived() {
    let mut bench = bench_on(
        "breadth-answer-used",
        &panel_in_four_members(),
        Registry::builtin(),
    );
    join_all(&mut bench);
    let Dialog::JoinSeveral {
        parts, unfit_open, ..
    } = bench.dialog().clone()
    else {
        panic!("the chooser for several parts is open");
    };
    let mut among = (*bench.wait_for_the_places()).clone();
    assert_eq!(among.open.len(), 4);
    among.open.truncate(1);
    let first = among.open[0].pair;
    bench.harness.state_mut().set_dialog(Dialog::JoinSeveral {
        parts,
        found: crate::places::Found::Ready(std::sync::Arc::new(among)),
        unfit_open,
        pending: None,
    });
    bench.harness.run();
    bench.click_in_list(&chooser::kind_button("Groove"));
    assert_eq!(bench.dialog(), &Dialog::None);
    let joints = bench.session().document().joints();
    assert_eq!(joints.len(), 1, "{joints:?}");
    assert_eq!(joints[0].meeting.parts(), first);
}

/// Escape while the worker works closes the chooser with nothing done, and
/// the worker, let go, finishes with the ask without answering it: nothing
/// is left that will change anything.
#[test]
fn escape_while_working_closes_the_chooser() {
    let mut bench = bench_on(
        "breadth-escape-working",
        &panel_in_four_members(),
        Registry::builtin(),
    );
    let before = bench.session().revision();
    let release = join_all_held(&mut bench);
    let status = bench.status();
    bench.press(egui::Key::Escape);
    assert_eq!(bench.dialog(), &Dialog::None);
    assert!(!bench.app().places().is_asked());
    drop(release);
    wait_for_the_worker(&bench, 1);
    assert_eq!(
        bench.app().places().done(),
        (1, 0),
        "the ask is passed over, not answered"
    );
    bench.harness.run();
    assert_eq!(bench.dialog(), &Dialog::None);
    assert_eq!(bench.session().revision(), before);
    assert!(bench.session().document().joints().is_empty());
    assert_eq!(bench.status(), status);
}
