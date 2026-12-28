// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The app's command line.
//!
//! The app needs no options to be used. A project file may be named, and
//! the app opens it. `--own-file-dialog` keeps the desktop's file chooser
//! out and uses Kerf's own dialog from the start. The other options let a start-up check run the app without
//! a hand on the mouse: close after so many frames and say what was shown,
//! turn the view as a drag would, and save a picture of the window before
//! and after.
//!
//! A command line that cannot be read ends the program with status 2 and
//! the reader's own message. That is `clap`'s doing, through
//! [`Cli::read_from`].

use std::ffi::OsString;
use std::path::PathBuf;

use clap::error::ErrorKind;
use clap::{CommandFactory as _, Parser};

use crate::orbit::Drag;

/// The heading the options are listed under in `--help`.
const CHECKS: &str = "For checking the app";

/// The app's command line.
#[derive(Debug, Clone, PartialEq, Parser)]
#[command(
    name = "kerf",
    about = "Kerf: design woodworking projects by drag and drop."
)]
pub struct Cli {
    /// A project file to open. Without one the app opens an empty project
    #[arg(value_name = "FILE")]
    pub file: Option<PathBuf>,

    /// Open and save with Kerf's own file dialog, drawn in its window,
    /// instead of asking the desktop for its file chooser. Windows and
    /// macOS always use Kerf's own
    #[arg(long)]
    pub own_file_dialog: bool,

    /// Close the window by itself once this many frames have been shown and
    /// every picture asked for below has been saved, then say in one line
    /// how many frames were shown and which graphics adapter drew them
    #[arg(
        long,
        value_name = "N",
        value_parser = clap::value_parser!(u64).range(1..),
        help_heading = CHECKS
    )]
    pub exit_after_frames: Option<u64>,

    /// Save a picture of the window to this PNG file, once the view has
    /// stopped changing size and before any --drag
    #[arg(long, value_name = "FILE", help_heading = CHECKS)]
    pub picture_before: Option<PathBuf>,

    /// Turn the view as dragging the pointer would: this many pixels to the
    /// right and down. "-60,20" is 60 to the left and 20 down
    #[arg(
        long,
        value_name = "RIGHT,DOWN",
        value_parser = parse_drag,
        allow_hyphen_values = true,
        help_heading = CHECKS
    )]
    pub drag: Option<Drag>,

    /// Save a picture of the window to this PNG file after the --drag
    #[arg(long, value_name = "FILE", requires = "drag", help_heading = CHECKS)]
    pub picture_after: Option<PathBuf>,
}

impl Cli {
    /// Reads a command line, the program's name first.
    ///
    /// # Errors
    ///
    /// `clap`'s report of what is wrong, or its answer to `--help`. One
    /// mistake is found here and not by `clap`: the same file named for
    /// both pictures, where the second would replace the first.
    pub fn read_from<Arguments, Argument>(arguments: Arguments) -> Result<Self, clap::Error>
    where
        Arguments: IntoIterator<Item = Argument>,
        Argument: Into<OsString> + Clone,
    {
        let cli = Self::try_parse_from(arguments)?;
        if cli.picture_before.is_some() && cli.picture_before == cli.picture_after {
            return Err(Self::command().error(
                ErrorKind::ArgumentConflict,
                "--picture-before and --picture-after name the same file, and the second \
                 picture would replace the first",
            ));
        }
        Ok(cli)
    }
}

/// Reads `RIGHT,DOWN`: two numbers of pixels.
fn parse_drag(text: &str) -> Result<Drag, String> {
    let (right, down) = text
        .split_once(',')
        .ok_or_else(|| "write two numbers with a comma between them, such as 60,-20".to_owned())?;
    Ok(Drag {
        right: parse_pixels(right, "to the right")?,
        down: parse_pixels(down, "down")?,
    })
}

/// Reads one number of pixels. Only a real number will do: the view cannot
/// be turned by "nan" or by "inf".
fn parse_pixels(text: &str, which_way: &str) -> Result<f64, String> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|pixels| pixels.is_finite())
        .ok_or_else(|| format!("\"{text}\" is not a number of pixels {which_way}"))
}

#[cfg(test)]
mod tests {
    use clap::error::ErrorKind;

    use super::*;

