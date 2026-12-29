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
//!   answer for a state that is no longer the present one is dropped. What
//!   the last check found stays on show until the answer for the present
//!   state comes, and every answer wakes the window, so a change that keeps
//!   a clash never makes its notice flick away.
//! - **What joints bring with them**, a dowel or a peg, is meshed the same
//!   way, kept under its solid, and handed over with the part it sits in.
//!   One whose mesh has not come yet is not drawn.
//! - **Pictures** of each kind of joint for the chooser are drawn here too,
//!   once each, and kept. They wait behind every mesh and check.
//! - **Errands** the window waits on, such as an export, are done in turn
//!   with the meshes and checks, and answered by their number.
//! - **A fault in Kerf itself.** Each job runs under `catch_unwind`: one
//!   that panics is answered as a failure of that job (its part is drawn
//!   as its box with the mark, and the notices say why) and the worker
//!   lives on. If the worker's thread ends all the same, the window finds
//!   it gone and the notices say so, once.
//!
//! The window closes whatever the worker is doing: the worker is told to
//! stop and is not waited for. Its answer, if it finishes one, goes
//! nowhere.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;

use kerf_core::{Document, PartId};
use kerf_geom::{Mesh, Meshed, Meshes, Solid, solid_mesh};
use kerf_joints::{Clashes, Derived, clashes};
use kerf_render::{AccessoryShape, Shapes};

use crate::session::Revision;

/// What wakes the window when an answer has come.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// What the notices say once the worker has stopped for good.
pub const WORKER_STOPPED: &str = "Kerf has stopped working out the shapes of joined parts and \
     checking for parts that run into each other, because of a fault in Kerf itself. What the \
     view shows may be out of date. Save your work and start Kerf again.";

/// Why a part's shape has none, when working it out ran into a fault in
/// Kerf itself.
fn fault_words(why: &str) -> String {
    format!("working it out ran into a fault in Kerf itself ({why})")
}

/// A picture to draw on the worker, and what it is of.
pub struct PictureJob {
    /// What the picture is of: a kind's key.
    pub key: String,
    /// Draws the picture. It runs on the worker.
    pub draw: Box<dyn FnOnce() -> Result<kerf_render::Image, String> + Send>,
}

/// Work the window hands the worker and waits on: an export, which is the
/// project as it stood when it was asked for, worked out and written
/// whole. It answers with what to say once it is done, or why it was not.
pub struct Errand {
    /// Its number, by which its answer is known.
    pub number: u64,
    /// The work. It runs on the worker.
    pub work: Box<dyn FnOnce() -> Result<String, String> + Send>,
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
    /// An errand the window is waiting on, such as writing a file.
    Errand(Errand),
    /// Holds the worker until the test lets it go.
    #[cfg(test)]
    Gate(Receiver<()>),
    /// A fault planted by a test, for the jobs that come after it.
    #[cfg(test)]
    Plant(WorkerFault),
}

/// A fault a test plants in the worker itself.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerFault {
    /// Every mesh after this panics while it is worked out.
    PanicInMeshes,
    /// Every check for clashes after this panics.
    PanicInChecks,
    /// The worker's thread panics outside any job, and ends.
    Die,
}

/// What the worker answers.
pub enum Answer {
    /// The mesh of a solid, or why it has none.
    Mesh(Solid, Meshed),
    /// Working out the mesh of a solid ran into a fault in Kerf itself.
    MeshFault(Solid, String),
    /// The clashes of the project that was sent in this round.
    Clashes(u64, Clashes),
    /// The check of this round ran into a fault in Kerf itself.
    ClashesFault(u64, String),
    /// A picture, or why it could not be drawn, by what it is of.
    Picture(String, Result<kerf_render::Image, String>),
    /// What an errand said it did, or why it did not, by its number.
    Errand(u64, Result<String, String>),
}

/// The jobs the worker has been handed and not yet done, in the order it
/// does them: meshes and the check for clashes in the order they came, and
/// only then pictures, which only the chooser waits on. Only the latest
/// check for clashes is kept: the others are for states that have passed.
#[derive(Default)]
struct Queue {
    first: VecDeque<Job>,
    pictures: VecDeque<PictureJob>,
}

impl Queue {
    fn push(&mut self, job: Job) {
        match job {
            Job::Picture(picture) => self.pictures.push_back(picture),
            Job::Clashes { .. } => {
                self.first
                    .retain(|waiting| !matches!(waiting, Job::Clashes { .. }));
                self.first.push_back(job);
            }
            job => self.first.push_back(job),
        }
    }

