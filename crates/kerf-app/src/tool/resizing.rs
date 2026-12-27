// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Changing a part's length by pulling one of its ends.
//!
//! A part has two ends: the **bottom end**, where its own origin is, and
//! the **top end**, a length away along its own Z. With one part selected
//! the view paints a handle at the middle of each ([`handles`]). Pulling a
//! handle moves that end along the part's length and leaves the other end
//! where it is:
//!
//! - **The top end** changes only the length.
//! - **The bottom end** changes the length and moves the part's origin by
//!   the same amount, as one command, so the top end stays put.
//!
//! The pointer's ray is brought to the nearest point of the line the part's
//! length runs along. The length that gives is rounded to the step a drag
//! moves in and is never less than one step. If the part stands square the
//! pulled end face then snaps to the nearest face of a nearby part with
//! `kerf_geom::snap_face`, and the length becomes whatever puts the face
//! there exactly; a snap that would leave less than one step is not taken.
//!
//! A part at a free angle offers only its top end: moving its bottom end
//! would need a sine to say where the origin goes, and an origin is whole
//! nanometres. It does not snap.

use std::collections::BTreeSet;

use kerf_core::units::{drag_step, round_to, show};
use kerf_core::{Command, Direction, Document, Length, PartId, Placement, Point3};
use kerf_geom::{extent, length_from_mm, point_mm, rigid_mm, snap_face};
use kerf_render::Camera;

use super::Preview;
use super::sight::{Pointer, Sight, add, along_line, scaled};
use super::snaps;
use crate::session::{Change, Session};

/// What the hand can do next while an end is pulled.
pub const NEXT: &str = "Type a length and press Enter to set it exactly, or press Esc to put it \
                        back.";

/// What Enter does once a length has been typed.
pub const TYPED: &str = "Press Enter to make it exactly that long, or Esc to put it back.";

/// One end of a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum End {
    /// The end the part's own origin is at.
    Bottom,
    /// The other end, a length away.
    Top,
}

/// A handle on one end of a part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Handle {
    /// Which end it pulls.
    pub end: End,
    /// The middle of that end face, in millimetres in the world.
    pub at_mm: [f64; 3],
}

/// The line a part's length runs along.
struct Spine {
    /// The part's origin: the middle of its bottom end.
    origin: Point3,
    origin_mm: [f64; 3],
    /// The way the length runs, in the world, of length one.
    along: [f64; 3],
    /// The same as a world direction, if the part stands square.
    square: Option<Direction>,
    length: Length,
}

fn spine(document: &Document, part: PartId) -> Option<Spine> {
    let held = document.part(part)?;
    let placement = &held.placement;
    let square = placement
        .orientation
        .as_square()
        .map(|square| square.direction_of(kerf_core::Axis::Z));
    // The world direction of the part's own Z is the third column of the
    // turn.
    let rows = rigid_mm(placement).rotation;
    Some(Spine {
        origin: placement.origin,
        origin_mm: point_mm(placement.origin),
        along: [rows[0][2], rows[1][2], rows[2][2]],
        square,
        length: held.length,
    })
}

/// The handles a part offers: one at its top end, and one at its bottom end
/// if it stands square. None for a part that is not in the document.
#[must_use]
pub fn handles(document: &Document, part: PartId) -> Vec<Handle> {
    let Some(spine) = spine(document, part) else {
        return Vec::new();
    };
    let top = Handle {
        end: End::Top,
        at_mm: add(
            spine.origin_mm,
            scaled(
                spine.along,
                point_mm(Point3::default().with(kerf_core::Axis::Z, spine.length))[2],
            ),
        ),
    };
    if spine.square.is_some() {
        vec![
            Handle {
                end: End::Bottom,
                at_mm: spine.origin_mm,
            },
            top,
        ]
    } else {
        vec![top]
    }
}

