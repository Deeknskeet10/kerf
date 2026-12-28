// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A solid seen in a mirror square to an axis, exactly.
//!
//! No part is ever placed as a mirror image: a mirrored copy is the same
//! box, turned (`docs/adr/0017-a-mirrored-copy.md`). What a mirror is
//! needed for is checking that: the contract suite of `kerf-joints` holds
//! each finished part of a mirrored copy against the mirror image of the
//! original's, and this is that image. Like [`Solid::moved`] it stays in
//! whole nanometres: a box stays a box, and a prism keeps its axis.

use kerf_core::{Axis, Length};

use crate::{Cuboid, Prism, Solid, SolidError};

/// `coordinate` seen in the mirror at `at`: `2 * at - coordinate`, or
/// `TooFar` if that does not fit in 64 bits. A solid refuses a corner past
/// its reach anyway, when it is built from the answer.
fn reflected(coordinate: Length, at: Length) -> Result<Length, SolidError> {
    let image = 2 * i128::from(at.nm()) - i128::from(coordinate.nm());
    i64::try_from(image)
        .map(Length::from_nm)
        .map_err(|_| SolidError::TooFar)
}

impl Solid {
    /// The mirror image of this solid in the plane square to `across` at
    /// `at`: every point has its coordinate along `across` sent to
    /// `2 * at - it`, and the other two kept.
    ///
    /// A box is the box between the images of its corners, put in order. A
    /// prism along `across` keeps its outline and runs between the images
    /// of its two ends; a prism along another axis keeps its ends and has
    /// one coordinate of each corner of its outline reflected, which turns
    /// the outline over, and [`Prism::new`] lists it counter-clockwise
    /// again. Unions, differences and intersections are mirrored member by
    /// member, so the image of a part's tree is the same tree of images.
    /// Mirroring twice in the same plane gives a solid that fills the same
    /// space as the first; a prism's outline may start from another corner.
    ///
    /// # Errors
    ///
    /// Returns [`SolidError::TooFar`] if a corner ends up out of reach of
    /// a solid ([`crate::MAX_COORDINATE`]).
    pub fn mirrored(&self, across: Axis, at: Length) -> Result<Self, SolidError> {
        let all = |solids: &[Self]| {
            solids
                .iter()
                .map(|solid| solid.mirrored(across, at))
                .collect::<Result<Vec<Self>, SolidError>>()
        };
        match self {
            Self::Cuboid(cuboid) => {
                let (low, high) = (
                    reflected(cuboid.max().along(across), at)?,
                    reflected(cuboid.min().along(across), at)?,
                );
                Ok(Self::Cuboid(Cuboid::new(
                    cuboid.min().with(across, low),
                    cuboid.max().with(across, high),
                )?))
            }
            Self::Prism(prism) => Ok(Self::Prism(mirrored_prism(prism, across, at)?)),
            Self::Union(solids) => Ok(Self::Union(all(solids)?)),
            Self::Difference(from, cuts) => Ok(Self::Difference(
                Box::new(from.mirrored(across, at)?),
                all(cuts)?,
            )),
            Self::Intersection(solids) => Ok(Self::Intersection(all(solids)?)),
        }
    }
}

/// `prism` seen in the mirror square to `across` at `at`.
fn mirrored_prism(prism: &Prism, across: Axis, at: Length) -> Result<Prism, SolidError> {
    let axis = prism.axis();
    if axis == across {
        return Prism::new(
            axis,
            prism.outline().to_vec(),
            reflected(prism.to(), at)?,
            reflected(prism.from(), at)?,
        );
    }
    // The outline's two coordinates are the axes after `axis` in cyclic
    // order (`Prism::new`): `across` is the first or the second.
    let place = usize::from(axis.next() != across);
    let outline = prism
        .outline()
        .iter()
        .map(|corner| {
            let mut image = *corner;
            image[place] = reflected(corner[place], at)?;
            Ok(image)
        })
        .collect::<Result<Vec<[Length; 2]>, SolidError>>()?;
    Prism::new(axis, outline, prism.from(), prism.to())
}

#[cfg(test)]
mod tests {
    use kerf_core::Point3;

    use super::*;
    use crate::measure;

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

