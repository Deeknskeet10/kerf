// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The table of offers and the places it is shown: the lists, the
//! shortcuts, the toolbar, the menus a right click opens, Join by picking,
//! Select several, and what the view leaves out.

use std::collections::BTreeSet;

use eframe::egui;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use kerf_core::{Axis, PartId};
use kerf_render::Look;

use super::measure::Picture;
use super::shop::reference_bench;
use super::{Bench, keep};
use crate::action::Actions;
use crate::app::{Dialog, JOIN_FIRST, JOIN_SECOND, JOIN_STOPPED, Joining};
use crate::offers::{ActsOn, NEEDS_THE_VIEW, Now, Offer, SELECT_FIRST, Slot, Switches};
use crate::panels::{context, menu, properties, status, toolbar};
use crate::shop::Page;

const NONE: egui::Modifiers = egui::Modifiers::NONE;

impl Bench {
    /// The room the open menus take, every entry's box joined.
    pub(super) fn menu_rect(&self) -> egui::Rect {
        self.harness
            .query_all(egui_kittest::kittest::By::new().predicate(|node| {
                node.role() == egui::accesskit::Role::Menu && node.bounding_box().is_some()
            }))
            .fold(egui::Rect::NOTHING, |room, node| room.union(node.rect()))
    }

    /// Checks that every offer in `slots` is in the open menu, opening each
    /// sub-menu by the pointer resting on it. The woods and the layers are
    /// the project's own and are left out.
    pub(super) fn every_offer_is_in_the_open_menu(&mut self, slots: &[Slot]) {
        for slot in slots {
            match slot {
                Slot::Offer(offer) => {
                    let words = offer.entry(&self.app().now()).words;
                    assert!(
                        self.entry_is_offered(&words).is_some(),
                        "the menu has {words}"
                    );
                }
                Slot::Sub(name, inner) if *name != menu::WOOD && *name != menu::MOVE_TO_LAYER => {
                    self.entry(name).hover();
                    self.harness.run();
                    self.every_offer_is_in_the_open_menu(inner);
                }
                Slot::Sub(..) | Slot::Gap | Slot::Note(_) => {}
            }
        }
    }

    /// A click in the window with the second button, and the app left to
    /// settle with the pointer still there.
    pub(super) fn right_click_at(&mut self, at: egui::Pos2) {
        self.harness.hover_at(at);
        for pressed in [true, false] {
            self.harness.event(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers: NONE,
            });
        }
        self.harness.run();
    }

    /// Whether a menu is open.
    pub(super) fn a_menu_is_open(&self) -> bool {
        egui::Popup::is_any_open(&self.harness.ctx)
    }

    /// Whether the toolbar's button with these words is drawn as on.
    pub(super) fn tool_is_on(&self, words: &str) -> bool {
        self.tool(words).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
    }

    /// Whether the toolbar's button with these words can be pressed.
    pub(super) fn tool_can(&self, words: &str) -> bool {
        !self.tool(words).accesskit_node().is_disabled()
    }

    /// The part with this place in the project's list.
    pub(super) fn nth(&self, place: usize) -> PartId {
        self.parts()[place]
    }

    /// Keeps a picture of the whole window.
    pub(super) fn keep_window(&mut self, name: &str) -> Picture {
        self.harness.run();
        let window = self.window();
        if let Some(path) = keep(&format!("offers-{name}"), &window) {
            println!("kerf-app picture: {}", path.display());
        }
        window
    }

    /// Keeps a picture of the top of the window: the menu bar and the
    /// toolbar, and as much more as `height` asks for.
    pub(super) fn keep_top(&mut self, name: &str, height: u32) {
        self.harness.run();
        let window = self.window();
        let scale = self.harness.ctx.pixels_per_point();
        let height = ((height as f32) * scale) as u32;
        let top = window.crop(0, 0, window.width, height.min(window.height));
        if let Some(path) = keep(&format!("offers-{name}"), &top) {
            println!("kerf-app picture: {}", path.display());
        }
    }
}

/// The words of an offer as things stand on the bench.
fn words(bench: &Bench, offer: &Offer) -> String {
    offer.entry(&bench.app().now()).words
}

/// Every offer as it stands, from a session on its own with these
/// switches.
fn now_of<'a>(bench: &'a Bench, page: Page) -> Now<'a> {
    Now {
        page,
        ..bench.app().now()
    }
}

// ----- The lists and the keys ---------------------------------------------

/// Every offer that acts on the selected parts is in the Selection menu
/// and in a part's right-click menu, whatever is selected. A new one that
/// is put in the table and in no list fails here.
///
/// Delete is the one exception, by design: it deletes the current joint
/// when one is current, and so stands in the Edit menu and the toolbar.
/// The Selection menu holds "Delete this part" for the parts alone. So is
/// the toolbar's Mirror button, whose three mirrors are in both menus.
///
/// Delete is checked here too: it is in the Edit menu and the toolbar, and
/// with a joint current the Edit menu holds Remove joint in its place,
/// with Delete's key.
#[test]
fn every_selection_offer_is_in_the_selection_menu_and_the_parts_menu() {
    let mut bench = reference_bench("offers-lists");
    let leg = bench.nth(0);
    for selection in [vec![], vec![leg], bench.parts()[..2].to_vec()] {
        bench.harness.state_mut().session_mut().clear_selection();
        for part in &selection {
            bench.harness.state_mut().session_mut().toggle(*part);
        }
        bench.harness.run();
        let now = bench.app().now();
        let in_menu = Slot::offers(&menu::selection_list(&now));
        let in_parts_menu = Slot::offers(&context::part_list(&now, leg));
        let mut checked = 0;
        for offer in Offer::every(&now) {
            if offer.entry(&now).acts_on != ActsOn::Selection
                || matches!(offer, Offer::Delete | Offer::MirrorMenu)
            {
                continue;
            }
            checked += 1;
            assert!(
                in_menu.contains(&offer),
                "{offer:?} is in the Selection menu"
            );
            assert!(
                in_parts_menu.contains(&offer),
                "{offer:?} is in a part's menu"
            );
        }
        // Duplicate, delete these parts, join, select joined, six turns,
        // square up, hide, isolate: 13, and a wood each and a layer each.
        assert!(checked > 13, "{checked} offers were checked");
    }
    // Delete, in the Edit menu and the toolbar.
    let now = bench.app().now();
    assert!(Slot::offers(&menu::edit_list(&now)).contains(&Offer::Delete));
    assert!(Slot::offers(&toolbar::list()).contains(&Offer::Delete));
    // With a joint current, Remove joint stands in its place in the Edit
    // menu, and takes its key.
    let joint = now.session.document().joints()[0].id;
    bench
        .harness
        .state_mut()
        .session_mut()
        .select_joint(joint)
        .expect("the joint is picked");
    bench.harness.run();
    let now = bench.app().now();
    let edit = Slot::offers(&menu::edit_list(&now));
    assert!(!edit.contains(&Offer::Delete));
    assert!(edit.contains(&Offer::RemoveJoint(Some(joint))));
    assert_eq!(
        Offer::RemoveJoint(Some(joint)).entry(&now).key,
        Offer::Delete.keys().first().copied()
    );
    assert!(Slot::offers(&toolbar::list()).contains(&Offer::Delete));
}

