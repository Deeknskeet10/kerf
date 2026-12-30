// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A picture of each kind of joint, and of each of its named entries, for
//! the chooser.
//!
//! The picture is of the kind's first case (`kerf_joints::JointKind::cases`)
//! pulled apart by its own steps, so that what each part is cut to can be
//! seen, as `kerf_joints::pulled_apart` lays it out: the rule
//! `kerf-cli joint-library` draws by too.
//! The two parts are in two shades of wood. Each is drawn once, on the
//! shapes worker ([`crate::shaper`]), and kept for as long as the app runs.
//! A kind with no case, or whose case does not fit, has no picture, and the
//! chooser shows its name and its words alone.

use std::collections::HashMap;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError};

use kerf_core::{Document, PartId, Placement};
use kerf_geom::{point_mm, rigid_mm, solid_mesh};
use kerf_joints::{Derived, JointKind, NotLaid, Pull, Registry, pulled_apart};
use kerf_render::{
    Camera, Ground, Item, JOINT_PICTURE_SIZE, JOINT_SHADES, Look, Mark, Scene, accessory_colour,
    render_scene_offscreen,
};

use crate::session::Session;
use crate::shaper::{PictureJob, Shaper, panic_words};

/// The key a picture is kept under: the kind's own key for the kind, and
/// the kind's key with the entry's place for one of its named entries
/// (`docs/adr/0021-the-library-and-joining-several.md`). A kind's key has
/// no `#` in it, so the two never meet.
#[must_use]
pub fn picture_key(kind: &str, entry: Option<usize>) -> String {
    match entry {
        None => kind.to_owned(),
        Some(place) => format!("{kind}#{place}"),
    }
}

/// Every picture the chooser shows for `kind`: the kind's, of its first
/// case, then each named entry's, of the case the entry names. Each is its
/// key and the place of its case in [`kerf_joints::JointKind::cases`].
#[must_use]
pub fn pictures_of(kind: &dyn JointKind) -> Vec<(String, usize)> {
    std::iter::once((picture_key(kind.key(), None), 0))
        .chain(
            kind.variants()
                .into_iter()
                .enumerate()
                .map(|(place, variant)| (picture_key(kind.key(), Some(place)), variant.case)),
        )
        .collect()
}

/// Asks the worker for the picture of every kind in the session's registry,
/// and of every named entry of each, that has not been asked for.
///
/// Only the asking is done here, on the window's thread: the kind's cases
/// are built, worked out, meshed and drawn on the worker. Building every
/// kind's cases and working each out here took the frame the chooser first
/// opened in some 20 ms in a debug build. Each picture is asked for once
/// for as long as the app runs (`Shaper::ask_picture`), and a picture does
/// not depend on the project, so a chooser opened again asks for nothing.
///
/// A picture is drawn once in the process and kept ([`Drawn`]): the app
/// has one session, but the tests run many apps at once in one process,
/// and each drew every picture again on the software driver.
pub fn ask_all(shaper: &mut Shaper, session: &Session) {
    ask(shaper, session, Keep::Shared);
}

/// As [`ask_all`], with every picture drawn afresh and none kept for
/// another: for the test whose subject is the drawing, and for any test
/// whose kind cuts otherwise than the kind of its key with the same cases,
/// which the pictures kept would not tell apart ([`Drawn`]).
#[cfg(test)]
pub fn ask_all_afresh(shaper: &mut Shaper, session: &Session) {
    ask(shaper, session, Keep::Own);
}

/// Whether a picture is taken from those drawn in the process.
#[derive(Clone, Copy)]
enum Keep {
    Shared,
    #[cfg(test)]
    Own,
}

fn ask(shaper: &mut Shaper, session: &Session, keep: Keep) {
    for kind in session.registry().kinds() {
        for (key, case) in pictures_of(kind) {
            if shaper.picture_asked(&key) {
                continue;
            }
            let registry = session.shared_registry();
            let kind_key = kind.key();
            shaper.ask_picture(PictureJob {
                key,
                draw: Box::new(move || match keep {
                    Keep::Shared => DRAWN.picture(&registry, kind_key, case),
                    #[cfg(test)]
                    Keep::Own => {
                        let document = case_of(&registry, kind_key, case)?;
                        draw(&document, &kerf_joints::derive(&document, &registry))
                    }
                }),
            });
        }
    }
}

