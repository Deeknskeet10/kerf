// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The shapes of joined parts and the parts that run into each other,
//! worked out on a thread of their own.
//!
//! What a project comes to (`kerf_joints::derive`) is exact and quick, and
//! the session works it out on the window's thread after every change. A
//! finished part's mesh and the check for parts that run into each other
//! need the kernel, and are not quick, so they are worked out here, on one
//! worker thread (`docs/adr/0013-what-a-joint-does-to-a-part.md`, "Who
//! works it out"):
//!
//! - **Meshes.** For every joined part whose finished solid has nothing
//!   kept, the worker is asked once. Its answer is kept under the solid
//!   whenever it comes ([`kerf_geom::Meshes`]), and wakes the window. A
//!   solid that is no longer wanted is let go.
//! - **While a mesh is being worked out**, the part is drawn with the mesh
//!   it was last drawn with, so that it does not flick back to a box.
//! - **A part is troubled** when a joint of it does not fit
//!   (`Shaped::unsure`), or when its solid has no mesh: it is then handed
//!   none and is drawn as its stored box, with the mark.
//! - **A part with no joint** that cuts it is handed nothing, and is drawn
//!   as its box exactly as before there were joints.
//! - **Clashes.** The check is asked for each state of the project once.
//!   The worker works out only the latest it has been asked for, and an
//!   answer for a state that is no longer the present one is dropped.
//! - **Pictures** of each kind of joint for the chooser are drawn here too,
//!   once each, and kept.
//!
//! The window closes whatever the worker is doing: the worker is told to
//! stop and is not waited for. Its answer, if it finishes one, goes
//! nowhere.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use kerf_core::{Document, PartId};
use kerf_geom::{Mesh, Meshed, Meshes, Solid, solid_mesh};
use kerf_joints::{Clashes, Derived, clashes};
use kerf_render::Shapes;

use crate::session::Revision;

/// What wakes the window when an answer has come.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// A picture to draw on the worker, and what it is of.
pub struct PictureJob {
    /// What the picture is of: a kind's key.
    pub key: String,
    /// Draws the picture. It runs on the worker.
    pub draw: Box<dyn FnOnce() -> Result<kerf_render::Image, String> + Send>,
}

/// What the worker is asked to do.
enum Job {
    /// The mesh of a finished solid.
    Mesh(Solid),
    /// The clashes of a project, for the round of asking it was sent in.
    Clashes {
        round: u64,
        document: Box<Document>,
        derived: Box<Derived>,
    },
    /// A picture.
    Picture(PictureJob),
}

/// What the worker answers.
pub enum Answer {
    /// The mesh of a solid, or why it has none.
    Mesh(Solid, Meshed),
    /// The clashes of the project that was sent in this round.
    Clashes(u64, Clashes),
    /// A picture, or why it could not be drawn, by what it is of.
    Picture(String, Result<kerf_render::Image, String>),
}

/// The one worker thread, and the way to and from it.
struct Worker {
    jobs: Option<Sender<Job>>,
    answers: Receiver<Answer>,
    /// Set when the worker is to stop: it does no more jobs.
    stop: Arc<AtomicBool>,
    /// Whether the worker's thread is still running. Only the tests read it.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the tests watch the worker stop")
    )]
    running: Arc<AtomicBool>,
}

/// The solids whose meshes are wanted. The worker passes over a mesh that
/// is no longer wanted by the time it comes to it: a part pulled through
/// many lengths in one drag wants only the last.
type Wanted = Arc<Mutex<HashSet<Solid>>>;

impl Worker {
    fn start(wake: Wake, wanted: Wanted) -> Self {
        let (jobs, inbox) = mpsc::channel::<Job>();
        let (outbox, answers) = mpsc::channel::<Answer>();
        let stop = Arc::new(AtomicBool::new(false));
        let running = Arc::new(AtomicBool::new(true));
        let (stopped, still) = (Arc::clone(&stop), Arc::clone(&running));
        let started = thread::Builder::new()
            .name("kerf shapes".to_owned())
            .spawn(move || {
                work(&inbox, &outbox, &stopped, &wake, &wanted);
                still.store(false, Ordering::SeqCst);
            });
        if started.is_err() {
            // No thread: nothing is ever worked out, and parts are drawn
            // as their boxes, with nothing worse.
            running.store(false, Ordering::SeqCst);
        }
        Self {
            jobs: Some(jobs),
            answers,
            stop,
            running,
        }
    }

