// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where each joint fits among several parts, worked out on a thread of its
//! own (`AGENTS.md`: heavy geometry runs off the UI thread, and stale
//! results are dropped).
//!
//! Joining several parts asks, for every two of them, how they meet and
//! whether each kind and each of its entries fits there
//! ([`work_out_among`]). That grows with the square of the parts selected,
//! and with the kinds, and can take far longer than a frame. The chooser
//! for several parts opens at once and says it is working, with nothing
//! that can be chosen, until the answer is in.
//!
//! It has a worker of its own rather than the [`crate::shaper::Shaper`]'s.
//! That worker does meshes and the check for clashes in turn, one job at a
//! time, and a busy project can hold a queue of them: the chooser would
//! wait behind every one. Here the chooser waits for nothing but itself.
//!
//! - **One answer is wanted at a time**: the last asked for. Each ask has
//!   a number; the worker passes over an ask that is no longer wanted by
//!   the time it comes to it, and gives one up between two pairs once it
//!   stops being wanted. An answer that comes for an ask that is no longer
//!   wanted is dropped.
//! - **An answer is for one state of the project.** One for a state that
//!   has passed is dropped, and the window asks again for the present one.
//! - **What it works out changes nothing.** It has a copy of the project
//!   and works on that: given up, or dropped, nothing is left that will
//!   change anything.
//! - **A fault in Kerf itself** in working it out is answered as such, and
//!   the chooser says so; the worker lives on.

use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use kerf_core::{Document, PartId};
use kerf_joints::Registry;

use crate::session::joints::{Among, work_out_among};
use crate::session::{Revision, Session};
use crate::shaper::Wake;

/// What the chooser for several parts has of where each joint fits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// It is being worked out.
    Working,
    /// Worked out, for the state of the project it holds.
    Ready(Arc<Among>),
    /// Working it out ran into a fault in Kerf itself, for this state of
    /// the project: why.
    Failed(Revision, String),
}

impl Found {
    /// Whether this was found for the state `now`: something worked out
    /// for a state that has passed is not.
    #[must_use]
    pub fn is_for(&self, now: Revision) -> bool {
        match self {
            Self::Working => false,
            Self::Ready(among) => among.revision == now,
            Self::Failed(revision, _) => *revision == now,
        }
    }
}

/// One ask, as the worker gets it.
enum Job {
    /// Work out where joints fit among `parts` in `document`.
    Work {
        number: u64,
        document: Box<Document>,
        registry: Arc<Registry>,
        revision: Revision,
        parts: Vec<PartId>,
    },
    /// Holds the worker until the test lets it go.
    #[cfg(test)]
    Gate(Receiver<()>),
}

/// What the worker answers, by the number of the ask.
type Answer = (u64, Result<Among, String>);

/// An ask the window has made and not had answered.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Asked {
    number: u64,
    revision: Revision,
    parts: Vec<PartId>,
}

/// The worker, and what has been asked of it.
pub struct Places {
    jobs: Option<Sender<Job>>,
    answers: Receiver<Answer>,
    /// The number of the ask whose answer is wanted, or 0 for none. The
    /// worker reads it, to give up what is not wanted.
    wanted: Arc<AtomicU64>,
    /// How many asks have been made: the last one's number.
    asks: u64,
    /// The ask whose answer is wanted.
    asked: Option<Asked>,
    /// What the worker has done, counted for the tests.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only the tests read what the worker has done")
    )]
    done: Arc<Done>,
}

impl Places {
    /// A worker that wakes the window by `wake` when an answer comes.
    #[must_use]
    pub fn new(wake: Wake) -> Self {
        let (jobs, inbox) = mpsc::channel::<Job>();
        let (outbox, answers) = mpsc::channel::<Answer>();
        let wanted = Arc::new(AtomicU64::new(0));
        let watched = Arc::clone(&wanted);
        let done = Arc::new(Done::default());
        let counted = Arc::clone(&done);
        let started = thread::Builder::new()
            .name("kerf places".to_owned())
            .spawn(move || work(&inbox, &outbox, &watched, &wake, &counted));
        Self {
            // With no thread nothing is ever answered, and the chooser says
            // it is working until it is closed: nothing worse.
            jobs: started.is_ok().then_some(jobs),
            answers,
            wanted,
            asks: 0,
            asked: None,
            done,
        }
    }

    /// Asks for where joints fit among `parts` in the project as it now
    /// is, unless that is what was last asked for. What was asked before
    /// is no longer wanted.
    pub fn ask(&mut self, session: &Session, parts: &[PartId]) {
        let revision = session.revision();
        if self
            .asked
            .as_ref()
            .is_some_and(|asked| asked.revision == revision && asked.parts == parts)
        {
            return;
        }
        self.asks += 1;
        let number = self.asks;
        self.wanted.store(number, Ordering::SeqCst);
        self.asked = Some(Asked {
            number,
            revision,
            parts: parts.to_vec(),
        });
        if let Some(jobs) = &self.jobs {
            // A worker that has gone has nothing to answer with.
            let _ = jobs.send(Job::Work {
                number,
                document: Box::new(session.document().clone()),
                registry: session.shared_registry(),
                revision,
                parts: parts.to_vec(),
            });
        }
    }

