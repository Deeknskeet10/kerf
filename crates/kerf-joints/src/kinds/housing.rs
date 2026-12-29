// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The housing that the rabbet, the dado and the groove share.
//!
//! One part (the part that meets) stands with its end or its edge on a
//! face of the other (the part that receives). The receiving part has a
//! square-bottomed trench cut in that face, exactly the size of the end or
//! edge that stands on it, as deep as the joint's depth; the part that
//! meets grows into the trench by that depth less the room left at its
//! bottom, and keeps all of it, so its stored face stays where it is and
//! is the shoulder (`docs/adr/0013-what-a-joint-does-to-a-part.md`). The
//! room is a void.
//!
//! # How it is laid out
//!
//! Everything is worked out in the frame of the part that meets
//! (`docs/adr/0001-frames-and-the-grid.md`). Its face at the joint looks
//! along `n`. The rectangle where the two parts touch is the trench's
//! mouth. The receiving part's grain runs along one axis of that
//! rectangle; the other axis runs across its grain. Where the mouth
//! reaches a face of the receiving part, the trench runs out through that
//! face and the cut reaches [`crate::REACH`] past it; where it stops short,
//! the trench has a wall there.
//!
//! The three kinds differ only in which of those faces the trench runs out
//! through:
//!
//! - a **dado** runs across the grain, out through both sides, away from
//!   the ends;
//! - a **groove** runs along the grain, out through both ends, away from
//!   the sides;
//! - a **rabbet** is open along an end or a side as well: across the
//!   grain and out at one end, or along the grain and out at one side.
//!
//! A dado may stop short of either side, and a groove of either end: a
//! stopped dado or a stopped groove (milestone 4). Which way such a trench
//! runs is the way the mouth is longer, a shelf's width or a panel's
//! length. A housing open at an end or a side that stops short at the
//! other way, a stopped rabbet, is not in Kerf: the rabbet refuses it and
//! says so. A trench that would take the whole face is refused too, and so
//! is a square end set in a face, which is a mortise's work.
//!
//! # Stops
//!
//! At each end of a dado or a groove the trench runs out through the edge
//! of the receiving part or stops short of it, by a length that is a
//! setting of the joint. Worked out, it follows the parts: where the part
//! that meets reaches that edge the trench runs through. Where the part
//! stops short, a dado stops with it, which is the point of stopping it; a
//! groove runs on past the part by its own depth, or out through the edge
//! where that is nearer ([`Stops`]). So a shelf drawn set back from the
//! front of a case side gets a dado stopped at the front, and a panel
//! between a door's rails gets a groove in each stile that runs on into
//! the corner joint, as far as the rail's groove is deep, with nothing
//! set. The panel grows into the rail's groove at its end, and its corner
//! (kept by `crate::derive`, which keeps the corner between two growths
//! over whole faces) lies in that run-on, hidden behind the rail's end.
//! What a maker does there: the stile's groove runs on past the opening
//! into the corner joint, or right through with a haunch filling its end,
//! "rails with haunched tenons allow you to mill a continuous groove in
//! the mating stile" (Chris Hedges, Woodcraft, quoted in
//! `super::mortise_and_tenon`). A part housed with nothing across its end
//! shows the run-on as a gap; its stop is the setting that closes it.
//!
//! A stop set further in than the part reaches leaves the part notched:
//! its housed end or edge is not grown over that length, so its corner
//! stands outside the trench and its face runs flush with the receiving
//! part's edge. That is the shop's stopped dado: "So instead of running
//! that dado all the way through to the end of the case side, you can stop
//! it about an inch back", "And your shelf simply receives a little notch
//! at the front corner" (The Wood Whisperer, "Hiding Dados in a Solid Wood
//! Bookcase", 21 September 2009, read on 28 December 2026 at
//! <https://thewoodwhisperer.com/articles/hiding-dados-in-a-solid-wood-bookcase/>).
//! Kerf draws both ways a shelf can stand and does not move a part to
//! choose: a shelf drawn flush is notched where a stop is set; a shelf
//! drawn set back is housed whole, and the dado stops with it. Glen Huey
//! cuts the housing for a case divider so that it "doesn't need to extend
//! all the way across the side" (Glen Huey, "Techniques to Master
//! Dovetail Joints: Beyond the Basics with a Router", Popular Woodworking,
//! August 2004, read as a PDF on 28 December 2026 at
//! <https://popularwoodworking.com/app/uploads/MasterDovetails.pdf>). A
//! stop set short of where the part reaches leaves the trench running on
//! past the part's edge, which is a void, declared. Huey also says why a
//! woodworker would set one: "because the dovetail trench will have a
//! rounded end, the trench must extend a little further so the
//! square-shouldered tail on the divider will fit." Kerf draws the stopped
//! end square, as a chisel leaves it, and says so in the kinds' words: "Chisel
//! the stopped end square — the router leaves a curved end that needs to be
//! squared with a chisel", and "To make the shelf fit, you cut a small square
//! notch at the shelf's front corner" (Ahmed Hamade, "Dado Cut: What It Is
//! and How to Cut One", Woodwiki, last changed 12 May 2026, read on 28
//! December 2026 at <https://www.woodwiki.org/guides/dado-cut>). That a dado
//! stack leaves an arc in the depth instead, rising to the face where the
//! board was lifted off the blade, is said from the shape of the stack; no
//! source fetched for this work says it. A rabbet has no stops.
//!
//! The stops' labels say "one end" and "the other end", not the receiving
//! part's own left, back or bottom, which a user cannot see; the help says
//! that the view shows which as the number changes.
//!
//! The stops are measured from the receiving part's own faces: one at the
//! end of the trench towards the low end of that part's own axis along the
//! trench, the other towards the high end. A groove runs along the
//! receiving part's grain, its own Z, which a mirrored copy turns over
//! (`docs/adr/0017-a-mirrored-copy.md`), so the groove swaps its two stops
//! on a copy; a dado runs along the part's own X or Y, which the copy keeps.
//!
//! Stock with no grain, such as MDF, is taken to run along its length, as
//! its parts are drawn.
//!
//! # What it needs
//!
//! The end or edge that meets must lie wholly on the face it meets: a
//! housing holds the whole of it. And nothing grows across a part's
//! thickness (ADR 0013), so a part that meets with a face across its
//! thickness is refused. A housed edge grows the part wider, which its
//! stock must be able to give; `crate::derive` refuses the joint where it
//! cannot.
//!
//! # In a broad face and in an edge
//!
//! A trench is cut in a narrow face of the receiving part, an edge, where
//! that part is deeper along the trench's depth than it is thick across
//! the trench: a panel's edge in the edge of a stile. There the depth by
//! default is half the part's thickness across the trench: "The grooves
//! need to be 1/4" wide and 3/8" deep." in a 3/4 in stile (Woodcraft,
//! "Building Paneled Doors", read on 27 December 2026 at
//! <https://www.woodcraft.com/blogs/shop-knowledge-guides/building-paneled-doors>);
//! taking that half as a share of any edge is Kerf's own reading. Two
//! rules there are Kerf's own and have no source: a warning when the
//! trench is deeper than the edge is thick, and one when a wall left
//! beside the trench is thinner than a third of the edge's thickness (a
//! 1/4 in groove centred in a 3/4 in edge leaves walls of exactly a
//! third). In a broad face each kind's own rule for the depth holds.
//!
//! # Room for the wood to move
//!
//! A solid panel swells and shrinks across its grain, so it is not housed
//! tight. Paul Anthony ("Frame-and-Panel Finesse", Woodcraft, 8 April 2014,
//! changed 18 May 2026, read again on 28 December 2026 at
//! <https://www.woodcraft.com/blogs/cabinetry-furniture-making/frame-and-panel-finesse-looks-and-longevity-are-in-the-details>)
//! gives the figure by the season the panel is built in: "if you're
//! building in the dead of a northeast winter, a 1'-wide panel has probably
//! shrunk as much as it's going to", "so you'll want to leave at least 1⁄8"
//! between each edge and its adjacent stile groove bottom"; "Conversely, in
//! deep summertime, you can seat a panel almost fully in its stile
//! grooves", "leaving perhaps a 1⁄16" clearance on each side as insurance."
//! Kerf keeps the winter figure as its default, which a panel built in
//! summer can take down to the summer one. He keeps a floating panel
//! centred so: "Use a dowel or brad to pin a solid-wood panel in place
//! through the back of the rails", "to ensure the panel stays centered as
//! it expands and contracts." And "a plywood panel can be glued in its
//! grooves to increase the overall strength of the door."
//!
//! Room is not fit clearance (ADR 0013): it is a parameter. As the first
//! rules work it out, it is 1/8 in where the housed side is a long-grain
//! edge of a part that is not a sheet, and nothing for an end or a sheet.
//! So a panel's length to cut stops short of the bottom of its groove. Two
//! choices are Kerf's own: the room is never more than half the depth,
//! rounded down to 1/16 in, so that a shallow groove still takes its panel,
//! and where that cap holds a solid panel to less than its width asks for,
//! the joint warns, with both sizes, and says to cut the groove twice as
//! deep as the room it wants, or to make the panel narrower; and a solid
//! edge with no room, set or worked out, is a warning. Room as much as the
//! depth, or more, is wrong.
//!
//! The groove's second rules (milestone 4) work the room out by the
//! panel's width. Paul Anthony, as above, writes that "most seasoned
//! plainsawn domestic woods move between 1⁄8" and 1⁄4" per foot of width",
//! and his 1/8 in at each edge is for a panel a foot wide: two edges of
//! 1/8 in are the 1/4 in a foot moves at most. So the room at each edge is
//! 1/8 in for each foot of the panel's width as drawn (the opening between
//! the grooves), rounded up to a whole 1/16 in, and never less than his
//! 1/8 in: 1/8 in up to 12 in wide, 3/16 in up to 18 in, 1/4 in up to 24
//! in. Taking his foot as a rate for every width is Kerf's own reading.
//!
//! A panel of sheet, of plywood or MDF (`crate::Seen::wood`) or of stock
//! sold as a sheet, barely moves, but it must go into its grooves: "Add
//! 1/2" to the length and width of these openings, and cut your 1/4"
//! plywood panels to this size", in grooves "1/4" wide and 3/8" deep"
//! (Woodcraft, "Building Paneled Doors", 15 August 2016, changed 11 April
//! 2026, read again on 28 December 2026 at
//! <https://www.woodcraft.com/blogs/shop-knowledge-guides/building-paneled-doors>).
//! Half an inch over the opening is 1/4 in into each of two grooves 3/8 in
//! deep: 1/8 in of room at every edge, ends included. The second rules
//! leave a sheet that, at its edges and its ends alike. That article
//! floats its panels ("The panels will not be glued into the assembly");
//! Anthony glues a plywood one, as quoted above. Either way the room is
//! the same. A groove with the first rules, as milestones 2 and 3 saved it,
//! keeps 1/8 in at a long-grain edge of stock that is not sold as a
//! sheet and nothing for a sheet, so an old project
//! works out as it did.