    /// The box from (1, 2, 3) to (10, 20, 30) in the mirror square to X at
    /// 100: its X runs from 1 to 10, whose images are 199 and 190, so from
    /// 190 to 199. Square to Y at 0: from -20 to -2. Square to Z at -5:
    /// the images of 3 and 30 are -13 and -40, so from -40 to -13.
    #[test]
    fn a_box_in_a_mirror_is_a_box_worked_out_by_hand() {
        let tree = cuboid([1, 2, 3], [10, 20, 30]);
        assert_eq!(
            tree.mirrored(Axis::X, nm(100)).unwrap(),
            cuboid([190, 2, 3], [199, 20, 30])
        );
        assert_eq!(
            tree.mirrored(Axis::Y, nm(0)).unwrap(),
            cuboid([1, -20, 3], [10, -2, 30])
        );
        assert_eq!(
            tree.mirrored(Axis::Z, nm(-5)).unwrap(),
            cuboid([1, 2, -40], [10, 20, -13])
        );
        assert_eq!(
            tree.mirrored(Axis::X, nm(i64::MAX)),
            Err(SolidError::TooFar)
        );
    }

    /// A wedge across Z with the outline (0, 0), (40, 0), (0, 30) mm, from
    /// Z = 5 to Z = 12 mm, holds 600 x 7 = 4,200 mm3.
    ///
    /// - Square to Z at 0 it runs from -12 to -5 with the same outline.
    /// - Square to X at 0, its outline's first coordinate is X: the
    ///   corners go to (0, 0), (-40, 0), (0, 30), which turn the other way
    ///   and are listed counter-clockwise again.
    /// - Square to Y at 1 mm, the second coordinate: (0, 2), (40, 2),
    ///   (0, -28) mm.
    ///
    /// Each holds 4,200 mm3, and shares nothing with where a wrong image
    /// would be: the original itself, for the first two.
    #[test]
    fn a_prism_in_a_mirror_keeps_its_axis_and_turns_its_outline_over() {
        let mm = |millimetres: i64| nm(millimetres * Length::NM_PER_MM);
        let wedge: Solid = Prism::new(
            Axis::Z,
            vec![[mm(0), mm(0)], [mm(40), mm(0)], [mm(0), mm(30)]],
            mm(5),
            mm(12),
        )
        .unwrap()
        .into();
        let across_z = wedge.mirrored(Axis::Z, mm(0)).unwrap();
        assert_eq!(
            across_z,
            Prism::new(
                Axis::Z,
                vec![[mm(0), mm(0)], [mm(40), mm(0)], [mm(0), mm(30)]],
                mm(-12),
                mm(-5),
            )
            .unwrap()
            .into()
        );
        let across_x = wedge.mirrored(Axis::X, mm(0)).unwrap();
        assert_eq!(
            across_x,
            Prism::new(
                Axis::Z,
                vec![[mm(0), mm(0)], [mm(-40), mm(0)], [mm(0), mm(30)]],
                mm(5),
                mm(12),
            )
            .unwrap()
            .into()
        );
        let across_y = wedge.mirrored(Axis::Y, mm(1)).unwrap();
        assert_eq!(
            across_y,
            Prism::new(
                Axis::Z,
                vec![[mm(0), mm(2)], [mm(40), mm(2)], [mm(0), mm(-28)]],
                mm(5),
                mm(12),
            )
            .unwrap()
            .into()
        );
        for image in [&across_z, &across_x, &across_y] {
            let volume = measure(image).unwrap().volume;
            assert!(volume.equals(crate::Volume::from_nm3(4_200 * 1_000_000_i128.pow(3))));
        }
        for image in [across_z, across_x] {
            let both = Solid::Intersection(vec![image, wedge.clone()]);
            assert!(measure(&both).unwrap().volume.is_nothing());
        }
    }

    /// A prism along each axis, in a tree with boxes, mirrored twice in the
    /// same plane fills the space it filled: the volume of what is in one
    /// and not the other is nothing, both ways.
    #[test]
    fn mirrored_twice_a_tree_fills_the_same_space() {
        let mm = |millimetres: i64| nm(millimetres * Length::NM_PER_MM);
        let prism = |axis| -> Solid {
            Prism::new(
                axis,
                vec![[mm(1), mm(2)], [mm(9), mm(3)], [mm(4), mm(8)]],
                mm(-3),
                mm(6),
            )
            .unwrap()
            .into()
        };
        let tree = Solid::Difference(
            Box::new(Solid::Union(vec![
                cuboid([0, 0, 0], [12_000_000, 11_000_000, 10_000_000]),
                prism(Axis::X),
            ])),
            vec![prism(Axis::Y), prism(Axis::Z)],
        );
        for across in Axis::ALL {
            let twice = tree
                .mirrored(across, mm(7))
                .unwrap()
                .mirrored(across, mm(7))
                .unwrap();
            for (one, other) in [(&tree, &twice), (&twice, &tree)] {
                let left = Solid::Difference(Box::new(one.clone()), vec![other.clone()]);
                assert!(measure(&left).unwrap().volume.is_nothing(), "{across:?}");
            }
        }
    }
}