    fn next(&mut self) -> Option<Job> {
        self.first
            .pop_front()
            .or_else(|| self.pictures.pop_front().map(Job::Picture))
    }

    fn is_empty(&self) -> bool {
        self.first.is_empty() && self.pictures.is_empty()
    }
}

/// Held on the worker's thread for as long as it runs. However the thread
/// ends, even by a panic, it notes that it has stopped and wakes the
/// window, so that the window finds the worker gone.
struct Ending {
    running: Arc<AtomicBool>,
    wake: Wake,
}

impl Drop for Ending {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        (self.wake)();
    }
}

/// What a panic said, in words.
pub fn panic_words(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|words| (*words).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "it gave no words".to_owned())
}

/// Runs one job under `catch_unwind`, so that a fault in it is answered
/// for that job and the worker lives on. What a job holds is its own and
/// is thrown away with it, so nothing is seen half changed.
fn run<T>(job: impl FnOnce() -> T) -> Result<T, String> {
    panic::catch_unwind(AssertUnwindSafe(job)).map_err(|payload| panic_words(payload.as_ref()))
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
                let _ending = Ending {
                    running: still,
                    wake: Arc::clone(&wake),
                };
                // Let go of before the window is woken, so that it finds
                // the worker gone when it looks.
                let outbox = outbox;
                work(&inbox, &outbox, &stopped, &wake, &wanted);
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

/// The worker's loop: takes every job waiting into its queue and does the
/// queue's next, one at a time, until it is told to stop or nobody is left
/// to ask. Every answer wakes the window: the window keeps showing what it
/// has until the answer comes, and the answer may say the same again.
fn work(
    inbox: &Receiver<Job>,
    outbox: &Sender<Answer>,
    stop: &AtomicBool,
    wake: &Wake,
    wanted: &Wanted,
) {
    let mut queue = Queue::default();
    #[cfg(test)]
    let mut planted: Option<WorkerFault> = None;
    loop {
        if queue.is_empty() {
            match inbox.recv() {
                Ok(job) => queue.push(job),
                Err(_) => return,
            }
        }
        for job in inbox.try_iter() {
            queue.push(job);
        }
        let Some(job) = queue.next() else {
            continue;
        };
        if stop.load(Ordering::SeqCst) {
            return;
        }
        let answer = match job {
            Job::Mesh(solid) => {
                let still_wanted = wanted.lock().map_or(true, |wanted| wanted.contains(&solid));
                if !still_wanted {
                    continue;
                }
                let meshed = run(|| {
                    #[cfg(test)]
                    assert!(
                        planted != Some(WorkerFault::PanicInMeshes),
                        "a planted fault in a mesh"
                    );
                    solid_mesh(&solid).map(Arc::new)
                });
                match meshed {
                    Ok(meshed) => Answer::Mesh(solid, meshed),
                    Err(why) => Answer::MeshFault(solid, why),
                }
            }
            Job::Clashes {
                round,
                document,
                derived,
            } => {
                let found = run(|| {
                    #[cfg(test)]
                    assert!(
                        planted != Some(WorkerFault::PanicInChecks),
                        "a planted fault in a check"
                    );
                    clashes(&document, &derived)
                });
                match found {
                    Ok(found) => Answer::Clashes(round, found),
                    Err(why) => Answer::ClashesFault(round, why),
                }
            }
            Job::Picture(job) => {
                let drawn = run(job.draw).unwrap_or_else(|why| Err(fault_words(&why)));
                Answer::Picture(job.key, drawn)
            }
            Job::Errand(errand) => {
                let done = run(errand.work).unwrap_or_else(|why| Err(fault_words(&why)));
                Answer::Errand(errand.number, done)
            }
            #[cfg(test)]
            Job::Gate(gate) => {
                // Held until the test sends, or lets go of its end.
                let _ = gate.recv();
                continue;
            }
            #[cfg(test)]
            Job::Plant(fault) => {
                assert!(fault != WorkerFault::Die, "a planted fault ends the worker");
                planted = Some(fault);
                continue;
            }
        };
        if outbox.send(answer).is_err() {
            return;
        }
        wake();
    }
}

/// Where an accessory is brought: by which joint, at which place in its
/// list, sitting in which part. What was last drawn there is drawn until
/// its new mesh comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Brought {
    joint: kerf_core::JointId,
    place: usize,
    part: PartId,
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
    /// The mesh each accessory was last drawn with, by where it is brought:
    /// its joint, its place in the joint's list, and the part it sits in.
    last_brought: HashMap<Brought, Arc<Mesh>>,
    /// How many answers have been kept. A scene is built again when it
    /// changes.
    kept: u64,
    /// The round of the last check for clashes that was asked for, and the
    /// state of the project it was asked for.
    round: u64,
    asked_for: Option<Revision>,
    /// What the last check to answer found, and its round. It stays on
    /// show while the check for a newer state is under way, so that a
    /// change that keeps a clash does not make its notice flick away.
    clashes: Option<(u64, Clashes)>,
    /// Why the check for the present state could not be done, if it ran
    /// into a fault in Kerf itself.
    clash_fault: Option<String>,
    /// The solids whose meshes ran into a fault in Kerf itself, and why.
    /// They are not asked for again.
    faulted: HashMap<Solid, String>,
    /// Whether the worker has stopped for good, so that nothing more will
    /// be worked out.
    gone: bool,
    /// The pictures of the kinds of joint, by key, as they came.
    pictures: HashMap<String, Result<kerf_render::Image, String>>,
    /// The kinds a picture has been asked for.
    pictures_asked: BTreeSet<String>,
    /// The errands that have answered and the window has not yet taken.
    errands: Vec<(u64, Result<String, String>)>,
    /// A planted fault, for the tests that prove they would see it.
    #[cfg(test)]
    pub fault: ShaperFault,
    /// How many answers have been taken in, and how many times the worker
    /// has finished waking the window. The worker sends an answer and then
    /// wakes the window, and a frame between the two takes the answer in:
    /// the wake that follows asks for a frame with nothing new. A test
    /// that holds the window at rest waits until every answer it took has
    /// had its wake.
    #[cfg(test)]
    taken: u64,
    #[cfg(test)]
    woken: Arc<std::sync::atomic::AtomicU64>,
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
        #[cfg(test)]
        let woken = Arc::new(std::sync::atomic::AtomicU64::new(0));
        #[cfg(test)]
        let wake: Wake = {
            let woken = Arc::clone(&woken);
            Arc::new(move || {
                wake();
                woken.fetch_add(1, Ordering::SeqCst);
            })
        };
        Self {
            worker: Worker::start(wake, Arc::clone(&wanted)),
            wanted,
            meshes: Meshes::new(),
            asked: HashSet::new(),
            last_drawn: HashMap::new(),
            last_brought: HashMap::new(),
            kept: 0,
            round: 0,
            asked_for: None,
            clashes: None,
            clash_fault: None,
            faulted: HashMap::new(),
            gone: false,
            pictures: HashMap::new(),
            pictures_asked: BTreeSet::new(),
            errands: Vec::new(),
            #[cfg(test)]
            fault: ShaperFault::None,
            #[cfg(test)]
            taken: 0,
            #[cfg(test)]
            woken,
        }
    }

    /// Takes in every answer that has come. Returns whether anything that
    /// is shown changed. A worker that has stopped for good is noted once.
    pub fn take_answers(&mut self) -> bool {
        let mut changed = false;
        loop {
            match self.worker.answers.try_recv() {
                Ok(answer) => {
                    #[cfg(test)]
                    {
                        self.taken += 1;
                    }
                    changed |= self.take(answer);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    changed |= !self.gone;
                    self.gone = true;
                    break;
                }
            }
        }
        changed
    }

    /// Whether the worker has stopped for good: nothing more will be
    /// worked out, and the notices say so.
    #[must_use]
    pub const fn gone(&self) -> bool {
        self.gone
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
            Answer::MeshFault(solid, why) => {
                self.asked.remove(&solid);
                // Not asked for again: it would only run into the fault
                // again. The part is drawn as its box, with the mark.
                self.faulted.insert(solid, fault_words(&why));
                self.kept += 1;
                true
            }
            Answer::Clashes(round, found) => {
                if !self.is_current(round) {
                    // For a state that has passed: dropped.
                    return false;
                }
                let changed = self.clash_fault.is_some()
                    || self
                        .clashes
                        .as_ref()
                        .is_none_or(|(_, shown)| *shown != found);
                self.clash_fault = None;
                self.clashes = Some((round, found));
                changed
            }
            Answer::ClashesFault(round, why) => {
                if !self.is_current(round) {
                    return false;
                }
                // What was shown is not known to hold any more.
                self.clashes = None;
                self.clash_fault = Some(fault_words(&why));
                true
            }
            Answer::Picture(key, picture) => {
                self.pictures.insert(key, picture);
                true
            }
            Answer::Errand(number, done) => {
                self.errands.push((number, done));
                true
            }
        }
    }

    /// Whether an answer of the check for clashes is for the round last
    /// asked for.
    fn is_current(&self, round: u64) -> bool {
        #[cfg(test)]
        {
            if self.fault == ShaperFault::KeepStale {
                return true;
            }
        }
        round == self.round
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
            if self.faulted.contains_key(&shaped.solid) {
                // Working it out ran into a fault in Kerf: the stored box,
                // with the mark, as for a kernel that could not.
                shapes.troubled.insert(part.id);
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
        // What the joints bring with them, meshed as a part's solid is and
        // kept under its solid with the rest. One whose new mesh has not
        // come yet is drawn with its last, as a part is, so that a dowel
        // changed in size does not blink out while the worker shapes it.
        // One that has no mesh, or that a joint no longer brings, is not
        // drawn: it sits inside its part, and its part is drawn all the
        // same.
        let mut brought = HashMap::new();
        let mut place = 0;
        let mut joint = None;
        for fitted in derived.accessories(document) {
            // Its place in its joint's list, counted afresh for each joint.
            if joint != Some(fitted.joint) {
                joint = Some(fitted.joint);
                place = 0;
            }
            let key = Brought {
                joint: fitted.joint,
                place,
                part: fitted.part,
            };
            place += 1;
            let Some(solid) = &fitted.accessory.solid else {
                continue;
            };
            if self.faulted.contains_key(solid) {
                continue;
            }
            let mesh = match self.meshes.get(solid) {
                Some(Ok(mesh)) => Some(Arc::clone(mesh)),
                Some(Err(_)) => None,
                None => {
                    self.ask_mesh(solid);
                    self.last_brought.get(&key).cloned()
                }
            };
            if let Some(mesh) = mesh {
                brought.insert(key, Arc::clone(&mesh));
                shapes.accessories.push(AccessoryShape {
                    part: fitted.part,
                    mesh,
                });
            }
        }
        // Only what is brought now is kept for next time: an accessory its
        // joint no longer brings is let go with its mesh.
        self.last_brought = brought;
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
        let accessories = wanted
            .iter()
            .flat_map(|derived| derived.joints.values())
            .filter_map(|worked| worked.result.as_ref())
            .flat_map(|result| &result.accessories)
            .filter_map(|accessory| accessory.solid.as_ref());
        let solids: HashSet<&Solid> = wanted
            .iter()
            .flat_map(|derived| derived.parts.values())
            .map(|shaped| &shaped.solid)
            .chain(accessories)
            .collect();
        self.meshes.keep_only(|solid| solids.contains(solid));
        self.faulted.retain(|solid, _| solids.contains(solid));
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

    /// Why the solid of a part has no mesh, if the kernel said so or
    /// working it out ran into a fault in Kerf itself.
    #[must_use]
    pub fn why_no_mesh(&self, solid: &Solid) -> Option<String> {
        if let Some(why) = self.faulted.get(solid) {
            return Some(why.clone());
        }
        match self.meshes.get(solid)? {
            Ok(_) => None,
            Err(error) => Some(error.to_string()),
        }
    }

    /// Asks for the clashes of the project in the state `revision`, once
    /// for each state. What the last check found stays on show until the
    /// answer for this state comes.
    pub fn ask_clashes(&mut self, revision: Revision, document: &Document, derived: &Derived) {
        if self.asked_for == Some(revision) {
            return;
        }
        self.asked_for = Some(revision);
        self.round += 1;
        self.worker.send(Job::Clashes {
            round: self.round,
            document: Box::new(document.clone()),
            derived: Box::new(derived.clone()),
        });
    }

    /// What the last check to answer found: for the present state, or,
    /// while the check for the present state is under way, for the state
    /// before it.
    #[must_use]
    pub fn clashes(&self) -> Option<&Clashes> {
        self.clashes.as_ref().map(|(_, found)| found)
    }

    /// Whether what [`Self::clashes`] gives is for the present state.
    #[cfg(test)]
    #[must_use]
    pub fn clashes_are_current(&self) -> bool {
        self.clashes
            .as_ref()
            .is_some_and(|(round, _)| *round == self.round)
    }

    /// Why the check for the present state could not be done, if it ran
    /// into a fault in Kerf itself.
    #[must_use]
    pub fn clash_fault(&self) -> Option<&str> {
        self.clash_fault.as_deref()
    }

    /// Whether the worker has nothing left to send the window: no shape it
    /// was asked for is unanswered, the check for clashes asked for the
    /// state `now` has answered, and every answer taken in has had its
    /// wake, so no wake is still to come.
    #[cfg(test)]
    #[must_use]
    pub fn at_rest(&self, now: Revision) -> bool {
        self.asked.is_empty()
            && self.asked_for == Some(now)
            && self.clashes_are_current()
            && self.woken.load(Ordering::SeqCst) >= self.taken
    }

    /// The round of the last check asked for.
    #[cfg(test)]
    #[must_use]
    pub const fn round(&self) -> u64 {
        self.round
    }

    /// Plants a fault in the worker, for the jobs sent after this. The
    /// worker ends at once with [`WorkerFault::Die`].
    #[cfg(test)]
    pub fn plant(&self, fault: WorkerFault) {
        self.worker.send(Job::Plant(fault));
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

    /// The mesh kept for `solid`, if the worker has worked one out.
    #[must_use]
    pub fn mesh(&self, solid: &Solid) -> Option<Arc<Mesh>> {
        match self.meshes.get(solid)? {
            Ok(mesh) => Some(Arc::clone(mesh)),
            Err(_) => None,
        }
    }

    /// Hands the worker an errand. It is done after the meshes and checks
    /// asked for before it, and before any picture.
    pub fn send_errand(&self, errand: Errand) {
        self.worker.send(Job::Errand(errand));
    }

    /// The answer of the errand `number`, once it has come; it is taken.
    pub fn take_errand(&mut self, number: u64) -> Option<Result<String, String>> {
        let place = self.errands.iter().position(|(each, _)| *each == number)?;
        Some(self.errands.remove(place).1)
    }

    /// Holds the worker before whatever it is sent next, until the
    /// returned end is sent on or let go of.
    #[cfg(test)]
    #[must_use]
    pub fn hold(&self) -> Sender<()> {
        let (release, gate) = mpsc::channel();
        self.worker.send(Job::Gate(gate));
        release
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

    /// The check that an answer for a round of asking that has passed is
    /// dropped and the answer for the latest round is kept: `Err` with
    /// what went wrong.
    fn stale_answers_are_dropped(shaper: &mut Shaper) -> Result<(), String> {
        shaper.round = 2;
        if shaper.take(Answer::Clashes(1, some_clash())) || shaper.clashes().is_some() {
            return Err("an answer for a passed state was shown first".to_owned());
        }
        shaper.take(Answer::Clashes(2, Clashes::default()));
        if shaper.clashes() != Some(&Clashes::default()) {
            return Err("the present state's answer was not shown".to_owned());
        }
        if shaper.take(Answer::Clashes(1, some_clash()))
            || shaper.clashes() != Some(&Clashes::default())
        {
            return Err("a late answer for a passed state replaced the present one's".to_owned());
        }
        Ok(())
    }

    #[test]
    fn a_stale_answer_is_dropped() {
        let mut shaper = Shaper::new(no_wake());
        assert_eq!(stale_answers_are_dropped(&mut shaper), Ok(()));
    }

    /// With answers for passed states kept, the check above fails: the
    /// planted fault it is shown to catch.
    #[test]
    fn a_stale_answer_that_is_kept_is_caught() {
        let mut shaper = Shaper::new(no_wake());
        shaper.fault = ShaperFault::KeepStale;
        assert!(stale_answers_are_dropped(&mut shaper).is_err());
    }

    /// Meshes and the check for clashes are done before pictures, in the
    /// order they came, and only the latest check is done.
    #[test]
    fn pictures_wait_behind_meshes_and_checks() {
        let picture = |key: &str| {
            Job::Picture(PictureJob {
                key: key.to_owned(),
                draw: Box::new(|| Err("not drawn".to_owned())),
            })
        };
        let check = |round| Job::Clashes {
            round,
            document: Box::new(
                Document::empty(kerf_core::Units::Millimetres, wood(), "L").expect("doc"),
            ),
            derived: Box::default(),
        };
        let mut queue = Queue::default();
        queue.push(picture("one"));
        queue.push(Job::Mesh(notched(100)));
        queue.push(check(1));
        queue.push(picture("two"));
        queue.push(Job::Mesh(notched(200)));
        queue.push(check(2));
        let mut order = Vec::new();
        while let Some(job) = queue.next() {
            order.push(match job {
                Job::Mesh(solid) if solid == notched(100) => "mesh 100".to_owned(),
                Job::Mesh(_) => "mesh 200".to_owned(),
                Job::Clashes { round, .. } => format!("check {round}"),
                Job::Picture(picture) => format!("picture {}", picture.key),
                Job::Plant(_) => "plant".to_owned(),
                Job::Errand(errand) => format!("errand {}", errand.number),
                Job::Gate(_) => "gate".to_owned(),
            });
        }
        assert_eq!(
            order,
            [
                "mesh 100",
                "mesh 200",
                "check 2",
                "picture one",
                "picture two"
            ]
        );
    }

    /// A session on a rail pushed an inch into its post, so that the two
    /// run into each other.
    fn clashing(
        test: &str,
    ) -> (
        crate::test_folder::TestFolder,
        crate::session::Session,
        PartId,
    ) {
        let folder = crate::test_folder::TestFolder::new(test);
        let (mut session, [rail, _]) = crate::test_kinds::session_on(
            &folder,
            &crate::test_kinds::unjoined_case("mortise-and-tenon"),
            kerf_joints::Registry::builtin(),
        );
        let x = session.position_of(rail).expect("a place").0.x;
        let into = kerf_core::Length::from_nm(x.nm() - 25_400_000);
        session
            .set_position(rail, kerf_core::Axis::X, into)
            .expect("moved");
        (folder, session, rail)
    }

    fn ask(shaper: &mut Shaper, session: &crate::session::Session) {
        shaper.ask_clashes(session.revision(), session.document(), session.derived());
    }

    /// A change that keeps a clash, a new name or an undo and a redo,
    /// keeps the clash on show while the check is under way, and the
    /// answer for the new state wakes the window though it says the same.
    #[test]
    fn a_clash_stays_on_show_through_a_change_that_keeps_it() {
        let (wake, woken) = counting_wake();
        let mut shaper = Shaper::new(wake);
        let (_folder, mut session, rail) = clashing("shaper-clash-stays");
        ask(&mut shaper, &session);
        wait_until(&mut shaper, Shaper::clashes_are_current);
        let found = shaper.clashes().expect("answered").clone();
        assert_eq!(found.found.len(), 1, "the rail runs into the post");

        let changes: [&dyn Fn(&mut crate::session::Session); 3] = [
            &|session| session.rename_part(rail, "Top rail").expect("renamed"),
            &|session| {
                session.undo().expect("undone");
            },
            &|session| {
                session.redo().expect("done again");
            },
        ];
        for change in changes {
            let before = *woken.lock().expect("count");
            change(&mut session);
            ask(&mut shaper, &session);
            assert!(!shaper.clashes_are_current());
            let started = Instant::now();
            while !shaper.clashes_are_current() {
                assert_eq!(
                    shaper.clashes(),
                    Some(&found),
                    "the clash is on show while the check is under way"
                );
                assert!(started.elapsed() < Duration::from_secs(60));
                shaper.take_answers();
                thread::sleep(Duration::from_millis(1));
            }
            assert_eq!(shaper.clashes(), Some(&found));
            assert!(
                *woken.lock().expect("count") > before,
                "the answer for the new state woke the window"
            );
        }
    }

    /// The made-up pegged joint's pegs are drawn with their last meshes
    /// while their new ones are worked out, and one the joint no longer
    /// brings is drawn no more.
    ///
    /// Two pegs, then three: the pegs all move (an inch apart about the
    /// part's middle), so none of the three new meshes has come, and the two
    /// old meshes are drawn at the first two places until they do; the
    /// third place has had no mesh, so nothing is drawn there yet. Then one:
    /// the second and third places are no longer brought and go at once.
    /// Without the joint, none is drawn.
    #[test]
    fn an_accessory_keeps_its_last_mesh_until_its_new_one_comes() {
        let folder = crate::test_folder::TestFolder::new("shaper-accessories-kept");
        let (mut session, [one, other]) = crate::test_kinds::session_on(
            &folder,
            &crate::test_kinds::unjoined_case("butt"),
            crate::test_kinds::pegged_registry(),
        );
        session.clear_selection();
        session.toggle(one);
        session.toggle(other);
        let joint = session.join("made-up-pegged").expect("joined");
        let mut shaper = Shaper::new(no_wake());
        let drawn = |shaper: &mut Shaper, session: &crate::session::Session| {
            shaper
                .shapes(session.document(), session.derived())
                .accessories
                .into_iter()
                .map(|shape| shape.mesh)
                .collect::<Vec<_>>()
        };
        // Asked for, then waited for.
        assert!(drawn(&mut shaper, &session).is_empty());
        wait_until(&mut shaper, |shaper| shaper.waiting() == 0);
        let two = drawn(&mut shaper, &session);
        assert_eq!(two.len(), 2);

        let pins = |session: &mut crate::session::Session, pins: u32| {
            session
                .set_joint_value(joint, "pins", Some(kerf_core::Value::Count(pins)))
                .expect("set");
        };
        pins(&mut session, 3);
        // No answer is taken in between, so none of the new meshes is kept.
        let kept = drawn(&mut shaper, &session);
        assert_eq!(kept.len(), 2, "the two old pegs stay on show");
        assert!(Arc::ptr_eq(&kept[0], &two[0]) && Arc::ptr_eq(&kept[1], &two[1]));
        wait_until(&mut shaper, |shaper| shaper.waiting() == 0);
        let three = drawn(&mut shaper, &session);
        assert_eq!(three.len(), 3);
        assert!(
            three
                .iter()
                .all(|mesh| !two.iter().any(|old| Arc::ptr_eq(mesh, old)))
        );

        pins(&mut session, 1);
        assert_eq!(
            drawn(&mut shaper, &session).len(),
            1,
            "the pegs the joint no longer brings are gone at once"
        );
        session.remove_joint(joint).expect("removed");
        assert!(drawn(&mut shaper, &session).is_empty());
    }

    /// A mesh that panics is answered as a fault of that job: its part is
    /// troubled, the reason says so, nothing asks for it again, and the
    /// worker lives on to check for clashes.
    #[test]
    fn a_job_that_panics_is_answered_and_the_worker_lives_on() {
        let mut shaper = Shaper::new(no_wake());
        let (_folder, session, _) = clashing("shaper-mesh-panics");
        shaper.plant(WorkerFault::PanicInMeshes);
        let solid = notched(100);
        shaper.ask_mesh(&solid);
        wait_until(&mut shaper, |shaper| shaper.why_no_mesh(&solid).is_some());
        let why = shaper.why_no_mesh(&solid).expect("a reason");
        assert!(why.contains("a fault in Kerf itself"), "{why}");
        assert!(why.contains("a planted fault in a mesh"), "{why}");
        assert_eq!(shaper.waiting(), 0);
        ask(&mut shaper, &session);
        wait_until(&mut shaper, Shaper::clashes_are_current);
        assert!(!shaper.gone());
        assert!(shaper.running().load(Ordering::SeqCst));
    }

    /// A check that panics is said as such, and the worker lives on.
    #[test]
    fn a_check_that_panics_is_said() {
        let mut shaper = Shaper::new(no_wake());
        let (_folder, session, _) = clashing("shaper-check-panics");
        shaper.plant(WorkerFault::PanicInChecks);
        ask(&mut shaper, &session);
        wait_until(&mut shaper, |shaper| shaper.clash_fault().is_some());
        assert_eq!(shaper.clashes(), None);
        let solid = notched(100);
        shaper.ask_mesh(&solid);
        wait_until(&mut shaper, |shaper| shaper.has(&solid));
        assert!(!shaper.gone());
    }

    /// A worker whose thread has ended is found gone, once, and the window
    /// is woken to show it.
    #[test]
    fn a_worker_that_dies_is_found_gone() {
        let (wake, woken) = counting_wake();
        let mut shaper = Shaper::new(wake);
        shaper.plant(WorkerFault::Die);
        wait_until(&mut shaper, Shaper::gone);
        assert!(*woken.lock().expect("count") >= 1);
        assert!(!shaper.running().load(Ordering::SeqCst));
        assert!(!shaper.take_answers(), "it is noted once");
        assert!(shaper.gone());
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
