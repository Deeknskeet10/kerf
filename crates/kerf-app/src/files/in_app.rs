// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The file dialog drawn inside the app's own window.
//!
//! It shows a [`Browser`] and calls one of its methods for each thing the
//! user does. What the dialog decides is decided there.

use std::path::Path;

use eframe::egui;

use super::browser::{Browser, Entry, Kind, Step, shown_name};
use super::{FileDialog, Reply, Request};
use crate::fields::{problem_text, select_all};

/// The heading of the dialog when it asks for a project to open.
pub const OPEN_HEADING: &str = "Open a project";
/// The heading of the dialog when it asks where to save.
pub const SAVE_HEADING: &str = "Save the project as";
/// The name of the field that holds the folder's path.
pub const FOLDER_FIELD: &str = "Folder";
/// The name of the field that holds the file's name.
pub const NAME_FIELD: &str = "File name";

/// How wide the dialog is, in points.
const WIDTH: f32 = 520.0;
/// How tall the list of the folder's contents is, in points.
const LIST_HEIGHT: f32 = 260.0;

/// The file dialog drawn inside the app's own window.
#[derive(Debug, Default)]
pub struct InAppDialog {
    browser: Option<Browser>,
    /// Whether the keyboard is still to be put in the name field, which
    /// happens once when the dialog opens.
    name_wants_focus: bool,
}

impl InAppDialog {
    /// Opens the dialog on `file`, a file that is there, asking whether to
    /// replace it. The desktop's chooser asks only about the name the user
    /// gave it, and Kerf may have added the extension to that name since.
    /// "Keep it" goes back to the name, in the dialog, as it does when the
    /// question comes in the dialog itself.
    #[cfg_attr(
        not(target_os = "linux"),
        expect(dead_code, reason = "only the desktop's chooser on Linux asks this")
    )]
    pub fn ask_before_replacing(&mut self, request: &Request, file: &Path) {
        let folder = file.parent().unwrap_or(file);
        let mut browser = Browser::new(request, folder);
        // The question names this very file. Its name in the field is for
        // reading: a name that is not text shows made readable, and is
        // only written under that name if the user saves it from the field.
        browser.ask_to_replace(file.to_owned(), shown_name(file));
        self.browser = Some(browser);
        self.name_wants_focus = false;
    }

    /// What the dialog shows, while it is open.
    #[cfg(all(test, target_os = "linux"))]
    pub fn browser(&self) -> Option<&Browser> {
        self.browser.as_ref()
    }
}

impl FileDialog for InAppDialog {
    fn ask(&mut self, request: Request, folder: &Path) {
        self.browser = Some(Browser::new(&request, folder));
        self.name_wants_focus = true;
    }

    fn show(&mut self, ctx: &egui::Context) -> Reply {
        let Some(browser) = &mut self.browser else {
            return Reply::Closed;
        };
        let mut reply = Reply::Waiting;
        // Escape gives up the question about replacing a file if that is
        // on show, and otherwise the whole dialog.
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            if browser.replacing().is_some() {
                browser.keep();
            } else {
                reply = Reply::Cancelled;
            }
        }
        let name_wants_focus = std::mem::take(&mut self.name_wants_focus);
        egui::Modal::new(egui::Id::unique("kerf file dialog")).show(ctx, |ui| {
            ui.set_width(WIDTH);
            if let Some(step) = contents(ui, browser, name_wants_focus) {
                reply = step;
            }
        });
        if reply != Reply::Waiting {
            self.browser = None;
        }
        reply
    }

    fn is_open(&self) -> bool {
        self.browser.is_some()
    }
}

