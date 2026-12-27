// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Measuring a solid: its mesh, its volume as the kernel gives it, and its
//! volume exactly where it is made only of boxes.
//!
//! The joint contract (`docs/adr/0014-the-joint-contract.md`) judges
//! volumes two ways. Measured on a mesh from the default kernel they are
//! floats in cubic millimetres, and [`Volume`] holds the two words that
//! record judges them by: "nothing" and "equal". Where every shape in a
//! tree is a box, [`box_volume`] gives the volume in whole cubic
//! nanometres, with no kernel and no float, and the two can be held
//! against each other.

use std::fmt;

use kerf_core::{Axis, Length, Point3};

use crate::{Extent, Kernel as _, KernelError, Mesh, Solid, check_mesh, default_kernel};

/// The mesh of a solid, in millimetres in the solid's own frame, by the
/// default kernel.
///
/// Equal solids give equal meshes, so a caller may keep a mesh under its
/// solid: a [`Solid`] can be hashed.
///
/// # Errors
///
/// Returns an error if the tree cannot be evaluated or the kernel fails.
pub fn solid_mesh(solid: &Solid) -> Result<Mesh, KernelError> {
    default_kernel().evaluate(&solid.to_mm())
}

/// A volume measured on a mesh, in cubic millimetres.
///
/// The two judgements are the joint contract's, and their numbers are
/// changed only by a new decision record:
///
/// - **Nothing** is at most [`Volume::NOTHING_MM3`], a cube a hundredth
///   of a millimetre on a side.
/// - **Equal** is within one part in a thousand million of the larger of
///   the two, or within nothing.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Volume(f64);

impl Volume {
    /// No volume at all.
    pub const ZERO: Self = Self(0.0);

    /// The most that counts as nothing: 1e-6 mm3.
    pub const NOTHING_MM3: f64 = 1e-6;

    /// How close two volumes must be to be equal, as a share of the
    /// larger: 1e-9.
    pub const EQUAL_SHARE: f64 = 1e-9;

    /// A volume of this many cubic millimetres.
    #[must_use]
    pub const fn from_mm3(mm3: f64) -> Self {
        Self(mm3)
    }

    /// An exact volume in cubic nanometres, as the float nearest to it in
    /// cubic millimetres. One cubic millimetre is 1e18 cubic nanometres.
    #[must_use]
    pub fn from_nm3(nm3: i128) -> Self {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a float holds 53 bits of the count, which is one part in 9e15: a million \
                      times finer than the contract's rule for equal volumes"
        )]
        let count = nm3 as f64;
        Self(count / 1e18)
    }

    /// The volume in cubic millimetres.
    #[must_use]
    pub const fn mm3(self) -> f64 {
        self.0
    }

    /// Whether this is nothing: at most 1e-6 mm3 either way. A volume
    /// that is not a number is not nothing.
    #[must_use]
    pub fn is_nothing(self) -> bool {
        self.0.abs() <= Self::NOTHING_MM3
    }

    /// Whether this is a volume of wood: above zero by more than nothing.
    #[must_use]
    pub fn is_something(self) -> bool {
        self.0 > Self::NOTHING_MM3
    }

    /// Whether the two are equal: within one part in 1e9 of the larger,
    /// or within nothing. Two volumes of which one is not a number are
    /// not equal.
    #[must_use]
    pub fn equals(self, other: Self) -> bool {
        let apart = (self.0 - other.0).abs();
        let larger = self.0.abs().max(other.0.abs());
        apart <= Self::NOTHING_MM3 || apart <= Self::EQUAL_SHARE * larger
    }

    /// The two together.
    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }

    /// This volume with `other` taken off.
    #[must_use]
    pub fn less(self, other: Self) -> Self {
        Self(self.0 - other.0)
    }
}

impl fmt::Display for Volume {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} mm3", self.0)
    }
}

/// What the default kernel makes of a solid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measured {
    /// The volume its mesh encloses.
    pub volume: Volume,
    /// Whether the mesh is closed, consistently oriented and finite, by
    /// [`check_mesh`].
    pub sound: bool,
    /// How many pieces the mesh is in, as [`check_mesh`] counts them.
    /// None for an empty solid. Not to be trusted where pieces could touch
    /// along an edge only (`docs/adr/0003-boolean-kernel.md`).
    pub pieces: usize,
}

