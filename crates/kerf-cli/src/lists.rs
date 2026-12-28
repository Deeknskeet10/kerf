// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `cut-list`, `shopping-list`, `layout` and `export`: what a project is
//! taken to the shop with, and the files for other programs
//! (`docs/adr/0015-shop-lists-and-the-cutting-layout.md`,
//! `docs/adr/0016-files-for-other-programs.md`).
//!
//! The lists, their words and the bytes of every file are `kerf-io`'s.
//! This module opens the project, applies what the command line changes
//! for this run only, chooses the parts, and writes the files beside their
//! places before moving them there.

use std::fmt::Write as _;
use std::path::Path;

use clap::ValueEnum;
use kerf_core::{Command, Document, LayerId, Length, Saw, Units};
use kerf_geom::{Mesh, check_mesh, rigid_mm, solid_mesh};
use kerf_io::export::{self, Body};
use kerf_io::shop::{self, CutList, Plan, Scope, ShoppingList, table};
use kerf_joints::{Derived, Registry, derive};

use crate::error::CliError;
use crate::files;
use crate::step::{json_numbers, json_text};

/// The units a list is shown in, as the command line names them: the
/// words a project file uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum UnitsArg {
    /// Inches, to the nearest 1/64: 55 1/2".
    FractionalInches,
    /// Inches, to four places: 55.5".
    DecimalInches,
    /// Millimetres, to three places.
    Millimetres,
}

impl From<UnitsArg> for Units {
    fn from(units: UnitsArg) -> Self {
        match units {
            UnitsArg::FractionalInches => Self::FractionalInches,
            UnitsArg::DecimalInches => Self::DecimalInches,
            UnitsArg::Millimetres => Self::Millimetres,
        }
    }
}

/// A switch, as the command line writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Switch {
    /// On.
    On,
    /// Off.
    Off,
}

/// What the command line changes for this run only. The project file is
/// not changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Run {
    /// The layers to list, by name. None means every part.
    pub layers: Vec<String>,
    /// The units to show the lists in.
    pub units: Option<UnitsArg>,
    /// The width of the saw's blade.
    pub blade: Option<Length>,
    /// Whether the layout leaves a blade's width for every cut.
    pub allow_blade: Option<Switch>,
}

/// The project at `file` with `run`'s changes applied, and the parts the
/// lists cover.
fn open(file: &Path, run: &Run) -> Result<(Document, Scope), CliError> {
    let mut document = kerf_io::load(file)?;
    let mut changes = Vec::new();
    if let Some(units) = run.units {
        changes.push(Command::SetUnits(units.into()));
    }
    if run.blade.is_some() || run.allow_blade.is_some() {
        let saw = document.saw();
        changes.push(Command::SetSaw(Saw {
            kerf: run.blade.unwrap_or(saw.kerf),
            allow_kerf: run
                .allow_blade
                .map_or(saw.allow_kerf, |switch| switch == Switch::On),
        }));
    }
    for change in changes {
        // The copy is this run's own and is never saved. The document
        // refuses a blade wider than it allows, in its own words.
        document
            .apply(change)
            .map_err(|refused| CliError::Refused(refused.to_string()))?;
    }
    let scope = scope(&document, file, &run.layers)?;
    Ok((document, scope))
}

/// Every layer that has a name in `names`, or the whole project for none.
fn scope(document: &Document, file: &Path, names: &[String]) -> Result<Scope, CliError> {
    if names.is_empty() {
        return Ok(Scope::Project);
    }
    let mut layers: Vec<LayerId> = Vec::new();
    for name in names {
        let named: Vec<LayerId> = document
            .layers()
            .iter()
            .filter(|layer| &layer.name == name)
            .map(|layer| layer.id)
            .collect();
        if named.is_empty() {
            let known: Vec<String> = document
                .layers()
                .iter()
                .map(|layer| format!("{:?}", layer.name))
                .collect();
            return Err(CliError::NoSuchLayerOf {
                file: file.to_owned(),
                name: name.clone(),
                known: known.join(", "),
            });
        }
        for id in named {
            if !layers.contains(&id) {
                layers.push(id);
            }
        }
    }
    Ok(Scope::Layers(layers))
}