/// Every offer is in one of the lists the window shows: the menu bar, the
/// toolbar, a right-click menu, a layer's menu or the Project menu's woods.
#[test]
fn every_offer_is_shown_somewhere() {
    let mut bench = reference_bench("offers-all-shown");
    bench.press(egui::Key::PageDown);
    let now = bench.app().now();
    let mut shown: Vec<Offer> = Vec::new();
    for (_, list) in menu::every_list(&now) {
        shown.extend(Slot::offers(&list));
    }
    shown.extend(Slot::offers(&toolbar::list()));
    shown.extend(Slot::offers(&context::part_list(&now, bench.nth(0))));
    shown.extend(Slot::offers(&context::empty_list()));
    for layer in now.session.document().layers() {
        shown.extend(Slot::offers(&context::layer_list(layer.id)));
    }
    let joint = now.session.document().joints()[0].id;
    shown.extend(Slot::offers(&context::joint_list(joint)));
    for offer in Offer::every(&now) {
        let shown_here = match &offer {
            // The Project menu draws a ring for each wood.
            Offer::DefaultWood(_) => true,
            // The joint's own offers are its menu's and its panel's.
            Offer::SwapJoint(_) | Offer::FitAgain(_) | Offer::RemoveJoint(_) => true,
            other => shown.contains(other),
        };
        assert!(shown_here, "{offer:?} is shown somewhere");
    }
}

/// Each key belongs to one offer, and pressing it asks for exactly that
/// offer's action as the table gives it now: no two offers share a key,
/// and a key with Shift held is not taken by the same key without it.
#[test]
fn every_shortcut_asks_for_its_own_offers_action() {
    let mut bench = reference_bench("offers-keys");
    bench.press(egui::Key::PageDown);
    let now = bench.app().now();

    let mut keys = BTreeSet::new();
    for offer in Offer::keyed() {
        for key in offer.keys() {
            let named = format!("{:?}+{:?}", key.modifiers, key.logical_key);
            assert!(keys.insert(named.clone()), "{named} is {offer:?}'s alone");
        }
    }
    // X, Y, Z and J were taken before this round, and H, I, R and M are
    // the new view keys.
    for letter in ["X", "Y", "Z", "J", "H", "I", "R", "M"] {
        assert!(
            keys.iter().any(|key| key.ends_with(&format!("+{letter}"))),
            "{letter} is a key"
        );
    }

    let ctx = egui::Context::default();
    for offer in Offer::keyed() {
        if matches!(offer, Offer::Save | Offer::SaveAs) || offer.key_is_the_views() {
            continue;
        }
        for key in offer.keys() {
            let mut input = egui::RawInput::default();
            input
                .events
                .push(egui::Event::ModifiersChanged(key.modifiers));
            input.events.push(egui::Event::Key {
                key: key.logical_key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: key.modifiers,
            });
            let mut actions = Actions::default();
            let mut refused = None;
            let mut output = ctx.run_pass(input, |ctx| {
                refused = crate::shortcuts::take(ctx, &now, &mut actions);
            });
            output.textures_delta.clear();
            let asked: Vec<_> = actions
                .take()
                .into_iter()
                .map(|asked| asked.action)
                .collect();
            // A greyed-out offer's key asks for nothing, and gives its reason.
            let entry = offer.entry(&now);
            let expected = match &entry.why_not {
                None => vec![entry.action],
                Some(_) => vec![],
            };
            assert_eq!(asked, expected, "{key:?} asks for {offer:?}");
            assert_eq!(refused, entry.why_not, "{key:?}");
        }
    }
}

