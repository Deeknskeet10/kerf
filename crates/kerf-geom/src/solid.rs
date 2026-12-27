// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Solids as a tree of simple shapes on the nanometre grid.
//!
//! A finished part is kept as this tree, never as a mesh: the stock, and the
//! shapes its joints add or remove. Display meshes come from a boolean
//! kernel, and the STEP exporter rebuilds true flat faces from the same tree
//! (SPEC section 5, "Meshes are not exact surfaces").
//!
//! There are two shapes, and both are exact:
//!
//! - a [`Cuboid`], an axis-aligned box, which covers every square cut;
//! - a [`Prism`], a convex outline pushed along one axis, which covers a
//!   45 degree miter or a dovetail slope with whole-nanometre corners.
//!
//! A shape at a free angle is not here yet. It is added when a joint first
//! needs one (`docs/adr/0001-frames-and-the-grid.md`).

use kerf_core::frame::centred_span;
use kerf_core::{Axis, Length, Point3};

/// The largest distance from the origin a corner may have, in nanometres:
/// 2^40, about 1.1 km. [`crate::MAX_COORDINATE_MM`] is the same distance as
/// the float a kernel is handed.
///
/// A kernel is handed millimetres as floats, and two corners a nanometre
/// apart must stay two different floats there. At this limit one float step
/// is 2^-32 mm, about 2.3e-10 mm, more than four thousand steps to the
/// nanometre. Beyond 2^33 mm, about 8,600 km, a step is longer than a
/// nanometre and two neighbouring corners become one; the limit is far
/// short of that. Up to here a float also holds every whole number of
/// nanometres exactly, so the conversion to millimetres rounds only once.
///
/// That is what a float tells apart, and a kernel tells apart less. The
/// default kernel works to about 1e-12 of the largest coordinate in an
/// operation, which at this limit is 1.1e-6 mm: one nanometre. So at the
/// limit a cut one nanometre deep can be lost with no error, and was when
/// the review of milestone 0 tried it; [`crate::MAX_COORDINATE_MM`] has
/// what was measured. The kernels are tested out to 10 m from the origin,
/// not out to this limit.
///
/// The limit holds each coordinate of a shape. A part is placed by a move
/// when it is evaluated, and a move can put a corner further out than
/// this: see [`crate::MAX_COORDINATE_MM`].
pub const MAX_COORDINATE: i64 = 1 << 40;

/// Why a shape cannot be built.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SolidError {
    /// A box with no size, or a negative one, along an axis.
    #[error("a box needs a size above zero along {axis:?}")]
    EmptyBox {
        /// The first axis along which the box has no size.
        axis: Axis,
    },
    /// An outline with fewer than three corners.
    #[error("an outline needs at least three corners, and this one has {corners}")]
    TooFewCorners {
        /// How many corners were given.
        corners: usize,
    },
    /// An outline that turns both ways, crosses itself, or has three corners
    /// in a line.
    #[error("an outline must be convex, with no three corners in a line")]
    NotConvex,
    /// A prism that ends at or before where it starts.
    #[error("a prism needs a length above zero")]
    EmptyPrism,
    /// A corner further than [`MAX_COORDINATE`] from the origin.
    #[error("a corner is more than 2^40 nm from the origin")]
    TooFar,
}

fn within_reach(lengths: impl IntoIterator<Item = Length>) -> Result<(), SolidError> {
    if lengths
        .into_iter()
        .all(|length| (-MAX_COORDINATE..=MAX_COORDINATE).contains(&length.nm()))
    {
        Ok(())
    } else {
        Err(SolidError::TooFar)
    }
}

/// An axis-aligned box between two opposite corners.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cuboid {
    min: Point3,
    max: Point3,
}

