// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Copies of unsaved work, and finding them after a run that ended badly.
//!
//! While a project has changes that are not saved, the app keeps a copy of
//! it in the user's state folder, written at most once a minute. It is not
//! kept beside the project, so a shared or synchronised project folder does
//! not fill with churn (`docs/adr/0010-the-project-file.md`). Saving
//! removes the copy. A copy that is still there when Kerf starts means the
//! run that wrote it ended badly, and the app offers it.
//!
//! How the pieces are kept apart:
//!
//! - **A copy is a project file** with a note in front of it, in comment
//!   lines, of where the project lives. So [`crate::load`] opens a copy as
//!   it is, and the note and the copy are one file, written in one step.
//! - **Each run writes under a name of its own**, so two Kerfs running at
//!   once do not write over each other's copy.
//! - **A run holds a lock on a small file beside its copy** for as long as
//!   it runs. The system drops the lock when the run ends, however it ends.
//!   So a copy whose lock is held belongs to a Kerf that is still running
//!   and is not offered, and a copy whose lock is free was left behind. A
//!   process number is not used for this: after a restart the number of a
//!   Kerf that crashed soon belongs to some other program, and its copy
//!   would then never be offered. Linux, Windows and macOS all have such
//!   locks. On a system or a disk without them nothing can be told, and
//!   every copy but this run's own is offered.

use std::ffi::OsStr;
use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use kerf_core::{Document, StateId};
use toml::de::{DeTable, DeValue};

use crate::spelling::quoted;
use crate::{EXTENSION, ProjectError, to_text, write_in_one_step};

/// The least time between two copies of unsaved work: one minute.
pub const AUTOSAVE_INTERVAL: Duration = Duration::from_secs(60);

/// The folder under the user's state folder that copies are kept in.
const FOLDER: [&str; 2] = ["kerf", "recovery"];

/// What the name of the small file a run holds its lock on ends in.
const LOCK_EXTENSION: &str = "lock";

/// The first line of a copy, for a person who finds the file.
const NOTE: &str =
    "# A copy of unsaved work, written by Kerf. Kerf offers it when it next starts.\n";

/// What the line that notes where the project lives starts with. The path
/// follows, written as a TOML string.
const PROJECT_NOTE: &str = "# project = ";

/// How many names a run tries for its copy. Each after the first is taken
/// only if the one before is in use: by a copy that a run with the same
/// process number left behind, and that nobody has opened or discarded yet.
const NAMES_TRIED: u32 = 1000;

/// Copies of unsaved work, kept in the user's state folder.
///
/// The app asks [`Autosave::is_due`] as often as it likes, calls
/// [`Autosave::write`] when the answer is yes, and calls
/// [`Autosave::clear`] after a save. At start-up it shows what
/// [`Autosave::left_behind`] finds.
#[derive(Debug)]
pub struct Autosave {
    folder: PathBuf,
    /// This run's own copy, from its first write until it is cleared.
    claim: Option<Claim>,
    /// The state of the document that the copy on the disk holds.
    written: Option<StateId>,
    /// When a copy was last written or tried, counted from the app's start.
    last_try: Option<Duration>,
}

/// A copy found at start-up: the last run that wrote it did not remove it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recovered {
    /// The copy. It is a project file: [`crate::load`] opens it, and says
    /// why if it cannot be read.
    pub copy: PathBuf,
    /// Where the project lives, so that the next save can go there. `None`
    /// if the project was never saved, if its path could not be written as
    /// text, or if the copy cannot be read.
    pub project: Option<PathBuf>,
    /// When the copy was written, if the system says.
    pub written: Option<SystemTime>,
}

impl Autosave {
    /// Copies kept where this system keeps a user's state: on Linux
    /// `$XDG_STATE_HOME/kerf/recovery`, which is
    /// `~/.local/state/kerf/recovery` unless set otherwise. Windows and
    /// macOS have no folder for state, so the one for an app's own data on
    /// this machine is used: `%LOCALAPPDATA%\kerf\recovery` and
    /// `~/Library/Application Support/kerf/recovery`.
    ///
    /// `None` where the system gives no such folder. The app then runs
    /// without copies, and says so. Nothing is made on the disk until the
    /// first copy is written.
    #[must_use]
    pub fn for_this_user() -> Option<Self> {
        recovery_folder(dirs::state_dir(), dirs::data_local_dir()).map(Self::in_folder)
    }

    /// Copies kept in `folder`, which is made when the first is written.
    #[must_use]
    pub const fn in_folder(folder: PathBuf) -> Self {
        Self {
            folder,
            claim: None,
            written: None,
            last_try: None,
        }
    }

    /// The folder the copies are kept in.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Whether a copy should be written now: there are changes that are
    /// not saved, the document's state is not the one the copy holds, and
    /// at least [`AUTOSAVE_INTERVAL`] has passed since a copy was last
    /// written or tried. The first copy of a run is due as soon as there is
    /// a change.
    ///
    /// `now` is the time since the app started. The caller gives it, so
    /// that nothing here reads a clock.
    #[must_use]
    pub fn is_due(&self, changed: bool, state: StateId, now: Duration) -> bool {
        changed
            && self.written != Some(state)
            && self
                .last_try
                .is_none_or(|last| now.saturating_sub(last) >= AUTOSAVE_INTERVAL)
    }

