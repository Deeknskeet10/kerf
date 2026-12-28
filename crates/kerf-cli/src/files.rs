// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Checking where a command's files are to go, before any work is done.
//!
//! The writing itself is `kerf-io`'s: `kerf_io::write_in_one_step` for one
//! file, and `kerf_io::write_beside` for a command that writes two and wants
//! both in place or neither. There is one way to write a file in Kerf, and
//! it is there (`docs/adr/0010-the-project-file.md`).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::error::CliError;

/// Refuses a path that plainly cannot be written, before any work is done
/// for it: one inside a folder that does not exist, or one that is a folder
/// itself.
///
/// This is a courtesy and not a promise. A path that passes may still fail
/// when it is written, and that failure is reported then.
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

/// Whether `file` is a Kerf project by its name: it ends in `.kerf`, in
/// capital or small letters.
fn named_as_a_project(file: &Path) -> bool {
    file.extension()
        .is_some_and(|ends| ends.eq_ignore_ascii_case(kerf_io::EXTENSION))
}

/// [`check_target`] for a picture, which is also never written over a
/// project.
///
/// `shot` takes the picture's file last and the project before it, and the
/// project may be left out. So `shot bench.kerf`, with the picture's file
/// forgotten, asks for a picture of the demo part to be written over the
/// project. A file named as a project is refused as the place for a
/// picture, whether or not it is there yet.
///
/// # Errors
///
/// Returns an error that names the file and what is wrong with it.
pub fn check_picture_target(file: &Path) -> Result<(), CliError> {
    if named_as_a_project(file) {
        return Err(CliError::NamedAsAProject(file.to_owned()));
    }
    check_target(file)
}

/// [`check_target`] for any file a command writes from a project: a list,
/// a CSV, a PDF or a model. It is never written over a project, by name,
/// whether or not one is there yet.
///
/// # Errors
///
/// Returns an error that names the file and what is wrong with it.
pub fn check_output_target(file: &Path) -> Result<(), CliError> {
    if named_as_a_project(file) {
        return Err(CliError::NotOverAProject(file.to_owned()));
    }
    check_target(file)
}

/// Whether `one` and `other` name the same place in the same folder, however
/// the folder is written. Both folders must be there: a path that has
/// passed [`check_target`], or a file that has been read.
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
    use std::fs;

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

    /// A folder of one test's own holding `out.txt`, and that file's path.
    fn folder_with_a_file(test: &str) -> (PathBuf, PathBuf) {
        let folder =
            std::env::temp_dir().join(format!("kerf-cli-files-{}-{test}", std::process::id()));
        // Left over from a run that was killed.
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("out.txt");
        fs::write(&file, "old").unwrap();
        (folder, file)
    }

    #[test]
    fn one_place_is_one_place_however_its_folder_is_written() {
        let (folder, file) = folder_with_a_file("same-place");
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

    /// A picture is not written to a file named as a project, there or not,
    /// and the check comes before the one for the folder: the name alone is
    /// enough. Any other name is checked as every file is.
    #[test]
    fn a_picture_is_not_written_where_a_project_is_kept() {
        for project in ["bench.kerf", "BENCH.KERF", "no-such-folder/bench.Kerf"] {
            let file = Path::new(project);
            assert!(
                matches!(
                    check_picture_target(file),
                    Err(CliError::NamedAsAProject(named)) if named == file
                ),
                "{project}"
            );
        }
        for picture in ["bench.png", "bench.kerf.png", "kerf", "bench"] {
            assert!(
                check_picture_target(Path::new(picture)).is_ok(),
                "{picture}"
            );
        }
        assert!(matches!(
            check_picture_target(Path::new("no-such-folder/bench.png")),
            Err(CliError::NoSuchFolder { .. })
        ));
    }
}