/// Every keyed offer that is greyed out does nothing on its key, in the
/// window: the project, the selection, the view's switches and the dialog
/// stay as they were, and the status line refuses with the greyed entry's
/// reason. Walked with nothing selected, and with a part of a locked layer
/// selected, where Delete, the turns, Duplicate and the rest are greyed by
/// the lock.
#[test]
fn a_greyed_out_offers_key_does_nothing() {
    let mut bench = reference_bench("offers-greyed-keys");
    let leg = bench.nth(0);
    let mut walked = BTreeSet::new();
    for locked in [false, true] {
        if locked {
            let session = bench.harness.state_mut().session_mut();
            let layer = session.current_layer();
            session.set_locked(layer, true).expect("locked");
            session.select_only(leg);
            bench.harness.run();
            let delete = Offer::Delete.entry(&bench.app().now()).why_not;
            assert!(
                delete
                    .as_deref()
                    .is_some_and(|why| why.ends_with("is locked")),
                "Delete is greyed by the lock: {delete:?}"
            );
        }
        for offer in Offer::keyed() {
            if matches!(offer, Offer::Save | Offer::SaveAs) || offer.key_is_the_views() {
                continue;
            }
            let entry = offer.entry(&bench.app().now());
            let Some(why) = entry.why_not else {
                continue;
            };
            let Some(key) = offer.keys().first().copied() else {
                continue;
            };
            let document = bench.session().document().clone();
            let revision = bench.session().revision();
            let selection = bench.selected();
            let switches = bench.app().switches();
            bench.press_with(key.modifiers, key.logical_key);
            assert_eq!(bench.session().revision(), revision, "{offer:?}");
            assert_eq!(*bench.session().document(), document, "{offer:?}");
            assert_eq!(bench.selected(), selection, "{offer:?}");
            assert_eq!(bench.app().switches(), switches, "{offer:?}");
            assert_eq!(*bench.dialog(), Dialog::None, "{offer:?}");
            assert_eq!(
                bench.status(),
                format!("{} {why}", status::NOT_DONE),
                "{offer:?}"
            );
            walked.insert(format!("{offer:?}"));
        }
    }
    for greyed in [
        "Delete",
        "Duplicate",
        "QuarterTurn(X)",
        "Group",
        "Ungroup",
        "Undo",
    ] {
        assert!(walked.contains(greyed), "{greyed} was walked: {walked:?}");
    }
}

/// Ungroup changes only the grouped parts among the selected, so only
/// their layers can refuse it: a locked part that is in no group does not
/// grey it, and a locked part that is in one does.
#[test]
fn ungroup_is_refused_only_by_a_lock_on_a_grouped_part() {
    let mut bench = reference_bench("offers-ungroup-lock");
    let [first, second, third] = [bench.nth(0), bench.nth(1), bench.nth(2)];
    let session = bench.harness.state_mut().session_mut();
    session.select_only(first);
    session.toggle(second);
    session.group_selected().expect("grouped");
    let shut = session.add_layer().expect("a layer");
    session.select_only(third);
    session.move_selected_to_layer(shut).expect("moved");
    session.set_locked(shut, true).expect("locked");
    session.select_only(first);
    session.toggle(third);
    bench.harness.run();
    assert_eq!(Offer::Ungroup.entry(&bench.app().now()).why_not, None);

    let session = bench.harness.state_mut().session_mut();
    session.set_locked(shut, false).expect("unlocked");
    session.select_only(second);
    session.move_selected_to_layer(shut).expect("moved");
    session.set_locked(shut, true).expect("locked");
    session.select_only(second);
    bench.harness.run();
    let why = Offer::Ungroup.entry(&bench.app().now()).why_not;
    assert!(why.is_some_and(|why| why.contains("locked")));
}

// ----- The toolbar --------------------------------------------------------

/// Every button of the toolbar, pressed with the pointer, does what its
/// offer says, checked by what changed. A greyed button says why when the
/// pointer rests on it.
#[test]
fn every_toolbar_button_does_what_it_says() {
    let mut bench = Bench::with_parts("offers-toolbar", &["2x4", "plywood-3/4"]);
    bench.harness.run();
    let [board, sheet] = [bench.nth(0), bench.nth(1)];
    bench.keep_top("1-toolbar-nothing-selected", 90);

    // Greyed with nothing selected, and saying why.
    for offer in [
        Offer::Duplicate,
        Offer::Delete,
        Offer::Hide,
        Offer::Isolate,
        Offer::QuarterTurn(Axis::X),
    ] {
        let name = words(&bench, &offer);
        assert!(!bench.tool_can(&name), "{name} waits for a selection");
    }
    bench.tool(&words(&bench, &Offer::Duplicate)).hover();
    for _ in 0..4 {
        bench.harness.step();
    }
    bench.harness.run();
    assert!(bench.mentions(SELECT_FIRST), "the reason is shown");
    bench.keep_window("2-a-greyed-buttons-reason");
    bench.harness.remove_cursor();
    bench.harness.run();

    // Select several, then two clicks select two parts.
    let several = words(&bench, &Offer::SelectSeveral);
    assert!(!bench.tool_is_on(&several), "off at the start");
    bench.press_tool(&several);
    assert!(bench.app().switches().several);
    assert!(bench.tool_is_on(&several));
    bench.click_at(bench.place_of(board), NONE);
    bench.click_at(bench.place_of(sheet), NONE);
    assert_eq!(bench.selected(), [board.get(), sheet.get()]);
    // A click on nothing keeps the selection.
    bench.click_at(bench.empty_place(), NONE);
    assert_eq!(bench.selected(), [board.get(), sheet.get()]);
    // A click on a selected part takes it out.
    bench.click_at(bench.place_of(sheet), NONE);
    assert_eq!(bench.selected(), [board.get()]);
    bench.press_tool(&several);
    assert!(!bench.app().switches().several);
    bench.keep_top("3-toolbar-a-part-selected", 90);

    // Join with two selected opens the chooser.
    bench.click_at(bench.place_of(sheet), egui::Modifiers::SHIFT);
    assert_eq!(bench.selected().len(), 2);
    bench.press_tool(menu::JOIN);
    assert!(matches!(bench.dialog(), Dialog::Join { .. }));
    bench.press(egui::Key::Escape);
    assert_eq!(bench.dialog(), &Dialog::None);

    // Duplicate, Undo, Redo, Delete.
    bench.click_at(bench.place_of(board), NONE);
    bench.press_tool(menu::DUPLICATE);
    assert_eq!(bench.parts().len(), 3);
    let undo = words(&bench, &Offer::Undo);
    bench.press_tool(&undo);
    assert_eq!(bench.parts().len(), 2);
    let redo = words(&bench, &Offer::Redo);
    bench.press_tool(&redo);
    assert_eq!(bench.parts().len(), 3);
    // Redo brings the copy back unselected.
    assert!(!bench.tool_can(menu::DELETE));
    let copy = bench.nth(2);
    bench.click_at(bench.place_of(copy), NONE);
    assert_eq!(bench.selected(), [copy.get()]);
    bench.press_tool(menu::DELETE);
    assert_eq!(bench.parts(), [board, sheet]);

    // The three quarter turns each turn the selected part.
    bench.click_at(bench.place_of(board), NONE);
    for about in Axis::ALL {
        let before = bench
            .session()
            .document()
            .part(board)
            .expect("the board")
            .placement
            .clone();
        bench.press_tool(&properties::quarter_turn_button(about, false));
        let after = bench
            .session()
            .document()
            .part(board)
            .expect("the board")
            .placement
            .clone();
        assert_ne!(before, after, "a quarter turn about {about:?} turned it");
    }

    // Hide, Show all, Isolate.
    bench.press_tool("Hide");
    assert_eq!(bench.parts_on_show(), [sheet.get()]);
    assert!(
        bench.selected().is_empty(),
        "a part out of sight is not selected"
    );
    assert!(bench.says(&status::out_of_sight(1)));
    bench.press_tool("Show all");
    assert_eq!(bench.parts_on_show(), [board.get(), sheet.get()]);
    assert!(!bench.mentions("out of sight"));
    bench.click_at(bench.place_of(board), NONE);
    bench.press_tool("Isolate");
    assert_eq!(bench.parts_on_show(), [board.get()]);
    assert_eq!(
        bench.selected(),
        [board.get()],
        "Isolate keeps the selection"
    );
    bench.press_tool("Show all");

    // X-ray and joint marks are switches.
    let xray = words(&bench, &Offer::XRay);
    bench.press_tool(&xray);
    assert!(bench.tool_is_on(&xray));
    assert!(
        bench
            .scene()
            .items
            .iter()
            .all(|item| item.look == Look::XRay)
    );
    bench.press_tool(&xray);
    assert!(
        bench
            .scene()
            .items
            .iter()
            .all(|item| item.look != Look::XRay)
    );
    let marks = words(&bench, &Offer::JointMarks);
    assert!(bench.tool_is_on(&marks), "on at the start");
    bench.press_tool(&marks);
    assert!(!bench.app().switches().joint_marks);
    bench.press_tool(&marks);
    assert!(bench.app().switches().joint_marks);

    // Frame all brings the view back to the whole project.
    let framed = bench.camera();
    bench.press(egui::Key::Minus);
    assert_ne!(bench.camera(), framed);
    bench.press_tool("Frame all");
    assert_eq!(bench.status(), "The view shows the whole project.");

    // The units at the end.
    assert!(bench.harness.query_by_label(toolbar::UNITS).is_some());

    // On a list page what needs the view is greyed, and says so.
    bench.click("Cut list");
    assert!(!bench.tool_can("Frame all"));
    assert!(!bench.tool_can("Hide"));
    bench.tool("Frame all").hover();
    for _ in 0..4 {
        bench.harness.step();
    }
    bench.harness.run();
    assert!(bench.mentions(NEEDS_THE_VIEW));
}

