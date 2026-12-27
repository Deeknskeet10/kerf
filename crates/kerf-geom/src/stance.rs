// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One frame as it stands in another, and a solid carried from one to the
//! other, exactly.
//!
//! A joint works out a tenon in the frame of the part that gets it, and
//! the mortise is the same box in the frame of the other part
//! (`docs/adr/0013-what-a-joint-does-to-a-part.md`). Two parts that can be
//! joined stand square to each other, so the step from one frame to the
//! other is one of the 24 square facings and a move in whole nanometres.
//! Nothing here is a float: a box stays a box with its corners on the
//! grid, and a prism's axis and outline follow the turn.

use kerf_core::{Axis, Direction, Length, Placement, Point3, Square};

use crate::{Cuboid, Extent, Prism, Solid, SolidError};

/// How one frame stands in another: turned square, then moved.
///
/// A point `p` of this frame is at `facing.apply(p) + origin` in the other
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Stance {
    /// The directions of this frame's axes in the other frame.
    pub facing: Square,
    /// Where this frame's origin is in the other frame.
    pub origin: Point3,
}

impl Stance {
    /// A frame that stands in the other exactly as the other does: nothing
    /// turned and nothing moved.
    pub const SAME: Self = Self {
        facing: Square::IDENTITY,
        origin: Point3::from_nm(0, 0, 0),
    };

    /// How a part's own frame stands in the world. `None` for a part at a
    /// free angle, which stands square to nothing.
    #[must_use]
    pub fn of(placement: &Placement) -> Option<Self> {
        Some(Self {
            facing: placement.orientation.as_square()?,
            origin: placement.origin,
        })
    }

    /// Where a point of this frame is in the other one. `None` if a
    /// distance does not fit in 64 bits of nanometres.
    #[must_use]
    pub fn point(self, own: Point3) -> Option<Point3> {
        self.facing.apply(own).checked_add(self.origin)
    }

    /// The direction in the other frame of a direction given in this one.
    #[must_use]
    pub const fn direction(self, own: Direction) -> Direction {
        self.facing.carry(own)
    }

    /// A box of this frame as a box of the other one. A turn can make a
    /// low corner the high one along an axis, so the two are put in order
    /// again. `None` if a distance does not fit.
    #[must_use]
    pub fn extent(self, own: Extent) -> Option<Extent> {
        let (one, other) = (self.point(own.min)?, self.point(own.max)?);
        let mut found = Extent { min: one, max: one };
        for axis in Axis::ALL {
            let (one, other) = (one.along(axis), other.along(axis));
            found.min = found.min.with(axis, one.min(other));
            found.max = found.max.with(axis, one.max(other));
        }
        Some(found)
    }

    /// How the other frame stands in this one: the step back. `None` if a
    /// distance does not fit.
    #[must_use]
    pub fn inverse(self) -> Option<Self> {
        Self::SAME.seen_from(self)
    }

    /// This frame as the frame `from` sees it, where both are given by how
    /// they stand in one third frame. `None` if a distance does not fit.
    ///
    /// For two parts this is the one in the frame of the other, with the
    /// world gone from the answer: move and turn both together, and the
    /// answer is the same to the nanometre.
    #[must_use]
    pub fn seen_from(self, from: Self) -> Option<Self> {
        Some(Self {
            facing: self.facing.seen_from(from.facing),
            origin: from.facing.unapply(self.origin.checked_sub(from.origin)?),
        })
    }

    /// This frame in the frame that `outer` stands in, where this one
    /// stands in `outer`'s. `None` if a distance does not fit.
    #[must_use]
    pub fn then(self, outer: Self) -> Option<Self> {
        let carried = |axis| outer.facing.carry(self.facing.direction_of(axis));
        Some(Self {
            // Two axes of a facing are never along one axis, and a turn
            // keeps them so: this is always a facing.
            facing: Square::new(carried(Axis::X), carried(Axis::Y))?,
            origin: outer.point(self.origin)?,
        })
    }

    /// A solid of this frame as the same solid in the other one.
    ///
    /// # Errors
    ///
    /// Returns [`SolidError::TooFar`] if a corner ends up out of reach.
    pub fn solid(self, own: &Solid) -> Result<Solid, SolidError> {
        own.moved(self.facing, self.origin)
    }
}

