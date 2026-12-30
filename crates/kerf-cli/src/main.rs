// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The headless command-line program.
//!
//! `shot`, `validate`, `cut-list`, `shopping-list`, `layout` and `export`
//! take a project file. `shot` without one, and the two `demo-` commands,
//! work on the demo parts built into the program. The list commands print
//! their list in several lines, and `export` says in one what it wrote.
//!
//! # Exit status
//!
//! - 0: the command did what it was asked, and says so on standard output:
//!   in one line, or for `validate` in one line for each thing it reports,
//!   and for a list command in the lines of the list.
//! - 1: the command failed. One line on standard error says why, and no
//!   file is written or changed. There are two exceptions. If the work was
//!   done and only standard output could not be written, the files are in
//!   place and the status is still 1. And `validate --strict` on a project
//!   with warnings gives its report on standard output as it always does,
//!   then one line on standard error and status 1: the warnings are what
//!   the user needs to read.
//! - 2: the command line could not be understood. One line on standard
//!   error says why.

mod demo;
mod error;
mod files;
mod joint_shot;
mod lists;
#[cfg(test)]
mod made_up;
mod shot;
mod step;
mod time;
mod timings;
mod validate;

use std::io::{self, Write as _};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::error::ErrorKind;
use clap::{Parser, Subcommand};
use kerf_core::{Length, ParseLengthError, demo as demo_part};
use kerf_geom::RigidMm;

use crate::demo::{Jointed, blank, second_leg_placement};
use crate::error::CliError;
use crate::step::Piece;

