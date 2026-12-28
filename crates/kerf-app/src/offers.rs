// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Everything the window offers to do, each named once (ADR 0019).
//!
//! An [`Offer`] is one thing the user can ask for. [`Offer::entry`] is the
//! table: for each offer, as things stand now, its words, a sentence that
//! says what it does, its picture if it has one, its key if it has one,
//! whether it can be done now and if not why, whether it is a switch and is
//! on, what it acts on, and the [`Action`] it asks for.
//!
//! The menu bar, the toolbar, the right-click menus and the buttons of the
//! Properties panel are lists of offers. None of them writes an entry's
//! words, key or rule itself: each asks the table, and draws what it is
//! told with the few helpers at the foot of this file. The keyboard's
//! shortcuts come from the same table ([`crate::shortcuts`]).
//!
//! The table holds no rule of woodworking. Whether a part can be changed,
//! which woods a stock is sold in and what Undo would undo are asked of the
//! session; the table only says them.

use eframe::egui::{self, KeyboardShortcut, Modifiers};
use kerf_core::{Axis, JointId, LayerId, PartId, SpeciesId, Units, Visibility};

use crate::action::{Action, Actions};
use crate::drawings::Drawing;
use crate::panels::{layers, menu, properties};
use crate::session::{Session, Shift, axis_name};
use crate::shop::{Page, Saved};

/// One thing the window offers to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    /// File: start an empty project.
    New,
    /// File: open a project file.
    Open,
    /// File: save the project to its file.
    Save,
    /// File: save the project to a file to be chosen.
    SaveAs,
    /// File, Export: save a list or the model for another program.
    Export(Saved),
    /// File: close Kerf.
    Quit,
    /// File: the switch that sends every request for a file to Kerf's own
    /// dialog, not the desktop's chooser.
    OwnFileDialog,

    /// Undo the last step.
    Undo,
    /// Do the step undone again.
    Redo,
    /// Delete the selected parts, or the current joint if there is one: the
    /// Delete key.
    Delete,
    /// Delete the selected parts, with their joints, whether or not a joint
    /// is current.
    DeleteParts,
    /// Select every part that can be picked.
    SelectAll,
    /// The keyboard's way to pick: the next part, the one before, and each
    /// of those added to the selection.
    Neighbour {
        /// The next one, not the one before.
        forward: bool,
        /// Added to what is selected.
        adding: bool,
    },

    /// Copy the selected parts.
    Duplicate,
    /// Join parts: the chooser for the two selected, or for every place
    /// where several selected meet, or a click on each of two.
    Join,
    /// Grow the selection through joints.
    SelectJoined,
    /// A quarter turn of the selected parts about a world axis.
    QuarterTurn(Axis),
    /// A quarter turn back.
    TurnBack(Axis),
    /// Stand the selected parts square again.
    SquareUp,
    /// Make the selected parts of this wood.
    Wood(SpeciesId),
    /// Move the selected parts to this layer.
    ToLayer(LayerId),
    /// Take the selected parts out of the view.
    Hide,
    /// Take every other part out of the view.
    Isolate,
    /// Mirrored copies of the selected parts, in a plane square to this
    /// world axis, against them on its high side (ADR 0017).
    Mirror(Axis),
    /// The toolbar's one button for the three mirrors: it opens a small
    /// menu of them.
    MirrorMenu,
    /// A row of copies: opens the dialog that asks how many, how far and
    /// which way.
    Array,
    /// Put the selected parts in one group (ADR 0018).
    Group,
    /// Take the selected parts out of their groups.
    Ungroup,

    /// Read the joint's parts the other way round.
    SwapJoint(JointId),
    /// Fit the joint again to how its parts now meet.
    FitAgain(JointId),
    /// Remove the joint and leave its parts. `None` while no joint is
    /// current: the entry is then greyed and says how to pick one.
    RemoveJoint(Option<JointId>),

    /// Show, ghost or hide a layer.
    LayerWay(LayerId, Visibility),
    /// Lock or unlock a layer.
    LockLayer(LayerId),
    /// Make a layer the one new parts go to.
    CurrentLayer(LayerId),
    /// Move a layer up or down the list.
    MoveLayer(LayerId, Shift),
    /// Remove a layer.
    RemoveLayer(LayerId),
    /// Select a layer's parts, and nothing else.
    SelectLayer(LayerId),
    /// Add a layer's parts to the selection.
    AddLayerToSelection(LayerId),

    /// Show a page in the middle of the window.
    Page(Page),
    /// Show lengths in these units.
    Units(Units),
    /// Frame the whole project in the view.
    FrameAll,
    /// Bring the eye nearer.
    ZoomIn,
    /// Take the eye farther.
    ZoomOut,
    /// Bring back every part Hide and Isolate took out.
    ShowAll,
    /// The switch for the X-ray look.
    XRay,
    /// The switch for the joints' marks.
    JointMarks,
    /// The switch that makes every click add to the selection.
    SelectSeveral,
    /// The switch that makes every drag on a part lift it or lower it.
    Lift,
    /// The tape measure: a tool, on or off.
    Measure,

    /// Project: the wood a new part gets.
    DefaultWood(SpeciesId),
}

/// What an offer acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActsOn {
    /// The selected parts.
    Selection,
    /// The current joint, or the one whose mark was clicked.
    Joint,
    /// One layer.
    Layer,
    /// What the window shows, and not the project.
    View,
    /// The project as a whole.
    Project,
    /// The project's file.
    File,
}

/// The window's own switches: how the view shows the project and what a
/// click in it does. They are not saved and are no step to undo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Switches {
    /// Every click on a part adds it to the selection or takes it out.
    pub several: bool,
    /// Every drag on a part lifts it or lowers it, as a drag with Shift held
    /// does.
    pub lift: bool,
    /// Every part is drawn see-through, with all its edges.
    pub xray: bool,
    /// The joints' marks are drawn, and can be clicked.
    pub joint_marks: bool,
    /// The tape measure is in use: a click takes a point, and selects
    /// nothing.
    pub measure: bool,
    /// Whether Kerf's own file dialog is used in place of the desktop's
    /// chooser, or `None` where there is no choice. The file dialog holds
    /// it; the app copies it here each frame for the table to read.
    pub own_file_dialog: Option<bool>,
}

impl Default for Switches {
    fn default() -> Self {
        Self {
            several: false,
            lift: false,
            xray: false,
            joint_marks: true,
            measure: false,
            own_file_dialog: None,
        }
    }
}