/// A pull on an end under way.
#[derive(Debug, Clone, PartialEq)]
pub struct Resizing {
    part: PartId,
    end: End,
    /// How near counts for a snap.
    reach: Length,
    /// The pointer the preview was last worked out for.
    last: Option<Pointer>,
    preview: Option<Preview>,
    note: String,
}

impl Resizing {
    /// Starts pulling `end` of `part`.
    ///
    /// # Errors
    ///
    /// The document's own words if the part cannot be changed, as when its
    /// layer is locked, and a refusal for an end the part does not offer.
    pub fn start(
        session: &Session,
        part: PartId,
        end: End,
        pointer: Pointer,
        camera: &Camera,
        sight: &Sight<'_>,
    ) -> Result<Self, String> {
        if let Some(why) = session.why_not_changed(part) {
            return Err(why);
        }
        let handle = handles(session.document(), part)
            .into_iter()
            .find(|handle| handle.end == end)
            .ok_or("that end cannot be pulled while the part is at a free angle")?;
        let mut resizing = Self {
            part,
            end,
            reach: sight.reach(camera, handle.at_mm),
            last: None,
            preview: None,
            note: String::new(),
        };
        resizing.point(pointer, camera, sight);
        Ok(resizing)
    }

    /// The part whose end is being pulled, and which end.
    #[must_use]
    pub const fn pulled(&self) -> (PartId, End) {
        (self.part, self.end)
    }

    /// Follows the pointer.
    pub fn point(&mut self, pointer: Pointer, camera: &Camera, sight: &Sight<'_>) {
        let Some(session) = sight.session else {
            return;
        };
        if self.last == Some(pointer) {
            return;
        }
        let Some(far) = spine(session.document(), self.part).and_then(|spine| {
            let ray = sight.ray(camera, pointer)?;
            along_line(&ray, spine.origin_mm, spine.along)
        }) else {
            // The pointer says nothing about the length from here, as when
            // the view looks straight along the part.
            return;
        };
        self.last = Some(pointer);
        match self.worked_out(session, Wanted::AlongSpine(far)) {
            Ok((preview, note)) => {
                self.preview = Some(preview);
                self.note = note;
            }
            Err(why) => {
                self.preview = None;
                self.note = format!("Not changed: {why}.");
            }
        }
    }

    /// The pull that leaves the part exactly `length` long. Nothing is
    /// rounded and nothing snaps: the user has said how long.
    ///
    /// # Errors
    ///
    /// Why the part cannot be that long, in words for the status line.
    pub fn typed(&self, session: &Session, length: Length) -> Result<Preview, String> {
        self.worked_out(session, Wanted::Exactly(length))
            .map(|(preview, _)| preview)
    }

    /// The project with the length changed, to show, and the change to make.
    pub const fn preview(&self) -> Option<&Preview> {
        self.preview.as_ref()
    }

    /// Takes the preview, when the button comes up.
    pub const fn take(&mut self) -> Option<Preview> {
        self.preview.take()
    }

    /// What the status line says while the end is pulled.
    pub fn note(&self) -> &str {
        &self.note
    }