impl Cuboid {
    /// The box from `min`, its corner with the lowest X, Y and Z, to `max`.
    ///
    /// # Errors
    ///
    /// Returns an error if the box has no size along an axis, or a corner is
    /// out of reach.
    pub fn new(min: Point3, max: Point3) -> Result<Self, SolidError> {
        within_reach([min.x, min.y, min.z, max.x, max.y, max.z])?;
        for axis in [Axis::X, Axis::Y, Axis::Z] {
            if max.along(axis) <= min.along(axis) {
                return Err(SolidError::EmptyBox { axis });
            }
        }
        Ok(Self { min, max })
    }

    /// The corner with the lowest X, Y and Z.
    #[must_use]
    pub const fn min(&self) -> Point3 {
        self.min
    }

    /// The corner with the highest X, Y and Z.
    #[must_use]
    pub const fn max(&self) -> Point3 {
        self.max
    }
}

/// A convex outline pushed along one axis.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Prism {
    axis: Axis,
    outline: Vec<[Length; 2]>,
    from: Length,
    to: Length,
}

/// Which way two steps turn: positive for left, negative for right, zero for
/// straight on. In 128 bits, because the product of two differences of
/// 54-bit numbers does not fit in 64.
fn turn(a: [Length; 2], b: [Length; 2], c: [Length; 2]) -> i128 {
    let step = |from: [Length; 2], to: [Length; 2]| {
        (
            i128::from(to[0].nm()) - i128::from(from[0].nm()),
            i128::from(to[1].nm()) - i128::from(from[1].nm()),
        )
    };
    let (first, second) = (step(a, b), step(b, c));
    first.0 * second.1 - first.1 * second.0
}

/// How often a cycle of numbers changes sign, leaving zeros out.
fn sign_changes(values: impl Iterator<Item = i128>) -> usize {
    let signs: Vec<i128> = values.map(i128::signum).filter(|sign| *sign != 0).collect();
    (0..signs.len())
        .filter(|index| signs[*index] != signs[(index + 1) % signs.len()])
        .count()
}

impl Prism {
    /// The prism with the given `outline`, pushed along `axis` from `from` to
    /// `to`.
    ///
    /// The outline lies in the plane across `axis`. Its two coordinates are
    /// the other two axes in cyclic order (X and Y for Z, Y and Z for X, Z
    /// and X for Y); see [`crate::outline_point`]. The corners go around the
    /// outline in order, either way round, and are stored counter-clockwise
    /// seen from the positive end of `axis`.
    ///
    /// That gives an outline one direction, not one form: the corner the
    /// list starts from is kept as given. The same shape written from
    /// another corner is stored differently and does not compare equal.
    ///
    /// Whether the outline is convex is judged here exactly, in whole
    /// nanometres. A kernel is handed floats, and [`crate::check_tree`]
    /// judges the outline again as the kernel will see it, with products
    /// that are rounded. An outline that is convex here by less than that
    /// rounding is accepted here and refused there as
    /// [`crate::KernelError::InvalidTree`]: an error, never a panic. It
    /// takes a sliver to do it, such as a triangle of half a square
    /// nanometre with sides a kilometre long.
    ///
    /// # Errors
    ///
    /// Returns an error if the outline has fewer than three corners, is not
    /// convex, has three corners in a line, if `to` is not above `from`, or
    /// if a corner is out of reach.
    pub fn new(
        axis: Axis,
        mut outline: Vec<[Length; 2]>,
        from: Length,
        to: Length,
    ) -> Result<Self, SolidError> {
        within_reach(outline.iter().flatten().copied().chain([from, to]))?;
        let corners = outline.len();
        if corners < 3 {
            return Err(SolidError::TooFewCorners { corners });
        }
        if to <= from {
            return Err(SolidError::EmptyPrism);
        }

        let corner = |index: usize| outline[index % corners];
        let turns: Vec<i128> = (0..corners)
            .map(|index| turn(corner(index), corner(index + 1), corner(index + 2)))
            .collect();
        let all_left = turns.iter().all(|value| *value > 0);
        let all_right = turns.iter().all(|value| *value < 0);
        // Turning one way at every corner is not enough: a five-pointed star
        // drawn in one stroke does that too, and goes around twice. An
        // outline that goes around once heads back exactly twice along each
        // axis.
        let step_along = |coordinate: usize| {
            (0..corners).map(move |index| {
                i128::from(corner(index + 1)[coordinate].nm())
                    - i128::from(corner(index)[coordinate].nm())
            })
        };
        let once_around = sign_changes(step_along(0)) == 2 && sign_changes(step_along(1)) == 2;
        if !(all_left || all_right) || !once_around {
            return Err(SolidError::NotConvex);
        }
        if all_right {
            outline.reverse();
        }
        Ok(Self {
            axis,
            outline,
            from,
            to,
        })
    }

