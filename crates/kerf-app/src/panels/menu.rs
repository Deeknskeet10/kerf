// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The menu bar: File, Edit, Selection, View and Project. The View menu
//! also chooses what the middle of the window shows, as its tabs do.
//!
//! Every menu but Project is a list of offers ([`crate::offers`]): the
//! table gives each entry its words, its key and whether it can be chosen
//! now. The Selection menu holds every offer that acts on the selected
//! parts. The Project menu holds what is set once for the whole project:
//! the wood a new part gets.

use eframe::egui;
use kerf_core::units::show;
use kerf_core::{Axis, Length, Units};

use crate::action::Actions;
use crate::offers::{self, Now, Offer, Slot};
use crate::session::Session;
use crate::shop::{Page, Saved};

/// The Undo entry when there is nothing to undo.
pub const UNDO: &str = "Undo";
/// The Redo entry when there is nothing to do again.
pub const REDO: &str = "Redo";
/// The entry that copies the selected parts.
pub const DUPLICATE: &str = "Duplicate";
/// The entry that deletes the selected parts, or the current joint.
pub const DELETE: &str = "Delete";
/// The entry that opens the chooser of joints for the two selected parts.
pub const JOIN: &str = "Join\u{2026}";
/// The entry that removes the current joint and leaves its parts, in the
/// Edit menu and in the joint's panel alike.
pub const REMOVE_JOINT: &str = "Remove joint";
/// The entry that grows the selection through joints.
pub const SELECT_JOINED: &str = "Select everything joined";
/// The menu of what can be done to the selected parts.
pub const SELECTION: &str = "Selection";
/// The Selection menu's submenu of woods.
pub const WOOD: &str = "Wood";
/// The Selection menu's submenu of layers.
pub const MOVE_TO_LAYER: &str = "Move to layer";

/// The Undo entry for a step with this label.
#[must_use]
pub fn undo_entry(label: &str) -> String {
    format!("{UNDO}: {label}")
}

/// The Redo entry for a step with this label.
#[must_use]
pub fn redo_entry(label: &str) -> String {
    format!("{REDO}: {label}")
}

/// The name of a units setting in the View menu, with a length written its
/// way so that the choice shows what it does: 28 1/2 inches, which every
/// setting writes exactly.
#[must_use]
pub fn units_entry(units: Units) -> String {
    // 57 half inches. A length for show, not the size of anything.
    let example = Length::from_nm(57 * (Length::NM_PER_INCH / 2));
    format!("{}, as in {}", units_name(units), show(example, units))
}

/// The short name of a units setting, as the toolbar's choice shows it.
#[must_use]
pub const fn units_short(units: Units) -> &'static str {
    match units {
        Units::FractionalInches => "Inches, fractions",
        Units::DecimalInches => "Inches, decimals",
        Units::Millimetres => "Millimetres",
    }
}

const fn units_name(units: Units) -> &'static str {
    match units {
        Units::FractionalInches => "Fractional inches",
        Units::DecimalInches => "Decimal inches",
        Units::Millimetres => "Millimetres",
    }
}

/// The menu that holds what is set for the whole project.
pub const PROJECT: &str = "Project";
/// The heading over the choice of the wood a new part gets.
pub const DEFAULT_WOOD: &str = "Wood for new parts";
/// What stands under that heading: what the choice does, by the model's
/// rule for the wood of a new part.
pub const DEFAULT_WOOD_RULE: &str = "A new part is made of this wood if its stock is sold in it, \
                                     and otherwise of the first wood its stock is sold in. Parts \
                                     already in the project keep their wood.";

/// How wide the Project menu is, in points: room for its rule on four
/// lines.
const PROJECT_WIDTH: f32 = 260.0;
/// How much of the window's height is left clear round the list of woods,
/// in points: the menu bar, the heading, the wood in use and the rule above
/// it, and the status line below.
const ROUND_THE_WOODS: f32 = 200.0;

/// The name of a wood in that choice, for a screen reader and for a test.
#[must_use]
pub fn default_wood_entry(wood: &str) -> String {
    format!("{DEFAULT_WOOD}: {wood}")
}

/// The line under the heading that names the wood in use. The list below
/// it may be longer than the window is tall, and the wood in use may then
/// be out of sight in it.
#[must_use]
pub fn default_wood_now(session: &Session) -> String {
    format!("Now: {}", default_wood_name(session))
}

/// What the status line says once the wood for new parts is set.
#[must_use]
pub fn default_wood_said(session: &Session) -> String {
    format!(
        "New parts are {}, where their stock is sold in it.",
        default_wood_name(session)
    )
}

/// The name of the wood a new part gets.
fn default_wood_name(session: &Session) -> String {
    let id = session.document().default_species();
    session
        .wood(id)
        .map_or_else(|| id.to_string(), |species| species.name.clone())
}