/// How things stand, for the table to say what can be done.
#[derive(Debug, Clone, Copy)]
pub struct Now<'a> {
    /// The project, its selection and what is out of sight.
    pub session: &'a Session,
    /// What the middle of the window shows.
    pub page: Page,
    /// The window's switches.
    pub switches: Switches,
    /// Whether Join is asking for its parts by clicks.
    pub joining: bool,
}

/// One offer, as things stand now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its words, in a menu and for a screen reader.
    pub words: String,
    /// Shorter words for a place that already says what kind of thing it
    /// is, as a row named "Quarter turn" does. The full words are still
    /// what a screen reader hears.
    pub short: Option<String>,
    /// One sentence that says what it does.
    pub says: String,
    /// Its picture, if it has one.
    pub picture: Option<Drawing>,
    /// Its key, if it has one, as the menus show it.
    pub key: Option<KeyboardShortcut>,
    /// Why it cannot be done now, or `None` if it can.
    pub why_not: Option<String>,
    /// Whether it is on: a switch that is on, the one of a choice that is
    /// chosen, or Join while it asks for its parts. `None` for an offer
    /// that is never on.
    pub on: Option<bool>,
    /// Whether it is a plain offer, a switch or one of a choice.
    pub kind: Kind,
    /// What it acts on.
    pub acts_on: ActsOn,
    /// What it asks for.
    pub action: Action,
}

/// What sort of offer an entry is, which says how a menu draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Done when it is chosen.
    Plain,
    /// On or off: a menu draws it with a box that holds a tick when on.
    Switch,
    /// One of several: a menu draws it with a ring that holds a dot when
    /// it is the one chosen.
    Choice,
}

const CTRL: Modifiers = Modifiers::COMMAND;
const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
const NONE: Modifiers = Modifiers::NONE;
const SHIFT: Modifiers = Modifiers::SHIFT;

const fn key(modifiers: Modifiers, key: egui::Key) -> KeyboardShortcut {
    KeyboardShortcut::new(modifiers, key)
}

/// Why an offer on the selection cannot be done with nothing selected.
pub const SELECT_FIRST: &str = "Select a part first.";
/// Why Group cannot be done to a selection that is one whole group.
pub const ALREADY_ONE_GROUP: &str = "These parts are already one group.";
/// Why an offer that works on the 3D view cannot be done on a list page.
pub const NEEDS_THE_VIEW: &str = "This works on the 3D view. Show the Model page first.";
/// Why Remove joint cannot be done while no joint is current.
pub const PICK_A_JOINT: &str = "Click a joint's mark first.";