    /// The axis the outline is pushed along.
    #[must_use]
    pub const fn axis(&self) -> Axis {
        self.axis
    }

    /// The corners of the outline, counter-clockwise seen from the positive
    /// end of the axis.
    #[must_use]
    pub fn outline(&self) -> &[[Length; 2]] {
        &self.outline
    }

    /// Where the prism starts along its axis.
    #[must_use]
    pub const fn from(&self) -> Length {
        self.from
    }

    /// Where the prism ends along its axis.
    #[must_use]
    pub const fn to(&self) -> Length {
        self.to
    }
}

/// A solid: a simple shape, or solids combined.
///
/// A tree is built by Kerf's own code from a part and its joints. It is a
/// few levels deep, and it is never read from a file. Nothing here limits
/// how deep one may be nested, and copying, comparing and dropping a tree
/// all go down it by recursion, as [`Solid::to_mm`] does. The limit on
/// depth, [`crate::MAX_DEPTH`], is enforced where a tree is evaluated
/// ([`crate::check_tree`]), which is after `to_mm` has gone down it.
///
/// So a tree from 129 levels up to about a thousand gets the typed error,
/// and a deeper one ends the process with a stack that has run out, before
/// anything can refuse it. Measured in the review of milestone 0, in a
/// debug build on a thread with a 2 MiB stack, nested through a member of
/// a list: `to_mm` and a copy get through 1,000 levels and not 2,000,
/// comparing gets through 4,000 and not 8,000, and dropping through 8,000
/// and not 16,000. Nested through the stock of a difference, `to_mm`, a
/// copy and dropping get two to four times as far. Code that builds a tree
/// keeps it shallow: the cuts of a part go in one list, not each inside
/// the one before.
///
/// A solid can be hashed, so that a mesh worked out from one can be kept
/// under it: equal solids have equal meshes
/// (`docs/adr/0013-what-a-joint-does-to-a-part.md`). Equal here means
/// built the same way, not filling the same space: the same cuts listed
/// in another order are another solid.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Solid {
    /// An axis-aligned box.
    Cuboid(Cuboid),
    /// A convex outline pushed along one axis.
    Prism(Prism),
    /// Everything that is in any of these. An empty list is an empty solid.
    Union(Vec<Self>),
    /// The first solid with all the others removed.
    Difference(Box<Self>, Vec<Self>),
    /// What is in all of these. An empty list cannot be evaluated.
    Intersection(Vec<Self>),
}

impl From<Cuboid> for Solid {
    fn from(cuboid: Cuboid) -> Self {
        Self::Cuboid(cuboid)
    }
}

impl From<Prism> for Solid {
    fn from(prism: Prism) -> Self {
        Self::Prism(prism)
    }
}

