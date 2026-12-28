// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The files Kerf writes for other programs
//! (`docs/adr/0016-files-for-other-programs.md`): the model as binary STL
//! and as 3MF, and the three lists as one PDF to print. The CSV of the
//! lists is [`crate::shop::csv`].
//!
//! Each function here makes the bytes and nothing else. The app and the
//! command line choose where they go and write them in one step
//! ([`crate::write_in_one_step`]). The same input always gives the same
//! bytes: no file holds the time it was written, a user's name, a machine's
//! name or a random number.
//!
//! The model files are handed meshes that `kerf-geom` has made and placed,
//! in millimetres in the project's frame. This crate does no geometry on
//! them and names no kernel: it checks that the numbers can be written, and
//! writes them.
//!
//! What an export says of itself, after writing or in refusing, is
//! [`words`].

use kerf_geom::Mesh;

mod model;
mod pdf;
mod stl;
mod three_mf;
pub mod words;

pub use model::{ModelPart, model_parts};
pub use pdf::lists_pdf;
pub use stl::stl;
pub use three_mf::three_mf;

/// One part for a model file: its name and its finished mesh where it
/// stands in the project, in millimetres.
#[derive(Debug, Clone, Copy)]
pub struct Body<'a> {
    /// The part's name, as the user gave it.
    pub name: &'a str,
    /// The finished solid's mesh, placed where the part stands.
    pub mesh: &'a Mesh,
}

/// Why a file for another program could not be made. Nothing is written
/// when one of these is returned.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ExportError {
    /// The part's mesh has no triangles: nothing is left of it.
    #[error("the part \"{name}\" has no shape to write: nothing is left of it")]
    Empty {
        /// The part.
        name: String,
    },
    /// A corner of the part's mesh is not a number that can be written.
    #[error("the part \"{name}\" cannot be written: a corner of its shape is not a finite number")]
    NotFinite {
        /// The part.
        name: String,
    },
    /// A triangle names a corner the mesh does not have.
    #[error(
        "the part \"{name}\" cannot be written: a triangle names corner {index}, and its shape \
         has {corners}"
    )]
    NoSuchCorner {
        /// The part.
        name: String,
        /// The corner named.
        index: u32,
        /// How many corners there are.
        corners: usize,
    },
    /// More triangles than an STL file can count.
    #[error("the model has {count} triangles, more than an STL file can count (4,294,967,295)")]
    TooManyTriangles {
        /// How many there are.
        count: usize,
    },
    /// The model's file would be larger than this computer can hold in
    /// memory.
    #[error(
        "the model has {count} triangles, too many to hold in memory as one \
         file"
    )]
    TooLarge {
        /// How many triangles there are.
        count: usize,
    },
    /// A name holds a character XML cannot hold: a control character, or
    /// U+FFFE or U+FFFF.
    #[error(
        "the part \"{}\" cannot be written: its name holds a character XML cannot hold",
        .name.escape_debug()
    )]
    ControlCharacter {
        /// The part.
        name: String,
    },
    /// The zip library refused to write the 3MF archive.
    #[error("the 3MF file cannot be made: {0}")]
    Zip(String),
    /// The PDF library refused to write the lists.
    #[error("the PDF cannot be made: {0}")]
    Pdf(String),
    /// A part whose finished solid cannot be worked out, so no model file
    /// is written: the joints gave it none, the kernel could not mesh it,
    /// or nothing is left of it.
    #[error("{}", words::no_shape(.part, .why))]
    NoShape {
        /// The part, by name and number.
        part: String,
        /// Why: [`words::NOT_WORKED_OUT`], [`words::NOTHING_LEFT`] or the
        /// kernel's own words.
        why: String,
    },
}

/// `body`'s mesh, after checking that it has triangles, that every corner
/// is finite (3MF writes every corner, also one no triangle uses) and that
/// every triangle names corners that are there.
fn checked<'a>(body: &Body<'a>) -> Result<&'a Mesh, ExportError> {
    let mesh = body.mesh;
    if mesh.triangles.is_empty() {
        return Err(ExportError::Empty {
            name: body.name.to_owned(),
        });
    }
    if !mesh
        .positions
        .iter()
        .flatten()
        .all(|value| value.is_finite())
    {
        return Err(ExportError::NotFinite {
            name: body.name.to_owned(),
        });
    }
    if let Some(&index) = mesh
        .triangles
        .iter()
        .flatten()
        .find(|index| **index as usize >= mesh.positions.len())
    {
        return Err(ExportError::NoSuchCorner {
            name: body.name.to_owned(),
            index,
            corners: mesh.positions.len(),
        });
    }
    Ok(mesh)
}