    fn worked_out(&self, session: &Session, wanted: Wanted) -> Result<(Preview, String), String> {
        const TOO_FAR: &str = "that is too far away for Kerf to place a part";
        const GONE: &str = "the part is no longer in the project";
        let document = session.document();
        let units = document.units();
        let held = document.part(self.part).ok_or(GONE)?;
        let size = document.size_of(self.part).ok_or(GONE)?;
        let spine = spine(document, self.part).ok_or(GONE)?;
        let step = drag_step(units);

        // The placement the part has once it is `length` long: the same,
        // unless the bottom end is the one pulled.
        let placed = |length: Length| -> Option<Placement> {
            let mut placement = held.placement.clone();
            if self.end == End::Bottom {
                let direction = spine.square?;
                let shorter = spine.length.checked_sub(length)?;
                let along = if direction.positive {
                    shorter
                } else {
                    shorter.checked_neg()?
                };
                let moved = spine.origin.along(direction.axis).checked_add(along)?;
                placement.origin = spine.origin.with(direction.axis, moved);
            }
            Some(placement)
        };

        let mut snaps_held = Vec::new();
        let length = match wanted {
            Wanted::Exactly(length) => length,
            Wanted::AlongSpine(far_mm) => {
                let far = length_from_mm(far_mm).ok_or(TOO_FAR)?;
                let asked = match self.end {
                    End::Top => far,
                    End::Bottom => spine.length.checked_sub(far).ok_or(TOO_FAR)?,
                };
                let mut length = round_to(asked, step).max(step);
                if let Some(direction) = spine.square {
                    // The end that stays, and the face that is pulled, as
                    // world coordinates along the axis the length runs on.
                    let forward = |by: Length| {
                        if direction.positive {
                            Some(by)
                        } else {
                            by.checked_neg()
                        }
                    };
                    let origin = spine.origin.along(direction.axis);
                    let fixed = match self.end {
                        End::Top => origin,
                        End::Bottom => forward(spine.length)
                            .and_then(|by| origin.checked_add(by))
                            .ok_or(TOO_FAR)?,
                    };
                    let face_at = |length: Length| -> Option<Length> {
                        let out = forward(length)?;
                        match self.end {
                            End::Top => fixed.checked_add(out),
                            End::Bottom => fixed.checked_sub(out),
                        }
                    };
                    let trial = placed(length).and_then(|placement| {
                        extent(kerf_core::PartSize { length, ..size }, &placement)
                    });
                    if let Some((face, trial)) = face_at(length).zip(trial) {
                        let others = snaps::targets(document, &BTreeSet::from([self.part]));
                        if let Some((plane, snap)) =
                            snap_face(direction.axis, face, trial, &others, self.reach)
                        {
                            // How long the part is with its face on that
                            // plane.
                            let apart = match self.end {
                                End::Top => plane.checked_sub(fixed),
                                End::Bottom => fixed.checked_sub(plane),
                            };
                            let snapped = apart.and_then(forward);
                            if let Some(snapped) = snapped.filter(|snapped| *snapped >= step) {
                                length = snapped;
                                snaps_held.push(snap);
                            }
                        }
                    }
                }
                length
            }
        };

        let set_length = Command::SetLength {
            part: self.part,
            length,
        };
        let command = match self.end {
            End::Top => set_length,
            End::Bottom => Command::All(vec![
                set_length,
                Command::SetPlacement {
                    part: self.part,
                    placement: placed(length).ok_or(TOO_FAR)?,
                },
            ]),
        };
        let after = session
            .preview(&command)
            .map_err(|error| error.to_string())?;

        let shown = show(length, units).to_string();
        let snapped = snaps::sentence(document, &snaps_held);
        let note = format!("{}: length {shown}.{snapped}", held.name);
        let pulled = handles(&after, self.part)
            .into_iter()
            .find(|handle| handle.end == self.end)
            .map(|handle| handle.at_mm);
        let preview = Preview {
            change: Change {
                label: "Set length".to_owned(),
                command,
                select: BTreeSet::from([self.part]),
                revision: session.revision(),
                said: format!("{}: length {shown}.{snapped}", held.name),
            },
            document: after,
            selected: BTreeSet::from([self.part]),
            ghosted: BTreeSet::new(),
            marks: if snaps_held.is_empty() {
                Vec::new()
            } else {
                pulled.into_iter().collect()
            },
            plumb: None,
            label: pulled.map(|at| (at, shown)),
        };
        Ok((preview, note))
    }
}

/// What length a pull asks for.
#[derive(Debug, Clone, Copy)]
enum Wanted {
    /// The pointer is this far along the part's length from its origin, in
    /// millimetres.
    AlongSpine(f64),
    /// The user typed this length.
    Exactly(Length),
}
