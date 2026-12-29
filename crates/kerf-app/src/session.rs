// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The project that is open, and everything the user can do to it.
//!
//! A [`Session`] owns the document's [`Editor`], the file it lives in, what
//! is selected, the layer new parts go to, the stock library and the copies
//! of unsaved work. It knows nothing about windows: the panels and the view
//! call one method here for each thing the user does, show the error's own
//! words when a method refuses, and read what to draw from
//! [`Session::document`].
//!
//! Three rules hold after every method:
//!
//! - The document changed only through [`Editor::run`], [`Editor::undo`]
//!   and [`Editor::redo`], so every change is one step that can be undone.
//! - The selection holds only parts that exist and are in a layer that is
//!   shown. A part that is hidden or ghosted cannot be picked, so it is not
//!   kept selected either. A locked part can be selected: it is looked at,
//!   and the document refuses to change it.
//! - The current layer exists.

mod arrange;
pub mod joints;
pub mod place;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use kerf_catalog::Catalog;
use kerf_core::{
    Angle, Axis, Command, Dimension, Document, Editor, GroupId, JointId, Layer, LayerId, Length,
    ModelError, Orientation, Part, PartId, Placement, Point3, Saw, Side, Sizing, Species,
    SpeciesId, StateId, Stock, StockId, Units, Visibility,
};
use kerf_geom::{extent, middle};
use kerf_io::{AUTOSAVE_INTERVAL, Autosave, ProjectError, Recovered};
use kerf_joints::{Derived, Registry, Shaped, Worked, derive};

/// The name of the one layer a new project starts with.
const FIRST_LAYER: &str = "Layer 1";

/// What a project that has never been saved is called.
pub const UNTITLED: &str = "Untitled";

/// Why the session did not do what was asked. Nothing has changed then.
///
/// The messages are for the user: the app shows them as they are.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    /// The document refused the change.
    #[error(transparent)]
    Model(#[from] ModelError),
    /// A file could not be opened, saved, or kept as a copy.
    #[error(transparent)]
    Project(#[from] ProjectError),
    /// A stock was asked for that the library does not list.
    #[error("the library has no stock with the key \"{0}\"")]
    NotInLibrary(StockId),
    /// An export was to be saved under a project file's name.
    #[error(
        "{} is a name for a project file, and an export is never saved as one",
        .0.display()
    )]
    NotAnExport(PathBuf),
    /// An export was asked for while another, to the file named, was still
    /// being written.
    #[error("Kerf is still writing {0}; ask again once it is written")]
    Busy(String),
    /// The window was to close while an export, to the file named, was
    /// still being written.
    #[error("Kerf is still writing {0}; close the window once it is written")]
    WritingOnClose(String),
    /// A stock was named that the project does not hold.
    #[error("the project has no stock with the key \"{0}\"")]
    NoSuchStock(StockId),
    /// A wood was asked for that neither the project nor the library has.
    #[error("neither the project nor the library has a wood with the key \"{0}\"")]
    NoSuchWood(SpeciesId),
    /// A part was named that the project does not hold.
    #[error("{0} is not in the project")]
    NoSuchPart(PartId),
    /// Something was to be done to the selected parts, and none is selected.
    #[error("no part is selected")]
    NothingSelected,
    /// Save was asked for and the project has no file yet.
    #[error("the project has no file yet: use Save As and give it a name")]
    NeverSaved,
    /// A part's sizes make no box to lay down.
    #[error("a part of that size cannot be laid down")]
    NoBox,
    /// No free place was found for a new part.
    #[error("there is no room left on the ground for another part")]
    NoRoom,
    /// The part would land further away than a length can say.
    #[error("that is too far away for Kerf to place a part")]
    TooFar,
    /// A change was worked out for the project as it was, and the project
    /// has changed since.
    #[error("the project changed while that was under way, so it was left as it is")]
    Stale,
    /// Something was to be done to two parts, and not exactly two are
    /// selected.
    #[error("select exactly two parts to join them")]
    NotTwoParts,
    /// An array was asked for with too few or too many copies.
    #[error("give from {least} to {most} copies; {asked} is not in that range")]
    CopiesOutOfRange {
        /// How many were asked for.
        asked: u32,
        /// The fewest an array makes.
        least: u32,
        /// The most an array makes in one step.
        most: u32,
    },
    /// An array was asked for with copies no distance apart.
    #[error("the copies would stand on top of each other: give a distance that is not 0")]
    NoDistance,
    /// Group was asked for with fewer than two parts selected.
    #[error("select two parts or more to group them")]
    TooFewToGroup,
    /// Ungroup was asked for and no selected part is in a group.
    #[error("no selected part is in a group")]
    NotGrouped,
    /// A joint was named that the project does not hold.
    #[error("{0} is not in the project")]
    NoSuchJoint(JointId),
    /// A kind of joint was named that this Kerf does not know.
    #[error("Kerf does not know the joint \"{0}\"")]
    UnknownKind(String),
    /// A parameter was named that the joint's kind does not have.
    #[error("the joint has no setting \"{0}\"")]
    NoSuchParam(String),
    /// The two parts are joined already.
    #[error("{parts} are joined already: {kind}. Change that joint, or remove it first")]
    AlreadyJoined {
        /// The two parts, by name.
        parts: String,
        /// The kind of the joint that joins them, in lower case.
        kind: String,
    },
    /// The parts do not meet, in the engine's words.
    #[error("{0}")]
    DoNotMeet(String),
    /// The kind does not fit the way the parts meet, in the engine's words.
    #[error("this joint does not fit here: {kind}. {why}")]
    DoesNotFit {
        /// The kind's name, or its entry's, in lower case.
        kind: String,
        /// Why not.
        why: String,
    },
    /// The parts of a joint can be read only the one way.
    #[error("these parts meet only the one way round, so there is nothing to swap")]
    NoSwap,
    /// A joint was to be fitted again and its parts meet as it says.
    #[error(
        "the parts still meet the way the joint says, so fitting it again changes nothing: \
         put right what its reason names"
    )]
    MeetsAsItSays,
    /// A joint's part cannot be picked.
    #[error("{0} is in a layer that is hidden or a ghost, so its joint cannot be picked")]
    CannotPick(String),
    /// Several parts were to be joined, and fewer than three are selected.
    #[error("select three parts or more to join them all at once")]
    TooFewToJoin,
    /// Several parts were to be joined with a kind, and it fits none of the
    /// places where two of them meet with no joint yet.
    #[error("this joint fits none of the places where these parts meet without a joint: {kind}")]
    FitsNoMeeting {
        /// The kind's name, or its entry's, in lower case.
        kind: String,
    },
}

/// One change to the project that has been worked out and can be shown
/// before it is made: a tool in the view holds one while a drag is under
/// way, and hands it over when the button comes up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// What Undo calls the step.
    pub label: String,
    /// The one command that makes the change.
    pub command: Command,
    /// The parts that are selected once it is made.
    pub select: BTreeSet<PartId>,
    /// The state of the project the command was worked out for. The change
    /// is not made to any other.
    pub revision: Revision,
    /// What the status line says once it is made.
    pub said: String,
}

/// A stock the library offers, and the wood its search named, if one: what
/// the Add button asks for and what a drag out of the library carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// The stock.
    pub stock: StockId,
    /// The wood the search named, for a stock sold in it.
    pub wood: Option<SpeciesId>,
}

/// A part that is about to be added from the library, with the stock and
/// the wood the project may have to take in with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPart {
    /// The part, with a number that is free. It stands nowhere yet.
    pub part: Part,
    /// The stock it is cut from.
    pub stock: Stock,
    /// The wood it is made of.
    pub species: Species,
}

/// The number of one state of one project in a [`Session`].
///
/// An editor's own [`StateId`] starts again when another project is opened,
/// so the session counts its projects too. Two equal revisions from one
/// session mean an equal document. What is worked out from the document,
/// such as the scene on show, is keyed by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Revision {
    project: u64,
    state: StateId,
}

/// Which point of a part its position is given for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// The corner of the part's box with the lowest X, Y and Z. Its Z is
    /// nought when the part rests on the ground.
    LowestCorner,
    /// The middle of the part's bottom end, for a part at a free angle,
    /// which has no exact box.
    BottomEnd,
}

/// Which way a layer moves in the user's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shift {
    /// One place towards the top of the list.
    Up,
    /// One place towards the bottom.
    Down,
}

