// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Writing the files a command makes.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use crate::error::CliError;

/// Refuses a path that plainly cannot be written, before any work is done
/// for it: one inside a folder that does not exist, or one that is a folder
/// itself.
///
/// This is a courtesy and not a promise. A path that passes may still fail
/// in [`save`], and that failure is reported there.
///
/// # Errors
///
/// Returns an error that names the file and what is wrong with it.
pub fn check_target(file: &Path) -> Result<(), CliError> {
    if file.is_dir() {
        return Err(CliError::IsAFolder(file.to_owned()));
    }
    // A bare file name has an empty parent, which is the current folder.
    match file.parent() {
        Some(folder) if !folder.as_os_str().is_empty() && !folder.is_dir() => {
            let (file, folder) = (file.to_owned(), folder.to_owned());
            // Something that is there and is not a folder, such as a file.
            Err(if folder.exists() {
                CliError::NotAFolder { file, folder }
            } else {
                CliError::NoSuchFolder { file, folder }
            })
        }
        _ => Ok(()),
    }
}

/// A file's bytes, saved under another name beside the place they are to
/// go, and not yet moved there.
///
/// [`Waiting::put_in_place`] moves it. Dropped before that, it removes what
/// it saved, so a command that fails part of the way leaves nothing behind
/// and leaves the file that was there as it was.
#[derive(Debug)]
pub struct Waiting {
    file: PathBuf,
    saved_as: PathBuf,
    in_place: bool,
}

impl Waiting {
    /// Moves the saved bytes to the file's own name, replacing what is
    /// there in one step: a reader sees the old file or the new one, never
    /// half of either.
    ///
    /// # Errors
    ///
    /// Returns an error that names the file and what the system said.
    pub fn put_in_place(mut self) -> Result<(), CliError> {
        fs::rename(&self.saved_as, &self.file).map_err(|source| CliError::Write {
            file: self.file.clone(),
            source,
        })?;
        self.in_place = true;
        Ok(())
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        if !self.in_place {
            // Nothing more can be done if this fails, and the failure that
            // brought us here is the one to report.
            let _ = fs::remove_file(&self.saved_as);
        }
    }
}

/// How many names [`save`] tries for the file it saves under. Each is taken
/// only if a file of that name is already there, left by a run of the same
/// process number that was killed.
const NAMES_TRIED: u32 = 16;

/// Saves `bytes` beside `file`, in the same folder, without touching `file`.
///
/// The name saved under starts with a dot and holds this process's number,
/// so two runs do not meet, and it is in the same folder so that moving it
/// into place is one step on the same disk.
///
/// # Errors
///
/// Returns an error that names `file` and what the system said.
pub fn save(file: &Path, bytes: &[u8]) -> Result<Waiting, CliError> {
    let failed = |source| CliError::Write {
        file: file.to_owned(),
        source,
    };
    let Some(name) = file.file_name() else {
        return Err(failed(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the path does not end in a file name",
        )));
    };
    let mut tried = 0;
    let (saved_as, mut saved) = loop {
        let mut saved_name = OsString::from(".");
        saved_name.push(name);
        saved_name.push(format!(".kerf-{}-{tried}", std::process::id()));
        let saved_as = file.with_file_name(saved_name);
        // `create_new` fails if the name is taken, so nothing that is
        // already there is written over or followed.
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&saved_as)
        {
            Ok(saved) => break (saved_as, saved),
            Err(taken) if taken.kind() == io::ErrorKind::AlreadyExists && tried < NAMES_TRIED => {
                tried += 1;
            }
            Err(source) => return Err(failed(source)),
        }
    };
    // From here on a failure removes the file again, through `Drop`.
    let waiting = Waiting {
        file: file.to_owned(),
        saved_as,
        in_place: false,
    };
    saved
        .write_all(bytes)
        .and_then(|()| saved.sync_all())
        .map_err(failed)?;
    Ok(waiting)
}

/// Writes `bytes` to `file`, replacing what is there in one step.
///
/// If `file` is a link to another file, the link is replaced and the other
/// file is left as it was.
///
/// # Errors
///
/// Returns an error that names the file and what the system said. The file
/// that was there is then as it was.
pub fn write(file: &Path, bytes: &[u8]) -> Result<(), CliError> {
    save(file, bytes)?.put_in_place()
}

/// Whether `one` and `other` name the same place in the same folder, however
/// the folder is written. Both have passed [`check_target`], so their
/// folders are there.
///
/// It does not see two spellings of one name on a system that takes capital
/// and small letters as the same.
///
/// # Errors
///
/// Returns an error that names the file whose folder could not be read.
pub fn same_place(one: &Path, other: &Path) -> Result<bool, CliError> {
    Ok(place(one)? == place(other)?)
}

