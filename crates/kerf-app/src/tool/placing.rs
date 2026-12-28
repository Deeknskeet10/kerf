// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Placing a part by dragging its stock out of the library.
//!
//! While the stock is carried over the view, a ghost of the new part
//! follows the pointer. It lies flat along X, as a part added with the Add
//! button does, and the middle of its box is under the pointer:
//!
//! - **On a part**, if the first thing the pointer's ray meets is a face
//!   that looks upward: the ghost rests on that face. Where the part under
//!   it stands square the height is that part's top exactly, read from the
//!   document and not from the ray.
//! - **On the ground below the pointer**, if the first thing the ray meets
//!   is any other face of a part, such as the side of a leg: straight down
//!   from the place on that face. The ray itself would go on through the
//!   part to the ground behind it, and the new part would land out of
//!   sight. The ghost then stands partly in the part it was pointed at,
//!   unless a snap puts it against it: it is shown before it is let go.
//! - **On the ground** otherwise: where the ray meets the plane Z = 0.
//!
//! Its place across the floor is rounded to the step a drag moves in, and
//! then its box is snapped with `kerf_geom::snap_move` against every shown
//! square part and the ground, afresh each time the pointer moves.
//!
//! Letting go over the view adds the part where the ghost is, in the
//! current layer, and selects it: one step. Letting go anywhere else, or
//! pressing Escape, adds nothing.

use std::collections::BTreeSet;

use kerf_core::units::{drag_step, round_to};
use kerf_core::{Axis, Length, Orientation, PartId, Placement, Point3};
use kerf_geom::{extent, length_from_mm, snap_move};
use kerf_render::Camera;

use super::Preview;
use super::sight::{FARTHEST_MM, Pointer, Sight, length, sub};
use super::snaps;
use crate::session::place::lying_flat;
use crate::session::{NewPart, Offered, Session};

/// A face looks upward if its outward direction rises this steeply or
/// more: within about 45 degrees of straight up.
const UPWARD: f64 = 0.7;

/// What the hand can do next while a stock is carried.
pub const NEXT: &str = "Let go over the view to put it down, or press Esc to put it back.";

/// What the note starts with while the part cannot be put where the
/// pointer is.
const NOT_PLACED: &str = "Not placed:";

/// A stock being carried from the library.
#[derive(Debug, Clone, PartialEq)]
pub struct Placing {
    new: NewPart,
    /// The pointer the preview was last worked out for.
    last: Option<Pointer>,
    preview: Option<Preview>,
    note: String,
}

impl Placing {
    /// Starts carrying a part of `stock`.
    ///
    /// # Errors
    ///
    /// The refusal's own words if no part can be added: the library has no
    /// such stock, or the layer new parts go to is locked.
    pub fn start(session: &Session, stock: &Offered) -> Result<Self, String> {
        let new = session
            .new_offered(stock)
            .map_err(|error| error.to_string())?;
        // Whether a part may be added at all does not depend on where: ask
        // before the drag goes anywhere.
        let trial = session.placing(&new, Placement::default());
        session
            .preview(&trial.command)
            .map_err(|error| error.to_string())?;
        let mut placing = Self {
            new,
            last: None,
            preview: None,
            note: String::new(),
        };
        placing.away();
        Ok(placing)
    }

    /// The pointer is not over the view: there is nowhere to put the part.
    pub fn away(&mut self) {
        self.last = None;
        self.preview = None;
        self.note = format!("Carrying {}.", self.new.part.name);
    }

    /// Follows the pointer over the view.
    pub fn point(&mut self, pointer: Pointer, camera: &Camera, sight: &Sight<'_>) {
        let Some(session) = sight.session else {
            return;
        };
        if self.last == Some(pointer) {
            return;
        }
        self.last = Some(pointer);
        match self.worked_out(session, pointer, camera, sight) {
            Ok((preview, note)) => {
                self.preview = Some(preview);
                self.note = note;
            }
            Err(why) => {
                self.preview = None;
                self.note = format!("{NOT_PLACED} {why}.");
            }
        }
    }

    /// The project with the part added, to show, and the change to make.
    pub const fn preview(&self) -> Option<&Preview> {
        self.preview.as_ref()
    }

    /// Takes the preview, when the button comes up.
    pub const fn take(&mut self) -> Option<Preview> {
        self.preview.take()
    }