use kerf_core::{Axis, Category, Direction, Face, Grain, Length, Meeting};
use kerf_geom::Extent;

use crate::boxes::{beyond, face, reach_out, size, solid, step, with_face};
use crate::{
    Finding, Growth, JointResult, Level, Limits, Param, ParamKind, PartCut, Piece, Resolved, Says,
    Site, Step, Values, Void, says,
};

use super::{SIXTEENTH, WHOLE, down_to_sixteenth, set_length};

/// The keys of the parameters. They never change once a released Kerf
/// has written them.
pub(crate) const DEPTH: &str = "depth";
pub(crate) const ROOM: &str = "room";
pub(crate) const STOP_LOW: &str = "stop-low";
pub(crate) const STOP_HIGH: &str = "stop-high";

/// The room left for a solid panel to move, 1/8 in (Paul Anthony).
const EIGHTH: Length = Length::from_nm(2 * SIXTEENTH.nm());

/// A foot, 12 in: the width Paul Anthony's 1/8 in at each edge is for.
const FOOT: Length = Length::from_nm(192 * SIXTEENTH.nm());

/// What the help of a stop says of the stopped end's shape, for every
/// kind with stops.
macro_rules! stopped_end {
    () => {
        " Kerf draws the stopped end square. A router leaves it round as seen from above: \
         square it with a chisel, or cut the notch in the housed part a little further back \
         so that it clears the round. A dado stack on a table saw leaves an arc in the depth \
         instead, rising to the face; square that with a chisel too."
    };
}