/// The three lists of `document` over `scope`.
fn lists(document: &Document, scope: &Scope) -> (Derived, CutList, Plan, ShoppingList) {
    let derived = derive(document, &Registry::builtin());
    let list = shop::cut_list(document, &derived, scope);
    let plan = shop::plan(document, &derived, scope);
    let shopping = shop::shopping_list(document, &plan);
    (derived, list, plan, shopping)
}

/// Checks that a file a command is to write may be written: it is not a
/// project by its name, its folder is there, and it is not the project.
fn check_output(project: &Path, out: &Path) -> Result<(), CliError> {
    files::check_output_target(out)?;
    if files::same_place(project, out)? {
        return Err(CliError::OverItsProject(out.to_owned()));
    }
    Ok(())
}

/// Says `listed`, and where a CSV was asked for, writes `csv` there and
/// says so on one more line.
fn with_csv(
    listed: String,
    csv: Option<&Path>,
    what: &str,
    text: impl FnOnce() -> String,
) -> Result<String, CliError> {
    let Some(out) = csv else {
        return Ok(listed);
    };
    kerf_io::write_in_one_step(out, text().as_bytes())?;
    Ok(format!(
        "{listed}\n\nwrote {}: {what} as CSV",
        out.display()
    ))
}

/// `cut-list`: the cut list as text, and as CSV where asked.
///
/// # Errors
///
/// The project cannot be opened, a layer is not in it, a change is
/// refused, or the CSV cannot be written.
pub fn cut_list(project: &Path, run: &Run, csv: Option<&Path>) -> Result<String, CliError> {
    if let Some(out) = csv {
        check_output(project, out)?;
    }
    let (document, scope) = open(project, run)?;
    let (_, list, _, _) = lists(&document, &scope);
    let listed = table::plain_text(&table::cut_list(&document, &list));
    with_csv(listed, csv, "the cut list", || {
        shop::csv::cut_list_csv(&document, &list)
    })
}

/// `shopping-list`: the shopping list as text, and as CSV where asked.
///
/// # Errors
///
/// As [`cut_list`].
pub fn shopping_list(project: &Path, run: &Run, csv: Option<&Path>) -> Result<String, CliError> {
    if let Some(out) = csv {
        check_output(project, out)?;
    }
    let (document, scope) = open(project, run)?;
    let (_, _, plan, shopping) = lists(&document, &scope);
    let listed = table::plain_text(&table::shopping_list(&document, &plan, &shopping));
    with_csv(listed, csv, "the shopping list", || {
        shop::csv::shopping_list_csv(&document, &shopping)
    })
}

/// `layout`: the cutting layout in words.
///
/// # Errors
///
/// The project cannot be opened, a layer is not in it, or a change is
/// refused.
pub fn layout(project: &Path, run: &Run) -> Result<String, CliError> {
    let (document, scope) = open(project, run)?;
    let (_, _, plan, shopping) = lists(&document, &scope);
    Ok(table::layout_text(&table::layout(
        &document, &plan, &shopping,
    )))
}

/// The kinds of file `export` writes, by the ending of the name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Pdf,
    Stl,
    ThreeMf,
}

/// The endings `export` knows, as its errors list them.
const ENDINGS: &str = ".pdf, .stl, .3mf (and .step and .stp, which are not offered yet)";

/// The kind of file `out` names, by its ending in small or capital
/// letters.
fn kind(out: &Path) -> Result<Kind, CliError> {
    let ending = out
        .extension()
        .and_then(|ending| ending.to_str())
        .map(str::to_ascii_lowercase);
    match ending.as_deref() {
        Some("pdf") => Ok(Kind::Pdf),
        Some("stl") => Ok(Kind::Stl),
        Some("3mf") => Ok(Kind::ThreeMf),
        Some("step" | "stp") => Err(CliError::NoStepYet(out.to_owned())),
        _ => Err(CliError::UnknownEnding {
            file: out.to_owned(),
            known: ENDINGS,
        }),
    }
}