/// Evaluates `solid` with the default kernel and measures the mesh.
///
/// # Errors
///
/// Returns an error if the tree cannot be evaluated or the kernel fails.
pub fn measure(solid: &Solid) -> Result<Measured, KernelError> {
    let report = check_mesh(&solid_mesh(solid)?);
    Ok(Measured {
        volume: Volume(report.volume_mm3),
        sound: report.is_valid(),
        pieces: report.bodies,
    })
}

/// The box round two boxes.
fn hull(one: Extent, other: Extent) -> Extent {
    let mut found = one;
    for axis in Axis::ALL {
        found.min = found
            .min
            .with(axis, one.min.along(axis).min(other.min.along(axis)));
        found.max = found
            .max
            .with(axis, one.max.along(axis).max(other.max.along(axis)));
    }
    found
}

/// What two boxes share, if that is more than nothing along every axis.
fn overlap(one: Extent, other: Extent) -> Option<Extent> {
    let mut found = one;
    for axis in Axis::ALL {
        let from = one.min.along(axis).max(other.min.along(axis));
        let to = one.max.along(axis).min(other.max.along(axis));
        if from >= to {
            return None;
        }
        found.min = found.min.with(axis, from);
        found.max = found.max.with(axis, to);
    }
    Some(found)
}

impl Solid {
    /// A box that the solid lies within, in whole nanometres. `None` for a
    /// tree that holds nothing: a union of nothing, or an intersection of
    /// nothing or of shapes whose boxes share nothing.
    ///
    /// For a box, a prism and a union of them it is the smallest such box.
    /// For a difference it is the box of what is cut from, and for an
    /// intersection the box the members' boxes share: what is left may be
    /// smaller than either says.
    #[must_use]
    pub fn bounds(&self) -> Option<Extent> {
        match self {
            Self::Cuboid(cuboid) => Some(Extent {
                min: cuboid.min(),
                max: cuboid.max(),
            }),
            Self::Prism(prism) => {
                let axis = prism.axis();
                let lowest = |coordinate: usize| {
                    prism
                        .outline()
                        .iter()
                        .map(|corner| corner[coordinate])
                        .min()
                };
                let highest = |coordinate: usize| {
                    prism
                        .outline()
                        .iter()
                        .map(|corner| corner[coordinate])
                        .max()
                };
                let corner = |first: Length, second: Length, along: Length| {
                    Point3::default()
                        .with(axis.next(), first)
                        .with(axis.next().next(), second)
                        .with(axis, along)
                };
                Some(Extent {
                    min: corner(lowest(0)?, lowest(1)?, prism.from()),
                    max: corner(highest(0)?, highest(1)?, prism.to()),
                })
            }
            Self::Union(solids) => solids.iter().filter_map(Self::bounds).reduce(hull),
            Self::Difference(from, _) => from.bounds(),
            Self::Intersection(solids) => {
                let mut boxes = solids.iter().map(Self::bounds);
                let first = boxes.next()??;
                boxes.try_fold(first, |shared, next| overlap(shared, next?))
            }
        }
    }
}

/// Whether every shape in the tree is a box and every intersection is of
/// something: the trees [`box_volume`] can measure.
fn only_boxes(solid: &Solid) -> bool {
    match solid {
        Solid::Cuboid(_) => true,
        Solid::Prism(_) => false,
        Solid::Union(solids) => solids.iter().all(only_boxes),
        Solid::Difference(from, cuts) => only_boxes(from) && cuts.iter().all(only_boxes),
        Solid::Intersection(solids) => !solids.is_empty() && solids.iter().all(only_boxes),
    }
}

/// Whether `solid`, a tree of boxes, holds the point `at`. A box holds its
/// low faces and not its high ones, so that boxes side by side hold each
/// point between them once. A prism holds nothing here: [`only_boxes`]
/// has turned away a tree with one before this is asked.
fn holds(solid: &Solid, at: Point3) -> bool {
    match solid {
        Solid::Cuboid(cuboid) => Axis::ALL.into_iter().all(|axis| {
            cuboid.min().along(axis) <= at.along(axis) && at.along(axis) < cuboid.max().along(axis)
        }),
        Solid::Prism(_) => false,
        Solid::Union(solids) => solids.iter().any(|solid| holds(solid, at)),
        Solid::Difference(from, cuts) => holds(from, at) && !cuts.iter().any(|cut| holds(cut, at)),
        Solid::Intersection(solids) => {
            !solids.is_empty() && solids.iter().all(|solid| holds(solid, at))
        }
    }
}

