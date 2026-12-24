// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Ends the process when a call does not come back.
//!
//! A boolean library can loop for ever, in Rust or in C++, and nothing can
//! stop a thread from outside. What can be done is to say which case it was
//! and end the whole process, so a run fails with a name instead of sitting
//! until someone kills it.

use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// The exit status of a process the watchdog ended.
pub const HANG_EXIT_CODE: i32 = 86;

/// The call being watched: when it began and what to call it.
type Watched = Arc<Mutex<Option<(Instant, String)>>>;

/// A file that is also told of a hang, if there is one.
type Report = Arc<Mutex<Option<PathBuf>>>;

/// A second thread that watches one call at a time.
///
/// It has one slot. [`Watchdog::watch`] takes `&mut self` so that the
/// compiler holds its callers to one call at a time: a second call inside
/// or beside the first would overwrite the slot and leave the first
/// unwatched. Code that works on several threads starts one watchdog for
/// each.
pub struct Watchdog {
    watched: Watched,
    report: Report,
    /// Dropping this tells the thread to stop.
    _stop: Sender<()>,
}

impl Watchdog {
    /// Starts a watchdog that allows each call `limit`.
    pub fn start(limit: Duration) -> Self {
        let watched = Watched::default();
        let seen = Arc::clone(&watched);
        let report = Report::default();
        let told = Arc::clone(&report);
        let (stop, stopped) = mpsc::channel::<()>();
        let tick = (limit / 50).max(Duration::from_millis(1));
        thread::spawn(move || {
            // Nothing is ever sent: a timeout is a tick, and anything else
            // means the watchdog was dropped.
            while stopped.recv_timeout(tick) == Err(RecvTimeoutError::Timeout) {
                let overdue = seen
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .as_ref()
                    .filter(|(since, _)| since.elapsed() >= limit)
                    .map(|(_, what)| what.clone());
                if let Some(what) = overdue {
                    // Written straight to the stream: the test harness
                    // captures what `eprintln!` prints, and this process is
                    // about to end.
                    let said =
                        format!("HANG: no result in {limit:?} from {what}. Ending the process.");
                    let _ = writeln!(std::io::stderr(), "\n{said}");
                    // A run that writes a file at its end never gets
                    // there. The reason goes where the result was to be.
                    let file = told.lock().unwrap_or_else(PoisonError::into_inner).clone();
                    if let Some(file) = file {
                        let _ = std::fs::write(file, format!("{said}\n"));
                    }
                    std::process::exit(HANG_EXIT_CODE);
                }
            }
        });
        Self {
            watched,
            report,
            _stop: stop,
        }
    }

    /// From now on a hang is also written to the file `path`, in place of
    /// what is there: for a run whose result is a file that it writes at its
    /// end, so that a hang does not leave that file empty or half true.
    pub fn report_to(&mut self, path: impl Into<PathBuf>) {
        *self.report.lock().unwrap_or_else(PoisonError::into_inner) = Some(path.into());
    }

    /// Runs `call`. If it has not come back within the limit, the watchdog
    /// prints `what` and ends the process.
    pub fn watch<T>(&mut self, what: &str, call: impl FnOnce() -> T) -> T {
        self.set(Some((Instant::now(), what.to_owned())));
        // Cleared when this goes out of scope, also if `call` panics: a
        // failed assertion must not be reported later as a hang.
        let _done = Done(self);
        call()
    }

    fn set(&self, watched: Option<(Instant, String)>) {
        *self.watched.lock().unwrap_or_else(PoisonError::into_inner) = watched;
    }
}

/// Tells the watchdog that the call it was watching is over.
struct Done<'a>(&'a Watchdog);

impl Drop for Done<'_> {
    fn drop(&mut self) {
        self.0.set(None);
    }
}
