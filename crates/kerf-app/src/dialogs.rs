// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The two questions the app asks in a box over its window: what to do
//! with changes that are not saved, and what to do with copies of unsaved
//! work that an earlier run left behind.
//!
//! Each function draws its box and says what the user answered, if they
//! answered in this frame. The app decides what the answer leads to.

use std::time::{Duration, SystemTime};

use eframe::egui;
use kerf_io::Recovered;

use crate::session::UNTITLED;

/// What the user was about to do when the app found changes that are not
/// saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    /// Start a new project.
    New,
    /// Open another project.
    Open,
    /// Close the app.
    Quit,
}

/// The heading of the question about changes that are not saved.
pub const UNSAVED_HEADING: &str = "Save your changes first?";
/// The button that saves, then goes on.
pub const SAVE: &str = "Save";
/// The button that goes on without saving.
pub const DISCARD: &str = "Discard";
/// The button that goes back to the project.
pub const CANCEL: &str = "Cancel";

/// What the user answered to the question about unsaved changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Save the project, then go on.
    Save,
    /// Go on, and lose the changes.
    Discard,
    /// Do not go on.
    Cancel,
}

/// What the question says will happen to the changes.
#[must_use]
pub fn unsaved_warning(name: &str, then: Intent) -> String {
    let going_to = match then {
        Intent::New => "Starting a new project",
        Intent::Open => "Opening another project",
        Intent::Quit => "Closing Kerf",
    };
    format!(
        "\u{201c}{name}\u{201d} has changes that are not saved. {going_to} without saving \
         loses them."
    )
}

/// Asks what to do with the changes to the project called `name` before
/// doing `then`. Escape, or a click outside the box, is Cancel.
pub fn unsaved(ctx: &egui::Context, name: &str, then: Intent) -> Option<Answer> {
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique("kerf unsaved changes")).show(ctx, |ui| {
        ui.set_width(420.0);
        ui.heading(UNSAVED_HEADING);
        ui.add_space(6.0);
        ui.add(egui::Label::new(unsaved_warning(name, then)).wrap());
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.button(SAVE).clicked() {
                answer = Some(Answer::Save);
            }
            if ui.button(DISCARD).clicked() {
                answer = Some(Answer::Discard);
            }
            if ui.button(CANCEL).clicked() {
                answer = Some(Answer::Cancel);
            }
        });
    });
    if answer.is_none() && modal.should_close() {
        answer = Some(Answer::Cancel);
    }
    answer
}

/// The heading of the offer of copies that were left behind.
pub const RECOVERY_HEADING: &str = "Unsaved work was found";
/// The button that leaves every copy where it is and closes the offer.
pub const LEAVE: &str = "Leave for later";

/// What the user answered to the offer of copies that were left behind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recovery {
    /// Open the copy at this place in the list.
    Open(usize),
    /// Remove the copy at this place in the list.
    Discard(usize),
    /// Leave them all, and ask again the next time the app starts.
    Leave,
}

/// The name of the button that opens a copy.
#[must_use]
pub fn open_button(copy: &Recovered) -> String {
    format!("Open the copy of {}", copy_name(copy))
}

/// The name of the button that removes a copy.
#[must_use]
pub fn discard_button(copy: &Recovered) -> String {
    format!("Discard the copy of {}", copy_name(copy))
}

/// What a copy is called: the name of the file its project lived in, or
/// that it had never been saved.
#[must_use]
pub fn copy_name(copy: &Recovered) -> String {
    copy.project
        .as_deref()
        .and_then(std::path::Path::file_name)
        .map_or_else(
            || format!("{UNTITLED}, a project that was never saved"),
            |name| name.to_string_lossy().into_owned(),
        )
}

/// How long ago `then` was, in words: to the minute, the hour or the day.
#[must_use]
pub fn ago(then: SystemTime, now: SystemTime) -> String {
    let Ok(passed) = now.duration_since(then) else {
        // The clock was put back since.
        return "a moment ago".to_owned();
    };
    let count = |every: u64, one: &str, many: &str| {
        let whole = passed.as_secs() / every;
        if whole == 1 {
            format!("1 {one} ago")
        } else {
            format!("{whole} {many} ago")
        }
    };
    const MINUTE: u64 = 60;
    const HOUR: u64 = 60 * MINUTE;
    const DAY: u64 = 24 * HOUR;
    match passed {
        short if short < Duration::from_secs(MINUTE) => "less than a minute ago".to_owned(),
        short if short < Duration::from_secs(HOUR) => count(MINUTE, "minute", "minutes"),
        short if short < Duration::from_secs(DAY) => count(HOUR, "hour", "hours"),
        _ => count(DAY, "day", "days"),
    }
}