/// Kerf without a window: pictures, checks and exports from the command
/// line.
#[derive(Debug, Parser)]
#[command(name = "kerf-cli", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Draw a project, or the built-in demo part, and save the picture as a
    /// PNG.
    ///
    /// With a project, the picture shows it as the app does when it opens:
    /// every part in the colour of its wood on the ground grid, cut as its
    /// joints cut it, the parts of a ghosted layer faintly and the parts of
    /// a hidden layer not at all, with everything that is drawn in view. A
    /// part with a joint that does not fit is marked. A project with nothing
    /// to draw gives the grid alone.
    ///
    /// Without a project, the picture shows the built-in demo part alone.
    ///
    /// The picture is 1280 x 720 pixels. It is never written to a file whose
    /// name ends in .kerf, so a project cannot be replaced by a picture.
    #[command(allow_missing_positional = true)]
    Shot {
        /// The project file to draw. Left out, the demo part is drawn.
        project: Option<PathBuf>,
        /// The PNG file to write.
        out: PathBuf,
        /// Leave out every layer of this name, in this picture only: the
        /// file is not changed. May be given more than once.
        #[arg(long, value_name = "LAYER")]
        hide: Vec<String>,
        /// Draw every part of this name faintly, so that what is inside it
        /// shows, in this picture only. May be given more than once.
        #[arg(long, value_name = "PART")]
        ghost: Vec<String>,
        /// Turn the view round the project by this many degrees,
        /// counter-clockwise seen from above, from the home view: 180 looks
        /// at the other side.
        #[arg(long, value_name = "DEGREES", value_parser = turn, allow_hyphen_values = true)]
        turn: Option<f64>,
        /// Look down from this many degrees above level, between -89 and 89,
        /// in place of the home view's.
        #[arg(long, value_name = "DEGREES", value_parser = pitch, allow_hyphen_values = true)]
        pitch: Option<f64>,
        /// Look closely at every part of this name: the view is of the box
        /// round them, with everything else still drawn. May be given more
        /// than once.
        #[arg(long, value_name = "PART")]
        close: Vec<String>,
    },
    /// Open a project and say what it holds and what to look at before
    /// cutting.
    ///
    /// Prints the project's units, its layers and how many parts are cut
    /// from each stock, then one line for each note, one for each warning,
    /// and a last line that counts the warnings. There is a warning for a
    /// part that is ripped, planed, or larger than its stock gives once its
    /// joints have grown it; for a joint that does not fit, and for each
    /// warning of one that does, in the joint's own words; and for two
    /// finished parts that run into each other, such as two tenons that
    /// meet inside a leg, or a pair that could not be measured.
    ///
    /// A note says what was not checked: the lengths of parts cut from
    /// stock that lists no stocked lengths, and the parts that stand at a
    /// free angle, which cannot be tested for passing through another. A
    /// note is not a warning.
    ///
    /// The status is 0 if the file opens, with warnings or without. A file
    /// that does not open is a failure, and the message names the line.
    Validate {
        /// The project file to check.
        project: PathBuf,
        /// End with status 1 if there is any warning.
        #[arg(long)]
        strict: bool,
    },
    /// Print the cut list: every part at its size to cut, tenons included,
    /// the same pieces of wood on one line, by species.
    ///
    /// With --csv, also write it as a CSV file for a spreadsheet. The
    /// options change this run only: the project file is not changed.
    CutList {
        /// The project file.
        project: PathBuf,
        #[command(flatten)]
        shown: Shown,
        /// Also write the cut list as CSV to this file.
        #[arg(long, value_name = "OUT")]
        csv: Option<PathBuf>,
    },
    /// Print the shopping list: so many boards of each length, so many
    /// sheets, so much hardwood, by species.
    ///
    /// With --csv, also write it as a CSV file for a spreadsheet. The
    /// options change this run only: the project file is not changed.
    ShoppingList {
        /// The project file.
        project: PathBuf,
        #[command(flatten)]
        shown: Shown,
        #[command(flatten)]
        saw: SawArgs,
        /// Also write the shopping list as CSV to this file.
        #[arg(long, value_name = "OUT")]
        csv: Option<PathBuf>,
    },
    /// Print the cutting layout: which parts come out of which board.
    ///
    /// The options change this run only: the project file is not changed.
    Layout {
        /// The project file.
        project: PathBuf,
        #[command(flatten)]
        shown: Shown,
        #[command(flatten)]
        saw: SawArgs,
    },
    /// Write the lists as a PDF, or the model as STL or 3MF.
    ///
    /// The name's ending chooses the file. .pdf: the cut list, the shopping
    /// list and the cutting layout, on Letter paper in inches and A4 in
    /// millimetres. .stl and .3mf: every part in scope as its finished
    /// solid where it stands, in millimetres, at zero fit clearance; a part
    /// in a hidden layer is in the model all the same, as it is wood to
    /// cut. STL holds the model as one body of separate shells, as it has
    /// no names; 3MF holds each part by its name. STEP is not offered yet
    /// (docs/adr/0004-step-route.md). Nothing is written if a part's shape
    /// cannot be worked out. The options change this run only: the
    /// project file is not changed.
    Export {
        /// The project file.
        project: PathBuf,
        /// The file to write: its name ends in .pdf, .stl or .3mf.
        out: PathBuf,
        #[command(flatten)]
        shown: Shown,
        #[command(flatten)]
        saw: SawArgs,
        /// For a model, also write what the file should hold, for the
        /// FreeCAD check (nix/check-model-files.sh).
        #[arg(long, value_name = "JSON")]
        expect: Option<PathBuf>,
    },
    /// Save the demo part, with a tenon and a mortise, as a STEP file.
    ///
    /// Lengths are written like "24 in", "1 1/2 in" or "38.1 mm".
    DemoStep {
        /// The STEP file to write.
        out: PathBuf,
        /// From the bottom end to the tenon's shoulders [default: 24 in].
        #[arg(long, value_name = "LENGTH", value_parser = length, allow_hyphen_values = true)]
        length: Option<Length>,
        /// From the bottom end to the start of the mortise [default: 6 in].
        #[arg(long, value_name = "LENGTH", value_parser = length, allow_hyphen_values = true)]
        mortise_from: Option<Length>,
        /// The mortise's size along the grain [default: 2 in].
        #[arg(long, value_name = "LENGTH", value_parser = length, allow_hyphen_values = true)]
        mortise_length: Option<Length>,
        /// The mortise's size across the width of the part [default: 1/2 in].
        #[arg(long, value_name = "LENGTH", value_parser = length, allow_hyphen_values = true)]
        mortise_width: Option<Length>,
        /// Also write what the file should hold, for the FreeCAD check.
        #[arg(long, value_name = "JSON")]
        expect: Option<PathBuf>,
    },
    /// Save two demo parts, both named "Leg", as one STEP file.
    DemoLegs {
        /// The STEP file to write.
        out: PathBuf,
        /// Also write what the file should hold, for the FreeCAD check.
        #[arg(long, value_name = "JSON")]
        expect: Option<PathBuf>,
    },
    /// Draw one of a kind of joint's own made-up cases, together or pulled
    /// apart, and save the picture as a PNG.
    ///
    /// The kinds are named as a project file names them, such as
    /// "mortise-and-tenon". The two parts are drawn in a pale and a dark
    /// wood. The picture is 1280 x 720 pixels.
    JointShot {
        /// The kind of joint.
        kind: String,
        /// The PNG file to write.
        out: PathBuf,
        /// Which of the kind's cases, counted from 1 [default: 1].
        #[arg(long, value_name = "N", default_value_t = 1)]
        case: usize,
        /// Pull the parts apart: each step of the joint's way apart goes
        /// its own travel and then this far beyond it.
        #[arg(long, value_name = "LENGTH", value_parser = length, allow_hyphen_values = true)]
        apart: Option<Length>,
    },
    /// Draw the joint library: one picture of every kind of joint, its first
    /// case, and one of every named entry of a kind, the case the entry
    /// names, each as the window's chooser draws it: pulled apart by half
    /// the largest width or thickness of either part, 240 by 180.
    ///
    /// The files are named so that they sort as the chooser lists them:
    /// "NN-KEY-00-NAME.png" for a kind and "NN-KEY-EE-NAME.png" for its
    /// entries, where NN is the kind's place in the chooser and EE the
    /// entry's, each in two figures from 01, KEY is the kind's key, and
    /// NAME the kind's or the entry's name in small letters with "-"
    /// between its words. Says a line for each picture written.
    JointLibrary {
        /// The folder to write the pictures into. It must be there.
        folder: PathBuf,
    },
    /// Time the steps from a document to its finished parts, on a made-up
    /// project of 200 parts and 300 joints.
    ///
    /// The project is 25 ladders of two posts and six rails, each rail
    /// joined to both posts, in made-up stock. Says in one line how long
    /// working the project out, meshing its parts and checking them for
    /// clashes took. It reports and never fails on a time; run it from a
    /// release build for figures worth comparing.
    Timings,
}

