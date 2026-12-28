// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the in-app file dialog knows: which folder it is in, what is in
//! it, the name that is typed, and the question before a file is replaced.
//!
//! Nothing here draws. [`super::in_app`] shows a [`Browser`] and calls one
//! method for each thing the user does, so the dialog's rules are tested
//! with a folder and no window.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use kerf_io::EXTENSION;

use super::Request;

/// What an entry of a folder is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A folder, to go into.
    Folder,
    /// A project file.
    Project,
}

/// One thing in the folder that the dialog lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its name as the system holds it.
    pub name: OsString,
    /// Its name as text, for showing.
    pub shown: String,
    /// What it is.
    pub kind: Kind,
}

/// What a step in the dialog led to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The dialog stays open: something else is needed first, and
    /// [`Browser::problem`] or [`Browser::replacing`] says what.
    Stay,
    /// The user has chosen this file.
    Chosen(PathBuf),
}

/// The state of the in-app file dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Browser {
    saving: bool,
    /// What the files it lists and saves end with: `kerf` for a project.
    extension: &'static str,
    /// The heading of a dialog that saves something other than the
    /// project. `None` for a project.
    exporting: Option<&'static str>,
    folder: PathBuf,
    /// The text in the folder field. It is the folder's path until the
    /// user types in it.
    pub folder_text: String,
    /// The folders, then the projects, each in order of name. Things whose
    /// names start with a dot are left out, as a file manager does.
    entries: Vec<Entry>,
    /// The text in the name field.
    pub name: String,
    /// A file that is there already and would be replaced. The dialog asks
    /// before it goes on.
    replacing: Option<PathBuf>,
    /// What stopped the last step, for the user.
    problem: Option<String>,
}

impl Browser {
    /// A dialog for `request` that starts in `folder`.
    #[must_use]
    pub fn new(request: &Request, folder: &Path) -> Self {
        let (saving, name, extension, exporting) = match request {
            Request::Open => (false, String::new(), EXTENSION, None),
            Request::Save { name } => (true, name.clone(), EXTENSION, None),
            Request::Export {
                name,
                extension,
                heading,
            } => (true, name.clone(), *extension, Some(*heading)),
        };
        let mut browser = Self {
            saving,
            extension,
            exporting,
            folder: folder.to_owned(),
            folder_text: folder.display().to_string(),
            entries: Vec::new(),
            name,
            replacing: None,
            problem: None,
        };
        browser.go_to(folder);
        browser
    }

    /// Whether the dialog is for saving.
    #[must_use]
    pub const fn is_saving(&self) -> bool {
        self.saving
    }

