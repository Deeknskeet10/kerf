// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The headless command-line program.
//!
//! In milestone 0 it has no project file to read, so its commands work on
//! the built-in demo parts. From milestone 1 they take a project file.
//!
//! # Exit status
//!
//! - 0: the command did what it was asked, and says so in one line on
//!   standard output.
//! - 1: the command failed. One line on standard error says why, and no
//!   file is written or changed. The one exception: if the work was done
//!   and only the line on standard output could not be written, the files
//!   are in place and the status is still 1.
//! - 2: the command line could not be understood. One line on standard
//!   error says why.

mod demo;
mod error;
mod files;
mod shot;
mod step;
mod time;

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

/// Kerf without a window: pictures and exports from the command line.
#[derive(Debug, Parser)]
#[command(name = "kerf-cli", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Draw the built-in demo part and save the picture as a PNG.
    Shot {
        /// The PNG file to write.
        out: PathBuf,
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
}

/// A length as the user typed it, read by the one parser Kerf has.
fn length(text: &str) -> Result<Length, ParseLengthError> {
    text.parse()
}

fn run(command: Command) -> Result<String, CliError> {
    match command {
        Command::Shot { out } => shot::shot(&out),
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
            step::export(&out, expect.as_deref(), &[piece])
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
            step::export(&out, expect.as_deref(), &pieces)
        }
    }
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

/// Says `line` on standard output. `println!` would panic where this
/// returns an error, as when the output is a pipe that nobody reads.
fn say(line: &str) -> io::Result<()> {
    let mut output = io::stdout().lock();
    writeln!(output, "{line}")?;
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
        Ok(done) => match say(&one_line(&done)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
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
                      Usage: kerf-cli shot <OUT>\n\nFor more information, try '--help'.\n";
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