/// The corner `(first, second)` of an outline across `axis`, at `along`
/// that axis, as a point. The two coordinates are the axes after `axis` in
/// cyclic order, as in [`crate::outline_point`].
fn outline_corner(axis: Axis, corner: [Length; 2], along: Length) -> Point3 {
    Point3::default()
        .with(axis.next(), corner[0])
        .with(axis.next().next(), corner[1])
        .with(axis, along)
}

impl Solid {
    /// The same solid in another frame: every point `p` of it goes to
    /// `facing.apply(p) + origin`.
    ///
    /// Exact, in whole nanometres. A box stays a box. A prism's axis is
    /// the direction the turn carries it to, and its outline is turned
    /// with it; the outline still starts from the corner it started from,
    /// so moving a solid there and back gives a solid equal to the first,
    /// and so does one move in place of two that add up to it.
    ///
    /// # Errors
    ///
    /// Returns [`SolidError::TooFar`] if a corner ends up out of reach of
    /// a solid ([`crate::MAX_COORDINATE`]).
    pub fn moved(&self, facing: Square, origin: Point3) -> Result<Self, SolidError> {
        let stance = Stance { facing, origin };
        let all = |solids: &[Self]| {
            solids
                .iter()
                .map(|solid| solid.moved(facing, origin))
                .collect::<Result<Vec<Self>, SolidError>>()
        };
        match self {
            Self::Cuboid(cuboid) => {
                let placed = stance
                    .extent(Extent {
                        min: cuboid.min(),
                        max: cuboid.max(),
                    })
                    .ok_or(SolidError::TooFar)?;
                Ok(Self::Cuboid(Cuboid::new(placed.min, placed.max)?))
            }
            Self::Prism(prism) => Ok(Self::Prism(moved_prism(prism, stance)?)),
            Self::Union(solids) => Ok(Self::Union(all(solids)?)),
            Self::Difference(from, cuts) => Ok(Self::Difference(
                Box::new(from.moved(facing, origin)?),
                all(cuts)?,
            )),
            Self::Intersection(solids) => Ok(Self::Intersection(all(solids)?)),
        }
    }
}