/// Which parts a list covers and how it shows them, for this run only.
#[derive(Debug, Clone, Default, clap::Args)]
struct Shown {
    /// List only the parts in the layer of this name. May be given more
    /// than once.
    #[arg(long, value_name = "NAME")]
    layer: Vec<String>,
    /// Show the lists in these units.
    #[arg(long, value_name = "UNITS")]
    units: Option<lists::UnitsArg>,
}

/// The saw a layout is worked out for, for this run only.
#[derive(Debug, Clone, Default, clap::Args)]
struct SawArgs {
    /// The width of the saw's blade, such as "1/8 in" or "3 mm".
    #[arg(long, value_name = "LENGTH", value_parser = length, allow_hyphen_values = true)]
    blade: Option<Length>,
    /// Whether the layout leaves one blade width for every cut.
    #[arg(long, value_name = "SWITCH")]
    allow_blade: Option<lists::Switch>,
}

/// What a list command changes for this run.
fn run_of(shown: Shown, saw: SawArgs) -> lists::Run {
    lists::Run {
        layers: shown.layer,
        units: shown.units,
        blade: saw.blade,
        allow_blade: saw.allow_blade,
    }
}

/// A command that did its work and has several lines to say.
const fn said(said: String) -> Done {
    Done { said, failed: None }
}

