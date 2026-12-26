// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The watchdog must be able to fire. Without this, a watchdog that never
//! ends anything would look the same as one that had nothing to end.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::process::Command;
use std::thread;
use std::time::Duration;

use common::watchdog::{HANG_EXIT_CODE, Watchdog};

/// Set in the copy of this test that is meant to hang.
const PLANT: &str = "KERF_WATCHDOG_PLANTED_HANG";

/// Set beside it to the file the planted copy's watchdog is to report to.
const REPORT: &str = "KERF_WATCHDOG_REPORT_FILE";

/// How long the planted call stays away: 25 times the watchdog's limit of
/// 200 ms, so a watchdog that works has ended the process long before.
const PLANTED_WAIT: Duration = Duration::from_secs(5);

/// The planted case: this test runs itself again as a second process, and
/// in that process makes a call that stays away far longer than the limit.
/// The watchdog there has to name the call and end the process with its own
/// exit status.
///
/// A run whose result is a file that it writes at its end tells the watchdog
/// of that file, and a hang is then written there too: the file here starts
/// with other words in it and ends with the hang and nothing else.
///
/// The planted call does come back in the end, so that a watchdog which does
/// not fire fails this test instead of hanging it.
#[test]
fn a_call_that_never_comes_back_ends_the_process() {
    if std::env::var_os(PLANT).is_some() {
        let mut watchdog = Watchdog::start(Duration::from_millis(200));
        if let Some(file) = std::env::var_os(REPORT) {
            watchdog.report_to(file);
        }
        watchdog.watch("the planted case", || thread::sleep(PLANTED_WAIT));
        // The watchdog did not fire. This copy ends here, with a status that
        // is not the watchdog's. It must not go on: the variable is set in
        // this copy too, so it would start a copy of itself.
        std::process::exit(1);
    }

    // A directory Cargo makes for the tests, inside the build directory.
    // Two runs of this test can share that directory at the same moment,
    // so the file carries this process's id and each run has its own.
    let report = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("watchdog-planted-hang-{}.txt", std::process::id()));
    std::fs::write(&report, "the run has not finished\n").unwrap();

    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "a_call_that_never_comes_back_ends_the_process",
            "--exact",
            "--nocapture",
        ])
        .env(PLANT, "1")
        .env(REPORT, &report)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(HANG_EXIT_CODE));
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(
        said.contains("HANG: no result in 200ms from the planted case"),
        "{said}"
    );
    // Read, then removed before it is judged, so that no run leaves a file
    // behind whether it passes or not.
    let reported = std::fs::read_to_string(&report).unwrap();
    std::fs::remove_file(&report).unwrap();
    assert_eq!(
        reported,
        "HANG: no result in 200ms from the planted case. Ending the process.\n"
    );
}

/// The limit is for each call, not for the run: five calls of 150 ms take
/// 750 ms in all under a limit of 500 ms, and none is ended. What a call
/// returns is passed on.
#[test]
fn calls_that_come_back_are_left_alone() {
    let mut watchdog = Watchdog::start(Duration::from_millis(500));
    let total: u32 = (1..=5)
        .map(|number| {
            watchdog.watch("a call that comes back", || {
                thread::sleep(Duration::from_millis(150));
                number
            })
        })
        .sum();
    // 1 + 2 + 3 + 4 + 5
    assert_eq!(total, 15);
}
