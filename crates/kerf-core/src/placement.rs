// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where a part stands: a point and a way of facing, both exact.
//!
//! A part's own frame is fixed by `docs/adr/0001-frames-and-the-grid.md`. A
//! [`Placement`] says where that frame's origin is in the world and how the
//! frame is turned (`docs/adr/0009-placement.md`):
//!
//! - The origin is a [`Point3`] in whole nanometres.
//! - Most parts stand square to the world. There are 24 such ways of facing,
//!   and [`Square`] holds one of them as the world direction of each part
//!   axis, so a quarter turn is exact and four of them are no turn at all.
//! - A part at any other angle carries, on top of its square facing, a list
//!   of [`Turn`]s about world axes. Each angle is a whole number of
//!   millionths of a degree. Nothing here is a float or a matrix:
//!   `kerf-geom` works those out when it needs them.
//!
//! An [`Orientation`] is kept in one form: quarter turns are folded into the
//! square part, and no two turns next to each other share an axis.

use crate::{Axis, Face, Length, MAX_REACH, Point3};

/// One of the six directions along the axes of a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Direction {
    /// The axis it runs along.
    pub axis: Axis,
    /// Whether it runs the way the axis does, or against it.
    pub positive: bool,
}

impl Direction {
    /// The direction the axis itself runs in.
    #[must_use]
    pub const fn plus(axis: Axis) -> Self {
        Self {
            axis,
            positive: true,
        }
    }

    /// The direction against the axis.
    #[must_use]
    pub const fn minus(axis: Axis) -> Self {
        Self {
            axis,
            positive: false,
        }
    }

    /// The opposite direction.
    #[must_use]
    pub const fn reversed(self) -> Self {
        Self {
            axis: self.axis,
            positive: !self.positive,
        }
    }

    /// This direction after `quarters` quarter turns about the axis `about`.
    /// A turn is right-handed: one quarter about Z carries +X onto +Y.
    #[must_use]
    pub fn turned(self, about: Axis, quarters: i32) -> Self {
        let mut direction = self;
        for _ in 0..quarters.rem_euclid(4) {
            direction = direction.quarter_turned(about);
        }
        direction
    }

    /// One right-handed quarter turn about `about`. The axis after `about`
    /// goes onto the one after that, which goes onto the first reversed.
    fn quarter_turned(self, about: Axis) -> Self {
        if self.axis == about {
            self
        } else if self.axis == about.next() {
            Self {
                axis: about.next().next(),
                positive: self.positive,
            }
        } else {
            Self {
                axis: about.next(),
                positive: !self.positive,
            }
        }
    }

    /// The direction square to both `self` and `other` by the right-hand
    /// rule, or `None` if they run along the same axis.
    fn cross(self, other: Self) -> Option<Self> {
        let same_sign = self.positive == other.positive;
        if other.axis == self.axis {
            None
        } else if other.axis == self.axis.next() {
            // X cross Y is Z.
            Some(Self {
                axis: other.axis.next(),
                positive: same_sign,
            })
        } else {
            // X cross Z is Y reversed.
            Some(Self {
                axis: self.axis.next(),
                positive: !same_sign,
            })
        }
    }
}

/// One of the 24 ways a part can face while standing square to the world.
///
/// It holds the world direction of each of the part's axes. They are always
/// three different axes in right-handed order, so a `Square` is a turn and
/// never a mirror image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Square {
    x: Direction,
    y: Direction,
    z: Direction,
}

impl Default for Square {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Square {
    /// The part's axes along the world's.
    pub const IDENTITY: Self = Self {
        x: Direction::plus(Axis::X),
        y: Direction::plus(Axis::Y),
        z: Direction::plus(Axis::Z),
    };

    /// The facing that sends the part's X along `x` and its Y along `y`. Its
    /// Z follows by the right-hand rule. `None` if the two run along the
    /// same axis.
    #[must_use]
    pub fn new(x: Direction, y: Direction) -> Option<Self> {
        let z = x.cross(y)?;
        Some(Self { x, y, z })
    }

    /// Every one of the 24, each once.
    #[must_use]
    pub fn all() -> Vec<Self> {
        let directions = Axis::ALL
            .into_iter()
            .flat_map(|axis| [Direction::plus(axis), Direction::minus(axis)]);
        directions
            .clone()
            .flat_map(|x| directions.clone().filter_map(move |y| Self::new(x, y)))
            .collect()
    }

    /// The world direction of one of the part's axes.
    #[must_use]
    pub const fn direction_of(self, part_axis: Axis) -> Direction {
        match part_axis {
            Axis::X => self.x,
            Axis::Y => self.y,
            Axis::Z => self.z,
        }
    }

    /// The world direction of a direction given in the part's own frame.
    #[must_use]
    pub const fn carry(self, own: Direction) -> Direction {
        let along = self.direction_of(own.axis);
        if own.positive {
            along
        } else {
            along.reversed()
        }
    }

    /// The direction in the part's own frame that runs along the world
    /// direction `world`: the opposite of [`Square::carry`].
    #[must_use]
    pub fn carry_back(self, world: Direction) -> Direction {
        // The part's three axes run along three different world axes, so
        // one of them runs along this one. The fallback is never taken.
        let own = Axis::ALL
            .into_iter()
            .find(|axis| self.direction_of(*axis).axis == world.axis)
            .unwrap_or(Axis::X);
        Direction {
            axis: own,
            positive: self.direction_of(own).positive == world.positive,
        }
    }

    /// The world direction that a face of the part looks in.
    #[must_use]
    pub const fn facing(self, face: Face) -> Direction {
        self.carry(face.outward())
    }