impl Offer {
    /// Every offer that has a key, each with its keys: the first is the one
    /// the menus show, and any other does the same. Save and Save As are
    /// here and are taken apart from the rest (`shortcuts::take_save`);
    /// Frame all and the zooms are taken by the 3D view itself.
    #[must_use]
    pub fn keys(&self) -> &'static [KeyboardShortcut] {
        use egui::Key;
        const NEW: [KeyboardShortcut; 1] = [key(CTRL, Key::N)];
        const OPEN: [KeyboardShortcut; 1] = [key(CTRL, Key::O)];
        const SAVE: [KeyboardShortcut; 1] = [key(CTRL, Key::S)];
        const SAVE_AS: [KeyboardShortcut; 1] = [key(CTRL_SHIFT, Key::S)];
        const UNDO: [KeyboardShortcut; 1] = [key(CTRL, Key::Z)];
        // Ctrl+Y is Redo on some keyboards' habits.
        const REDO: [KeyboardShortcut; 2] = [key(CTRL_SHIFT, Key::Z), key(CTRL, Key::Y)];
        const DELETE: [KeyboardShortcut; 1] = [key(NONE, Key::Delete)];
        const SELECT_ALL: [KeyboardShortcut; 1] = [key(CTRL, Key::A)];
        const NEXT: [KeyboardShortcut; 1] = [key(NONE, Key::PageDown)];
        const BEFORE: [KeyboardShortcut; 1] = [key(NONE, Key::PageUp)];
        const ADD_NEXT: [KeyboardShortcut; 1] = [key(SHIFT, Key::PageDown)];
        const ADD_BEFORE: [KeyboardShortcut; 1] = [key(SHIFT, Key::PageUp)];
        const DUPLICATE: [KeyboardShortcut; 1] = [key(CTRL, Key::D)];
        const JOIN: [KeyboardShortcut; 1] = [key(NONE, Key::J)];
        const SELECT_JOINED: [KeyboardShortcut; 1] = [key(SHIFT, Key::J)];
        const TURN_X: [KeyboardShortcut; 1] = [key(NONE, Key::X)];
        const TURN_Y: [KeyboardShortcut; 1] = [key(NONE, Key::Y)];
        const TURN_Z: [KeyboardShortcut; 1] = [key(NONE, Key::Z)];
        const BACK_X: [KeyboardShortcut; 1] = [key(SHIFT, Key::X)];
        const BACK_Y: [KeyboardShortcut; 1] = [key(SHIFT, Key::Y)];
        const BACK_Z: [KeyboardShortcut; 1] = [key(SHIFT, Key::Z)];
        const HIDE: [KeyboardShortcut; 1] = [key(NONE, Key::H)];
        const ISOLATE: [KeyboardShortcut; 1] = [key(NONE, Key::I)];
        const SHOW_ALL: [KeyboardShortcut; 1] = [key(SHIFT, Key::H)];
        const XRAY: [KeyboardShortcut; 1] = [key(NONE, Key::R)];
        // M is the tape measure's; K is the next free letter in "marks".
        const JOINT_MARKS: [KeyboardShortcut; 1] = [key(NONE, Key::K)];
        const MEASURE: [KeyboardShortcut; 1] = [key(NONE, Key::M)];
        const GROUP: [KeyboardShortcut; 1] = [key(CTRL, Key::G)];
        const UNGROUP: [KeyboardShortcut; 1] = [key(CTRL_SHIFT, Key::G)];
        const FRAME_ALL: [KeyboardShortcut; 1] = [key(NONE, Key::Home)];
        const ZOOM_IN: [KeyboardShortcut; 1] = [key(NONE, Key::Plus)];
        const ZOOM_OUT: [KeyboardShortcut; 1] = [key(NONE, Key::Minus)];
        match self {
            Self::New => &NEW,
            Self::Open => &OPEN,
            Self::Save => &SAVE,
            Self::SaveAs => &SAVE_AS,
            Self::Undo => &UNDO,
            Self::Redo => &REDO,
            Self::Delete => &DELETE,
            Self::SelectAll => &SELECT_ALL,
            Self::Neighbour {
                forward: true,
                adding: false,
            } => &NEXT,
            Self::Neighbour {
                forward: false,
                adding: false,
            } => &BEFORE,
            Self::Neighbour {
                forward: true,
                adding: true,
            } => &ADD_NEXT,
            Self::Neighbour {
                forward: false,
                adding: true,
            } => &ADD_BEFORE,
            Self::Duplicate => &DUPLICATE,
            Self::Join => &JOIN,
            Self::SelectJoined => &SELECT_JOINED,
            Self::QuarterTurn(Axis::X) => &TURN_X,
            Self::QuarterTurn(Axis::Y) => &TURN_Y,
            Self::QuarterTurn(Axis::Z) => &TURN_Z,
            Self::TurnBack(Axis::X) => &BACK_X,
            Self::TurnBack(Axis::Y) => &BACK_Y,
            Self::TurnBack(Axis::Z) => &BACK_Z,
            Self::Hide => &HIDE,
            Self::Isolate => &ISOLATE,
            Self::ShowAll => &SHOW_ALL,
            Self::XRay => &XRAY,
            Self::JointMarks => &JOINT_MARKS,
            Self::Measure => &MEASURE,
            Self::Group => &GROUP,
            Self::Ungroup => &UNGROUP,
            Self::FrameAll => &FRAME_ALL,
            Self::ZoomIn => &ZOOM_IN,
            Self::ZoomOut => &ZOOM_OUT,
            _ => &[],
        }
    }

    /// Every offer that has a key, the ones whose key names more modifier
    /// keys first: egui matches a key held with more modifiers than it
    /// names, so Shift+X has to be tried before X.
    #[must_use]
    pub fn keyed() -> Vec<Self> {
        let mut keyed: Vec<Self> = [
            Self::New,
            Self::Open,
            Self::Save,
            Self::SaveAs,
            Self::Undo,
            Self::Redo,
            Self::Delete,
            Self::SelectAll,
            Self::Neighbour {
                forward: true,
                adding: false,
            },
            Self::Neighbour {
                forward: false,
                adding: false,
            },
            Self::Neighbour {
                forward: true,
                adding: true,
            },
            Self::Neighbour {
                forward: false,
                adding: true,
            },
            Self::Duplicate,
            Self::Join,
            Self::SelectJoined,
            Self::QuarterTurn(Axis::X),
            Self::QuarterTurn(Axis::Y),
            Self::QuarterTurn(Axis::Z),
            Self::TurnBack(Axis::X),
            Self::TurnBack(Axis::Y),
            Self::TurnBack(Axis::Z),
            Self::Hide,
            Self::Isolate,
            Self::ShowAll,
            Self::XRay,
            Self::JointMarks,
            Self::Measure,
            Self::Group,
            Self::Ungroup,
            Self::FrameAll,
            Self::ZoomIn,
            Self::ZoomOut,
        ]
        .into_iter()
        .collect();
        keyed.sort_by_key(|offer| {
            std::cmp::Reverse(
                offer
                    .keys()
                    .first()
                    .map_or(0, |key| modifier_count(key.modifiers)),
            )
        });
        keyed
    }

    /// Whether its key is taken by the 3D view itself, which has the
    /// keyboard once it is clicked, and not by the window's shortcuts.
    #[must_use]
    pub const fn key_is_the_views(&self) -> bool {
        matches!(self, Self::FrameAll | Self::ZoomIn | Self::ZoomOut)
    }

    /// The offer as things stand now: the table.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "the table: one arm for each offer, which is the point"
    )]
    pub fn entry(&self, now: &Now<'_>) -> Entry {
        let session = now.session;
        let document = session.document();
        let selected = session.selection().len();
        let nothing = (selected == 0).then(|| SELECT_FIRST.to_owned());
        // Why the selected parts cannot be changed, in the document's own
        // words, if one of them cannot.
        let locked = || {
            session
                .selection()
                .iter()
                .find(|part| session.is_locked(**part))
                .and_then(|part| session.why_not_changed(*part))
        };
        let change = || nothing.clone().or_else(locked);
        let view_only = || (now.page != Page::Model).then(|| NEEDS_THE_VIEW.to_owned());
        let some_parts = (!document.parts().is_empty()).then_some(()).map_or_else(
            || Some("The project has no parts yet.".to_owned()),
            |()| None,
        );

        let mut entry = Entry {
            words: String::new(),
            short: None,
            says: String::new(),
            picture: None,
            key: self.keys().first().copied(),
            why_not: None,
            on: None,
            kind: Kind::Plain,
            acts_on: ActsOn::Project,
            action: Action::FrameAll,
        };
        let mut fill = |words: &str, says: &str, acts_on: ActsOn, action: Action| {
            entry.words = words.to_owned();
            entry.says = says.to_owned();
            entry.acts_on = acts_on;
            entry.action = action;
        };
        match self {
            Self::New => fill(
                "New",
                "Starts an empty project. If this one has changes that are not saved, Kerf asks \
                 first.",
                ActsOn::File,
                Action::New,
            ),
            Self::Open => fill(
                "Open\u{2026}",
                "Opens a project file in place of this one. Kerf asks first about changes that \
                 are not saved.",
                ActsOn::File,
                Action::Open,
            ),
            Self::Save => fill(
                "Save",
                "Saves the project to its file, or asks where if it has none.",
                ActsOn::File,
                Action::Save,
            ),
            Self::SaveAs => fill(
                "Save As\u{2026}",
                "Saves the project to a file you choose, and goes on with that file.",
                ActsOn::File,
                Action::SaveAs,
            ),
            Self::Export(saved) => fill(
                &menu::export_entry(*saved),
                "Saves a file for another program. The project file is not changed.",
                ActsOn::File,
                Action::SaveList(*saved),
            ),
            Self::Quit => fill(
                "Quit",
                "Closes Kerf. If the project has changes that are not saved, Kerf asks first.",
                ActsOn::File,
                Action::Quit,
            ),
            Self::OwnFileDialog => {
                // Where there is no other chooser, Kerf's own is all there
                // is: shown on, and greyed with the reason.
                let own = now.switches.own_file_dialog;
                fill(
                    OWN_FILE_DIALOG,
                    "While it is on, Open, Save and the exports use Kerf's own dialog, drawn in \
                     its window, instead of the desktop's file chooser. Kerf turns it on by \
                     itself when the desktop's chooser cannot be used.",
                    ActsOn::View,
                    Action::SetOwnFileDialog(!own.unwrap_or(true)),
                );
                entry.on = Some(own.unwrap_or(true));
                entry.kind = Kind::Switch;
                entry.why_not = own.is_none().then(|| NO_OTHER_CHOOSER.to_owned());
            }

            Self::Undo => {
                let words = session
                    .undo_label()
                    .map_or_else(|| menu::UNDO.to_owned(), menu::undo_entry);
                fill(
                    &words,
                    "Takes the last change back.",
                    ActsOn::Project,
                    Action::Undo,
                );
                entry.short = Some(menu::UNDO.to_owned());
                entry.picture = Some(Drawing::Undo);
                entry.why_not = session
                    .undo_label()
                    .is_none()
                    .then(|| "There is nothing to undo.".to_owned());
            }
            Self::Redo => {
                let words = session
                    .redo_label()
                    .map_or_else(|| menu::REDO.to_owned(), menu::redo_entry);
                fill(
                    &words,
                    "Makes the change that was undone again.",
                    ActsOn::Project,
                    Action::Redo,
                );
                entry.short = Some(menu::REDO.to_owned());
                entry.picture = Some(Drawing::Redo);
                entry.why_not = session
                    .redo_label()
                    .is_none()
                    .then(|| "There is nothing to do again.".to_owned());
            }
            Self::Delete => {
                fill(
                    menu::DELETE,
                    "Deletes the selected parts, with their joints. While a joint is picked it \
                     takes away only the joint, and leaves its parts.",
                    ActsOn::Selection,
                    Action::DeleteSelected,
                );
                entry.picture = Some(Drawing::Delete);
                // A joint that is picked is taken away whatever its parts'
                // layers; parts in a locked layer are not.
                entry.why_not = if session.current_joint().is_some() {
                    nothing
                } else {
                    change()
                };
            }
            Self::DeleteParts => {
                fill(
                    &properties::delete_button(selected.max(1)),
                    "Deletes the selected parts, with every joint that joins one of them.",
                    ActsOn::Selection,
                    Action::DeleteParts,
                );
                entry.why_not = change();
            }
            Self::SelectAll => {
                fill(
                    "Select all",
                    "Selects every part that can be picked: not those in a hidden or ghost \
                     layer, or out of sight.",
                    ActsOn::Project,
                    Action::SelectAll,
                );
                entry.why_not = some_parts;
            }
            Self::Neighbour { forward, adding } => {
                let words = match (forward, adding) {
                    (true, false) => "Select the next part",
                    (false, false) => "Select the part before",
                    (true, true) => "Select the next part too",
                    (false, true) => "Select the part before too",
                };
                fill(
                    words,
                    "The keyboard's way to pick parts, one at a time in the order they were \
                     made.",
                    ActsOn::Project,
                    Action::SelectNeighbour {
                        forward: *forward,
                        adding: *adding,
                    },
                );
                entry.why_not = some_parts;
            }

            Self::Mirror(across) => {
                fill(
                    &mirror_words(*across),
                    &format!(
                        "Makes a mirror image of the selected parts, with the joints between \
                         them. The copy lands beside them on the side {} grows towards, and \
                         is left selected to be dragged into place. One step.",
                        axis_name(*across)
                    ),
                    ActsOn::Selection,
                    Action::Mirror(*across),
                );
                entry.short = Some(format!("Along {}", axis_name(*across)));
                entry.picture = Some(Drawing::Mirror);
                entry.why_not = change();
            }
            Self::MirrorMenu => {
                fill(
                    MIRROR,
                    "Makes a mirror image of the selected parts, with the joints between them: \
                     choose which way.",
                    ActsOn::Selection,
                    Action::Mirror(Axis::X),
                );
                entry.picture = Some(Drawing::Mirror);
                entry.why_not = change();
            }
            Self::Array => {
                fill(
                    ARRAY,
                    "Makes a row of copies of the selected parts: how many, how far apart and \
                     which way. One step.",
                    ActsOn::Selection,
                    Action::OpenArray,
                );
                entry.picture = Some(Drawing::Array);
                entry.why_not = change();
            }
            Self::Group => {
                fill(
                    GROUP,
                    "Puts the selected parts in one group: a click on one of them selects them \
                     all, and a second click the one.",
                    ActsOn::Selection,
                    Action::Group,
                );
                entry.picture = Some(Drawing::Group);
                // Every part of one group, and no other, is that group already:
                // grouping them again would change nothing but its number.
                let one_group = session
                    .selected_group()
                    .is_some_and(|(group, _)| document.group_members(group).count() == selected);
                entry.why_not = change().or_else(|| {
                    if selected < 2 {
                        Some("Select two parts or more to group them.".to_owned())
                    } else if one_group {
                        Some(ALREADY_ONE_GROUP.to_owned())
                    } else {
                        None
                    }
                });
            }
            Self::Ungroup => {
                fill(
                    UNGROUP,
                    "Takes the selected parts out of their groups. The parts stay as they are.",
                    ActsOn::Selection,
                    Action::Ungroup,
                );
                entry.picture = Some(Drawing::Ungroup);
                // Only the grouped parts are changed, so only their layers
                // can refuse it.
                let grouped: Vec<PartId> = session
                    .selection()
                    .iter()
                    .copied()
                    .filter(|part| {
                        document
                            .part(*part)
                            .is_some_and(|held| held.group.is_some())
                    })
                    .collect();
                entry.why_not = nothing.clone().or_else(|| {
                    if grouped.is_empty() {
                        Some("No selected part is in a group.".to_owned())
                    } else {
                        grouped
                            .iter()
                            .find(|part| session.is_locked(**part))
                            .and_then(|part| session.why_not_changed(*part))
                    }
                });
            }
            Self::Duplicate => {
                fill(
                    menu::DUPLICATE,
                    "Makes a copy of the selected parts beside them, and selects the copy.",
                    ActsOn::Selection,
                    Action::Duplicate,
                );
                entry.picture = Some(Drawing::Duplicate);
                entry.why_not = change();
            }
            Self::Join => {
                fill(
                    menu::JOIN,
                    "With two parts selected, opens the choice of joints for them; with more, \
                     the choice for every place where two of them meet, all joined in one step. \
                     Otherwise asks you to click the two parts, in the status line. Esc stops it.",
                    ActsOn::Selection,
                    Action::OpenJoin,
                );
                entry.picture = Some(Drawing::Join);
                entry.on = Some(now.joining);
                entry.why_not = if document.parts().len() < 2 {
                    Some("A joint needs two parts, and the project has fewer.".to_owned())
                } else if selected != 2 && !now.joining {
                    view_only()
                } else {
                    None
                };
            }
            Self::SelectJoined => {
                fill(
                    menu::SELECT_JOINED,
                    "Adds every part joined to a selected part, and the parts joined to those, \
                     to the selection.",
                    ActsOn::Selection,
                    Action::SelectJoined,
                );
                entry.why_not = nothing.or_else(|| {
                    document
                        .joints()
                        .is_empty()
                        .then(|| "The project has no joints.".to_owned())
                });
            }
            Self::QuarterTurn(about) | Self::TurnBack(about) => {
                let back = matches!(self, Self::TurnBack(_));
                let way = match (about, back) {
                    (Axis::Z, false) => "as on a turntable, counter-clockwise seen from above",
                    (Axis::Z, true) => "as on a turntable, clockwise seen from above",
                    (_, false) => "counter-clockwise seen from the end of the axis's arrow",
                    (_, true) => "clockwise seen from the end of the axis's arrow",
                };
                fill(
                    &properties::quarter_turn_button(*about, back),
                    &format!(
                        "Turns the selected parts a quarter turn about {}, {way}.",
                        axis_name(*about)
                    ),
                    ActsOn::Selection,
                    Action::QuarterTurn(*about, if back { -1 } else { 1 }),
                );
                entry.short = Some(format!("about {}", axis_name(*about)));
                entry.picture = (!back).then_some(Drawing::Turn(*about));
                entry.why_not = change();
            }
            Self::SquareUp => {
                fill(
                    properties::SQUARE_UP,
                    "Takes the turns by an angle off again, so that the part stands square the \
                     way it faced before them.",
                    ActsOn::Selection,
                    Action::SquareUp,
                );
                entry.why_not = nothing.or_else(|| {
                    (!session.selection_is_off_square())
                        .then(|| "Every selected part stands square already.".to_owned())
                });
            }
            Self::Wood(id) => {
                let name = session
                    .wood(id)
                    .map_or_else(|| id.to_string(), |wood| wood.name.clone());
                fill(
                    &name,
                    &format!("Makes the selected parts of {name}, as one step."),
                    ActsOn::Selection,
                    Action::SetSpecies(id.clone()),
                );
                entry.on = Some(
                    selected > 0
                        && session
                            .selection()
                            .iter()
                            .all(|part| document.part(*part).is_some_and(|p| &p.species == id)),
                );
                entry.kind = Kind::Choice;
                entry.why_not = change();
            }
            Self::ToLayer(id) => {
                let name = document
                    .layer(*id)
                    .map_or_else(|| id.to_string(), |layer| layer.name.clone());
                fill(
                    &name,
                    &format!("Moves the selected parts to {name}, as one step."),
                    ActsOn::Selection,
                    Action::MoveToLayer(*id),
                );
                entry.on = Some(
                    selected > 0
                        && session
                            .selection()
                            .iter()
                            .all(|part| document.part(*part).is_some_and(|p| p.layer == *id)),
                );
                entry.kind = Kind::Choice;
                entry.why_not = change();
            }
            Self::Hide => {
                fill(
                    "Hide",
                    "Takes the selected parts out of the view until Show all. Nothing is \
                     saved and no list changes.",
                    ActsOn::Selection,
                    Action::Hide,
                );
                entry.picture = Some(Drawing::Hide);
                entry.why_not = view_only().or(nothing);
            }
            Self::Isolate => {
                fill(
                    "Isolate",
                    "Takes every part that is not selected out of the view until Show all. \
                     Nothing is saved and no list changes.",
                    ActsOn::Selection,
                    Action::Isolate,
                );
                entry.picture = Some(Drawing::Isolate);
                entry.why_not = view_only().or(nothing);
            }

            Self::SwapJoint(joint) => {
                fill(
                    crate::panels::joint::SWAP,
                    "Reads how the parts meet the other way round: which part takes the cut \
                     that adds wood, or which side of a cross is cut.",
                    ActsOn::Joint,
                    Action::SwapJoint(*joint),
                );
                entry.why_not = session
                    .swap_of(*joint)
                    .is_none()
                    .then(|| "These parts meet one way only.".to_owned());
            }
            Self::FitAgain(joint) => {
                fill(
                    crate::panels::joint::FIT_AGAIN,
                    "Finds how the parts meet now, and fits the joint to that, keeping its \
                     kind and its settings.",
                    ActsOn::Joint,
                    Action::FitAgain(*joint),
                );
                let refits = session.worked(*joint).is_some_and(|worked| {
                    matches!(worked.state, kerf_joints::JointState::DoesNotFit(_))
                        && worked.values.is_none()
                });
                entry.why_not =
                    (!refits).then(|| "The joint fits the way its parts meet.".to_owned());
            }
            Self::RemoveJoint(joint) => {
                fill(
                    menu::REMOVE_JOINT,
                    "Takes the joint away. The parts stay where they are, at their sizes.",
                    ActsOn::Joint,
                    joint.map_or(Action::DeleteSelected, Action::RemoveJoint),
                );
                // While a joint is current the Delete key removes it.
                entry.key = joint.and(Self::Delete.keys().first().copied());
                entry.why_not = joint.is_none().then(|| PICK_A_JOINT.to_owned());
            }

            Self::LayerWay(layer, way) => {
                let word = layers::WAYS
                    .iter()
                    .find(|(each, _)| each == way)
                    .map_or("", |(_, word)| word);
                fill(
                    word,
                    match way {
                        Visibility::Shown => "Shows the layer's parts, to be picked and changed.",
                        Visibility::Ghosted => {
                            "Shows the layer's parts faintly. They cannot be picked."
                        }
                        Visibility::Hidden => "Takes the layer's parts out of the view.",
                    },
                    ActsOn::Layer,
                    Action::SetVisibility(*layer, *way),
                );
                entry.on = Some(document.layer(*layer).is_some_and(|l| l.visibility == *way));
                entry.kind = Kind::Choice;
            }
            Self::LockLayer(layer) => {
                let locked = document.layer(*layer).is_some_and(|l| l.locked);
                fill(
                    "Locked",
                    "A locked layer's parts can be seen and picked, and cannot be changed.",
                    ActsOn::Layer,
                    Action::SetLocked(*layer, !locked),
                );
                entry.on = Some(locked);
                entry.kind = Kind::Switch;
            }
            Self::CurrentLayer(layer) => {
                let current = session.current_layer() == *layer;
                fill(
                    "New parts go here",
                    "Makes this the layer new parts go to.",
                    ActsOn::Layer,
                    Action::MakeCurrent(*layer),
                );
                entry.on = Some(current);
                entry.kind = Kind::Choice;
            }
            Self::MoveLayer(layer, shift) => {
                let place = document.layers().iter().position(|l| l.id == *layer);
                let last = document.layers().len().saturating_sub(1);
                let (word, says, at_end) = match shift {
                    Shift::Up => ("Up", "Moves the layer up the list.", place == Some(0)),
                    Shift::Down => (
                        "Down",
                        "Moves the layer down the list.",
                        place == Some(last),
                    ),
                };
                fill(word, says, ActsOn::Layer, Action::MoveLayer(*layer, *shift));
                entry.why_not = at_end.then(|| "It is at that end of the list.".to_owned());
            }
            Self::RemoveLayer(layer) => fill(
                "Remove",
                "Removes the layer. A layer that holds parts, or the last one, is kept.",
                ActsOn::Layer,
                Action::RemoveLayer(*layer),
            ),
            Self::SelectLayer(layer) | Self::AddLayerToSelection(layer) => {
                let adding = matches!(self, Self::AddLayerToSelection(_));
                if adding {
                    fill(
                        "Add its parts to the selection",
                        "Selects the layer's parts as well as what is selected already.",
                        ActsOn::Layer,
                        Action::AddLayerToSelection(*layer),
                    );
                } else {
                    fill(
                        layers::SELECT_PARTS,
                        "Selects the parts in this layer and no others. What you then change in \
                         Properties, such as the wood, is changed for all of them in one step.",
                        ActsOn::Layer,
                        Action::SelectLayer(*layer),
                    );
                }
                let shown = document.layer(*layer).map(|l| l.visibility);
                let holds = document.parts_in(*layer).next().is_some();
                entry.why_not = if !holds {
                    Some("This layer holds no parts.".to_owned())
                } else if shown != Some(Visibility::Shown) {
                    Some(
                        "The parts of a layer that is hidden or a ghost cannot be picked. Choose \
                         Shown first."
                            .to_owned(),
                    )
                } else {
                    None
                };
            }

            Self::Page(page) => {
                fill(
                    page.name(),
                    "Shows this page in the middle of the window.",
                    ActsOn::View,
                    Action::ShowPage(*page),
                );
                entry.on = Some(now.page == *page);
                entry.kind = Kind::Choice;
            }
            Self::Units(units) => {
                fill(
                    &menu::units_entry(*units),
                    "Shows every length in these units. Sizes do not change.",
                    ActsOn::Project,
                    Action::SetUnits(*units),
                );
                entry.short = Some(menu::units_short(*units).to_owned());
                entry.on = Some(document.units() == *units);
                entry.kind = Kind::Choice;
            }
            Self::FrameAll => {
                fill(
                    "Frame all",
                    "Turns and moves the view so that the whole project is in it.",
                    ActsOn::View,
                    Action::FrameAll,
                );
                entry.picture = Some(Drawing::FrameAll);
                entry.why_not = view_only();
            }
            Self::ZoomIn => {
                fill(
                    "Zoom in",
                    "Brings the view nearer.",
                    ActsOn::View,
                    Action::ZoomIn,
                );
                entry.why_not = view_only();
            }
            Self::ZoomOut => {
                fill(
                    "Zoom out",
                    "Takes the view farther away.",
                    ActsOn::View,
                    Action::ZoomOut,
                );
                entry.why_not = view_only();
            }
            Self::ShowAll => {
                fill(
                    "Show all",
                    "Brings back every part that Hide or Isolate took out of the view.",
                    ActsOn::View,
                    Action::ShowAll,
                );
                entry.picture = Some(Drawing::ShowAll);
                entry.why_not = (session.out_of_sight_count() == 0)
                    .then(|| "Every part is in sight.".to_owned());
            }
            Self::XRay => {
                fill(
                    "X-ray",
                    "Draws every part see-through with all its edges, so that a tenon shows \
                     inside its mortise. Parts can still be clicked.",
                    ActsOn::View,
                    Action::SetXRay(!now.switches.xray),
                );
                entry.picture = Some(Drawing::XRay);
                entry.on = Some(now.switches.xray);
                entry.kind = Kind::Switch;
                entry.why_not = view_only();
            }
            Self::JointMarks => {
                fill(
                    "Joint marks",
                    "Shows a mark at each joint, to click it by. With the marks off, a joint \
                     cannot be clicked in the view: pick it from a part's list of joints.",
                    ActsOn::View,
                    Action::SetJointMarks(!now.switches.joint_marks),
                );
                entry.picture = Some(Drawing::JointMarks);
                entry.on = Some(now.switches.joint_marks);
                entry.kind = Kind::Switch;
                entry.why_not = view_only();
            }
            Self::Measure => {
                fill(
                    MEASURE,
                    "Click a corner or a face, then another: the line between them is read \
                     straight and along each axis. It changes nothing; Escape puts it away.",
                    ActsOn::View,
                    Action::SetMeasure(!now.switches.measure),
                );
                entry.picture = Some(Drawing::Measure);
                entry.on = Some(now.switches.measure);
                entry.kind = Kind::Switch;
                entry.why_not = view_only();
            }
            Self::Lift => {
                fill(
                    LIFT,
                    "While it is on, a drag on a part lifts it or lowers it, as a drag with \
                     Shift held does, and moves it nowhere else.",
                    ActsOn::View,
                    Action::SetLift(!now.switches.lift),
                );
                entry.picture = Some(Drawing::Lift);
                entry.on = Some(now.switches.lift);
                entry.kind = Kind::Switch;
                entry.why_not = view_only();
            }
            Self::SelectSeveral => {
                fill(
                    "Select several",
                    "While it is on, a click on a part adds it to the selection or takes it \
                     out, as a Shift-click does, and a click on empty space keeps the \
                     selection.",
                    ActsOn::View,
                    Action::SetSeveral(!now.switches.several),
                );
                entry.picture = Some(Drawing::SelectSeveral);
                entry.on = Some(now.switches.several);
                entry.kind = Kind::Switch;
                entry.why_not = view_only();
            }

            Self::DefaultWood(id) => {
                let name = session
                    .wood(id)
                    .map_or_else(|| id.to_string(), |wood| wood.name.clone());
                fill(
                    &name,
                    menu::DEFAULT_WOOD_RULE,
                    ActsOn::Project,
                    Action::SetDefaultWood(id.clone()),
                );
                entry.on = Some(document.default_species() == id);
                entry.kind = Kind::Choice;
            }
        }
        entry
    }

    /// Every offer there is as things stand: one for each wood, layer,
    /// page and units setting, and the joint offers for the current joint.
    /// The lists' test holds every one of these that acts on the selection
    /// to its places.
    #[cfg(test)]
    #[must_use]
    pub fn every(now: &Now<'_>) -> Vec<Self> {
        let session = now.session;
        let document = session.document();
        let mut every = vec![
            Self::New,
            Self::Open,
            Self::Save,
            Self::SaveAs,
            Self::Quit,
            Self::OwnFileDialog,
            Self::Undo,
            Self::Redo,
            Self::Delete,
            Self::DeleteParts,
            Self::SelectAll,
            Self::Duplicate,
            Self::Join,
            Self::SelectJoined,
            Self::SquareUp,
            Self::Hide,
            Self::Isolate,
            Self::MirrorMenu,
            Self::Array,
            Self::Group,
            Self::Ungroup,
            Self::Measure,
            Self::RemoveJoint(session.current_joint()),
            Self::FrameAll,
            Self::ZoomIn,
            Self::ZoomOut,
            Self::ShowAll,
            Self::XRay,
            Self::JointMarks,
            Self::SelectSeveral,
            Self::Lift,
        ];
        every.extend(Saved::ALL.map(Self::Export));
        for forward in [true, false] {
            for adding in [false, true] {
                every.push(Self::Neighbour { forward, adding });
            }
        }
        for about in Axis::ALL {
            every.push(Self::QuarterTurn(about));
            every.push(Self::TurnBack(about));
            every.push(Self::Mirror(about));
        }
        every.extend(wood_choices(session).into_iter().map(Self::Wood));
        for layer in document.layers() {
            every.push(Self::ToLayer(layer.id));
            every.extend(layer_offers(layer.id));
        }
        if let Some(joint) = session.current_joint() {
            every.push(Self::SwapJoint(joint));
            every.push(Self::FitAgain(joint));
        }
        every.extend(Page::ALL.map(Self::Page));
        every.extend(Units::ALL.map(Self::Units));
        every.extend(
            session
                .all_woods()
                .iter()
                .map(|wood| Self::DefaultWood(wood.id.clone())),
        );
        every
    }
}