/// The two stops of a dado, and of a sliding dovetail's trench, which
/// stops as a dado does.
pub(crate) const STOP_PARAMS: [Param; 2] = [
    Param {
        key: STOP_LOW,
        label: "Stop short at one end",
        help: concat!(
            "How far short of the edge of the part it is cut in the trench stops at one end; \
             nothing runs it out through the edge. The view shows which end as the number \
             changes. Worked out, it stops where the housed part stops; set further in, the \
             housed part is notched at its corner to run flush.",
            stopped_end!()
        ),
        group: "Stops",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: STOP_HIGH,
        label: "Stop short at the other end",
        help: concat!(
            "How far short of the edge of the part it is cut in the trench stops at its other \
             end; nothing runs it out through the edge. The view shows which end as the number \
             changes. Worked out, it stops where the housed part stops; set further in, the \
             housed part is notched at its corner to run flush.",
            stopped_end!()
        ),
        group: "Stops",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
];

/// What the help of a groove's stop says of where it is worked out.
macro_rules! groove_runs_on {
    () => {
        " Worked out, the groove runs on past the housed part by its own depth, or out \
         through the edge where that is nearer: there it meets the groove in the member across \
         the corner, and the end of that member hides it. A part housed with nothing across \
         its end shows a gap there: set the stop to where the part stops to close it. Set \
         further in than the part reaches, the part is notched to run flush."
    };
}

/// The two stops of a groove.
pub(crate) const GROOVE_STOP_PARAMS: [Param; 2] = [
    Param {
        key: STOP_LOW,
        label: "Stop short at one end",
        help: concat!(
            "How far short of the end of the part it is cut in the groove stops at one end; \
             nothing runs it out through the end. The view shows which end as the number \
             changes.",
            groove_runs_on!(),
            stopped_end!()
        ),
        group: "Stops",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
    Param {
        key: STOP_HIGH,
        label: "Stop short at the other end",
        help: concat!(
            "How far short of the end of the part it is cut in the groove stops at its other \
             end; nothing runs it out through the end. The view shows which end as the number \
             changes.",
            groove_runs_on!(),
            stopped_end!()
        ),
        group: "Stops",
        kind: ParamKind::Length,
        only_where_it_applies: false,
    },
];

/// The room parameter, the same for the three kinds.
pub(crate) const ROOM_PARAM: Param = Param {
    key: ROOM,
    label: "Room to move",
    help: "Space left between the housed edge and the bottom of the trench, so that a solid \
           part can swell across its grain; it is not glued in. Kerf leaves 1/8 in at a solid \
           edge, never more than half the depth; plywood, and an end, need none.",
    group: "",
    kind: ParamKind::Length,
    only_where_it_applies: false,
};

/// The groove's room parameter: its second rules.
pub(crate) const GROOVE_ROOM_PARAM: Param = Param {
    key: ROOM,
    label: "Room to move",
    help: "Space left between the housed edge and the bottom of the groove. A solid panel \
           floats, not glued, and swells across its grain: Kerf leaves it 1/8 in at each edge \
           for each foot of its width, the most a panel built in winter, when it has shrunk, \
           will want; built in midsummer, 1/16 in at each edge is enough. Never more than half \
           the groove's depth: cut the groove deeper for a wide panel. Its ends need none. Pin \
           it at the middle of each rail, with a dowel or a brad through the back of the rail, \
           to keep it centred. A panel of plywood or MDF is left 1/8 in at every edge and end, \
           to go in, and may be glued.",
    group: "",
    kind: ParamKind::Length,
    only_where_it_applies: false,
};

/// How a housing's two stops are worked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stops {
    /// It has none: a rabbet.
    None,
    /// Each where the part that meets stops short of the receiving part's
    /// face at that end of the trench: a dado's, which stops with its
    /// shelf, the point of stopping it.
    WithThePart,
    /// Each that far less the trench's own depth, and nothing where that
    /// is less than nothing: a groove's, which runs on past its panel to
    /// meet the groove of the member across the corner, its end hidden
    /// behind that member's end.
    RunOn,
}

/// Where on the receiving part a housing lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lies {
    /// Across the grain and away from the ends.
    Dado,
    /// Along the grain and away from the sides.
    Groove,
    /// Open at an end (`at_end`) or along a side.
    Rabbet {
        /// Whether it is open at an end rather than along a side.
        at_end: bool,
    },
    /// A dado cut with a dovetail bit: a sliding dovetail's trench, which
    /// lies as a dado does.
    Slide,
}

impl Lies {
    /// What the housing is called.
    const fn word(self) -> &'static str {
        match self {
            Self::Dado => "dado",
            Self::Groove => "groove",
            Self::Rabbet { .. } => "rabbet",
            Self::Slide => "sliding dovetail",
        }
    }
}

/// The housing laid out in the frame of the part that meets.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Housing {
    /// The way the face of the part that meets looks.
    n: Direction,
    /// The mouth: where the parts touch, with no size along `n`.
    mouth: Extent,
    /// The receiving part's box.
    receiver: Extent,
    /// How deep the receiving part is along `n`.
    deep: Length,
    /// The axis across the trench, in the face it is cut in.
    wide: Axis,
    /// How thick the receiving part is across the trench.
    thick: Length,
    /// Whether the trench is cut in a narrow face of the receiving part,
    /// an edge: the part is deeper along `n` than it is thick across the
    /// trench.
    edge: bool,
    /// Whether the housed side is a long-grain edge of a part whose stock
    /// is not a sheet, which moves across its grain and wants room at the
    /// bottom of the trench: the first rules' reading.
    moves: bool,
    /// Whether the part that meets is of a panel's wood, plywood or MDF,
    /// which does not move whatever its stock is sold as.
    panel_wood: bool,
    /// Whether the part that meets is of sheet: of a panel's wood, or of
    /// stock sold as a sheet. It barely moves, and is left room to go in.
    sheet: bool,
    /// How wide the part that meets is along `n`: a panel's width as drawn,
    /// between its grooves.
    across_n: Length,
    /// The axis the trench runs along, in the mouth.
    pub(crate) run: Axis,
    /// The way, in the first part's frame, towards the receiving part's
    /// own low face along the trench: the end [`STOP_LOW`] is measured at.
    pub(crate) low: Direction,
}

/// Where a dado's or a groove's trench ends, and where the housed part
/// does in it, along the trench: at the low end ([`Housing::low`]) and at
/// the high end.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ends {
    /// Where the trench ends, low and high.
    pub(crate) trench: [Length; 2],
    /// Where the part housed in it ends, low and high: the mouth's own
    /// ends, or the trench's where a stop is set further in.
    pub(crate) housed: [Length; 2],
}

impl Housing {
    /// The way the face of the part that meets looks.
    pub(crate) const fn n(&self) -> Direction {
        self.n
    }

    /// Where the parts touch, with no size along `n`.
    pub(crate) const fn mouth(&self) -> Extent {
        self.mouth
    }

    /// The receiving part's box, in the first part's frame.
    pub(crate) const fn receiver(&self) -> Extent {
        self.receiver
    }

    /// The axis across the trench.
    pub(crate) const fn wide(&self) -> Axis {
        self.wide
    }

    /// The two ways along the trench: towards the receiving part's own low
    /// face, and towards its high face.
    pub(crate) const fn ways(&self) -> [Direction; 2] {
        [self.low, self.low.reversed()]
    }

    /// How far the mouth stops short of the receiving part's face at each
    /// end of the trench, low and high: what the stops are worked out as.
    pub(crate) fn shortfalls(&self) -> [Length; 2] {
        self.ways().map(|outward| {
            beyond(
                face(self.receiver, outward),
                face(self.mouth, outward),
                outward,
            )
        })
    }