/// Every coordinate along `axis` of every box in the tree.
fn planes(solid: &Solid, axis: Axis, found: &mut Vec<Length>) {
    match solid {
        Solid::Cuboid(cuboid) => {
            found.push(cuboid.min().along(axis));
            found.push(cuboid.max().along(axis));
        }
        Solid::Prism(_) => {}
        Solid::Union(solids) | Solid::Intersection(solids) => {
            for solid in solids {
                planes(solid, axis, found);
            }
        }
        Solid::Difference(from, cuts) => {
            planes(from, axis, found);
            for cut in cuts {
                planes(cut, axis, found);
            }
        }
    }
}

/// The exact volume, in cubic nanometres, of a tree made only of boxes.
///
/// `None` if the tree holds a prism, or an intersection of nothing, which
/// has no meaning. A union of nothing has a volume of zero.
///
/// The faces of the boxes cut space into cells, each wholly inside the
/// solid or wholly outside it, and the volumes of the cells inside are
/// added up. No kernel and no float is used, so this is a second opinion
/// on a mesh's volume that shares nothing with the kernel. The work grows
/// with the cube of the number of boxes: it is meant for a part and its
/// joints, in a test or a check, not for a whole project at once.
///
/// A corner is at most 2^40 nm from the origin, so a tree is within a box
/// 2^41 nm on a side, and its volume is below 2^123 nm3: it fits in 128
/// bits with room to spare.
#[must_use]
pub fn box_volume(solid: &Solid) -> Option<i128> {
    if !only_boxes(solid) {
        return None;
    }
    let along = |axis: Axis| {
        let mut found = Vec::new();
        planes(solid, axis, &mut found);
        found.sort_unstable();
        found.dedup();
        found
    };
    let (across_x, across_y, across_z) = (along(Axis::X), along(Axis::Y), along(Axis::Z));
    let width = |pair: &[Length]| i128::from(pair[1].nm()) - i128::from(pair[0].nm());
    let mut total = 0_i128;
    for x in across_x.windows(2) {
        for y in across_y.windows(2) {
            for z in across_z.windows(2) {
                if holds(solid, Point3::new(x[0], y[0], z[0])) {
                    total += width(x) * width(y) * width(z);
                }
            }
        }
    }
    Some(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cuboid, Prism};

    const MM: i64 = Length::NM_PER_MM;

    fn cuboid(min: [i64; 3], max: [i64; 3]) -> Solid {
        Cuboid::new(
            Point3::from_nm(min[0], min[1], min[2]),
            Point3::from_nm(max[0], max[1], max[2]),
        )
        .unwrap()
        .into()
    }

    fn wedge() -> Solid {
        let nm = Length::from_nm;
        Prism::new(
            Axis::Z,
            vec![[nm(0), nm(0)], [nm(4), nm(0)], [nm(0), nm(3)]],
            nm(0),
            nm(10),
        )
        .unwrap()
        .into()
    }

    /// A cube of a hundredth of a millimetre is 1e-6 mm3, which is the
    /// most that is nothing. Twice that is not.
    #[test]
    fn nothing_is_at_most_a_cube_a_hundredth_of_a_millimetre_on_a_side() {
        let hundredth: f64 = 0.01;
        assert!((hundredth.powi(3) - Volume::NOTHING_MM3).abs() < 1e-18);
        assert!(Volume::ZERO.is_nothing());
        assert!(Volume::from_mm3(1e-6).is_nothing());
        assert!(Volume::from_mm3(-1e-6).is_nothing());
        assert!(!Volume::from_mm3(2e-6).is_nothing());
        assert!(!Volume::from_mm3(-2e-6).is_nothing());
        assert!(!Volume::from_mm3(f64::NAN).is_nothing());
        assert!(Volume::from_mm3(2e-6).is_something());
        assert!(!Volume::from_mm3(1e-6).is_something());
        assert!(!Volume::from_mm3(-5.0).is_something());
    }

    /// One part in 1e9 of 2,000,000 mm3 is 0.002 mm3: 0.001 apart is
    /// equal and 0.004 apart is not. Small volumes are equal within
    /// nothing: 3e-7 and 9e-7 are 6e-7 apart.
    #[test]
    fn equal_is_one_part_in_a_thousand_million_or_nothing() {
        let large = Volume::from_mm3(2_000_000.0);
        assert!(large.equals(Volume::from_mm3(2_000_000.001)));
        assert!(Volume::from_mm3(2_000_000.001).equals(large));
        assert!(!large.equals(Volume::from_mm3(2_000_000.004)));
        assert!(Volume::from_mm3(3e-7).equals(Volume::from_mm3(9e-7)));
        assert!(!Volume::from_mm3(1.0).equals(Volume::from_mm3(1.000_01)));
        assert!(!Volume::from_mm3(f64::NAN).equals(Volume::from_mm3(f64::NAN)));
        assert_eq!(
            Volume::from_mm3(5.0).less(Volume::from_mm3(2.0)),
            Volume::from_mm3(3.0)
        );
        assert_eq!(
            Volume::from_mm3(5.0).plus(Volume::from_mm3(2.0)),
            Volume::from_mm3(7.0)
        );
        assert_eq!(Volume::from_mm3(1.5).to_string(), "1.5 mm3");
    }

    /// One cubic millimetre is 1,000,000^3 = 1e18 cubic nanometres.
    #[test]
    fn cubic_nanometres_become_cubic_millimetres() {
        assert_eq!(Volume::from_nm3(1_000_000_000_000_000_000).mm3(), 1.0);
        assert_eq!(Volume::from_nm3(-2_500_000_000_000_000_000).mm3(), -2.5);
        assert_eq!(Volume::from_nm3(0), Volume::ZERO);
    }

    /// A box of 3 x 4 x 5 nm holds 60 nm3. With a box of 1 x 1 x 5 cut
    /// right through it, 55. With that cutter reaching 2 past each end,
    /// still 55: what a cutter reaches past the stock takes nothing.
    #[test]
    fn a_box_with_a_hole_through_it_is_measured_exactly() {
        let stock = cuboid([0, 0, 0], [3, 4, 5]);
        assert_eq!(box_volume(&stock), Some(60));
        let through =
            Solid::Difference(Box::new(stock.clone()), vec![cuboid([1, 1, 0], [2, 2, 5])]);
        assert_eq!(box_volume(&through), Some(55));
        let past = Solid::Difference(Box::new(stock), vec![cuboid([1, 1, -2], [2, 2, 7])]);
        assert_eq!(box_volume(&past), Some(55));
    }

    /// Two boxes of 2 x 2 x 2 = 8 that share a cube of 1: together
    /// 8 + 8 - 1 = 15, and what they share is 1. Two that only touch,
    /// face to face, are 16 together and share nothing.
    #[test]
    fn a_union_counts_shared_space_once() {
        let (one, other) = (cuboid([0, 0, 0], [2, 2, 2]), cuboid([1, 1, 1], [3, 3, 3]));
        assert_eq!(
            box_volume(&Solid::Union(vec![one.clone(), other.clone()])),
            Some(15)
        );
        assert_eq!(
            box_volume(&Solid::Intersection(vec![one.clone(), other])),
            Some(1)
        );
        let beside = cuboid([2, 0, 0], [4, 2, 2]);
        assert_eq!(
            box_volume(&Solid::Union(vec![one.clone(), beside.clone()])),
            Some(16)
        );
        assert_eq!(box_volume(&Solid::Intersection(vec![one, beside])), Some(0));
        assert_eq!(box_volume(&Solid::Union(vec![])), Some(0));
    }

    /// The largest box a solid can be is 2^41 nm on a side, and its volume
    /// is 2^123 nm3, which 64 bits could not hold.
    #[test]
    fn the_largest_box_fits_in_128_bits() {
        let far = crate::MAX_COORDINATE;
        let whole = cuboid([-far, -far, -far], [far, far, far]);
        assert_eq!(box_volume(&whole), Some(1_i128 << 123));
    }

    /// A tree with a prism anywhere in it, or an intersection of nothing,
    /// has no exact volume here, wherever in the tree it is.
    #[test]
    fn a_tree_that_is_not_all_boxes_has_no_exact_volume() {
        let stock = cuboid([0, 0, 0], [3, 4, 5]);
        assert_eq!(box_volume(&wedge()), None);
        assert_eq!(
            box_volume(&Solid::Difference(Box::new(stock.clone()), vec![wedge()])),
            None
        );
        // The wedge is nowhere near this box, and is found all the same.
        let far_cut = Solid::Difference(
            Box::new(cuboid([100, 100, 100], [101, 101, 101])),
            vec![wedge()],
        );
        assert_eq!(box_volume(&far_cut), None);
        assert_eq!(
            box_volume(&Solid::Union(vec![
                stock.clone(),
                Solid::Intersection(vec![])
            ])),
            None
        );
        assert_eq!(box_volume(&Solid::Intersection(vec![])), None);
        assert_eq!(box_volume(&Solid::Union(vec![wedge()])), None);
        assert_eq!(box_volume(&Solid::Intersection(vec![stock, wedge()])), None);
    }

    /// The box round a union is the box round its members, the box round
    /// a difference is that of what is cut from, and the box round an
    /// intersection is what the members' boxes share. The wedge's outline
    /// reaches from (0, 0) to (4, 3) and it runs from Z = 0 to 10.
    #[test]
    fn a_solid_lies_within_its_bounds() {
        let extent = |min: [i64; 3], max: [i64; 3]| Extent {
            min: Point3::from_nm(min[0], min[1], min[2]),
            max: Point3::from_nm(max[0], max[1], max[2]),
        };
        let stock = cuboid([-1, -2, 0], [3, 4, 5]);
        assert_eq!(stock.bounds(), Some(extent([-1, -2, 0], [3, 4, 5])));
        assert_eq!(wedge().bounds(), Some(extent([0, 0, 0], [4, 3, 10])));
        let both = Solid::Union(vec![stock.clone(), wedge()]);
        assert_eq!(both.bounds(), Some(extent([-1, -2, 0], [4, 4, 10])));
        let cut = Solid::Difference(Box::new(stock.clone()), vec![wedge()]);
        assert_eq!(cut.bounds(), stock.bounds());
        let shared = Solid::Intersection(vec![stock.clone(), wedge()]);
        assert_eq!(shared.bounds(), Some(extent([0, 0, 0], [3, 3, 5])));
        let apart = Solid::Intersection(vec![stock, cuboid([10, 10, 10], [11, 11, 11])]);
        assert_eq!(apart.bounds(), None);
        assert_eq!(Solid::Union(vec![]).bounds(), None);
        assert_eq!(Solid::Intersection(vec![]).bounds(), None);
        // A prism across X: its outline's coordinates are Y and Z.
        let nm = Length::from_nm;
        let across_x = Prism::new(
            Axis::X,
            vec![[nm(0), nm(0)], [nm(4), nm(0)], [nm(0), nm(3)]],
            nm(-7),
            nm(7),
        )
        .unwrap();
        assert_eq!(
            Solid::from(across_x).bounds(),
            Some(extent([-7, 0, 0], [7, 4, 3]))
        );
    }

    /// A made-up block of 90 x 30 x 600 mm with a hole of 10 x 10 mm
    /// right through its thickness: 1,620,000 - 10 x 10 x 30 = 1,617,000
    /// mm3. The kernel's mesh and the exact count agree, the mesh is sound
    /// and in one piece, and the mesh of the solid is the one `measure`
    /// measured.
    #[test]
    fn the_kernel_and_the_exact_count_agree_on_a_block_with_a_hole() {
        let block = Solid::Difference(
            Box::new(cuboid(
                [-45 * MM, -15 * MM, 0],
                [45 * MM, 15 * MM, 600 * MM],
            )),
            // The hole runs out through both faces, so it reaches a
            // millimetre past each.
            vec![cuboid(
                [-5 * MM, -16 * MM, 100 * MM],
                [5 * MM, 16 * MM, 110 * MM],
            )],
        );
        let exact = box_volume(&block).unwrap();
        assert_eq!(exact, 1_617_000 * i128::from(MM).pow(3));
        let measured = measure(&block).unwrap();
        assert!(measured.sound);
        assert_eq!(measured.pieces, 1);
        assert!(measured.volume.equals(Volume::from_nm3(exact)));
        assert!(measured.volume.equals(Volume::from_mm3(1_617_000.0)));
        let mesh = solid_mesh(&block).unwrap();
        assert_eq!(check_mesh(&mesh).volume_mm3, measured.volume.mm3());
    }

    /// A tree the kernel cannot evaluate is an error, not a panic.
    #[test]
    fn a_tree_without_meaning_is_an_error() {
        assert!(matches!(
            solid_mesh(&Solid::Intersection(vec![])),
            Err(KernelError::InvalidTree(_))
        ));
        assert!(measure(&Solid::Intersection(vec![])).is_err());
        // Everything cut away is an empty solid: a value, not an error.
        let gone = Solid::Difference(
            Box::new(cuboid([0, 0, 0], [MM, MM, MM])),
            vec![cuboid([-MM, -MM, -MM], [2 * MM, 2 * MM, 2 * MM])],
        );
        let measured = measure(&gone).unwrap();
        assert_eq!(measured.pieces, 0);
        assert!(measured.volume.is_nothing());
    }
}