/// The File menu's switch for Kerf's own file dialog.
pub const OWN_FILE_DIALOG: &str = "Use Kerf's own file dialog";

/// Why the switch for Kerf's own file dialog cannot be turned off.
#[cfg(target_os = "linux")]
pub const NO_OTHER_CHOOSER: &str =
    "Kerf was started with --own-file-dialog, so it uses its own until it is closed.";
/// Why the switch for Kerf's own file dialog cannot be turned off.
#[cfg(not(target_os = "linux"))]
pub const NO_OTHER_CHOOSER: &str = "On this system Kerf always uses its own file dialog.";

/// The tape measure's words.
pub const MEASURE: &str = "Tape measure";
/// The toolbar's button for the mirrors.
pub const MIRROR: &str = "Mirror";
/// The switch that makes a drag lift a part.
pub const LIFT: &str = "Lift";
/// The entry that opens the array's dialog.
pub const ARRAY: &str = "Array\u{2026}";
/// The entry that groups the selected parts.
pub const GROUP: &str = "Group";
/// The entry that takes the selected parts out of their groups.
pub const UNGROUP: &str = "Ungroup";

/// The words for a mirror along `across`: the axis, which stays true
/// however the view is turned, where "left" or "right" would not.
#[must_use]
pub fn mirror_words(across: Axis) -> String {
    format!("Mirror along {}", axis_name(across))
}

