// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The built-in demo parts.
//!
//! Until a project file can be opened (milestone 1), this program draws and
//! exports parts that are built here. Their stock is read from the catalogue
//! and their length from `kerf_core::demo`, so no stock size is written in
//! this crate.
//!
//! The sizes that are written here are the joint's own, from
//! `docs/milestone-0-plan.md`, section 6B: a tenon 1/2 x 2 1/2 in and 1 in
//! long on the top end, and a mortise 1/2 in wide and 2 in along the grain,
//! through the thickness, starting 6 in from the bottom end.

use kerf_catalog::Catalog;
use kerf_core::frame::centred_span;
use kerf_core::{Length, Point3, StockId, demo};
use kerf_geom::{Cuboid, Mesh, RigidMm, Solid, default_kernel, stock_blank};
use kerf_geom::{Kernel as _, check_mesh};

use crate::error::CliError;

/// A length in whole 64ths of an inch.
const fn sixty_fourths(count: i64) -> Length {
    Length::from_nm(count * (Length::NM_PER_INCH / 64))
}

/// Across the thickness of the part: 1/2 in.
const TENON_THICKNESS: Length = sixty_fourths(32);
/// Across the width of the part: 2 1/2 in.
const TENON_WIDTH: Length = sixty_fourths(160);
/// Past the shoulders: 1 in.
const TENON_LENGTH: Length = sixty_fourths(64);

/// The section of the demo part's stock, from the catalogue: its width and
/// its thickness.
fn section() -> Result<(Length, Length), CliError> {
    let catalog = Catalog::builtin()?;
    // The demo part is cut from stock that comes at a set width and thickness.
    catalog
        .stock(&StockId::new(demo::STOCK))
        .and_then(|stock| Some((stock.width.fixed()?, stock.thickness.fixed()?)))
        .ok_or(CliError::NoSuchStock(demo::STOCK))
}

/// `first + second`, or an error if the sum does not fit.
fn sum(first: Length, second: Length) -> Result<Length, CliError> {
    first
        .nm()
        .checked_add(second.nm())
        .map(Length::from_nm)
        .ok_or(CliError::TooLong)
}

/// The demo part with nothing cut: the stock's section by `length`, in the
/// part's own frame.
///
/// # Errors
///
/// Returns an error if the catalogue does not load or `length` cannot make a
/// part.
pub fn blank(length: Length) -> Result<Solid, CliError> {
    let (width, thickness) = section()?;
    Ok(stock_blank(width, thickness, length)?.into())
}

/// The sizes a user may give for the jointed demo part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Jointed {
    /// From the bottom end to the tenon's shoulders.
    pub length: Length,
    /// From the bottom end to where the mortise starts.
    pub mortise_from: Length,
    /// The mortise's size along the grain.
    pub mortise_length: Length,
    /// The mortise's size across the width of the part.
    pub mortise_width: Length,
}

impl Jointed {
    /// The plan's piece: 24 in between shoulders, and a mortise 1/2 in wide
    /// and 2 in along the grain that starts 6 in from the bottom end.
    pub const PLAN: Self = Self {
        length: demo::LENGTH,
        mortise_from: sixty_fourths(6 * 64),
        mortise_length: sixty_fourths(2 * 64),
        mortise_width: sixty_fourths(32),
    };

    /// How many flat faces the plan's piece has, counted by hand: 6 on the
    /// blank, of which the top end keeps its one face round the tenon; 4
    /// sides and an end on the tenon; and 4 walls in the mortise, which
    /// opens in two faces that stay one face each. 6 + 5 + 4 = 15.
    ///
    /// Any other sizes may give another count, so this is `None` for them.
    #[must_use]
    pub fn faces(&self) -> Option<usize> {
        (*self == Self::PLAN).then_some(15)
    }

    /// The part as a tree: the blank and the tenon together, with the
    /// mortise cut out.
    ///
    /// The tenon extends the part, as the SPEC's length rule says, so the
    /// part is `length` plus the tenon long. The mortise cutter stops
    /// exactly in the two faces it opens in. Milestone 0's kernel test found
    /// no difference between that and a cutter that reaches past them.
    ///
    /// # Errors
    ///
    /// Returns an error if the catalogue does not load, or a size is zero or
    /// too large to make a box.
    pub fn solid(&self) -> Result<Solid, CliError> {
        let (_, thickness) = section()?;
        let top = sum(self.length, TENON_LENGTH)?;
        let mortise_to = sum(self.mortise_from, self.mortise_length)?;

        let (tenon_left, tenon_right) = centred_span(TENON_WIDTH);
        let (tenon_back, tenon_front) = centred_span(TENON_THICKNESS);
        let tenon = Cuboid::new(
            Point3::new(tenon_left, tenon_back, self.length),
            Point3::new(tenon_right, tenon_front, top),
        )?;

        let (mortise_left, mortise_right) = centred_span(self.mortise_width);
        let (back, front) = centred_span(thickness);
        let mortise = Cuboid::new(
            Point3::new(mortise_left, back, self.mortise_from),
            Point3::new(mortise_right, front, mortise_to),
        )?;

        Ok(Solid::Difference(
            Box::new(Solid::Union(vec![blank(self.length)?, tenon.into()])),
            vec![mortise.into()],
        ))
    }
}