    /// The heading of a dialog that saves something other than the
    /// project, such as a list. `None` for a project.
    #[must_use]
    pub const fn exporting(&self) -> Option<&'static str> {
        self.exporting
    }

    /// What the files the dialog lists end with, without the dot.
    #[must_use]
    pub const fn extension(&self) -> &'static str {
        self.extension
    }

    /// The folder on show.
    #[cfg(test)]
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// What the folder holds: its folders, then its projects.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// What stopped the last step, in words for the user.
    #[must_use]
    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// The file that is there already and would be replaced, while the
    /// dialog is asking about it.
    #[must_use]
    pub fn replacing(&self) -> Option<&Path> {
        self.replacing.as_deref()
    }

    /// Goes to another folder. If it cannot be listed, the dialog stays
    /// where it is and says why.
    pub fn go_to(&mut self, folder: &Path) {
        self.replacing = None;
        match list(folder, self.extension) {
            Ok(entries) => {
                self.entries = entries;
                self.folder = folder.to_owned();
                self.folder_text = folder.display().to_string();
                self.problem = None;
            }
            Err(error) => {
                self.problem = Some(format!("{} cannot be listed: {error}", folder.display()));
            }
        }
    }

    /// Goes to the folder this one is in. At the top there is nowhere to
    /// go.
    pub fn go_up(&mut self) {
        if let Some(parent) = self.folder.parent().map(Path::to_owned) {
            self.go_to(&parent);
        }
    }

    /// The user pressed Enter in the folder field: goes to what is typed
    /// there. A path to a project file goes to its folder and puts its name
    /// in the name field.
    pub fn go_to_typed(&mut self) {
        let typed = PathBuf::from(self.folder_text.trim());
        if typed.is_file()
            && let (Some(parent), Some(name)) = (typed.parent(), typed.file_name())
        {
            let name = name.to_string_lossy().into_owned();
            self.go_to(parent);
            self.name = name;
            return;
        }
        self.go_to(&typed);
    }

    /// The user clicked an entry: a folder is gone into, and a project's
    /// name is put in the name field.
    pub fn pick(&mut self, entry: &Entry) {
        match entry.kind {
            Kind::Folder => {
                let folder = self.folder.join(&entry.name);
                self.go_to(&folder);
            }
            Kind::Project => {
                self.name.clone_from(&entry.shown);
                self.problem = None;
                self.replacing = None;
            }
        }
    }

    /// The user pressed Open or Save, or Enter in the name field.
    ///
    /// Opening needs the name of a file that is there. Saving needs a name:
    /// `.kerf` is added if it is missing, and if a file of that name is
    /// there already the dialog asks before it goes on. Saving something
    /// other than the project adds its own extension, and refuses a name
    /// that ends in `.kerf`: a project file is never written over that way.
    pub fn confirm(&mut self) -> Step {
        self.replacing = None;
        let name = self.name.trim();
        if name.is_empty() {
            self.problem = Some(match (self.saving, self.exporting) {
                (_, Some(_)) => "Type a name for the file.".to_owned(),
                (true, None) => "Type a name for the project.".to_owned(),
                (false, None) => "Choose a project from the list, or type its name.".to_owned(),
            });
            return Step::Stay;
        }
        if name.contains(['/', '\\']) || name == "." || name == ".." {
            self.problem = Some(
                "A name cannot hold a slash. Choose the folder above, and type only the name here."
                    .to_owned(),
            );
            return Step::Stay;
        }
        if self.exporting.is_some() && has_extension(Path::new(name), EXTENSION) {
            self.problem = Some(format!(
                "A name ending in .{EXTENSION} is for a project, and this is not one. Type a \
                 name that ends in .{}.",
                self.extension
            ));
            return Step::Stay;
        }
        let file = self.folder.join(with_extension(name, self.extension));
        let there = file.try_exists().unwrap_or(false);
        if !self.saving {
            if there && file.is_file() {
                self.problem = None;
                return Step::Chosen(file);
            }
            self.problem = Some(format!(
                "There is no project called \u{201c}{}\u{201d} in this folder.",
                shown_name(&file)
            ));
            return Step::Stay;
        }
        if file.is_dir() {
            self.problem = Some(format!(
                "\u{201c}{}\u{201d} is a folder. Type another name.",
                shown_name(&file)
            ));
            return Step::Stay;
        }
        self.problem = None;
        if there {
            self.replacing = Some(file);
            return Step::Stay;
        }
        Step::Chosen(file)
    }

    /// Asks whether to replace `file`, which another chooser named, with
    /// `name` in the name field. Replace answers with `file` itself.
    #[cfg_attr(
        not(target_os = "linux"),
        expect(dead_code, reason = "only the desktop's chooser on Linux asks this")
    )]
    pub fn ask_to_replace(&mut self, file: PathBuf, name: String) {
        self.name = name;
        self.problem = None;
        self.replacing = Some(file);
    }

    /// The user agreed to replace the file that is there.
    pub fn replace(&mut self) -> Step {
        match self.replacing.take() {
            Some(file) => Step::Chosen(file),
            None => Step::Stay,
        }
    }

    /// The user would rather keep the file that is there: back to the
    /// name.
    pub fn keep(&mut self) {
        self.replacing = None;
    }
}

/// Whether a file's name ends in `.extension`, whatever its capitals.
pub fn has_extension(file: &Path, extension: &str) -> bool {
    file.extension()
        .is_some_and(|has| has.eq_ignore_ascii_case(extension))
}

/// `name` with `.extension` on the end, unless it is there already.
fn with_extension(name: &str, extension: &str) -> PathBuf {
    let path = PathBuf::from(name);
    if has_extension(&path, extension) {
        path
    } else {
        PathBuf::from(format!("{name}.{extension}"))
    }
}