/// How many modifier keys a shortcut names.
const fn modifier_count(modifiers: Modifiers) -> u8 {
    modifiers.alt as u8 + modifiers.shift as u8 + (modifiers.command || modifiers.ctrl) as u8
}

/// The woods offered for the selected parts: those every selected part's
/// stock is sold in first, then every other.
#[must_use]
pub fn wood_choices(session: &Session) -> Vec<SpeciesId> {
    session
        .woods_for_selection()
        .into_iter()
        .chain(session.other_woods_for_selection())
        .map(|wood| wood.id.clone())
        .collect()
}

/// What a layer's own row offers, in the order its widgets stand.
#[must_use]
pub fn layer_offers(layer: LayerId) -> Vec<Offer> {
    let mut offers: Vec<Offer> = layers::WAYS
        .iter()
        .map(|(way, _)| Offer::LayerWay(layer, *way))
        .collect();
    offers.extend([
        Offer::LockLayer(layer),
        Offer::CurrentLayer(layer),
        Offer::MoveLayer(layer, Shift::Up),
        Offer::MoveLayer(layer, Shift::Down),
        Offer::SelectLayer(layer),
        Offer::AddLayerToSelection(layer),
        Offer::RemoveLayer(layer),
    ]);
    offers
}

// ----- Drawing an offer ---------------------------------------------------

