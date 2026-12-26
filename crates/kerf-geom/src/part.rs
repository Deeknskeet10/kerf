// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The shape of a part, in the part's own frame.
//!
//! Until milestone 2 a part has no joints, and its shape is the box of its
//! three sizes. Callers ask for [`part_mesh`] and not for a box, so that a
//! part's joints can be cut here later without any caller changing.

use kerf_core::{Axis, PartSize};

use crate::{
    Cuboid, Kernel as _, KernelError, Mesh, Solid, SolidError, default_kernel, stock_blank,
};

/// The box of an unjoined part in its own frame.
///
/// The frame is the one in `docs/adr/0001-frames-and-the-grid.md`: the origin
/// is at the centre of the bottom end, the width is centred on X, the
/// thickness on Y, and the length runs from zero up Z. Every face is on a
/// whole nanometre: across the width and the thickness the low face is at
/// `-(size div 2)`, so a size that is an odd number of nanometres is off
/// centre by half a nanometre. [`crate::extent`] places this same box in the
/// world, so a part's mesh and its world box cannot disagree.
///
/// # Errors
///
/// Returns an error if a size is zero or negative, or out of reach of a
/// solid. A document holds no such part.
pub fn part_blank(size: PartSize) -> Result<Cuboid, SolidError> {
    stock_blank(size.width, size.thickness, size.length)
}