/// The toolbar's buttons are 28 points square with the picture in their
/// middle, and the whole row, with the five buttons of round V2 (Mirror,
/// Array, Group, Ungroup and the tape measure), fits the smallest window,
/// 960 points wide: the last button ends clear of the units.
#[test]
fn the_toolbar_row_fits_the_smallest_window() {
    let mut bench = Bench::with_parts("offers-toolbar-room", &["2x4"]);
    bench
        .harness
        .set_size(egui::Vec2::from(crate::SMALLEST_SIZE));
    bench.harness.run();
    let last = bench.tool("Frame all").rect();
    let units = bench.harness.get_by_label(toolbar::UNITS).rect();
    assert_eq!(last.size(), egui::vec2(toolbar::BUTTON, toolbar::BUTTON));
    for name in [
        "Tape measure",
        "Mirror",
        "Array\u{2026}",
        "Group",
        "Ungroup",
    ] {
        let button = bench.tool(name).rect();
        assert_eq!(
            button.size(),
            egui::vec2(toolbar::BUTTON, toolbar::BUTTON),
            "{name}"
        );
        assert!(button.right() <= last.right(), "{name} is before Frame all");
    }
    // A button's gap at least, 4 points, between the last button and the
    // units: nothing is cut off or pushed under them.
    let room = units.left() - last.right();
    assert!(
        room >= 4.0,
        "{room} points are left between {last:?} and {units:?}"
    );
    bench.keep_top("4-toolbar-at-960", 60);
}

// ----- The menus a right click opens ---------------------------------------

/// A right click that changes the selection leaves the status line saying
/// what is selected, as a left click does. A picture showed "3/4 plywood is
/// selected." while the menu of a 2x4 was open with the 2x4 selected. A
/// right click on a part that is already selected changes nothing, and the
/// line is left as it was.
#[test]
fn a_right_click_that_selects_says_what_is_selected() {
    let mut bench = Bench::with_parts("offers-right-click-says", &["2x4", "plywood-3/4"]);
    bench.harness.run();
    let [board, sheet] = [bench.nth(0), bench.nth(1)];
    bench.click_at(bench.place_of(sheet), NONE);
    let sheet_said = bench.status();
    assert!(sheet_said.ends_with(" is selected."), "{sheet_said}");

    bench.right_click_at(bench.place_of(board));
    assert_eq!(bench.selected(), [board.get()]);
    let name = bench
        .session()
        .document()
        .part(board)
        .expect("the 2x4")
        .name
        .clone();
    assert_eq!(bench.status(), format!("{name} is selected."));
    assert_ne!(bench.status(), sheet_said);
    bench.close_menu();

    // On what is already selected the line is left as it was: here, what
    // the X-ray switch said.
    bench.press(egui::Key::R);
    let before = bench.status();
    assert!(before.starts_with("X-ray"), "{before}");
    bench.right_click_at(bench.place_of(board));
    assert_eq!(bench.selected(), [board.get()]);
    assert!(bench.a_menu_is_open());
    assert_eq!(bench.status(), before);
}