/// The words a pointer resting on an offer is shown: its words and key,
/// then its sentence, or why it cannot be done.
#[must_use]
pub fn hover_words(ui: &egui::Ui, entry: &Entry) -> String {
    let named = match &entry.key {
        Some(key) => format!("{} ({})", entry.words, ui.ctx().format_shortcut(key)),
        None => entry.words.clone(),
    };
    match &entry.why_not {
        Some(why) => format!("{named}\n{why}"),
        None => format!("{named}\n{}", entry.says),
    }
}

/// One offer as an entry of a menu: its words with its key beside them, a
/// tick in front if it is a switch, greyed with the reason if it cannot be
/// done. A click asks for its action and closes the menu.
pub fn menu_entry(ui: &mut egui::Ui, entry: &Entry, actions: &mut Actions) {
    let can = entry.why_not.is_none();
    let on = entry.on == Some(true);
    let key = entry.key.as_ref().map(|key| ui.ctx().format_shortcut(key));
    let response = match entry.kind {
        // Whether a switch is on is told by a shape: a box with a tick in
        // it. Its key stands at the right, as a plain entry's does.
        Kind::Switch => {
            ui.horizontal(|ui| {
                let mut ticked = on;
                let response = ui.add_enabled(can, egui::Checkbox::new(&mut ticked, &entry.words));
                if let Some(key) = key {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(key);
                    });
                }
                response
            })
            .inner
        }
        // The one chosen holds a dot.
        Kind::Choice => ui.add_enabled(can, egui::RadioButton::new(on, &entry.words)),
        Kind::Plain => {
            let mut button = egui::Button::new(&entry.words);
            if let Some(key) = key {
                button = button.shortcut_text(key);
            }
            ui.add_enabled(can, button)
        }
    };
    let response = response.on_hover_text(&entry.says);
    let response = match &entry.why_not {
        Some(why) => response.on_disabled_hover_text(why),
        None => response,
    };
    if response.clicked() {
        actions.push(entry.action.clone());
        ui.close();
    }
}

