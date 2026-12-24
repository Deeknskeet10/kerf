// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Writes the test pieces of `tests/pieces/mod.rs` as STEP files into a
//! folder, each with the numbers it must measure beside it, for FreeCAD to
//! check.
//!
//! ```text
//! cargo run -p kerf-step --features step --example step_examples -- /some/folder
//!
//! env -i PATH="$PATH" HOME=/some/writable/folder PYTHONDONTWRITEBYTECODE=1 \
//!     freecadcmd "$PWD/crates/kerf-step/tests/verify_step.py" \
//!     --pass /some/folder/two-legs.step /some/folder/two-legs.expect.json </dev/null
//! ```
//!
//! For each piece it writes `<name>.step` and `<name>.expect.json`. The
//! numbers in the second file are the hand-calculated ones from
//! `tests/pieces/mod.rs`, and not what the exporter measured: FreeCAD holds
//! the file against the arithmetic, not against the program that wrote it.
//!
//! It prints one line for each file it wrote, and nothing else.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use kerf_step::{StepHeader, export_step};

#[path = "../tests/pieces/mod.rs"]
mod pieces;

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

fn run(folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder)
        .map_err(|error| format!("cannot make the folder {}: {error}", folder.display()))?;
    let header = StepHeader {
        time_stamp: pieces::TIME,
    };
    for piece in pieces::all() {
        let file = export_step(&piece.step_parts(), &header)
            .map_err(|error| format!("{}: {error}", piece.file))?;
        let step = folder.join(format!("{}.step", piece.file));
        let expect = folder.join(format!("{}.expect.json", piece.file));
        write(&step, &file.text)?;
        write(&expect, &pieces::expectations(&piece))?;
        println!("{}", step.display());
        println!("{}", expect.display());
    }
    Ok(())
}

fn main() -> ExitCode {
    let mut arguments = std::env::args_os().skip(1);
    let (Some(folder), None) = (arguments.next(), arguments.next()) else {
        eprintln!("usage: step_examples <folder to write into>");
        return ExitCode::from(2);
    };
    match run(&PathBuf::from(folder)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
