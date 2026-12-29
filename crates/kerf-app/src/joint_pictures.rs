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

use std::sync::Arc;

use kerf_core::{Document, PartId, Placement};
use kerf_geom::{point_mm, rigid_mm, solid_mesh};
use kerf_joints::{Derived, JointKind, NotLaid, Pull, pulled_apart};
use kerf_render::{
    Camera, Ground, ImageSize, Item, Look, Mark, Scene, accessory_colour, render_scene_offscreen,
};

use crate::session::Session;
use crate::shaper::{PictureJob, Shaper};

/// How big a picture is drawn, in pixels: four to three, as the chooser
/// shows it, at twice its size there so that it is sharp.
pub const SIZE: ImageSize = ImageSize {
    width: 240,
    height: 180,
};

/// The two shades the parts are drawn in, in the order the joint's meeting
/// names them: a pale wood and a darker one, as `kerf-cli joint-shot` has
/// them.
const SHADES: [[u8; 3]; 2] = [[222, 186, 132], [150, 104, 66]];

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
pub fn ask_all(shaper: &mut Shaper, session: &Session) {
    for kind in session.registry().kinds() {
        for (key, case) in pictures_of(kind) {
            if shaper.picture_asked(&key) {
                continue;
            }
            let registry = session.shared_registry();
            let kind_key = kind.key();
            shaper.ask_picture(PictureJob {
                key,
                draw: Box::new(move || {
                    let kind = registry
                        .kind(kind_key)
                        .ok_or_else(|| format!("no kind {kind_key}"))?;
                    let cases = kind.cases();
                    // An entry that names a case the kind does not have
                    // has no picture: its frame says so and does not wait
                    // for a picture that never comes.
                    let case = cases
                        .get(case)
                        .ok_or_else(|| format!("it names case {} of {}", case + 1, cases.len()))?;
                    let derived = kerf_joints::derive(&case.document, &registry);
                    draw(&case.document, &derived)
                }),
            });
        }
    }
}

/// Draws the one joint of `document`, pulled apart to be seen as
/// [`kerf_joints::pulled_apart`] lays it out: each part, and each thing the
/// joint brings that has a solid, in its shade, moved as it says, framed
/// on the box it gives.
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
            SHADES[place],
        ));
    }
    for (accessory, carried) in accessories.iter().zip(&laid.accessories) {
        let Some(solid) = &accessory.solid else {
            continue;
        };
        let (Some(part), Some(shade)) = (parts.get(carried.within), SHADES.get(carried.within))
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
        SIZE,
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