/// The Project menu: the wood a new part gets. The wood in use is named
/// under the heading. Every wood is a round button, and the one in use
/// holds a dot: which it is, is told by its name and by a shape, and not by
/// a colour.
fn project_menu(ui: &mut egui::Ui, now: &Now<'_>, actions: &mut Actions) {
    let session = now.session;
    ui.set_width(PROJECT_WIDTH);
    let room = (ui.ctx().content_rect().height() - ROUND_THE_WOODS).max(80.0);
    // A menu is given a height to start from, which is less than the list
    // of woods needs. It may have what the window has.
    ui.set_max_height(room + ROUND_THE_WOODS);
    // A menu spreads its entries to its full width. Words set that way
    // stand apart: these are set as a paragraph is.
    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.strong(DEFAULT_WOOD);
        ui.label(default_wood_now(session));
        ui.add(egui::Label::new(egui::RichText::new(DEFAULT_WOOD_RULE).weak()).wrap());
    });
    ui.add_space(2.0);
    egui::ScrollArea::vertical()
        .id_salt("kerf wood for new parts")
        .max_height(room)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // The woods the project uses first, then the others.
            let (in_use, others) = session.woods_in_use_first();
            for (heading, woods) in [(WOODS_IN_USE, in_use), (OTHER_WOODS, others)] {
                if woods.is_empty() {
                    continue;
                }
                ui.label(egui::RichText::new(heading).weak());
                for species in woods {
                    let entry = Offer::DefaultWood(species.id.clone()).entry(now);
                    let choice = ui
                        .radio(entry.on == Some(true), &entry.words)
                        .accessible_name(default_wood_entry(&entry.words));
                    if choice.clicked() {
                        actions.push(entry.action);
                        ui.close();
                    }
                }
                ui.add_space(4.0);
            }
        });
}

/// The heading over the woods the project uses, in the Project menu.
pub const WOODS_IN_USE: &str = "Used in this project";
/// The heading over the rest.
pub const OTHER_WOODS: &str = "Other woods";

/// The File menu's entry that holds the files Kerf writes for other
/// programs.
pub const EXPORT: &str = "Export";

/// The Export entry that saves `saved`: `Cut list as CSV…`, `Lists as
/// PDF…`, `Model as 3MF…`.
#[must_use]
pub fn export_entry(saved: Saved) -> String {
    let what = match saved {
        Saved::CutList => kerf_io::shop::words::CUT_LIST,
        Saved::ShoppingList => kerf_io::shop::words::SHOPPING_LIST,
        Saved::Lists => "Lists",
        Saved::ThreeMf | Saved::Stl => "Model",
    };
    format!("{what} as {}\u{2026}", saved.kind())
}

/// The File menu.
#[must_use]
pub fn file_list() -> Vec<Slot> {
    let mut export = Vec::new();
    for saved in Saved::ALL {
        // The lists for a spreadsheet, the lists for printing, and the
        // model, each a group of its own.
        if matches!(saved, Saved::Lists | Saved::ThreeMf) {
            export.push(Slot::Gap);
        }
        export.push(Slot::Offer(Offer::Export(saved)));
    }
    vec![
        Slot::Offer(Offer::New),
        Slot::Offer(Offer::Open),
        Slot::Gap,
        Slot::Offer(Offer::Save),
        Slot::Offer(Offer::SaveAs),
        Slot::Gap,
        Slot::Sub(EXPORT, export),
        Slot::Gap,
        Slot::Offer(Offer::OwnFileDialog),
        Slot::Gap,
        Slot::Offer(Offer::Quit),
    ]
}

/// The Edit menu. With a joint current, Delete takes the joint and leaves
/// its parts, so the entry in Delete's place is Remove joint, and says so.
#[must_use]
pub fn edit_list(now: &Now<'_>) -> Vec<Slot> {
    let joint = now.session.current_joint();
    let mut slots = vec![
        Slot::Offer(Offer::Undo),
        Slot::Offer(Offer::Redo),
        Slot::Gap,
        Slot::Offer(Offer::Duplicate),
    ];
    if joint.is_none() {
        slots.push(Slot::Offer(Offer::Delete));
    }
    slots.extend([
        Slot::Offer(Offer::SelectAll),
        Slot::Gap,
        Slot::Offer(Offer::Join),
        Slot::Offer(Offer::RemoveJoint(joint)),
        Slot::Offer(Offer::SelectJoined),
        Slot::Gap,
    ]);
    // The keyboard's way to pick parts: one at a time, and one more.
    for (forward, adding) in [(true, false), (false, false), (true, true), (false, true)] {
        slots.push(Slot::Offer(Offer::Neighbour { forward, adding }));
    }
    slots
}