/// Draws the dialog. Returns the answer in the frame the user gives one.
fn contents(ui: &mut egui::Ui, browser: &mut Browser, name_wants_focus: bool) -> Option<Reply> {
    ui.heading(match (browser.exporting(), browser.is_saving()) {
        (Some(heading), _) => heading,
        (None, true) => SAVE_HEADING,
        (None, false) => OPEN_HEADING,
    });
    ui.add_space(6.0);

    let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
    ui.horizontal(|ui| {
        let label = ui.label(FOLDER_FIELD);
        let up = egui::Button::new("Up one folder");
        let room = ui.available_width() - 120.0;
        let id = ui.make_persistent_id("kerf file dialog folder");
        let field = ui
            .add(
                egui::TextEdit::singleline(&mut browser.folder_text)
                    .id(id)
                    .desired_width(room),
            )
            .labelled_by(label.id);
        if field.gained_focus() {
            select_all(ui.ctx(), id, &browser.folder_text);
        }
        if field.lost_focus() && enter {
            browser.go_to_typed();
        }
        if ui.add(up).clicked() {
            browser.go_up();
        }
    });

    ui.add_space(4.0);
    let mut picked: Option<(Entry, bool)> = None;
    egui::Frame::group(ui.style()).show(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("kerf file dialog list")
            .max_height(LIST_HEIGHT)
            .min_scrolled_height(LIST_HEIGHT)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                list(ui, browser, &mut picked);
            });
    });
    let mut step = Step::Stay;
    if let Some((entry, twice)) = picked {
        browser.pick(&entry);
        if twice && entry.kind == Kind::Project {
            step = browser.confirm();
        }
    }

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let label = ui.label(NAME_FIELD);
        let id = ui.make_persistent_id("kerf file dialog name");
        let field = ui
            .add(
                egui::TextEdit::singleline(&mut browser.name)
                    .id(id)
                    .desired_width(ui.available_width()),
            )
            .labelled_by(label.id);
        if name_wants_focus {
            field.request_focus();
        }
        if field.gained_focus() {
            select_all(ui.ctx(), id, &browser.name);
        }
        if field.lost_focus() && enter {
            step = browser.confirm();
        }
    });

    if let Some(problem) = browser.problem() {
        ui.add_space(4.0);
        ui.add(egui::Label::new(problem_text(ui, problem)).wrap());
    }

    ui.add_space(8.0);
    let mut reply = None;
    if let Some(taken) = browser.replacing().map(shown_name) {
        let what = if browser.exporting().is_some() {
            "this list"
        } else {
            "this project"
        };
        ui.add(
            egui::Label::new(format!(
                "\u{201c}{taken}\u{201d} is already in this folder. Replace it with {what}?"
            ))
            .wrap(),
        );
        ui.horizontal(|ui| {
            if ui.button("Replace").clicked() {
                step = browser.replace();
            }
            if ui.button("Keep it").clicked() {
                browser.keep();
            }
        });
    } else {
        ui.horizontal(|ui| {
            let go = if browser.is_saving() { "Save" } else { "Open" };
            if ui.button(go).clicked() {
                step = browser.confirm();
            }
            if ui.button("Cancel").clicked() {
                reply = Some(Reply::Cancelled);
            }
        });
    }
    match step {
        Step::Chosen(file) => Some(Reply::Chosen(file)),
        Step::Stay => reply,
    }
}

/// Draws what the folder holds. A click on an entry is noted in `picked`,
/// with whether it was a double click.
fn list(ui: &mut egui::Ui, browser: &Browser, picked: &mut Option<(Entry, bool)>) {
    let entries = browser.entries();
    let exporting = browser.exporting().is_some();
    if entries.is_empty() {
        if exporting {
            ui.weak(format!(
                "This folder holds no folders and no .{} files.",
                browser.extension()
            ));
        } else {
            ui.weak("This folder holds no folders and no Kerf projects.");
        }
        return;
    }
    let files = if exporting {
        format!(".{} files", browser.extension())
    } else {
        "Projects".to_owned()
    };
    let mut section = |ui: &mut egui::Ui, heading: &str, kind: Kind| {
        let mut of_kind = entries.iter().filter(|entry| entry.kind == kind).peekable();
        if of_kind.peek().is_none() {
            return;
        }
        ui.weak(heading);
        for entry in of_kind {
            let chosen = kind == Kind::Project && entry.shown == browser.name;
            let row = ui.selectable_label(chosen, &entry.shown);
            if row.double_clicked() {
                *picked = Some((entry.clone(), true));
            } else if row.clicked() {
                *picked = Some((entry.clone(), false));
            }
        }
        ui.add_space(4.0);
    };
    section(ui, "Folders", Kind::Folder);
    section(ui, &files, Kind::Project);
}