/// A right click on a part that is not selected selects it alone and opens
/// its menu, which offers what can be done to it; each entry, chosen with
/// the pointer, does what it says. A right drag slides the view and opens
/// no menu.
#[test]
fn a_right_click_selects_the_part_and_its_menu_acts_on_it() {
    let mut bench = Bench::with_parts("offers-right-click", &["2x4", "plywood-3/4"]);
    bench.harness.run();
    let [board, sheet] = [bench.nth(0), bench.nth(1)];
    bench.click_at(bench.place_of(sheet), NONE);
    assert_eq!(bench.selected(), [sheet.get()]);

    bench.right_click_at(bench.place_of(board));
    assert_eq!(bench.selected(), [board.get()], "selected alone first");
    assert!(bench.a_menu_is_open());
    let now = bench.app().now();
    let slots = context::part_list(&now, board);
    // The menu is short enough to leave the page tabs in sight.
    bench.keep_window("5-the-menu-of-a-part");
    let room = bench.menu_rect();
    for page in [Page::Model, Page::CutList, Page::ShoppingList, Page::Layout] {
        let tab = bench.harness.get_by_label(page.name()).rect();
        assert!(
            !room.intersects(tab),
            "the menu {room:?} leaves {} {tab:?} in sight",
            page.name()
        );
    }
    bench.every_offer_is_in_the_open_menu(&slots);
    bench.close_menu();
    bench.right_click_at(bench.place_of(board));
    bench.entry(menu::TURN).hover();
    bench.harness.run();
    bench.keep_window("5b-the-turn-sub-menu-of-a-part");
    bench.close_menu();
    bench.close_menu();
    bench.right_click_at(bench.place_of(board));
    bench.entry(menu::MIRROR_SUB).hover();
    bench.harness.run();
    bench.keep_window("5c-the-mirror-sub-menu-of-a-part");
    bench.close_menu();
    bench.close_menu();

    // Each entry, by the pointer.
    let choose = |bench: &mut Bench, entry: &str| {
        bench.right_click_at(bench.place_of(board));
        assert!(bench.a_menu_is_open(), "the menu opens for {entry}");
        if bench.entry_is_offered(entry).is_none() {
            bench.entry(menu::TURN).hover();
            bench.harness.run();
        }
        bench.entry(entry).click();
        bench.harness.remove_cursor();
        bench.harness.run();
        assert!(!bench.a_menu_is_open(), "{entry} closes the menu");
    };
    choose(&mut bench, menu::DUPLICATE);
    assert_eq!(bench.parts().len(), 3);
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::Z);
    for back in [false, true] {
        for about in Axis::ALL {
            let before = bench
                .session()
                .document()
                .part(board)
                .expect("the board")
                .placement
                .clone();
            choose(&mut bench, &properties::quarter_turn_button(about, back));
            let after = bench
                .session()
                .document()
                .part(board)
                .expect("the board")
                .placement
                .clone();
            assert_ne!(before, after, "{about:?}, back {back}");
        }
    }
    choose(&mut bench, menu::SELECT_JOINED);
    assert_eq!(bench.selected(), [board.get()], "nothing is joined to it");
    choose(&mut bench, "Isolate");
    assert_eq!(bench.parts_on_show(), [board.get()]);
    bench.click("Show all");
    choose(&mut bench, "Hide");
    assert_eq!(bench.parts_on_show(), [sheet.get()]);
    bench.click("Show all");
    choose(&mut bench, &properties::delete_button(1));
    assert_eq!(bench.parts(), [sheet]);
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::Z);

    // The woods and the layers are submenus.
    bench.right_click_at(bench.place_of(board));
    bench.entry(menu::WOOD).hover();
    bench.harness.run();
    bench.keep_window("6-the-woods-of-a-part");
    bench.close_menu();
    bench.close_menu();

    // Join with one part selected asks for the parts by clicks.
    choose(&mut bench, menu::JOIN);
    assert_eq!(bench.app().joining(), Joining::First);
    bench.press(egui::Key::Escape);
    assert_eq!(bench.app().joining(), Joining::Off);

    // A right drag slides the view and opens no menu.
    let before = bench.camera();
    let from = bench.empty_place();
    let to = from + egui::vec2(80.0, 30.0);
    bench.harness.hover_at(from);
    bench.harness.event(egui::Event::PointerButton {
        pos: from,
        button: egui::PointerButton::Secondary,
        pressed: true,
        modifiers: NONE,
    });
    bench.harness.run();
    bench.harness.hover_at(to);
    bench.harness.run();
    bench.harness.event(egui::Event::PointerButton {
        pos: to,
        button: egui::PointerButton::Secondary,
        pressed: false,
        modifiers: NONE,
    });
    bench.harness.run();
    assert_ne!(bench.camera().target_mm, before.target_mm, "the view slid");
    assert_eq!(
        bench.camera().yaw_degrees,
        before.yaw_degrees,
        "it did not turn"
    );
    assert!(!bench.a_menu_is_open(), "a drag opens no menu");
}

/// The menu of a part in a locked layer says why it cannot be changed and
/// offers nothing that would change it.
#[test]
fn a_locked_parts_menu_says_why_and_offers_no_change() {
    let mut bench = Bench::with_parts("offers-locked-menu", &["2x4"]);
    let layer = bench.session().current_layer();
    bench
        .harness
        .state_mut()
        .session_mut()
        .set_locked(layer, true)
        .expect("the layer locks");
    bench.harness.run();
    let board = bench.nth(0);
    bench.right_click_at(bench.place_of(board));
    assert_eq!(bench.selected(), [board.get()]);
    assert!(bench.mentions(properties::LOCKED_ONE));
    for change in [
        menu::DUPLICATE.to_owned(),
        properties::delete_button(1),
        properties::quarter_turn_button(Axis::X, false),
        properties::SQUARE_UP.to_owned(),
    ] {
        assert_eq!(
            bench.entry_is_offered(&change),
            None,
            "{change} is not offered"
        );
    }
    assert_eq!(bench.entry_is_offered("Hide"), Some(true));
    bench.keep_window("7-the-menu-of-a-locked-part");
}

