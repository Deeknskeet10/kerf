// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The six faces of a part, by name.
//!
//! A joint says which faces of its parts it works on, and a file has to
//! hold that. A face is named by where it is in the part's own frame
//! (`docs/adr/0001-frames-and-the-grid.md`), so the name stays true when
//! the part moves, turns or changes size.
//!
//! The names are for files and for code. On screen a face is described by
//! what it does, such as "the end that meets Leg 1": which side a
//! woodworker would call the front is not settled
//! (`docs/adr/0012-joints-in-the-document.md`).

use std::fmt;

use crate::{Axis, Direction};

/// One of the six faces of a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Face {
    /// The side at the high end of the part's X: an edge of a board.
    Right,
    /// The side at the low end of the part's X: the other edge.
    Left,
    /// The side at the high end of the part's Y: a broad face of a board.
    Front,
    /// The side at the low end of the part's Y: the other broad face.
    Back,
    /// The end at the high end of the part's Z.
    Top,
    /// The end at the part's Z = 0.
    Bottom,
}

impl Face {
    /// The six faces: the two across the width, the two across the
    /// thickness, then the two ends.
    pub const ALL: [Self; 6] = [
        Self::Right,
        Self::Left,
        Self::Front,
        Self::Back,
        Self::Top,
        Self::Bottom,
    ];

    /// The face that looks along `outward`, a direction in the part's own
    /// frame.
    #[must_use]
    pub const fn looking(outward: Direction) -> Self {
        match (outward.axis, outward.positive) {
            (Axis::X, true) => Self::Right,
            (Axis::X, false) => Self::Left,
            (Axis::Y, true) => Self::Front,
            (Axis::Y, false) => Self::Back,
            (Axis::Z, true) => Self::Top,
            (Axis::Z, false) => Self::Bottom,
        }
    }

    /// The direction the face looks in, out of the part, in the part's own
    /// frame.
    #[must_use]
    pub const fn outward(self) -> Direction {
        match self {
            Self::Right => Direction::plus(Axis::X),
            Self::Left => Direction::minus(Axis::X),
            Self::Front => Direction::plus(Axis::Y),
            Self::Back => Direction::minus(Axis::Y),
            Self::Top => Direction::plus(Axis::Z),
            Self::Bottom => Direction::minus(Axis::Z),
        }
    }

    /// The axis of the part that the face is square to.
    #[must_use]
    pub const fn axis(self) -> Axis {
        self.outward().axis
    }

    /// Whether the face is at the high end of its axis.
    #[must_use]
    pub const fn is_high(self) -> bool {
        self.outward().positive
    }

    /// Whether the face is one of the part's two ends, where the grain
    /// comes out.
    #[must_use]
    pub const fn is_end(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }

    /// The face on the other side of the part.
    #[must_use]
    pub const fn opposite(self) -> Self {
        Self::looking(self.outward().reversed())
    }

    /// The name this face has on a part's mirrored copy
    /// (`docs/adr/0017-a-mirrored-copy.md`): the copy's own Z is turned
    /// over, so top and bottom change places, and the four sides keep their
    /// names.
    #[must_use]
    pub const fn mirrored(self) -> Self {
        match self {
            Self::Top => Self::Bottom,
            Self::Bottom => Self::Top,
            Self::Right | Self::Left | Self::Front | Self::Back => self,
        }
    }

    /// The name a file holds: `right`, `left`, `front`, `back`, `top` or
    /// `bottom`.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Right => "right",
            Self::Left => "left",
            Self::Front => "front",
            Self::Back => "back",
            Self::Top => "top",
            Self::Bottom => "bottom",
        }
    }

    /// The face a file names by `word`, if it names one.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|face| face.word() == word)
    }
}

impl fmt::Display for Face {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.word())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_face_and_its_direction_name_each_other() {
        for face in Face::ALL {
            assert_eq!(Face::looking(face.outward()), face);
            assert_eq!(face.outward().axis, face.axis());
            assert_eq!(face.outward().positive, face.is_high());
        }
    }

    /// ADR 0001: right is +X, left is -X, front is +Y, back is -Y, top is
    /// +Z and bottom is the end at Z = 0.
    #[test]
    fn the_faces_are_where_the_frames_record_puts_them() {
        assert_eq!(Face::Right.outward(), Direction::plus(Axis::X));
        assert_eq!(Face::Left.outward(), Direction::minus(Axis::X));
        assert_eq!(Face::Front.outward(), Direction::plus(Axis::Y));
        assert_eq!(Face::Back.outward(), Direction::minus(Axis::Y));
        assert_eq!(Face::Top.outward(), Direction::plus(Axis::Z));
        assert_eq!(Face::Bottom.outward(), Direction::minus(Axis::Z));
    }

    #[test]
    fn only_the_top_and_the_bottom_are_ends() {
        let ends: Vec<Face> = Face::ALL.into_iter().filter(|face| face.is_end()).collect();
        assert_eq!(ends, [Face::Top, Face::Bottom]);
    }

    #[test]
    fn the_opposite_of_a_face_is_across_the_part() {
        assert_eq!(Face::Right.opposite(), Face::Left);
        assert_eq!(Face::Back.opposite(), Face::Front);
        assert_eq!(Face::Top.opposite(), Face::Bottom);
        for face in Face::ALL {
            assert_eq!(face.opposite().opposite(), face);
            assert_ne!(face.opposite(), face);
        }
    }

    /// ADR 0017: a mirrored copy has its own Z turned over, so the end at
    /// its high Z is the image of the original's end at the low Z. Top and
    /// bottom change names; right, left, front and back keep theirs.
    #[test]
    fn a_mirrored_copy_swaps_top_and_bottom_and_nothing_else() {
        let table = [
            (Face::Right, Face::Right),
            (Face::Left, Face::Left),
            (Face::Front, Face::Front),
            (Face::Back, Face::Back),
            (Face::Top, Face::Bottom),
            (Face::Bottom, Face::Top),
        ];
        for (face, image) in table {
            assert_eq!(face.mirrored(), image, "{face}");
            assert_eq!(face.mirrored().mirrored(), face, "{face}");
        }
    }

    #[test]
    fn a_face_reads_back_from_its_word() {
        for face in Face::ALL {
            assert_eq!(Face::from_word(face.word()), Some(face));
            assert_eq!(face.to_string(), face.word());
        }
        assert_eq!(Face::from_word("Top"), None);
        assert_eq!(Face::from_word("side"), None);
    }
}