    /// Writes a copy of `document`, replacing this run's earlier copy in
    /// one step. `project` is where the project lives, or `None` if it has
    /// never been saved. `state` and `now` are noted for
    /// [`Autosave::is_due`].
    ///
    /// # Errors
    ///
    /// [`ProjectError::Write`] if the folder cannot be made or the copy
    /// cannot be written. The earlier copy is then as it was. The try still
    /// counts for the interval, so a full disk is tried once a minute and
    /// not on every frame.
    pub fn write(
        &mut self,
        document: &Document,
        project: Option<&Path>,
        state: StateId,
        now: Duration,
    ) -> Result<(), ProjectError> {
        self.last_try = Some(now);
        let claim = match self.claim.take() {
            Some(claim) => claim,
            None => Claim::in_folder(&self.folder)?,
        };
        let copy = &self.claim.insert(claim).copy;
        write_in_one_step(copy, copy_text(document, project).as_bytes())?;
        self.written = Some(state);
        Ok(())
    }

    /// Removes this run's copy: after a save, or on closing with nothing
    /// left unsaved. Does nothing if there is none.
    ///
    /// # Errors
    ///
    /// [`ProjectError::Remove`] if the copy is there and cannot be removed.
    pub fn clear(&mut self) -> Result<(), ProjectError> {
        self.written = None;
        if let Some(claim) = &self.claim {
            remove(&claim.copy)?;
        }
        if let Some(claim) = self.claim.take() {
            claim.release();
        }
        Ok(())
    }

    /// The copies that earlier runs left behind, oldest first.
    ///
    /// A copy is listed whether or not it can be read, so that the user can
    /// be told of it and can discard it: opening it with [`crate::load`]
    /// says what is wrong. This run's own copy is not listed, and neither
    /// is the copy of another Kerf that is still running (see the module's
    /// notes for the systems where that cannot be told).
    ///
    /// # Errors
    ///
    /// [`ProjectError::Read`] if the folder is there and cannot be listed.
    /// A folder that is not there holds no copies.
    pub fn left_behind(&self) -> Result<Vec<Recovered>, ProjectError> {
        let unlisted = |source| ProjectError::Read {
            file: self.folder.clone(),
            source,
        };
        let entries = match fs::read_dir(&self.folder) {
            Ok(entries) => entries,
            // No copy was ever written.
            Err(none) if none.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(source) => return Err(unlisted(source)),
        };
        let mut found = Vec::new();
        for entry in entries {
            let copy = entry.map_err(unlisted)?.path();
            let own = self.claim.as_ref().is_some_and(|claim| claim.copy == copy);
            if !is_a_copy(&copy) || own || owner_is_running(&copy) {
                continue;
            }
            found.push(Recovered {
                project: noted_project(&copy),
                written: fs::metadata(&copy).and_then(|about| about.modified()).ok(),
                copy,
            });
        }
        // A copy with no time comes first: `None` sorts before any time.
        found.sort_by(|one, other| (one.written, &one.copy).cmp(&(other.written, &other.copy)));
        Ok(found)
    }

    /// Removes a copy that was left behind, once the user has opened it or
    /// said it is not wanted. Does nothing if it is already gone.
    ///
    /// # Errors
    ///
    /// [`ProjectError::NotACopy`] if the file is not a copy in this folder:
    /// nothing is removed then. [`ProjectError::Remove`] if it cannot be
    /// removed.
    pub fn discard(&self, recovered: &Recovered) -> Result<(), ProjectError> {
        let copy = &recovered.copy;
        if copy.parent() != Some(self.folder.as_path()) || !has_a_copy_name(copy) {
            return Err(ProjectError::NotACopy {
                file: copy.clone(),
                folder: self.folder.clone(),
            });
        }
        remove(copy)?;
        // The lock file of a run that is gone has no more use. If its run
        // is still there, the file is that run's to remove.
        if !owner_is_running(copy) {
            let _ = fs::remove_file(lock_file_of(copy));
        }
        Ok(())
    }

    /// Ends this value as a run that is killed ends: the lock is dropped,
    /// as the system drops it, and the copy and the lock file stay.
    #[cfg(test)]
    fn end_badly(mut self) {
        drop(self.claim.take().map(|claim| claim.lock));
    }
}

impl Drop for Autosave {
    /// A run that ends in good order gives up its lock file. Its copy
    /// stays if it was not cleared, and the next run finds it.
    fn drop(&mut self) {
        if let Some(claim) = self.claim.take() {
            claim.release();
        }
    }
}

/// The folder for copies, given what the system offers: the folder for
/// state where there is one, and otherwise the folder for an app's own data
/// on this machine.
fn recovery_folder(state: Option<PathBuf>, local_data: Option<PathBuf>) -> Option<PathBuf> {
    let mut folder = state.or(local_data)?;
    folder.extend(FOLDER);
    Some(folder)
}

/// One run's right to a name in the folder: its copy, and the lock that
/// shows the run is still there.
#[derive(Debug)]
struct Claim {
    copy: PathBuf,
    lock_file: PathBuf,
    /// Held open, and locked, for as long as this run may write the copy.
    lock: File,
}