/// A right click on a joint's mark makes the joint current and offers
/// swap, fit again and remove; a right click on nothing offers what is
/// done to the view; a right click on a layer's block offers its widgets'
/// offers and adding its parts to the selection.
#[test]
fn the_menus_of_a_joint_the_empty_view_and_a_layer() {
    let mut bench = reference_bench("offers-joint-menu");
    // A mark the pointer lights up: one in sight, that a click picks.
    let marks: Vec<_> = bench.app().view().marks_shown().to_vec();
    let (joint, at) = marks
        .iter()
        .map(|(joint, at, _)| (*joint, egui::pos2(at[0], at[1])))
        .find(|(_, at)| {
            bench.harness.hover_at(*at);
            bench.harness.run();
            bench.app().view().hot_mark_words().is_some()
        })
        .expect("a mark in sight");
    let joints = bench.session().document().joints().len();
    bench.right_click_at(at);
    assert_eq!(bench.session().current_joint(), Some(joint));
    assert!(bench.a_menu_is_open());
    for words in [crate::panels::joint::SWAP, crate::panels::joint::FIT_AGAIN] {
        assert!(bench.entry_is_offered(words).is_some(), "{words}");
    }
    bench.keep_window("8-the-menu-of-a-joint");
    bench.entry(menu::REMOVE_JOINT).click();
    bench.harness.remove_cursor();
    bench.harness.run();
    assert_eq!(bench.session().document().joints().len(), joints - 1);
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::Z);

    // The empty view.
    bench.press(egui::Key::Escape);
    bench.right_click_at(bench.empty_place());
    assert!(bench.selected().is_empty());
    assert_eq!(bench.entry_is_offered("Select all"), Some(true));
    assert!(
        bench
            .entry_is_offered(&words(&bench, &Offer::XRay))
            .is_some()
    );
    bench.keep_window("9-the-menu-of-the-empty-view");
    bench.entry("Select all").click();
    bench.harness.remove_cursor();
    bench.harness.run();
    assert_eq!(bench.selected().len(), bench.parts().len());

    // A layer's block.
    bench.press(egui::Key::Escape);
    bench.press(egui::Key::PageDown);
    let first = bench.selected();
    let layers = bench.session().document().layers().to_vec();
    let other = layers
        .iter()
        .find(|layer| {
            bench
                .session()
                .document()
                .layer_of(PartId::new(first[0]))
                .is_some_and(|its| its.id != layer.id)
        })
        .expect("a second layer")
        .clone();
    let in_other = bench.session().document().parts_in(other.id).count();
    bench
        .widget(&crate::panels::layers::name_field(&other))
        .click_secondary();
    bench.harness.run();
    assert!(bench.a_menu_is_open(), "the layer's menu opens");
    bench.keep_window("10-the-menu-of-a-layer");
    bench.entry("Add its parts to the selection").click();
    bench.harness.remove_cursor();
    bench.harness.run();
    assert_eq!(bench.selected().len(), 1 + in_other);
}

/// The Selection menu holds what is done to the selected parts.
#[test]
fn the_selection_menu_holds_the_turns_the_wood_and_the_layer() {
    let mut bench = Bench::with_parts("offers-selection-menu", &["2x4"]);
    bench.press(egui::Key::PageDown);
    bench.click(menu::SELECTION);
    bench.entry(menu::TURN).hover();
    bench.harness.run();
    for words in [
        properties::quarter_turn_button(Axis::X, false),
        properties::quarter_turn_button(Axis::Z, true),
        properties::SQUARE_UP.to_owned(),
        menu::WOOD.to_owned(),
        menu::MOVE_TO_LAYER.to_owned(),
    ] {
        assert!(bench.entry_is_offered(&words).is_some(), "{words}");
    }
    bench.keep_window("11-the-selection-menu");
    let before = bench.session().document().parts()[0].placement.clone();
    bench
        .entry(&properties::quarter_turn_button(Axis::Y, false))
        .click();
    bench.harness.remove_cursor();
    bench.harness.run();
    assert_ne!(bench.session().document().parts()[0].placement, before);
}

// ----- Join by picking -----------------------------------------------------

/// Join with no two parts selected asks for them by clicks, with the
/// pointer alone: the status line asks for the first part, then the part
/// it meets, and the chooser opens on the second click. Escape, a right
/// click or a click on nothing leaves it, and the J key does as the
/// button does.
#[test]
fn join_by_picking_asks_for_two_parts_and_can_be_left() {
    let mut bench = Bench::with_parts("offers-join-picking", &["2x4", "plywood-3/4"]);
    bench.harness.run();
    let [board, sheet] = [bench.nth(0), bench.nth(1)];

    bench.press_tool(menu::JOIN);
    assert_eq!(bench.status(), JOIN_FIRST);
    assert!(
        bench.tool_is_on(menu::JOIN),
        "the button shows it is asking"
    );
    bench.click_at(bench.place_of(board), NONE);
    assert_eq!(bench.status(), JOIN_SECOND);
    assert_eq!(bench.selected(), [board.get()]);
    bench.keep_window("12-join-asks-for-the-part-it-meets");
    bench.click_at(bench.place_of(sheet), NONE);
    assert!(matches!(bench.dialog(), Dialog::Join { .. }));
    assert_eq!(bench.selected(), [board.get(), sheet.get()]);
    assert_eq!(bench.app().joining(), Joining::Off);
    bench.press(egui::Key::Escape);

    // Escape leaves it, and keeps the selection.
    bench.click_at(bench.place_of(board), NONE);
    bench.press_tool(menu::JOIN);
    assert_eq!(bench.status(), JOIN_FIRST);
    bench.press(egui::Key::Escape);
    assert_eq!(bench.status(), JOIN_STOPPED);
    assert_eq!(bench.app().joining(), Joining::Off);
    assert!(!bench.tool_is_on(menu::JOIN));
    assert_eq!(bench.selected(), [board.get()]);

    // A right click leaves it, and opens no menu.
    bench.press(egui::Key::J);
    assert_eq!(bench.app().joining(), Joining::First);
    bench.right_click_at(bench.place_of(sheet));
    assert_eq!(bench.app().joining(), Joining::Off);
    assert!(!bench.a_menu_is_open());

    // A click on nothing leaves it.
    bench.press_tool(menu::JOIN);
    bench.click_at(bench.place_of(sheet), NONE);
    assert_eq!(bench.app().joining(), Joining::Second(sheet));
    bench.click_at(bench.empty_place(), NONE);
    assert_eq!(bench.app().joining(), Joining::Off);
    assert_eq!(bench.status(), JOIN_STOPPED);
}

