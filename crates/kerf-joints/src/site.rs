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

use kerf_core::{
    Axis, Category, Dimension, Direction, Document, Face, Grain, Length, Meeting, Member, Part,
    PartId, PartSize, Point3, SpeciesKind, Square,
};
use kerf_geom::{Extent, Stance, contact, overlaps, part_blank};

use crate::boxes::{beyond, face, shared, size};
use crate::{Says, says};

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
    /// What its stock gives across the thickness.
    pub thickness: Dimension,
    /// What sort of wood it is, from the species the part is made of: a
    /// softwood, a hardwood, or a panel such as plywood or MDF. The
    /// stock's category says how the wood is sold, not what it is: cherry
    /// on stock listed as other is still a hardwood. A document holds the
    /// species of every part (`kerf_core::Document::new` refuses one that
    /// names a species it does not hold), so the fallback, a hardwood, is
    /// never taken.
    pub wood: SpeciesKind,
}

/// Two parts that meet, as a joint sees them.
///
/// The fields say where the second part stands in the first part's own
/// frame. A point `p` of the second part's frame is at
/// `facing.apply(p) + origin` in the first's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Site {
    /// How the parts meet, as the joint stores it and as they stand now:
    /// the end of one part against the side of another is a corner or a
    /// butt by where the parts stand, whichever of the two the joint
    /// stores. The parts do stand this way: a site is not made otherwise.
    pub meeting: Meeting,
    /// The two parts, in the order of `Meeting::members`.
    pub parts: [Seen; 2],
    /// The directions of the second part's axes in the first part's frame.
    pub facing: Square,
    /// Where the second part's origin is in the first part's frame.
    pub origin: Point3,
    /// How each part's frame stands in the other's: `stances[1]` is the
    /// second part in the first part's frame (the two fields above), and
    /// `stances[0]` the first part in the second part's frame.
    pub stances: [Stance; 2],
}

/// The other of the two places, 0 or 1.
const fn other(place: usize) -> usize {
    1 - (place & 1)
}

/// How a part's own frame stands in the world, or why it cannot be
/// joined.
pub(crate) fn stance_of(part: &Part) -> Result<Stance, Says> {
    Stance::of(&part.placement).ok_or_else(|| {
        says![
            part.id,
            " is turned to a free angle. Only parts that stand square to each other can be \
             joined: turn it back to a square angle."
        ]
    })
}

/// The part `member` names, as a joint sees it.
fn seen(document: &Document, member: Member) -> Result<(Seen, &Part), Says> {
    let missing = || says![member.part, " is not in the project."];
    let part = document.part(member.part).ok_or_else(missing)?;
    let stock = document.stock(&part.stock).ok_or_else(missing)?;
    Ok((
        Seen {
            part: part.id,
            size: part.size(stock),
            face: member.face,
            width: stock.width,
            category: stock.category,
            grain: stock.grain,
            thickness: stock.thickness,
            wood: document
                .species(&part.species)
                .map_or(SpeciesKind::Hardwood, |species| species.kind),
        },
        part,
    ))
}

impl Site {
    /// The two parts that `meeting` names, as a joint sees them.
    ///
    /// After this a kind may rely on the meeting: the named faces do meet,
    /// a corner's end is level, crossing parts do pass through each other.
    /// A stored butt of an end against a side, or a stored corner, is
    /// handed on as the parts stand now: a corner where the meeting part's
    /// far side is level with an end of the other, a butt where it is not.
    ///
    /// # Errors
    ///
    /// Why not, in the words of the shop: a part is not in the project, a
    /// part is at a free angle, or the parts no longer stand the way the
    /// meeting says (how far short, how far in, which part has turned).
    pub fn of(document: &Document, meeting: &Meeting) -> Result<Self, Says> {
        let [first, second] = meeting.members();
        if first.part == second.part {
            return Err(says![first.part, " cannot be joined to itself."]);
        }
        let (one, one_part) = seen(document, first)?;
        let (two, two_part) = seen(document, second)?;
        let (one_stance, two_stance) = (stance_of(one_part)?, stance_of(two_part)?);
        let far = || {
            says![
                first.part,
                " and ",
                second.part,
                " are too far apart to be joined."
            ]
        };
        let second_in_first = two_stance.seen_from(one_stance).ok_or_else(far)?;
        let first_in_second = one_stance.seen_from(two_stance).ok_or_else(far)?;
        let mut site = Self {
            meeting: *meeting,
            parts: [one, two],
            facing: second_in_first.facing,
            origin: second_in_first.origin,
            stances: [first_in_second, second_in_first],
        };
        site.meeting = site.as_it_stands();
        site.holds()?;
        Ok(site)
    }