/// The project of case `case` of the kind `kind` in `registry`.
///
/// # Errors
///
/// Why there is none, in words: an entry that names a case the kind does
/// not have has no picture, and its frame says so and does not wait for a
/// picture that never comes.
fn case_of(registry: &Registry, kind: &str, case: usize) -> Result<Document, String> {
    let kind = registry
        .kind(kind)
        .ok_or_else(|| format!("no kind {kind}"))?;
    let mut cases = kind.cases();
    let count = cases.len();
    if case < count {
        Ok(cases.swap_remove(case).document)
    } else {
        Err(format!("it names case {} of {count}", case + 1))
    }
}

/// What came of drawing one picture.
type Drawing = Result<kerf_render::Image, String>;

/// One picture of those drawn in the process: the case's project it is
/// drawn from, whether a worker has taken it to draw, and what came of it.
struct Slot {
    document: Document,
    taken: AtomicBool,
    drawing: OnceLock<Drawing>,
}

impl Slot {
    /// Draws the picture if no worker has taken it yet, and says whether
    /// this one did. A panic in the drawing is its answer, in words, so
    /// that a worker waiting for it is not left waiting.
    fn draw_if_free(&self, registry: &Registry) -> bool {
        if self.taken.swap(true, Ordering::SeqCst) {
            return false;
        }
        let drawn = panic::catch_unwind(AssertUnwindSafe(|| {
            draw(
                &self.document,
                &kerf_joints::derive(&self.document, registry),
            )
        }))
        .unwrap_or_else(|payload| Err(panic_words(payload.as_ref())));
        // Taken by this worker alone, so it is set here alone.
        let _ = self.drawing.set(drawn);
        true
    }
}

/// The pictures drawn in this process, by the kind's key and the place of
/// its case, each with the case's project. The project is held and
/// compared, so that two registries with a kind of one key, as the tests'
/// made-up ones may have, never share a picture unless their cases are the
/// same.
///
/// A picture also depends on the kind's code, which cuts the parts, and
/// that is not in the key: two kinds under one key with the same case
/// share whichever picture was drawn first. The app has one registry, the
/// built-in one, so in the app the key is enough. A test that changes what
/// a kind under a real kind's key cuts, and keeps its cases, would be shown
/// the real kind's picture: it must ask with `ask_all_afresh`, which keeps
/// nothing.
///
/// The kind's code is not keyed on because no sound and cheap mark of it
/// can be had here. `JointKind` has no `Any` behind it, so its type cannot
/// be asked for; the address of its table of methods is not one per type
/// in Rust, and may be one for two; and the registry's own address is
/// reused once it is dropped, while holding every registry to keep it
/// would make each test's built-in registry draw every picture again,
/// which is what this keeping saves.
struct Drawn(Mutex<HashMap<CaseKey, Vec<Arc<Slot>>>>);

/// A kind's key and the place of one of its cases.
type CaseKey = (&'static str, usize);

static DRAWN: LazyLock<Drawn> = LazyLock::new(|| Drawn(Mutex::new(HashMap::new())));

impl Drawn {
    /// The one slot for case `case` of `kind`, which is `document`.
    fn slot(&self, kind: &'static str, case: usize, document: Document) -> Arc<Slot> {
        // A worker that panicked while it held the lock left nothing half
        // done in it: a list is only pushed to.
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let slots = kept.entry((kind, case)).or_default();
        if let Some(slot) = slots.iter().find(|slot| slot.document == document) {
            return Arc::clone(slot);
        }
        let slot = Arc::new(Slot {
            document,
            taken: AtomicBool::new(false),
            drawing: OnceLock::new(),
        });
        slots.push(Arc::clone(&slot));
        slot
    }

    /// The picture of case `case` of the kind `kind` in `registry`: the one
    /// drawn already, or drawn now and kept. While another worker draws it,
    /// this one draws the others of the registry that nobody has taken, and
    /// then waits: workers that start together, as the tests' do, share the
    /// drawing out instead of each waiting in turn on the same one.
    fn picture(&self, registry: &Arc<Registry>, kind: &'static str, case: usize) -> Drawing {
        let wanted = self.slot(kind, case, case_of(registry, kind, case)?);
        if let Some(drawn) = wanted.drawing.get() {
            return drawn.clone();
        }
        if !wanted.draw_if_free(registry) {
            'help: for other in registry.kinds() {
                for (_, other_case) in pictures_of(other) {
                    if wanted.drawing.get().is_some() {
                        break 'help;
                    }
                    if let Ok(document) = case_of(registry, other.key(), other_case) {
                        self.slot(other.key(), other_case, document)
                            .draw_if_free(registry);
                    }
                }
            }
        }
        wanted.drawing.wait().clone()
    }
}