/// A length as the user typed it, read by the one parser Kerf has.
fn length(text: &str) -> Result<Length, ParseLengthError> {
    text.parse()
}

/// An angle to turn a view by: any number of degrees.
fn turn(text: &str) -> Result<f64, String> {
    match text.trim().parse::<f64>() {
        Ok(degrees) if degrees.is_finite() => Ok(degrees),
        _ => Err(format!("{text:?} is not a number of degrees")),
    }
}

/// An angle to look down from: -89 to 89 degrees, so that the picture is
/// never looked at from straight above or below, where it has no up.
fn pitch(text: &str) -> Result<f64, String> {
    let degrees = turn(text)?;
    if (-89.0..=89.0).contains(&degrees) {
        Ok(degrees)
    } else {
        Err(format!("{text} degrees is not between -89 and 89"))
    }
}

/// What a command that ran has to say.
#[derive(Debug)]
struct Done {
    /// For standard output: one line, or for `validate` one line for each
    /// thing it reports.
    said: String,
    /// Why the status is 1 although the command ran and said its piece.
    /// Only `validate --strict` sets it, for a project with warnings.
    failed: Option<CliError>,
}

impl Done {
    /// A command that did its work and says so in one line.
    fn line(said: String) -> Self {
        Self {
            said: one_line(&said),
            failed: None,
        }
    }
}

fn run(command: Command) -> Result<Done, CliError> {
    Ok(match command {
        Command::Shot {
            project: None,
            out,
            hide,
            ghost,
            turn,
            pitch,
            close,
        } => {
            if !hide.is_empty() || !ghost.is_empty() {
                return Err(CliError::NothingToHide);
            }
            // The demo part's picture is the reference one, always seen
            // from its home view.
            if turn.is_some() || pitch.is_some() || !close.is_empty() {
                return Err(CliError::DemoSeenOneWay);
            }
            shot::shot(&out).map(Done::line)?
        }
        Command::Shot {
            project: Some(project),
            out,
            hide,
            ghost,
            turn,
            pitch,
            close,
        } => shot::shot_project(
            &project,
            &out,
            &shot::Leave { hide, ghost },
            &shot::View {
                turn_degrees: turn.unwrap_or(0.0),
                pitch_degrees: pitch,
                close,
            },
        )
        .map(Done::line)?,
        Command::Validate { project, strict } => validate::validate(&project, strict)?,
        Command::CutList {
            project,
            shown,
            csv,
        } => said(lists::cut_list(
            &project,
            &run_of(shown, SawArgs::default()),
            csv.as_deref(),
        )?),
        Command::ShoppingList {
            project,
            shown,
            saw,
            csv,
        } => said(lists::shopping_list(
            &project,
            &run_of(shown, saw),
            csv.as_deref(),
        )?),
        Command::Layout {
            project,
            shown,
            saw,
        } => said(lists::layout(&project, &run_of(shown, saw))?),
        Command::Export {
            project,
            out,
            shown,
            saw,
            expect,
        } => Done::line(lists::export(
            &project,
            &out,
            &run_of(shown, saw),
            expect.as_deref(),
        )?),
        Command::DemoStep {
            out,
            length,
            mortise_from,
            mortise_length,
            mortise_width,
            expect,
        } => {
            let plan = Jointed::PLAN;
            let sizes = Jointed {
                length: length.unwrap_or(plan.length),
                mortise_from: mortise_from.unwrap_or(plan.mortise_from),
                mortise_length: mortise_length.unwrap_or(plan.mortise_length),
                mortise_width: mortise_width.unwrap_or(plan.mortise_width),
            };
            let piece = Piece {
                name: "Demo part",
                label: "Demo part",
                solid: sizes.solid()?,
                placement: RigidMm::IDENTITY,
                faces: sizes.faces(),
            };
            step::export(&out, expect.as_deref(), &[piece]).map(Done::line)?
        }
        Command::DemoLegs { out, expect } => {
            let leg = blank(demo_part::LENGTH)?;
            // A box has six faces.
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
                    faces: Some(6),
                },
            ];
            step::export(&out, expect.as_deref(), &pieces).map(Done::line)?
        }
        Command::JointShot {
            kind,
            out,
            case,
            apart,
        } => Done::line(joint_shot::joint_shot(&kind, &out, case, apart)?),
        Command::JointLibrary { folder } => Done {
            said: joint_shot::joint_library(&folder)?,
            failed: None,
        },
        Command::Timings => Done::line(timings::timings()?),
    })
}