    fn send(&self, job: Job) {
        if let Some(jobs) = &self.jobs {
            // A worker that has gone has nothing to answer with.
            let _ = jobs.send(job);
        }
    }
}

impl Drop for Worker {
    /// Tells the worker to stop and lets it go. It is not waited for: a
    /// mesh it is in the middle of is finished and thrown away.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.jobs = None;
    }
}

/// The worker's loop: takes every job waiting, keeps only the latest check
/// for clashes, and works through them in order, until it is told to stop
/// or nobody is left to ask.
fn work(
    inbox: &Receiver<Job>,
    outbox: &Sender<Answer>,
    stop: &AtomicBool,
    wake: &Wake,
    wanted: &Wanted,
) {
    // What the last check found, so that an answer that shows nothing new
    // does not wake the window.
    let mut last_found = Vec::new();
    while let Ok(first) = inbox.recv() {
        let mut waiting = vec![first];
        waiting.extend(inbox.try_iter());
        let latest_check = waiting
            .iter()
            .rposition(|job| matches!(job, Job::Clashes { .. }));
        for (place, job) in waiting.into_iter().enumerate() {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            let answer = match job {
                Job::Mesh(solid) => {
                    let still_wanted = wanted.lock().map_or(true, |wanted| wanted.contains(&solid));
                    if !still_wanted {
                        continue;
                    }
                    let meshed = solid_mesh(&solid).map(Arc::new);
                    Answer::Mesh(solid, meshed)
                }
                Job::Clashes { .. } if Some(place) != latest_check => continue,
                Job::Clashes {
                    round,
                    document,
                    derived,
                } => {
                    let found = clashes(&document, &derived);
                    let news = found.found != last_found;
                    last_found.clone_from(&found.found);
                    if outbox.send(Answer::Clashes(round, found)).is_err() {
                        return;
                    }
                    if news {
                        wake();
                    }
                    continue;
                }
                Job::Picture(job) => Answer::Picture(job.key, (job.draw)()),
            };
            if outbox.send(answer).is_err() {
                return;
            }
            wake();
        }
    }
}

/// The meshes of joined parts, the check for clashes, and the pictures of
/// the kinds of joint, with the worker that works them out.
pub struct Shaper {
    worker: Worker,
    /// The solids whose meshes are wanted, shared with the worker.
    wanted: Wanted,
    meshes: Meshes,
    /// The solids the worker has been asked for and has not answered.
    asked: HashSet<Solid>,
    /// The mesh each part was last drawn with.
    last_drawn: HashMap<PartId, Arc<Mesh>>,
    /// How many answers have been kept. A scene is built again when it
    /// changes.
    kept: u64,
    /// The round of the last check for clashes that was asked for, and the
    /// state of the project it was asked for.
    round: u64,
    asked_for: Option<Revision>,
    /// What the check found for the present state, once it has answered.
    clashes: Option<Clashes>,
    /// The pictures of the kinds of joint, by key, as they came.
    pictures: HashMap<String, Result<kerf_render::Image, String>>,
    /// The kinds a picture has been asked for.
    pictures_asked: BTreeSet<String>,
    /// A planted fault, for the tests that prove they would see it.
    #[cfg(test)]
    pub fault: ShaperFault,
}

/// A fault a test plants in the worker's answers, to prove that the test
/// would notice it.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShaperFault {
    /// As it is built.
    #[default]
    None,
    /// An answer for a state that has passed is shown as if it were the
    /// present one's.
    KeepStale,
    /// An answer that comes after the part was first drawn is not shown.
    DropLate,
}