    /// Wants no answer: the chooser has closed. The worker gives up what
    /// it is working on.
    pub fn forget(&mut self) {
        self.asked = None;
        self.wanted.store(0, Ordering::SeqCst);
    }

    /// Whether an answer is wanted and has not come.
    #[must_use]
    pub const fn is_asked(&self) -> bool {
        self.asked.is_some()
    }

    /// The answer to the last ask, if it has come. Every other answer that
    /// has come is dropped: it is for an ask that is no longer wanted.
    pub fn take(&mut self) -> Option<Found> {
        let mut found = None;
        // A worker that has gone answers nothing more: the chooser says it
        // is working until it is closed.
        while let Ok((number, answer)) = self.answers.try_recv() {
            let Some(asked) = self.asked.as_ref().filter(|asked| asked.number == number) else {
                continue;
            };
            found = Some(match answer {
                Ok(among) => Found::Ready(Arc::new(among)),
                Err(why) => Found::Failed(asked.revision, why),
            });
            self.asked = None;
        }
        found
    }

    /// Holds the worker until the sender that is returned sends or is let
    /// go: what is asked meanwhile waits.
    #[cfg(test)]
    pub fn hold(&self) -> Sender<()> {
        let (release, gate) = mpsc::channel();
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(Job::Gate(gate));
        }
        release
    }

    /// How many asks the worker has finished with, answered or passed over
    /// or given up, and how many of them it has answered.
    #[cfg(test)]
    #[must_use]
    pub fn done(&self) -> (u64, u64) {
        (
            self.done.ended.load(Ordering::SeqCst),
            self.done.answered.load(Ordering::SeqCst),
        )
    }
}

/// What the worker has done, counted for the tests.
#[derive(Debug, Default)]
struct Done {
    /// Asks finished with, in any way.
    ended: AtomicU64,
    /// Asks answered.
    answered: AtomicU64,
}

impl Drop for Places {
    /// Wants nothing more and lets the worker go. It is not waited for.
    fn drop(&mut self) {
        self.wanted.store(0, Ordering::SeqCst);
        self.jobs = None;
    }
}

impl std::fmt::Debug for Places {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Places")
            .field("asks", &self.asks)
            .field("asked", &self.asked)
            .finish_non_exhaustive()
    }
}

/// The worker's loop: takes the asks that are waiting, passes over every
/// one but the last, and works the last out, until nobody is left to ask.
fn work(
    inbox: &Receiver<Job>,
    outbox: &Sender<Answer>,
    wanted: &AtomicU64,
    wake: &Wake,
    done: &Done,
) {
    while let Ok(job) = inbox.recv() {
        let (number, document, registry, revision, parts) = match job {
            Job::Work {
                number,
                document,
                registry,
                revision,
                parts,
            } => (number, document, registry, revision, parts),
            #[cfg(test)]
            Job::Gate(gate) => {
                // Held until the test sends, or lets go of its end.
                let _ = gate.recv();
                continue;
            }
        };
        let is_wanted = || wanted.load(Ordering::SeqCst) == number;
        let worked = is_wanted()
            .then(|| {
                panic::catch_unwind(AssertUnwindSafe(|| {
                    work_out_among(&document, &registry, revision, &parts, &is_wanted)
                }))
            })
            .and_then(|worked| match worked {
                Ok(found) => found.map(Ok),
                Err(payload) => Some(Err(crate::shaper::panic_words(payload.as_ref()))),
            });
        let Some(answer) = worked else {
            // Passed over or given up: finished with all the same.
            done.ended.fetch_add(1, Ordering::SeqCst);
            continue;
        };
        if outbox.send((number, answer)).is_err() {
            return;
        }
        done.answered.fetch_add(1, Ordering::SeqCst);
        done.ended.fetch_add(1, Ordering::SeqCst);
        wake();
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use kerf_joints::Registry;

    use super::*;
    use crate::test_folder::TestFolder;
    use crate::test_kinds::{panel_in_four_members, session_on};

    /// Working out where joints fit asks between one pair and the next
    /// whether it is still wanted, and stops once it is not. By hand: five
    /// parts are ten pairs; told no at the third ask, it has looked at two.
    #[test]
    fn a_selection_given_up_is_not_worked_out_to_its_end() {
        let folder = TestFolder::new("places-given-up");
        let (session, _) = session_on(&folder, &panel_in_four_members(), Registry::builtin());
        let parts: Vec<PartId> = session
            .document()
            .parts()
            .iter()
            .map(|part| part.id)
            .collect();
        assert_eq!(parts.len(), 5);
        let asked = Cell::new(0);
        let go_on = || {
            asked.set(asked.get() + 1);
            asked.get() < 3
        };
        let found = work_out_among(
            session.document(),
            session.registry(),
            session.revision(),
            &parts,
            &go_on,
        );
        assert_eq!(found, None);
        assert_eq!(asked.get(), 3);
        let asked = Cell::new(0);
        let found = work_out_among(
            session.document(),
            session.registry(),
            session.revision(),
            &parts,
            &|| {
                asked.set(asked.get() + 1);
                true
            },
        );
        assert_eq!(asked.get(), 10);
        assert_eq!(found.map(|among| among.open.len()), Some(4));
    }
}