impl Claim {
    /// Takes a name in `folder` that no copy has, making the folder first
    /// if it is not there.
    fn in_folder(folder: &Path) -> Result<Self, ProjectError> {
        let failed = |file: &Path, source| ProjectError::Write {
            file: file.to_owned(),
            source,
        };
        fs::create_dir_all(folder).map_err(|source| failed(folder, source))?;
        for count in 0..NAMES_TRIED {
            // No two runs at once share a process number, so only a run
            // that is gone, or this one, can hold a name that starts so.
            let name = format!("{}-{count}", std::process::id());
            let copy = folder.join(format!("{name}.{EXTENSION}"));
            let lock_file = folder.join(format!("{name}.{LOCK_EXTENSION}"));
            // `create_new` fails if the name is taken, so a name is never
            // shared and a file that is there is never written over.
            let lock = match File::options()
                .write(true)
                .create_new(true)
                .open(&lock_file)
            {
                Ok(lock) => lock,
                Err(taken) if taken.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(source) => return Err(failed(&lock_file, source)),
            };
            // A copy by this name with no lock file was left by a run that
            // ended in good order without clearing it. It is the user's
            // unsaved work and not ours to write over.
            if copy.try_exists().unwrap_or(true) {
                drop(lock);
                let _ = fs::remove_file(&lock_file);
                continue;
            }
            // Where the system has no locks this fails, and that is all
            // right: other Kerfs are then offered this copy while this run
            // is still here, which is the most that can be done there.
            let _ = lock.lock();
            return Ok(Self {
                copy,
                lock_file,
                lock,
            });
        }
        Err(failed(
            folder,
            io::Error::new(
                io::ErrorKind::AlreadyExists,
                "too many copies of unsaved work are kept there already",
            ),
        ))
    }

    /// Gives the name up: the lock is dropped and its file removed. The
    /// copy is not touched.
    fn release(self) {
        drop(self.lock);
        // Nothing depends on this file once the lock is gone.
        let _ = fs::remove_file(&self.lock_file);
    }
}

/// The small file that the run which writes `copy` holds its lock on.
fn lock_file_of(copy: &Path) -> PathBuf {
    copy.with_extension(LOCK_EXTENSION)
}

/// Whether the Kerf that wrote `copy` is still running: its lock is held.
/// `false` where that cannot be told.
fn owner_is_running(copy: &Path) -> bool {
    // No lock file: the run gave it up, or never had one.
    let Ok(lock) = File::open(lock_file_of(copy)) else {
        return false;
    };
    // A lock that is taken here is dropped again when `lock` is closed, at
    // the end of this function.
    matches!(lock.try_lock(), Err(TryLockError::WouldBlock))
}

/// Whether the name is one a copy has: it ends in the project file's
/// extension and does not start with a dot, as the half-written files of
/// [`write_in_one_step`] do.
fn has_a_copy_name(path: &Path) -> bool {
    path.extension() == Some(OsStr::new(EXTENSION))
        && path
            .file_name()
            .is_some_and(|name| !name.as_encoded_bytes().starts_with(b"."))
}

/// Whether `path` is a copy: a file with a copy's name.
fn is_a_copy(path: &Path) -> bool {
    has_a_copy_name(path) && path.is_file()
}

/// Removes a file. One that is already gone counts as removed.
fn remove(file: &Path) -> Result<(), ProjectError> {
    match fs::remove_file(file) {
        Ok(()) => Ok(()),
        Err(gone) if gone.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(ProjectError::Remove {
            file: file.to_owned(),
            source,
        }),
    }
}

/// The text of a copy: the note, then the project file.
///
/// The note is in comment lines, which the project reader skips, so the
/// copy opens as a project. A path that is not Unicode cannot be written
/// into a text file. It is left out, and the copy is then offered as a
/// project that was never saved, which costs the user one choice of where
/// to save and never sends a save to the wrong place.
fn copy_text(document: &Document, project: Option<&Path>) -> String {
    let mut text = String::from(NOTE);
    match project.map(Path::to_str) {
        Some(Some(project)) => {
            text.push_str(PROJECT_NOTE);
            text.push_str(&quoted(project));
            text.push('\n');
        }
        Some(None) => text.push_str("# The path of the project cannot be written as text.\n"),
        None => text.push_str("# The project was never saved.\n"),
    }
    text.push_str(&to_text(document));
    text
}