impl Shaper {
    /// A worker that wakes the window by `wake` when an answer comes.
    #[must_use]
    pub fn new(wake: Wake) -> Self {
        let wanted = Wanted::default();
        Self {
            worker: Worker::start(wake, Arc::clone(&wanted)),
            wanted,
            meshes: Meshes::new(),
            asked: HashSet::new(),
            last_drawn: HashMap::new(),
            kept: 0,
            round: 0,
            asked_for: None,
            clashes: None,
            pictures: HashMap::new(),
            pictures_asked: BTreeSet::new(),
            #[cfg(test)]
            fault: ShaperFault::None,
        }
    }

    /// Takes in every answer that has come. Returns whether anything that
    /// is shown changed.
    pub fn take_answers(&mut self) -> bool {
        let mut changed = false;
        while let Ok(answer) = self.worker.answers.try_recv() {
            changed |= self.take(answer);
        }
        changed
    }

    /// Takes in one answer. Returns whether anything that is shown changed.
    pub fn take(&mut self, answer: Answer) -> bool {
        match answer {
            Answer::Mesh(solid, meshed) => {
                self.asked.remove(&solid);
                #[cfg(test)]
                {
                    if self.fault == ShaperFault::DropLate {
                        return false;
                    }
                }
                // Kept whenever it comes. If the solid is no longer wanted
                // it is let go with the rest.
                self.meshes.keep(solid, meshed);
                self.kept += 1;
                true
            }
            Answer::Clashes(round, found) => {
                #[cfg_attr(
                    not(test),
                    expect(unused_mut, reason = "only a planted fault changes it")
                )]
                let mut current = round == self.round;
                #[cfg(test)]
                {
                    current |= self.fault == ShaperFault::KeepStale;
                }
                if !current {
                    // For a state that has passed: dropped.
                    return false;
                }
                let changed = self.clashes.as_ref() != Some(&found);
                self.clashes = Some(found);
                changed
            }
            Answer::Picture(key, picture) => {
                self.pictures.insert(key, picture);
                true
            }
        }
    }

    /// How many answers have been kept: what a scene is built from changes
    /// with it.
    #[must_use]
    pub const fn kept(&self) -> u64 {
        self.kept
    }

    /// The shapes to draw `document` with, which `derived` is worked out
    /// from. Every solid that has nothing kept is asked for once.
    pub fn shapes(&mut self, document: &Document, derived: &Derived) -> Shapes {
        let mut shapes = Shapes::default();
        for part in document.parts() {
            let Some(shaped) = derived.parts.get(&part.id) else {
                continue;
            };
            if shaped.unsure {
                shapes.troubled.insert(part.id);
            }
            if shaped.features.is_empty() {
                // Nothing cut and nothing kept: the stored box, drawn as
                // before there were joints.
                self.last_drawn.remove(&part.id);
                continue;
            }
            match self.meshes.get(&shaped.solid) {
                Some(Ok(mesh)) => {
                    shapes.meshes.insert(part.id, Arc::clone(mesh));
                    self.last_drawn.insert(part.id, Arc::clone(mesh));
                }
                Some(Err(_)) => {
                    // The kernel could not work it out: the stored box,
                    // with the mark.
                    shapes.troubled.insert(part.id);
                    self.last_drawn.remove(&part.id);
                }
                None => {
                    self.ask_mesh(&shaped.solid);
                    if let Some(last) = self.last_drawn.get(&part.id) {
                        shapes.meshes.insert(part.id, Arc::clone(last));
                    }
                }
            }
        }
        shapes
    }

    /// Asks the worker for the mesh of `solid`, unless it has been asked
    /// already and has not answered.
    fn ask_mesh(&mut self, solid: &Solid) {
        if self.asked.insert(solid.clone()) {
            if let Ok(mut wanted) = self.wanted.lock() {
                wanted.insert(solid.clone());
            }
            self.worker.send(Job::Mesh(solid.clone()));
        }
    }

    /// Lets go of every mesh but those of the solids in `wanted`, and of
    /// what was last drawn for parts no longer in `document`.
    pub fn let_go(&mut self, document: &Document, wanted: &[&Derived]) {
        let solids: HashSet<&Solid> = wanted
            .iter()
            .flat_map(|derived| derived.parts.values())
            .map(|shaped| &shaped.solid)
            .collect();
        self.meshes.keep_only(|solid| solids.contains(solid));
        // A solid asked for and no longer wanted is passed over by the
        // worker, and asked for again if it is wanted again.
        self.asked.retain(|solid| solids.contains(solid));
        if let Ok(mut wanted) = self.wanted.lock() {
            wanted.retain(|solid| solids.contains(solid));
            wanted.extend(self.asked.iter().cloned());
        }
        self.last_drawn
            .retain(|part, _| document.part(*part).is_some());
    }

    /// Why the solid of a part has no mesh, if the kernel said so.
    #[must_use]
    pub fn why_no_mesh(&self, solid: &Solid) -> Option<String> {
        match self.meshes.get(solid)? {
            Ok(_) => None,
            Err(error) => Some(error.to_string()),
        }
    }

    /// Asks for the clashes of the project in the state `revision`, once
    /// for each state.
    pub fn ask_clashes(&mut self, revision: Revision, document: &Document, derived: &Derived) {
        if self.asked_for == Some(revision) {
            return;
        }
        self.asked_for = Some(revision);
        self.round += 1;
        self.clashes = None;
        self.worker.send(Job::Clashes {
            round: self.round,
            document: Box::new(document.clone()),
            derived: Box::new(derived.clone()),
        });
    }

    /// What the check found for the present state, once it has answered.
    #[must_use]
    pub const fn clashes(&self) -> Option<&Clashes> {
        self.clashes.as_ref()
    }

    /// The picture of the kind `key`, once it has been drawn, or why it
    /// could not be.
    #[must_use]
    pub fn picture(&self, key: &str) -> Option<&Result<kerf_render::Image, String>> {
        self.pictures.get(key)
    }

    /// Asks for a picture, once for each kind.
    pub fn ask_picture(&mut self, job: PictureJob) {
        if self.pictures_asked.insert(job.key.clone()) {
            self.worker.send(Job::Picture(job));
        }
    }

    /// Whether a picture of the kind `key` has been asked for.
    #[must_use]
    pub fn picture_asked(&self, key: &str) -> bool {
        self.pictures_asked.contains(key)
    }

    /// Whether the worker is still running, for the tests that close the
    /// app.
    #[cfg(test)]
    #[must_use]
    pub fn running(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.worker.running)
    }

    /// How many meshes are kept.
    #[cfg(test)]
    #[must_use]
    pub fn meshes_kept(&self) -> usize {
        self.meshes.len()
    }

    /// Whether anything is kept for `solid`.
    #[cfg(test)]
    #[must_use]
    pub fn has(&self, solid: &Solid) -> bool {
        self.meshes.get(solid).is_some()
    }

    /// How many solids are asked for and not answered.
    #[cfg(test)]
    #[must_use]
    pub fn waiting(&self) -> usize {
        self.asked.len()
    }
}