    /// Where the trench and the housed part end, for stops `stops`, low and
    /// high, each measured in from the receiving part's face at that end.
    pub(crate) fn ends(&self, stops: [Length; 2]) -> Ends {
        let mut trench = [Length::ZERO; 2];
        let mut housed = [Length::ZERO; 2];
        for (end, outward) in self.ways().into_iter().enumerate() {
            let at = step(face(self.receiver, outward), stops[end], outward.reversed());
            let mouth = face(self.mouth, outward);
            trench[end] = at;
            // The housed part ends at the mouth, or where the trench stops
            // further in than that.
            housed[end] = if beyond(mouth, at, outward).is_positive() {
                at
            } else {
                mouth
            };
        }
        Ends { trench, housed }
    }

    /// `extent` with its two faces along the trench at `at`, low and high.
    pub(crate) fn along(&self, extent: Extent, at: [Length; 2]) -> Extent {
        let [low, high] = self.ways();
        with_face(with_face(extent, low, at[0]), high, at[1])
    }
}

/// How a housing of the kind `wanted` joins the parts of `site`, or why
/// it cannot.
pub(crate) fn layout(site: &Site, wanted: Lies) -> Result<Housing, Says> {
    let (one, other) = (site.parts[0].part, site.parts[1].part);
    let word = wanted.word();
    let meets = match site.meeting {
        Meeting::Butt { meets, .. } | Meeting::Corner { meets, .. } => meets,
        Meeting::Splice { .. } => {
            return Err(says![
                one,
                " and ",
                other,
                " meet end to end. A ",
                word,
                " houses the end or the edge of one part in the face of another."
            ]);
        }
        Meeting::EdgeToEdge { .. } => {
            return Err(says![
                one,
                " and ",
                other,
                " lie side by side. A ",
                word,
                " houses the end or the edge of one part in the face of another."
            ]);
        }
        Meeting::Cross { .. } => {
            return Err(says![
                one,
                " and ",
                other,
                " pass through each other. A ",
                word,
                " needs the end or the edge of one part against the face of the other: move \
                 them apart so that they touch."
            ]);
        }
    };
    if meets.face.axis() == Axis::Y {
        return Err(says![
            one,
            " meets ",
            other,
            " with a face across its thickness, and a part never grows thicker. A ",
            word,
            " houses the end or the edge of a part."
        ]);
    }
    let n = meets.face.outward();
    let mine = site.own_box(0);
    let receiver = site.box_in(1, 0);
    let grain = site.grain_in(1, 0);
    let mouth = site.shared(0);

    // The end or edge must lie wholly on the face it meets.
    for axis in Axis::ALL.into_iter().filter(|axis| *axis != n.axis) {
        for outward in [Direction::plus(axis), Direction::minus(axis)] {
            let past = beyond(face(mine, outward), face(receiver, outward), outward);
            if past.is_positive() {
                let what = if axis == grain {
                    "the end of "
                } else {
                    "the side of "
                };
                return Err(says![
                    one,
                    " stands ",
                    past,
                    " past ",
                    what,
                    other,
                    ". A ",
                    word,
                    " holds the whole end or edge of a part: make ",
                    one,
                    " no larger than the face it meets."
                ]);
            }
        }
    }

    // Which faces of the receiving part the mouth reaches.
    let across = Axis::ALL
        .into_iter()
        .find(|axis| *axis != n.axis && *axis != grain)
        .unwrap_or(Axis::X);
    let reaches = |outward: Direction| face(mouth, outward) == face(receiver, outward);
    let count = |axis: Axis| {
        usize::from(reaches(Direction::plus(axis))) + usize::from(reaches(Direction::minus(axis)))
    };
    let (sides, ends) = (count(across), count(grain));
    if (sides, ends) == (2, 2) {
        return Err(says![
            one,
            " covers the whole face of ",
            other,
            ": a housing would take a slice off all of it. Glue them face to face, or make ",
            one,
            " smaller."
        ]);
    }
    // The way the trench runs: across the grain where the mouth reaches
    // both sides, along it where it reaches both ends, and otherwise the
    // way the mouth is longer.
    let run = if sides == 2 {
        across
    } else if ends == 2 {
        grain
    } else {
        match size(mouth, across).cmp(&size(mouth, grain)) {
            std::cmp::Ordering::Greater => across,
            std::cmp::Ordering::Less => grain,
            std::cmp::Ordering::Equal => {
                return Err(says![
                    one,
                    " meets ",
                    other,
                    " with an end as wide as it is thick, away from the edges of ",
                    other,
                    ". A ",
                    word,
                    " houses a long end or edge: for a square end choose a mortise and tenon."
                ]);
            }
        }
    };
    // Open at an end or a side the trench does not run along, it is a
    // rabbet; one that is open there and stops short along the trench is a
    // stopped rabbet, which Kerf does not cut.
    let (open, through, along_word, reach_word) = if run == across {
        (
            ends,
            sides,
            "the side of ",
            " reach the side, or choose a butt.",
        )
    } else {
        (
            sides,
            ends,
            "the end of ",
            " reach the end, or choose a butt.",
        )
    };
    let lies = match (run == across, open, through) {
        (true, 0, _) => Lies::Dado,
        (false, 0, _) => Lies::Groove,
        (at_end, _, 2) => Lies::Rabbet { at_end },
        _ if matches!(wanted, Lies::Rabbet { .. }) => {
            // Say how far short it stops along the trench, the nearer end
            // first.
            let short = [Direction::plus(run), Direction::minus(run)]
                .into_iter()
                .filter(|outward| !reaches(*outward))
                .map(|outward| beyond(face(receiver, outward), face(mouth, outward), outward))
                .min()
                .unwrap_or(Length::ZERO);
            return Err(says![
                one,
                " stops ",
                short,
                " short of ",
                along_word,
                other,
                ", so the rabbet would stop inside ",
                other,
                ". Stopped rabbets are not in Kerf yet: make ",
                one,
                reach_word
            ]);
        }
        (at_end, _, _) => Lies::Rabbet { at_end },
    };
    // How far the mouth stops short of the nearer face of the receiving
    // part along `axis`: what is off where a rabbet was wanted.
    let short_of = |axis: Axis| {
        [Direction::plus(axis), Direction::minus(axis)]
            .into_iter()
            .map(|outward| beyond(face(receiver, outward), face(mouth, outward), outward))
            .min()
            .unwrap_or(Length::ZERO)
    };
    if let (Lies::Dado | Lies::Groove, Lies::Rabbet { .. }) = (lies, wanted) {
        let (short, what, instead) = if lies == Lies::Dado {
            (short_of(grain), "the end of ", "a dado")
        } else {
            (short_of(across), "the side of ", "a groove")
        };
        return Err(says![
            one,
            " stops ",
            short,
            " short of ",
            what,
            other,
            ", so this housing is ",
            instead,
            ". A rabbet is open at an end or a side: make ",
            one,
            " level with it."
        ]);
    }
    if wanted == Lies::Slide {
        match lies {
            Lies::Dado => {}
            Lies::Groove => {
                return Err(says![
                    "This sliding dovetail would run along the grain of ",
                    other,
                    ". Kerf cuts a sliding dovetail across the grain of the board it is in: for \
                     a part along the grain, choose a groove."
                ]);
            }
            _ => {
                return Err(says![
                    "This housing is open at ",
                    if run == across { "the end" } else { "the side" },
                    " of ",
                    other,
                    ", so the tail would have a shoulder on one side only. A half dovetail locks \
                     on that one side, but Kerf does not cut a one-shouldered sliding dovetail \
                     yet: move ",
                    one,
                    if run == across {
                        " in from the end"
                    } else {
                        " in from the side"
                    },
                    ", or choose a rabbet."
                ]);
            }
        }
    } else if lies != wanted
        && !matches!((lies, wanted), (Lies::Rabbet { .. }, Lies::Rabbet { .. }))
    {
        return Err(match lies {
            Lies::Dado | Lies::Slide => says![
                "This housing runs across the grain of ",
                other,
                ", away from its ends: that is a dado."
            ],
            Lies::Groove => says![
                "This housing runs along the grain of ",
                other,
                ", away from its sides: that is a groove."
            ],
            Lies::Rabbet { at_end: true } => says![
                "This housing is open at the end of ",
                other,
                ": that is a rabbet."
            ],
            Lies::Rabbet { at_end: false } => says![
                "This housing is open along the side of ",
                other,
                ": that is a rabbet."
            ],
        });
    }
    // Across the trench: along the receiving part's grain for a trench
    // that runs across it, across its grain for one that runs along it.
    let wide = if run == across { grain } else { across };
    let deep = size(receiver, n.axis);
    let thick = size(receiver, wide);
    let seen = site.parts[0];
    // The receiving part's own axis along the trench, and its low end
    // seen from the first part.
    let own = Axis::ALL
        .into_iter()
        .find(|axis| site.direction_in(1, Direction::plus(*axis), 0).axis == run)
        .unwrap_or(Axis::Z);
    Ok(Housing {
        n,
        mouth,
        receiver,
        deep,
        wide,
        thick,
        edge: deep > thick,
        moves: !seen.face.is_end()
            && seen.category != Category::Sheet
            && seen.grain == Grain::AlongLength,
        panel_wood: seen.wood == kerf_core::SpeciesKind::Panel,
        sheet: seen.wood == kerf_core::SpeciesKind::Panel || seen.category == Category::Sheet,
        across_n: size(mine, n.axis),
        run,
        low: site.direction_in(1, Direction::minus(own), 0),
    })
}