/// Where the project of a copy lives, as the copy's note says. `None` if
/// the copy cannot be read or has no such note.
fn noted_project(copy: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(copy).ok()?;
    let noted = text
        .lines()
        .take_while(|line| line.starts_with('#'))
        .find_map(|line| line.strip_prefix(PROJECT_NOTE))?;
    // The path was written as a TOML string, so the TOML reader reads it
    // back, with whatever it had to escape.
    let line = format!("project = {noted}");
    let table = DeTable::parse(&line).ok()?;
    match table.get_ref().get("project")?.get_ref() {
        DeValue::String(project) => Some(PathBuf::from(project.as_ref())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use kerf_core::{
        Category, Colour, Command, Dimension, Editor, Face, Grain, GroupId, Joint, JointId, Length,
        Meeting, Member, Part, PartId, Placement, Point3, Setting, Species, SpeciesId, SpeciesKind,
        Stock, StockId, Units, Value,
    };

    use super::*;
    use crate::test_folder::{TestFolder, names_in};
    use crate::{load, save};

    fn document() -> Document {
        Document::empty(
            Units::Millimetres,
            Species {
                id: SpeciesId::new("pine"),
                name: "Pine".to_owned(),
                kind: SpeciesKind::Softwood,
                colour: Colour::new(200, 170, 120),
            },
            "Parts",
        )
        .unwrap()
    }

    /// An editor, the state it starts in, and a second state reached by a
    /// change.
    fn two_states() -> (Editor, StateId, StateId) {
        let mut editor = Editor::new(document());
        let first = editor.state();
        assert!(
            editor
                .run("Units", Command::SetUnits(Units::DecimalInches))
                .unwrap()
        );
        let second = editor.state();
        assert_ne!(first, second);
        (editor, first, second)
    }

    const fn seconds(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    /// This process's own copy and lock file names, for the tests that look
    /// at what is in the folder.
    fn own_names(count: u32) -> (String, String) {
        let number = std::process::id();
        (
            format!("{number}-{count}.kerf"),
            format!("{number}-{count}.lock"),
        )
    }

    #[test]
    fn the_interval_is_one_minute() {
        assert_eq!(AUTOSAVE_INTERVAL.as_secs(), 60);
    }

    #[test]
    fn nothing_is_due_while_nothing_is_unsaved() {
        let (_, first, _) = two_states();
        let autosave = Autosave::in_folder(PathBuf::from("never-made"));
        assert!(!autosave.is_due(false, first, seconds(0)));
        assert!(!autosave.is_due(false, first, seconds(3600)));
    }

    #[test]
    fn the_first_copy_is_due_as_soon_as_there_is_a_change() {
        let (_, first, _) = two_states();
        let autosave = Autosave::in_folder(PathBuf::from("never-made"));
        assert!(autosave.is_due(true, first, seconds(0)));
    }

    /// A copy written at 10 s holds the first state. The same state is
    /// never due again, however long it has been.
    #[test]
    fn a_state_that_was_written_is_not_due_again() {
        let folder = TestFolder::new("autosave-same-state");
        let (editor, _, second) = two_states();
        let mut autosave = Autosave::in_folder(folder.path().join("recovery"));
        autosave
            .write(editor.document(), None, second, seconds(10))
            .unwrap();
        assert!(!autosave.is_due(true, second, seconds(10)));
        assert!(!autosave.is_due(true, second, seconds(10 + 3600)));
    }

    /// A copy written at 10 s. Another state is due once a minute has
    /// passed: at 10 + 60 = 70 s, and not a millisecond before.
    #[test]
    fn another_state_is_due_only_after_the_interval() {
        let folder = TestFolder::new("autosave-interval");
        let (editor, first, second) = two_states();
        let mut autosave = Autosave::in_folder(folder.path().join("recovery"));
        autosave
            .write(editor.document(), None, first, seconds(10))
            .unwrap();
        assert!(!autosave.is_due(true, second, seconds(10)));
        assert!(!autosave.is_due(true, second, seconds(11)));
        assert!(!autosave.is_due(true, second, Duration::from_millis(69_999)));
        assert!(autosave.is_due(true, second, seconds(70)));
        assert!(autosave.is_due(true, second, seconds(500)));
        // With nothing unsaved it is still not due.
        assert!(!autosave.is_due(false, second, seconds(500)));
        // A clock that runs backwards does not make a copy due.
        assert!(!autosave.is_due(true, second, seconds(5)));
    }

    /// A folder cannot be made inside a file, so this write fails. It still
    /// counts as a try at 10 s: the next is due at 70 s.
    #[test]
    fn a_write_that_fails_is_tried_again_only_after_the_interval() {
        let folder = TestFolder::new("autosave-fails");
        let in_the_way = folder.path().join("a-file");
        fs::write(&in_the_way, "not a folder").unwrap();
        let (editor, first, _) = two_states();
        let mut autosave = Autosave::in_folder(in_the_way.join("recovery"));
        let error = autosave
            .write(editor.document(), None, first, seconds(10))
            .unwrap_err();
        assert!(matches!(error, ProjectError::Write { .. }), "{error:?}");
        assert!(!autosave.is_due(true, first, seconds(69)));
        assert!(autosave.is_due(true, first, seconds(70)));
        assert_eq!(fs::read(&in_the_way).unwrap(), b"not a folder");
    }

    /// The next run finds the copy, with the place the project lives, and
    /// the copy opens as the document it was written from.
    #[test]
    fn a_copy_left_by_a_run_that_was_killed_is_found_by_the_next() {
        let folder = TestFolder::new("autosave-found");
        let recovery = folder.path().join("state").join("recovery");
        let project = folder.path().join("bench.kerf");
        let (editor, _, second) = two_states();
        let mut killed = Autosave::in_folder(recovery.clone());
        killed
            .write(editor.document(), Some(&project), second, seconds(10))
            .unwrap();
        killed.end_badly();

        let next = Autosave::in_folder(recovery.clone());
        let found = next.left_behind().unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].copy, recovery.join(own_names(0).0));
        assert_eq!(found[0].project, Some(project));
        assert!(found[0].written.is_some());
        assert_eq!(load(&found[0].copy).unwrap(), *editor.document());
    }

    const fn mm(millimetres: i64) -> Length {
        Length::from_nm(millimetres * Length::NM_PER_MM)
    }

    /// The first joint of [`joined`]: a corner, with a setting of each of
    /// the five kinds of value and a length below zero, in an order that
    /// is not the alphabet's. 2 1/2 in is 5/2 x 25,400,000 = 63,500,000 nm,
    /// and -1/8 in is -(25,400,000 / 8) = -3,175,000 nm.
    fn tenon() -> Joint {
        Joint {
            id: JointId::new(1),
            kind: "mortise-and-tenon".to_owned(),
            rules: 1,
            meeting: Meeting::Corner {
                meets: Member::new(PartId::new(2), Face::Top),
                receives: Member::new(PartId::new(1), Face::Right),
                end: Face::Top,
            },
            settings: vec![
                Setting::new("length", Value::Length(Length::from_nm(63_500_000))),
                Setting::new(
                    "shoulder offset",
                    Value::Length(Length::from_nm(-3_175_000)),
                ),
                Setting::new("through", Value::Toggle(true)),
                Setting::new("pins", Value::Count(3)),
                Setting::new("side", Value::Choice("upper".to_owned())),
                Setting::new("slope", Value::Slope { rise: 1, run: 6 }),
            ],
        }
    }

    /// The second joint of [`joined`]: of a kind no Kerf knows, and with
    /// nothing set.
    fn made_up() -> Joint {
        Joint {
            id: JointId::new(2),
            kind: "made-up/v9".to_owned(),
            rules: 7,
            meeting: Meeting::Cross {
                one: Member::new(PartId::new(3), Face::Front),
                other: Member::new(PartId::new(1), Face::Back),
            },
            settings: Vec::new(),
        }
    }

    /// An editor on a project with joints: three sticks, and [`tenon`] and
    /// [`made_up`] between them, each added by a command as the app adds
    /// one. The stick is made up for this test, 50 mm by 30 mm, and is no
    /// size anything is sold in.
    fn joined() -> Editor {
        let mut editor = Editor::new(document());
        let stick = Stock {
            id: StockId::new("stick"),
            name: "Stick".to_owned(),
            category: Category::Other,
            width: Dimension::Fixed(mm(50)),
            thickness: Dimension::Fixed(mm(30)),
            suggested_length: mm(600),
            lengths: vec![mm(2400)],
            grain: Grain::AlongLength,
            species: vec![SpeciesId::new("pine")],
            source: "made up for the tests".to_owned(),
            rough_thickness: None,
        };
        let add = Command::AddStock {
            stock: stick.clone(),
            at: 0,
        };
        assert!(editor.run("Stock", add).unwrap());
        let layer = editor.document().layers()[0].id;
        for (number, name, x) in [(1, "Leg", 0), (2, "Rail", 100), (3, "Stretcher", 200)] {
            let part = Part::of_stock(
                PartId::new(number),
                name,
                &stick,
                SpeciesId::new("pine"),
                layer,
                Placement::at(Point3::new(mm(x), Length::ZERO, Length::ZERO)),
            );
            let add = Command::add_part(editor.document(), part);
            assert!(editor.run("Part", add).unwrap());
        }
        for joint in [tenon(), made_up()] {
            let add = Command::add_joint(editor.document(), joint);
            assert!(editor.run("Joint", add).unwrap());
        }
        editor
    }

    /// The last lines of a copy of [`joined`], set down by hand: the two
    /// joints as the project file writes them
    /// (`docs/adr/0012-joints-in-the-document.md`).
    const JOINTS_OF_THE_COPY: &str = r#"
[[joint]]
id = 1
kind = "mortise-and-tenon"
rules = 1
meeting = "corner"
parts = [2, 1]
faces = ["top", "right"]
end = "top"

[joint.set]
length = "2 1/2 in"
"shoulder offset" = "-1/8 in"
through = true
pins = 3
side = { choice = "upper" }
slope = { rise = 1, run = 6 }

[[joint]]
id = 2
kind = "made-up/v9"
rules = 7
meeting = "cross"
parts = [3, 1]
faces = ["front", "back"]
"#;

    /// A copy is the project file with a note in front, and since format 2
    /// the project file holds joints. So joints that were never saved come
    /// back from a copy: each with its two members the right way round and
    /// what it sets in the order it was set, a joint of a kind this Kerf
    /// does not know among them. A later copy holds the joints as they
    /// were then. And what is recovered, saved as a project and opened
    /// again, still has them.
    #[test]
    fn a_recovered_copy_keeps_its_joints() {
        let folder = TestFolder::new("autosave-joints");
        let recovery = folder.path().join("recovery");
        let mut editor = joined();
        let mut killed = Autosave::in_folder(recovery.clone());

        // The first copy, at 10 s: both joints.
        killed
            .write(editor.document(), None, editor.state(), seconds(10))
            .unwrap();
        let copy = recovery.join(own_names(0).0);
        let text = fs::read_to_string(&copy).unwrap();
        assert!(text.ends_with(JOINTS_OF_THE_COPY), "{text}");
        let first = load(&copy).unwrap();
        assert_eq!(first, *editor.document());
        assert_eq!(first.joints(), [tenon(), made_up()]);

        // Then the work goes on: the joint of the made-up kind is taken
        // out, and the tenon is no longer through and has 4 pins. The next
        // copy is due at 10 + 60 = 70 s, and Kerf is killed after it.
        let changed = Joint {
            settings: vec![
                Setting::new("length", Value::Length(Length::from_nm(63_500_000))),
                Setting::new(
                    "shoulder offset",
                    Value::Length(Length::from_nm(-3_175_000)),
                ),
                Setting::new("through", Value::Toggle(false)),
                Setting::new("pins", Value::Count(4)),
                Setting::new("side", Value::Choice("upper".to_owned())),
                Setting::new("slope", Value::Slope { rise: 1, run: 6 }),
            ],
            ..tenon()
        };
        assert!(
            editor
                .run("Remove", Command::RemoveJoint(JointId::new(2)))
                .unwrap()
        );
        assert!(
            editor
                .run("Set", Command::ReplaceJoint(changed.clone()))
                .unwrap()
        );
        assert!(killed.is_due(true, editor.state(), seconds(70)));
        killed
            .write(editor.document(), None, editor.state(), seconds(70))
            .unwrap();
        killed.end_badly();

        // The next run is offered the copy, and it opens as the document
        // was when the copy was written.
        let found = Autosave::in_folder(recovery).left_behind().unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].copy, copy);
        let recovered = load(&found[0].copy).unwrap();
        assert_eq!(recovered, *editor.document());
        assert_eq!(recovered.joints(), [changed]);
        assert_ne!(recovered, first);

        // Saved as a project, what was recovered still has its joint.
        let project = folder.path().join("bench.kerf");
        save(&project, &recovered).unwrap();
        let saved = load(&project).unwrap();
        assert_eq!(saved, recovered);
        assert_eq!(saved.joints().len(), 1);
        assert_eq!(saved.joints()[0].setting("pins"), Some(&Value::Count(4)));
        assert_eq!(
            saved.joints()[0].setting("shoulder offset"),
            Some(&Value::Length(Length::from_nm(-3_175_000)))
        );
    }

    /// A copy is the project file with a note in front, and since format 4
    /// the project file holds a part's group. So groups that were never
    /// saved come back from a copy: the Leg and the Rail grouped in one
    /// step, as the window groups, and the Stretcher in none. Each part in
    /// a group has its `group` line straight after its `layer`.
    #[test]
    fn a_recovered_copy_keeps_its_groups() {
        let folder = TestFolder::new("autosave-groups");
        let mut editor = joined();
        let group = editor.document().next_group_id();
        assert_eq!(group, GroupId::new(1));
        let grouping = Command::All(
            [1, 2]
                .map(|part| Command::SetGroup {
                    part: PartId::new(part),
                    group: Some(group),
                })
                .to_vec(),
        );
        assert!(editor.run("Group", grouping).unwrap());
        let mut killed = Autosave::in_folder(folder.path().to_owned());
        killed
            .write(editor.document(), None, editor.state(), seconds(10))
            .unwrap();
        killed.end_badly();

        let found = Autosave::in_folder(folder.path().to_owned())
            .left_behind()
            .unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        let text = fs::read_to_string(&found[0].copy).unwrap();
        assert_eq!(
            text.matches("\nlayer = 1\ngroup = 1\n").count(),
            2,
            "{text}"
        );
        assert_eq!(text.matches("\ngroup = ").count(), 2, "{text}");
        let recovered = load(&found[0].copy).unwrap();
        assert_eq!(recovered, *editor.document());
        let members: Vec<u64> = recovered
            .group_members(group)
            .map(|part| part.id.get())
            .collect();
        assert_eq!(members, [1, 2]);
        assert_eq!(recovered.part(PartId::new(3)).unwrap().group, None);
    }

    #[test]
    fn a_copy_of_a_project_never_saved_says_so() {
        let folder = TestFolder::new("autosave-never-saved");
        let (editor, _, second) = two_states();
        let mut killed = Autosave::in_folder(folder.path().to_owned());
        killed
            .write(editor.document(), None, second, seconds(0))
            .unwrap();
        killed.end_badly();
        let found = Autosave::in_folder(folder.path().to_owned())
            .left_behind()
            .unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].project, None);
        let text = fs::read_to_string(&found[0].copy).unwrap();
        assert!(
            text.starts_with(
                "# A copy of unsaved work, written by Kerf. Kerf offers it when it next \
                 starts.\n# The project was never saved.\nkerf = 4\n"
            ),
            "{text}"
        );
    }

    /// A path with a quote, a backslash, a letter outside ASCII and a line
    /// break in it is noted on one line and read back as it was.
    #[test]
    fn the_place_of_the_project_is_read_back_whatever_its_name_holds() {
        let folder = TestFolder::new("autosave-odd-path");
        let project = PathBuf::from("/home/somebody/my \"best\" bench\\ch\u{ea}ne\nv2.kerf");
        let (editor, _, second) = two_states();
        let mut killed = Autosave::in_folder(folder.path().to_owned());
        killed
            .write(editor.document(), Some(&project), second, seconds(0))
            .unwrap();
        killed.end_badly();
        let found = Autosave::in_folder(folder.path().to_owned())
            .left_behind()
            .unwrap();
        assert_eq!(found[0].project, Some(project));
        let text = fs::read_to_string(&found[0].copy).unwrap();
        assert_eq!(
            text.lines().nth(1),
            Some(
                "# project = \"/home/somebody/my \\\"best\\\" bench\\\\ch\u{ea}ne\\u000Av2.kerf\""
            )
        );
        assert_eq!(load(&found[0].copy).unwrap(), *editor.document());
    }

    /// A run that ends in good order without clearing its copy gives up
    /// its lock file and leaves the copy, which the next run finds.
    #[test]
    fn a_copy_left_by_a_run_that_ended_in_good_order_is_found_too() {
        let folder = TestFolder::new("autosave-dropped");
        let (editor, _, second) = two_states();
        let mut ended = Autosave::in_folder(folder.path().to_owned());
        ended
            .write(editor.document(), None, second, seconds(0))
            .unwrap();
        drop(ended);
        assert_eq!(names_in(folder.path()), [own_names(0).0.as_str()]);
        let found = Autosave::in_folder(folder.path().to_owned())
            .left_behind()
            .unwrap();
        assert_eq!(found.len(), 1);
    }

    /// Two Kerfs at once: each writes under its own name, and neither is
    /// offered the other's copy or its own while both are running.
    #[test]
    fn the_copy_of_a_kerf_that_is_still_running_is_not_offered() {
        let folder = TestFolder::new("autosave-running");
        let (editor, first, second) = two_states();
        let mut one = Autosave::in_folder(folder.path().to_owned());
        let mut other = Autosave::in_folder(folder.path().to_owned());
        one.write(editor.document(), None, first, seconds(0))
            .unwrap();
        other
            .write(editor.document(), None, second, seconds(0))
            .unwrap();
        let (first_copy, first_lock) = own_names(0);
        let (second_copy, second_lock) = own_names(1);
        assert_eq!(
            names_in(folder.path()),
            [
                first_copy.as_str(),
                first_lock.as_str(),
                second_copy.as_str(),
                second_lock.as_str()
            ]
        );
        assert_eq!(one.left_behind().unwrap(), []);
        assert_eq!(other.left_behind().unwrap(), []);
        let third = Autosave::in_folder(folder.path().to_owned());
        assert_eq!(third.left_behind().unwrap(), []);

        // One of them is killed. The other two are now offered its copy,
        // and still not the copy of the one that runs.
        one.end_badly();
        let offered = third.left_behind().unwrap();
        assert_eq!(offered.len(), 1, "{offered:?}");
        assert_eq!(offered[0].copy, folder.path().join(&first_copy));
        assert_eq!(other.left_behind().unwrap(), offered);
    }

    #[test]
    fn clearing_removes_the_copy_and_leaves_the_folder_empty() {
        let folder = TestFolder::new("autosave-clear");
        let (editor, first, second) = two_states();
        let mut autosave = Autosave::in_folder(folder.path().to_owned());
        // Nothing written yet: nothing to clear.
        autosave.clear().unwrap();
        autosave
            .write(editor.document(), None, first, seconds(0))
            .unwrap();
        assert_eq!(names_in(folder.path()).len(), 2, "the copy and its lock");
        autosave.clear().unwrap();
        assert!(names_in(folder.path()).is_empty());
        assert_eq!(
            Autosave::in_folder(folder.path().to_owned())
                .left_behind()
                .unwrap(),
            []
        );
        // The state that was cleared is due again, but only once the
        // interval since the last write has passed: 0 + 60 s.
        assert!(!autosave.is_due(true, first, seconds(59)));
        assert!(autosave.is_due(true, first, seconds(60)));
        // And a copy can be written again afterwards.
        autosave
            .write(editor.document(), None, second, seconds(60))
            .unwrap();
        assert_eq!(names_in(folder.path()).len(), 2);
    }

    /// The second write replaces the first: one copy, holding the later
    /// document.
    #[test]
    fn a_later_copy_replaces_the_earlier_one() {
        let folder = TestFolder::new("autosave-replaces");
        let before = document();
        let (editor, first, second) = two_states();
        let mut autosave = Autosave::in_folder(folder.path().to_owned());
        autosave.write(&before, None, first, seconds(0)).unwrap();
        autosave
            .write(editor.document(), None, second, seconds(60))
            .unwrap();
        let (copy, lock) = own_names(0);
        assert_eq!(names_in(folder.path()), [copy.as_str(), lock.as_str()]);
        assert_eq!(load(&folder.path().join(copy)).unwrap(), *editor.document());
        assert_ne!(before, *editor.document());
    }

    #[test]
    fn discarding_removes_a_copy_that_was_left_behind() {
        let folder = TestFolder::new("autosave-discard");
        let (editor, _, second) = two_states();
        let mut killed = Autosave::in_folder(folder.path().to_owned());
        killed
            .write(editor.document(), None, second, seconds(0))
            .unwrap();
        killed.end_badly();
        let next = Autosave::in_folder(folder.path().to_owned());
        let found = next.left_behind().unwrap();
        assert_eq!(found.len(), 1);
        next.discard(&found[0]).unwrap();
        assert!(names_in(folder.path()).is_empty());
        assert_eq!(next.left_behind().unwrap(), []);
        // Discarding it a second time finds it gone, which is what was
        // asked for.
        next.discard(&found[0]).unwrap();
    }

    /// A slip in the caller must not delete a project: only a copy in the
    /// folder for copies is ever removed.
    #[test]
    fn only_a_copy_in_the_folder_is_ever_discarded() {
        let folder = TestFolder::new("autosave-discard-guard");
        let recovery = folder.path().join("recovery");
        fs::create_dir(&recovery).unwrap();
        let project = folder.path().join("bench.kerf");
        fs::write(&project, "the user's project").unwrap();
        let not_a_copy = recovery.join("notes.txt");
        fs::write(&not_a_copy, "something else").unwrap();
        let autosave = Autosave::in_folder(recovery.clone());
        for file in [&project, &not_a_copy] {
            let error = autosave
                .discard(&Recovered {
                    copy: file.clone(),
                    project: None,
                    written: None,
                })
                .unwrap_err();
            assert!(
                matches!(&error, ProjectError::NotACopy { file: named, folder }
                    if named == file && *folder == recovery),
                "{error:?}"
            );
            assert_eq!(
                error.to_string(),
                format!(
                    "{} was not removed: it is not a copy of unsaved work in {}",
                    file.display(),
                    recovery.display()
                )
            );
        }
        assert_eq!(fs::read(&project).unwrap(), b"the user's project");
        assert_eq!(fs::read(&not_a_copy).unwrap(), b"something else");
    }

    /// 0xFF is a byte that text never holds, so this copy cannot be read.
    /// It is listed all the same, opening it says why, and it can be
    /// discarded.
    #[test]
    fn a_copy_that_cannot_be_read_is_still_listed() {
        let folder = TestFolder::new("autosave-unreadable");
        let damaged = folder.path().join("77-0.kerf");
        fs::write(&damaged, [0xFF, 0xFE, b'k']).unwrap();
        let cut_short = folder.path().join("78-0.kerf");
        fs::write(
            &cut_short,
            "# project = \"/somewhere/bench.kerf\"\nkerf = 1\nunits = ",
        )
        .unwrap();
        let autosave = Autosave::in_folder(folder.path().to_owned());
        let mut found = autosave.left_behind().unwrap();
        found.sort_by(|one, other| one.copy.cmp(&other.copy));
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!((&found[0].copy, &found[0].project), (&damaged, &None));
        assert!(matches!(load(&damaged), Err(ProjectError::NotText { .. })));
        // The note of a copy that was cut short is still read.
        assert_eq!(
            found[1].project,
            Some(PathBuf::from("/somewhere/bench.kerf"))
        );
        assert!(matches!(
            load(&cut_short),
            Err(ProjectError::Unreadable { .. })
        ));
        autosave.discard(&found[0]).unwrap();
        autosave.discard(&found[1]).unwrap();
        assert!(names_in(folder.path()).is_empty());
    }

    /// Three copies written at 100 s, 200 s and 300 s after 1970, made in
    /// another order. They are listed by when they were written.
    #[test]
    fn copies_are_listed_oldest_first() {
        let folder = TestFolder::new("autosave-order");
        for (name, written) in [("5-0.kerf", 300), ("6-0.kerf", 100), ("4-0.kerf", 200)] {
            let copy = folder.path().join(name);
            fs::write(&copy, "kerf = 1\n").unwrap();
            File::options()
                .write(true)
                .open(&copy)
                .unwrap()
                .set_modified(SystemTime::UNIX_EPOCH + seconds(written))
                .unwrap();
        }
        let found = Autosave::in_folder(folder.path().to_owned())
            .left_behind()
            .unwrap();
        let names: Vec<_> = found
            .iter()
            .map(|recovered| recovered.copy.file_name().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["6-0.kerf", "4-0.kerf", "5-0.kerf"]);
        assert_eq!(
            found[0].written,
            Some(SystemTime::UNIX_EPOCH + seconds(100))
        );
    }

    /// Only copies are listed: not a lock file, not a file half written
    /// beside a copy, not a folder, not anything else.
    #[test]
    fn what_is_not_a_copy_is_not_listed() {
        let folder = TestFolder::new("autosave-others");
        for name in [
            "9-0.lock",
            ".9-0.kerf.kerf-9-0",
            "notes.txt",
            ".hidden.kerf",
        ] {
            fs::write(folder.path().join(name), "kerf = 1\n").unwrap();
        }
        fs::create_dir(folder.path().join("folder.kerf")).unwrap();
        let autosave = Autosave::in_folder(folder.path().to_owned());
        assert_eq!(autosave.left_behind().unwrap(), []);
    }

    #[test]
    fn a_folder_that_is_not_there_holds_no_copies() {
        let folder = TestFolder::new("autosave-no-folder");
        let autosave = Autosave::in_folder(folder.path().join("never").join("made"));
        assert_eq!(autosave.left_behind().unwrap(), []);
        assert!(names_in(folder.path()).is_empty(), "looking makes nothing");
    }

    /// A copy left under this process's own number, with no lock file, is
    /// someone's unsaved work. A new run takes the next name and leaves it.
    #[test]
    fn a_copy_left_under_this_runs_number_is_not_written_over() {
        let folder = TestFolder::new("autosave-same-number");
        let (left, _) = own_names(0);
        fs::write(folder.path().join(&left), "left behind").unwrap();
        let (editor, _, second) = two_states();
        let mut autosave = Autosave::in_folder(folder.path().to_owned());
        autosave
            .write(editor.document(), None, second, seconds(0))
            .unwrap();
        assert_eq!(fs::read(folder.path().join(&left)).unwrap(), b"left behind");
        let (copy, lock) = own_names(1);
        assert_eq!(
            names_in(folder.path()),
            [left.as_str(), copy.as_str(), lock.as_str()]
        );
        // The one left behind is offered, and this run's own is not.
        let found = autosave.left_behind().unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].copy, folder.path().join(&left));
    }

    /// Linux has a folder for state. Windows and macOS have none, and
    /// there the folder for an app's own data on the machine is used. With
    /// neither, there are no copies.
    #[test]
    fn copies_go_under_the_state_folder_or_failing_that_the_local_data_folder() {
        let state = PathBuf::from("/home/somebody/.local/state");
        let local = PathBuf::from("/home/somebody/.local/share");
        assert_eq!(
            recovery_folder(Some(state.clone()), Some(local.clone())),
            Some(state.join("kerf").join("recovery"))
        );
        assert_eq!(
            recovery_folder(None, Some(local.clone())),
            Some(local.join("kerf").join("recovery"))
        );
        assert_eq!(recovery_folder(None, None), None);
    }

    /// On Linux the folder follows `XDG_STATE_HOME` when that is set to a
    /// whole path, and is under the home folder otherwise. The test reads
    /// the same settings the program does, and makes nothing on the disk.
    #[cfg(target_os = "linux")]
    #[test]
    fn on_linux_the_folder_is_the_one_the_xdg_rules_give() {
        let Some(autosave) = Autosave::for_this_user() else {
            // No home folder at all, as in some build sandboxes.
            return;
        };
        let state = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|folder| folder.is_absolute());
        match state {
            Some(state) => assert_eq!(autosave.folder(), state.join("kerf").join("recovery")),
            None => assert!(
                autosave.folder().ends_with(".local/state/kerf/recovery"),
                "{}",
                autosave.folder().display()
            ),
        }
    }
}