/// Why a part has no mesh.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PartMeshError {
    /// The part's sizes make no box: one is nothing or less, or out of
    /// reach of a solid.
    #[error("{}", no_box(.0))]
    NoBox(#[from] SolidError),
    /// The kernel could not work out the shape.
    #[error("the shape of the part could not be worked out: {0}")]
    Kernel(#[from] KernelError),
}

/// What to tell the user about sizes that make no box, in the words a part
/// has for its three sizes and not in axes.
fn no_box(why: &SolidError) -> String {
    match why {
        SolidError::EmptyBox { axis } => {
            let size = match axis {
                Axis::X => "width",
                Axis::Y => "thickness",
                Axis::Z => "length",
            };
            format!("a part needs a {size} of more than nothing")
        }
        SolidError::TooFar => "a part cannot be more than about a kilometre in any size".to_owned(),
        // A box gives no other error. If one comes anyway, it is passed on
        // in its own words.
        other => format!("the part has no shape: {other}"),
    }
}

/// The mesh of an unjoined part in its own frame, in millimetres.
///
/// The mesh comes from [`default_kernel`], as the mesh of a part with joints
/// will, so callers do not change when joints arrive. It is placed in the
/// world with [`crate::rigid_mm`].
///
/// # Errors
///
/// Returns an error if the sizes make no box, or if the kernel fails.
pub fn part_mesh(size: PartSize) -> Result<Mesh, PartMeshError> {
    let blank = Solid::from(part_blank(size)?);
    Ok(default_kernel().evaluate(&blank.to_mm())?)
}

#[cfg(test)]
mod tests {
    use kerf_core::{Length, Point3};

    use super::*;
    use crate::{MAX_COORDINATE, check_mesh};

    fn size(width: i64, thickness: i64, length: i64) -> PartSize {
        PartSize {
            width: Length::from_nm(width),
            thickness: Length::from_nm(thickness),
            length: Length::from_nm(length),
        }
    }

    /// A made-up board 90 mm wide, 30 mm thick and 600 mm long. Half the
    /// width is 45 mm and half the thickness is 15 mm, so the box runs from
    /// (-45, -15, 0) to (45, 15, 600) mm.
    #[test]
    fn a_blank_is_the_box_of_the_three_sizes() {
        let blank = part_blank(size(90_000_000, 30_000_000, 600_000_000)).unwrap();
        assert_eq!(blank.min(), Point3::from_nm(-45_000_000, -15_000_000, 0));
        assert_eq!(
            blank.max(),
            Point3::from_nm(45_000_000, 15_000_000, 600_000_000)
        );
    }

    /// The same board as a mesh: one closed solid of 90 x 30 x 600 =
    /// 1,620,000 mm3, reaching from (-45, -15, 0) to (45, 15, 600) mm.
    /// Every corner is a whole number of millimetres, so the volume is
    /// exact.
    #[test]
    fn a_part_mesh_is_one_closed_solid_of_the_right_volume() {
        let mesh = part_mesh(size(90_000_000, 30_000_000, 600_000_000)).unwrap();
        let report = check_mesh(&mesh);
        assert!(report.is_valid(), "{report:?}");
        assert_eq!(report.bodies, 1);
        assert_eq!(report.zero_area_triangles, 0);
        assert_eq!(report.volume_mm3, 1_620_000.0);
        assert_eq!(
            mesh.bounds(),
            Some(([-45.0, -15.0, 0.0], [45.0, 15.0, 600.0]))
        );
    }

    /// Sizes on the 1/64 in grid that are odd numbers of nanometres: 45/64
    /// in is 45 x 396,875 = 17,859,375 nm, and 91/64 in is 91 x 396,875 =
    /// 36,115,625 nm. The length is 300 mm.
    ///
    /// 17,859,375 div 2 = 8,929,687, so the width runs from -8,929,687 to
    /// -8,929,687 + 17,859,375 = 8,929,688 nm. 36,115,625 div 2 =
    /// 18,057,812, so the thickness runs from -18,057,812 to 18,057,813 nm.
    /// The mesh has those faces, as the floats nearest to them in
    /// millimetres.
    ///
    /// The volume is 17.859375 x 36.115625 x 300 mm3. 17.859375 x 36.115625
    /// = 645.00249023..., times 300 is 193,500.747... mm3; the test works
    /// the product out in floats, and holds the mesh to the plan's rule of
    /// 1e-9 of it.
    #[test]
    fn a_part_mesh_with_odd_sizes_keeps_its_faces_on_the_grid() {
        let mesh = part_mesh(size(17_859_375, 36_115_625, 300_000_000)).unwrap();
        assert_eq!(
            mesh.bounds(),
            Some((
                [-8.929_687, -18.057_812, 0.0],
                [8.929_688, 18.057_813, 300.0]
            ))
        );
        let report = check_mesh(&mesh);
        assert!(report.is_valid(), "{report:?}");
        assert_eq!(report.bodies, 1);
        let expected: f64 = 17.859_375 * 36.115_625 * 300.0;
        assert!((expected - 193_500.747).abs() < 0.001, "{expected}");
        assert!(
            (report.volume_mm3 - expected).abs() <= 1e-9 * expected,
            "{} is not {expected}",
            report.volume_mm3
        );
    }

    /// A size of nothing, or less, makes no box, and the message names the
    /// size as a woodworker does. The first size at fault is the one named:
    /// width, then thickness, then length.
    #[test]
    fn a_part_without_a_size_has_no_mesh_and_says_which_size() {
        let no_box = |size: PartSize| match part_mesh(size) {
            Err(error @ PartMeshError::NoBox(_)) => error,
            other => panic!("expected no box, got {other:?}"),
        };
        let no_width = no_box(size(0, 1, 1));
        assert_eq!(
            no_width,
            PartMeshError::NoBox(SolidError::EmptyBox { axis: Axis::X })
        );
        assert_eq!(
            no_width.to_string(),
            "a part needs a width of more than nothing"
        );
        assert_eq!(
            no_box(size(1, -3, 1)).to_string(),
            "a part needs a thickness of more than nothing"
        );
        assert_eq!(
            no_box(size(1, 1, 0)).to_string(),
            "a part needs a length of more than nothing"
        );
        assert_eq!(
            part_blank(size(0, 0, 0)),
            Err(SolidError::EmptyBox { axis: Axis::X })
        );
    }

    /// A solid reaches 2^40 nm from the origin. A length of exactly that is
    /// taken, and one nanometre more is refused.
    #[test]
    fn a_part_out_of_reach_has_no_mesh() {
        assert!(part_blank(size(1, 1, MAX_COORDINATE)).is_ok());
        let too_long = part_mesh(size(1, 1, MAX_COORDINATE + 1)).unwrap_err();
        assert_eq!(too_long, PartMeshError::NoBox(SolidError::TooFar));
        assert_eq!(
            too_long.to_string(),
            "a part cannot be more than about a kilometre in any size"
        );
    }
}