/// Every value of the joint as it stands.
///
/// The depth as the kind's rule works it out: in a broad face, `share` of
/// the receiving part's depth, as a numerator and a denominator; in an
/// edge, half the part's thickness across the trench. Either is rounded
/// down to a whole sixteenth so that it stays inside the share, and is
/// never less than a sixteenth.
///
/// The room as it is worked out: 1/8 in where the housed side is a
/// long-grain edge of solid wood, never more than half the depth rounded
/// down to a whole sixteenth, and nothing otherwise. With `by_width`, the
/// groove's second rules, it is 1/8 in for each foot of the part's width
/// along `n`, rounded up to a whole sixteenth and never less than 1/8 in,
/// and nothing for a part of a panel's wood.
///
/// With `stops`, a dado's or a groove's, the two stops follow, as
/// [`Stops`] says.
pub(crate) fn resolve(
    housing: &Housing,
    joint: &kerf_core::Joint,
    share: (i64, i64),
    stops: Stops,
    by_width: bool,
) -> Values {
    let mut values = resolve_depth(housing, joint, share, by_width);
    let depth = values.length(DEPTH).unwrap_or(Length::ZERO);
    if stops != Stops::None {
        let run = size(housing.receiver, housing.run);
        let most = Length::from_nm(run.nm() - Length::SIXTY_FOURTH_INCH.nm()).max(Length::ZERO);
        for (key, short) in [STOP_LOW, STOP_HIGH].into_iter().zip(housing.shortfalls()) {
            let short = if stops == Stops::RunOn {
                Length::from_nm(short.nm() - depth.nm()).max(Length::ZERO)
            } else {
                short
            };
            values.0.push(Resolved {
                key,
                value: kerf_core::Value::Length(set_length(joint, key).unwrap_or(short)),
                set: set_length(joint, key).is_some(),
                limits: Limits::Length {
                    least: Length::ZERO,
                    most,
                },
                applies: true,
            });
        }
    }
    values
}

/// The stops of `values`, low and high: nothing where there are none.
pub(crate) fn stops(values: &Values) -> [Length; 2] {
    [STOP_LOW, STOP_HIGH].map(|key| values.length(key).unwrap_or(Length::ZERO))
}

/// The settings of a groove's mirrored copy: its two stops swap, because
/// the copy's own Z, along which a groove runs, is turned over (this
/// module's notes). Every other setting is kept.
pub(crate) fn mirrored_along_grain(joint: &kerf_core::Joint) -> Vec<kerf_core::Setting> {
    let mut settings = joint.settings.clone();
    for setting in &mut settings {
        if setting.key == STOP_LOW {
            STOP_HIGH.clone_into(&mut setting.key);
        } else if setting.key == STOP_HIGH {
            STOP_LOW.clone_into(&mut setting.key);
        }
    }
    settings
}

/// The depth a housing is worked out at, with nothing set: in a narrow
/// face of the receiving part, an edge (the part is `deep` along the
/// trench's depth and only `thick` across it, and `deep` is more), half of
/// `thick`; in a broad face, `share` of `deep`, as a numerator and a
/// denominator. Either is rounded down to a whole sixteenth so that it
/// stays inside the share, and is never less than a sixteenth.
pub(crate) fn default_depth(deep: Length, thick: Length, share: (i64, i64)) -> Length {
    // A depth is at most 2^41 nm, so twice it fits in 64 bits.
    if deep > thick {
        down_to_sixteenth(Length::from_nm(thick.nm() / 2))
    } else {
        down_to_sixteenth(Length::from_nm(deep.nm() * share.0 / share.1))
    }
    .max(SIXTEENTH)
}

/// The room the part that meets asks for at the bottom of the trench,
/// before it is held to half the depth: with `by_width`, the groove's
/// second rules, 1/8 in for each foot of a solid panel's width rounded up
/// to a whole sixteenth and never less than 1/8 in, 1/8 in for a part of
/// sheet at its edges and its ends alike, and nothing for an end of solid
/// wood; with the first rules, 1/8 in at a solid long-grain edge and
/// nothing otherwise.
fn room_wanted(housing: &Housing, by_width: bool) -> Length {
    if by_width {
        if housing.sheet {
            EIGHTH
        } else if housing.moves {
            // 1/8 in a foot is two sixteenths for each 192 of them: a width
            // at most 2^41 nm, so twice it fits in 64 bits.
            let sixteenths = (2 * housing.across_n.nm() + FOOT.nm() - 1).div_euclid(FOOT.nm());
            Length::from_nm(sixteenths * SIXTEENTH.nm()).max(EIGHTH)
        } else {
            Length::ZERO
        }
    } else if housing.moves {
        EIGHTH
    } else {
        Length::ZERO
    }
}

