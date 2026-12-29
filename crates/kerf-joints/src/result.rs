// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What one joint does to its two parts, and what it brings with it.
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

/// Whether a thing a joint brings with it is bought or made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Source {
    /// Bought: a dowel, a biscuit, a screw. The shopping list counts it
    /// under its hardware.
    Bought,
    /// Made in the shop from offcuts: a loose tenon, a spline, a peg, a
    /// wedge, a tusk. The cut list names it to be made.
    Made,
}

/// The size of an [`Accessory`], as the lists give it. The lengths are
/// shown in the project's units like any other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Size {
    /// Known by a trade name alone: a `#20` biscuit.
    Named(&'static str),
    /// Round: so far across and so long.
    Round {
        /// Across, as the circle's diameter
        /// (`docs/adr/0022-round-and-slanted-cuts.md`).
        diameter: Length,
        /// Along its axis.
        length: Length,
    },
    /// Flat: so wide, so thick and so long, the grain along its length.
    /// For a piece that tapers, a wedge, the most it is each way.
    Flat {
        /// The wider size across its grain.
        width: Length,
        /// The thinner size across its grain.
        thickness: Length,
        /// Along its grain.
        length: Length,
    },
    /// Known by its length alone: a screw.
    Long {
        /// From end to end.
        length: Length,
    },
}

/// Something a joint needs that is neither of its two parts: a dowel, a
/// biscuit, a screw, a peg, a wedge, a spline, a loose tenon, a tusk
/// (`docs/adr/0020-what-a-joint-brings-with-it.md`).
///
/// It is not a part. It is worked out with the joint each time, shown
/// with the part it sits in, and named on a list: a bought one on the
/// shopping list, a made one on the cut list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accessory {
    /// What it is, in lower case: its plain name first, `dowel` or
    /// `loose tenon`, then, after a comma, what its size as a length does
    /// not say and a buyer needs, such as a screw's gauge, thread and head:
    /// `pocket screw, #8 coarse thread, Maxi-Loc head`. Its words say which
    /// box to buy (`docs/adr/0020-what-a-joint-brings-with-it.md`). A fixed text of the
    /// kind of joint. The lists count together the accessories with the
    /// same label, source and size.
    pub label: &'static str,
    /// Whether it is bought or made.
    pub source: Source,
    /// Its size, as the lists give it: the size it is cut to. Unless it is
    /// `trimmed`, and where it has a solid, these are the extents of that
    /// solid along its own axes.
    pub size: Size,
    /// Whether it is cut larger than the room it fills and trimmed once it
    /// is driven home: a peg, a wedge. Its `size` is then the blank to cut,
    /// of the same sort as its solid and no smaller than it in any
    /// direction, and its solid is what is left in the joint.
    pub trimmed: bool,
    /// Which of the two parts it sits in, and stays in when the joint is
    /// taken apart: 0 or 1, by its place in `Meeting::members`.
    pub within: usize,
    /// The space it fills, in the own frame of that part. Nothing for a
    /// thing whose shape Kerf does not model, a screw: the room cut for it
    /// is then one of the joint's voids.
    pub solid: Option<Solid>,
    /// The way it is drawn out of the part it sits in, in that part's
    /// frame.
    pub out: Direction,
    /// How far it is drawn before it is free of both parts.
    pub travel: Length,
    /// Whether it holds the two parts together, so that it comes out
    /// before either can move: a peg through a tenon, a tusk, a screw.
    /// The locking accessories come out in the order they are listed.
    pub locks: bool,
}

/// What a joint cuts, as a kind of joint works it out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JointResult {
    /// What is done to each part, in the order of `Meeting::members`.
    pub cuts: [PartCut; 2],
    /// The spaces left empty on purpose.
    pub voids: Vec<Void>,
    /// What the joint brings with it besides its two parts. Empty for a
    /// joint that is all wood of the two.
    pub accessories: Vec<Accessory>,
    /// How the joint comes apart, in order. At least one step.
    pub steps: Vec<Step>,
}