    /// The stored meeting, as the parts stand now. The end of one part
    /// against a named side of the other is one stored relation, a butt
    /// or a corner: whether it is at a corner is taken from where the
    /// parts stand, by the rule [`crate::detect`] keeps (the meeting
    /// part's far side level with an end of the other, the top end
    /// first), except that a stored corner's own end, while it is still
    /// level, comes before either. So lengthening a leg leaves its rails'
    /// joints standing as butts, and they follow it. Which parts and which
    /// faces are never guessed again: every other meeting is as stored.
    fn as_it_stands(&self) -> Meeting {
        let (meets, receives) = match self.meeting {
            Meeting::Butt { meets, receives }
            | Meeting::Corner {
                meets, receives, ..
            } if meets.face.is_end() => (meets, receives),
            stored => return stored,
        };
        // A stored corner's own end comes first, so that where both ends are
        // level, as for a part exactly as long as the other is wide, the
        // corner stays at the end it was made at. Its mirrored copy stores
        // the image of that end, the other name (ADR 0017), and is cut
        // there too: taking the top first would cut the copy at the image
        // of the other end.
        let stored = match self.meeting {
            Meeting::Corner { end, .. } => Some(end),
            _ => None,
        };
        for end in stored.into_iter().chain([Face::Top, Face::Bottom]) {
            if self.level_at(end) {
                return Meeting::Corner {
                    meets,
                    receives,
                    end,
                };
            }
        }
        Meeting::Butt { meets, receives }
    }

    /// Whether the end of one part against a side of the other stands at a
    /// corner at the other's `end`: the meeting part's far side level with
    /// that end. Only an end or a side meeting has a far side; for any
    /// other meeting this is false.
    fn level_at(&self, end: Face) -> bool {
        let meets_with_end = match self.meeting {
            Meeting::Butt { meets, .. } | Meeting::Corner { meets, .. } => meets.face.is_end(),
            _ => false,
        };
        let towards = self.face_in(1, end, 0);
        // The far side of the meeting part is a side of it: where it looks
        // along its own grain it is an end, and two ends level make no
        // corner.
        meets_with_end
            && towards.axis != Axis::Z
            && face(self.own_box(0), towards) == face(self.box_in(1, 0), towards)
    }

    /// Whether the parts stand at a corner at both ends of the other part
    /// at once, as a rail does against a stile exactly as long as the rail
    /// is wide. Only a name then says which end the corner is at, and a
    /// mirror swaps the names top and bottom.
    #[must_use]
    pub fn level_at_both_ends(&self) -> bool {
        self.level_at(Face::Top) && self.level_at(Face::Bottom)
    }

    /// The part at `place`, 0 or 1.
    #[must_use]
    pub const fn part(&self, place: usize) -> &Seen {
        &self.parts[place & 1]
    }

    /// How the frame of the part at `place` stands in the other part's
    /// frame.
    #[must_use]
    pub const fn stance(&self, place: usize) -> Stance {
        self.stances[place & 1]
    }

    /// The stored box of the part at `place`, in its own frame.
    #[must_use]
    pub fn own_box(&self, place: usize) -> Extent {
        // A document holds no part whose sizes make no box: every size is
        // more than nothing and at most `MAX_SIZE`, well inside a solid's
        // reach. The fallback is never taken.
        part_blank(self.part(place).size).map_or(
            Extent {
                min: Point3::default(),
                max: Point3::default(),
            },
            |blank| Extent {
                min: blank.min(),
                max: blank.max(),
            },
        )
    }

