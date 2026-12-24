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

/// The planted case: this test runs itself again as a second process, and
/// in that process makes a call that never comes back. The watchdog there
/// has to name the call and end the process with its own exit status.
#[test]
fn a_call_that_never_comes_back_ends_the_process() {
    if std::env::var_os(PLANT).is_some() {
        let watchdog = Watchdog::start(Duration::from_millis(200));
        watchdog.watch("the planted case", || {
            loop {
                thread::sleep(Duration::from_secs(1));
            }
        });
    }

    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "a_call_that_never_comes_back_ends_the_process",
            "--exact",
            "--nocapture",
        ])
        .env(PLANT, "1")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(HANG_EXIT_CODE));
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(
        said.contains("HANG: no result in 200ms from the planted case"),
        "{said}"
    );
}

/// The limit is for each call, not for the run: five calls of 150 ms take
/// 750 ms in all under a limit of 500 ms, and none is ended. What a call
/// returns is passed on.
#[test]
fn calls_that_come_back_are_left_alone() {
    let watchdog = Watchdog::start(Duration::from_millis(500));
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