/// The box of an unjoined part in its own frame.
///
/// The frame is the one in `docs/adr/0001-frames-and-the-grid.md`: the origin
/// is at the centre of the bottom end, the width is centred on X, the
/// thickness is centred on Y, and the length runs from zero up Z. The faces
/// follow the grid rule of [`centred_span`].
///
/// # Errors
///
/// Returns an error if a size is zero or negative, or out of reach.
pub fn stock_blank(width: Length, thickness: Length, length: Length) -> Result<Cuboid, SolidError> {
    within_reach([width, thickness, length])?;
    let (left, right) = centred_span(width);
    let (back, front) = centred_span(thickness);
    Cuboid::new(
        Point3::new(left, back, Length::ZERO),
        Point3::new(right, front, length),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outline(corners: &[[i64; 2]]) -> Vec<[Length; 2]> {
        corners
            .iter()
            .map(|[first, second]| [Length::from_nm(*first), Length::from_nm(*second)])
            .collect()
    }

    fn prism(corners: &[[i64; 2]]) -> Result<Prism, SolidError> {
        Prism::new(Axis::Z, outline(corners), Length::ZERO, Length::from_nm(10))
    }

    #[test]
    fn a_box_needs_a_size_along_every_axis() {
        let origin = Point3::from_nm(0, 0, 0);
        assert!(Cuboid::new(origin, Point3::from_nm(1, 1, 1)).is_ok());
        assert_eq!(
            Cuboid::new(origin, Point3::from_nm(0, 1, 1)),
            Err(SolidError::EmptyBox { axis: Axis::X })
        );
        assert_eq!(
            Cuboid::new(origin, Point3::from_nm(1, -1, 1)),
            Err(SolidError::EmptyBox { axis: Axis::Y })
        );
        assert_eq!(
            Cuboid::new(origin, Point3::from_nm(1, 1, 0)),
            Err(SolidError::EmptyBox { axis: Axis::Z })
        );
    }

    #[test]
    fn a_corner_out_of_reach_is_refused() {
        let origin = Point3::from_nm(0, 0, 0);
        assert!(Cuboid::new(origin, Point3::from_nm(MAX_COORDINATE, 1, 1)).is_ok());
        assert_eq!(
            Cuboid::new(origin, Point3::from_nm(MAX_COORDINATE + 1, 1, 1)),
            Err(SolidError::TooFar)
        );
        assert_eq!(
            prism(&[[0, 0], [i64::MAX, 0], [0, i64::MIN]]),
            Err(SolidError::TooFar)
        );
    }

    /// Each of a box's six coordinates is held to the reach, 2^40 nm either
    /// way: at the reach the box is taken, and one nanometre past it is
    /// refused. The box runs from -1 to 1 along the other two axes, so it
    /// has a size along all three and only the reach can refuse it.
    #[test]
    fn each_coordinate_of_a_box_is_held_to_the_reach() {
        let far = MAX_COORDINATE;
        let corners = |which: usize, value: i64| {
            let mut all = [-1, -1, -1, 1, 1, 1];
            all[which] = value;
            Cuboid::new(
                Point3::from_nm(all[0], all[1], all[2]),
                Point3::from_nm(all[3], all[4], all[5]),
            )
        };
        // The three low coordinates, then the three high ones.
        for which in 0..3 {
            assert!(corners(which, -far).is_ok(), "coordinate {which}");
            assert_eq!(
                corners(which, -far - 1),
                Err(SolidError::TooFar),
                "coordinate {which}"
            );
        }
        for which in 3..6 {
            assert!(corners(which, far).is_ok(), "coordinate {which}");
            assert_eq!(
                corners(which, far + 1),
                Err(SolidError::TooFar),
                "coordinate {which}"
            );
        }
    }

    /// Where a prism starts and ends is held to the reach as its outline
    /// is: at the reach it is taken, and one nanometre past it is refused.
    /// The start is below the end each time, so only the reach can refuse
    /// it.
    #[test]
    fn the_two_ends_of_a_prism_are_held_to_the_reach() {
        let nm = Length::from_nm;
        let far = MAX_COORDINATE;
        let triangle = || outline(&[[0, 0], [4, 0], [0, 3]]);
        assert!(Prism::new(Axis::Z, triangle(), nm(-far), nm(far)).is_ok());
        assert_eq!(
            Prism::new(Axis::Z, triangle(), nm(-far - 1), nm(0)),
            Err(SolidError::TooFar)
        );
        assert_eq!(
            Prism::new(Axis::Z, triangle(), nm(0), nm(far + 1)),
            Err(SolidError::TooFar)
        );
    }

    #[test]
    fn a_triangle_and_a_square_are_convex() {
        assert!(prism(&[[0, 0], [4, 0], [0, 3]]).is_ok());
        assert!(prism(&[[0, 0], [4, 0], [4, 4], [0, 4]]).is_ok());
    }

    /// Corners given clockwise are turned round, so an outline is stored in
    /// one direction. It is not stored in one form: the list is reversed
    /// and nothing more, so it starts from whichever corner that leaves
    /// first. The clockwise list here ends at (0, 0), and reversed it starts
    /// there, as the counter-clockwise list does, so these two are equal.
    /// The same triangle written from (4, 0) is the same shape, and is
    /// stored as given and is not equal.
    #[test]
    fn an_outline_is_stored_counter_clockwise() {
        let counter_clockwise = prism(&[[0, 0], [4, 0], [0, 3]]).unwrap();
        let clockwise = prism(&[[0, 3], [4, 0], [0, 0]]).unwrap();
        assert_eq!(clockwise, counter_clockwise);
        assert_eq!(clockwise.outline(), outline(&[[0, 0], [4, 0], [0, 3]]));

        let from_another_corner = prism(&[[4, 0], [0, 3], [0, 0]]).unwrap();
        assert_eq!(
            from_another_corner.outline(),
            outline(&[[4, 0], [0, 3], [0, 0]])
        );
        assert_ne!(from_another_corner, counter_clockwise);
    }

    #[test]
    fn an_outline_needs_three_corners() {
        assert_eq!(
            prism(&[[0, 0], [4, 0]]),
            Err(SolidError::TooFewCorners { corners: 2 })
        );
        assert_eq!(prism(&[]), Err(SolidError::TooFewCorners { corners: 0 }));
    }

    #[test]
    fn an_outline_that_is_not_convex_is_refused() {
        // An L: it turns right at the inside corner.
        assert_eq!(
            prism(&[[0, 0], [4, 0], [4, 2], [2, 2], [2, 4], [0, 4]]),
            Err(SolidError::NotConvex)
        );
        // Three corners in a line.
        assert_eq!(
            prism(&[[0, 0], [2, 0], [4, 0], [0, 3]]),
            Err(SolidError::NotConvex)
        );
        // No area at all.
        assert_eq!(prism(&[[0, 0], [2, 0], [4, 0]]), Err(SolidError::NotConvex));
        // The same corner twice.
        assert_eq!(
            prism(&[[0, 0], [0, 0], [4, 0], [0, 3]]),
            Err(SolidError::NotConvex)
        );
        // A bow tie: it crosses itself.
        assert_eq!(
            prism(&[[0, 0], [4, 4], [4, 0], [0, 4]]),
            Err(SolidError::NotConvex)
        );
    }

    /// A five-pointed star drawn in one stroke turns left at every corner,
    /// and goes around twice. Corners of a regular pentagon, visited two
    /// apart.
    #[test]
    fn a_star_that_turns_one_way_is_still_refused() {
        let pentagon = [[100, 0], [31, 95], [-81, 59], [-81, -59], [31, -95]];
        assert!(prism(&pentagon).is_ok());
        let star = [
            pentagon[0],
            pentagon[2],
            pentagon[4],
            pentagon[1],
            pentagon[3],
        ];
        assert_eq!(prism(&star), Err(SolidError::NotConvex));
    }

    #[test]
    fn a_prism_needs_a_length() {
        let triangle = outline(&[[0, 0], [4, 0], [0, 3]]);
        let at = Length::from_nm(5);
        assert_eq!(
            Prism::new(Axis::X, triangle.clone(), at, at),
            Err(SolidError::EmptyPrism)
        );
        assert_eq!(
            Prism::new(Axis::X, triangle, at, Length::ZERO),
            Err(SolidError::EmptyPrism)
        );
    }

    /// A blank 88,900,000 nm wide, 38,100,000 nm thick and 609,600,000 nm
    /// long: 88.9 x 38.1 x 609.6 mm, with a width and a thickness that are
    /// even numbers of nanometres. Half the width is 44,450,000 and half
    /// the thickness is 19,050,000.
    #[test]
    fn a_blank_sits_on_its_bottom_end_centred_on_the_grain() {
        let blank = stock_blank(
            Length::from_nm(88_900_000),
            Length::from_nm(38_100_000),
            Length::from_nm(609_600_000),
        )
        .unwrap();
        assert_eq!(blank.min(), Point3::from_nm(-44_450_000, -19_050_000, 0));
        assert_eq!(
            blank.max(),
            Point3::from_nm(44_450_000, 19_050_000, 609_600_000)
        );
    }

    /// 1/64 in is 396,875 nm, an odd number, so the faces are at -198,437 and
    /// 198,438 (`kerf_core::frame::centred_span`).
    #[test]
    fn a_blank_with_an_odd_size_keeps_its_faces_on_the_grid() {
        let blank = stock_blank(
            Length::from_nm(396_875),
            Length::from_nm(3),
            Length::from_nm(1),
        )
        .unwrap();
        assert_eq!(blank.min(), Point3::from_nm(-198_437, -1, 0));
        assert_eq!(blank.max(), Point3::from_nm(198_438, 2, 1));
    }

    /// A mesh is kept under the solid it was worked out from. Two trees
    /// built the same way are one key, and a tree with one corner a
    /// nanometre away, or with its cuts in another order, is another.
    #[test]
    fn a_solid_is_a_key_that_a_mesh_can_be_kept_under() {
        use std::collections::HashMap;

        let cube = |from: i64, to: i64| {
            Solid::from(
                Cuboid::new(Point3::from_nm(from, 0, 0), Point3::from_nm(to, 10, 10)).unwrap(),
            )
        };
        let part = |cuts: Vec<Solid>| {
            Solid::Difference(
                Box::new(Solid::Union(vec![
                    cube(0, 10),
                    prism(&[[0, 0], [4, 0], [0, 3]]).unwrap().into(),
                ])),
                cuts,
            )
        };
        let mut kept: HashMap<Solid, &str> = HashMap::new();
        kept.insert(part(vec![cube(2, 3), cube(5, 6)]), "first");
        assert_eq!(
            kept.get(&part(vec![cube(2, 3), cube(5, 6)])),
            Some(&"first")
        );
        assert_eq!(kept.get(&part(vec![cube(2, 3), cube(5, 7)])), None);
        assert_eq!(kept.get(&part(vec![cube(5, 6), cube(2, 3)])), None);
        kept.insert(part(vec![cube(2, 3), cube(5, 6)]), "again");
        assert_eq!(kept.len(), 1);
    }

    #[test]
    fn a_blank_needs_sizes_above_zero() {
        let one = Length::from_nm(1);
        assert_eq!(
            stock_blank(Length::ZERO, one, one),
            Err(SolidError::EmptyBox { axis: Axis::X })
        );
        assert_eq!(
            stock_blank(one, Length::from_nm(-3), one),
            Err(SolidError::EmptyBox { axis: Axis::Y })
        );
        assert_eq!(
            stock_blank(one, one, Length::ZERO),
            Err(SolidError::EmptyBox { axis: Axis::Z })
        );
        assert_eq!(
            stock_blank(Length::from_nm(i64::MIN), one, one),
            Err(SolidError::TooFar)
        );
    }
}