/// How a panel draws an offer in a form of its own, as the layers' rows
/// do: the name a screen reader and a test know it by, which may hold the
/// layer's name, and whether a button is the small kind.
#[derive(Debug, Clone, Copy)]
pub struct Form<'a> {
    /// The widget's name, for a screen reader and for a test.
    pub name: &'a str,
    /// Whether a button is drawn small.
    pub small: bool,
}

/// One offer as a button in a panel's own form. What it says, whether it
/// can be pressed, its hover and what it asks for are the table's.
pub fn button_in(
    ui: &mut egui::Ui,
    entry: &Entry,
    form: Form<'_>,
    actions: &mut Actions,
) -> egui::Response {
    let shown = entry.short.as_deref().unwrap_or(&entry.words);
    let mut widget = egui::Button::new(shown);
    if form.small {
        widget = widget.small();
    }
    let response = ui
        .add_enabled(entry.why_not.is_none(), widget)
        .accessible_name(form.name);
    answer(ui, entry, response, actions)
}

/// One of a choice as a round mark that holds a dot while it is the one
/// chosen, the word beside it, as a layer's ways of being seen are drawn.
pub fn radio(
    ui: &mut egui::Ui,
    entry: &Entry,
    form: Form<'_>,
    actions: &mut Actions,
) -> egui::Response {
    let on = entry.on == Some(true);
    let response = ui
        .add_enabled(
            entry.why_not.is_none(),
            egui::RadioButton::new(on, &entry.words),
        )
        .accessible_name(form.name);
    answer(ui, entry, response, actions)
}

