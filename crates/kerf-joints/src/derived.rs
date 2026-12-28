// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A project worked out: every joint's state and every part's shape.
//!
//! This is what the document's parts and joints come to, and none of it is
//! saved (`AGENTS.md`: the document stores intent, geometry is derived).
//! It is exact, and working it out uses no kernel and no float, so it is
//! done again on every change. A mesh is worked out from a
//! [`Shaped::solid`] afterwards, by `kerf_geom`, and may be kept under
//! that solid: equal solids have equal meshes.

use std::collections::BTreeMap;

use kerf_core::{Document, Face, JointId, Length, Meeting, PartId, PartSize, Point3, SizeNote};
use kerf_geom::Solid;

use crate::{Accessory, Finding, JointResult, Piece, Says, Values};

/// Whether a joint could be cut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JointState {
    /// It is cut. It may still carry warnings.
    Fits,
    /// It cuts nothing and adds nothing, and this is why: the parts no
    /// longer meet the way it says, its kind is not known, or a value is
    /// wrong. It stays in the document as it is.
    DoesNotFit(Says),
}

/// One joint, worked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worked {
    /// Whether it could be cut.
    pub state: JointState,
    /// Its values, set and worked out. `None` where the kind is not known
    /// or the parts do not meet the way the joint says, so that nothing
    /// could be worked out.
    pub values: Option<Values>,
    /// What its kind has to say about it. A joint that fits has no finding
    /// of the level `Wrong`.
    pub findings: Vec<Finding>,
    /// What it does to its parts. `None` for a joint that does not fit.
    pub result: Option<JointResult>,
    /// Where to mark the joint in the view, in the world: the middle of
    /// where its parts meet, or between the two parts if they do not.
    pub at: Point3,
    /// How its parts meet as they stand now: the stored meeting, with the
    /// end of one part against the side of another taken as a corner or a
    /// butt by where the parts stand (`Site::meeting`). `None` where they
    /// no longer meet the way the joint stores, so there is no site.
    pub stands: Option<Meeting>,
}

/// Whether a piece of a part was kept past a face or cut out of the part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Deed {
    /// Wood kept past a face: a tenon.
    Kept,
    /// Wood cut out: a mortise.
    Removed,
}

/// One labelled piece of a part's shape, and the joint it comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feature {
    /// The joint.
    pub joint: JointId,
    /// Kept or removed.
    pub deed: Deed,
    /// The piece, in the part's own frame.
    pub piece: Piece,
}

/// One part, worked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shaped {
    /// The piece of wood to cut the part from: its stored sizes, grown at
    /// each face by the most any joint asks there. The cut list uses this.
    /// Equal to the stored sizes for a part no joint grows.
    pub blank: PartSize,
    /// How far the part grows past each face that grows, each face once.
    pub growth: Vec<(Face, Length)>,
    /// The finished part in its own frame: the stored box less everything
    /// its joints remove, with everything they keep joined on after.
    pub solid: Solid,
    /// What each joint keeps and removes, with its label.
    pub features: Vec<Feature>,
    /// What to tell the user about the size of the blank: ripped, planed,
    /// larger than its stock gives, longer than the stock is sold.
    pub notes: Vec<SizeNote>,
    /// Whether a joint of this part does not fit. The blank is then
    /// missing whatever that joint would add, and wherever the size to cut
    /// is shown, this is said with it.
    pub unsure: bool,
}

/// A whole project, worked out.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Derived {
    /// Every part of the document.
    pub parts: BTreeMap<PartId, Shaped>,
    /// Every joint of the document.
    pub joints: BTreeMap<JointId, Worked>,
}

/// One accessory of a joint that fits, with the joint it comes from and
/// the part it sits in (`docs/adr/0020-what-a-joint-brings-with-it.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fitted<'a> {
    /// The joint.
    pub joint: JointId,
    /// The part the accessory sits in. Its solid is in that part's own
    /// frame, and it is shown and hidden with that part.
    pub part: PartId,
    /// The accessory.
    pub accessory: &'a Accessory,
}

impl Derived {
    /// Every accessory of every joint of `document` that fits, in the
    /// order of the joints' numbers and then as each joint lists them. A
    /// joint that does not fit has none. `document` is the one this was
    /// worked out from.
    #[must_use]
    pub fn accessories<'a>(&'a self, document: &Document) -> Vec<Fitted<'a>> {
        self.joints
            .iter()
            .filter_map(|(id, worked)| {
                let result = worked.result.as_ref()?;
                let parts = document.joint(*id)?.meeting.parts();
                Some(result.accessories.iter().filter_map(move |accessory| {
                    Some(Fitted {
                        joint: *id,
                        part: *parts.get(accessory.within)?,
                        accessory,
                    })
                }))
            })
            .flatten()
            .collect()
    }
}