/// How far FreeCAD's reading of a model file may be from the figures
/// `--expect` writes. FreeCAD holds a mesh's corners as 32-bit floats,
/// about seven digits: a corner 2 m from the origin moves by up to
/// 0.0001 mm. It sums a volume about the origin from those corners, and
/// for a thin part far from it, such as the edging of the reference bench
/// 600 mm out, that came to 2.6 parts in 100,000 when this was set.
const VOLUME_TOLERANCE: &str = "1e-4";
/// See [`VOLUME_TOLERANCE`].
const LENGTH_TOLERANCE_MM: &str = "0.001";

/// One part of the model: its name, and its finished mesh where it
/// stands.
struct Placed {
    name: String,
    mesh: Mesh,
    unsure: bool,
}

/// Every part in `scope`, in the document's order, as its finished solid
/// meshed by the default kernel and placed where it stands.
fn placed(document: &Document, derived: &Derived, scope: &Scope) -> Result<Vec<Placed>, CliError> {
    let mut found = Vec::new();
    for part in document.parts().iter().filter(|part| scope.covers(part)) {
        let named = || shop::words::part(document, part.id);
        let shaped = derived
            .parts
            .get(&part.id)
            .ok_or_else(|| CliError::NoModel {
                part: named(),
                why: "it could not be worked out".to_owned(),
            })?;
        let mesh = solid_mesh(&shaped.solid).map_err(|error| CliError::NoModel {
            part: named(),
            why: error.to_string(),
        })?;
        if mesh.is_empty() {
            return Err(CliError::NoModel {
                part: named(),
                why: "nothing is left of it".to_owned(),
            });
        }
        found.push(Placed {
            name: part.name.clone(),
            mesh: mesh.placed(&rigid_mm(&part.placement)),
            unsure: shaped.unsure,
        });
    }
    Ok(found)
}

/// `export`: the three lists as a PDF, or the model as STL or 3MF, written
/// to `out`; and for a model, where asked, what the file should hold to
/// `expect`.
///
/// # Errors
///
/// The ending is not one `export` writes, a file cannot be written or is
/// the project, the project cannot be opened, a layer is not in it, a
/// change is refused, or a part's finished solid cannot be worked out.
pub fn export(
    project: &Path,
    out: &Path,
    run: &Run,
    expect: Option<&Path>,
) -> Result<String, CliError> {
    let kind = kind(out)?;
    check_output(project, out)?;
    if let Some(expect) = expect {
        if kind == Kind::Pdf {
            return Err(CliError::ExpectForAModel);
        }
        check_output(project, expect)?;
        if files::same_place(out, expect)? {
            return Err(CliError::SameFile(out.to_owned()));
        }
    }
    let (document, scope) = open(project, run)?;
    let (derived, list, plan, shopping) = lists(&document, &scope);
    if kind == Kind::Pdf {
        let title = project
            .file_stem()
            .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
        let bytes = export::lists_pdf(&document, &title, &list, &plan, &shopping)?;
        kerf_io::write_in_one_step(out, &bytes)?;
        return Ok(format!(
            "wrote {}: the cut list, the shopping list and the cutting layout of {}",
            out.display(),
            shop::words::parts_count(list.quantity())
        ));
    }

    let parts = placed(&document, &derived, &scope)?;
    let bodies: Vec<Body<'_>> = parts
        .iter()
        .map(|part| Body {
            name: &part.name,
            mesh: &part.mesh,
        })
        .collect();
    let bytes = match kind {
        Kind::Stl => export::stl(&bodies)?,
        _ => export::three_mf(&bodies)?,
    };
    let expected = expect.map(|_| expectations(&parts));
    // Both files are written beside their places before either is moved,
    // so that a failure leaves neither.
    let model = kerf_io::write_beside(out, &bytes)?;
    let figures = match (expect, &expected) {
        (Some(expect), Some(text)) => Some(kerf_io::write_beside(expect, text.as_bytes())?),
        _ => None,
    };
    model.move_into_place()?;
    if let Some(figures) = figures {
        figures.move_into_place()?;
    }

    let mut line = format!(
        "wrote {}: {} as finished solids where they stand",
        out.display(),
        shop::words::parts_count(parts.len())
    );
    if kind == Kind::Stl {
        line.push_str(", as one body of separate shells, in millimetres");
    }
    line.push_str(", at zero fit clearance");
    let unsure = parts.iter().filter(|part| part.unsure).count();
    if unsure > 0 {
        let _ = write!(
            line,
            "; {} with a joint that does not fit, so not cut for it",
            shop::words::parts_count(unsure)
        );
    }
    if let Some(expect) = expect {
        let _ = write!(line, "; what it should hold is in {}", expect.display());
    }
    Ok(line)
}

