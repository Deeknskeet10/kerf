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

use std::io::Write as _;
use std::process::ExitCode;

use clap::Parser as _;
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
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // If standard error is closed there is no one to tell.
            let _ = writeln!(std::io::stderr(), "kerf: {}", error.one_line());
            ExitCode::FAILURE
        }
    }
}

/// Builds the demo part, opens the window and stays until it closes.
fn run(cli: Cli) -> Result<(), AppError> {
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
    if let Some(line) = outcome.report(cli.exit_after_frames)? {
        say(std::io::stdout().lock(), &line)?;
    }
    Ok(())
}