/// The folder of `file` with every link followed, and the file's name in it.
fn place(file: &Path) -> Result<(PathBuf, Option<OsString>), CliError> {
    let folder = match file.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        // A bare file name is in the current folder.
        _ => Path::new("."),
    };
    let folder = folder.canonicalize().map_err(|source| CliError::Write {
        file: file.to_owned(),
        source,
    })?;
    Ok((folder, file.file_name().map(OsString::from)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_file_name_goes_into_the_current_folder() {
        assert!(check_target(Path::new("picture.png")).is_ok());
    }

    #[test]
    fn a_folder_is_not_a_file_to_write() {
        let folder = std::env::temp_dir();
        assert!(matches!(
            check_target(&folder),
            Err(CliError::IsAFolder(path)) if path == folder
        ));
    }

    /// A file cannot hold another file. The program that runs this test is
    /// a file that is certainly there.
    #[test]
    fn a_file_is_not_a_folder_to_write_into() {
        let not_a_folder = std::env::current_exe().unwrap();
        let file = not_a_folder.join("picture.png");
        assert!(matches!(
            check_target(&file),
            Err(CliError::NotAFolder { file: named, folder })
                if named == file && folder == not_a_folder
        ));
    }

    /// No system allows a zero byte in a file name, so this write fails on
    /// all of them, and the failure names the file.
    #[test]
    fn a_write_that_the_system_refuses_names_the_file() {
        let file = std::env::temp_dir().join("kerf-cli-\0-refused.png");
        assert!(matches!(
            write(&file, b"picture"),
            Err(CliError::Write { file: named, .. }) if named == file
        ));
    }

    /// A folder of one test's own holding `out.txt` with the text "old",
    /// and that file's path.
    fn folder_with_an_old_file(test: &str) -> (PathBuf, PathBuf) {
        let folder =
            std::env::temp_dir().join(format!("kerf-cli-files-{}-{test}", std::process::id()));
        // Left over from a run that was killed.
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("out.txt");
        fs::write(&file, "old").unwrap();
        (folder, file)
    }

    /// The names of everything in `folder`.
    fn names_in(folder: &Path) -> Vec<OsString> {
        let mut names: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_write_replaces_the_file_and_leaves_nothing_beside_it() {
        let (folder, file) = folder_with_an_old_file("replaces");
        write(&file, b"new").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "new");
        assert_eq!(names_in(&folder), ["out.txt"]);
        fs::remove_dir_all(&folder).unwrap();
    }

    /// What was saved and never put in place is removed again, and the file
    /// that was there is as it was all along.
    #[test]
    fn what_is_saved_and_given_up_leaves_the_old_file() {
        let (folder, file) = folder_with_an_old_file("given-up");
        let waiting = save(&file, b"new").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "old");
        assert_eq!(names_in(&folder).len(), 2, "the old file and the saved one");
        drop(waiting);
        assert_eq!(fs::read_to_string(&file).unwrap(), "old");
        assert_eq!(names_in(&folder), ["out.txt"]);
        fs::remove_dir_all(&folder).unwrap();
    }

    /// A run that was killed may have left the name this one would save
    /// under. That file is not ours to write over: the next name is taken.
    #[test]
    fn a_name_left_by_a_killed_run_is_stepped_over() {
        let (folder, file) = folder_with_an_old_file("stepped-over");
        let left = folder.join(format!(".out.txt.kerf-{}-0", std::process::id()));
        fs::write(&left, "left behind").unwrap();
        write(&file, b"new").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "new");
        assert_eq!(fs::read_to_string(&left).unwrap(), "left behind");
        assert_eq!(names_in(&folder).len(), 2);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn one_place_is_one_place_however_its_folder_is_written() {
        let (folder, file) = folder_with_an_old_file("same-place");
        fs::create_dir(folder.join("inner")).unwrap();
        let round_about = folder.join("inner").join("..").join("out.txt");
        assert!(same_place(&file, &folder.join(".").join("out.txt")).unwrap());
        assert!(same_place(&file, &round_about).unwrap());
        assert!(!same_place(&file, &folder.join("out.json")).unwrap());
        assert!(!same_place(&file, &folder.join("inner").join("out.txt")).unwrap());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_folder_that_does_not_exist_is_named() {
        let folder = std::env::temp_dir().join(format!("kerf-cli-{}-no-such", std::process::id()));
        let file = folder.join("picture.png");
        assert!(matches!(
            check_target(&file),
            Err(CliError::NoSuchFolder { file: named, folder: missing })
                if named == file && missing == folder
        ));
    }
}
