// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the user asked for, as plain values.
//!
//! The menus, the panels, the view and the shortcuts do not change
//! anything themselves. Each says what the user asked for as an [`Action`],
//! and the app carries the actions out once the frame's widgets are drawn:
//! one call to the session for each, and the error's own words in the
//! status line when it refuses. So a menu entry, its shortcut and a button
//! that do the same thing are the same action and cannot drift apart.

use kerf_core::{
    Angle, Axis, JointId, LayerId, Length, PartId, Saw, Side, SpeciesId, StockId, Units, Value,
    Visibility,
};

use crate::fields::FieldKey;
use crate::session::{Change, Shift};
use crate::shop::{Cover, Page, Saved};

/// One thing the user asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// File, New.
    New,
    /// File, Open.
    Open,
    /// File, Save.
    Save,
    /// File, Save As.
    SaveAs,
    /// File, Quit.
    Quit,

    /// Edit, Undo.
    Undo,
    /// Edit, Redo.
    Redo,
    /// Edit, Delete: remove the current joint if there is one, and the
    /// selected parts if not.
    DeleteSelected,
    /// Remove the selected parts, with their joints, whether or not a joint
    /// is current.
    DeleteParts,
    /// Edit, Select all.
    SelectAll,
    /// Select the next part, or the one before: the keyboard's way to pick.
    SelectNeighbour {
        /// The next one, not the one before.
        forward: bool,
        /// Add it to what is selected, and do not go round the end.
        adding: bool,
    },
    /// Select the parts of this layer, and nothing else.
    SelectLayer(LayerId),
    /// Add the parts of this layer to the selection.
    AddLayerToSelection(LayerId),
    /// Select nothing.
    ClearSelection,
    /// Select this part only.
    SelectOnly(PartId),
    /// A click on a part in the view: by the rule of groups (ADR 0018),
    /// its group, or the part alone; added or taken out if `adding`.
    ClickPart {
        /// The part clicked.
        part: PartId,
        /// Shift was held, or Select several is on.
        adding: bool,
    },
    /// A right click on a part: select it, with its group, unless it is
    /// selected already, so that its menu acts on what it says.
    SelectForMenu(PartId),

    /// View: show lengths in these units.
    SetUnits(Units),
    /// View, Frame all.
    FrameAll,
    /// View, Zoom in.
    ZoomIn,
    /// View, Zoom out.
    ZoomOut,
    /// Take the selected parts out of the view.
    Hide,
    /// Take every part that is not selected out of the view.
    Isolate,
    /// Bring every part back into the view.
    ShowAll,
    /// Turn the X-ray look on or off.
    SetXRay(bool),
    /// Show the joints' marks, or take them away.
    SetJointMarks(bool),
    /// Turn on or off the switch that makes every click add to the
    /// selection.
    SetSeveral(bool),
    /// Turn on or off the switch that makes every drag on a part lift it.
    SetLift(bool),
    /// Take up the tape measure, or put it away.
    SetMeasure(bool),
    /// Send every request for a file to Kerf's own dialog, or to the
    /// desktop's chooser again.
    SetOwnFileDialog(bool),
    /// A click with the tape measure on this point.
    MeasureAt(kerf_core::Point3),

    /// Add one part of this stock from the library.
    AddStock(crate::session::Offered),
    /// Make the change a tool in the view showed before the button came
    /// up: a part put down, parts moved, an end pulled.
    Commit(Box<Change>),
    /// Edit, Duplicate: copy the selected parts.
    Duplicate,
    /// Mirrored copies of the selected parts, in a plane square to this
    /// axis.
    Mirror(Axis),
    /// Open the dialog that asks for a row of copies.
    OpenArray,
    /// A row of copies of the selected parts.
    Array {
        /// How many copies.
        count: u32,
        /// How far each copy is from the one before.
        step: Length,
        /// Along which axis.
        along: Axis,
    },
    /// Put the selected parts in one group.
    Group,
    /// Take the selected parts out of their groups.
    Ungroup,
    /// Turn the selected parts about a world axis by this many quarter
    /// turns: 1 is a quarter turn, -1 a quarter turn back.
    QuarterTurn(Axis, i32),
    /// Turn the selected parts about a world axis by an angle.
    TurnBy(Axis, Angle),
    /// Stand the selected parts square to the world again.
    SquareUp,

    /// Give a part another name.
    RenamePart(PartId, String),
    /// Set a part's length.
    SetLength(PartId, Length),
    /// Set a part's width or thickness.
    SetSide(PartId, Side, Length),
    /// Put a side of a part back to its stock's size.
    UseStockSize(PartId, Side),
    /// Move a part along one axis.
    SetPosition(PartId, Axis, Length),
    /// Project: make this the wood a new part gets.
    SetDefaultWood(SpeciesId),
    /// Make the selected parts of this wood.
    SetSpecies(SpeciesId),
    /// Move the selected parts to this layer.
    MoveToLayer(LayerId),

    /// Add a layer.
    AddLayer,
    /// Remove a layer.
    RemoveLayer(LayerId),
    /// Give a layer another name.
    RenameLayer(LayerId, String),
    /// Show, ghost or hide a layer.
    SetVisibility(LayerId, Visibility),
    /// Lock or unlock a layer.
    SetLocked(LayerId, bool),
    /// Move a layer up or down the list.
    MoveLayer(LayerId, Shift),
    /// Make a layer the one new parts go to.
    MakeCurrent(LayerId),

    /// Join: open the chooser for the two selected parts, or with any other
    /// selection ask for the two parts by clicks. While it is asking, it
    /// stops asking.
    OpenJoin,
    /// Join is asking for its parts, and this part was clicked.
    PickToJoin(PartId),
    /// Stop asking for the parts to join.
    StopJoining,
    /// Join the two selected parts with the kind that has this key, as it
    /// is or as its named entry at this place.
    Join(String, Option<usize>),
    /// Join every place where two of the selected parts, three or more,
    /// meet with no joint yet and the kind with this key fits, as it is or
    /// as its named entry at this place, as one step.
    JoinAll(String, Option<usize>),
    /// Make this joint the current one, and select both its parts.
    SelectJoint(JointId),
    /// Edit, Select everything joined.
    SelectJoined,
    /// Remove this joint, and leave its parts.
    RemoveJoint(JointId),
    /// Read how this joint's parts meet the other way round.
    SwapJoint(JointId),
    /// Fit this joint again to the way its parts now meet.
    FitAgain(JointId),
    /// Set a parameter of a joint, or leave it to be worked out.
    SetJointValue(JointId, &'static str, Option<Value>),

    /// View: show this page in the middle of the window.
    ShowPage(Page),
    /// Have the lists cover these parts.
    CoverParts(Cover),
    /// Tick a layer for the lists, or take the tick off.
    TickLayer(LayerId, bool),
    /// Select these parts and nothing else: a line of a list.
    SelectParts(Vec<PartId>),
    /// Set the project's saw.
    SetSaw(Saw),
    /// Set the lengths the project's copy of a stock is sold in.
    SetStockLengths(StockId, Vec<Length>),
    /// File, Export: save a list for a spreadsheet.
    SaveList(Saved),
}

/// An action, and the field it was typed into if it came from one. When
/// the session refuses the action, the refusal is shown beside that field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// What was asked for.
    pub action: Action,
    /// The field it was typed into.
    pub field: Option<FieldKey>,
}

/// The actions one frame's widgets asked for, in order.
#[derive(Debug, Default)]
pub struct Actions(Vec<Asked>);

impl Actions {
    /// Asks for `action`.
    pub fn push(&mut self, action: Action) {
        self.0.push(Asked {
            action,
            field: None,
        });
    }

    /// Asks for `action`, which was typed into `field`.
    pub fn push_from(&mut self, field: FieldKey, action: Action) {
        self.0.push(Asked {
            action,
            field: Some(field),
        });
    }

    /// Takes everything that was asked for.
    pub fn take(&mut self) -> Vec<Asked> {
        std::mem::take(&mut self.0)
    }

    /// Whether nothing was asked for.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
