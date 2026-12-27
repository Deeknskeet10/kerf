// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Two parts as a joint sees them: each by its sizes, and the second by
//! where it stands in the first one's frame.
//!
//! A kind of joint never sees where its parts stand in the world. So
//! moving or turning the two together cannot change what it works out, and
//! that is exact, not close (`docs/adr/0013-what-a-joint-does-to-a-part.md`,
//! `docs/adr/0014-the-joint-contract.md`, check 6). Everything here is in
//! whole nanometres and in the own frames of the two parts.
//!
//! A site exists only for two parts that stand square to each other and
//! that meet the way the joint's stored meeting says. Where they do not,
//! there is no site, and the reason is the joint's reason for cutting
//! nothing.

use kerf_core::{Category, Dimension, Face, Grain, Meeting, PartId, PartSize, Point3, Square};

/// One of the two parts of a joint, as the joint sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen {
    /// The part.
    pub part: PartId,
    /// Its three stored sizes. Its box in its own frame follows from them
    /// by `kerf_geom::part_blank`.
    pub size: PartSize,
    /// The face of it that the meeting names.
    pub face: Face,
    /// What its stock gives across the width. Growth past an edge needs
    /// stock that can give it.
    pub width: Dimension,
    /// The group its stock is listed under: a sheet is not treated as a
    /// board.
    pub category: Category,
    /// Which way its grain runs.
    pub grain: Grain,
}

/// Two parts that meet, as a joint sees them.
///
/// The fields say where the second part stands in the first part's own
/// frame. A point `p` of the second part's frame is at
/// `facing.apply(p) + origin` in the first's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Site {
    /// How the parts meet, as the joint stores it. The parts do stand this
    /// way: a site is not made otherwise.
    pub meeting: Meeting,
    /// The two parts, in the order of `Meeting::members`.
    pub parts: [Seen; 2],
    /// The directions of the second part's axes in the first part's frame.
    pub facing: Square,
    /// Where the second part's origin is in the first part's frame.
    pub origin: Point3,
}
