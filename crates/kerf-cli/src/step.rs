// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `demo-step` and `demo-legs`: the demo parts as a STEP file.
//!
//! Beside the file, a command can write what the file should hold, for
//! `crates/kerf-step/tests/verify_step.py` to hold FreeCAD's reading
//! against. Those numbers do not come from the export. They are measured on
//! the mesh that the boolean kernel makes from the same tree, so the check
//! sets two kernels that share no code against each other: Manifold's
//! triangles and OpenCASCADE's faces. What comes before the kernels is
//! shared: the tree, its conversion to millimetres and its checks. Only the
//! numbers worked by hand in the tests hold those.

use std::fmt::Write as _;
use std::path::Path;

use kerf_geom::{RigidMm, Solid};
use kerf_step::{StepHeader, StepPart, export_step};

use crate::demo::{Measured, measure};
use crate::error::CliError;
use crate::{files, time};

/// How far FreeCAD's volume may be from the expected one, as a share of it.
/// From `docs/milestone-0-plan.md`, section 6B.
const VOLUME_TOLERANCE: &str = "1e-6";

/// How far a coordinate FreeCAD reports may be from the expected one, in
/// millimetres. From the same section.
const LENGTH_TOLERANCE_MM: &str = "0.001";

/// One part to export.
#[derive(Debug, Clone)]
pub struct Piece {
    /// The name the part is given in the file.
    pub name: &'static str,
    /// The label FreeCAD shows for it. FreeCAD renames the second of two
    /// equal names, so two parts named "Leg" are shown as "Leg" and
    /// "Leg001".
    pub label: &'static str,
    /// The part in its own frame.
    pub solid: Solid,
    /// Where it stands.
    pub placement: RigidMm,
    /// How many faces it has, where that was counted by hand.
    pub faces: Option<usize>,
}

/// Writes `pieces` to `out` as one STEP file and, if `expect` is given, what
/// the file should hold to that path. Returns a line that says what was
/// written.
///
/// Nothing is written unless everything could be worked out, and a file
/// that was there is replaced in one step or left as it was.
///
/// # Errors
///
/// Returns an error if a path cannot be written, a part cannot be exported
/// or measured, or this program was built without STEP export.
pub fn export(out: &Path, expect: Option<&Path>, pieces: &[Piece]) -> Result<String, CliError> {
    files::check_target(out)?;
    if let Some(expect) = expect {
        files::check_target(expect)?;
        if files::same_place(out, expect)? {
            return Err(CliError::SamePlace(out.to_owned()));
        }
    }
    let time_stamp = time::stamp()?;

    let solids: Vec<_> = pieces.iter().map(|piece| piece.solid.to_mm()).collect();
    let parts: Vec<_> = pieces
        .iter()
        .zip(&solids)
        .map(|(piece, solid)| StepPart {
            name: piece.name,
            solid,
            placement: piece.placement,
        })
        .collect();
    let file = export_step(
        &parts,
        &StepHeader {
            time_stamp: &time_stamp,
        },
    )?;

    let expected = match expect {
        Some(_) => Some(expectations(pieces)?),
        None => None,
    };

    // Both files are written beside their places before either is moved
    // there, so a failure to write one leaves neither, and leaves what was
    // there as it was. This is why the export uses the two steps of
    // `kerf_io::write_beside` and not `kerf_io::write_in_one_step`.
    let step = kerf_io::write_beside(out, file.text.as_bytes())?;
    let expected = match (expect, expected) {
        (Some(expect), Some(expected)) => Some(kerf_io::write_beside(expect, expected.as_bytes())?),
        _ => None,
    };
    step.move_into_place()?;
    if let Some(expected) = expected {
        expected.move_into_place()?;
    }

    let mut line = format!("wrote {}:", out.display());
    for (index, part) in file.parts.iter().enumerate() {
        let separator = if index == 0 { "" } else { ";" };
        // Writing to a String cannot fail.
        let _ = write!(
            line,
            "{separator} \"{}\" {:.3} mm3, {} faces",
            part.name, part.volume_mm3, part.faces
        );
    }
    Ok(line)
}

/// What a file of `pieces` should hold, as the JSON document that
/// `verify_step.py` reads.
fn expectations(pieces: &[Piece]) -> Result<String, CliError> {
    let mut json = format!(
        "{{\n  \"rel_tol\": {VOLUME_TOLERANCE},\n  \"abs_tol_mm\": {LENGTH_TOLERANCE_MM},\n  \
         \"solids\": ["
    );
    for (index, piece) in pieces.iter().enumerate() {
        let measured = measure(piece.name, &piece.solid, &piece.placement)?;
        json.push_str(if index == 0 { "\n" } else { ",\n" });
        json.push_str(&entry(piece, &measured));
    }
    json.push_str("\n  ]\n}\n");
    Ok(json)
}

/// One part's entry in the document.
fn entry(piece: &Piece, measured: &Measured) -> String {
    let (lowest, highest) = measured.bounds_mm;
    let mut entry = format!(
        "    {{\n      \"name\": {},\n      \"volume_mm3\": {:?},\n      \"bbox_mm\": {},\n      \
         \"centre_of_mass_mm\": {},\n",
        json_text(piece.label),
        measured.volume_mm3,
        json_numbers(lowest.iter().chain(&highest)),
        json_numbers(&measured.centre_of_mass_mm),
    );
    if let Some(faces) = piece.faces {
        // Writing to a String cannot fail.
        let _ = writeln!(entry, "      \"faces\": {faces},");
    }
    // Every demo part is made of boxes, so every face of one is flat.
    entry.push_str("      \"all_flat\": true\n    }");
    entry
}