// ----- What the view leaves out --------------------------------------------

/// Hide, Isolate and Show all change the scene, the selection and the
/// status line, and no list: the cut list reads the same, and the project
/// has nothing new to save. A hidden part cannot be clicked, and Select
/// all and the next part pass it by.
#[test]
fn hide_and_isolate_change_the_view_and_nothing_in_the_project() {
    let mut bench = reference_bench("offers-isolate");
    bench.click("Cut list");
    let cut_list = bench.rows();
    assert!(!cut_list.is_empty());
    bench.click("Model");
    let document = bench.session().document().clone();
    let all = bench.parts();
    let leg = bench.nth(0);

    bench.click_at(bench.place_of(leg), NONE);
    assert_eq!(bench.selected(), [leg.get()]);
    bench.press(egui::Key::I);
    assert_eq!(bench.parts_on_show(), [leg.get()]);
    assert!(bench.says(&status::out_of_sight(all.len() - 1)));
    assert!(bench.says("Show all"), "the status line holds Show all");
    bench.press_tool("Frame all");
    bench.keep_window("13-the-bench-with-one-leg-isolated");
    // Select all and the next part pass the others by.
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::A);
    assert_eq!(bench.selected(), [leg.get()]);
    bench.press(egui::Key::PageDown);
    assert_eq!(bench.selected(), [leg.get()]);

    // Show all, from the status line.
    bench.click("Show all");
    assert_eq!(bench.parts_on_show().len(), all.len());
    assert!(!bench.mentions("out of sight"));

    // Hide the leg: it leaves the selection, and a click where it was
    // does not pick it.
    bench.press_tool("Frame all");
    let at = bench.place_of(leg);
    bench.click_at(at, NONE);
    bench.press(egui::Key::H);
    assert!(bench.selected().is_empty());
    assert!(!bench.parts_on_show().contains(&leg.get()));
    bench.click_at(at, NONE);
    assert!(!bench.selected().contains(&leg.get()));
    bench.press_with(egui::Modifiers::COMMAND, egui::Key::A);
    assert_eq!(bench.selected().len(), all.len() - 1);

    // No list and nothing in the project changed.
    assert_eq!(*bench.session().document(), document);
    assert!(!bench.session().is_changed());
    bench.click("Cut list");
    assert_eq!(bench.rows(), cut_list);
    bench.click("Model");

    // Shift+H shows them all again; so does opening a project.
    bench.press_with(egui::Modifiers::SHIFT, egui::Key::H);
    assert_eq!(bench.parts_on_show().len(), all.len());
}

/// X-ray draws every part see-through with all its edges, and parts can
/// still be clicked. By the image rule both pictures are made in this run:
/// the X-ray one differs from the solid one, and inside the bench's top,
/// where a solid top hides the frame, the X-ray picture shows lines.
#[test]
fn x_ray_shows_what_is_behind_and_the_joint_marks_can_be_taken_away() {
    let mut bench = reference_bench("offers-x-ray");
    bench.press_tool("Frame all");
    let solid = bench.view_in_window();
    bench.keep_window("14-the-bench-solid");
    bench.press(egui::Key::R);
    assert!(bench.app().switches().xray);
    assert!(
        bench
            .scene()
            .items
            .iter()
            .all(|item| item.look == Look::XRay)
    );
    let clear = bench.view_in_window();
    bench.keep_window("15-the-bench-in-x-ray");
    let differ = solid
        .pixels()
        .zip(clear.pixels())
        .filter(|(one, other)| {
            one.iter()
                .zip(other.iter())
                .any(|(a, b)| a.abs_diff(*b) > 24)
        })
        .count();
    let share = differ as f64 / solid.pixel_count();
    assert!(share > 0.05, "{share} of the view changed");
    // Parts are still picked.
    let leg = bench.nth(0);
    bench.click_at(bench.place_of(leg), NONE);
    assert_eq!(bench.selected(), [leg.get()]);
    bench.press(egui::Key::R);
    assert!(!bench.app().switches().xray);

    // The joints' marks: shown at the start, then taken away by K (M is
    // the tape measure's since round V2).
    assert!(!bench.app().view().marks_shown().is_empty());
    let (_, at, _) = bench.app().view().marks_shown()[0];
    let at = egui::pos2(at[0], at[1]);
    bench.press(egui::Key::K);
    assert!(!bench.app().switches().joint_marks);
    assert!(
        bench.app().view().marks_shown().is_empty(),
        "no mark is drawn"
    );
    bench.press(egui::Key::Escape);
    bench.click_at(at, NONE);
    assert_eq!(
        bench.session().current_joint(),
        None,
        "no joint can be clicked"
    );
    // Its hover says so.
    let marks = Offer::JointMarks.entry(&now_of(&bench, Page::Model));
    assert!(
        marks.says.contains("a joint cannot be clicked"),
        "{}",
        marks.says
    );
    bench.keep_window("16-the-bench-without-joint-marks");
}

// ----- The pictures ---------------------------------------------------------