    /// The stored box of the part at `place`, in the frame of the part at
    /// `frame`.
    #[must_use]
    pub fn box_in(&self, place: usize, frame: usize) -> Extent {
        let own = self.own_box(place);
        if place & 1 == frame & 1 {
            return own;
        }
        // Both boxes are within a document's reach, so the step between
        // frames fits in 64 bits; the fallback is never taken.
        self.stance(place).extent(own).unwrap_or(own)
    }

    /// A direction of the frame of the part at `place`, in the frame of the
    /// part at `frame`.
    #[must_use]
    pub const fn direction_in(&self, place: usize, own: Direction, frame: usize) -> Direction {
        if place & 1 == frame & 1 {
            own
        } else {
            self.stance(place).direction(own)
        }
    }

    /// A box of the frame of the part at `place`, in the frame of the part
    /// at `frame`.
    #[must_use]
    pub fn carry(&self, extent: Extent, place: usize, frame: usize) -> Extent {
        if place & 1 == frame & 1 {
            return extent;
        }
        // A box a kind builds lies near its parts, within a document's
        // reach: the fallback is never taken.
        self.stance(place).extent(extent).unwrap_or(extent)
    }

    /// The direction a face of the part at `place` looks in, in the frame
    /// of the part at `frame`.
    #[must_use]
    pub const fn face_in(&self, place: usize, own: Face, frame: usize) -> Direction {
        self.direction_in(place, own.outward(), frame)
    }

    /// The axis the grain of the part at `place` runs along, in the frame
    /// of the part at `frame`.
    #[must_use]
    pub const fn grain_in(&self, place: usize, frame: usize) -> Axis {
        self.direction_in(place, Direction::plus(Axis::Z), frame)
            .axis
    }

    /// Where the parts meet, in the frame of the part at `frame`: the
    /// rectangle the two named faces share for parts that touch (it has no
    /// size across the faces), or the box they share for parts that cross.
    #[must_use]
    pub fn shared(&self, frame: usize) -> Extent {
        let (one, two) = (self.box_in(0, frame), self.box_in(1, frame));
        if let Some(both) = shared(one, two) {
            return both;
        }
        if let Some(touch) = contact(one, two) {
            return Extent {
                min: touch.min,
                max: touch.max,
            };
        }
        // A site is made only for parts that touch or cross. The fallback
        // is never taken.
        one
    }

    /// How far the shared rectangle lies from each end of the part at
    /// `place`, along its grain: from its bottom end, then from its top
    /// end. Nothing where the rectangle reaches the end, and less than
    /// nothing where it reaches past it.
    #[must_use]
    pub fn from_ends(&self, place: usize) -> [Length; 2] {
        let own = self.own_box(place);
        let rectangle = self.shared(place);
        [
            Length::from_nm(rectangle.min.z.nm() - own.min.z.nm()),
            Length::from_nm(own.max.z.nm() - rectangle.max.z.nm()),
        ]
    }

    /// Whether the parts stand the way the meeting says.
    fn holds(&self) -> Result<(), Says> {
        let [one, two] = [self.parts[0].part, self.parts[1].part];
        match self.meeting {
            Meeting::Butt { .. } => self.faces_meet(true),
            Meeting::Corner { end, .. } => {
                self.faces_meet(true)?;
                self.end_is_level(end)
            }
            Meeting::Splice { .. } => self.faces_meet(false),
            Meeting::EdgeToEdge { .. } => {
                if self.grain_in(1, 0) != Axis::Z {
                    return Err(says![
                        one,
                        " and ",
                        two,
                        " no longer lie the same way: one of them has been turned."
                    ]);
                }
                self.faces_meet(false)
            }
            Meeting::Cross { .. } => self.crosses(),
        }
    }