/// The open project and what the user is doing with it.
#[derive(Debug)]
pub struct Session {
    catalog: Catalog,
    editor: Editor,
    /// How many projects this session has held before this one.
    project: u64,
    /// The file the project lives in, from the root ([`from_the_root`]).
    /// `None` until it is first saved.
    path: Option<PathBuf>,
    selection: BTreeSet<PartId>,
    current_layer: LayerId,
    /// `None` where the system has no folder for copies of unsaved work.
    autosave: Option<Autosave>,
    /// The revision the copy on the disk holds.
    copied: Option<Revision>,
    /// When a copy was last written or tried, counted from the app's start.
    copy_tried: Option<Duration>,
    /// The copy this project was opened from, if it was recovered. It is
    /// removed once the project is on the disk again some other way.
    recovered_from: Option<Recovered>,
    /// The kinds of joint the project's joints are worked out by.
    registry: Arc<Registry>,
    /// The project as it is now, worked out: every joint's state and every
    /// part's shape. Worked out again after every change: it is exact and
    /// quick ([`kerf_joints::derive`]).
    derived: Derived,
    /// The joint the joint's panel shows and Delete removes. It exists.
    current_joint: Option<JointId>,
    /// The parts Hide and Isolate have taken out of the view. This is the
    /// window's, not the project's: it is not saved, is no step to undo,
    /// and changes no list (ADR 0018).
    out_of_sight: BTreeSet<PartId>,
}

impl Session {
    /// A session with an empty project: fractional inches, the library's
    /// usual wood, one layer, no file.
    ///
    /// # Errors
    ///
    /// [`SessionError::Model`] if the library's usual wood cannot be in a
    /// document, which the library's own checks rule out.
    pub fn new(catalog: Catalog, autosave: Option<Autosave>) -> Result<Self, SessionError> {
        Self::with_registry(catalog, autosave, Registry::builtin())
    }

    /// [`Session::new`] with these kinds of joint in place of Kerf's own.
    /// A test gives it a kind that is not built in.
    ///
    /// # Errors
    ///
    /// As for [`Session::new`].
    pub fn with_registry(
        catalog: Catalog,
        autosave: Option<Autosave>,
        registry: Registry,
    ) -> Result<Self, SessionError> {
        let editor = empty_project(&catalog)?;
        let current_layer = first_layer(editor.document());
        let derived = derive(editor.document(), &registry);
        Ok(Self {
            catalog,
            editor,
            project: 0,
            path: None,
            selection: BTreeSet::new(),
            current_layer,
            autosave,
            copied: None,
            copy_tried: None,
            recovered_from: None,
            registry: Arc::new(registry),
            derived,
            current_joint: None,
            out_of_sight: BTreeSet::new(),
        })
    }

    // ----- Reading ------------------------------------------------------

    /// The project as it is now.
    #[must_use]
    pub const fn document(&self) -> &Document {
        self.editor.document()
    }

    /// The kinds of joint there are.
    #[must_use]
    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// The kinds of joint there are, to hand to a worker thread.
    #[must_use]
    pub fn shared_registry(&self) -> Arc<Registry> {
        Arc::clone(&self.registry)
    }

    /// The project as it is now, worked out.
    #[must_use]
    pub const fn derived(&self) -> &Derived {
        &self.derived
    }

    /// One joint as it is now, worked out.
    #[must_use]
    pub fn worked(&self, joint: JointId) -> Option<&Worked> {
        self.derived.joints.get(&joint)
    }

    /// One part as it is now, worked out: its blank and its finished shape.
    #[must_use]
    pub fn shaped(&self, part: PartId) -> Option<&Shaped> {
        self.derived.parts.get(&part)
    }

    /// The joint the joint's panel shows, if one is current.
    #[must_use]
    pub const fn current_joint(&self) -> Option<JointId> {
        self.current_joint
    }

    /// The project as it would be after `command`, and what it would come
    /// to. The project itself is not touched.
    ///
    /// # Errors
    ///
    /// The document's refusal of the command.
    pub fn preview_derived(&self, command: &Command) -> Result<(Document, Derived), SessionError> {
        let document = self.preview(command)?;
        let derived = self.derive(&document);
        Ok((document, derived))
    }

    /// What `document` comes to, by this session's kinds of joint.
    #[must_use]
    pub fn derive(&self, document: &Document) -> Derived {
        derive(document, &self.registry)
    }

    /// The stock library.
    #[must_use]
    pub const fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// The number of the project's present state.
    #[must_use]
    pub const fn revision(&self) -> Revision {
        Revision {
            project: self.project,
            state: self.editor.state(),
        }
    }