impl std::fmt::Debug for Shaper {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Shaper")
            .field("meshes", &self.meshes.len())
            .field("asked", &self.asked.len())
            .field("round", &self.round)
            .finish_non_exhaustive()
    }
}

/// A wake that does nothing, for a worker nobody waits on.
#[cfg(test)]
#[must_use]
pub fn no_wake() -> Wake {
    Arc::new(|| {})
}

/// A wake that counts how often it was called.
#[cfg(test)]
#[must_use]
pub fn counting_wake() -> (Wake, Arc<Mutex<u64>>) {
    let count = Arc::new(Mutex::new(0_u64));
    let counted = Arc::clone(&count);
    (
        Arc::new(move || {
            if let Ok(mut count) = counted.lock() {
                *count += 1;
            }
        }),
        count,
    )
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use kerf_core::Point3;
    use kerf_geom::Cuboid;
    use kerf_joints::Clash;

    use super::*;

    /// A plank with a notch out of one end, `x_mm` long, so that its mesh
    /// needs the kernel.
    fn notched(x_mm: i64) -> Solid {
        let mm = 1_000_000;
        let plank = Cuboid::new(
            Point3::default(),
            Point3::from_nm(x_mm * mm, 20 * mm, 30 * mm),
        )
        .expect("a box");
        let notch = Cuboid::new(
            Point3::from_nm(-mm, 5 * mm, 10 * mm),
            Point3::from_nm(10 * mm, 15 * mm, 20 * mm),
        )
        .expect("a box");
        Solid::Difference(Box::new(plank.into()), vec![notch.into()])
    }

    /// Waits for the worker's answers until `done` says so, for at most a
    /// minute.
    fn wait_until(shaper: &mut Shaper, done: impl Fn(&Shaper) -> bool) {
        let started = Instant::now();
        while !done(shaper) {
            assert!(
                started.elapsed() < Duration::from_secs(60),
                "the worker answers within a minute"
            );
            shaper.take_answers();
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn some_clash() -> Clashes {
        Clashes {
            found: vec![Clash {
                parts: [PartId::new(1), PartId::new(2)],
                inside: None,
                volume: kerf_geom::Volume::ZERO,
            }],
            ..Clashes::default()
        }
    }

    /// An answer for a round of asking that has passed is dropped; the
    /// answer for the latest round is kept.
    #[test]
    fn a_stale_answer_is_dropped() {
        let mut shaper = Shaper::new(no_wake());
        shaper.round = 2;
        assert!(!shaper.take(Answer::Clashes(1, some_clash())));
        assert_eq!(shaper.clashes(), None);
        assert!(shaper.take(Answer::Clashes(2, Clashes::default())));
        assert_eq!(shaper.clashes(), Some(&Clashes::default()));
        assert!(!shaper.take(Answer::Clashes(1, some_clash())));
        assert_eq!(shaper.clashes(), Some(&Clashes::default()));
    }

    /// An answer is kept whenever it comes, and a solid that is no longer
    /// wanted is let go, even one whose answer came after it stopped being
    /// wanted.
    #[test]
    fn a_late_answer_is_kept_and_what_is_not_wanted_is_let_go() {
        let (wake, woken) = counting_wake();
        let mut shaper = Shaper::new(wake);
        let solid = notched(100);
        let other = notched(200);
        let mesh = |solid: &Solid| Answer::Mesh(solid.clone(), solid_mesh(solid).map(Arc::new));
        // Taken in by hand: as if they came late, after many frames.
        assert!(shaper.take(mesh(&solid)));
        assert!(shaper.take(mesh(&other)));
        assert!(shaper.has(&solid) && shaper.has(&other));
        assert_eq!(shaper.kept(), 2);
        let wanted = Derived::default();
        shaper.let_go(
            &Document::empty(kerf_core::Units::Millimetres, wood(), "L").expect("doc"),
            &[&wanted],
        );
        assert_eq!(shaper.meshes_kept(), 0);
        assert_eq!(
            *woken.lock().expect("count"),
            0,
            "nothing came from the worker"
        );
    }

    fn wood() -> kerf_core::Species {
        kerf_core::Species {
            id: kerf_core::SpeciesId::new("pine"),
            name: "Pine".to_owned(),
            kind: kerf_core::SpeciesKind::Softwood,
            colour: kerf_core::Colour::new(200, 170, 120),
        }
    }

    /// The worker answers a mesh it is asked for, and wakes the window.
    #[test]
    fn the_worker_answers_and_wakes_the_window() {
        let (wake, woken) = counting_wake();
        let mut shaper = Shaper::new(wake);
        let solid = notched(100);
        shaper.ask_mesh(&solid);
        // Asked once, however often it is wanted.
        shaper.ask_mesh(&solid);
        assert_eq!(shaper.waiting(), 1);
        wait_until(&mut shaper, |shaper| shaper.has(&solid));
        assert_eq!(shaper.waiting(), 0);
        assert!(*woken.lock().expect("count") >= 1);
    }

    /// Dropped with work outstanding, the worker is not waited for, and its
    /// thread ends once the job in hand is done.
    #[test]
    fn the_worker_is_let_go_with_work_outstanding() {
        let mut shaper = Shaper::new(no_wake());
        let running = shaper.running();
        for length in 100..160 {
            shaper.ask_mesh(&notched(length));
        }
        let started = Instant::now();
        drop(shaper);
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "letting go of the worker waits for nothing"
        );
        while running.load(Ordering::SeqCst) {
            assert!(
                started.elapsed() < Duration::from_secs(30),
                "the worker stops after the job in hand"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }
}