/// Half `depth`, rounded down to a whole sixteenth: the most room is
/// worked out at, so that a shallow trench still takes its part.
fn room_cap(depth: Length) -> Length {
    down_to_sixteenth(Length::from_nm(depth.nm().div_euclid(2))).max(Length::ZERO)
}

/// The depth and the room, as [`resolve`] works them out.
fn resolve_depth(
    housing: &Housing,
    joint: &kerf_core::Joint,
    share: (i64, i64),
    by_width: bool,
) -> Values {
    let deep = housing.deep.nm();
    let default = default_depth(housing.deep, housing.thick, share);
    let depth = set_length(joint, DEPTH).unwrap_or(default);
    let most = Length::from_nm(deep - Length::SIXTY_FOURTH_INCH.nm());
    let room_default = room_wanted(housing, by_width).min(room_cap(depth));
    let room = set_length(joint, ROOM).unwrap_or(room_default);
    let room_most = Length::from_nm(depth.nm() - Length::SIXTY_FOURTH_INCH.nm()).max(Length::ZERO);
    Values(vec![
        Resolved {
            key: DEPTH,
            value: kerf_core::Value::Length(depth),
            set: set_length(joint, DEPTH).is_some(),
            limits: Limits::Length {
                least: SIXTEENTH.min(most),
                most: most.max(SIXTEENTH.min(most)),
            },
            applies: true,
        },
        Resolved {
            key: ROOM,
            value: kerf_core::Value::Length(room),
            set: set_length(joint, ROOM).is_some(),
            limits: Limits::Length {
                least: Length::ZERO,
                most: room_most,
            },
            applies: true,
        },
    ])
}

/// What is wrong with the depth and the room, and what is worth a
/// warning: in a broad face, a depth past `most` of the receiving part's
/// depth (a numerator and a denominator), with `why` saying what the
/// source says about it; in an edge, a depth past the edge's thickness,
/// and a wall beside the trench thinner than a third of it; and a solid
/// panel with no room to move.
pub(crate) fn check(
    site: &Site,
    housing: &Housing,
    values: &Values,
    word: &str,
    most: (i64, i64),
    why: &str,
) -> Vec<Finding> {
    let (one, other) = (site.parts[0].part, site.parts[1].part);
    let depth = values.length(DEPTH).unwrap_or(Length::ZERO);
    let room = values.length(ROOM).unwrap_or(Length::ZERO);
    let wrong = |about, says| {
        vec![Finding {
            level: Level::Wrong,
            says,
            about,
        }]
    };
    if !depth.is_positive() {
        return wrong(
            DEPTH,
            says![
                "The ",
                word.to_owned(),
                "'s depth must be more than nothing."
            ],
        );
    }
    let deep = housing.deep;
    if depth > deep {
        return wrong(
            DEPTH,
            says![
                "The ",
                word.to_owned(),
                " is ",
                Length::from_nm(depth.nm() - deep.nm()),
                " deeper than ",
                other,
                " is thick there."
            ],
        );
    }
    if depth == deep {
        return wrong(
            DEPTH,
            says![
                "The ",
                word.to_owned(),
                " is as deep as ",
                other,
                " is thick there, and would leave no wood behind it."
            ],
        );
    }
    if room < Length::ZERO {
        return wrong(
            ROOM,
            says![
                "The room at the bottom of the ",
                word.to_owned(),
                " cannot be less than nothing."
            ],
        );
    }
    if room >= depth {
        return wrong(
            ROOM,
            says![
                "The room left at the bottom of the ",
                word.to_owned(),
                ", ",
                room,
                ", is as much as the ",
                word.to_owned(),
                " is deep: ",
                one,
                " would not reach into it. Leave less room, or cut the ",
                word.to_owned(),
                " deeper."
            ],
        );
    }

    for (key, stop) in [STOP_LOW, STOP_HIGH].into_iter().zip(stops(values)) {
        if stop < Length::ZERO {
            return wrong(
                key,
                says![
                    "A stop of the ",
                    word.to_owned(),
                    " cannot be less than nothing."
                ],
            );
        }
    }
    let ends = housing.ends(stops(values));
    let [_, high] = housing.ways();
    if !beyond(ends.housed[1], ends.housed[0], high).is_positive() {
        return wrong(
            STOP_LOW,
            says![
                "The stops leave none of the ",
                word.to_owned(),
                " where ",
                one,
                " meets ",
                other,
                ": set them nearer the edges."
            ],
        );
    }

    let mut findings = Vec::new();
    let mut warn = |about, says| {
        findings.push(Finding {
            level: Level::Warning,
            says,
            about,
        });
    };
    let thick = housing.thick;
    if housing.edge {
        if depth > thick {
            warn(
                DEPTH,
                says![
                    "The ",
                    word.to_owned(),
                    " is ",
                    depth,
                    " deep in the edge of ",
                    other,
                    ", deeper than that edge is thick (",
                    thick,
                    "). Its walls would be weak: make it shallower. Half the edge's thickness \
                     is usual."
                ],
            );
        }
        // The thinner wall left beside the trench, across it; a side the
        // trench is open at, as a rabbet's, leaves none.
        let thinnest = [
            Direction::plus(housing.wide),
            Direction::minus(housing.wide),
        ]
        .into_iter()
        .filter(|outward| face(housing.mouth, *outward) != face(housing.receiver, *outward))
        .map(|outward| {
            beyond(
                face(housing.receiver, outward),
                face(housing.mouth, outward),
                outward,
            )
        })
        .min();
        if let Some(wall) = thinnest
            && wall.nm().saturating_mul(3) < thick.nm()
        {
            warn(
                WHOLE,
                says![
                    "The ",
                    word.to_owned(),
                    " leaves only ",
                    wall,
                    " of wood beside it in the edge of ",
                    other,
                    ", less than a third of the edge's ",
                    thick,
                    ". A wall that thin breaks away: use a thinner ",
                    one,
                    ", or a thicker ",
                    other,
                    "."
                ],
            );
        }
    } else if depth.nm().saturating_mul(most.1) > deep.nm().saturating_mul(most.0) {
        warn(
            DEPTH,
            says![
                "The ",
                word.to_owned(),
                " is ",
                depth,
                " deep in ",
                other,
                ", which is ",
                deep,
                " thick there. ",
                why.to_owned()
            ],
        );
    }
    if housing.moves && !housing.panel_wood && room == Length::ZERO {
        warn(
            ROOM,
            says![
                one,
                " is solid wood, and it swells and shrinks across its grain. Housed tight to the \
                 bottom of the ",
                word.to_owned(),
                " it will burst the frame or crack: leave room there (",
                EIGHTH,
                " at each edge for each foot of its width, built in winter), and do not glue it \
                 in."
            ],
        );
    }
    // Where the room worked out is held to half the depth, short of what
    // the panel's width asks for.
    let wanted = room_wanted(housing, true);
    let set = values.get(ROOM).is_some_and(|room| room.set);
    if housing.moves
        && !housing.panel_wood
        && !set
        && room.is_positive()
        && room == room_cap(depth)
        && room < wanted
    {
        warn(
            ROOM,
            says![
                one,
                " is solid wood ",
                housing.across_n,
                " wide, and wants ",
                wanted,
                " of room at each edge to swell: ",
                EIGHTH,
                " for each foot of its width. The ",
                word.to_owned(),
                ", ",
                depth,
                " deep, leaves it ",
                room,
                ", half its depth. Cut the ",
                word.to_owned(),
                " ",
                Length::from_nm(2 * wanted.nm()),
                " deep, or make ",
                one,
                " narrower."
            ],
        );
    }
    findings
}

