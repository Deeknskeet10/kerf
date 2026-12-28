// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Why a command failed.

use std::io;
use std::path::PathBuf;

/// Why a command failed. Each is shown as one line and ends the program
/// with exit status 1.
#[derive(Debug, thiserror::Error)]
pub enum CliError {
    /// The stock catalogue built into the program does not load.
    #[error("the built-in stock catalogue cannot be read: {0}")]
    Catalog(#[from] kerf_catalog::CatalogError),
    /// The catalogue has no stock of this name.
    #[error("the stock catalogue has no \"{0}\"")]
    NoSuchStock(&'static str),
    /// A size that cannot make a part: zero, or out of reach.
    #[error("the part cannot be built: {0}")]
    Solid(#[from] kerf_geom::SolidError),
    /// Two lengths whose sum does not fit.
    #[error("the part cannot be built: its lengths add up to more than Kerf can hold")]
    TooLong,
    /// The boolean kernel could not work the part out.
    #[error("the part's shape cannot be worked out: {0}")]
    Kernel(#[from] kerf_geom::KernelError),
    /// Nothing is left of a part that was to be drawn or measured.
    #[error("nothing is left of the part \"{0}\"")]
    NothingLeft(&'static str),
    /// The picture could not be drawn.
    #[error("the picture cannot be drawn: {0}")]
    Render(#[from] kerf_render::RenderError),
    /// The picture could not be turned into a PNG.
    #[error("the picture cannot be written as a PNG: {0}")]
    Png(#[from] png::EncodingError),
    /// The STEP file could not be made.
    #[error("{0}")]
    Step(#[from] kerf_step::StepError),
    /// A project could not be opened, or a file could not be written. The
    /// message is `kerf-io`'s own: it names the file, and for a fault in a
    /// project the line the fault is on.
    #[error("{0}")]
    Project(#[from] kerf_io::ProjectError),
    /// A part of a project has no shape to draw.
    #[error("cannot draw {}: {source}", .file.display())]
    NoShape {
        /// The project.
        file: PathBuf,
        /// The part, and why it has no shape.
        source: kerf_render::NoShape,
    },
    /// `shot --hide` or `--ghost` with no project: the demo part has no
    /// layers and no parts to leave out.
    #[error("--hide and --ghost need a project to draw; the demo part has no layers or parts")]
    NothingToHide,
    /// `shot --hide` names a layer the project does not have.
    #[error("{} has no layer named {name:?}", .file.display())]
    NoSuchLayer {
        /// The project.
        file: PathBuf,
        /// The name asked for.
        name: String,
    },
    /// `shot --ghost` names a part the project does not have.
    #[error("{} has no part named {name:?}", .file.display())]
    NoSuchPart {
        /// The project.
        file: PathBuf,
        /// The name asked for.
        name: String,
    },
    /// `joint-shot` names a kind of joint the registry does not have.
    #[error("there is no joint \"{key}\"; the joints are: {known}")]
    NoKind {
        /// The key asked for.
        key: String,
        /// The keys there are, in the registry's order.
        known: String,
    },
    /// `joint-shot` asks for a case the kind does not have.
    #[error("the joint \"{key}\" has cases 1 to {count}, and there is no case {asked}")]
    NoCase {
        /// The kind.
        key: String,
        /// How many cases it has.
        count: usize,
        /// The case asked for.
        asked: usize,
    },
    /// The case `joint-shot` was to draw does not fit: a mistake in the
    /// kind's cases.
    #[error("case {number} of \"{key}\" does not fit: {why}")]
    CaseDoesNotFit {
        /// The kind.
        key: String,
        /// The case.
        number: usize,
        /// Its reason, as text.
        why: String,
    },
    /// `joint-shot --apart` is less than nothing.
    #[error("--apart cannot be less than nothing")]
    BackwardsApart,
    /// `joint-shot --apart` is so far that where the parts would stand, or
    /// how far they would be from each other, does not fit in a length.
    #[error("--apart is too far: the parts would be pulled further than Kerf can hold")]
    TooFarApart,
    /// The made-up project `timings` builds could not be built: a fault in
    /// this program, said in the words of whatever refused it.
    #[error("the made-up project for the timings cannot be built: {0}")]
    MadeUp(String),
    /// `validate --strict` found something to say about the project. The
    /// warnings themselves are on standard output.
    #[error("{} has {}, and --strict allows none", .file.display(), warnings(*.count))]
    Warnings {
        /// The project.
        file: PathBuf,
        /// How many warnings there are. More than none.
        count: usize,
    },
    /// `SOURCE_DATE_EPOCH` is set to something that is not a time.
    #[error(
        "SOURCE_DATE_EPOCH is \"{0}\", which is not a whole number of seconds since 1970 \
         that falls before the year 10000"
    )]
    BadEpoch(String),
    /// The folder a file was to go into does not exist.
    #[error("cannot write {}: the folder {} does not exist", .file.display(), .folder.display())]
    NoSuchFolder {
        /// The file that was to be written.
        file: PathBuf,
        /// The folder it was to go into.
        folder: PathBuf,
    },
    /// What a file was to go into is there, and is not a folder.
    #[error("cannot write {}: {} is not a folder", .file.display(), .folder.display())]
    NotAFolder {
        /// The file that was to be written.
        file: PathBuf,
        /// What it was to go into.
        folder: PathBuf,
    },
    /// The path a file was to be written to is a folder.
    #[error("cannot write {}: it is a folder", .0.display())]
    IsAFolder(PathBuf),
    /// Two files a command was to write are one file.
    #[error(
        "cannot write {}: the STEP file and the file for --expect are the same file",
        .0.display()
    )]
    SamePlace(PathBuf),
    /// A picture was to be written to a file that is a project by its name.
    /// `shot bench.kerf`, with the picture's file forgotten, would
    /// otherwise replace the project with a picture of the demo part.
    #[error(
        "cannot write {}: its name says it is a Kerf project, and the picture would replace \
         it. The picture's file comes last: kerf-cli shot [PROJECT] <OUT>",
        .0.display()
    )]
    NamedAsAProject(PathBuf),
    /// A picture was to be written over the project it is a picture of.
    #[error(
        "cannot write {}: it is the project that was to be drawn, and the picture would \
         replace it",
        .0.display()
    )]
    OverTheProject(PathBuf),
    /// A file was to be written where a project is kept, by its name.
    #[error(
        "cannot write {}: its name says it is a Kerf project, and a list or a model is never \
         written over one",
        .0.display()
    )]
    NotOverAProject(PathBuf),
    /// A file was to be written over the project it is made from.
    #[error(
        "cannot write {}: it is the project the file is made from, and would replace it",
        .0.display()
    )]
    OverItsProject(PathBuf),
    /// A change the command line asked for, refused by the document in its
    /// own words, such as a blade wider than a saw cuts.
    #[error("{0}")]
    Refused(String),
    /// `--layer` names a layer the project does not have.
    #[error("{} has no layer named {name:?}; its layers are {known}", .file.display())]
    NoSuchLayerOf {
        /// The project.
        file: PathBuf,
        /// The name asked for.
        name: String,
        /// The names it has, each in quotation marks.
        known: String,
    },
    /// `export` to a STEP file.
    #[error(
        "cannot write {}: STEP export is not offered yet; docs/adr/0004-step-route.md says why \
         and what it waits for",
        .0.display()
    )]
    NoStepYet(PathBuf),
    /// `export` to a name whose ending says no file it writes.
    #[error("cannot write {}: export writes files whose names end in {known}", .file.display())]
    UnknownEnding {
        /// The file asked for.
        file: PathBuf,
        /// The endings known.
        known: &'static str,
    },
    /// A part whose finished solid cannot be worked out, so the model
    /// cannot be written.
    #[error("nothing was written: the shape of {part} cannot be worked out: {why}")]
    NoModel {
        /// The part, by name and number.
        part: String,
        /// Why.
        why: String,
    },
    /// `export --expect` for a PDF.
    #[error("--expect is for a model file, one whose name ends in .stl or .3mf")]
    ExpectForAModel,
    /// `export --expect` names the file the model is to go to.
    #[error(
        "cannot write {}: the model and the file for --expect are the same file",
        .0.display()
    )]
    SameFile(PathBuf),
    /// A file for another program could not be made.
    #[error("{0}")]
    Export(#[from] kerf_io::export::ExportError),
    /// The folder a file was to go into could not be looked up. The writing
    /// itself is `kerf-io`'s, and its failures are [`CliError::Project`].
    #[error("cannot write {}: {source}", .file.display())]
    Write {
        /// The file that was to be written.
        file: PathBuf,
        /// What the system said.
        source: io::Error,
    },
}

