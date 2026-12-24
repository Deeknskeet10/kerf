// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Milestone 0, spike A, in full: `docs/milestone-0-plan.md`, section 6A.
//!
//! ```text
//! cargo run --release --locked -p kerf-geom --example spike_kernels -- <table>
//! cargo run --release --locked -p kerf-geom --example spike_kernels -- <table> --corpus-1-only
//! cargo run --release --locked -p kerf-geom --example spike_kernels -- --replay <corpus> <sequence>
//! ```
//!
//! The first form runs everything and writes the whole table to the file
//! `<table>`. The second runs only the 1,000 sequences of corpus 1 on both
//! kernels against the exact reference. The third prints one sequence of
//! corpus 1, 2 or 3 in full, to run a row of the table again.
//!
//! Until the run ends, `<table>` holds one line that says the run has not
//! finished. If a kernel hangs, it holds the hang instead.
//!
//! Exit status: 0 if every one of the plan's conditions for "Pass" that the
//! run speaks to holds; 1 if one does not; 2 if the command line is wrong or
//! the table cannot be written; 86 if a kernel call gave no result in 10
//! seconds (the case is then on standard error).

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../tests/common/mod.rs"]
mod common;
#[path = "../tests/spike/mod.rs"]
mod spike;

use std::process::ExitCode;

use common::watchdog::Watchdog;
use common::{HANG_AFTER, kernels};
use spike::table::{Options, Spike, replay};

const USAGE: &str = "usage: spike_kernels <table> [--corpus-1-only]\n       spike_kernels --replay <corpus> <sequence>";

/// What the table file holds while the run is going.
const NOT_FINISHED: &str = "The run that writes this table has not finished. If no run is going, it was stopped before its end: there is no table.\n";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let mut watchdog = Watchdog::start(HANG_AFTER);
    let kernels = kernels();

    let (path, options) = match arguments.as_slice() {
        ["--replay", corpus, sequence] => {
            let (Ok(corpus @ 1..=3), Ok(sequence)) =
                (corpus.parse::<u64>(), sequence.parse::<u64>())
            else {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            };
            print!("{}", replay(&mut watchdog, &kernels, corpus, sequence));
            return ExitCode::SUCCESS;
        }
        [path] if !path.starts_with("--") => (*path, Options::EVERYTHING),
        [path, "--corpus-1-only"] if !path.starts_with("--") => {
            (*path, Options::first(Options::EVERYTHING.corpus_1))
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };

    // Before the minutes of work, not after: a table that cannot be written
    // is a mistake in the command line. What is written says that there is
    // no table yet, so that a run that was stopped does not leave an empty
    // file or an old table behind; and the watchdog writes there if it ends
    // the run.
    if let Err(error) = std::fs::write(path, NOT_FINISHED) {
        eprintln!("cannot write the table to {path}: {error}");
        return ExitCode::from(2);
    }

    watchdog.report_to(path);
    let start = std::time::Instant::now();
    let spike = Spike::run(&mut watchdog, &kernels, options);
    let table = spike.table();
    if let Err(error) = std::fs::write(path, &table) {
        eprintln!("cannot write the table to {path}: {error}");
        return ExitCode::from(2);
    }
    // Everything but the sweep's row-by-row list, which is long and is in
    // the file.
    let brief = table
        .split("\n-- sweep, every row (")
        .next()
        .unwrap_or(&table);
    let tail = table.rfind("\n== ONE NUMBER").map_or("", |at| &table[at..]);
    println!(
        "{brief}{}",
        if brief.len() < table.len() { tail } else { "" }
    );
    println!(
        "\nThe whole table is in {path}. It took {:.1} s.",
        start.elapsed().as_secs_f64()
    );
    if spike.every_condition_holds() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
