// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tree of solids in floating-point millimetres.
//!
//! Kernels and the STEP exporter work in floats. [`Solid::to_mm`] is the one
//! function that turns whole nanometres into them.

use kerf_core::{Axis, Length, Point3};

use crate::Solid;

/// A rigid move in millimetres: turn, then shift.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RigidMm {
    /// The turn, as the rows of a rotation matrix. It must be a rotation:
    /// rows of length one, at right angles, right-handed.
    pub rotation: [[f64; 3]; 3],
    /// The shift, applied after the turn.
    pub translation: [f64; 3],
}

impl RigidMm {
    /// The move that leaves everything where it is.
    pub const IDENTITY: Self = Self {
        rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        translation: [0.0, 0.0, 0.0],
    };

    /// The move that shifts everything by `by` and turns nothing.
    ///
    /// This is how a crate that may not turn a length into a float itself
    /// says where a part stands: it gives the shift in whole nanometres, and
    /// the conversion happens here.
    ///
    /// Nothing is checked here: `by` may be any point. A shift past the
    /// reach of a solid is refused by [`crate::check_tree`] when the tree
    /// it is in is evaluated.
    #[must_use]
    pub fn shift(by: Point3) -> Self {
        Self {
            translation: point_mm(by),
            ..Self::IDENTITY
        }
    }

    /// Where `point` ends up.
    #[must_use]
    pub fn apply(&self, point: [f64; 3]) -> [f64; 3] {
        let row = |index: usize| {
            let [a, b, c] = self.rotation[index];
            a * point[0] + b * point[1] + c * point[2] + self.translation[index]
        };
        [row(0), row(1), row(2)]
    }
}

/// A [`Solid`] in floating-point millimetres, plus a rigid move.
///
/// The shapes mean the same as in [`Solid`]. Nothing here is checked: a
/// kernel must cope with any value, and reports a tree it cannot evaluate as
/// an error.
#[derive(Debug, Clone, PartialEq)]
pub enum SolidMm {
    /// An axis-aligned box between two opposite corners.
    Cuboid {
        /// The corner with the lowest X, Y and Z.
        min: [f64; 3],
        /// The corner with the highest X, Y and Z.
        max: [f64; 3],
    },
    /// A convex outline pushed along one axis.
    Prism {
        /// The axis the outline is pushed along.
        axis: Axis,
        /// The corners, counter-clockwise seen from the positive end of
        /// `axis`. [`outline_point`] says which two coordinates they are.
        outline: Vec<[f64; 2]>,
        /// Where the prism starts along `axis`.
        from: f64,
        /// Where it ends.
        to: f64,
    },
    /// Everything that is in any of these. An empty list is an empty solid.
    Union(Vec<Self>),
    /// The first solid with all the others removed.
    Difference(Box<Self>, Vec<Self>),
    /// What is in all of these. An empty list cannot be evaluated.
    Intersection(Vec<Self>),
    /// A solid, moved rigidly.
    Moved(Box<Self>, RigidMm),
}

/// A corner of a prism's outline as a point in space.
///
/// The outline lies in the plane across `axis`, and its two coordinates are
/// the other two axes in cyclic order, so that (first, second, `axis`) is
/// right-handed:
///
/// | `axis` | first | second |
/// | --- | --- | --- |
/// | Z | X | Y |
/// | X | Y | Z |
/// | Y | Z | X |
#[must_use]
pub const fn outline_point(axis: Axis, corner: [f64; 2], along: f64) -> [f64; 3] {
    let [first, second] = corner;
    match axis {
        Axis::Z => [first, second, along],
        Axis::X => [along, first, second],
        Axis::Y => [second, along, first],
    }
}

/// A length in millimetres. For every length a [`Solid`] can hold this is
/// the nearest float: those stay within the whole numbers a float stores
/// exactly, so the cast changes nothing and the division is rounded once.
///
/// [`RigidMm::shift`] comes through here too, with a point that nothing has
/// checked. Up to 2^53 nm, about 9,000 km, the same holds. Past that the
/// cast rounds and the division rounds again, and the result can be the
/// float next to the nearest one. [`crate::check_tree`] refuses any shift
/// past 2^40 nm, so no such number reaches a kernel.
fn mm(length: Length) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "exact up to 2^53 nm, which covers every coordinate of a Solid; \
                  RigidMm::shift can pass a longer length, which is rounded here \
                  and then refused by check_tree as out of reach"
    )]
    let nm = length.nm() as f64;
    nm / 1e6
}

/// A point of the document in float millimetres, for drawing and for the
/// pointer's arithmetic. [`crate::point_from_mm`] is the way back.
#[must_use]
pub fn point_mm(point: Point3) -> [f64; 3] {
    [mm(point.x), mm(point.y), mm(point.z)]
}