    /// The file the project lives in, once it has been saved or opened.
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// The project's name for the window's title: its file's name, or
    /// [`UNTITLED`].
    #[must_use]
    pub fn name(&self) -> String {
        self.path.as_deref().and_then(Path::file_name).map_or_else(
            || UNTITLED.to_owned(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    /// Whether the project differs from what is on the disk.
    #[must_use]
    pub fn is_changed(&self) -> bool {
        self.editor.is_changed()
    }

    /// The parts that are selected.
    #[must_use]
    pub const fn selection(&self) -> &BTreeSet<PartId> {
        &self.selection
    }

    /// The layer a new part goes to.
    #[must_use]
    pub const fn current_layer(&self) -> LayerId {
        self.current_layer
    }

    /// What Undo would undo, in the words the step was given.
    #[must_use]
    pub fn undo_label(&self) -> Option<&str> {
        self.editor.undo_label()
    }

    /// What Redo would do again.
    #[must_use]
    pub fn redo_label(&self) -> Option<&str> {
        self.editor.redo_label()
    }

    /// Whether a part can be picked: it exists, its layer is shown, and the
    /// window has not put it out of sight.
    #[must_use]
    pub fn can_select(&self, part: PartId) -> bool {
        !self.out_of_sight.contains(&part)
            && self
                .document()
                .layer_of(part)
                .is_some_and(|layer| layer.visibility == Visibility::Shown)
    }

    /// The parts Hide and Isolate have taken out of the view.
    #[must_use]
    pub const fn out_of_sight(&self) -> &BTreeSet<PartId> {
        &self.out_of_sight
    }

    /// How many of the parts Hide and Isolate took out of the view would be
    /// seen but for that: those in a hidden layer are out of sight anyway,
    /// and are not counted, nor brought back by Show all.
    #[must_use]
    pub fn out_of_sight_count(&self) -> usize {
        self.seen_but_for_hiding(&self.out_of_sight)
    }

    /// How many of `parts` are in a layer that is not hidden.
    fn seen_but_for_hiding(&self, parts: &BTreeSet<PartId>) -> usize {
        parts
            .iter()
            .filter(|part| {
                self.document()
                    .layer_of(**part)
                    .is_some_and(|layer| layer.visibility != Visibility::Hidden)
            })
            .count()
    }

    /// The stock a new part of `offered` would be cut from: the project's
    /// own copy if it has one, which may hold a size the user measured.
    #[must_use]
    pub fn stock_for<'a>(&'a self, offered: &'a Stock) -> &'a Stock {
        self.document().stock_or(offered)
    }

    /// The wood with this key: the project's copy first, then the
    /// library's.
    #[must_use]
    pub fn wood(&self, id: &SpeciesId) -> Option<&Species> {
        self.document()
            .species(id)
            .or_else(|| self.catalog.species(id))
    }

    /// The woods a part of `stock` is usually sold in, the commonest first,
    /// or every wood in the library if the stock names none.
    #[must_use]
    pub fn woods_sold(&self, stock: &Stock) -> Vec<&Species> {
        if stock.species.is_empty() {
            return self.catalog.all_species().iter().collect();
        }
        stock
            .species
            .iter()
            .filter_map(|id| self.wood(id))
            .collect()
    }

    /// The woods every selected part can be had in: the ones that each
    /// part's stock is sold in, in the order the first part's stock lists
    /// them. Empty if nothing is selected, or if no wood suits them all.
    #[must_use]
    pub fn woods_for_selection(&self) -> Vec<&Species> {
        let document = self.document();
        let mut stocks = self
            .selection
            .iter()
            .filter_map(|id| document.part(*id))
            .filter_map(|part| document.stock(&part.stock));
        let Some(first) = stocks.next() else {
            return Vec::new();
        };
        let mut woods = self.woods_sold(first);
        for stock in stocks {
            let sold = self.woods_sold(stock);
            woods.retain(|wood| sold.iter().any(|other| other.id == wood.id));
        }
        woods
    }

    /// Every wood there is ([`Session::all_woods`]), the ones the project
    /// uses first: the woods of its parts and the wood new parts get. Each
    /// list keeps the library's order. The Project menu offers them so,
    /// so that the woods in hand are not lost among the two dozen others.
    #[must_use]
    pub fn woods_in_use_first(&self) -> (Vec<&Species>, Vec<&Species>) {
        let document = self.document();
        let in_use = |wood: &&Species| {
            wood.id == *document.default_species()
                || document.parts().iter().any(|part| part.species == wood.id)
        };
        self.all_woods().into_iter().partition(in_use)
    }

    /// Every wood there is to choose from: the library's, in its order, and
    /// then any the project holds that the library does not, as a project
    /// made elsewhere may. Where both hold a wood, the project's copy is
    /// the one given.
    #[must_use]
    pub fn all_woods(&self) -> Vec<&Species> {
        let document = self.document();
        let listed = self
            .catalog
            .all_species()
            .iter()
            .map(|species| document.species(&species.id).unwrap_or(species));
        let own = document
            .all_species()
            .iter()
            .filter(|species| self.catalog.species(&species.id).is_none());
        listed.chain(own).collect()
    }

    /// The other woods the selected parts can be made of: every wood there
    /// is ([`Session::all_woods`]) that [`Session::woods_for_selection`]
    /// does not already offer. A stock lists the woods it is usually sold
    /// in, and the choice of a part's wood is still the user's: a 1x4 can
    /// be red oak. Empty if nothing is selected.
    #[must_use]
    pub fn other_woods_for_selection(&self) -> Vec<&Species> {
        if self.selection.is_empty() {
            return Vec::new();
        }
        let usual = self.woods_for_selection();
        let mut others = self.all_woods();
        others.retain(|wood| !usual.iter().any(|offered| offered.id == wood.id));
        others
    }

    /// Where a part is, as the properties panel shows it, and which point
    /// of the part that is.
    #[must_use]
    pub fn position_of(&self, id: PartId) -> Option<(Point3, Anchor)> {
        let document = self.document();
        let part = document.part(id)?;
        let size = document.size_of(id)?;
        Some(match extent(size, &part.placement) {
            Some(found) => (found.min, Anchor::LowestCorner),
            None => (part.placement.origin, Anchor::BottomEnd),
        })
    }

    // ----- Selecting ----------------------------------------------------

    /// Selects one part and nothing else. A part that cannot be picked
    /// leaves nothing selected.
    pub fn select_only(&mut self, part: PartId) {
        self.current_joint = None;
        self.selection.clear();
        if self.can_select(part) {
            self.selection.insert(part);
        }
    }

    /// Adds a part to the selection, or takes it out if it is in.
    pub fn toggle(&mut self, part: PartId) {
        self.current_joint = None;
        if !self.selection.remove(&part) && self.can_select(part) {
            self.selection.insert(part);
        }
    }

    /// What a click on `part` stands for: the members of its group that
    /// can be picked, or the part alone if it is in no group. A part that
    /// cannot be picked stands for nothing.
    #[must_use]
    pub fn group_of(&self, part: PartId) -> BTreeSet<PartId> {
        if !self.can_select(part) {
            return BTreeSet::new();
        }
        let group = self.document().part(part).and_then(|held| held.group);
        match group {
            Some(group) => self
                .document()
                .group_members(group)
                .map(|member| member.id)
                .filter(|member| self.can_select(*member))
                .collect(),
            None => BTreeSet::from([part]),
        }
    }

    /// A click on a part, by the rule of groups (ADR 0018).
    ///
    /// - Without `adding`: a part of a group selects the whole group, and a
    ///   part of a group that is already wholly selected selects that part
    ///   alone. A part in no group is selected alone.
    /// - With `adding` (Shift, Ctrl or Select several): the whole group,
    ///   or the part, is taken out if it is all selected, and otherwise
    ///   added.
    pub fn click_part(&mut self, part: PartId, adding: bool) {
        self.current_joint = None;
        let group = self.group_of(part);
        if group.is_empty() {
            if !adding {
                self.selection.clear();
            }
            return;
        }
        let wholly = group.is_subset(&self.selection);
        if adding {
            if wholly {
                self.selection.retain(|held| !group.contains(held));
            } else {
                self.selection.extend(group);
            }
        } else if wholly && group.len() > 1 {
            self.selection.clear();
            self.selection.insert(part);
        } else {
            self.selection = group;
        }
    }

    /// A right click on a part: a part that is not selected is selected
    /// with its group, so the menu acts on what is seen to be selected. A
    /// part that is selected leaves the selection as it is.
    pub fn select_for_menu(&mut self, part: PartId) {
        if !self.selection.contains(&part) {
            self.current_joint = None;
            self.selection = self.group_of(part);
        }
    }

    /// The group the selection is, if it is exactly every member of one
    /// group that can be picked, with how many parts that is.
    #[must_use]
    pub fn selected_group(&self) -> Option<(GroupId, usize)> {
        let first = self.selection.first()?;
        let group = self.document().part(*first)?.group?;
        let members = self.group_of(*first);
        (members.len() > 1 && members == self.selection).then_some((group, members.len()))
    }

    /// Selects nothing.
    pub fn clear_selection(&mut self) {
        self.current_joint = None;
        self.selection.clear();
    }

    /// Selects every part that can be picked.
    pub fn select_all(&mut self) {
        self.current_joint = None;
        self.selection = self
            .document()
            .parts()
            .iter()
            .map(|part| part.id)
            .filter(|id| self.can_select(*id))
            .collect();
    }

    /// Selects the parts of one layer, and nothing else. What is then done
    /// to the selection is done to the layer's parts: their wood, for one.
    /// The parts of a layer that is hidden or a ghost cannot be picked, so
    /// such a layer leaves nothing selected.
    pub fn select_layer(&mut self, layer: LayerId) {
        self.current_joint = None;
        self.selection = self
            .document()
            .parts_in(layer)
            .map(|part| part.id)
            .filter(|id| self.can_select(*id))
            .collect();
    }

    /// Selects the part after the selected one, in the order the project
    /// holds them, or the one before it; round the end to the other end.
    /// With nothing selected it is the first part, or the last. This is the
    /// keyboard's way to pick a part.
    ///
    /// With `adding`, the part is added to what is selected, as a
    /// Shift-click adds one, and the end of the list is the end: nothing is
    /// added past it.
    pub fn select_neighbour(&mut self, forward: bool, adding: bool) {
        self.current_joint = None;
        let pickable: Vec<PartId> = self
            .document()
            .parts()
            .iter()
            .map(|part| part.id)
            .filter(|id| self.can_select(*id))
            .collect();
        let Some(count) = pickable.len().checked_sub(1) else {
            self.selection.clear();
            return;
        };
        let from = if forward {
            self.selection.last()
        } else {
            self.selection.first()
        };
        let at = from.and_then(|from| pickable.iter().position(|id| id == from));
        let next = match (at, forward) {
            (None, true) => Some(0),
            (None, false) => Some(count),
            (Some(at), true) if at == count => (!adding).then_some(0),
            (Some(at), true) => Some(at + 1),
            (Some(0), false) => (!adding).then_some(count),
            (Some(at), false) => Some(at - 1),
        };
        let Some(next) = next else {
            return;
        };
        if !adding {
            self.selection.clear();
        }
        self.selection.insert(pickable[next]);
    }

    /// Adds the parts of one layer that can be picked to the selection.
    /// Returns how many parts are selected then.
    pub fn add_layer_to_selection(&mut self, layer: LayerId) -> usize {
        self.current_joint = None;
        let adding: Vec<PartId> = self
            .document()
            .parts_in(layer)
            .map(|part| part.id)
            .filter(|id| self.can_select(*id))
            .collect();
        self.selection.extend(adding);
        self.selection.len()
    }

    // ----- What the view leaves out --------------------------------------

    /// Takes the selected parts out of the view, and out of the selection.
    /// Returns how many parts that took out.
    ///
    /// # Errors
    ///
    /// [`SessionError::NothingSelected`].
    pub fn hide_selected(&mut self) -> Result<usize, SessionError> {
        let parts = self.selected()?;
        self.out_of_sight.extend(parts.iter().copied());
        self.clear_selection();
        Ok(parts.len())
    }

    /// Takes every part that is not selected out of the view. The
    /// selection stays as it is. Returns how many parts are out of sight
    /// then, as [`Session::out_of_sight_count`] counts them.
    ///
    /// # Errors
    ///
    /// [`SessionError::NothingSelected`].
    pub fn isolate_selected(&mut self) -> Result<usize, SessionError> {
        self.selected()?;
        let selection = &self.selection;
        let others: Vec<PartId> = self
            .document()
            .parts()
            .iter()
            .map(|part| part.id)
            .filter(|id| !selection.contains(id))
            .collect();
        self.out_of_sight.extend(others);
        Ok(self.out_of_sight_count())
    }

    /// Brings every part Hide and Isolate took out back into the view.
    /// Returns how many parts that brought back, not counting those a
    /// hidden layer still hides.
    pub fn show_all(&mut self) -> usize {
        let brought = self.out_of_sight_count();
        self.out_of_sight.clear();
        brought
    }

    // ----- Parts --------------------------------------------------------

    /// Adds one part of a stock from the library and selects it.
    ///
    /// The part goes to the current layer. It lies flat with its length
    /// along the world's X, rests on the ground, and is put down clear of
    /// every other part ([`place::free_place`] has the rule).
    ///
    /// # Errors
    ///
    /// [`SessionError::NotInLibrary`] for a key the library does not list,
    /// and the document's own refusal, as when the current layer is locked.
    #[cfg(test)]
    pub fn add_from_library(&mut self, id: &StockId) -> Result<PartId, SessionError> {
        self.add_offered(&Offered {
            stock: id.clone(),
            wood: None,
        })
    }

    /// Adds a part of a stock the library offered, of the wood the
    /// library's search named if the stock is sold in it, as
    /// [`Session::add_from_library`] does otherwise.
    ///
    /// # Errors
    ///
    /// As [`Session::add_from_library`].
    pub fn add_offered(&mut self, offered: &Offered) -> Result<PartId, SessionError> {
        let new = self.new_offered(offered)?;
        let placement = place::free_place(self.document(), new.part.size(&new.stock))?;
        let part = new.part.id;
        self.commit(self.placing(&new, placement))?;
        Ok(part)
    }

    /// A part of a stock from the library, ready to be put down: in the
    /// current layer, with the next free number, standing nowhere yet.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotInLibrary`] for a key the library does not list.
    #[cfg(test)]
    pub fn new_part(&self, id: &StockId) -> Result<NewPart, SessionError> {
        self.new_offered(&Offered {
            stock: id.clone(),
            wood: None,
        })
    }

    /// A part of a stock the library offered, as [`Session::new_part`] gives
    /// one, of the wood `offered` names when its stock is sold in that
    /// wood: a part found by a search for walnut is walnut. A wood the
    /// stock is not sold in is passed over, and the project's wood for
    /// the stock is used.
    ///
    /// # Errors
    ///
    /// As [`Session::new_part`].
    pub fn new_offered(&self, offered: &Offered) -> Result<NewPart, SessionError> {
        let id = &offered.stock;
        let document = self.editor.document();
        let offered_stock = self
            .catalog
            .stock(id)
            .ok_or_else(|| SessionError::NotInLibrary(id.clone()))?;
        let stock = document.stock_or(offered_stock).clone();
        let wood = match &offered.wood {
            Some(wood) if stock.species.contains(wood) => wood.clone(),
            _ => document.species_for(&stock),
        };
        let species = self
            .wood(&wood)
            .ok_or_else(|| SessionError::NoSuchWood(wood.clone()))?
            .clone();
        let part = Part::of_stock(
            document.next_part_id(),
            stock.name.clone(),
            &stock,
            wood,
            self.current_layer,
            Placement::default(),
        );
        Ok(NewPart {
            part,
            stock,
            species,
        })
    }

    /// The change that puts `new` down at `placement` and selects it.
    #[must_use]
    pub fn placing(&self, new: &NewPart, placement: Placement) -> Change {
        let document = self.document();
        let mut part = new.part.clone();
        part.placement = placement;
        let said = match document.layer(part.layer) {
            // The part is there and cannot be seen: say so.
            Some(layer) if layer.visibility == Visibility::Hidden => format!(
                "Added {} to {}, which is hidden. Show the layer to see the part.",
                part.name, layer.name
            ),
            Some(layer) => format!("Added {} to {}.", part.name, layer.name),
            None => format!("Added {}.", part.name),
        };
        Change {
            label: format!("Add {}", new.stock.name),
            select: BTreeSet::from([part.id]),
            command: Command::place(document, part, &new.stock, &new.species),
            revision: self.revision(),
            said,
        }
    }

    /// The project as it would be after `command`. The project itself is
    /// not touched: this is what a tool shows before its change is made.
    ///
    /// # Errors
    ///
    /// The document's refusal of the command.
    pub fn preview(&self, command: &Command) -> Result<Document, SessionError> {
        let mut copy = self.document().clone();
        copy.apply(command.clone())?;
        Ok(copy)
    }

    /// Makes a change that was worked out beforehand, as one step, and
    /// selects what it says. Returns whether the project changed: a change
    /// that leaves it as it was is no step.
    ///
    /// # Errors
    ///
    /// [`SessionError::Stale`] if the project is no longer the one the
    /// change was worked out for, and the document's refusal.
    pub fn commit(&mut self, change: Change) -> Result<bool, SessionError> {
        if change.revision != self.revision() {
            return Err(SessionError::Stale);
        }
        let changed = self.editor.run(change.label, change.command)?;
        self.selection = change.select;
        self.settle();
        Ok(changed)
    }

    /// Whether a part is in a locked layer, so that it cannot be changed.
    #[must_use]
    pub fn is_locked(&self, part: PartId) -> bool {
        self.document()
            .layer_of(part)
            .is_some_and(|layer| layer.locked)
    }

    /// Why a part cannot be changed, in the document's own words, or `None`
    /// if it can: a tool asks before it starts.
    #[must_use]
    pub fn why_not_changed(&self, part: PartId) -> Option<String> {
        let placement = self.document().part(part)?.placement.clone();
        // Putting a part where it already stands changes nothing, and is
        // refused for the same reasons as any other change to it.
        self.preview(&Command::SetPlacement { part, placement })
            .err()
            .map(|error| error.to_string())
    }

    /// Turns the selected parts together by `angle` about a world axis,
    /// through the middle of the box round them, as one step. After a turn
    /// about a level axis they are lifted or lowered so that their lowest
    /// point is where it was: what lay on the ground still does.
    ///
    /// A whole number of quarter turns is exact, and four of them bring a
    /// part that stands square back to the nanometre.
    ///
    /// # Errors
    ///
    /// [`SessionError::NothingSelected`], [`SessionError::TooFar`], and the
    /// document's refusal if a part is in a locked layer.
    pub fn turn_selected(&mut self, about: Axis, angle: Angle) -> Result<(), SessionError> {
        let parts = self.selected()?;
        let command = arrange::turned(self.document(), &parts, about, angle)?;
        let label = if angle.quarter_turns().is_some() {
            format!("Quarter turn about {}", axis_name(about))
        } else {
            format!("Turn about {}", axis_name(about))
        };
        self.run(label, command)?;
        Ok(())
    }

    /// Drops the free turns of every selected part, so that each stands
    /// square to the world again with the facing it had before it was
    /// turned off square. A part straightens where it is: its middle
    /// (`kerf_geom::middle`) stays at the same place, to the nanometre it
    /// was rounded to while the part was turned. Returns how many parts
    /// were squared up; none is no step.
    ///
    /// # Errors
    ///
    /// [`SessionError::NothingSelected`], [`SessionError::TooFar`], and the
    /// document's refusal if a part is in a locked layer.
    pub fn square_up_selected(&mut self) -> Result<usize, SessionError> {
        let parts = self.selected()?;
        let document = self.document();
        let mut commands = Vec::new();
        for part in parts.iter().filter_map(|id| document.part(*id)) {
            if part.placement.orientation.as_square().is_some() {
                continue;
            }
            let size = document
                .size_of(part.id)
                .ok_or(SessionError::NoSuchPart(part.id))?;
            let squared = Placement {
                origin: part.placement.origin,
                orientation: Orientation::from_square(part.placement.orientation.square()),
            };
            // Squared up about its bottom end the middle would swing away:
            // move the part back by as much.
            let back = middle(size, &part.placement)
                .checked_sub(middle(size, &squared))
                .ok_or(SessionError::TooFar)?;
            commands.push(Command::SetPlacement {
                part: part.id,
                placement: squared.moved_by(back).ok_or(SessionError::TooFar)?,
            });
        }
        let count = commands.len();
        if count > 0 {
            self.run("Square up", Command::All(commands))?;
        }
        Ok(count)
    }

    /// Whether a selected part is turned off square, so that Square up has
    /// something to do.
    #[must_use]
    pub fn selection_is_off_square(&self) -> bool {
        let document = self.document();
        self.selection
            .iter()
            .filter_map(|id| document.part(*id))
            .any(|part| part.placement.orientation.as_square().is_none())
    }

    /// Copies the selected parts, as one step, and selects the copies. Each
    /// copy is its original but for its number and its place. The copies
    /// stand together as the originals do, moved along +Y until they are
    /// clear of every part. Returns how many parts were copied.
    ///
    /// # Errors
    ///
    /// [`SessionError::NothingSelected`], [`SessionError::TooFar`], and the
    /// document's refusal if a part is in a locked layer.
    pub fn duplicate_selected(&mut self) -> Result<usize, SessionError> {
        let parts = self.selected()?;
        let (command, copies) = arrange::copies(self.document(), &parts)?;
        let label = match parts.as_slice() {
            [one] => format!("Duplicate {}", self.part_name(*one)),
            many => format!("Duplicate {} parts", many.len()),
        };
        self.run(label, command)?;
        self.selection = copies;
        self.settle();
        Ok(parts.len())
    }

    /// Makes mirrored copies of the selected parts in a plane square to
    /// `across`, against them on its high side (ADR 0017), as one step,
    /// and selects the copies. Returns how many parts were copied.
    ///
    /// # Errors
    ///
    /// [`SessionError::NothingSelected`], [`SessionError::TooFar`] for a
    /// copy out of reach, and the document's refusal if a part is in a
    /// locked layer.
    pub fn mirror_selected(&mut self, across: Axis) -> Result<usize, SessionError> {
        let parts = self.selected()?;
        let (command, copies) =
            arrange::mirrored(self.document(), self.registry(), &parts, across)?;
        let label = match parts.as_slice() {
            [one] => format!("Mirror {}", self.part_name(*one)),
            many => format!("Mirror {} parts", many.len()),
        };
        self.run(label, command)?;
        self.selection = copies.into_iter().collect();
        self.settle();
        Ok(parts.len())
    }

    /// How far the selected parts reach along `axis`: the distance an
    /// array starts with, so that its copies touch.
    ///
    /// # Errors
    ///
    /// [`SessionError::NothingSelected`] and [`SessionError::NoBox`].
    pub fn selection_reach(&self, axis: Axis) -> Result<Length, SessionError> {
        let parts = self.selected()?;
        arrange::reach_along(self.document(), &parts, axis)
    }

    /// The step an array of the selected parts would be, and its copies,
    /// without making it: the array's dialog shows it before it is made.
    ///
    /// # Errors
    ///
    /// As [`Session::array_selected`], but for a locked layer, which only
    /// the making finds.
    pub fn array_preview(
        &self,
        count: u32,
        step: Length,
        along: Axis,
    ) -> Result<(Command, Vec<PartId>), SessionError> {
        let parts = self.selected()?;
        arrange::arrayed(self.document(), &parts, count, step, along)
    }

    /// Makes `count` copies of the selected parts in a row along `along`,
    /// each `step` beyond the one before, as one step, and selects them
    /// with the originals. Returns how many parts were made.
    ///
    /// # Errors
    ///
    /// [`SessionError::CopiesOutOfRange`], [`SessionError::NoDistance`],
    /// [`SessionError::NothingSelected`], [`SessionError::TooFar`], and the
    /// document's refusal if a part is in a locked layer.
    pub fn array_selected(
        &mut self,
        count: u32,
        step: Length,
        along: Axis,
    ) -> Result<usize, SessionError> {
        let parts = self.selected()?;
        let (command, copies) = self.array_preview(count, step, along)?;
        let label = match parts.as_slice() {
            [one] => format!("Array of {count}: {}", self.part_name(*one)),
            many => format!("Array of {count}: {} parts", many.len()),
        };
        self.run(label, command)?;
        let made = copies.len();
        self.selection.extend(copies);
        self.settle();
        Ok(made)
    }

    /// Puts the selected parts in one new group, as one step. Returns how
    /// many parts the group holds.
    ///
    /// # Errors
    ///
    /// [`SessionError::TooFewToGroup`] with fewer than two selected, and
    /// the document's refusal if a part is in a locked layer.
    pub fn group_selected(&mut self) -> Result<usize, SessionError> {
        let parts = self.selected()?;
        if parts.len() < 2 {
            return Err(SessionError::TooFewToGroup);
        }
        let group = Some(self.document().next_group_id());
        let command = Command::All(
            parts
                .iter()
                .map(|part| Command::SetGroup { part: *part, group })
                .collect(),
        );
        self.run(format!("Group {} parts", parts.len()), command)?;
        Ok(parts.len())
    }

    /// Takes every selected part that is in a group out of it, as one
    /// step. Returns how many.
    ///
    /// # Errors
    ///
    /// [`SessionError::NothingSelected`], [`SessionError::NotGrouped`], and
    /// the document's refusal if a part is in a locked layer.
    pub fn ungroup_selected(&mut self) -> Result<usize, SessionError> {
        let parts = self.selected()?;
        let grouped: Vec<PartId> = parts
            .into_iter()
            .filter(|part| {
                self.document()
                    .part(*part)
                    .is_some_and(|held| held.group.is_some())
            })
            .collect();
        if grouped.is_empty() {
            return Err(SessionError::NotGrouped);
        }
        let command = Command::All(
            grouped
                .iter()
                .map(|part| Command::SetGroup {
                    part: *part,
                    group: None,
                })
                .collect(),
        );
        let label = match grouped.as_slice() {
            [one] => format!("Ungroup {}", self.part_name(*one)),
            many => format!("Ungroup {} parts", many.len()),
        };
        self.run(label, command)?;
        Ok(grouped.len())
    }

    /// Removes every selected part, as one step, and with them every joint
    /// that joins one of them: a joint cannot outlast a part it cuts.
    /// Returns how many parts.
    ///
    /// # Errors
    ///
    /// [`SessionError::NothingSelected`], or the document's refusal if one
    /// of them is in a locked layer, or is joined to a part in one: none is
    /// removed then.
    pub fn delete_selected(&mut self) -> Result<usize, SessionError> {
        let parts = self.selected()?;
        let label = match parts.as_slice() {
            [one] => format!("Delete {}", self.part_name(*one)),
            many => format!("Delete {} parts", many.len()),
        };
        let command = Command::remove_parts(self.document(), &parts);
        self.run(label, command)?;
        Ok(parts.len())
    }

    /// Gives a part another name.
    ///
    /// # Errors
    ///
    /// The document's refusal: an empty name, a locked layer.
    pub fn rename_part(&mut self, part: PartId, name: &str) -> Result<(), SessionError> {
        let name = name.trim().to_owned();
        self.run("Rename part", Command::SetPartName { part, name })?;
        Ok(())
    }

    /// Sets a part's length.
    ///
    /// The part stays where the panel says it is, as for a width or a
    /// thickness ([`Session::set_side`]): for a part that stands square,
    /// its lowest corner. A part whose own length runs down a world axis,
    /// as a mirrored leg's or a part turned over does, is moved back along
    /// its length by the difference, so it grows away from that corner as
    /// its upright twin does; the length and the move are one step to
    /// undo. A part at a free angle keeps its bottom end.
    ///
    /// # Errors
    ///
    /// The document's refusal: a length of nothing, a locked layer.
    /// [`SessionError::TooFar`] if the part cannot be kept where it is.
    pub fn set_length(&mut self, part: PartId, length: Length) -> Result<(), SessionError> {
        let command = self.kept_in_place(part, Command::SetLength { part, length })?;
        self.run("Set length", command)?;
        Ok(())
    }

    /// Sets a part's width or thickness.
    ///
    /// On a side the stock settles, the stock's own size means "as the
    /// stock comes" and is stored so, and any other size becomes the part's
    /// own: the part is then ripped or planed, and
    /// [`kerf_core::size_notes`] says which. Where the stock comes within a
    /// range, as a sheet's thickness does, its own size is the least: any
    /// other size is the part's own, and one inside the range is what the
    /// piece measures, with nothing ripped or planed.
    ///
    /// The part stays where the panel says it is
    /// ([`Session::sized_in_place`]), and the size and the move that keeps
    /// it there are one step to undo.
    ///
    /// # Errors
    ///
    /// The document's refusal: a size of nothing, a locked layer.
    /// [`SessionError::TooFar`] if the part cannot be kept where it is.
    pub fn set_side(&mut self, part: PartId, side: Side, size: Length) -> Result<(), SessionError> {
        let document = self.document();
        let held = document.part(part).ok_or(SessionError::NoSuchPart(part))?;
        let settled = document
            .stock(&held.stock)
            .and_then(|stock| stock.side(side).fixed());
        let sizing = if settled == Some(size) {
            Sizing::Stock
        } else {
            Sizing::Own(size)
        };
        let command = self.sized_in_place(part, side, sizing)?;
        self.run(format!("Set {side}"), command)?;
        Ok(())
    }

    /// Puts a side of a part back to the size its stock comes at. The part
    /// stays where the panel says it is, as in [`Session::set_side`].
    ///
    /// # Errors
    ///
    /// The document's refusal: the stock leaves that side free, or the
    /// layer is locked. [`SessionError::TooFar`] if the part cannot be kept
    /// where it is.
    pub fn use_stock_size(&mut self, part: PartId, side: Side) -> Result<(), SessionError> {
        let command = self.sized_in_place(part, side, Sizing::Stock)?;
        self.run(format!("Use the stock's {side}"), command)?;
        Ok(())
    }

    /// The change that gives a side of a part another size and leaves the
    /// part where the panel says it is.
    ///
    /// A part is placed by the middle of its bottom end, so a new width or
    /// thickness on its own grows or shrinks the part about that middle. A
    /// sheet lying on four legs, given the thickness it was measured at,
    /// would sink into the legs by half of what it gained. Nobody means
    /// that by typing a thickness.
    ///
    /// The place the panel shows for a part that stands square is the
    /// lowest corner of its box ([`Session::position_of`]). That corner is
    /// what stays: the part is moved back by exactly as far as the new size
    /// alone would have moved the corner, in whole nanometres. A part at a
    /// free angle has no such box, and keeps its bottom end, which is the
    /// place the panel shows for it.
    fn sized_in_place(
        &self,
        part: PartId,
        side: Side,
        sizing: Sizing,
    ) -> Result<Command, SessionError> {
        self.kept_in_place(part, Command::SetSizing { part, side, sizing })
    }

    /// `resize`, a change of one of `part`'s sizes, and the move that
    /// keeps the part where the panel says it is ([`Session::sized_in_place`]).
    fn kept_in_place(&self, part: PartId, resize: Command) -> Result<Command, SessionError> {
        let before = self.document();
        let held = before.part(part).ok_or(SessionError::NoSuchPart(part))?;
        // The model says what size the part then has, or why it may not.
        let after = self.preview(&resize)?;
        let corner = |document: &Document| {
            document
                .size_of(part)
                .and_then(|size| extent(size, &held.placement))
                .map(|found| found.min)
        };
        let (Some(was), Some(would_be)) = (corner(before), corner(&after)) else {
            return Ok(resize);
        };
        if was == would_be {
            return Ok(resize);
        }
        let back = was.checked_sub(would_be).ok_or(SessionError::TooFar)?;
        let placement = held.placement.moved_by(back).ok_or(SessionError::TooFar)?;
        Ok(Command::All(vec![
            resize,
            Command::SetPlacement { part, placement },
        ]))
    }

    /// Moves a part so that its position ([`Session::position_of`]) along
    /// one axis is `to`. It is not turned.
    ///
    /// # Errors
    ///
    /// [`SessionError::TooFar`] if the move does not fit in a length, and
    /// the document's refusal: out of reach, a locked layer.
    pub fn set_position(
        &mut self,
        part: PartId,
        axis: Axis,
        to: Length,
    ) -> Result<(), SessionError> {
        let (now, _) = self
            .position_of(part)
            .ok_or(SessionError::NoSuchPart(part))?;
        let held = self
            .document()
            .part(part)
            .ok_or(SessionError::NoSuchPart(part))?;
        let by = to
            .checked_sub(now.along(axis))
            .ok_or(SessionError::TooFar)?;
        let placement = held
            .placement
            .moved_by(Point3::default().with(axis, by))
            .ok_or(SessionError::TooFar)?;
        self.run("Move part", Command::SetPlacement { part, placement })?;
        Ok(())
    }

    /// Makes every selected part of one wood, as one step. A wood the
    /// project does not hold yet is brought in from the library first.
    ///
    /// # Errors
    ///
    /// [`SessionError::NothingSelected`], [`SessionError::NoSuchWood`], or
    /// the document's refusal if a part is in a locked layer.
    pub fn set_species(&mut self, wood: &SpeciesId) -> Result<(), SessionError> {
        let parts = self.selected()?;
        let document = self.document();
        let mut commands = Vec::with_capacity(parts.len() + 1);
        if document.species(wood).is_none() {
            let species = self
                .catalog
                .species(wood)
                .ok_or_else(|| SessionError::NoSuchWood(wood.clone()))?;
            commands.push(Command::AddSpecies {
                species: species.clone(),
                at: document.all_species().len(),
            });
        }
        commands.extend(parts.iter().map(|part| Command::SetSpecies {
            part: *part,
            species: wood.clone(),
        }));
        self.run("Change wood", Command::All(commands))?;
        Ok(())
    }

    /// Sets the wood a new part gets, as one step. A wood the project does
    /// not hold yet is brought in from the library first. Parts that are
    /// already in the project keep their wood.
    ///
    /// Which new parts get it is the model's rule
    /// ([`Document::species_for`]): those whose stock is sold in it. Other
    /// stock still gives the first wood it lists.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoSuchWood`] for a wood neither the project nor the
    /// library holds.
    pub fn set_default_wood(&mut self, wood: &SpeciesId) -> Result<(), SessionError> {
        let document = self.document();
        let mut commands = Vec::with_capacity(2);
        if document.species(wood).is_none() {
            let species = self
                .catalog
                .species(wood)
                .ok_or_else(|| SessionError::NoSuchWood(wood.clone()))?;
            commands.push(Command::AddSpecies {
                species: species.clone(),
                at: document.all_species().len(),
            });
        }
        commands.push(Command::SetDefaultSpecies(wood.clone()));
        self.run("Set the wood for new parts", Command::All(commands))?;
        Ok(())
    }

    /// Moves every selected part to one layer, as one step.
    ///
    /// # Errors
    ///
    /// [`SessionError::NothingSelected`], or the document's refusal if the
    /// layer, or the layer of one of the parts, is locked.
    pub fn move_selected_to_layer(&mut self, layer: LayerId) -> Result<(), SessionError> {
        let parts = self.selected()?;
        let commands = parts
            .iter()
            .map(|part| Command::SetLayer { part: *part, layer })
            .collect();
        self.run("Move to layer", Command::All(commands))?;
        Ok(())
    }

    // ----- Layers -------------------------------------------------------

    /// Makes `layer` the one new parts go to.
    ///
    /// # Errors
    ///
    /// [`ModelError::NoSuchLayer`] if the project has no such layer.
    pub fn set_current_layer(&mut self, layer: LayerId) -> Result<(), SessionError> {
        if self.document().layer(layer).is_none() {
            return Err(ModelError::NoSuchLayer(layer).into());
        }
        self.current_layer = layer;
        Ok(())
    }

    /// Adds a layer at the end of the list and makes it the current one.
    ///
    /// # Errors
    ///
    /// None in practice: the name and the number are made here.
    pub fn add_layer(&mut self) -> Result<LayerId, SessionError> {
        let document = self.document();
        let id = document.next_layer_id();
        let layer = Layer::new(id, format!("Layer {}", id.get()));
        let command = Command::add_layer(document, layer);
        self.run("Add layer", command)?;
        self.current_layer = id;
        Ok(id)
    }

    /// Removes a layer that holds no parts.
    ///
    /// # Errors
    ///
    /// The document's refusal: the layer still holds parts, or it is the
    /// last one.
    pub fn remove_layer(&mut self, layer: LayerId) -> Result<(), SessionError> {
        self.run("Remove layer", Command::RemoveLayer(layer))?;
        Ok(())
    }

    /// Gives a layer another name.
    ///
    /// # Errors
    ///
    /// The document's refusal: an empty name.
    pub fn rename_layer(&mut self, layer: LayerId, name: &str) -> Result<(), SessionError> {
        let name = name.trim().to_owned();
        self.run("Rename layer", Command::SetLayerName { layer, name })?;
        Ok(())
    }

    /// Shows, ghosts or hides a layer. Parts that can no longer be picked
    /// leave the selection.
    ///
    /// # Errors
    ///
    /// [`ModelError::NoSuchLayer`].
    pub fn set_visibility(
        &mut self,
        layer: LayerId,
        visibility: Visibility,
    ) -> Result<(), SessionError> {
        let label = match visibility {
            Visibility::Shown => "Show layer",
            Visibility::Ghosted => "Ghost layer",
            Visibility::Hidden => "Hide layer",
        };
        self.run(label, Command::SetVisibility { layer, visibility })?;
        Ok(())
    }

    /// Locks or unlocks a layer.
    ///
    /// # Errors
    ///
    /// [`ModelError::NoSuchLayer`].
    pub fn set_locked(&mut self, layer: LayerId, locked: bool) -> Result<(), SessionError> {
        let label = if locked { "Lock layer" } else { "Unlock layer" };
        self.run(label, Command::SetLocked { layer, locked })?;
        Ok(())
    }

    /// Moves a layer one place up or down the list. At the end of the list
    /// it stays where it is.
    ///
    /// # Errors
    ///
    /// [`ModelError::NoSuchLayer`].
    pub fn move_layer(&mut self, layer: LayerId, shift: Shift) -> Result<(), SessionError> {
        let layers = self.document().layers();
        let at = layers
            .iter()
            .position(|held| held.id == layer)
            .ok_or(ModelError::NoSuchLayer(layer))?;
        let to = match shift {
            Shift::Up => at.saturating_sub(1),
            Shift::Down => (at + 1).min(layers.len() - 1),
        };
        self.run("Reorder layers", Command::MoveLayer { layer, to })?;
        Ok(())
    }

    // ----- The project --------------------------------------------------

    /// Shows lengths in other units. Nothing else changes.
    ///
    /// # Errors
    ///
    /// None in practice.
    pub fn set_units(&mut self, units: Units) -> Result<(), SessionError> {
        let label = match units {
            Units::FractionalInches => "Show fractional inches",
            Units::DecimalInches => "Show decimal inches",
            Units::Millimetres => "Show millimetres",
        };
        self.run(label, Command::SetUnits(units))?;
        Ok(())
    }

    /// Sets the project's saw: the width of its blade, and whether a
    /// cutting layout leaves room for it. One step that can be undone.
    /// Returns whether anything changed.
    ///
    /// # Errors
    ///
    /// [`SessionError::Model`] with the model's words if the width is one a
    /// project may not hold.
    pub fn set_saw(&mut self, saw: Saw) -> Result<bool, SessionError> {
        let now = self.document().saw();
        let label = if saw.kerf != now.kerf {
            "Set the blade's width"
        } else if saw.allow_kerf {
            "Allow for the blade in layouts"
        } else {
            "Leave the blade out of layouts"
        };
        self.run(label, Command::SetSaw(saw))
    }

    /// Replaces the lengths the project's copy of a stock is sold in, as
    /// the user's yard sells it. The lengths are put shortest first, each
    /// once. An empty list says that no lengths are listed. One step that
    /// can be undone. Returns whether anything changed.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoSuchStock`] if the project holds no such stock,
    /// and [`SessionError::Model`] with the model's words if it refuses a
    /// length.
    pub fn set_stock_lengths(
        &mut self,
        stock: &StockId,
        mut lengths: Vec<Length>,
    ) -> Result<bool, SessionError> {
        let held = self
            .document()
            .stock(stock)
            .ok_or_else(|| SessionError::NoSuchStock(stock.clone()))?;
        lengths.sort_unstable();
        lengths.dedup();
        let label = format!("Set the lengths {} is sold in", held.name);
        let replaced = Stock {
            lengths,
            ..held.clone()
        };
        self.run(label, Command::ReplaceStock(replaced))
    }

    /// Selects these parts and nothing else: those of them that can be
    /// picked. Returns how many are selected.
    pub fn select_parts(&mut self, parts: &[PartId]) -> usize {
        self.current_joint = None;
        self.selection = parts
            .iter()
            .copied()
            .filter(|part| self.can_select(*part))
            .collect();
        self.selection.len()
    }

    /// Undoes the latest step. Returns its label, or `None` if there was
    /// nothing to undo.
    ///
    /// # Errors
    ///
    /// None in practice: see [`Editor::undo`].
    pub fn undo(&mut self) -> Result<Option<String>, SessionError> {
        let undone = self.editor.undo()?;
        self.settle();
        Ok(undone)
    }

    /// Does again the step that was last undone. Returns its label, or
    /// `None` if there was nothing to do again.
    ///
    /// # Errors
    ///
    /// None in practice: see [`Editor::redo`].
    pub fn redo(&mut self) -> Result<Option<String>, SessionError> {
        let redone = self.editor.redo()?;
        self.settle();
        Ok(redone)
    }

    // ----- Files --------------------------------------------------------

    /// Starts an empty project in place of this one. What was not saved is
    /// gone: the app asks first.
    ///
    /// # Errors
    ///
    /// [`SessionError::Project`] if the copy of the old project's unsaved
    /// work cannot be removed. The old project is then still open.
    pub fn new_project(&mut self) -> Result<(), SessionError> {
        let editor = empty_project(&self.catalog)?;
        self.forget_copies()?;
        self.replace(editor, None);
        Ok(())
    }

    /// Opens a project file in place of this project. What was not saved
    /// is gone: the app asks first.
    ///
    /// The session keeps the file's path from the root ([`from_the_root`]),
    /// however it was named: `kerf bench.kerf` in a terminal names it from
    /// the folder the terminal is in.
    ///
    /// # Errors
    ///
    /// [`SessionError::Project`] with the reader's message if the file
    /// cannot be opened. This project is then still open, as it was.
    pub fn open(&mut self, path: &Path) -> Result<(), SessionError> {
        let path = from_the_root(path).map_err(|source| ProjectError::Read {
            file: path.to_owned(),
            source,
        })?;
        let document = kerf_io::load(&path)?;
        self.forget_copies()?;
        let mut editor = Editor::new(document);
        editor.mark_saved();
        self.replace(editor, Some(path));
        Ok(())
    }

    /// Saves the project to its file.
    ///
    /// # Errors
    ///
    /// [`SessionError::NeverSaved`] if it has no file yet, and
    /// [`SessionError::Project`] if the file cannot be written: the project
    /// then still counts as changed.
    pub fn save(&mut self) -> Result<(), SessionError> {
        let path = self.path.clone().ok_or(SessionError::NeverSaved)?;
        self.save_as(&path)
    }

    /// Saves the project to `path`, which becomes its file. The session
    /// keeps the path from the root ([`from_the_root`]).
    ///
    /// # Errors
    ///
    /// [`SessionError::Project`] if the file cannot be written. The project
    /// then keeps the file it had and still counts as changed. If the file
    /// was written and only the copy of unsaved work could not be removed,
    /// the project is saved and the error says what is left behind.
    pub fn save_as(&mut self, path: &Path) -> Result<(), SessionError> {
        let path = from_the_root(path).map_err(|source| ProjectError::Write {
            file: path.to_owned(),
            source,
        })?;
        kerf_io::save(&path, self.editor.document())?;
        self.editor.mark_saved();
        self.path = Some(path);
        self.forget_copies()
    }

    /// Tidies up before the window closes: the copies of unsaved work are
    /// removed, since the user has either saved or said the changes are not
    /// wanted.
    ///
    /// # Errors
    ///
    /// [`SessionError::Project`] if a copy cannot be removed.
    pub fn close(&mut self) -> Result<(), SessionError> {
        self.forget_copies()
    }

    // ----- Copies of unsaved work ---------------------------------------

    /// Keeps the copy of unsaved work in step with the project. `now` is
    /// the time since the app started. Returns whether a copy was written.
    ///
    /// - **A copy is written if one is due**: there are unsaved changes
    ///   that the last copy does not hold, and a minute has passed since
    ///   the last one.
    /// - **A copy is removed once nothing is unsaved**, as when every
    ///   change since the last save has been undone. Left where it is, it
    ///   would hold the changes that were undone, and the next start would
    ///   offer them as unsaved work. Work that is done again after that is
    ///   copied when the next copy is due.
    ///
    /// # Errors
    ///
    /// [`SessionError::Project`] if the copy cannot be written, or if the
    /// copy this project was recovered from cannot be removed afterwards,
    /// or if a copy that is no longer wanted cannot be removed. The last is
    /// said once and not tried again until the project is next saved.
    pub fn autosave_if_due(&mut self, now: Duration) -> Result<bool, SessionError> {
        let revision = self.revision();
        let changed = self.editor.is_changed();
        if !changed {
            if self.copied.take().is_some() {
                self.forget_copies()?;
            }
            return Ok(false);
        }
        let Some(autosave) = &self.autosave else {
            return Ok(false);
        };
        if self.copied == Some(revision) || !autosave.is_due(changed, revision.state, now) {
            return Ok(false);
        }
        self.write_copy(now)
    }

    /// Writes a copy of unsaved work now, however lately the last one was
    /// written: the app is about to stop for a fault, and what the copy
    /// does not hold is lost. Returns whether a copy was written. None is
    /// where nothing is unsaved, where the copy already holds the project
    /// as it is, or where no copies are kept.
    ///
    /// # Errors
    ///
    /// As for [`Session::autosave_if_due`].
    pub fn copy_now(&mut self, now: Duration) -> Result<bool, SessionError> {
        if !self.editor.is_changed()
            || self.copied == Some(self.revision())
            || self.autosave.is_none()
        {
            return Ok(false);
        }
        self.write_copy(now)
    }

    /// Writes this run's copy of the project as it is.
    fn write_copy(&mut self, now: Duration) -> Result<bool, SessionError> {
        let revision = self.revision();
        let Some(autosave) = &mut self.autosave else {
            return Ok(false);
        };
        self.copy_tried = Some(now);
        autosave.write(
            self.editor.document(),
            self.path.as_deref(),
            revision.state,
            now,
        )?;
        self.copied = Some(revision);
        // This project is on the disk again, in this run's own copy.
        if let Some(old) = self.recovered_from.take()
            && let Err(error) = autosave.discard(&old)
        {
            self.recovered_from = Some(old);
            return Err(error.into());
        }
        Ok(true)
    }

    /// How long until the next copy is due, or `None` if none is wanted:
    /// nothing is unsaved, the copy holds the present state, or no copies
    /// are kept. The app asks to be woken then.
    #[must_use]
    pub fn next_copy_due_in(&self, now: Duration) -> Option<Duration> {
        self.autosave.as_ref()?;
        if !self.editor.is_changed() || self.copied == Some(self.revision()) {
            return None;
        }
        Some(self.copy_tried.map_or(Duration::ZERO, |tried| {
            (tried + AUTOSAVE_INTERVAL).saturating_sub(now)
        }))
    }

    /// The copies of unsaved work that earlier runs left behind, oldest
    /// first. Empty where no copies are kept.
    ///
    /// # Errors
    ///
    /// [`SessionError::Project`] if the folder cannot be listed.
    pub fn left_behind(&self) -> Result<Vec<Recovered>, SessionError> {
        match &self.autosave {
            Some(autosave) => Ok(autosave.left_behind()?),
            None => Ok(Vec::new()),
        }
    }

    /// Opens a copy that was left behind, in place of this project. The
    /// project counts as changed, and its next save goes to the file it
    /// lived in. The copy itself stays until the project is on the disk
    /// again: saved, or copied afresh.
    ///
    /// A copy that names its project's file from some folder, and not from
    /// the root, does not say which folder: it was written by a Kerf from
    /// before paths were kept from the root. Such a project opens with no
    /// file, so that Save asks where it goes. Taking the name from the
    /// folder this run happened to start in could write over another file
    /// of that name there, unasked.
    ///
    /// # Errors
    ///
    /// [`SessionError::Project`] with the reader's message if the copy
    /// cannot be opened. This project is then still open, as it was.
    pub fn open_recovered(&mut self, recovered: &Recovered) -> Result<(), SessionError> {
        let document = kerf_io::load(&recovered.copy)?;
        self.forget_copies()?;
        let lived_in = recovered
            .project
            .clone()
            .filter(|project| project.is_absolute());
        self.replace(Editor::new(document), lived_in);
        self.recovered_from = Some(recovered.clone());
        Ok(())
    }

    /// Removes a copy that was left behind and is not wanted.
    ///
    /// # Errors
    ///
    /// [`SessionError::Project`] if it cannot be removed.
    pub fn discard_recovered(&mut self, recovered: &Recovered) -> Result<(), SessionError> {
        if let Some(autosave) = &self.autosave {
            autosave.discard(recovered)?;
        }
        Ok(())
    }

    // ----- Inside -------------------------------------------------------

    /// Makes one change as one undo step, then puts the selection and the
    /// current layer in order.
    fn run(&mut self, label: impl Into<String>, command: Command) -> Result<bool, SessionError> {
        let changed = self.editor.run(label, command)?;
        self.settle();
        Ok(changed)
    }

    /// Works the project out again, keeps the selection to parts that can be
    /// picked, the current layer to one that exists, and the current joint
    /// to one that exists and whose parts are both selected.
    fn settle(&mut self) {
        self.rework();
        let document = self.editor.document();
        self.out_of_sight
            .retain(|part| document.part(*part).is_some());
        let out_of_sight = &self.out_of_sight;
        self.selection.retain(|part| {
            !out_of_sight.contains(part)
                && document
                    .layer_of(*part)
                    .is_some_and(|layer| layer.visibility == Visibility::Shown)
        });
        if document.layer(self.current_layer).is_none() {
            self.current_layer = first_layer(document);
        }
        let selection = &self.selection;
        if !self.current_joint.is_some_and(|joint| {
            document.joint(joint).is_some_and(|held| {
                held.meeting
                    .parts()
                    .iter()
                    .all(|part| selection.contains(part))
            })
        }) {
            self.current_joint = None;
        }
    }

    /// Works the project out again, as it is now.
    fn rework(&mut self) {
        self.derived = derive(self.editor.document(), &self.registry);
    }

    /// Refuses when nothing is selected.
    ///
    /// # Errors
    ///
    /// [`SessionError::NothingSelected`].
    pub fn require_selection(&self) -> Result<(), SessionError> {
        self.selected().map(|_| ())
    }

    /// The selected parts, in order.
    fn selected(&self) -> Result<Vec<PartId>, SessionError> {
        if self.selection.is_empty() {
            return Err(SessionError::NothingSelected);
        }
        Ok(self.selection.iter().copied().collect())
    }

    /// The name of `part`, or its number if the project does not hold it.
    #[must_use]
    pub fn part_name(&self, part: PartId) -> String {
        self.document()
            .part(part)
            .map_or_else(|| part.to_string(), |part| part.name.clone())
    }

    /// Puts another project in this one's place.
    fn replace(&mut self, editor: Editor, path: Option<PathBuf>) {
        self.editor = editor;
        self.project += 1;
        self.path = path;
        self.selection.clear();
        // Opening or starting a project shows everything again.
        self.out_of_sight.clear();
        self.current_joint = None;
        self.current_layer = first_layer(self.editor.document());
        self.rework();
    }

    /// Removes this run's copy of unsaved work, and the copy the project
    /// was recovered from.
    fn forget_copies(&mut self) -> Result<(), SessionError> {
        let Some(autosave) = &mut self.autosave else {
            return Ok(());
        };
        autosave.clear()?;
        self.copied = None;
        if let Some(old) = self.recovered_from.take()
            && let Err(error) = autosave.discard(&old)
        {
            self.recovered_from = Some(old);
            return Err(error.into());
        }
        Ok(())
    }
}

/// An editor for an empty project that counts as saved: there is nothing
/// in it to lose.
fn empty_project(catalog: &Catalog) -> Result<Editor, ModelError> {
    let document = Document::empty(
        Units::FractionalInches,
        catalog.default_species().clone(),
        FIRST_LAYER,
    )?;
    let mut editor = Editor::new(document);
    editor.mark_saved();
    Ok(editor)
}

/// A file's path from the root of the disk, whatever folder it was named
/// from. Every path a session keeps has been through here.
///
/// A path named from the folder the app was started in is good only for
/// that run. The copy of unsaved work notes where the project lives, and a
/// later run, started in another folder, would save the recovered work to
/// a file of that name there. Nor has such a path a folder for the file
/// dialog to start in.
///
/// Nothing is looked up on the disk: no link is followed, and the file
/// need not be there.
///
/// # Errors
///
/// What the system says if the path is empty, or if the folder the app
/// runs in cannot be told.
pub fn from_the_root(path: &Path) -> std::io::Result<PathBuf> {
    std::path::absolute(path)
}

/// A world axis as the app writes it.
#[must_use]
pub const fn axis_name(axis: Axis) -> &'static str {
    match axis {
        Axis::X => "X",
        Axis::Y => "Y",
        Axis::Z => "Z",
    }
}

/// The first layer in the user's order.
fn first_layer(document: &Document) -> LayerId {
    document
        .layers()
        .first()
        .map_or(LayerId::new(1), |layer| layer.id)
}

/// How one side of a part's section is settled, for the properties panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SideSource {
    /// The stock comes at this size and the part takes it.
    FromStock,
    /// The stock comes at a size and the part has its own instead.
    OwnInsteadOfStock,
    /// The stock leaves this side free, so the size is the part's own.
    Free,
}

/// How `side` of `part` is settled, given the stock it is cut from.
#[must_use]
pub fn side_source(part: &Part, stock: &Stock, side: Side) -> SideSource {
    match (part.sizing(side), stock.side(side)) {
        (_, Dimension::Free { .. }) => SideSource::Free,
        // Stock that comes within a range settles the side as a fixed size
        // does: the part takes it as it comes, or has its own instead,
        // which is how a measured sheet is given.
        (Sizing::Stock, Dimension::Fixed(_) | Dimension::Range { .. }) => SideSource::FromStock,
        (Sizing::Own(_), Dimension::Fixed(_) | Dimension::Range { .. }) => {
            SideSource::OwnInsteadOfStock
        }
    }
}