    /// The face of the part that looks in the world direction `world`.
    #[must_use]
    pub fn face_towards(self, world: Direction) -> Face {
        Face::looking(self.carry_back(world))
    }

    /// The facing that undoes this one.
    #[must_use]
    pub fn inverse(self) -> Self {
        Self {
            x: self.carry_back(Direction::plus(Axis::X)),
            y: self.carry_back(Direction::plus(Axis::Y)),
            z: self.carry_back(Direction::plus(Axis::Z)),
        }
    }

    /// This facing as a part that faces `from` sees it: the directions of
    /// this part's axes in that part's own frame. A joint works with this,
    /// so that it never sees where its parts stand in the world
    /// (`docs/adr/0013-what-a-joint-does-to-a-part.md`).
    #[must_use]
    pub fn seen_from(self, from: Self) -> Self {
        Self {
            x: from.carry_back(self.x),
            y: from.carry_back(self.y),
            z: from.carry_back(self.z),
        }
    }

    /// This facing after `quarters` right-handed quarter turns about the
    /// world axis `about`.
    #[must_use]
    pub fn turned(self, about: Axis, quarters: i32) -> Self {
        Self {
            x: self.x.turned(about, quarters),
            y: self.y.turned(about, quarters),
            z: self.z.turned(about, quarters),
        }
    }

    /// The facing of the mirrored copy, for a mirror square to `across`
    /// (`docs/adr/0017-a-mirrored-copy.md`).
    ///
    /// Write `M` for the mirror: it reverses a world direction along
    /// `across` and leaves the other two. The copy's axes are
    /// `x' = M x`, `y' = M y` and `z' = -(M z)`: its own Z, along which a
    /// length runs from the origin and is centred on nothing, is turned
    /// over, and its X and Y, across which a section is centred, are the
    /// plain images of the original's. Two sign changes make a turn again,
    /// so the result is one of the 24. Mirroring it again gives this
    /// facing back.
    #[must_use]
    pub fn mirrored(self, across: Axis) -> Self {
        let mirror = |direction: Direction| {
            if direction.axis == across {
                direction.reversed()
            } else {
                direction
            }
        };
        Self {
            x: mirror(self.x),
            y: mirror(self.y),
            z: mirror(self.z).reversed(),
        }
    }

    /// A step given in the part's frame, as a step in the world. This turns
    /// and does not move: the part's origin is not added.
    ///
    /// The result is exact. The one value of the 64 bits that has no
    /// opposite comes out one nanometre short; a document's limits keep
    /// every length far from it.
    #[must_use]
    pub fn apply(self, step: Point3) -> Point3 {
        let mut world = Point3::default();
        for part_axis in Axis::ALL {
            let direction = self.direction_of(part_axis);
            world = world.with(
                direction.axis,
                signed(step.along(part_axis), direction.positive),
            );
        }
        world
    }

    /// A step given in the world, as a step in the part's frame: the
    /// opposite of [`Square::apply`].
    #[must_use]
    pub fn unapply(self, step: Point3) -> Point3 {
        let mut own = Point3::default();
        for part_axis in Axis::ALL {
            let direction = self.direction_of(part_axis);
            own = own.with(
                part_axis,
                signed(step.along(direction.axis), direction.positive),
            );
        }
        own
    }
}

/// `length` as it is, or the other way round.
const fn signed(length: Length, as_it_is: bool) -> Length {
    if as_it_is {
        length
    } else {
        Length::from_nm(length.nm().saturating_neg())
    }
}

/// An angle: a whole number of millionths of a degree, more than -180
/// degrees and at most 180.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Angle(i32);

impl Angle {
    /// No turn.
    pub const ZERO: Self = Self(0);

    /// Millionths of a degree in one degree.
    pub const PER_DEGREE: i64 = 1_000_000;

    /// Millionths of a degree in a quarter turn.
    const QUARTER: i32 = 90_000_000;

    /// Millionths of a degree in a whole turn.
    const WHOLE: i64 = 360_000_000;

    /// The angle of this many millionths of a degree. Whole turns are taken
    /// off, so 270 degrees is the same angle as -90.
    #[must_use]
    pub fn from_microdegrees(microdegrees: i64) -> Self {
        let within = microdegrees.rem_euclid(Self::WHOLE);
        let within = if within > Self::WHOLE / 2 {
            within - Self::WHOLE
        } else {
            within
        };
        // `within` is more than -180,000,000 and at most 180,000,000, which
        // 32 bits hold. The fallback is never taken.
        Self(i32::try_from(within).unwrap_or(0))
    }

    /// The angle of this many whole degrees.
    #[must_use]
    pub fn from_degrees(degrees: i32) -> Self {
        Self::from_microdegrees(i64::from(degrees) * Self::PER_DEGREE)
    }

    /// The angle in millionths of a degree.
    #[must_use]
    pub const fn microdegrees(self) -> i32 {
        self.0
    }

    /// How many quarter turns this is, from -1 to 2, if it is a whole
    /// number of them.
    #[must_use]
    pub const fn quarter_turns(self) -> Option<i32> {
        if self.0 % Self::QUARTER == 0 {
            Some(self.0 / Self::QUARTER)
        } else {
            None
        }
    }

    /// The two angles one after the other.
    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        Self::from_microdegrees(i64::from(self.0) + i64::from(other.0))
    }

    /// The same angle the other way.
    #[must_use]
    pub fn reversed(self) -> Self {
        Self::from_microdegrees(-i64::from(self.0))
    }

    /// This angle `count` times over.
    #[must_use]
    pub fn times(self, count: i32) -> Self {
        Self::from_microdegrees(i64::from(self.0) * i64::from(count))
    }
}