impl Solid {
    /// This tree in floating-point millimetres.
    ///
    /// This goes down the tree by recursion and does not ask how deep the
    /// tree is. Trees are built by Kerf's own code from a part and its
    /// joints, a few levels deep, and are never read from a file. The limit
    /// on depth, [`crate::MAX_DEPTH`], is enforced where a tree is evaluated
    /// ([`crate::check_tree`]), which is after this has run: a tree between
    /// one and two thousand levels deep runs out of stack here, in a debug
    /// build on a 2 MiB thread, before it can be refused (see [`Solid`]).
    #[must_use]
    pub fn to_mm(&self) -> SolidMm {
        let all = |solids: &[Self]| solids.iter().map(Self::to_mm).collect();
        match self {
            Self::Cuboid(cuboid) => {
                let (min, max) = (cuboid.min(), cuboid.max());
                SolidMm::Cuboid {
                    min: [mm(min.x), mm(min.y), mm(min.z)],
                    max: [mm(max.x), mm(max.y), mm(max.z)],
                }
            }
            Self::Prism(prism) => SolidMm::Prism {
                axis: prism.axis(),
                outline: prism
                    .outline()
                    .iter()
                    .map(|[first, second]| [mm(*first), mm(*second)])
                    .collect(),
                from: mm(prism.from()),
                to: mm(prism.to()),
            },
            Self::Union(solids) => SolidMm::Union(all(solids)),
            Self::Difference(from, cuts) => SolidMm::Difference(Box::new(from.to_mm()), all(cuts)),
            Self::Intersection(solids) => SolidMm::Intersection(all(solids)),
        }
    }
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::{Cuboid, Prism};

    fn length(nm: i64) -> Length {
        Length::from_nm(nm)
    }

    /// One inch is 25,400,000 nm, which is 25.4 mm; 25,000,000 nm is 25 mm;
    /// and a shift turns nothing, so a point at (1, 2, 3) ends up at
    /// (1 + 25.4, 2 + 0, 3 - 25).
    #[test]
    fn a_shift_moves_every_point_by_the_same_lengths() {
        let shift = RigidMm::shift(Point3::from_nm(25_400_000, 0, -25_000_000));
        assert_eq!(shift.rotation, RigidMm::IDENTITY.rotation);
        assert_eq!(shift.translation, [25.4, 0.0, -25.0]);
        assert_eq!(shift.apply([1.0, 2.0, 3.0]), [26.4, 2.0, -22.0]);
    }

    /// 38,100,000 nm is 38.1 mm. The float must be the one nearest to 38.1,
    /// which is what the literal `38.1` is.
    #[test]
    fn a_length_becomes_the_nearest_float_in_millimetres() {
        assert_eq!(mm(length(38_100_000)).to_bits(), 38.1_f64.to_bits());
        assert_eq!(mm(length(88_900_000)).to_bits(), 88.9_f64.to_bits());
        assert_eq!(mm(length(-19_050_000)).to_bits(), (-19.05_f64).to_bits());
        // 1/64 in = 396,875 nm = 0.396875 mm
        assert_eq!(mm(length(396_875)).to_bits(), 0.396_875_f64.to_bits());
        assert_eq!(mm(length(1)).to_bits(), 1e-6_f64.to_bits());
        assert_eq!(mm(Length::ZERO), 0.0);
    }

    #[test]
    fn a_tree_keeps_its_shape() {
        let stock = Cuboid::new(
            Point3::from_nm(-1_000_000, -2_000_000, 0),
            Point3::from_nm(1_000_000, 2_000_000, 5_000_000),
        )
        .unwrap();
        let wedge = Prism::new(
            Axis::X,
            vec![
                [length(0), length(0)],
                [length(3_000_000), length(0)],
                [length(0), length(4_000_000)],
            ],
            length(-500_000),
            length(500_000),
        )
        .unwrap();
        let tree = Solid::Difference(
            Box::new(stock.into()),
            vec![
                wedge.into(),
                Solid::Union(vec![]),
                Solid::Intersection(vec![]),
            ],
        );

        assert_eq!(
            tree.to_mm(),
            SolidMm::Difference(
                Box::new(SolidMm::Cuboid {
                    min: [-1.0, -2.0, 0.0],
                    max: [1.0, 2.0, 5.0],
                }),
                vec![
                    SolidMm::Prism {
                        axis: Axis::X,
                        outline: vec![[0.0, 0.0], [3.0, 0.0], [0.0, 4.0]],
                        from: -0.5,
                        to: 0.5,
                    },
                    SolidMm::Union(vec![]),
                    SolidMm::Intersection(vec![]),
                ],
            )
        );
    }

    /// The table in the documentation, row by row.
    #[test]
    fn an_outline_lies_across_its_axis() {
        assert_eq!(outline_point(Axis::Z, [1.0, 2.0], 9.0), [1.0, 2.0, 9.0]);
        assert_eq!(outline_point(Axis::X, [1.0, 2.0], 9.0), [9.0, 1.0, 2.0]);
        assert_eq!(outline_point(Axis::Y, [1.0, 2.0], 9.0), [2.0, 9.0, 1.0]);
    }

    /// A quarter turn about Z takes +X to +Y, and the shift comes after.
    #[test]
    fn a_rigid_move_turns_then_shifts() {
        let quarter_turn = RigidMm {
            rotation: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            translation: [10.0, 20.0, 30.0],
        };
        assert_eq!(quarter_turn.apply([1.0, 0.0, 0.0]), [10.0, 21.0, 30.0]);
        assert_eq!(quarter_turn.apply([0.0, 1.0, 0.0]), [9.0, 20.0, 30.0]);
        assert_eq!(RigidMm::IDENTITY.apply([1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]);
    }
}