/// `count` warnings, as a person says it.
fn warnings(count: usize) -> String {
    if count == 1 {
        "1 warning".to_owned()
    } else {
        format!("{count} warnings")
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::CliError;

    /// The errors of `joint-shot`, which had a type of their own until they
    /// were folded in here, say what they said then, word for word.
    #[test]
    fn the_errors_of_a_joint_picture_say_what_they_always_said() {
        assert_eq!(
            CliError::NoKind {
                key: "dovetail".to_owned(),
                known: "butt, mortise-and-tenon".to_owned(),
            }
            .to_string(),
            "there is no joint \"dovetail\"; the joints are: butt, mortise-and-tenon"
        );
        assert_eq!(
            CliError::NoCase {
                key: "butt".to_owned(),
                count: 3,
                asked: 4,
            }
            .to_string(),
            "the joint \"butt\" has cases 1 to 3, and there is no case 4"
        );
        assert_eq!(
            CliError::CaseDoesNotFit {
                key: "butt".to_owned(),
                number: 2,
                why: "it holds no joint".to_owned(),
            }
            .to_string(),
            "case 2 of \"butt\" does not fit: it holds no joint"
        );
        assert_eq!(
            CliError::BackwardsApart.to_string(),
            "--apart cannot be less than nothing"
        );
        assert_eq!(
            CliError::TooFarApart.to_string(),
            "--apart is too far: the parts would be pulled further than Kerf can hold"
        );
    }

    #[test]
    fn a_strict_failure_counts_its_warnings_as_a_person_does() {
        let failed = |count| {
            CliError::Warnings {
                file: PathBuf::from("bench.kerf"),
                count,
            }
            .to_string()
        };
        assert_eq!(
            failed(1),
            "bench.kerf has 1 warning, and --strict allows none"
        );
        assert_eq!(
            failed(3),
            "bench.kerf has 3 warnings, and --strict allows none"
        );
    }
}
