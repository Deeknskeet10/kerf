// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! STEP export. This is the only crate that names OpenCASCADE.
//!
//! [`export_step`] takes parts, each a tree of solids from `kerf-geom` with
//! a name and a place to stand, and returns the text of one STEP file that
//! holds them all, with what OpenCASCADE measured of each. It writes no
//! file: the caller saves the text.
//!
//! The work is done by a small C++ shim over OpenCASCADE, behind the `step`
//! feature (`docs/adr/0004-step-route.md`). Without the feature this crate
//! holds no C++ and builds on every system, and every export returns
//! [`StepError::NotBuilt`].

use std::fmt;

use kerf_geom::{RigidMm, SolidMm};

// The checks need no OpenCASCADE, so their tests run without the feature
// too.
#[cfg(any(feature = "step", test))]
mod check;
#[cfg(feature = "step")]
mod occt;
#[cfg(any(feature = "step", test))]
mod text;

/// One part to write: a solid in the part's own frame, and where the part
/// stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepPart<'a> {
    /// The name a reader of the file shows for the part. Two parts may have
    /// the same name.
    ///
    /// The file holds the name as it is given, whatever letters it is made
    /// of. A name is refused only if it is empty or holds a control
    /// character, such as a line break.
    pub name: &'a str,
    /// The part's solid, in the part's own frame, in millimetres.
    pub solid: &'a SolidMm,
    /// Where the part stands: the move from its own frame to the world.
    pub placement: RigidMm,
}

/// What the file's header says. The caller chooses the time, so that the
/// same input gives the same bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepHeader<'a> {
    /// When the file was made, as a date and a time of day written
    /// `YYYY-MM-DDTHH:MM:SS`, such as `2026-12-24T00:00:00`. Nothing else is
    /// accepted: no time zone, no fractions of a second.
    pub time_stamp: &'a str,
}

/// A STEP file, and what it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct StepFile {
    /// The whole file.
    pub text: String,
    /// One report for each part, in the order the parts were given.
    pub parts: Vec<PartReport>,
}

/// What OpenCASCADE measured of one part as it wrote it.
///
/// These are OpenCASCADE's own numbers for the solid in the file, there to
/// be compared with what the caller expects. They are floats, and agree with
/// hand arithmetic to many digits and not to the last.
#[derive(Debug, Clone, PartialEq)]
pub struct PartReport {
    /// The part's name, as it was given.
    pub name: String,
    /// The volume in cubic millimetres.
    pub volume_mm3: f64,
    /// How many faces the solid has. Coplanar faces that touch count as one.
    pub faces: usize,
    /// The corner of the bounding box with the lowest X, Y and Z, and the
    /// one with the highest, in the world: after the part's placement.
    pub bounds_mm: ([f64; 3], [f64; 3]),
    /// The centre of mass, in the world.
    pub centre_of_mass_mm: [f64; 3],
}

/// Why there is no STEP file.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum StepError {
    /// This program was built without the `step` feature, so it holds no
    /// STEP exporter.
    NotBuilt,
    /// The input was refused before it reached OpenCASCADE. The text says
    /// what is wrong with it.
    InvalidInput(String),
    /// Nothing is left of a part: its cuts remove all of it.
    EmptyPart {
        /// The part's name.
        part: String,
    },
    /// A part is in more than one piece.
    SplitPart {
        /// The part's name.
        part: String,
        /// How many solids OpenCASCADE made of it.
        pieces: usize,
    },
    /// A part is one piece, and OpenCASCADE calls that piece invalid.
    InvalidSolid {
        /// The part's name.
        part: String,
        /// What OpenCASCADE objects to, in its own terms.
        reason: String,
    },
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
            Self::EmptyPart { part } => write!(
                formatter,
                "cannot export to STEP: nothing is left of the part `{part}`"
            ),
            Self::SplitPart { part, pieces } => write!(
                formatter,
                "cannot export to STEP: the part `{part}` is in {pieces} pieces, \
                 and a part must be one piece"
            ),
            Self::InvalidSolid { part, reason } => write!(
                formatter,
                "cannot export to STEP: the part `{part}` is not a valid solid ({reason})"
            ),
            Self::OpenCascade(message) => write!(formatter, "OpenCASCADE failed: {message}"),
        }
    }
}

impl std::error::Error for StepError {}

