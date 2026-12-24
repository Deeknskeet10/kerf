// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! STEP export. This is the only crate that names OpenCASCADE.
//!
//! The work is done by a small C++ shim over OpenCASCADE, behind the `step`
//! feature (`docs/adr/0004-step-route.md`). Without the feature this crate
//! holds no C++ and builds on every system, and every export returns
//! [`StepError::NotBuilt`].
//!
//! What is here now is milestone 0's first test of that route: one box with
//! a second box cut out of it, written as one solid. Named parts, placements
//! and the tree of solids from `kerf-geom` come next and replace it.

use std::fmt;
use std::path::Path;

#[cfg(feature = "step")]
use kerf_geom::MAX_COORDINATE_MM;

#[cfg(feature = "step")]
mod occt;

/// An axis-aligned box in millimetres, between two opposite corners.
///
/// A stand-in for `kerf-geom`'s tree of solids until this crate takes that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxMm {
    /// The corner with the lowest X, Y and Z.
    pub min: [f64; 3],
    /// The corner with the highest X, Y and Z.
    pub max: [f64; 3],
}

/// Why no STEP file was written.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum StepError {
    /// This program was built without the `step` feature, so it holds no
    /// STEP exporter.
    NotBuilt,
    /// The input was refused before it reached OpenCASCADE. The text says
    /// what is wrong with it.
    InvalidInput(String),
    /// OpenCASCADE threw an exception or reported a failure. The text is
    /// what it said.
    OpenCascade(String),
}

impl fmt::Display for StepError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotBuilt => formatter.write_str(
                "STEP support was not built into this program \
                 (it needs the `step` feature and OpenCASCADE)",
            ),
            Self::InvalidInput(reason) => write!(formatter, "cannot export to STEP: {reason}"),
            Self::OpenCascade(message) => write!(formatter, "OpenCASCADE failed: {message}"),
        }
    }
}

impl std::error::Error for StepError {}

/// Cuts `cut` out of `stock` and writes the one solid that is left to `path`
/// as a STEP file, in millimetres. Returns the volume of that solid in cubic
/// millimetres, as OpenCASCADE measures it.
///
/// # Errors
///
/// - [`StepError::NotBuilt`] if the `step` feature is off, whatever the
///   input.
/// - [`StepError::InvalidInput`] if a coordinate is not a finite number or
///   lies further from the origin than [`kerf_geom::MAX_COORDINATE_MM`], a
///   box has no size above zero along some axis, or `path` is not UTF-8.
/// - [`StepError::OpenCascade`] if the cut does not leave exactly one valid
///   solid, or the file cannot be written.
pub fn write_box_with_cut(path: &Path, stock: BoxMm, cut: BoxMm) -> Result<f64, StepError> {
    #[cfg(not(feature = "step"))]
    {
        let _ = (path, stock, cut);
        Err(StepError::NotBuilt)
    }
    #[cfg(feature = "step")]
    {
        check_box("the stock", stock)?;
        check_box("the cut", cut)?;
        // OpenCASCADE takes a file name as UTF-8 text on every system.
        let Some(path) = path.to_str() else {
            return Err(StepError::InvalidInput(format!(
                "the path `{}` is not UTF-8",
                path.display()
            )));
        };
        occt::write_box_cut(path, stock, cut)
    }
}

/// Refuses a box that OpenCASCADE must not be given. A crash or a hang
/// inside C++ cannot be caught, so input is checked on this side first.
///
/// "Finite" alone is not a safe rule. A box from `f64::MIN` to `f64::MAX`
/// has finite corners and a size that overflows, and OpenCASCADE 7.9.3 was
/// still working on it after five minutes. It threw nothing, so there was
/// nothing to catch. So no coordinate may lie further from the origin than
/// [`kerf_geom::MAX_COORDINATE_MM`], the reach of `kerf-geom`'s solids in
/// the millimetres this crate is handed. That constant is the one place the
/// limit is written as a float, and this crate converts nothing itself.
///
/// The bound rules out that hang and that overflow, and nothing more. It
/// does not say how accurate OpenCASCADE is at that distance.
#[cfg(feature = "step")]
fn check_box(name: &str, shape: BoxMm) -> Result<(), StepError> {
    for (axis, (low, high)) in ["X", "Y", "Z"].iter().zip(shape.min.iter().zip(shape.max)) {
        if !low.is_finite() || !high.is_finite() {
            return Err(StepError::InvalidInput(format!(
                "{name} has a coordinate along {axis} that is not a finite number"
            )));
        }
        if low.abs() > MAX_COORDINATE_MM || high.abs() > MAX_COORDINATE_MM {
            return Err(StepError::InvalidInput(format!(
                "{name} lies more than {MAX_COORDINATE_MM} mm from the origin along {axis}, \
                 which is further than a solid in Kerf can reach"
            )));
        }
        if high <= *low {
            return Err(StepError::InvalidInput(format!(
                "{name} needs a size above zero along {axis}, and runs from {low} mm to {high} mm"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_says_what_happened() {
        assert_eq!(
            StepError::NotBuilt.to_string(),
            "STEP support was not built into this program \
             (it needs the `step` feature and OpenCASCADE)"
        );
        assert_eq!(
            StepError::InvalidInput("the path is not UTF-8".to_owned()).to_string(),
            "cannot export to STEP: the path is not UTF-8"
        );
        assert_eq!(
            StepError::OpenCascade("Standard_DomainError".to_owned()).to_string(),
            "OpenCASCADE failed: Standard_DomainError"
        );
    }

    /// Without the feature there is nothing to call, and the caller is told
    /// so instead of getting a file.
    #[cfg(not(feature = "step"))]
    #[test]
    fn without_the_feature_every_export_says_it_was_not_built() {
        let unit = BoxMm {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        };
        let path = std::env::temp_dir().join("kerf-step-not-built.step");

        assert_eq!(
            write_box_with_cut(&path, unit, unit),
            Err(StepError::NotBuilt)
        );
        assert!(!path.exists());
    }
}