/// What the housing does to each part: the part that meets grows by the
/// depth less the room, and keeps all of it, the end or edge it houses;
/// the receiving part loses the trench, the full depth, which reaches past
/// every face it runs out through; the room between the housed end or edge
/// and the bottom of the trench is left empty, a void. The part that meets
/// comes out the way it went in, by as far as it went in.
pub(crate) fn cut(
    site: &Site,
    housing: &Housing,
    values: &Values,
    word: &'static str,
) -> Result<JointResult, Says> {
    let depth = values.length(DEPTH).unwrap_or(Length::ZERO);
    let room = values.length(ROOM).unwrap_or(Length::ZERO);
    let enters = Length::from_nm(depth.nm() - room.nm());
    let n = housing.n;
    let shoulder = face(housing.mouth, n);
    let bottom = step(shoulder, depth, n);
    let tip = step(shoulder, enters, n);
    // The mouth has no size along `n`: its face that looks along `n` is
    // taken to where the housed end or edge stops, and to the bottom of
    // the trench.
    // Along the trench, the stops: the trench ends where they say, and the
    // housed end or edge where the trench and the mouth both are. A rabbet
    // has none, and the two are the mouth's own ends.
    let ends = housing.ends(stops(values));
    let housed = housing.along(with_face(housing.mouth, n, tip), ends.housed);
    let full = housing.along(with_face(housing.mouth, n, bottom), ends.trench);
    let trench = reach_out(full, housing.receiver);
    // The room is under the housed end or edge only.
    let under = housing.along(full, ends.housed);
    let fault = |_| {
        says![
            "Kerf could not build the shape of the ",
            word,
            ". Please report it."
        ]
    };
    let label = if site.parts[0].face.is_end() {
        "housed end"
    } else {
        "housed edge"
    };
    let mut voids = Vec::new();
    if room.is_positive() {
        voids.push(Void {
            within: 1,
            solid: solid(site.carry(with_face(under, n.reversed(), tip), 0, 1)).map_err(fault)?,
        });
    }
    // Where a stop is set short of where the housed part reaches, the
    // trench runs on past it, empty.
    for (end, outward) in housing.ways().into_iter().enumerate() {
        let past = beyond(ends.trench[end], ends.housed[end], outward);
        if past.is_positive() {
            let empty = with_face(
                with_face(full, outward.reversed(), ends.housed[end]),
                outward,
                ends.trench[end],
            );
            voids.push(Void {
                within: 1,
                solid: solid(site.carry(empty, 0, 1)).map_err(fault)?,
            });
        }
    }
    Ok(JointResult {
        cuts: [
            PartCut {
                grows: vec![Growth {
                    face: Face::looking(n),
                    by: enters,
                    keeps: vec![Piece {
                        label,
                        solid: solid(housed).map_err(fault)?,
                    }],
                }],
                removes: Vec::new(),
            },
            PartCut {
                grows: Vec::new(),
                removes: vec![Piece {
                    label: word,
                    solid: solid(site.carry(trench, 0, 1)).map_err(fault)?,
                }],
            },
        ],
        voids,
        accessories: Vec::new(),
        steps: vec![Step {
            moves: 0,
            along: n.reversed(),
            travel: enters,
        }],
    })
}

/// A shelf with its end on the front face of a side that stands up: the
/// side's box from the world's origin, `side_length` tall; the shelf as
/// wide as its stock, running along the world's +Y from the side's front
/// face, `shelf_length` long, lying flat with its upper face at `top`.
/// Where the two stocks are as wide, their edges are level both sides;
/// where `top` is the side's length, the shelf is level with its top.
pub(crate) fn shelf(
    kind: &dyn crate::JointKind,
    side: &kerf_core::Stock,
    shelf: &kerf_core::Stock,
    lengths: [Length; 2],
    top: Length,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    shelf_at(kind, side, shelf, lengths, [Length::ZERO, top], settings)
}

/// A shelf as [`shelf`] stands it, with its low edge `at[0]` along the
/// world's X from the side's, and its upper face `at[1]` up.
pub(crate) fn shelf_at(
    kind: &dyn crate::JointKind,
    side: &kerf_core::Stock,
    shelf: &kerf_core::Stock,
    lengths: [Length; 2],
    [x, top]: [Length; 2],
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    use crate::made_up::{STANDING, joined, lying, part_at, plus};
    use kerf_core::Point3;
    let [side_length, shelf_length] = lengths;
    let flat = lying(plus(Axis::X), plus(Axis::Y)).ok_or("no facing")?;
    let thickness = shelf.thickness.starting();
    let parts = vec![
        part_at(
            1,
            "Shelf",
            shelf,
            shelf_length,
            flat,
            Point3::new(
                x,
                side.thickness.starting(),
                Length::from_nm(top.nm() - thickness.nm()),
            ),
        ),
        part_at(2, "Side", side, side_length, STANDING, Point3::default()),
    ];
    joined(kind, both(shelf, side), parts, settings)
}

/// A panel with its edge on the front face of a rail that stands up: the
/// rail's box from the world's origin, `length` tall; the panel as long,
/// standing with its width along the world's +Y from the rail's front
/// face and `panel_width` wide (narrower than its stock, so that the edge
/// can grow), its thickness across the world's X from `at`.
pub(crate) fn panel(
    kind: &dyn crate::JointKind,
    rail: &kerf_core::Stock,
    panel: &kerf_core::Stock,
    sizes: [Length; 2],
    at: Length,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    use crate::made_up::{STANDING, joined, lying, part, part_at, plus, put_at};
    use kerf_core::Point3;
    let [panel_width, length] = sizes;
    let upright = lying(plus(Axis::Y), plus(Axis::Z)).ok_or("no facing")?;
    let mut board = part(1, "Panel", panel, length, upright, Point3::default());
    board.width = kerf_core::Sizing::Own(panel_width);
    let parts = vec![
        put_at(
            board,
            panel,
            Point3::new(at, rail.thickness.starting(), Length::ZERO),
        ),
        part_at(2, "Rail", rail, length, STANDING, Point3::default()),
    ];
    joined(kind, both(panel, rail), parts, settings)
}