/// The Selection menu: every offer that acts on the selected parts.
#[must_use]
pub fn selection_list(now: &Now<'_>) -> Vec<Slot> {
    let mut slots = copy_slots();
    slots.extend([
        Slot::Offer(Offer::DeleteParts),
        Slot::Gap,
        Slot::Offer(Offer::Join),
        Slot::Offer(Offer::SelectJoined),
        Slot::Gap,
        Slot::Sub(TURN, turn_slots()),
        Slot::Gap,
        Slot::Sub(WOOD, wood_slots(now)),
        Slot::Sub(MOVE_TO_LAYER, layer_slots(now)),
        Slot::Gap,
        Slot::Offer(Offer::Hide),
        Slot::Offer(Offer::Isolate),
    ]);
    slots
}

/// The sub-menu that holds the turns: the quarter turns about each axis,
/// the turns back, and Square up. Folded so that a part's right-click
/// menu stays short enough to leave the page tabs in sight.
pub const TURN: &str = "Turn";

/// The sub-menu that holds the three mirrors.
pub const MIRROR_SUB: &str = "Mirror";

/// The entries of the Turn sub-menu.
#[must_use]
pub fn turn_slots() -> Vec<Slot> {
    let mut slots: Vec<Slot> = Axis::ALL
        .map(|about| Slot::Offer(Offer::QuarterTurn(about)))
        .into();
    slots.extend(Axis::ALL.map(|about| Slot::Offer(Offer::TurnBack(about))));
    slots.extend([Slot::Gap, Slot::Offer(Offer::SquareUp)]);
    slots
}

/// The copies, the mirrors, the array and the groups: the head of the
/// Selection menu and of a part's right-click menu.
#[must_use]
pub fn copy_slots() -> Vec<Slot> {
    let mut slots = vec![
        Slot::Offer(Offer::Duplicate),
        Slot::Sub(
            MIRROR_SUB,
            Axis::ALL
                .map(|across| Slot::Offer(Offer::Mirror(across)))
                .into(),
        ),
    ];
    slots.extend([
        Slot::Offer(Offer::Array),
        Slot::Gap,
        Slot::Offer(Offer::Group),
        Slot::Offer(Offer::Ungroup),
        Slot::Gap,
    ]);
    slots
}

/// The woods the selected parts can be made of, as a submenu's entries:
/// those their stock is sold in first.
#[must_use]
pub fn wood_slots(now: &Now<'_>) -> Vec<Slot> {
    let session = now.session;
    let mut slots = Vec::new();
    let usual = session.woods_for_selection();
    if usual.is_empty() && !session.selection().is_empty() {
        slots.push(Slot::Note(
            crate::panels::properties::NO_WOOD_FOR_ALL.to_owned(),
        ));
    }
    let count = usual.len();
    for (place, wood) in offers::wood_choices(session).into_iter().enumerate() {
        if place == count && count > 0 {
            slots.push(Slot::Gap);
        }
        slots.push(Slot::Offer(Offer::Wood(wood)));
    }
    slots
}

/// The layers the selected parts can be moved to, as a submenu's entries.
#[must_use]
pub fn layer_slots(now: &Now<'_>) -> Vec<Slot> {
    now.session
        .document()
        .layers()
        .iter()
        .map(|layer| Slot::Offer(Offer::ToLayer(layer.id)))
        .collect()
}

/// The View menu: the pages, the units, the view's own moves and what it
/// leaves out, and its switches.
#[must_use]
pub fn view_list() -> Vec<Slot> {
    let mut slots: Vec<Slot> = Page::ALL
        .into_iter()
        .map(|page| Slot::Offer(Offer::Page(page)))
        .collect();
    slots.push(Slot::Gap);
    slots.extend(Units::ALL.map(|units| Slot::Offer(Offer::Units(units))));
    slots.extend([
        Slot::Gap,
        Slot::Offer(Offer::FrameAll),
        Slot::Offer(Offer::ZoomIn),
        Slot::Offer(Offer::ZoomOut),
        Slot::Gap,
        Slot::Offer(Offer::Hide),
        Slot::Offer(Offer::Isolate),
        Slot::Offer(Offer::ShowAll),
        Slot::Gap,
        Slot::Offer(Offer::XRay),
        Slot::Offer(Offer::JointMarks),
        Slot::Offer(Offer::SelectSeveral),
        Slot::Offer(Offer::Lift),
        Slot::Gap,
        Slot::Offer(Offer::Measure),
    ]);
    slots
}

/// Every list the menu bar holds, with the menu it is under: for the test
/// of the lists.
#[must_use]
pub fn every_list(now: &Now<'_>) -> Vec<(&'static str, Vec<Slot>)> {
    vec![
        ("File", file_list()),
        ("Edit", edit_list(now)),
        (SELECTION, selection_list(now)),
        ("View", view_list()),
    ]
}

/// Draws the menu bar.
pub fn show_bar(ui: &mut egui::Ui, now: &Now<'_>, actions: &mut Actions) {
    egui::MenuBar::new().ui(ui, |ui| {
        for (name, list) in every_list(now) {
            ui.menu_button(name, |ui| offers::menu_list(ui, &list, now, actions));
        }
        ui.menu_button(PROJECT, |ui| project_menu(ui, now, actions));
    });
}
