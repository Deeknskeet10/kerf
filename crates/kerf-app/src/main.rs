// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Kerf desktop app.
//!
//! Milestone 0 is one window with one panel: the built-in demo part, which
//! turns when it is dragged. There is no document yet, so nothing here
//! sends a command or reads one back.
//!
//! The program ends with status 0 when the window closes, 1 with one line
//! on standard error when something went wrong, and 2 with the command-line
//! reader's message when the command line cannot be read. Started with
//! `--exit-after-frames`, it also says on standard output, in one line, how
//! many frames it showed and which graphics adapter drew them.

mod app;
mod cli;
mod demo_part;
mod error;
mod orbit;
mod outcome;
mod pictures;
#[cfg(test)]
mod tests;
mod view;

use std::io::Write;
use std::process::ExitCode;

use eframe::egui;

use crate::app::{KerfApp, Options};
use crate::cli::Cli;
use crate::error::AppError;
use crate::outcome::{Outcome, say};
use crate::pictures::PicturePlan;

/// The name in the window's title bar.
const TITLE: &str = "Kerf";

/// The name the window manager files the window under, which is how a
/// desktop finds the app's icon and groups its windows.
const APP_ID: &str = "kerf";

/// The window's size when it first opens, in points.
const FIRST_SIZE: [f32; 2] = [1280.0, 800.0];

/// The smallest the window may be made, in points.
const SMALLEST_SIZE: [f32; 2] = [320.0, 240.0];

fn main() -> ExitCode {
    // A command line that cannot be read ends the program here, with
    // status 2 and the reader's message.
    let cli = Cli::read_from(std::env::args_os()).unwrap_or_else(|mistake| mistake.exit());
    ExitCode::from(finish(
        run(cli),
        std::io::stdout().lock(),
        std::io::stderr(),
    ))
}

/// Says how a run ended and returns the exit status that goes with it.
///
/// A run that ended well with a line to print: the line on `out`, status 0.
/// One that ended well with nothing to print: nothing, status 0. One that
/// did not, or whose line could not be written: the reason as one line on
/// `complaints`, nothing more on `out`, status 1.
fn finish(
    ended: Result<Option<String>, AppError>,
    out: impl Write,
    mut complaints: impl Write,
) -> u8 {
    let said = ended.and_then(|line| match line {
        Some(line) => say(out, &line),
        None => Ok(()),
    });
    match said {
        Ok(()) => 0,
        Err(error) => {
            // If standard error is closed there is no one to tell.
            let _ = writeln!(complaints, "kerf: {}", error.one_line());
            1
        }
    }
}

/// Builds the demo part, opens the window and stays until it closes.
/// Returns the line to print on standard output, if there is one.
fn run(cli: Cli) -> Result<Option<String>, AppError> {
    // The part is worked out once, here, before the window opens and on
    // this thread. See `demo_part::build` for why that will not do from
    // milestone 1.
    let part = demo_part::build()?;

    let options = Options {
        exit_after_frames: cli.exit_after_frames,
        pictures: PicturePlan {
            before: cli.picture_before,
            drag: cli.drag,
            after: cli.picture_after,
        },
    };
    // The graphics adapter is left to the window library to choose
    // (docs/adr/0007-viewport-and-image-rule.md), so nothing about it is
    // set here.
    let window = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(TITLE)
            .with_app_id(APP_ID)
            .with_inner_size(FIRST_SIZE)
            .with_min_inner_size(SMALLEST_SIZE),
        ..Default::default()
    };

    let outcome = Outcome::default();
    let for_the_app = outcome.clone();
    eframe::run_native(
        TITLE,
        window,
        Box::new(move |cc| {
            let app = KerfApp::new(cc, &part, options, for_the_app)?;
            Ok(Box::new(app))
        }),
    )?;
    // With `--exit-after-frames` and nothing wrong there is one line to
    // print. Otherwise there is none.
    outcome.report(cli.exit_after_frames)
}

#[cfg(test)]
mod ending {
    use super::*;

    /// A place to write that takes nothing.
    struct Refuses;

    impl Write for Refuses {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("refused"))
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// What each ending writes where, and its status.
    fn ending(ended: Result<Option<String>, AppError>) -> (String, String, u8) {
        let (mut out, mut complaints) = (Vec::new(), Vec::new());
        let status = finish(ended, &mut out, &mut complaints);
        (
            String::from_utf8(out).unwrap(),
            String::from_utf8(complaints).unwrap(),
            status,
        )
    }

    #[test]
    fn a_run_that_ended_well_says_its_line_once_and_ends_with_status_0() {
        assert_eq!(
            ending(Ok(Some("kerf: showed 31 frames".to_owned()))),
            ("kerf: showed 31 frames\n".to_owned(), String::new(), 0)
        );
        assert_eq!(ending(Ok(None)), (String::new(), String::new(), 0));
    }

    #[test]
    fn a_run_that_failed_says_why_in_one_line_and_ends_with_status_1() {
        assert_eq!(
            ending(Err(AppError::ClosedEarly {
                frames: 3,
                wanted: 30
            })),
            (
                String::new(),
                "kerf: the window closed after 3 of the 30 frames it was to show\n".to_owned(),
                1
            )
        );
    }

    /// A line that cannot be written is a failure, said on the other
    /// output, and not a silent status 0.
    #[test]
    fn a_line_that_cannot_be_written_ends_with_status_1() {
        let mut complaints = Vec::new();
        let status = finish(
            Ok(Some("kerf: showed 31 frames".to_owned())),
            Refuses,
            &mut complaints,
        );
        assert_eq!(status, 1);
        assert_eq!(
            String::from_utf8(complaints).unwrap(),
            "kerf: what the window showed could not be written to standard output: refused\n"
        );
        // And with nowhere to say even that, the status still tells.
        assert_eq!(finish(Err(AppError::NoRenderState), Refuses, Refuses), 1);
    }
}