/// A turn about one of the world's axes, through the part's origin.
/// Right-handed: a positive angle about Z carries +X towards +Y.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Turn {
    /// The world axis turned about.
    pub axis: Axis,
    /// How far.
    pub angle: Angle,
}

/// How a part is turned: a square facing, then turns about world axes in
/// the order they are listed.
///
/// However it is built, an `Orientation` holds no turn that is a whole
/// number of quarter turns, and no two turns next to each other about the
/// same axis. Two orientations that are equal here turn a part the same
/// way. Two that differ may still do so: a list of turns about different
/// axes is not the only way to write a given facing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Orientation {
    square: Square,
    turns: Vec<Turn>,
}

impl Orientation {
    /// A square facing with no further turn.
    #[must_use]
    pub const fn from_square(square: Square) -> Self {
        Self {
            square,
            turns: Vec::new(),
        }
    }

    /// A square facing followed by `turns`, in order.
    #[must_use]
    pub fn new(square: Square, turns: impl IntoIterator<Item = Turn>) -> Self {
        let mut orientation = Self::from_square(square);
        for turn in turns {
            orientation.turn(turn.axis, turn.angle);
        }
        orientation
    }

    /// The square part.
    #[must_use]
    pub const fn square(&self) -> Square {
        self.square
    }

    /// The turns that follow the square part, in order. Empty for a part
    /// that stands square to the world.
    #[must_use]
    pub fn turns(&self) -> &[Turn] {
        &self.turns
    }

    /// The square facing, if that is all there is.
    #[must_use]
    pub fn as_square(&self) -> Option<Square> {
        self.turns.is_empty().then_some(self.square)
    }

    /// This orientation followed by one more turn about a world axis.
    #[must_use]
    pub fn turned(mut self, about: Axis, angle: Angle) -> Self {
        self.turn(about, angle);
        self
    }

    /// The orientation of the mirrored copy, for a mirror square to
    /// `across` (`docs/adr/0017-a-mirrored-copy.md`).
    ///
    /// The square part goes through [`Square::mirrored`]. Seen in the
    /// mirror, a turn about the axis the mirror is square to keeps its
    /// angle, and a turn about either other axis goes the other way. The
    /// turns keep their order. Mirroring it again gives this orientation
    /// back.
    #[must_use]
    pub fn mirrored(&self, across: Axis) -> Self {
        // `new` puts the result in the one form; a free angle negated is
        // still free and the axes do not change, so it has nothing to fold.
        Self::new(
            self.square.mirrored(across),
            self.turns.iter().map(|turn| Turn {
                axis: turn.axis,
                angle: if turn.axis == across {
                    turn.angle
                } else {
                    turn.angle.reversed()
                },
            }),
        )
    }

    fn turn(&mut self, about: Axis, angle: Angle) {
        if let Some(quarters) = angle.quarter_turns() {
            // A quarter turn Q after a turn R about the axis a is the same
            // as a turn about the axis Q carries a onto, followed by Q. So Q
            // moves to the front, into the square part, and each turn it
            // passes is carried onto a new axis. A turn about an axis the
            // other way round is the opposite turn about the axis itself.
            self.square = self.square.turned(about, quarters);
            for turn in &mut self.turns {
                let carried = Direction::plus(turn.axis).turned(about, quarters);
                turn.axis = carried.axis;
                if !carried.positive {
                    turn.angle = turn.angle.reversed();
                }
            }
            return;
        }
        match self.turns.last().copied() {
            Some(last) if last.axis == about => {
                // Two turns about one axis add up. The sum may be nothing,
                // or a quarter turn to fold away.
                self.turns.pop();
                self.turn(about, last.angle.plus(angle));
            }
            _ => self.turns.push(Turn { axis: about, angle }),
        }
    }
}

/// Where a part stands in the world.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Placement {
    /// Where the origin of the part's frame is: the centre of its bottom
    /// end.
    pub origin: Point3,
    /// How the part's frame is turned.
    pub orientation: Orientation,
}

impl Placement {
    /// Standing square with the world, with the part's origin at `origin`.
    #[must_use]
    pub fn at(origin: Point3) -> Self {
        Self {
            origin,
            orientation: Orientation::default(),
        }
    }

    /// The same facing, moved by `by`. `None` if a distance does not fit.
    #[must_use]
    pub fn moved_by(&self, by: Point3) -> Option<Self> {
        Some(Self {
            origin: self.origin.checked_add(by)?,
            orientation: self.orientation.clone(),
        })
    }

    /// Turned by `quarters` quarter turns about the world axis `about`,
    /// through the point `pivot`. Exact, and four of them in a row give the
    /// same placement back. `None` if a distance does not fit.
    #[must_use]
    pub fn quarter_turned(&self, about: Axis, quarters: i32, pivot: Point3) -> Option<Self> {
        let from_pivot = self.origin.checked_sub(pivot)?;
        let turned = Square::IDENTITY.turned(about, quarters).apply(from_pivot);
        Some(Self {
            origin: pivot.checked_add(turned)?,
            orientation: self
                .orientation
                .clone()
                .turned(about, Angle::from_degrees(90).times(quarters)),
        })
    }

    /// The centre of the top end of a part `length` long that stands here:
    /// the origin, plus `length` along the part's own Z. Exact.
    ///
    /// `None` if a free turn tilts the part, for then the top end is not on
    /// the nanometre grid (`kerf_geom::mirrored_placement` works it out in
    /// floats), or if a distance does not fit in 64 bits.
    #[must_use]
    pub fn top_end(&self, length: Length) -> Option<Point3> {
        let square = self.orientation.as_square()?;
        let along = square.direction_of(Axis::Z);
        let step = if along.positive {
            length
        } else {
            length.checked_neg()?
        };
        let moved = self.origin.along(along.axis).checked_add(step)?;
        Some(self.origin.with(along.axis, moved))
    }

