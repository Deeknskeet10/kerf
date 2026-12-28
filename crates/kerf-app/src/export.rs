// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The lists as PDF and the model as 3MF or STL, worked out and written on
//! the worker.
//!
//! What is exported is the project as it stood when the export was asked
//! for: the document, what was derived from it and the lists are copied
//! then, and the work is handed to the worker as one errand. A change made
//! while it runs does not reach the file, and what the window says when it
//! is done is of the copy.
//!
//! A part's mesh is the one the view already holds where the shaper has
//! worked it out for the solid as it stands; any other is worked out on
//! the worker, by the same `solid_mesh`, so the bytes are the same either
//! way. Every part, its order, a part with no shape and the words said are
//! as `kerf-cli export` has them, from the same `kerf_io::export`, so the
//! two never disagree.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use kerf_core::Document;
use kerf_geom::{Mesh, Solid};
use kerf_io::export::{self, Body, ModelPart, words::ModelFile};
use kerf_io::shop::Scope;
use kerf_joints::Derived;

use crate::shop::{Lists, Saved};

/// The work of an export, to run on the worker: what to say once it is
/// written, or why nothing was.
pub type Work = Box<dyn FnOnce() -> Result<String, String> + Send>;

/// The file's name, as the window says it.
fn named(file: &Path) -> String {
    file.file_name().map_or_else(
        || file.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Writes `bytes` to `file` whole, or leaves nothing there.
fn write(file: &Path, bytes: &[u8]) -> Result<(), String> {
    kerf_io::write_in_one_step(file, bytes).map_err(|error| error.to_string())
}

/// The three lists of the copy `lists` as a PDF titled `title`, written to
/// `file`.
pub fn lists(document: Document, title: String, lists: Lists, file: PathBuf) -> Work {
    Box::new(move || {
        let bytes = export::lists_pdf(&document, &title, &lists.cut, &lists.plan, &lists.shopping)
            .map_err(|error| error.to_string())?;
        write(&file, &bytes)?;
        Ok(format!(
            "Wrote {}: {}.",
            named(&file),
            export::words::lists_written(lists.cut.quantity())
        ))
    })
}

/// The meshes the shaper holds for the solids of `derived`, for the
/// errand to take instead of working them out again.
#[must_use]
pub fn kept_meshes(
    derived: &Derived,
    kept: impl Fn(&Solid) -> Option<Arc<Mesh>>,
) -> HashMap<Solid, Arc<Mesh>> {
    derived
        .parts
        .values()
        .filter_map(|shaped| kept(&shaped.solid).map(|mesh| (shaped.solid.clone(), mesh)))
        .collect()
}

/// Every part of `document`, in its order, as its finished solid where it
/// stands, written to `file` as `saved` says: 3MF or STL.
pub fn model(
    document: Document,
    derived: Derived,
    kept: HashMap<Solid, Arc<Mesh>>,
    saved: Saved,
    file: PathBuf,
) -> Work {
    Box::new(move || {
        let kind = if saved == Saved::Stl {
            ModelFile::Stl
        } else {
            ModelFile::ThreeMf
        };
        // Every part, whatever the lists cover (ADR 0016), as the command
        // line has them, with the meshes the view already holds.
        let parts = export::model_parts(&document, &derived, &Scope::Project, |solid| {
            kept.get(solid).map(|mesh| &**mesh)
        })
        .map_err(|error| error.to_string())?;
        let bodies: Vec<Body<'_>> = parts.iter().map(ModelPart::body).collect();
        let bytes = match kind {
            ModelFile::Stl => export::stl(&bodies),
            ModelFile::ThreeMf => export::three_mf(&bodies),
        }
        .map_err(|error| error.to_string())?;
        write(&file, &bytes)?;
        let unsure = parts.iter().filter(|part| part.unsure).count();
        let mut said = format!(
            "Wrote {}: {}.",
            named(&file),
            export::words::model_written(kind, parts.len(), unsure)
        );
        if let Some(note) = export::words::model_note(kind) {
            said.push(' ');
            said.push_str(note);
        }
        Ok(said)
    })
}