    fn read(arguments: &[&str]) -> Result<Cli, clap::Error> {
        Cli::read_from(std::iter::once("kerf").chain(arguments.iter().copied()))
    }

    /// `clap`'s own check that the options do not contradict each other.
    #[test]
    fn the_command_line_is_well_formed() {
        Cli::command().debug_assert();
    }

    #[test]
    fn with_no_options_the_app_just_opens() {
        assert_eq!(
            read(&[]).expect("no options is a good command line"),
            Cli {
                file: None,
                own_file_dialog: false,
                exit_after_frames: None,
                picture_before: None,
                drag: None,
                picture_after: None,
            }
        );
    }

    /// A project file is named by itself, before or after the options.
    #[test]
    fn a_project_file_is_named_by_itself() {
        assert_eq!(
            read(&["bench.kerf"]).expect("a file alone").file,
            Some(PathBuf::from("bench.kerf"))
        );
        let cli = read(&["--exit-after-frames", "30", "plans/bench.kerf"])
            .expect("a file after an option");
        assert_eq!(cli.file, Some(PathBuf::from("plans/bench.kerf")));
        assert_eq!(cli.exit_after_frames, Some(30));
        let cli = read(&["plans/bench.kerf", "--exit-after-frames", "30"])
            .expect("a file before an option");
        assert_eq!(cli.file, Some(PathBuf::from("plans/bench.kerf")));
        assert_eq!(cli.exit_after_frames, Some(30));
    }

    #[test]
    fn every_option_is_read() {
        let cli = read(&[
            "--exit-after-frames",
            "30",
            "--picture-before",
            "before.png",
            "--drag",
            "-60,20",
            "--picture-after",
            "after.png",
            "--own-file-dialog",
        ])
        .expect("a good command line");
        assert_eq!(
            cli,
            Cli {
                file: None,
                own_file_dialog: true,
                exit_after_frames: Some(30),
                picture_before: Some(PathBuf::from("before.png")),
                drag: Some(Drag {
                    right: -60.0,
                    down: 20.0
                }),
                picture_after: Some(PathBuf::from("after.png")),
            }
        );
    }

    #[test]
    fn a_drag_is_two_numbers_of_pixels() {
        for (text, right, down) in [
            ("60,-20", 60.0, -20.0),
            ("-60,20", -60.0, 20.0),
            ("0,0", 0.0, 0.0),
            ("12.5, 3", 12.5, 3.0),
        ] {
            assert_eq!(
                read(&["--drag", text]).expect("a good drag").drag,
                Some(Drag { right, down }),
                "{text}"
            );
        }
    }

    /// Every one of these ends the program with status 2 and a message,
    /// before a window opens.
    #[test]
    fn a_bad_command_line_is_refused_with_status_2() {
        let bad: [&[&str]; 13] = [
            &["--exit-after-frames"],
            &["--exit-after-frames", "0"],
            &["--exit-after-frames", "-3"],
            &["--exit-after-frames", "many"],
            &["--drag", "60"],
            &["--drag", "sixty,20"],
            &["--drag", "nan,0"],
            &["--drag", "0,inf"],
            &["--picture-after", "after.png"],
            &["--no-such-option"],
            // One project at a time.
            &["one.kerf", "two.kerf"],
            &["--picture-before"],
            &[
                "--picture-before",
                "same.png",
                "--drag",
                "60,20",
                "--picture-after",
                "same.png",
            ],
        ];
        for arguments in bad {
            let error = read(arguments).expect_err("a bad command line");
            assert_eq!(error.exit_code(), 2, "{arguments:?}: {error}");
            assert!(error.use_stderr(), "{arguments:?}");
        }
    }

    /// Asking for help is not a mistake: status 0, on standard output.
    #[test]
    fn help_is_not_an_error() {
        let help = read(&["--help"]).expect_err("help is reported through an error value");
        assert_eq!(help.kind(), ErrorKind::DisplayHelp);
        assert_eq!(help.exit_code(), 0);
        assert!(!help.use_stderr());

        let text = help.to_string();
        for option in [
            "--exit-after-frames <N>",
            "--picture-before <FILE>",
            "--drag <RIGHT,DOWN>",
            "--picture-after <FILE>",
            "[FILE]",
            "--own-file-dialog",
            CHECKS,
        ] {
            assert!(
                text.contains(option),
                "help does not show {option}:\n{text}"
            );
        }
    }
}