    /// Where the mirrored copy of a part that stands here stands, for the
    /// mirror square to `across` that crosses it at `at`
    /// (`docs/adr/0017-a-mirrored-copy.md`), given the centre of the part's
    /// top end, `top_end`.
    ///
    /// The copy's own Z is turned over, so its bottom end is the image of
    /// this part's top end: its origin is `top_end` with the coordinate
    /// along `across` sent to `2 * at - it`, which is exact. The
    /// orientation is [`Orientation::mirrored`]. For a part that stands
    /// square, [`Placement::top_end`] gives `top_end` exactly;
    /// `kerf_geom::mirrored_placement` does both steps for any part.
    ///
    /// `None` if any coordinate of the copy's origin is beyond a document's
    /// reach, [`MAX_REACH`], which also keeps it within 64 bits. The
    /// reflection is worked out in 128 bits, so no step on the way can
    /// overflow.
    #[must_use]
    pub fn mirrored(&self, across: Axis, at: Length, top_end: Point3) -> Option<Self> {
        let reflected = 2 * i128::from(at.nm()) - i128::from(top_end.along(across).nm());
        let reach = i128::from(MAX_REACH.nm());
        let within = |nm: i128| (-reach..=reach).contains(&nm);
        if !within(reflected)
            || !Axis::ALL
                .into_iter()
                .filter(|axis| *axis != across)
                .all(|axis| within(i128::from(top_end.along(axis).nm())))
        {
            return None;
        }
        // Within the reach, so within 64 bits; the `?` is never taken.
        let reflected = Length::from_nm(i64::try_from(reflected).ok()?);
        Some(Self {
            origin: top_end.with(across, reflected),
            orientation: self.orientation.mirrored(across),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    const X: Axis = Axis::X;
    const Y: Axis = Axis::Y;
    const Z: Axis = Axis::Z;

    fn degrees(degrees: i32) -> Angle {
        Angle::from_degrees(degrees)
    }

    /// In a right-handed frame, a quarter turn about Z carries +X onto +Y
    /// and +Y onto -X; about X, +Y onto +Z and +Z onto -Y; about Y, +Z onto
    /// +X and +X onto -Z.
    #[test]
    fn a_quarter_turn_is_right_handed() {
        let turned = |axis, about| Direction::plus(axis).turned(about, 1);
        assert_eq!(turned(X, Z), Direction::plus(Y));
        assert_eq!(turned(Y, Z), Direction::minus(X));
        assert_eq!(turned(Z, Z), Direction::plus(Z));
        assert_eq!(turned(Y, X), Direction::plus(Z));
        assert_eq!(turned(Z, X), Direction::minus(Y));
        assert_eq!(turned(Z, Y), Direction::plus(X));
        assert_eq!(turned(X, Y), Direction::minus(Z));
        // Three quarters one way is one quarter the other.
        assert_eq!(Direction::plus(X).turned(Z, -1), Direction::minus(Y));
        assert_eq!(Direction::plus(X).turned(Z, 3), Direction::minus(Y));
    }

    #[test]
    fn there_are_24_square_facings_and_turning_stays_among_them() {
        let all = Square::all();
        let distinct: HashSet<Square> = all.iter().copied().collect();
        assert_eq!((all.len(), distinct.len()), (24, 24));
        assert!(distinct.contains(&Square::IDENTITY));
        for square in &all {
            for about in Axis::ALL {
                assert!(distinct.contains(&square.turned(about, 1)));
                assert_eq!(square.turned(about, 4), *square);
                assert_eq!(square.turned(about, 1).turned(about, -1), *square);
            }
        }
    }

    /// Every facing is a turn, never a mirror image: its Z is its X crossed
    /// with its Y. X cross Y = Z, Y cross Z = X, Z cross X = Y, and swapping
    /// the two reverses the result.
    #[test]
    fn every_facing_is_right_handed() {
        let cross = |one: Direction, other: Direction| one.cross(other);
        assert_eq!(
            cross(Direction::plus(X), Direction::plus(Y)),
            Some(Direction::plus(Z))
        );
        assert_eq!(
            cross(Direction::plus(Y), Direction::plus(Z)),
            Some(Direction::plus(X))
        );
        assert_eq!(
            cross(Direction::plus(Z), Direction::plus(X)),
            Some(Direction::plus(Y))
        );
        assert_eq!(
            cross(Direction::plus(Y), Direction::plus(X)),
            Some(Direction::minus(Z))
        );
        assert_eq!(
            cross(Direction::minus(X), Direction::plus(Y)),
            Some(Direction::minus(Z))
        );
        assert_eq!(cross(Direction::plus(X), Direction::minus(X)), None);
        for square in Square::all() {
            assert_eq!(
                square.direction_of(X).cross(square.direction_of(Y)),
                Some(square.direction_of(Z))
            );
        }
        assert_eq!(Square::new(Direction::plus(X), Direction::plus(X)), None);
    }

    /// A quarter turn about Z sends the step (1, 2, 3) to (-2, 1, 3): the
    /// part's X now runs along the world's Y, and its Y against the world's
    /// X.
    #[test]
    fn a_facing_turns_a_step_exactly_and_back() {
        let quarter = Square::IDENTITY.turned(Z, 1);
        let step = Point3::from_nm(1, 2, 3);
        assert_eq!(quarter.apply(step), Point3::from_nm(-2, 1, 3));
        // About X: (x, y, z) goes to (x, -z, y).
        assert_eq!(
            Square::IDENTITY.turned(X, 1).apply(step),
            Point3::from_nm(1, -3, 2)
        );
        // About Y: (x, y, z) goes to (z, y, -x).
        assert_eq!(
            Square::IDENTITY.turned(Y, 1).apply(step),
            Point3::from_nm(3, 2, -1)
        );
        for square in Square::all() {
            assert_eq!(square.unapply(square.apply(step)), step);
        }
        // The one value with no opposite does not panic.
        let lowest = Point3::from_nm(i64::MIN, 0, 0);
        assert_eq!(
            Square::IDENTITY.turned(Z, 2).apply(lowest),
            Point3::from_nm(i64::MAX, 0, 0)
        );
    }

    /// 270 is three quarters round, the same as one quarter back. 190 is
    /// 170 the other way. Half a turn is written as 180, not -180.
    #[test]
    fn whole_turns_are_taken_off_an_angle() {
        assert_eq!(degrees(270), degrees(-90));
        assert_eq!(degrees(360), Angle::ZERO);
        assert_eq!(degrees(190).microdegrees(), -170_000_000);
        assert_eq!(degrees(-180).microdegrees(), 180_000_000);
        assert_eq!(degrees(720 + 45).microdegrees(), 45_000_000);
        assert_eq!(degrees(170).plus(degrees(20)), degrees(-170));
        assert_eq!(degrees(30).reversed(), degrees(-30));
        assert_eq!(degrees(180).reversed(), degrees(180));
        assert_eq!(degrees(90).times(3), degrees(-90));
        assert_eq!(Angle::from_microdegrees(22_500_000).times(4), degrees(90));
    }

    #[test]
    fn only_whole_quarters_count_as_quarter_turns() {
        assert_eq!(degrees(0).quarter_turns(), Some(0));
        assert_eq!(degrees(90).quarter_turns(), Some(1));
        assert_eq!(degrees(180).quarter_turns(), Some(2));
        assert_eq!(degrees(-90).quarter_turns(), Some(-1));
        assert_eq!(degrees(45).quarter_turns(), None);
        assert_eq!(Angle::from_microdegrees(90_000_001).quarter_turns(), None);
    }

    #[test]
    fn quarter_turns_fold_into_the_square_part() {
        let turned = Orientation::default().turned(Z, degrees(90));
        assert_eq!(turned.as_square(), Some(Square::IDENTITY.turned(Z, 1)));
        let back = turned.turned(Z, degrees(-90));
        assert_eq!(back, Orientation::default());
        // No turn at all changes nothing.
        assert_eq!(
            Orientation::default().turned(X, Angle::ZERO),
            Orientation::default()
        );
    }

    /// 30 and 15 about one axis are 45. 45 and 45 are a quarter turn, which
    /// folds away. 30 and -30 are nothing.
    #[test]
    fn turns_about_one_axis_add_up() {
        let free = Orientation::default()
            .turned(Z, degrees(30))
            .turned(Z, degrees(15));
        assert_eq!(
            free.turns(),
            [Turn {
                axis: Z,
                angle: degrees(45)
            }]
        );
        assert_eq!(free.as_square(), None);
        let folded = free.turned(Z, degrees(45));
        assert_eq!(folded.as_square(), Some(Square::IDENTITY.turned(Z, 1)));
        let nothing = Orientation::default()
            .turned(X, degrees(30))
            .turned(X, degrees(-30));
        assert_eq!(nothing, Orientation::default());
    }

    /// A quarter turn about Z carries the X axis onto Y. So "30 about X,
    /// then a quarter about Z" is "a quarter about Z, then 30 about Y". Half
    /// a turn about Z carries X onto X reversed, and a turn about a reversed
    /// axis is the opposite turn: "half about Z, then -30 about X".
    /// `kerf-geom` checks the same with matrices.
    #[test]
    fn a_quarter_turn_moves_in_front_of_the_free_turns() {
        let tilted = Orientation::default().turned(X, degrees(30));
        let quarter = tilted.clone().turned(Z, degrees(90));
        assert_eq!(quarter.square(), Square::IDENTITY.turned(Z, 1));
        assert_eq!(
            quarter.turns(),
            [Turn {
                axis: Y,
                angle: degrees(30)
            }]
        );
        let half = tilted.turned(Z, degrees(180));
        assert_eq!(half.square(), Square::IDENTITY.turned(Z, 2));
        assert_eq!(
            half.turns(),
            [Turn {
                axis: X,
                angle: degrees(-30)
            }]
        );
    }

    /// Turns about different axes do not add up, and a turn about the axis
    /// of the turn before the last does not reach back past it.
    #[test]
    fn turns_about_different_axes_stay_apart() {
        let two = Orientation::default()
            .turned(X, degrees(30))
            .turned(Y, degrees(20))
            .turned(X, degrees(10));
        assert_eq!(two.turns().len(), 3);
        // Built from its own parts, an orientation comes out the same.
        assert_eq!(Orientation::new(two.square(), two.turns().to_vec()), two);
    }

    /// The origin is 10 from the pivot along X. A quarter turn about Z
    /// carries +X onto +Y, so it ends 10 along Y, and the part faces a
    /// quarter turn round. A second pivot shows the pivot is taken off and
    /// put back: (15, 5, 0) about (5, 5, 0) is (10, 0, 0) from it, which
    /// turns to (0, 10, 0), giving (5, 15, 0).
    #[test]
    fn a_placement_turns_about_a_pivot() {
        let placement = Placement::at(Point3::from_nm(10, 0, 0));
        let turned = placement.quarter_turned(Z, 1, Point3::default()).unwrap();
        assert_eq!(turned.origin, Point3::from_nm(0, 10, 0));
        assert_eq!(
            turned.orientation.as_square(),
            Some(Square::IDENTITY.turned(Z, 1))
        );
        let off_centre = Placement::at(Point3::from_nm(15, 5, 0))
            .quarter_turned(Z, 1, Point3::from_nm(5, 5, 0))
            .unwrap();
        assert_eq!(off_centre.origin, Point3::from_nm(5, 15, 0));
        // Four quarter turns about any pivot give the same placement back.
        let mut round = placement.clone();
        for _ in 0..4 {
            round = round
                .quarter_turned(X, 1, Point3::from_nm(3, -7, 11))
                .unwrap();
        }
        assert_eq!(round, placement);
        // A step too far is refused, not wrapped.
        assert_eq!(
            Placement::at(Point3::from_nm(i64::MAX, 0, 0)).moved_by(Point3::from_nm(1, 0, 0)),
            None
        );
    }

    /// One facing seen from another is what turning into the world by the
    /// first and back out by the second does to a step. A step of
    /// (1, 20, 300) tells every axis and every sign apart.
    #[test]
    fn a_facing_seen_from_another_carries_a_step_from_one_frame_to_the_other() {
        let step = Point3::from_nm(1, 20, 300);
        for this in Square::all() {
            assert_eq!(this.inverse().apply(this.apply(step)), step);
            assert_eq!(this.apply(this.inverse().apply(step)), step);
            assert_eq!(this.inverse().apply(step), this.unapply(step));
            assert_eq!(this.seen_from(this), Square::IDENTITY);
            assert_eq!(this.seen_from(Square::IDENTITY), this);
            for from in Square::all() {
                assert_eq!(
                    this.seen_from(from).apply(step),
                    from.unapply(this.apply(step))
                );
            }
        }
        assert_eq!(Square::all().len(), 24);
    }

    /// The world direction `world` seen in a mirror square to `across`: the
    /// one coordinate along `across` changes sign.
    fn reflected(world: Direction, across: Axis) -> Direction {
        if world.axis == across {
            world.reversed()
        } else {
            world
        }
    }

    /// ADR 0017, worked by hand for the facing square with the world,
    /// x = +X, y = +Y, z = +Z. The copy's axes are x' = M x, y' = M y,
    /// z' = -(M z), where M changes the sign along the axis the mirror is
    /// square to.
    ///
    /// - Across X: M x = -X, so x' = -X; y' = +Y; M z = +Z, so z' = -Z. A
    ///   half turn about Y, which sends +X to -X and +Z to -Z.
    /// - Across Y: x' = +X; M y = -Y, so y' = -Y; z' = -Z. A half turn
    ///   about X, which sends +Y to -Y and +Z to -Z.
    /// - Across Z: x' = +X; y' = +Y; M z = -Z, so z' = -(-Z) = +Z. The same
    ///   facing: the copy stands the same way, on the image of the top end.
    ///
    /// And for a quarter turn about Z, x = +Y, y = -X, z = +Z, across X:
    /// x' = M(+Y) = +Y; y' = M(-X) = +X; z' = -(M(+Z)) = -Z. Checked as a
    /// turn: x' cross y' = Y cross X = -Z = z'. That is a half turn about Y
    /// (x = -X, y = +Y, z = -Z) followed by a quarter turn about Z the
    /// other way, which sends -X to +Y, +Y to +X and leaves -Z.
    ///
    /// And for the part lying on its back, a quarter turn about X: x = +X,
    /// y = +Z, z = -Y. Across Y: x' = +X; y' = M(+Z) = +Z; z' = -(M(-Y)) =
    /// -(+Y) = -Y. The same facing: its length runs along the mirror's
    /// axis, and turning it over and seeing it in the mirror undo each
    /// other.
    #[test]
    fn a_mirrored_facing_is_worked_out_by_hand() {
        let identity = Square::IDENTITY;
        assert_eq!(identity.mirrored(X), identity.turned(Y, 2));
        assert_eq!(identity.mirrored(Y), identity.turned(X, 2));
        assert_eq!(identity.mirrored(Z), identity);
        assert_eq!(
            identity.mirrored(X),
            Square::new(Direction::minus(X), Direction::plus(Y)).unwrap()
        );
        assert_eq!(
            identity.mirrored(Y),
            Square::new(Direction::plus(X), Direction::minus(Y)).unwrap()
        );

        let quarter = identity.turned(Z, 1);
        assert_eq!(quarter.mirrored(X), identity.turned(Y, 2).turned(Z, -1));
        assert_eq!(
            quarter.mirrored(X),
            Square::new(Direction::plus(Y), Direction::plus(X)).unwrap()
        );
        assert_eq!(quarter.mirrored(X).direction_of(Z), Direction::minus(Z));

        let lying = identity.turned(X, 1);
        let image = lying.mirrored(Y);
        assert_eq!(image, lying);
        assert_eq!(image.direction_of(X), Direction::plus(X));
        assert_eq!(image.direction_of(Y), Direction::plus(Z));
        assert_eq!(image.direction_of(Z), Direction::minus(Y));
    }

    /// For all 24 facings and all three mirrors: the result is one of the
    /// 24 (a turn, its Z being its X crossed with its Y, never a mirror
    /// image), and the mirror of the mirror is the facing back. Each face of
    /// the copy, named through `Face::mirrored`, looks in the mirror image
    /// of the direction the original's face looks in.
    #[test]
    fn every_mirrored_facing_is_a_facing_and_mirrors_back() {
        let all: HashSet<Square> = Square::all().into_iter().collect();
        for square in Square::all() {
            for across in Axis::ALL {
                let image = square.mirrored(across);
                assert!(all.contains(&image), "{square:?} across {across:?}");
                assert_eq!(
                    image.direction_of(X).cross(image.direction_of(Y)),
                    Some(image.direction_of(Z)),
                    "{square:?} across {across:?}"
                );
                assert_eq!(image.mirrored(across), square);
                for face in Face::ALL {
                    assert_eq!(
                        image.facing(face.mirrored()),
                        reflected(square.facing(face), across),
                        "{face} of {square:?} across {across:?}"
                    );
                }
            }
        }
    }

    /// A turn about the axis the mirror is square to keeps its angle; a turn
    /// about either other axis has it negated (ADR 0017).
    ///
    /// - 30 about Z, across Z: still 30 about Z, on the identity, which is
    ///   its own image across Z.
    /// - 30 about Z, across X: -30 about Z, on a half turn about Y.
    /// - 30 about X then 20 about Y, across Y: -30 about X, then 20 about Y,
    ///   in that order, on a half turn about X.
    #[test]
    fn a_mirrored_orientation_keeps_or_negates_each_free_turn() {
        let turn = |axis, angle| Turn {
            axis,
            angle: degrees(angle),
        };
        let thirty = Orientation::default().turned(Z, degrees(30));
        let across_z = thirty.mirrored(Z);
        assert_eq!(across_z.square(), Square::IDENTITY);
        assert_eq!(across_z.turns(), [turn(Z, 30)]);
        let across_x = thirty.mirrored(X);
        assert_eq!(across_x.square(), Square::IDENTITY.turned(Y, 2));
        assert_eq!(across_x.turns(), [turn(Z, -30)]);

        let two = Orientation::default()
            .turned(X, degrees(30))
            .turned(Y, degrees(20));
        let across_y = two.mirrored(Y);
        assert_eq!(across_y.square(), Square::IDENTITY.turned(X, 2));
        assert_eq!(across_y.turns(), [turn(X, -30), turn(Y, 20)]);

        // On a facing that is not the identity, and with three turns.
        let lying = Orientation::from_square(Square::IDENTITY.turned(X, 1))
            .turned(Z, degrees(45))
            .turned(X, degrees(-10))
            .turned(Z, degrees(7));
        let image = lying.mirrored(X);
        assert_eq!(image.square(), Square::IDENTITY.turned(X, 1).mirrored(X));
        assert_eq!(image.turns(), [turn(Z, -45), turn(X, -10), turn(Z, -7)]);

        for orientation in [thirty, two, lying, Orientation::default()] {
            for across in Axis::ALL {
                assert_eq!(
                    orientation.mirrored(across).mirrored(across),
                    orientation,
                    "{orientation:?} across {across:?}"
                );
            }
        }
    }

    fn mm(millimetres: i64) -> Length {
        Length::from_nm(millimetres * Length::NM_PER_MM)
    }

    fn at_mm(x: i64, y: i64, z: i64) -> Point3 {
        Point3::new(mm(x), mm(y), mm(z))
    }

    /// The top end is the origin plus the length along the part's own Z.
    ///
    /// - Standing square at (10, 20, 30) mm, 600 mm long: (10, 20, 630).
    /// - Lying on its back, a quarter turn about X, its Z along -Y:
    ///   (10, 20 - 600, 30) = (10, -580, 30).
    /// - Upside down, a half turn about X, its Z along -Z: (10, 20, -570).
    /// - At a free angle the top end is not on the grid: none here.
    /// - A length that would carry it past 64 bits: none.
    #[test]
    fn the_top_end_is_the_length_along_the_parts_own_z() {
        let standing = Placement::at(at_mm(10, 20, 30));
        assert_eq!(standing.top_end(mm(600)), Some(at_mm(10, 20, 630)));
        let lying = Placement {
            origin: at_mm(10, 20, 30),
            orientation: Orientation::from_square(Square::IDENTITY.turned(X, 1)),
        };
        assert_eq!(lying.top_end(mm(600)), Some(at_mm(10, -580, 30)));
        let upside_down = Placement {
            origin: at_mm(10, 20, 30),
            orientation: Orientation::from_square(Square::IDENTITY.turned(X, 2)),
        };
        assert_eq!(upside_down.top_end(mm(600)), Some(at_mm(10, 20, -570)));
        let tilted = Placement {
            origin: at_mm(10, 20, 30),
            orientation: Orientation::default().turned(Y, degrees(15)),
        };
        assert_eq!(tilted.top_end(mm(600)), None);
        assert_eq!(
            Placement::at(Point3::from_nm(0, 0, i64::MAX)).top_end(Length::from_nm(1)),
            None
        );
    }

    /// The copy's origin is the image of the original's top end: its
    /// coordinate along the mirror's axis becomes 2 * at - it.
    ///
    /// A part standing square at (10, 20, 30) mm, 600 mm long, has its top
    /// end at (10, 20, 630).
    ///
    /// - Across Z at 1000 mm: 2 * 1000 - 630 = 1370, so the copy stands at
    ///   (10, 20, 1370), facing as before, and runs up to 1970: the image of
    ///   the original's 30 to 630, which is 1970 down to 1370.
    /// - Across X at 100 mm: 2 * 100 - 10 = 190, so (190, 20, 630), on a
    ///   half turn about Y: its Z runs down from 630 to 30, as the
    ///   original's does up.
    /// - Across Y at -5 mm: 2 * -5 - 20 = -30, so (10, -30, 630), on a half
    ///   turn about X.
    ///
    /// Lying on its back, its top end at (10, -580, 30), across Y at -5 mm:
    /// 2 * -5 - (-580) = 570, so (10, 570, 30), facing as before (its Z
    /// along -Y), and running from 570 down to -30: the image of the
    /// original's 20 down to -580, which is -30 up to 570.
    #[test]
    fn a_mirrored_placement_stands_on_the_image_of_the_top_end() {
        let standing = Placement::at(at_mm(10, 20, 30));
        let top = standing.top_end(mm(600)).unwrap();
        let across_z = standing.mirrored(Z, mm(1000), top).unwrap();
        assert_eq!(across_z, Placement::at(at_mm(10, 20, 1370)));
        assert_eq!(across_z.top_end(mm(600)), Some(at_mm(10, 20, 1970)));
        let across_x = standing.mirrored(X, mm(100), top).unwrap();
        assert_eq!(across_x.origin, at_mm(190, 20, 630));
        assert_eq!(
            across_x.orientation.as_square(),
            Some(Square::IDENTITY.turned(Y, 2))
        );
        assert_eq!(across_x.top_end(mm(600)), Some(at_mm(190, 20, 30)));
        let across_y = standing.mirrored(Y, mm(-5), top).unwrap();
        assert_eq!(across_y.origin, at_mm(10, -30, 630));
        assert_eq!(
            across_y.orientation.as_square(),
            Some(Square::IDENTITY.turned(X, 2))
        );

        let lying = Placement {
            origin: at_mm(10, 20, 30),
            orientation: Orientation::from_square(Square::IDENTITY.turned(X, 1)),
        };
        let image = lying
            .mirrored(Y, mm(-5), lying.top_end(mm(600)).unwrap())
            .unwrap();
        assert_eq!(image.origin, at_mm(10, 570, 30));
        assert_eq!(image.orientation, lying.orientation);
        assert_eq!(image.top_end(mm(600)), Some(at_mm(10, -30, 30)));

        // Twice in the same mirror is the placement back.
        for placement in [standing, lying] {
            for across in Axis::ALL {
                let length = mm(600);
                let once = placement
                    .mirrored(across, mm(-7), placement.top_end(length).unwrap())
                    .unwrap();
                let twice = once.mirrored(across, mm(-7), once.top_end(length).unwrap());
                assert_eq!(twice, Some(placement.clone()), "{across:?}");
            }
        }

        // At a free angle the orientation is mirrored as its rule says, and
        // the origin comes from the top end it is given.
        let tilted = Placement {
            origin: at_mm(10, 20, 30),
            orientation: Orientation::default().turned(Y, degrees(15)),
        };
        let image = tilted.mirrored(X, mm(100), at_mm(11, 22, 33)).unwrap();
        assert_eq!(image.origin, at_mm(189, 22, 33));
        assert_eq!(image.orientation, tilted.orientation.mirrored(X));
    }

    /// The origin must stay within the reach of a document, 2^39 nm. A top
    /// end at 0 across a mirror at 2^38 nm gives a copy at exactly 2^39: in
    /// reach. One nanometre further out the mirror puts it at 2^39 + 2:
    /// out. A mirror at the largest length there is would need
    /// 2 * (2^63 - 1), which 64 bits do not hold, and a top end out of reach
    /// across the mirror stays out of reach.
    #[test]
    fn a_mirrored_placement_out_of_reach_is_refused() {
        let reach = MAX_REACH.nm();
        let origin = Placement::default();
        let zero = Point3::default();
        assert_eq!(
            origin
                .mirrored(X, Length::from_nm(reach / 2), zero)
                .map(|image| image.origin),
            Some(Point3::from_nm(reach, 0, 0))
        );
        assert_eq!(
            origin.mirrored(X, Length::from_nm(reach / 2 + 1), zero),
            None
        );
        assert_eq!(
            origin.mirrored(Y, Length::from_nm(-reach / 2 - 1), zero),
            None
        );
        assert_eq!(origin.mirrored(Z, Length::from_nm(i64::MAX), zero), None);
        assert_eq!(
            origin.mirrored(Z, Length::ZERO, Point3::from_nm(0, 0, i64::MIN)),
            None
        );
        assert_eq!(
            origin.mirrored(Z, Length::ZERO, Point3::from_nm(reach + 1, 0, 0)),
            None
        );
    }

    /// A part turned a quarter about the world Z has its own +X along the
    /// world +Y. Its right side looks along +Y, and the side of it that
    /// looks along the world +X is the one at its own -Y: its back.
    #[test]
    fn a_face_looks_where_its_part_is_turned_to() {
        let turned = Square::IDENTITY.turned(Z, 1);
        assert_eq!(turned.facing(Face::Right), Direction::plus(Y));
        assert_eq!(turned.facing(Face::Top), Direction::plus(Z));
        assert_eq!(turned.face_towards(Direction::plus(X)), Face::Back);
        assert_eq!(turned.face_towards(Direction::minus(Y)), Face::Left);
        assert_eq!(turned.carry(Direction::minus(X)), Direction::minus(Y));
        assert_eq!(Direction::plus(X).reversed(), Direction::minus(X));
        for square in Square::all() {
            let mut seen = HashSet::new();
            for face in Face::ALL {
                assert_eq!(square.face_towards(square.facing(face)), face);
                assert_eq!(
                    square.carry_back(square.carry(face.outward())),
                    face.outward()
                );
                seen.insert(square.facing(face));
            }
            assert_eq!(seen.len(), 6);
        }
    }
}
