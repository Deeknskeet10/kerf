// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Layers: named, ordered groups of parts with a display state.
//!
//! Every part is in exactly one layer. A layer decides how its parts are
//! shown and whether they can be changed. It never changes a part's
//! geometry, its joints or its size (`AGENTS.md`).

use crate::LayerId;

/// How a layer's parts are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Visibility {
    /// Drawn as usual.
    Shown,
    /// Drawn faintly, so that what is behind shows through, and not picked
    /// by a click.
    Ghosted,
    /// Not drawn at all.
    Hidden,
}

/// A layer of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    /// The number parts name it by.
    pub id: LayerId,
    /// The name shown to the user. Two layers may share a name.
    pub name: String,
    /// How its parts are drawn.
    pub visibility: Visibility,
    /// Whether its parts are kept from being changed. A command that would
    /// change a part in a locked layer is refused.
    pub locked: bool,
}

impl Layer {
    /// A layer that is shown and not locked.
    #[must_use]
    pub fn new(id: LayerId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            visibility: Visibility::Shown,
            locked: false,
        }
    }
}