/// Every picture the toolbar has, at 1 and at 2 pixels to the point, each
/// in a 28-point button, in the text colour on the panel's, with the name
/// of what it stands for beside it. Kept to be looked at.
///
/// Each picture must be heavy enough to read at a glance at 1x: at least
/// [`INKED_AT_1X`] of its pixels at full strength, which lines one point
/// wide do not reach (the pictures of round V1 had from 20 to 50); and the
/// three turns must differ from each other in many pixels, not only in a
/// small letter in a corner.
#[test]
fn the_toolbar_pictures_at_one_and_two_pixels_to_the_point() {
    use crate::drawings::{self, Drawing};
    const ROW: f32 = toolbar::BUTTON + 4.0;
    for scale in [1.0_f32, 2.0] {
        let gpu = egui_kittest::wgpu::create_render_state(
            eframe::egui_wgpu::WgpuSetup::CreateNew(
                eframe::egui_wgpu::WgpuSetupCreateNew::without_display_handle(),
            ),
            eframe::egui_wgpu::RendererOptions::PREDICTABLE,
        );
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(260.0, (Drawing::ALL.len() as f32) * ROW + 16.0))
            .with_pixels_per_point(scale)
            .with_render_cursor(false)
            .renderer(egui_kittest::wgpu::WgpuTestRenderer::from_render_state(gpu))
            .build_ui(|ui| {
                crate::app::set_the_look(ui.ctx());
                // The panel's colour all over, and the rows 8 points in
                // from the top left: a button's square, and the name.
                let all = ui.ctx().content_rect();
                ui.painter().rect_filled(all, 0.0, ui.visuals().panel_fill);
                let colour = ui.visuals().text_color();
                for (place, (drawing, name)) in Drawing::ALL.into_iter().enumerate() {
                    let top = 8.0 + place as f32 * ROW;
                    let rect = egui::Rect::from_min_size(
                        egui::pos2(8.0, top),
                        egui::vec2(toolbar::BUTTON, toolbar::BUTTON),
                    );
                    drawings::draw(ui.painter(), drawings::corner_in(rect), drawing, colour);
                    let words = egui::Rect::from_min_size(
                        egui::pos2(8.0 + toolbar::BUTTON + 10.0, top),
                        egui::vec2(200.0, toolbar::BUTTON),
                    );
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(words)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        |ui| ui.label(name),
                    );
                }
            });
        harness.run();
        for (_, name) in Drawing::ALL {
            harness.get_by_label(name);
        }
        let image = harness.render().expect("the sheet is drawn");
        let picture = Picture {
            width: image.width(),
            height: image.height(),
            rgba: image.into_raw(),
        };
        let name = if scale == 1.0 {
            "toolbar-pictures-1x"
        } else {
            "toolbar-pictures-2x"
        };
        // Kept before it is judged, so that a failure can be looked at.
        if let Some(path) = keep(name, &picture) {
            println!("kerf-app picture: {}", path.display());
        }
        let background = picture.pixel(1, 1);
        // Full strength: within a fifth of the text colour's own difference
        // from the panel's.
        let off = |pixel: &[u8; 4]| {
            pixel
                .iter()
                .zip(background.iter())
                .take(3)
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap_or(0)
        };
        let strongest = picture.pixels().map(off).max().unwrap_or(0);
        let full_strength = strongest - strongest / 5;
        let cell_of = |place: usize| {
            picture.crop(
                (8.0 * scale) as u32,
                ((8.0 + place as f32 * ROW) * scale) as u32,
                (toolbar::BUTTON * scale) as u32,
                (toolbar::BUTTON * scale) as u32,
            )
        };
        let mut turns = Vec::new();
        for (place, (drawing, _)) in Drawing::ALL.iter().enumerate() {
            let cell = cell_of(place);
            let full = cell
                .pixels()
                .filter(|pixel| off(pixel) >= full_strength)
                .count();
            if scale == 1.0 {
                assert!(
                    full >= INKED_AT_1X,
                    "{drawing:?} has {full} pixels at full strength at 1x; it needs \
                     {INKED_AT_1X} to be read at a glance"
                );
            }
            if matches!(
                drawing,
                Drawing::Turn(_) | Drawing::Group | Drawing::Isolate
            ) {
                turns.push((drawing, cell));
            }
        }
        if scale == 1.0 {
            // The three turns, each against the others, and Group against
            // Isolate, which once were both a dashed square with something
            // in it.
            let at = |wanted: Drawing| {
                turns
                    .iter()
                    .position(|(drawing, _)| **drawing == wanted)
                    .expect("the picture is on the sheet")
            };
            let pairs = [
                (at(Drawing::Turn(Axis::X)), at(Drawing::Turn(Axis::Y)), 20),
                (at(Drawing::Turn(Axis::X)), at(Drawing::Turn(Axis::Z)), 20),
                (at(Drawing::Turn(Axis::Y)), at(Drawing::Turn(Axis::Z)), 20),
                (at(Drawing::Group), at(Drawing::Isolate), ALIKE_NO_MORE),
            ];
            for (first, second, least) in pairs {
                let differ = turns[first]
                    .1
                    .pixels()
                    .zip(turns[second].1.pixels())
                    .filter(|(a, b)| {
                        a.iter()
                            .zip(b.iter())
                            .any(|(a, b)| a.abs_diff(*b) >= strongest / 2)
                    })
                    .count();
                assert!(
                    differ >= least,
                    "{:?} and {:?} differ in {differ} pixels at 1x; they need {least}",
                    turns[first].0,
                    turns[second].0
                );
            }
        }
    }
}

/// How many pixels Group and Isolate must differ in at 1x, at half the
/// strongest contrast: a third of a 28 pt button's 20 pt picture, about.
const ALIKE_NO_MORE: usize = 130;

/// How many pixels of each toolbar picture, at least, are drawn at full
/// strength at one pixel to the point.
const INKED_AT_1X: usize = 60;

/// The switches start as the brief says: Select several, X-ray and the
/// tape measure off, the joints' marks on.
#[test]
fn the_switches_start_off_but_the_marks() {
    assert_eq!(
        Switches::default(),
        Switches {
            several: false,
            lift: false,
            xray: false,
            joint_marks: true,
            measure: false,
            own_file_dialog: None,
        }
    );
}