/// A list of numbers as JSON. The numbers are finite: [`measure`] returns
/// none that is not.
pub(crate) fn json_numbers<'a>(numbers: impl IntoIterator<Item = &'a f64>) -> String {
    let written: Vec<_> = numbers
        .into_iter()
        .map(|number| format!("{number:?}"))
        .collect();
    format!("[{}]", written.join(", "))
}

/// A text as JSON, with its quotation marks.
pub(crate) fn json_text(text: &str) -> String {
    let mut written = String::with_capacity(text.len() + 2);
    written.push('"');
    for character in text.chars() {
        match character {
            '"' => written.push_str("\\\""),
            '\\' => written.push_str("\\\\"),
            control if u32::from(control) < 0x20 => {
                // Writing to a String cannot fail.
                let _ = write!(written, "\\u{:04x}", u32::from(control));
            }
            other => written.push(other),
        }
    }
    written.push('"');
    written
}

#[cfg(test)]
mod tests {
    use kerf_core::demo;

    use super::*;
    use crate::demo::{Jointed, blank, second_leg_placement};

    fn close(found: f64, expected: f64, within: f64) -> bool {
        (found - expected).abs() <= within
    }

    #[test]
    fn a_text_is_written_as_json() {
        assert_eq!(json_text("Leg001"), "\"Leg001\"");
        assert_eq!(json_text("a \"b\" \\ c"), "\"a \\\"b\\\" \\\\ c\"");
        assert_eq!(json_text("tab\there"), "\"tab\\u0009here\"");
        assert_eq!(json_text("Tête"), "\"Tête\"");
    }

    #[test]
    fn numbers_are_written_so_that_they_read_back_the_same() {
        assert_eq!(json_numbers(&[-44.45, 0.0, 635.0]), "[-44.45, 0.0, 635.0]");
        assert_eq!(json_numbers(&[1e-7, 2_060_673.298]), "[1e-7, 2060673.298]");
    }

    /// The expectations for the plan's piece hold the plan's hand numbers
    /// (worked in `demo.rs`: 2,060,673.298 mm3, a box of 88.9 x 38.1 x 635,
    /// the centre of mass 309.47097 mm up the Z axis, 15 flat faces) and the
    /// plan's two tolerances.
    #[test]
    fn the_expectations_for_the_jointed_piece_are_the_plans_numbers() {
        let piece = Piece {
            name: "Demo part",
            label: "Demo part",
            solid: Jointed::PLAN.solid().unwrap(),
            placement: RigidMm::IDENTITY,
            faces: Jointed::PLAN.faces(),
        };
        let json: serde_json::Value =
            serde_json::from_str(&expectations(&[piece]).unwrap()).unwrap();

        assert_eq!(json["rel_tol"], 1e-6);
        assert_eq!(json["abs_tol_mm"], 0.001);
        let solids = json["solids"].as_array().unwrap();
        assert_eq!(solids.len(), 1);
        let solid = &solids[0];
        assert_eq!(solid["name"], "Demo part");
        assert_eq!(solid["faces"], 15);
        assert_eq!(solid["all_flat"], true);
        let volume = solid["volume_mm3"].as_f64().unwrap();
        assert!(
            close(volume, 2_060_673.298, 1e-9 * 2_060_673.298),
            "{volume}"
        );
        assert_eq!(
            solid["bbox_mm"],
            serde_json::json!([-44.45, -19.05, 0.0, 44.45, 19.05, 635.0])
        );
        let centre = solid["centre_of_mass_mm"].as_array().unwrap();
        assert_eq!(centre.len(), 3);
        assert!(close(centre[0].as_f64().unwrap(), 0.0, 1e-9));
        assert!(close(centre[1].as_f64().unwrap(), 0.0, 1e-9));
        assert!(close(centre[2].as_f64().unwrap(), 309.470_97, 1e-5));
    }

    /// Two parts of one name are expected under the two labels FreeCAD
    /// gives them, in order, and a part with no hand-counted faces has no
    /// "faces" entry.
    #[test]
    fn two_legs_are_expected_under_freecads_labels() {
        let leg = blank(demo::LENGTH).unwrap();
        let pieces = [
            Piece {
                name: "Leg",
                label: "Leg",
                solid: leg.clone(),
                placement: RigidMm::IDENTITY,
                faces: Some(6),
            },
            Piece {
                name: "Leg",
                label: "Leg001",
                solid: leg,
                placement: second_leg_placement(),
                faces: None,
            },
        ];
        let json: serde_json::Value =
            serde_json::from_str(&expectations(&pieces).unwrap()).unwrap();

        let solids = json["solids"].as_array().unwrap();
        assert_eq!(solids.len(), 2);
        assert_eq!(solids[0]["name"], "Leg");
        assert_eq!(solids[0]["faces"], 6);
        assert_eq!(solids[1]["name"], "Leg001");
        assert!(solids[1].get("faces").is_none());
        // 12 in along X is 304.8 mm (worked in `demo.rs`).
        let x = solids[1]["centre_of_mass_mm"][0].as_f64().unwrap();
        assert!(close(x, 304.8, 1e-9), "{x}");
    }
}