    /// Whether the two named faces lie against each other and share some
    /// of their area. `stops` says the first part meets the second with an
    /// end or an edge, and is said to stop short of it.
    fn faces_meet(&self, stops: bool) -> Result<(), Says> {
        let [one, two] = [self.parts[0].part, self.parts[1].part];
        let outward = self.parts[0].face.outward();
        if self.face_in(1, self.parts[1].face, 0) != outward.reversed() {
            return Err(says![
                one,
                " and ",
                two,
                " no longer meet with the faces this joint was made for: one of them has been \
                 turned."
            ]);
        }
        let (mine, theirs) = (self.own_box(0), self.box_in(1, 0));
        let gap = beyond(
            face(theirs, outward.reversed()),
            face(mine, outward),
            outward,
        );
        if gap.is_positive() {
            return Err(if stops {
                says![one, " stops ", gap, " short of ", two, "."]
            } else {
                says![one, " is ", gap, " away from ", two, "."]
            });
        }
        if gap < Length::ZERO {
            let into = Length::from_nm(-gap.nm());
            return Err(says![one, " goes ", into, " into ", two, "."]);
        }
        if contact(mine, theirs).is_none() {
            return Err(says![
                one,
                " has moved off ",
                two,
                ": the faces this joint was made for no longer share any wood."
            ]);
        }
        Ok(())
    }

    /// Whether the far side of the first part is level with the end `end`
    /// of the second.
    fn end_is_level(&self, end: Face) -> Result<(), Says> {
        let [one, two] = [self.parts[0].part, self.parts[1].part];
        let towards = self.face_in(1, end, 0);
        if towards.axis == Axis::Z {
            // The first part's grain runs towards that end: its own end
            // would be the far side, and two ends level make no corner.
            return Err(says![
                one,
                " runs the same way as ",
                two,
                ", so the two cannot meet at a corner."
            ]);
        }
        let (mine, theirs) = (self.own_box(0), self.box_in(1, 0));
        let past = beyond(face(mine, towards), face(theirs, towards), towards);
        if past.is_positive() {
            return Err(says![
                "The end of ",
                two,
                " is no longer level with ",
                one,
                ": ",
                one,
                " stands ",
                past,
                " past it."
            ]);
        }
        if past < Length::ZERO {
            let short = Length::from_nm(-past.nm());
            return Err(says![
                "The end of ",
                two,
                " is no longer level with ",
                one,
                ": it stands ",
                short,
                " past ",
                one,
                "."
            ]);
        }
        Ok(())
    }

    /// Whether the parts pass through each other with their grain square,
    /// and each is cut from the face the meeting names.
    fn crosses(&self) -> Result<(), Says> {
        let [one, two] = [self.parts[0].part, self.parts[1].part];
        let grain = self.grain_in(1, 0);
        if grain == Axis::Z {
            return Err(says![
                one,
                " and ",
                two,
                " now lie the same way. Parts that cross need their grain square to each other."
            ]);
        }
        let (mine, theirs) = (self.own_box(0), self.box_in(1, 0));
        if !overlaps(mine, theirs) {
            return Err(says![
                one,
                " and ",
                two,
                " no longer pass through each other. Move them into each other by the depth \
                 of the lap."
            ]);
        }
        let outward = self.parts[0].face.outward();
        if self.face_in(1, self.parts[1].face, 0) != outward.reversed()
            || outward.axis == Axis::Z
            || outward.axis == grain
        {
            return Err(says![
                one,
                " and ",
                two,
                " no longer cross the way this joint was made: one of them has been turned."
            ]);
        }
        // The first part is cut from its face that looks along `outward`,
        // so the second part must not stand further back along it.
        let sum = |extent: Extent| {
            i128::from(extent.min.along(outward.axis).nm())
                + i128::from(extent.max.along(outward.axis).nm())
        };
        let ahead = if outward.positive {
            sum(theirs) - sum(mine)
        } else {
            sum(mine) - sum(theirs)
        };
        if ahead < 0 {
            return Err(says![
                one,
                " and ",
                two,
                " have changed sides: each would be cut from the face turned away from the \
                 other. Swap the faces of the joint."
            ]);
        }
        Ok(())
    }

    /// The size of the part at `place` along an axis of the frame of the
    /// part at `frame`.
    #[must_use]
    pub fn size_along(&self, place: usize, axis: Axis, frame: usize) -> Length {
        size(self.box_in(place, frame), axis)
    }

    /// The place of the other part.
    #[must_use]
    pub const fn other(place: usize) -> usize {
        other(place)
    }
}