    /// What the status line says while the stock is carried.
    pub fn note(&self) -> &str {
        &self.note
    }

    /// What to say when the button comes up with nowhere to put the part:
    /// why it could not be placed where the pointer is, if that is known.
    #[must_use]
    pub fn nothing_placed(&self) -> String {
        if self.note.starts_with(NOT_PLACED) {
            self.note.clone()
        } else {
            "Nothing was added.".to_owned()
        }
    }

    fn worked_out(
        &self,
        session: &Session,
        pointer: Pointer,
        camera: &Camera,
        sight: &Sight<'_>,
    ) -> Result<(Preview, String), String> {
        const NOWHERE: &str = "there is no ground under the pointer there";
        const TOO_FAR: &str = "that is too far away for Kerf to place a part";
        let document = session.document();
        let ray = sight.ray(camera, pointer).ok_or(NOWHERE)?;

        // What the part is put down on, and how high its top is. The first
        // thing the pointer's ray meets is what the pointer is on.
        let met = sight.scene.and_then(|scene| scene.pick(&ray));
        let (under_mm, height) = match met {
            Some(hit) if hit.normal[2] >= UPWARD => {
                let id = PartId::new(hit.id);
                let exact_top = document
                    .part(id)
                    .zip(document.size_of(id))
                    .and_then(|(part, size)| extent(size, &part.placement))
                    .map(|held| held.max.z);
                let height = exact_top
                    .or_else(|| length_from_mm(hit.point_mm[2]))
                    .ok_or(TOO_FAR)?;
                (hit.point_mm, height)
            }
            // A side of a part: the ground straight below the place the
            // pointer is on. The ray itself goes on through the part and
            // comes to the ground behind it, out of sight.
            Some(hit) => ([hit.point_mm[0], hit.point_mm[1], 0.0], Length::ZERO),
            None => {
                let ground = ray
                    .meets_plane([0.0; 3], [0.0, 0.0, 1.0])
                    .filter(|met| length(sub(*met, camera.target_mm)) <= FARTHEST_MM)
                    .ok_or(NOWHERE)?;
                (ground, Length::ZERO)
            }
        };

        let facing = Orientation::from_square(lying_flat());
        let size = self.new.part.size(&self.new.stock);
        // Where the box is while the part's own origin is at the world's.
        let unmoved = extent(
            size,
            &Placement {
                origin: Point3::default(),
                orientation: facing.clone(),
            },
        )
        .ok_or("a part of that size cannot be laid down")?;
        let step = drag_step(document.units());
        let corner_along = |axis: Axis, under: f64| -> Option<Length> {
            let across = unmoved
                .max
                .along(axis)
                .checked_sub(unmoved.min.along(axis))?;
            let half = Length::from_nm(across.nm().div_euclid(2));
            Some(round_to(length_from_mm(under)?.checked_sub(half)?, step))
        };
        let corner = Point3::new(
            corner_along(Axis::X, under_mm[0]).ok_or(TOO_FAR)?,
            corner_along(Axis::Y, under_mm[1]).ok_or(TOO_FAR)?,
            height,
        );
        let stepped = corner.checked_sub(unmoved.min).ok_or(TOO_FAR)?;
        let at = unmoved.moved_by(stepped).ok_or(TOO_FAR)?;
        let others = snaps::targets(document, &BTreeSet::new());
        let snapped = snap_move(at, &others, sight.reach(camera, under_mm), true);
        let origin = stepped.checked_add(snapped.by).ok_or(TOO_FAR)?;

        let change = session.placing(
            &self.new,
            Placement {
                origin,
                orientation: facing,
            },
        );
        let after = session
            .preview(&change.command)
            .map_err(|error| error.to_string())?;
        let note = format!(
            "Placing {}.{}",
            self.new.part.name,
            snaps::sentence(document, &snapped.snaps)
        );
        let marks = at
            .moved_by(snapped.by)
            .map_or_else(Vec::new, |put| snaps::marks(put, &snapped.snaps));
        let preview = Preview {
            change,
            document: after,
            selected: session.selection().clone(),
            ghosted: BTreeSet::from([self.new.part.id]),
            marks,
            plumb: None,
            label: None,
        };
        Ok((preview, note))
    }
}