/// How far the second leg stands from the first along X: 12 in.
const LEG_SPACING: Length = sixty_fourths(12 * 64);

/// Where the second of the two legs stands: a quarter turn about its own
/// length, counter-clockwise seen from above, then 12 in along X.
///
/// A quarter turn about Z takes (x, y, z) to (-y, x, z).
#[must_use]
pub fn second_leg_placement() -> RigidMm {
    RigidMm {
        rotation: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        ..RigidMm::shift(Point3::new(LEG_SPACING, Length::ZERO, Length::ZERO))
    }
}

/// What a part measures where it stands, worked out by the boolean kernel
/// from the same tree that is exported.
#[derive(Debug, Clone, PartialEq)]
pub struct Measured {
    /// In cubic millimetres.
    pub volume_mm3: f64,
    /// The box around the part: its lowest corner, then its highest.
    pub bounds_mm: ([f64; 3], [f64; 3]),
    /// The centre of mass.
    pub centre_of_mass_mm: [f64; 3],
}

/// The mesh of `solid`, moved to where `placement` puts it.
///
/// # Errors
///
/// Returns an error if the kernel cannot evaluate the tree.
pub fn mesh(solid: &Solid, placement: &RigidMm) -> Result<Mesh, CliError> {
    let mut mesh = default_kernel().evaluate(&solid.to_mm())?;
    for position in &mut mesh.positions {
        *position = placement.apply(*position);
    }
    Ok(mesh)
}