/// A switch as a box that holds a tick while it is on, the word beside
/// it, as a layer's lock is drawn.
pub fn tick(
    ui: &mut egui::Ui,
    entry: &Entry,
    form: Form<'_>,
    actions: &mut Actions,
) -> egui::Response {
    let mut on = entry.on == Some(true);
    let response = ui
        .add_enabled(
            entry.why_not.is_none(),
            egui::Checkbox::new(&mut on, &entry.words),
        )
        .accessible_name(form.name);
    answer(ui, entry, response, actions)
}

/// The hover of a panel's widget for an offer, and its action once it is
/// clicked.
fn answer(
    ui: &egui::Ui,
    entry: &Entry,
    response: egui::Response,
    actions: &mut Actions,
) -> egui::Response {
    let hover = hover_words(ui, entry);
    let response = response
        .on_hover_text(&hover)
        .on_disabled_hover_text(&hover);
    if response.clicked() {
        actions.push(entry.action.clone());
    }
    response
}

/// One offer as a plain button, as the Properties panel has them: its
/// short words if it has them, its full words for a screen reader.
pub fn button(ui: &mut egui::Ui, entry: &Entry, actions: &mut Actions) -> egui::Response {
    let form = Form {
        name: &entry.words,
        small: false,
    };
    button_in(ui, entry, form, actions)
}

/// One of a choice in a list that drops down, as the choice of wood is: a
/// label that is marked while it is the one chosen.
pub fn choice(ui: &mut egui::Ui, entry: &Entry, actions: &mut Actions) {
    let response = ui
        .add_enabled(
            entry.why_not.is_none(),
            egui::Button::selectable(entry.on == Some(true), &entry.words),
        )
        .on_hover_text(&entry.says);
    let response = match &entry.why_not {
        Some(why) => response.on_disabled_hover_text(why),
        None => response,
    };
    if response.clicked() {
        actions.push(entry.action.clone());
    }
}

/// An item of a list the window shows: an offer, a gap between groups, or
/// a submenu of offers under a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Slot {
    /// One offer.
    Offer(Offer),
    /// A gap between two groups.
    Gap,
    /// A submenu.
    Sub(&'static str, Vec<Slot>),
    /// Words that are not an offer: why nothing is offered, say.
    Note(String),
}

impl Slot {
    /// Every offer in the list, those in submenus too.
    #[cfg(test)]
    #[must_use]
    pub fn offers(slots: &[Self]) -> Vec<Offer> {
        let mut offers = Vec::new();
        for slot in slots {
            match slot {
                Self::Offer(offer) => offers.push(offer.clone()),
                Self::Sub(_, inner) => offers.extend(Self::offers(inner)),
                Self::Gap | Self::Note(_) => {}
            }
        }
        offers
    }
}

/// Draws a list of slots as the entries of a menu.
pub fn menu_list(ui: &mut egui::Ui, slots: &[Slot], now: &Now<'_>, actions: &mut Actions) {
    for slot in slots {
        match slot {
            Slot::Offer(offer) => menu_entry(ui, &offer.entry(now), actions),
            Slot::Gap => {
                ui.separator();
            }
            Slot::Sub(name, inner) => {
                ui.menu_button(*name, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(ui.ctx().content_rect().height() * 0.7)
                        .show(ui, |ui| menu_list(ui, inner, now, actions));
                });
            }
            Slot::Note(words) => {
                ui.add(egui::Label::new(egui::RichText::new(words).weak()).wrap());
            }
        }
    }
}