/// `text` on one line: an error from a library may run over several.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What clap's report of a mistake says is wrong, on one line.
///
/// The report is several paragraphs: what is wrong, then the usage, then a
/// pointer to `--help`. Only the first is the mistake. It may run over
/// several lines itself, as when it lists the arguments that are missing.
fn what_is_wrong(report: &str) -> String {
    let first_paragraph: Vec<_> = report
        .lines()
        .skip_while(|line| line.trim().is_empty())
        .take_while(|line| !line.trim().is_empty())
        .collect();
    let said = one_line(&first_paragraph.join(" "));
    said.strip_prefix("error: ").unwrap_or(&said).to_owned()
}

/// Says `lines` on standard output. `println!` would panic where this
/// returns an error, as when the output is a pipe that nobody reads.
fn say(lines: &str) -> io::Result<()> {
    let mut output = io::stdout().lock();
    writeln!(output, "{lines}")?;
    output.flush()
}

/// Says `line` on standard error. If that cannot be written there is
/// nowhere left to say so, and the exit status still tells.
fn complain(line: &str) {
    let _ = writeln!(io::stderr().lock(), "kerf-cli: {line}");
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        // `--help` and `--version` are answers, not mistakes.
        Err(answer) if !answer.use_stderr() => answer.exit(),
        Err(mistake) => {
            let said = match mistake.kind() {
                // For these clap prints its whole help text, which is not
                // one line and does not say what is wrong.
                ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
                | ErrorKind::MissingSubcommand => "no command was given".to_owned(),
                _ => what_is_wrong(&mistake.render().to_string()),
            };
            complain(&format!("{said} (try --help)"));
            return ExitCode::from(2);
        }
    };
    match run(cli.command) {
        Ok(done) => match (say(&done.said), done.failed) {
            (Ok(()), None) => ExitCode::SUCCESS,
            // The command ran and said its piece, and what it found is a
            // failure all the same.
            (Ok(()), Some(error)) => {
                complain(&one_line(&error.to_string()));
                ExitCode::FAILURE
            }
            (Err(error), _) => {
                complain(&format!(
                    "the work is done, but standard output cannot be written: {}",
                    one_line(&error.to_string())
                ));
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            complain(&one_line(&error.to_string()));
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use clap::CommandFactory as _;

    use super::*;

    /// clap checks the declarations above for mistakes it would otherwise
    /// only report when the program runs.
    #[test]
    fn the_command_line_is_declared_soundly() {
        Cli::command().debug_assert();
    }

    #[test]
    fn a_report_of_several_lines_becomes_one() {
        assert_eq!(one_line("first\n  second\r\nthird "), "first second third");
    }

    /// The report's first paragraph is the mistake, and the names of the
    /// missing arguments are on its second line.
    #[test]
    fn the_first_paragraph_of_a_report_is_what_is_wrong() {
        let report = "error: the following required arguments were not provided:\n  <OUT>\n\n\
                      Usage: kerf-cli shot [PROJECT] <OUT>\n\nFor more information, try \
                      '--help'.\n";
        assert_eq!(
            what_is_wrong(report),
            "the following required arguments were not provided: <OUT>"
        );
        assert_eq!(what_is_wrong("\nplain words\n"), "plain words");
        assert_eq!(what_is_wrong(""), "");
    }

    /// What clap really says, so that a change in its wording shows here
    /// and not in a user's terminal.
    #[test]
    fn clap_names_the_argument_that_is_missing() {
        let mistake = Cli::try_parse_from(["kerf-cli", "shot"]).unwrap_err();
        let said = what_is_wrong(&mistake.render().to_string());
        assert!(said.contains("<OUT>"), "{said}");
        assert!(!said.contains("Usage"), "{said}");
    }

    /// `shot` takes the picture's file last. One path is the picture, and
    /// the demo part is drawn, as in milestone 0. Of two, the first is the
    /// project. A third is one too many.
    #[test]
    fn shot_takes_the_picture_last_and_the_project_before_it() {
        let parsed = |arguments: &[&str]| Cli::try_parse_from(arguments).map(|cli| cli.command);
        assert!(matches!(
            parsed(&["kerf-cli", "shot", "out.png"]),
            Ok(Command::Shot { project: None, out, .. }) if out == Path::new("out.png")
        ));
        assert!(matches!(
            parsed(&["kerf-cli", "shot", "bench.kerf", "out.png"]),
            Ok(Command::Shot { project: Some(project), out, .. })
                if project == Path::new("bench.kerf") && out == Path::new("out.png")
        ));
        let mistake =
            parsed(&["kerf-cli", "shot", "bench.kerf", "out.png", "more.png"]).unwrap_err();
        let said = what_is_wrong(&mistake.render().to_string());
        assert!(said.contains("more.png"), "{said}");
    }

    /// `--hide` and `--ghost` may each be given several times, anywhere.
    #[test]
    fn shot_may_hide_layers_and_ghost_parts() {
        let parsed = Cli::try_parse_from([
            "kerf-cli",
            "shot",
            "--hide",
            "Top",
            "bench.kerf",
            "out.png",
            "--ghost",
            "Leg",
            "--hide",
            "Base",
        ])
        .map(|cli| cli.command);
        assert!(matches!(
            parsed,
            Ok(Command::Shot { project: Some(_), hide, ghost, .. })
                if hide == ["Top", "Base"] && ghost == ["Leg"]
        ));
    }

    /// `validate` takes the project, and `--strict` before it or after.
    #[test]
    fn validate_takes_a_project_and_may_be_strict() {
        let parsed = |arguments: &[&str]| Cli::try_parse_from(arguments).map(|cli| cli.command);
        assert!(matches!(
            parsed(&["kerf-cli", "validate", "bench.kerf"]),
            Ok(Command::Validate { project, strict: false }) if project == Path::new("bench.kerf")
        ));
        for arguments in [
            ["kerf-cli", "validate", "bench.kerf", "--strict"],
            ["kerf-cli", "validate", "--strict", "bench.kerf"],
        ] {
            assert!(matches!(
                parsed(&arguments),
                Ok(Command::Validate { project, strict: true })
                    if project == Path::new("bench.kerf")
            ));
        }
        let mistake = parsed(&["kerf-cli", "validate"]).unwrap_err();
        let said = what_is_wrong(&mistake.render().to_string());
        assert!(said.contains("<PROJECT>"), "{said}");
    }

    /// A command that says one thing says it in one line, whatever a
    /// library put into the text.
    #[test]
    fn a_command_that_did_its_work_says_so_in_one_line() {
        let done = Done::line("wrote out.png:\n  1280 x 720".to_owned());
        assert_eq!(done.said, "wrote out.png: 1280 x 720");
        assert!(done.failed.is_none());
    }

    /// A length that starts with a minus sign reaches the length parser,
    /// which says what is wrong with it, and is not taken for an option.
    #[test]
    fn a_negative_length_is_refused_as_a_length() {
        let mistake =
            Cli::try_parse_from(["kerf-cli", "demo-step", "out.step", "--length", "-3 in"])
                .unwrap_err();
        let said = what_is_wrong(&mistake.render().to_string());
        assert!(said.contains("--length"), "{said}");
        assert!(said.contains("-3 in"), "{said}");
        assert!(!said.contains("unexpected argument"), "{said}");
    }
}
