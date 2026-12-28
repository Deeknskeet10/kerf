// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Units, parts, the document, commands and undo.
//!
//! This crate depends on no other workspace crate. Lengths are whole
//! nanometres and never floats; see `AGENTS.md`.
//!
//! The pieces, from the smallest up:
//!
//! - [`Length`] and [`Point3`]: sizes and places on the nanometre grid.
//!   [`units`] is how they are shown and typed.
//! - [`Stock`] and [`Species`]: what a part is cut from and made of. A
//!   catalogue offers them, and a project keeps a copy of the ones it uses.
//! - [`Saw`]: the width of the blade, a setting of the project that a
//!   cutting layout allows for.
//! - [`Placement`]: where a part stands, exactly.
//! - [`Part`] and [`Layer`], held by a [`Document`], which is always sound.
//! - [`Joint`]: which two parts are joined, how they meet and what the user
//!   set. What a joint cuts is worked out by `kerf-joints` and never kept.
//! - [`Command`]: the only way a document changes. An [`Editor`] keeps the
//!   history, for undo and redo.

mod command;
pub mod demo;
mod document;
mod editor;
mod face;
pub mod frame;
mod ids;
mod joint;
mod layer;
mod length;
mod part;
mod placement;
mod saw;
mod species;
mod stock;
pub mod units;

#[cfg(test)]
mod tests;

pub use command::Command;
pub use document::{
    Contents, Document, JointFault, MAX_NAME_CHARS, MAX_REACH, MAX_SIZE, ModelError, TextFault,
};
pub use editor::{Editor, StateId};
pub use face::Face;
pub use frame::{Axis, Point3};
pub use ids::{GroupId, JointId, LayerId, PartId, SpeciesId, StockId};
pub use joint::{Arrangement, Joint, Meeting, Member, Setting, Value};
pub use layer::{Layer, Visibility};
pub use length::{Length, ParseLengthError};
pub use part::{Part, PartSize, SizeNote, Sizing, size_notes};
pub use placement::{Angle, Direction, Orientation, Placement, Square, Turn};
pub use saw::Saw;
pub use species::{Colour, Species, SpeciesKind};
pub use stock::{Category, Dimension, Grain, Side, Stock};
pub use units::Units;