/// Offers the copies of unsaved work that earlier runs left behind.
/// Escape, or a click outside the box, leaves them.
pub fn recovery(ctx: &egui::Context, copies: &[Recovered]) -> Option<Recovery> {
    let mut answer = None;
    let now = SystemTime::now();
    let modal = egui::Modal::new(egui::Id::unique("kerf recovery")).show(ctx, |ui| {
        ui.set_width(520.0);
        ui.heading(RECOVERY_HEADING);
        ui.add_space(6.0);
        ui.add(
            egui::Label::new(
                "Kerf closed before this work was saved, and kept a copy of it. Open a copy to \
                 go on with it, and save it to keep it. A copy you discard is gone for good.",
            )
            .wrap(),
        );
        ui.add_space(8.0);
        for (place, copy) in copies.iter().enumerate() {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.strong(copy_name(copy));
                ui.label(copy.written.map_or_else(
                    || "Kept at a time that is not known".to_owned(),
                    |written| format!("Kept {}", ago(written, now)),
                ));
                if let Some(project) = &copy.project {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(format!("From {}", project.display())).weak(),
                        )
                        .truncate(),
                    );
                }
                ui.horizontal(|ui| {
                    let open = ui.button("Open").accessible_name(open_button(copy));
                    if open.clicked() {
                        answer = Some(Recovery::Open(place));
                    }
                    let discard = ui.button(DISCARD).accessible_name(discard_button(copy));
                    if discard.clicked() {
                        answer = Some(Recovery::Discard(place));
                    }
                });
            });
        }
        ui.add_space(8.0);
        if ui.button(LEAVE).clicked() {
            answer = Some(Recovery::Leave);
        }
    });
    if answer.is_none() && modal.should_close() {
        answer = Some(Recovery::Leave);
    }
    answer
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// How long ago, by hand: 59 s is under a minute; 60 s is 1 minute;
    /// 3,599 s is 59 minutes; 3,600 s is 1 hour; 86,399 s is 23 hours;
    /// 86,400 s is 1 day; 200,000 s is 2 days (172,800 s) and some.
    #[test]
    fn how_long_ago_is_said_to_the_minute_the_hour_or_the_day() {
        let then = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        let after = |seconds: u64| ago(then, then + Duration::from_secs(seconds));
        assert_eq!(after(0), "less than a minute ago");
        assert_eq!(after(59), "less than a minute ago");
        assert_eq!(after(60), "1 minute ago");
        assert_eq!(after(3_599), "59 minutes ago");
        assert_eq!(after(3_600), "1 hour ago");
        assert_eq!(after(86_399), "23 hours ago");
        assert_eq!(after(86_400), "1 day ago");
        assert_eq!(after(200_000), "2 days ago");
        // A clock that was put back does not make nonsense.
        assert_eq!(ago(then, then - Duration::from_secs(5)), "a moment ago");
    }

    #[test]
    fn a_copy_is_called_by_its_projects_file_or_as_never_saved() {
        let copy = |project: Option<&str>| Recovered {
            copy: PathBuf::from("/state/kerf/copy-1.kerf"),
            project: project.map(PathBuf::from),
            written: None,
        };
        assert_eq!(copy_name(&copy(Some("/home/me/bench.kerf"))), "bench.kerf");
        assert_eq!(
            copy_name(&copy(None)),
            "Untitled, a project that was never saved"
        );
        assert_eq!(
            open_button(&copy(Some("/home/me/bench.kerf"))),
            "Open the copy of bench.kerf"
        );
        assert_eq!(
            discard_button(&copy(Some("/home/me/bench.kerf"))),
            "Discard the copy of bench.kerf"
        );
    }

    #[test]
    fn the_warning_says_what_loses_the_changes() {
        assert_eq!(
            unsaved_warning("bench.kerf", Intent::Quit),
            "\u{201c}bench.kerf\u{201d} has changes that are not saved. Closing Kerf without \
             saving loses them."
        );
        assert!(unsaved_warning("Untitled", Intent::New).contains("Starting a new project"));
        assert!(unsaved_warning("Untitled", Intent::Open).contains("Opening another project"));
    }
}