/// The last part of a path, for showing.
pub fn shown_name(file: &Path) -> String {
    file.file_name().map_or_else(
        || file.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// The folders and the files that end in `.extension` in `folder`: folders
/// first, each group in order of name without regard to capitals.
fn list(folder: &Path, extension: &str) -> std::io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(folder)? {
        // One entry that cannot be read does not hide the others.
        let Ok(entry) = entry else {
            continue;
        };
        let name = entry.file_name();
        let shown = name.to_string_lossy().into_owned();
        if shown.starts_with('.') {
            continue;
        }
        let path = entry.path();
        // `is_dir` and `is_file` follow a link to what it points at.
        let kind = if path.is_dir() {
            Kind::Folder
        } else if path.is_file() && has_extension(&path, extension) {
            Kind::Project
        } else {
            continue;
        };
        entries.push(Entry { name, shown, kind });
    }
    entries.sort_by_key(|entry| {
        (
            entry.kind == Kind::Project,
            entry.shown.to_lowercase(),
            entry.shown.clone(),
        )
    });
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folder::TestFolder;

    fn names(browser: &Browser) -> Vec<(&str, Kind)> {
        browser
            .entries()
            .iter()
            .map(|entry| (entry.shown.as_str(), entry.kind))
            .collect()
    }

    fn save_request(name: &str) -> Request {
        Request::Save {
            name: name.to_owned(),
        }
    }

    /// A folder with two folders, two projects, a file that is not a
    /// project and two things whose names start with a dot.
    fn furnished(test: &str) -> TestFolder {
        let folder = TestFolder::new(test);
        for name in ["Shop", "attic", ".git"] {
            fs::create_dir(folder.path().join(name)).unwrap();
        }
        for name in ["bench.kerf", "Stool.KERF", "notes.txt", ".hidden.kerf"] {
            fs::write(folder.path().join(name), "").unwrap();
        }
        folder
    }

    /// Folders come first, then projects, each in order of name whatever
    /// the capitals. Other files and dot names are not listed.
    #[test]
    fn a_folder_lists_its_folders_then_its_projects() {
        let folder = furnished("lists");
        let browser = Browser::new(&Request::Open, folder.path());
        assert_eq!(
            names(&browser),
            [
                ("attic", Kind::Folder),
                ("Shop", Kind::Folder),
                ("bench.kerf", Kind::Project),
                ("Stool.KERF", Kind::Project),
            ]
        );
        assert_eq!(browser.folder(), folder.path());
        assert_eq!(browser.folder_text, folder.path().display().to_string());
        assert_eq!(browser.problem(), None);
    }

    /// Clicking a folder goes into it, Up comes back out, and a folder
    /// that is not there leaves the dialog where it was with the reason.
    #[test]
    fn folders_are_gone_into_and_come_out_of() {
        let folder = furnished("walks");
        fs::write(folder.path().join("Shop").join("vise.kerf"), "").unwrap();
        let mut browser = Browser::new(&Request::Open, folder.path());

        let shop = browser.entries()[1].clone();
        browser.pick(&shop);
        assert_eq!(browser.folder(), folder.path().join("Shop"));
        assert_eq!(names(&browser), [("vise.kerf", Kind::Project)]);

        browser.go_up();
        assert_eq!(browser.folder(), folder.path());
        assert_eq!(browser.entries().len(), 4);

        let missing = folder.path().join("no-such-folder");
        browser.folder_text = missing.display().to_string();
        browser.go_to_typed();
        assert_eq!(browser.folder(), folder.path(), "the dialog stays put");
        let problem = browser.problem().expect("the reason is given");
        assert!(
            problem.starts_with(&format!("{} cannot be listed: ", missing.display())),
            "{problem}"
        );

        // A path typed with spaces round it is still found.
        browser.folder_text = format!("  {}  ", folder.path().join("attic").display());
        browser.go_to_typed();
        assert_eq!(browser.folder(), folder.path().join("attic"));
        assert_eq!(browser.problem(), None);
    }

    /// Typing the whole path of a project into the folder field goes to
    /// its folder and names the file.
    #[test]
    fn a_typed_path_to_a_project_names_the_project() {
        let folder = furnished("typed-file");
        let mut browser = Browser::new(&Request::Open, &folder.path().join("Shop"));
        browser.folder_text = folder.path().join("bench.kerf").display().to_string();
        browser.go_to_typed();
        assert_eq!(browser.folder(), folder.path());
        assert_eq!(browser.name, "bench.kerf");
        assert_eq!(
            browser.confirm(),
            Step::Chosen(folder.path().join("bench.kerf"))
        );
    }

    /// Opening needs a project that is there: picked from the list, or
    /// typed with or without `.kerf`.
    #[test]
    fn opening_needs_a_project_that_is_there() {
        let folder = furnished("opens");
        let mut browser = Browser::new(&Request::Open, folder.path());
        assert!(!browser.is_saving());

        assert_eq!(browser.confirm(), Step::Stay);
        assert_eq!(
            browser.problem(),
            Some("Choose a project from the list, or type its name.")
        );

        let bench = browser.entries()[2].clone();
        browser.pick(&bench);
        assert_eq!(browser.name, "bench.kerf");
        assert_eq!(browser.problem(), None);
        assert_eq!(
            browser.confirm(),
            Step::Chosen(folder.path().join("bench.kerf"))
        );

        browser.name = "bench".to_owned();
        assert_eq!(
            browser.confirm(),
            Step::Chosen(folder.path().join("bench.kerf"))
        );

        browser.name = "chair".to_owned();
        assert_eq!(browser.confirm(), Step::Stay);
        assert_eq!(
            browser.problem(),
            Some("There is no project called \u{201c}chair.kerf\u{201d} in this folder.")
        );
    }

    /// Saving under a new name is chosen at once, with `.kerf` added when
    /// it is missing and not added twice.
    #[test]
    fn saving_adds_the_extension_once() {
        let folder = furnished("saves");
        let mut browser = Browser::new(&save_request("Untitled.kerf"), folder.path());
        assert!(browser.is_saving());
        assert_eq!(browser.name, "Untitled.kerf");
        assert_eq!(
            browser.confirm(),
            Step::Chosen(folder.path().join("Untitled.kerf"))
        );

        browser.name = "  workbench ".to_owned();
        assert_eq!(
            browser.confirm(),
            Step::Chosen(folder.path().join("workbench.kerf"))
        );
        browser.name = "table.Kerf".to_owned();
        assert_eq!(
            browser.confirm(),
            Step::Chosen(folder.path().join("table.Kerf"))
        );
        // A dot in the name is part of the name.
        browser.name = "bench v1.2".to_owned();
        assert_eq!(
            browser.confirm(),
            Step::Chosen(folder.path().join("bench v1.2.kerf"))
        );
    }

    /// A name that is taken is asked about first. Keeping the file goes
    /// back to the name; replacing it chooses the file.
    #[test]
    fn a_file_that_is_there_is_asked_about_before_it_is_replaced() {
        let folder = furnished("replaces");
        let taken = folder.path().join("bench.kerf");
        let mut browser = Browser::new(&save_request("bench"), folder.path());

        assert_eq!(browser.confirm(), Step::Stay);
        assert_eq!(browser.replacing(), Some(taken.as_path()));
        assert_eq!(browser.problem(), None);

        browser.keep();
        assert_eq!(browser.replacing(), None);
        assert_eq!(browser.replace(), Step::Stay, "nothing is asked any more");

        assert_eq!(browser.confirm(), Step::Stay);
        assert_eq!(browser.replace(), Step::Chosen(taken));
        assert_eq!(browser.replacing(), None);
    }

    /// A list is saved under its own extension, among files of its own
    /// kind, and never as a project file.
    #[test]
    fn a_list_is_saved_as_its_own_kind_and_never_as_a_project() {
        let folder = furnished("exports");
        fs::write(folder.path().join("old-cut-list.csv"), "").unwrap();
        let request = Request::Export {
            name: "bench-cut-list.csv".to_owned(),
            extension: "csv",
            heading: "Save the cut list as CSV",
        };
        let mut browser = Browser::new(&request, folder.path());
        assert!(browser.is_saving());
        assert_eq!(browser.exporting(), Some("Save the cut list as CSV"));
        assert_eq!(
            names(&browser),
            [
                ("attic", Kind::Folder),
                ("Shop", Kind::Folder),
                ("old-cut-list.csv", Kind::Project),
            ]
        );
        assert_eq!(
            browser.confirm(),
            Step::Chosen(folder.path().join("bench-cut-list.csv"))
        );
        browser.name = "legs".to_owned();
        assert_eq!(
            browser.confirm(),
            Step::Chosen(folder.path().join("legs.csv"))
        );
        for name in ["bench.kerf", "new.KERF"] {
            browser.name = name.to_owned();
            assert_eq!(browser.confirm(), Step::Stay, "{name}");
            assert_eq!(
                browser.problem(),
                Some(
                    "A name ending in .kerf is for a project, and this is not one. Type a name \
                     that ends in .csv."
                ),
                "{name}"
            );
        }
        browser.name = String::new();
        assert_eq!(browser.confirm(), Step::Stay);
        assert_eq!(browser.problem(), Some("Type a name for the file."));
    }

    /// Names the dialog will not take, each with its reason.
    #[test]
    fn a_name_that_will_not_do_is_refused_with_a_reason() {
        let folder = furnished("refuses");
        let mut browser = Browser::new(&save_request(""), folder.path());

        browser.name = "   ".to_owned();
        assert_eq!(browser.confirm(), Step::Stay);
        assert_eq!(browser.problem(), Some("Type a name for the project."));

        for name in ["Shop/vise", "..\\vise", ".."] {
            browser.name = name.to_owned();
            assert_eq!(browser.confirm(), Step::Stay, "{name}");
            assert!(
                browser
                    .problem()
                    .is_some_and(|problem| problem.starts_with("A name cannot hold a slash.")),
                "{name}: {:?}",
                browser.problem()
            );
        }

        fs::create_dir(folder.path().join("crate.kerf")).unwrap();
        browser.name = "crate".to_owned();
        assert_eq!(browser.confirm(), Step::Stay);
        assert_eq!(
            browser.problem(),
            Some("\u{201c}crate.kerf\u{201d} is a folder. Type another name.")
        );
        assert_eq!(browser.replacing(), None);
    }
}
