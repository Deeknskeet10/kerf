// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Kerf desktop app.
//!
//! One window: a library of stock on the left, a 3D view of the project in
//! the middle, the properties of what is selected and the layers on the
//! right. It opens on an empty project, or on the project file named on
//! the command line.
//!
//! How the pieces fit:
//!
//! - `session` is the project that is open and everything the user can do
//!   to it. It knows nothing about windows, and every change it makes goes
//!   through the document's editor as one step that can be undone.
//! - `panels`, `viewport`, `fields`, `files` and `dialogs` draw, and say
//!   what the user asked for as an `action`. `shortcuts` does the same for
//!   keys.
//! - `app` owns the window: it draws the pieces each frame, carries the
//!   actions out on the session, and shows what came of them.
//! - `tool` is what the pointer is in the middle of in the 3D view, as a
//!   state machine, and `orbit` is the arithmetic of turning the view.
//!
//! The program ends with status 0 when the window closes, 1 with one line
//! on standard error when something went wrong, and 2 with the command-line
//! reader's message when the command line cannot be read. Started with
//! `--exit-after-frames`, it also says on standard output, in one line, how
//! many frames it showed and which graphics adapter drew them.
//!
//! Started with a project file as well as `--exit-after-frames`, it first
//! says in a line of its own which file it opened and how many parts the
//! project holds: `kerf: opened workbench.kerf, 15 parts`. Nobody is at the
//! window in such a run, so a file that cannot be opened ends it with
//! status 1 and the reader's message, before any window opens. Without
//! `--exit-after-frames` the app opens on an empty project and shows the
//! message in its status line.

mod action;
mod app;
mod chooser;
mod cli;
mod dialogs;
mod drawings;
mod error;
mod export;
mod fields;
mod files;
mod joint_pictures;
mod offers;
mod orbit;
mod outcome;
mod panels;
mod pictures;
mod places;
mod session;
mod shaper;
mod shop;
mod shortcuts;
#[cfg(test)]
mod test_folder;
#[cfg(test)]
mod test_kinds;
#[cfg(test)]
mod tests;
mod tool;
mod viewport;

use std::io::Write;
use std::process::ExitCode;

use eframe::egui;
use kerf_catalog::Catalog;
use kerf_io::Autosave;

use crate::app::{APP_NAME, KerfApp, Options};
use crate::cli::Cli;
use crate::error::AppError;
use crate::outcome::{Outcome, say};
use crate::pictures::PicturePlan;
use crate::session::Session;

/// The name the window manager files the window under, which is how a
/// desktop finds the app's icon and groups its windows.
const APP_ID: &str = "kerf";

/// The window's size when it first opens, in points.
const FIRST_SIZE: [f32; 2] = [1280.0, 800.0];

/// The smallest the window may be made, in points: room for the library,
/// the properties and a strip of the view between them.
const SMALLEST_SIZE: [f32; 2] = [960.0, 600.0];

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

/// The session the app opens with: an empty project, or the project in
/// `file`. If the file cannot be opened the project is empty, and the
/// reader's message comes back to be shown in the window.
///
/// Copies of unsaved work are kept by `copies`. With `None` the app runs
/// without them.
fn open_session(
    file: Option<&std::path::Path>,
    copies: Option<Autosave>,
) -> Result<(Session, Option<String>), AppError> {
    let catalog = Catalog::builtin()?;
    let mut session =
        Session::new(catalog, copies).map_err(|error| AppError::NoProject(error.to_string()))?;
    let not_opened = file.and_then(|file| session.open(file).err().map(|error| error.to_string()));
    Ok((session, not_opened))
}

/// What a run that counts its frames says about the project file it was
/// given, before it says what it showed: `kerf: opened workbench.kerf, 15
/// parts`, with the file's name and not its folder. `None` for a run that
/// was given no file or does not count its frames.
///
/// # Errors
///
/// [`AppError::NotOpened`], with the reader's own words, if such a run's
/// file could not be opened (`not_opened`): a check that reads only the
/// exit status must not take an empty project for the file it named.
fn opened_line(
    file: Option<&std::path::Path>,
    counting_frames: bool,
    session: &Session,
    not_opened: Option<&str>,
) -> Result<Option<String>, AppError> {
    let (Some(file), true) = (file, counting_frames) else {
        return Ok(None);
    };
    if let Some(why) = not_opened {
        return Err(AppError::NotOpened(why.to_owned()));
    }
    let name = file
        .file_name()
        .map_or_else(|| file.to_string_lossy(), |name| name.to_string_lossy());
    Ok(Some(error::one_line(&format_args!(
        "kerf: opened {name}, {}",
        parts_counted(session.document().parts().len())
    ))))
}

/// A count of parts as that line says it: `1 part` for one, and `N parts`
/// for any other number, none included. A script reads the number, and a
/// person reads the line.
fn parts_counted(count: usize) -> String {
    if count == 1 {
        "1 part".to_owned()
    } else {
        format!("{count} parts")
    }
}

/// Opens the project and the window and stays until the window closes.
/// Returns what to print on standard output, if there is anything.
fn run(cli: Cli) -> Result<Option<String>, AppError> {
    // Copies of unsaved work are kept in the user's own state folder. Where
    // the system has none, as in a bare environment with no home, the app
    // runs without them.
    let (session, not_opened) = open_session(cli.file.as_deref(), Autosave::for_this_user())?;
    let opened = opened_line(
        cli.file.as_deref(),
        cli.exit_after_frames.is_some(),
        &session,
        not_opened.as_deref(),
    )?;
    let options = Options {
        exit_after_frames: cli.exit_after_frames,
        pictures: PicturePlan {
            before: cli.picture_before,
            drag: cli.drag,
            after: cli.picture_after,
        },
        not_opened,
        folder: None,
        chooser: chooser(cli.own_file_dialog),
    };
    // The graphics adapter is left to the window library to choose
    // (docs/adr/0007-viewport-and-image-rule.md), so nothing about it is
    // set here.
    let window = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(KerfApp::window_title(&session))
            .with_app_id(APP_ID)
            .with_inner_size(FIRST_SIZE)
            .with_min_inner_size(SMALLEST_SIZE),
        ..Default::default()
    };

    let outcome = Outcome::default();
    let for_the_app = outcome.clone();
    eframe::run_native(
        APP_NAME,
        window,
        Box::new(move |cc| {
            let app = KerfApp::new(cc, session, options, for_the_app)?;
            Ok(Box::new(app))
        }),
    )?;
    // With `--exit-after-frames` and nothing wrong there is a line to
    // print, after the line about the file if there is one. Otherwise there
    // is nothing.
    Ok(both_lines(opened, outcome.report(cli.exit_after_frames)?))
}

/// The file dialog the app starts with. On Linux it is the desktop's file
/// chooser, through the XDG desktop portal on the session bus, with Kerf's
/// own behind it, unless `own` asks for Kerf's own from the start. Windows
/// and macOS have Kerf's own (ADR 0019).
fn chooser(own: bool) -> files::Chooser {
    #[cfg(target_os = "linux")]
    if !own {
        return files::Chooser::Desktop(files::portal::Reach::session());
    }
    let _ = own;
    files::Chooser::Own
}

/// The line about the file that was opened, then the line about what was
/// shown, each on a line of its own. The first is said only with the
/// second: a run that failed says nothing on standard output.
fn both_lines(opened: Option<String>, showed: Option<String>) -> Option<String> {
    let showed = showed?;
    Some(match opened {
        Some(opened) => format!("{opened}\n{showed}"),
        None => showed,
    })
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