/// A panel with its edge on the edge of a stile: the stile standing with
/// its box from the world's origin, `length` tall; the panel as long,
/// standing beside it with its grain the same way, its width along the
/// world's +X from the stile's right edge, `panel_width` wide, its
/// thickness across the world's Y from `at`.
pub(crate) fn in_edge(
    kind: &dyn crate::JointKind,
    stile: &kerf_core::Stock,
    panel: &kerf_core::Stock,
    sizes: [Length; 2],
    at: Length,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    use crate::made_up::{STANDING, joined, part, part_at, put_at};
    use kerf_core::Point3;
    let [panel_width, length] = sizes;
    let mut board = part(1, "Panel", panel, length, STANDING, Point3::default());
    board.width = kerf_core::Sizing::Own(panel_width);
    let parts = vec![
        put_at(
            board,
            panel,
            Point3::new(stile.width.starting(), at, Length::ZERO),
        ),
        part_at(2, "Stile", stile, length, STANDING, Point3::default()),
    ];
    joined(kind, both(panel, stile), parts, settings)
}

/// A panel with its end on the upper edge of a rail: the rail lying on
/// edge along the world's +X with its box from the origin, `rail_length`
/// long; the panel standing on it with its grain upright, `panel_length`
/// tall, as wide as the rail is long, its thickness across the world's Y
/// from `at`.
pub(crate) fn end_in_edge(
    kind: &dyn crate::JointKind,
    rail: &kerf_core::Stock,
    panel: &kerf_core::Stock,
    lengths: [Length; 2],
    at: Length,
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    use crate::made_up::{STANDING, joined, lying, part, part_at, plus, put_at};
    use kerf_core::Point3;
    let [rail_length, panel_length] = lengths;
    let on_edge = lying(plus(Axis::Z), plus(Axis::X)).ok_or("no facing")?;
    let mut board = part(1, "Panel", panel, panel_length, STANDING, Point3::default());
    board.width = kerf_core::Sizing::Own(rail_length);
    let parts = vec![
        put_at(
            board,
            panel,
            Point3::new(Length::ZERO, at, rail.width.starting()),
        ),
        part_at(2, "Rail", rail, rail_length, on_edge, Point3::default()),
    ];
    joined(kind, both(panel, rail), parts, settings)
}

/// The stock of two parts, once where they share it.
fn both(one: &kerf_core::Stock, other: &kerf_core::Stock) -> Vec<kerf_core::Stock> {
    if one.id == other.id {
        vec![one.clone()]
    } else {
        vec![one.clone(), other.clone()]
    }
}

/// A panel with its edge on the edge of a stile, as [`in_edge`] stands
/// them, the panel shorter than the stile and lifted: the stile
/// `sizes[2]` tall from the world's origin, the panel `sizes[0]` wide and
/// `sizes[1]` tall, its thickness across the world's Y from `at[0]`, its
/// bottom end `at[1]` above the stile's.
pub(crate) fn in_stile(
    kind: &dyn crate::JointKind,
    stile: &kerf_core::Stock,
    panel: &kerf_core::Stock,
    sizes: [Length; 3],
    at: [Length; 2],
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    use crate::made_up::{STANDING, joined, part, part_at, put_at};
    use kerf_core::Point3;
    let [panel_width, panel_length, stile_length] = sizes;
    let mut board = part(1, "Panel", panel, panel_length, STANDING, Point3::default());
    board.width = kerf_core::Sizing::Own(panel_width);
    let parts = vec![
        put_at(
            board,
            panel,
            Point3::new(stile.width.starting(), at[0], at[1]),
        ),
        part_at(2, "Stile", stile, stile_length, STANDING, Point3::default()),
    ];
    joined(kind, both(panel, stile), parts, settings)
}

/// The case [`in_stile`] builds, turned as a whole a quarter turn about
/// the world's Y so that the stile lies on its edge along the world's X,
/// its grooved edge up, and the panel stands above it: the view's camera,
/// above and at +X and +Y, looks down into the groove. The turn takes the
/// world's X to Z and Z to -X; the stile's bottom end is at the high X.
pub(crate) fn in_stile_lying(
    kind: &dyn crate::JointKind,
    stile: &kerf_core::Stock,
    panel: &kerf_core::Stock,
    sizes: [Length; 3],
    at: [Length; 2],
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    use crate::made_up::{joined, lying, part, plus, put_at};
    use kerf_core::{Direction, Point3};
    let [panel_width, panel_length, stile_length] = sizes;
    let facing = lying(plus(Axis::Z), Direction::minus(Axis::X)).ok_or("no facing")?;
    let mut board = part(1, "Panel", panel, panel_length, facing, Point3::default());
    board.width = kerf_core::Sizing::Own(panel_width);
    let stile_part = part(2, "Stile", stile, stile_length, facing, Point3::default());
    let panel_low = stile_length.nm() - at[1].nm() - panel_length.nm();
    let parts = vec![
        put_at(
            board,
            panel,
            Point3::new(Length::from_nm(panel_low), at[0], stile.width.starting()),
        ),
        put_at(stile_part, stile, Point3::default()),
    ];
    joined(kind, both(panel, stile), parts, settings)
}

/// The case [`shelf_at`] builds, turned as a whole a quarter turn about
/// the world's Z so that the side's front face looks along +X and the
/// back edge, where a trench stopped at the front opens, looks along +Y:
/// the view's camera, above and at +X and +Y, sees the trench's open end.
/// The turn takes the world's X to -Y and Y to X; the side's front edge is
/// at the world's Y of nothing.
pub(crate) fn shelf_turned(
    kind: &dyn crate::JointKind,
    side: &kerf_core::Stock,
    shelf: &kerf_core::Stock,
    lengths: [Length; 2],
    [x, top]: [Length; 2],
    settings: Vec<kerf_core::Setting>,
) -> Result<kerf_core::Document, String> {
    use crate::made_up::{joined, lying, part_at, plus};
    use kerf_core::{Direction, Point3};
    let [side_length, shelf_length] = lengths;
    let flat = lying(Direction::minus(Axis::Y), plus(Axis::X)).ok_or("no facing")?;
    let standing = lying(Direction::minus(Axis::Y), plus(Axis::Z)).ok_or("no facing")?;
    let thickness = shelf.thickness.starting();
    let side_width = side.width.starting();
    let shelf_width = shelf.width.starting();
    let parts = vec![
        part_at(
            1,
            "Shelf",
            shelf,
            shelf_length,
            flat,
            Point3::new(
                side.thickness.starting(),
                Length::from_nm(side_width.nm() - x.nm() - shelf_width.nm()),
                Length::from_nm(top.nm() - thickness.nm()),
            ),
        ),
        part_at(2, "Side", side, side_length, standing, Point3::default()),
    ];
    joined(kind, both(shelf, side), parts, settings)
}