/// Draws the one joint of `document`, pulled apart to be seen as
/// [`kerf_joints::pulled_apart`] lays it out: each part, and each thing the
/// joint brings that has a solid, in its shade, moved as it says, framed
/// on the box it gives.
///
/// This loop, from a laid-out joint to the things drawn, is written twice:
/// here and in `kerf-cli`'s `joint_shot::staged`, which draws the library.
/// It cannot be shared, since `kerf-render`, the one crate both use for
/// drawing, may not depend on `kerf-joints`. ADR 0021 holds that the two
/// draw the same picture pixel for pixel, so a change to one is made to
/// the other. The shades and the size are `kerf-render`'s, one for both.
///
/// # Errors
///
/// Why not, in words: the joint does not fit, a mesh or the picture could
/// not be made.
pub fn draw(document: &Document, derived: &Derived) -> Result<kerf_render::Image, String> {
    let joint = document.joints().first().ok_or("the case holds no joint")?;
    let laid = pulled_apart(document, derived, joint.id, Pull::ToSee).map_err(|why| match why {
        NotLaid::DoesNotFit(_) => "the case's joint does not fit".to_owned(),
        other => other.to_string(),
    })?;
    // It fits, so it has a result: `pulled_apart` says so.
    let accessories = derived
        .joints
        .get(&joint.id)
        .and_then(|worked| worked.result.as_ref())
        .map_or(&[][..], |result| &result.accessories);
    let parts = joint.meeting.parts();
    let too_far = || NotLaid::TooFar.to_string();
    let mut items = Vec::new();
    for ((place, part), by) in parts.into_iter().enumerate().zip(laid.parts) {
        let (Some(shaped), Some(stored)) = (derived.parts.get(&part), document.part(part)) else {
            continue;
        };
        let mut placement = stored.placement.clone();
        placement.origin = placement.origin.checked_add(by).ok_or_else(too_far)?;
        items.push(item(
            part,
            solid_mesh(&shaped.solid).map_err(|error| error.to_string())?,
            &placement,
            JOINT_SHADES[place],
        ));
    }
    for (accessory, carried) in accessories.iter().zip(&laid.accessories) {
        let Some(solid) = &accessory.solid else {
            continue;
        };
        let (Some(part), Some(shade)) =
            (parts.get(carried.within), JOINT_SHADES.get(carried.within))
        else {
            continue;
        };
        let Some(stored) = document.part(*part) else {
            continue;
        };
        let mut placement = stored.placement.clone();
        placement.origin = placement
            .origin
            .checked_add(carried.by)
            .ok_or_else(too_far)?;
        items.push(item(
            *part,
            solid_mesh(solid).map_err(|error| error.to_string())?,
            &placement,
            accessory_colour(*shade),
        ));
    }
    let scene = Scene {
        items,
        ground: Some(Ground::for_units(document.units())),
    };
    render_scene_offscreen(
        &scene,
        &Camera::home(point_mm(laid.frame.min), point_mm(laid.frame.max)),
        JOINT_PICTURE_SIZE,
    )
    .map(|rendered| rendered.image)
    .map_err(|error| error.to_string())
}

/// One thing drawn: `mesh`, of `part` or of what sits in it, standing at
/// `placement`, in `colour`.
fn item(part: PartId, mesh: kerf_geom::Mesh, placement: &Placement, colour: [u8; 3]) -> Item {
    Item {
        id: part.get(),
        mesh: Arc::new(mesh),
        placement: rigid_mm(placement),
        colour,
        look: Look::Solid,
        mark: Mark::None,
        pickable: false,
        troubled: false,
    }
}
