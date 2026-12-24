// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Writing the files a command makes.

use std::fs;
use std::path::Path;

use crate::error::CliError;

/// Refuses a path that plainly cannot be written, before any work is done
/// for it: one inside a folder that does not exist, or one that is a folder
/// itself.
///
/// This is a courtesy and not a promise. A path that passes may still fail
/// in [`write`], and that failure is reported there.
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

/// Writes `bytes` to `file`, replacing what is there.
///
/// # Errors
///
/// Returns an error that names the file and what the system said.
pub fn write(file: &Path, bytes: &[u8]) -> Result<(), CliError> {
    fs::write(file, bytes).map_err(|source| CliError::Write {
        file: file.to_owned(),
        source,
    })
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