/// Measures the part called `name`.
///
/// # Errors
///
/// Returns an error if the kernel cannot evaluate the tree, or if nothing is
/// left of the part.
pub fn measure(
    name: &'static str,
    solid: &Solid,
    placement: &RigidMm,
) -> Result<Measured, CliError> {
    let mesh = mesh(solid, placement)?;
    let (Some(bounds_mm), Some(centre_of_mass_mm)) = (mesh.bounds(), mesh.centre_of_mass()) else {
        return Err(CliError::NothingLeft(name));
    };
    Ok(Measured {
        volume_mm3: check_mesh(&mesh).volume_mm3,
        bounds_mm,
        centre_of_mass_mm,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(found: f64, expected: f64, within: f64) -> bool {
        (found - expected).abs() <= within
    }

    /// The plan's test: the demo part is a 2x4.
    ///
    /// The section is read from the catalogue, whose 2x4 is the dry
    /// dimension lumber of PS 20-25, Table 3: 1 1/2 x 3 1/2 in, printed
    /// there as 38.1 x 88.9 mm. The width is centred on X and the thickness
    /// on Y, so the faces are at 88.9 / 2 = 44.45 and 38.1 / 2 = 19.05 either
    /// side. The length is `kerf_core::demo::LENGTH`, 24 in = 24 x 25.4 =
    /// 609.6 mm, from the bottom end at Z = 0.
    #[test]
    fn the_demo_part_is_a_2x4() {
        let mesh = mesh(&blank(demo::LENGTH).unwrap(), &RigidMm::IDENTITY).unwrap();
        assert_eq!(
            mesh.bounds(),
            Some(([-44.45, -19.05, 0.0], [44.45, 19.05, 609.6]))
        );
        let report = check_mesh(&mesh);
        assert!(report.is_valid());
        assert_eq!(report.bodies, 1);
    }

    /// The plan's jointed piece, section 6B, with its arithmetic.
    ///
    /// In inches: the blank 1.5 x 3.5 x 24 = 126; the tenon 0.5 x 2.5 x 1 =
    /// 1.25; the mortise 0.5 x 2 x 1.5 = 1.5. 126 + 1.25 - 1.5 = 125.75
    /// cubic inches. One cubic inch is 25.4^3 = 16,387.064 mm3, so the
    /// volume is 125.75 x 16,387.064 = 2,060,673.298 mm3.
    ///
    /// The box: 88.9 across, 38.1 thick, and 24 + 1 = 25 in = 635 mm long.
    ///
    /// The centre of mass is on the Z axis, since everything is centred on
    /// the width and the thickness. Along Z, in inches: the blank's centre
    /// is at 12, the tenon's at 24.5, the mortise's at 6 + 1 = 7. So it is
    /// at (126 x 12 + 1.25 x 24.5 - 1.5 x 7) / 125.75 = (1,512 + 30.625 -
    /// 10.5) / 125.75 = 1,532.125 / 125.75 = 12.183897 in, and 12.183897 x
    /// 25.4 = 309.47097 mm.
    #[test]
    fn the_jointed_piece_measures_what_the_plan_says() {
        let solid = Jointed::PLAN.solid().unwrap();
        let measured = measure("piece", &solid, &RigidMm::IDENTITY).unwrap();

        let volume = 2_060_673.298;
        assert!(
            close(measured.volume_mm3, volume, 1e-9 * volume),
            "{measured:?}"
        );
        assert_eq!(
            measured.bounds_mm,
            ([-44.45, -19.05, 0.0], [44.45, 19.05, 635.0])
        );
        let [x, y, z] = measured.centre_of_mass_mm;
        assert!(close(x, 0.0, 1e-9) && close(y, 0.0, 1e-9), "{measured:?}");
        assert!(close(z, 309.470_97, 1e-5), "{measured:?}");
        assert_eq!(Jointed::PLAN.faces(), Some(15));
    }

    /// Moving the mortise 1 in up the part changes neither the volume nor
    /// the box, and only the centre of mass can tell. The mortise's centre
    /// goes from 7 in to 8 in, so the sum above loses another 1.5: 1,530.625
    /// / 125.75 = 12.171968 in = 309.16799 mm.
    #[test]
    fn the_centre_of_mass_says_where_the_mortise_is() {
        let moved = Jointed {
            mortise_from: sixty_fourths(7 * 64),
            ..Jointed::PLAN
        };
        let plan = measure("piece", &Jointed::PLAN.solid().unwrap(), &RigidMm::IDENTITY).unwrap();
        let measured = measure("piece", &moved.solid().unwrap(), &RigidMm::IDENTITY).unwrap();

        assert!(close(measured.volume_mm3, plan.volume_mm3, 1e-6));
        assert_eq!(measured.bounds_mm, plan.bounds_mm);
        assert!(
            close(measured.centre_of_mass_mm[2], 309.167_99, 1e-5),
            "{measured:?}"
        );
        assert_eq!(moved.faces(), None);
    }

    /// The second leg: the blank turned a quarter turn about Z, which swaps
    /// what lies along X and Y, then moved 12 in = 304.8 mm along X. So it
    /// reaches 304.8 - 19.05 = 285.75 to 304.8 + 19.05 = 323.85 along X and
    /// 44.45 either side along Y. Its volume is the blank's: 126 cubic
    /// inches x 16,387.064 = 2,064,770.064 mm3. Its centre is in its middle:
    /// (304.8, 0, 304.8).
    #[test]
    fn the_second_leg_stands_turned_and_12_inches_along() {
        let leg = blank(demo::LENGTH).unwrap();
        let measured = measure("Leg", &leg, &second_leg_placement()).unwrap();

        let volume = 2_064_770.064;
        assert!(
            close(measured.volume_mm3, volume, 1e-9 * volume),
            "{measured:?}"
        );
        let (lowest, highest) = measured.bounds_mm;
        for (found, expected) in lowest.iter().zip([285.75, -44.45, 0.0]) {
            assert!(close(*found, expected, 1e-9), "{measured:?}");
        }
        for (found, expected) in highest.iter().zip([323.85, 44.45, 609.6]) {
            assert!(close(*found, expected, 1e-9), "{measured:?}");
        }
        for (found, expected) in measured.centre_of_mass_mm.iter().zip([304.8, 0.0, 304.8]) {
            assert!(close(*found, expected, 1e-9), "{measured:?}");
        }
    }

    #[test]
    fn a_length_of_nothing_cannot_make_a_part() {
        let nothing = Jointed {
            length: Length::ZERO,
            ..Jointed::PLAN
        };
        assert!(matches!(nothing.solid(), Err(CliError::Solid(_))));
    }

    #[test]
    fn lengths_too_large_to_add_are_an_error_and_not_a_panic() {
        let huge = Jointed {
            length: Length::from_nm(i64::MAX),
            ..Jointed::PLAN
        };
        assert!(matches!(huge.solid(), Err(CliError::TooLong)));
    }

    /// A mortise as wide as the part cuts it in two, and the kernel still
    /// gives a mesh: two bodies. Telling the user that the part is split is
    /// the export's job, where OpenCASCADE counts the pieces.
    #[test]
    fn a_mortise_as_wide_as_the_part_leaves_two_pieces() {
        let (width, _) = section().unwrap();
        let split = Jointed {
            mortise_width: width,
            ..Jointed::PLAN
        };
        let mesh = mesh(&split.solid().unwrap(), &RigidMm::IDENTITY).unwrap();
        assert_eq!(check_mesh(&mesh).bodies, 2);
    }
}
