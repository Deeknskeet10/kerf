// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What one joint does to its two parts.
//!
//! The rule is in `docs/adr/0013-what-a-joint-does-to-a-part.md`. A joint
//! never moves a part and never changes a stored size. Past a face of a
//! part it may add wood, the part's growth there, and say what it keeps in
//! that space; inside the part's stored box it may remove wood. A part's
//! finished shape is its stored box less everything its joints remove,
//! with everything they keep joined on after.
//!
//! Every solid here is in the own frame of the part it belongs to
//! (`docs/adr/0001-frames-and-the-grid.md`), on the nanometre grid.

use kerf_core::{Direction, Face, Length};
use kerf_geom::Solid;

/// A solid with a name for what it is: `tenon`, `mortise`, `cheek`.
///
/// The label is a fixed word of the kind of joint. Drawings and the hover
/// text in the view say what a cut is from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// What the solid is, as one or two plain words in lower case.
    pub label: &'static str,
    /// The solid, in the own frame of its part.
    pub solid: Solid,
}

/// Wood a joint adds past one face of a part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Growth {
    /// The face that grows: an end, or an edge (the part's right or left).
    /// Nothing grows across the thickness.
    pub face: Face,
    /// How far past the stored face the wood reaches. More than nothing.
    pub by: Length,
    /// What is kept of the space past the face: all of it for a housed
    /// end, a tenon for a mortise and tenon. Every solid lies past the
    /// stored face and within `by` of it.
    pub keeps: Vec<Piece>,
}

/// What a joint does to one of its parts.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PartCut {
    /// Where the part grows. At most one entry for a face.
    pub grows: Vec<Growth>,
    /// What is cut out of the part. Every solid lies within the part's
    /// stored box, and may reach past it only where a cut runs out through
    /// a face, so that the kernel is not handed a cut that stops exactly in
    /// a face.
    pub removes: Vec<Piece>,
}

/// A space a joint leaves empty on purpose, such as the bottom of a
/// mortise that is deeper than its tenon is long.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Void {
    /// Which of the two parts the space is in: 0 or 1, by its place in
    /// `Meeting::members`.
    pub within: usize,
    /// The space, in the own frame of that part.
    pub solid: Solid,
}

/// One move in taking a joint apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    /// Which of the two parts moves: 0 or 1, by its place in
    /// `Meeting::members`.
    pub moves: usize,
    /// The way it moves, in its own frame.
    pub along: Direction,
    /// How far it moves before it is free of the other part. Nothing for a
    /// joint that holds nothing, such as a butt.
    pub travel: Length,
}

/// What a joint cuts, as a kind of joint works it out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JointResult {
    /// What is done to each part, in the order of `Meeting::members`.
    pub cuts: [PartCut; 2],
    /// The spaces left empty on purpose.
    pub voids: Vec<Void>,
    /// How the joint comes apart, in order. At least one step.
    pub steps: Vec<Step>,
}