/// What a model file of `parts` should hold, for `nix/check-model-files.sh`:
/// each part's name, volume and box as `kerf-geom` measures its mesh, and
/// the whole model's volume, with the tolerances FreeCAD is held to.
fn expectations(parts: &[Placed]) -> String {
    let mut json = format!(
        "{{\n  \"rel_tol\": {VOLUME_TOLERANCE},\n  \"abs_tol_mm\": {LENGTH_TOLERANCE_MM},\n  \
         \"bodies\": ["
    );
    let mut total = 0.0;
    for (index, part) in parts.iter().enumerate() {
        let report = check_mesh(&part.mesh);
        total += report.volume_mm3;
        // A placed mesh that `solid_mesh` made has corners in use, all
        // finite; were it not so, the box is written as nothing.
        let (lowest, highest) = part.mesh.bounds().unwrap_or(([0.0; 3], [0.0; 3]));
        json.push_str(if index == 0 { "\n" } else { ",\n" });
        let _ = write!(
            json,
            "    {{\"name\": {}, \"volume_mm3\": {:?}, \"bbox_mm\": {}, \"closed\": {}, \
             \"shells\": {}, \"triangles\": {}}}",
            json_text(&part.name),
            report.volume_mm3,
            json_numbers(lowest.iter().chain(&highest)),
            report.is_valid(),
            report.bodies,
            part.mesh.triangles.len()
        );
    }
    let _ = write!(json, "\n  ],\n  \"total_volume_mm3\": {total:?}\n}}\n");
    json
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// A part the kernel cannot work out is named, with its number, and
    /// the line says nothing was written.
    #[test]
    fn a_part_with_no_shape_is_named() {
        let error = CliError::NoModel {
            part: "Leg (part 1)".to_owned(),
            why: "nothing is left of it".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "nothing was written: the shape of Leg (part 1) cannot be worked out: nothing is \
             left of it"
        );
    }

    #[test]
    fn the_ending_chooses_the_file() {
        assert_eq!(kind(Path::new("a.pdf")).unwrap(), Kind::Pdf);
        assert_eq!(kind(Path::new("a.PDF")).unwrap(), Kind::Pdf);
        assert_eq!(kind(Path::new("a.stl")).unwrap(), Kind::Stl);
        assert_eq!(kind(Path::new("a.3MF")).unwrap(), Kind::ThreeMf);
        assert!(matches!(
            kind(Path::new("a.step")),
            Err(CliError::NoStepYet(_))
        ));
        assert!(matches!(
            kind(Path::new("a.stp")),
            Err(CliError::NoStepYet(_))
        ));
        assert!(matches!(
            kind(Path::new("a.obj")),
            Err(CliError::UnknownEnding { .. })
        ));
        assert!(matches!(
            kind(Path::new("model")),
            Err(CliError::UnknownEnding { .. })
        ));
    }
}