/// Writes `parts` into one STEP file, in millimetres, and returns its text
/// with a report on each part.
///
/// Nothing is written to disk and nothing is printed. The same parts and the
/// same header give the same text, byte for byte.
///
/// Every kind of node in a [`SolidMm`] tree is taken. Each part must come
/// out as exactly one valid solid. Its coplanar faces that touch are merged,
/// so that a cut that ends in a face of the part leaves that face whole.
/// Pieces that touch along an edge or at a corner only are separate pieces.
/// A part with a closed hollow inside it is one solid, and is written.
///
/// # What the file holds
///
/// One assembly, named "Assembly", with each part as a component of it: a
/// product with the part's solid in the part's own frame, used once in the
/// assembly at the part's placement. The part's name is on both the product
/// and its use, so that a reader shows it whichever of the two it takes its
/// names from. Names are written by the rules of ISO 10303-21, so the file
/// is plain ASCII whatever the names are. A reader that shows a tree, as
/// FreeCAD does, shows the parts inside a group called "Assembly", and
/// tells two parts of one name apart in its own way.
///
/// # Errors
///
/// - [`StepError::NotBuilt`] if the `step` feature is off, whatever the
///   input.
/// - [`StepError::InvalidInput`] if there are no parts; a name is empty or
///   holds a control character (see [`StepPart::name`]); a solid does not
///   pass [`kerf_geom::check_tree`], which refuses a number that is not
///   finite or lies beyond [`kerf_geom::MAX_COORDINATE_MM`], a tree nested
///   deeper than [`kerf_geom::MAX_DEPTH`], and a shape with no size; a
///   placement is not a rotation and a shift by the same rule; or the time
///   stamp is not written as [`StepHeader::time_stamp`] says.
/// - [`StepError::EmptyPart`] if nothing is left of a part.
/// - [`StepError::SplitPart`] if a part is in more than one piece.
/// - [`StepError::InvalidSolid`] if OpenCASCADE calls a part's one piece
///   invalid.
/// - [`StepError::OpenCascade`] if OpenCASCADE fails in any other way.
///
/// The first part at fault is the one reported. With any error there is no
/// text at all.
pub fn export_step(parts: &[StepPart<'_>], header: &StepHeader<'_>) -> Result<StepFile, StepError> {
    #[cfg(not(feature = "step"))]
    {
        let _ = (parts, header);
        Err(StepError::NotBuilt)
    }
    #[cfg(feature = "step")]
    {
        check::input(parts, header)?;
        occt::export(parts, header)
    }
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
            StepError::InvalidInput("there are no parts".to_owned()).to_string(),
            "cannot export to STEP: there are no parts"
        );
        assert_eq!(
            StepError::EmptyPart {
                part: "Rail".to_owned()
            }
            .to_string(),
            "cannot export to STEP: nothing is left of the part `Rail`"
        );
        assert_eq!(
            StepError::SplitPart {
                part: "Rail".to_owned(),
                pieces: 2
            }
            .to_string(),
            "cannot export to STEP: the part `Rail` is in 2 pieces, and a part must be one piece"
        );
        assert_eq!(
            StepError::InvalidSolid {
                part: "Rail".to_owned(),
                reason: "BRepCheck_NotClosed".to_owned()
            }
            .to_string(),
            "cannot export to STEP: the part `Rail` is not a valid solid (BRepCheck_NotClosed)"
        );
        assert_eq!(
            StepError::OpenCascade("Standard_DomainError".to_owned()).to_string(),
            "OpenCASCADE failed: Standard_DomainError"
        );
    }

    /// Without the feature there is nothing to call, and the caller is told
    /// so instead of getting a file. That holds whatever the input is: a
    /// good part, and input that the built exporter would refuse.
    #[cfg(not(feature = "step"))]
    #[test]
    fn without_the_feature_every_export_says_it_was_not_built() {
        let unit = SolidMm::Cuboid {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        };
        let good = StepPart {
            name: "Block",
            solid: &unit,
            placement: RigidMm::IDENTITY,
        };
        let header = StepHeader {
            time_stamp: "2026-12-24T00:00:00",
        };
        assert_eq!(export_step(&[good], &header), Err(StepError::NotBuilt));

        let not_a_time = StepHeader {
            time_stamp: "yesterday",
        };
        assert_eq!(export_step(&[], &not_a_time), Err(StepError::NotBuilt));
    }
}