/// `prism` as `stance` carries it into the other frame.
fn moved_prism(prism: &Prism, stance: Stance) -> Result<Prism, SolidError> {
    let towards = stance.direction(Direction::plus(prism.axis()));
    let axis = towards.axis;
    let place = |corner: [Length; 2], along: Length| {
        stance
            .point(outline_corner(prism.axis(), corner, along))
            .ok_or(SolidError::TooFar)
    };
    let mut outline = prism
        .outline()
        .iter()
        .map(|corner| {
            let placed = place(*corner, Length::ZERO)?;
            Ok([placed.along(axis.next()), placed.along(axis.next().next())])
        })
        .collect::<Result<Vec<[Length; 2]>, SolidError>>()?;
    let start = place(prism.outline()[0], prism.from())?.along(axis);
    let end = place(prism.outline()[0], prism.to())?.along(axis);
    if !towards.positive {
        // The outline is counter-clockwise seen from the end its axis
        // points to. That end now points down the new axis, so seen from
        // the new axis's positive end the corners run the other way. They
        // are listed the other way round from the same first corner.
        outline[1..].reverse();
    }
    Prism::new(axis, outline, start.min(end), start.max(end))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nm(nm: i64) -> Length {
        Length::from_nm(nm)
    }

    fn cuboid(min: [i64; 3], max: [i64; 3]) -> Solid {
        Cuboid::new(
            Point3::from_nm(min[0], min[1], min[2]),
            Point3::from_nm(max[0], max[1], max[2]),
        )
        .unwrap()
        .into()
    }

    /// A wedge with three different corners and a length, so that no turn
    /// leaves it as it was: the outline (0, 0), (40, 0), (0, 30) across Z,
    /// from Z = 5 to Z = 12.
    fn wedge() -> Prism {
        Prism::new(
            Axis::Z,
            vec![[nm(0), nm(0)], [nm(40), nm(0)], [nm(0), nm(30)]],
            nm(5),
            nm(12),
        )
        .unwrap()
    }

    /// The eight corners of a prism with three corners: six points.
    fn corners(prism: &Prism) -> Vec<Point3> {
        let mut found = Vec::new();
        for along in [prism.from(), prism.to()] {
            for corner in prism.outline() {
                found.push(outline_corner(prism.axis(), *corner, along));
            }
        }
        found
    }

    /// Twice the area of an outline, positive when it runs
    /// counter-clockwise: the sum over its sides of `x1 * y2 - x2 * y1`.
    fn twice_the_area(outline: &[[Length; 2]]) -> i64 {
        (0..outline.len())
            .map(|index| {
                let (one, next) = (outline[index], outline[(index + 1) % outline.len()]);
                one[0].nm() * next[1].nm() - next[0].nm() * one[1].nm()
            })
            .sum()
    }

    /// A quarter turn about Z sends (x, y, z) to (-y, x, z)
    /// (`kerf_core`'s test of a facing). The box from (1, 2, 3) to
    /// (10, 20, 30) so has its corners at (-2, 1, 3) and (-20, 10, 30): X
    /// runs from -20 to -2, Y from 1 to 10 and Z from 3 to 30. Moved by
    /// (100, 200, 300) that is (80, 201, 303) to (98, 210, 330).
    #[test]
    fn a_box_is_turned_and_moved_and_stays_a_box() {
        let quarter = Square::IDENTITY.turned(Axis::Z, 1);
        let moved = cuboid([1, 2, 3], [10, 20, 30])
            .moved(quarter, Point3::from_nm(100, 200, 300))
            .unwrap();
        assert_eq!(moved, cuboid([80, 201, 303], [98, 210, 330]));
    }

    /// The same step for a point, a direction and a box, and the step
    /// back. The part's +X runs along the other frame's +Y after a quarter
    /// turn about Z.
    #[test]
    fn a_stance_carries_points_directions_and_boxes() {
        let stance = Stance {
            facing: Square::IDENTITY.turned(Axis::Z, 1),
            origin: Point3::from_nm(100, 200, 300),
        };
        assert_eq!(
            stance.point(Point3::from_nm(1, 2, 3)),
            Some(Point3::from_nm(98, 201, 303))
        );
        assert_eq!(
            stance.direction(Direction::plus(Axis::X)),
            Direction::plus(Axis::Y)
        );
        assert_eq!(
            stance.extent(Extent {
                min: Point3::from_nm(1, 2, 3),
                max: Point3::from_nm(10, 20, 30),
            }),
            Some(Extent {
                min: Point3::from_nm(80, 201, 303),
                max: Point3::from_nm(98, 210, 330),
            })
        );
        let back = stance.inverse().unwrap();
        assert_eq!(
            back.point(Point3::from_nm(98, 201, 303)),
            Some(Point3::from_nm(1, 2, 3))
        );
        assert_eq!(Stance::SAME.point(Point3::from_nm(7, 8, 9)).unwrap(), {
            Point3::from_nm(7, 8, 9)
        });
        // A step too far is refused, not wrapped.
        let far = Stance {
            facing: Square::IDENTITY,
            origin: Point3::from_nm(i64::MAX, 0, 0),
        };
        assert_eq!(far.point(Point3::from_nm(1, 0, 0)), None);
        assert_eq!(
            cuboid([0, 0, 0], [1, 1, 1]).moved(far.facing, far.origin),
            Err(SolidError::TooFar)
        );
    }

    /// A part at a free angle stands square to nothing.
    #[test]
    fn only_a_part_that_stands_square_has_a_stance() {
        use kerf_core::{Angle, Orientation};
        let square = Placement {
            origin: Point3::from_nm(1, 2, 3),
            orientation: Orientation::from_square(Square::IDENTITY.turned(Axis::X, 1)),
        };
        assert_eq!(
            Stance::of(&square),
            Some(Stance {
                facing: Square::IDENTITY.turned(Axis::X, 1),
                origin: Point3::from_nm(1, 2, 3),
            })
        );
        let free = Placement {
            origin: Point3::default(),
            orientation: Orientation::default().turned(Axis::Z, Angle::from_degrees(30)),
        };
        assert_eq!(Stance::of(&free), None);
    }

    /// Every one of the 24 facings carries each corner of the wedge to
    /// where the facing sends that point, keeps the outline
    /// counter-clockwise seen from the positive end of its new axis with
    /// the same area (40 x 30 = 1,200 is twice the triangle's 600), and
    /// keeps the length of 7.
    #[test]
    fn a_prism_follows_every_turn() {
        let origin = Point3::from_nm(1_000, -2_000, 3_000);
        let wedge = wedge();
        for facing in Square::all() {
            let Solid::Prism(moved) = Solid::from(wedge.clone()).moved(facing, origin).unwrap()
            else {
                panic!("a prism stays a prism");
            };
            assert_eq!(
                Direction::plus(moved.axis()).axis,
                facing.direction_of(Axis::Z).axis
            );
            assert_eq!(moved.to().nm() - moved.from().nm(), 7, "{facing:?}");
            assert_eq!(twice_the_area(moved.outline()), 1_200, "{facing:?}");

            let mut expected: Vec<Point3> = corners(&wedge)
                .into_iter()
                .map(|corner| facing.apply(corner).checked_add(origin).unwrap())
                .collect();
            let mut found = corners(&moved);
            let key = |point: &Point3| (point.x, point.y, point.z);
            expected.sort_by_key(key);
            found.sort_by_key(key);
            assert_eq!(found, expected, "{facing:?}");

            // The outline starts from the corner it started from.
            let first = facing
                .apply(outline_corner(Axis::Z, wedge.outline()[0], nm(0)))
                .checked_add(origin)
                .unwrap();
            assert_eq!(
                [
                    first.along(moved.axis().next()),
                    first.along(moved.axis().next().next())
                ],
                moved.outline()[0],
                "{facing:?}"
            );
        }
    }

    /// Half a turn about X sends (x, y, z) to (x, -y, -z). The wedge's
    /// axis then points down Z: it runs from -12 to -5, and its outline
    /// (0, 0), (40, 0), (0, -30) would be clockwise seen from above, so
    /// it is listed the other way round from the same first corner.
    #[test]
    fn a_prism_turned_upside_down_lists_its_outline_the_other_way() {
        let upside_down = Square::IDENTITY.turned(Axis::X, 2);
        let moved = Solid::from(wedge())
            .moved(upside_down, Point3::default())
            .unwrap();
        let expected = Prism::new(
            Axis::Z,
            vec![[nm(0), nm(0)], [nm(0), nm(-30)], [nm(40), nm(0)]],
            nm(-12),
            nm(-5),
        )
        .unwrap();
        assert_eq!(expected.outline()[1], [nm(0), nm(-30)]);
        assert_eq!(moved, Solid::Prism(expected));
    }

    /// A tree of every shape, moved by one stance and then by a second,
    /// is the tree moved once by the two together; moved there and back
    /// it is the tree it was. Tried for all 24 x 24 pairs of facings.
    #[test]
    fn two_moves_are_one_move_and_a_move_can_be_undone() {
        let tree = Solid::Difference(
            Box::new(Solid::Union(vec![
                cuboid([-3, -5, 0], [4, 6, 70]),
                wedge().into(),
            ])),
            vec![
                Solid::Intersection(vec![cuboid([0, 0, 0], [2, 2, 2]), wedge().into()]),
                Solid::Union(vec![]),
            ],
        );
        for first in Square::all() {
            let one = Stance {
                facing: first,
                origin: Point3::from_nm(11, -7, 5),
            };
            let once = one.solid(&tree).unwrap();
            assert_eq!(one.inverse().unwrap().solid(&once).unwrap(), tree);
            for second in Square::all() {
                let two = Stance {
                    facing: second,
                    origin: Point3::from_nm(-100, 3, 41),
                };
                let both = one.then(two).unwrap();
                assert_eq!(two.solid(&once).unwrap(), both.solid(&tree).unwrap());
                // And one frame seen from the other undoes the other.
                let between = one.seen_from(two).unwrap();
                assert_eq!(between.then(two).unwrap(), one);
            }
        }
        assert_eq!(Stance::SAME.solid(&tree).unwrap(), tree);
    }
}
