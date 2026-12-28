// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What an export says of itself, in the style of
//! [`crate::shop::words`]: after writing, what the file holds; before it,
//! why nothing was written; and the title a PDF of lists gets when it does
//! not cover the whole project. The app and the command line both say it
//! from here, so that they say the same.

use kerf_core::Document;

use crate::shop::Scope;
use crate::shop::words::parts_count;

/// A model file: binary STL or 3MF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelFile {
    /// Binary STL: one body of separate shells, in millimetres.
    Stl,
    /// 3MF: one object for each part, named.
    ThreeMf,
}

/// What a model file holds, as whole sentences: `22 parts in their
/// assembled positions, in millimetres, with no fit clearance: joined faces
/// touch, so add clearance in your slicer or CAM program before cutting or
/// printing.`, and where any part's joint does not fit, ` 1 part with a
/// joint that does not fit is not cut for it.`
///
/// Both files hold each part as a finished solid; an STL holds them all as
/// one body of separate shells, with no names, and a 3MF as one named
/// object each. The sentence is the same for both, so the kind of file
/// does not change it.
#[must_use]
pub fn model_written(_file: ModelFile, parts: usize, unsure: usize) -> String {
    let placed = if parts == 1 {
        "1 part in its assembled position".to_owned()
    } else {
        format!("{parts} parts in their assembled positions")
    };
    let mut said = format!(
        "{placed}, in millimetres, with no fit clearance: joined faces touch, so add clearance \
         in your slicer or CAM program before cutting or printing."
    );
    if unsure > 0 {
        let are = if unsure == 1 { "is" } else { "are" };
        said.push_str(&format!(
            " {} with a joint that does not fit {are} not cut for it.",
            parts_count(unsure)
        ));
    }
    said
}

/// What to say of a model file besides what it holds, as a sentence of
/// its own. For an STL, [`TOUCHING_PARTS`]; for a 3MF, nothing.
#[must_use]
pub const fn model_note(file: ModelFile) -> Option<&'static str> {
    match file {
        ModelFile::Stl => Some(TOUCHING_PARTS),
        ModelFile::ThreeMf => None,
    }
}

/// Why parts can run together in an STL: at zero fit clearance a tenon's
/// faces lie on its mortise's, and an STL keeps no part apart from
/// another (ADR 0016).
pub const TOUCHING_PARTS: &str = "Parts touch where they are joined, so some programs will merge \
     them into one solid. Use 3MF to keep the parts separate.";

/// What a PDF of the lists holds: `the cut list, the shopping list and the
/// cutting layout of 22 parts`.
#[must_use]
pub fn lists_written(parts: usize) -> String {
    format!(
        "the cut list, the shopping list and the cutting layout of {}",
        parts_count(parts)
    )
}

/// Why no model file was written: `nothing was written: the shape of Leg
/// (part 1) cannot be worked out: nothing is left of it`. `part` is the
/// part by name and number, as [`crate::shop::words::part`] gives it;
/// `why` is [`NOT_WORKED_OUT`], [`NOTHING_LEFT`] or the kernel's own
/// words.
#[must_use]
pub fn no_shape(part: &str, why: &str) -> String {
    format!("nothing was written: the shape of {part} cannot be worked out: {why}")
}

/// [`no_shape`] where the joints gave the part no solid.
pub const NOT_WORKED_OUT: &str = "it could not be worked out";
/// [`no_shape`] where the joints cut all of the part away.
pub const NOTHING_LEFT: &str = "nothing is left of it";

/// The title of a PDF of the lists of `scope`, so that a printed list
/// says what it leaves out: the project's name for the whole project;
/// `reference-bench, layer Top only` or `reference-bench, layers Top and
/// Base only` for chosen layers, by their names; `reference-bench,
/// selected parts only` for chosen parts.
#[must_use]
pub fn lists_title(document: &Document, project: &str, scope: &Scope) -> String {
    match scope {
        Scope::Project => project.to_owned(),
        Scope::Parts(_) => format!("{project}, selected parts only"),
        Scope::Layers(ids) => {
            let names: Vec<String> = ids
                .iter()
                .map(|id| {
                    document
                        .layer(*id)
                        .map_or_else(|| format!("layer {}", id.get()), |layer| layer.name.clone())
                })
                .collect();
            match names.as_slice() {
                [] => format!("{project}, no layers"),
                [one] => format!("{project}, layer {one} only"),
                [rest @ .., last] => {
                    format!("{project}, layers {} and {last} only", rest.join(", "))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use kerf_core::{LayerId, PartId};

    use super::*;

    const SAMPLE: &str = include_str!("../../../../samples/reference-bench.kerf");

    #[test]
    fn a_model_file_says_what_it_holds() {
        assert_eq!(
            model_written(ModelFile::Stl, 22, 0),
            "22 parts in their assembled positions, in millimetres, with no fit clearance: \
             joined faces touch, so add clearance in your slicer or CAM program before cutting \
             or printing."
        );
        assert_eq!(
            model_written(ModelFile::ThreeMf, 1, 1),
            "1 part in its assembled position, in millimetres, with no fit clearance: \
             joined faces touch, so add clearance in your slicer or CAM program before cutting \
             or printing. 1 part with a joint that does not fit is not cut for it."
        );
        assert!(
            model_written(ModelFile::Stl, 3, 2)
                .ends_with(" 2 parts with a joint that does not fit are not cut for it.")
        );
        assert_eq!(
            TOUCHING_PARTS,
            "Parts touch where they are joined, so some programs will merge them into one \
             solid. Use 3MF to keep the parts separate."
        );
        assert_eq!(model_note(ModelFile::Stl), Some(TOUCHING_PARTS));
        assert_eq!(model_note(ModelFile::ThreeMf), None);
        assert_eq!(
            lists_written(22),
            "the cut list, the shopping list and the cutting layout of 22 parts"
        );
        assert_eq!(
            no_shape("Leg (part 1)", NOTHING_LEFT),
            "nothing was written: the shape of Leg (part 1) cannot be worked out: nothing is \
             left of it"
        );
    }

    /// The bench's layers are Base (1) and Top (2).
    #[test]
    fn a_list_of_less_than_the_project_says_so_in_its_title() {
        let document = crate::from_text(SAMPLE).unwrap();
        let title = |scope: &Scope| lists_title(&document, "reference-bench", scope);
        assert_eq!(title(&Scope::Project), "reference-bench");
        assert_eq!(
            title(&Scope::Layers(vec![LayerId::new(2)])),
            "reference-bench, layer Top only"
        );
        assert_eq!(
            title(&Scope::Layers(vec![LayerId::new(2), LayerId::new(1)])),
            "reference-bench, layers Top and Base only"
        );
        assert_eq!(
            title(&Scope::Layers(vec![
                LayerId::new(1),
                LayerId::new(2),
                LayerId::new(9)
            ])),
            "reference-bench, layers Base, Top and layer 9 only"
        );
        assert_eq!(
            title(&Scope::Parts(vec![PartId::new(1)])),
            "reference-bench, selected parts only"
        );
    }
}
