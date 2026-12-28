// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Moving parts with the pointer.
//!
//! A drag that starts on a part moves it, and with it every other selected
//! part if the pressed part is one of them. The point of the part that the
//! pointer took hold of stays under the pointer:
//!
//! - **A plain drag moves level.** The pointer's ray meets the level plane
//!   through the point that was grabbed, and the part slides to there. Its
//!   height does not change.
//! - **A drag with Shift held moves straight up and down.** The ray meets
//!   the upright plane through that point that faces the camera, and only
//!   the height of where it meets counts.
//! - **When Shift goes down or comes up in the middle of a drag, the move
//!   made so far is kept** and the drag goes on from there the other way:
//!   slide a board over a bench, press Shift, and lift it onto the top. The
//!   part does not jump when the key changes.
//!
//! Each time the pointer moves, the move is worked out afresh from where
//! the drag began (`docs/adr/0009-placement.md`):
//!
//! 1. The move is rounded on each axis to the step a drag moves in.
//! 2. If the pressed part stands square, its box at that place is snapped
//!    with `kerf_geom::snap_move` against every shown square part and the
//!    ground. A snap is taken only along an axis the drag has moved the
//!    part along: a level drag never changes a height, and a lift never
//!    shifts a part sideways.
//! 3. Every part being moved moves by the same amount.
//!
//! A part at a free angle has no exact box, so it moves in steps and does
//! not snap.
//!
//! What is shown while the drag is under way is the project with the move
//! made ([`Preview`]), and letting go makes exactly that move as one step.

use std::collections::BTreeSet;

use kerf_core::units::{drag_step, round_to, show};
use kerf_core::{Axis, Command, Length, PartId, Point3, Units};
use kerf_geom::{extent, point_from_mm, point_mm, snap_move};
use kerf_render::Camera;

use super::Preview;
use super::sight::{Pointer, Sight, add, on_level, on_upright};
use super::snaps::{self, place_of};
use crate::session::{Change, Session};

/// What the hand can do next while a level move is under way.
pub const NEXT: &str = "Hold Shift to lift it, type a distance and press Enter to move it \
                        exactly, or press Esc to put it back.";

/// What the hand can do next while Shift is held and the move goes up and
/// down.
pub const NEXT_LIFTING: &str = "Let Shift go to slide it level, type a distance and press \
                                Enter to move it exactly, or press Esc to put it back.";

/// What the hand can do next while the Lift switch is on and the move goes
/// up and down.
pub const NEXT_LIFT_SWITCH: &str = "Turn Lift off to slide it level, type a distance and press \
                                    Enter to move it exactly, or press Esc to put it back.";

/// What Enter does once a distance has been typed.
pub const TYPED: &str = "Press Enter to move it exactly that far, or Esc to put it back.";

/// A move under way.
#[derive(Debug, Clone, PartialEq)]
pub struct Moving {
    /// The part the pointer took hold of. Its box is the one that snaps.
    pressed: PartId,
    /// Every part that moves, the pressed one among them.
    parts: BTreeSet<PartId>,
    /// The point of the pressed part the pointer took hold of.
    grab_mm: [f64; 3],
    /// Whether the drag is going up and down just now, and not level.
    upright: bool,
    /// The move that had been made when the drag last changed between
    /// level and upright.
    base_mm: [f64; 3],
    /// Where the pointer's ray met the present plane at that moment.
    anchor_mm: [f64; 3],
    /// The move the pointer asks for now, before it is rounded or snapped.
    asked_mm: [f64; 3],
    /// The axes the drag has moved the part along so far.
    driven: [bool; 3],
    /// How near counts for a snap.
    reach: Length,
    /// The pointer the preview was last worked out for.
    last: Option<Pointer>,
    preview: Option<Preview>,
    note: String,
}

impl Moving {
    /// Starts a move of `pressed`, taken hold of at `grab_mm`.
    ///
    /// # Errors
    ///
    /// The document's own words if one of the parts cannot be changed, as
    /// when its layer is locked.
    pub fn start(
        session: &Session,
        pressed: PartId,
        grab_mm: [f64; 3],
        pointer: Pointer,
        camera: &Camera,
        sight: &Sight<'_>,
    ) -> Result<Self, String> {
        // A part that is not selected is moved with its group, as a click
        // on it would select (ADR 0018).
        let parts = if session.selection().contains(&pressed) {
            session.selection().clone()
        } else {
            let group = session.group_of(pressed);
            if group.is_empty() {
                BTreeSet::from([pressed])
            } else {
                group
            }
        };
        if let Some(why) = parts.iter().find_map(|part| session.why_not_changed(*part)) {
            return Err(why);
        }
        let mut moving = Self {
            pressed,
            parts,
            grab_mm,
            upright: pointer.shift,
            base_mm: [0.0; 3],
            anchor_mm: grab_mm,
            asked_mm: [0.0; 3],
            driven: [false; 3],
            reach: sight.reach(camera, grab_mm),
            last: None,
            preview: None,
            note: String::new(),
        };
        moving.build(session);
        moving.point(pointer, camera, sight);
        Ok(moving)
    }

    /// Follows the pointer.
    pub fn point(&mut self, pointer: Pointer, camera: &Camera, sight: &Sight<'_>) {
        let Some(session) = sight.session else {
            return;
        };
        if self.last == Some(pointer) {
            return;
        }
        let Some(ray) = sight.ray(camera, pointer) else {
            return;
        };
        let meet = |upright: bool, through: [f64; 3]| {
            if upright {
                on_upright(&ray, through, camera)
            } else {
                on_level(&ray, through)
            }
        };
        if pointer.shift != self.upright {
            // The move so far is kept, and the drag goes on from here.
            self.base_mm = self.asked_mm;
            self.upright = pointer.shift;
            let through = add(self.grab_mm, self.base_mm);
            self.anchor_mm = meet(self.upright, through).unwrap_or(through);
        }
        let through = add(self.grab_mm, self.base_mm);
        // A ray that misses the plane leaves the part where it was last.
        let Some(met) = meet(self.upright, through) else {
            return;
        };
        let mut asked = self.base_mm;
        if self.upright {
            let rise = met[2] - self.anchor_mm[2];
            asked[2] += rise;
            // Shift pressed and let go with the pointer still is no lift.
            self.driven[2] |= rise != 0.0;
        } else {
            asked[0] += met[0] - self.anchor_mm[0];
            asked[1] += met[1] - self.anchor_mm[1];
            self.driven[0] = true;
            self.driven[1] = true;
        }
        self.asked_mm = asked;
        self.last = Some(pointer);
        self.build(session);
    }

    /// The move of exactly `distance` along the axis the drag has gone
    /// furthest along, the way it has gone, and nowhere along the others.
    /// Nothing is rounded and nothing snaps: the user has said how far.
    ///
    /// # Errors
    ///
    /// Why the parts cannot be moved that far, in words for the status
    /// line.
    pub fn typed(&self, session: &Session, distance: Length) -> Result<Preview, String> {
        let mut furthest = Axis::X;
        for axis in Axis::ALL {
            if self.asked_mm[place_of(axis)].abs() > self.asked_mm[place_of(furthest)].abs() {
                furthest = axis;
            }
        }
        let back = self.asked_mm[place_of(furthest)] < 0.0;
        let along = if back {
            distance
                .checked_neg()
                .ok_or("that is too far away for Kerf to place a part")?
        } else {
            distance
        };
        self.worked_out(session, Some(Point3::default().with(furthest, along)))
            .map(|(preview, _)| preview)
    }

    /// The project with the move made, to show, and the change to make.
    pub const fn preview(&self) -> Option<&Preview> {
        self.preview.as_ref()
    }

    /// Takes the preview, when the button comes up.
    pub const fn take(&mut self) -> Option<Preview> {
        self.preview.take()
    }

    /// What the status line says while the move is under way.
    pub fn note(&self) -> &str {
        &self.note
    }

    /// What the hand can do next, which depends on whether Shift is held.
    pub const fn next(&self) -> &'static str {
        if self.upright { NEXT_LIFTING } else { NEXT }
    }

    /// Works the preview out for the move the pointer asks for.
    fn build(&mut self, session: &Session) {
        match self.worked_out(session, None) {
            Ok((preview, note)) => {
                self.preview = Some(preview);
                self.note = note;
            }
            Err(why) => {
                self.preview = None;
                self.note = format!("Not moved: {why}.");
            }
        }
    }

    /// The preview and the note for the move the pointer asks for, rounded
    /// and snapped, or for `exactly` this move if one was typed.
    fn worked_out(
        &self,
        session: &Session,
        exactly: Option<Point3>,
    ) -> Result<(Preview, String), String> {
        const TOO_FAR: &str = "that is too far away for Kerf to place a part";
        let document = session.document();
        let units = document.units();
        let pressed_box = document
            .part(self.pressed)
            .zip(document.size_of(self.pressed))
            .and_then(|(part, size)| extent(size, &part.placement));

        let (by, snaps) = match exactly {
            Some(by) => (by, Vec::new()),
            None => {
                let step = drag_step(units);
                let asked = point_from_mm(self.asked_mm).ok_or(TOO_FAR)?;
                let mut by = Point3::default();
                for axis in Axis::ALL {
                    by = by.with(axis, round_to(asked.along(axis), step));
                }
                let mut snaps = Vec::new();
                if let Some(at) = pressed_box.and_then(|held| held.moved_by(by)) {
                    let others = snaps::targets(document, &self.parts);
                    let snapped = snap_move(at, &others, self.reach, true);
                    for snap in snapped.snaps {
                        if !self.driven[place_of(snap.axis)] {
                            continue;
                        }
                        let along = by
                            .along(snap.axis)
                            .checked_add(snapped.by.along(snap.axis))
                            .ok_or(TOO_FAR)?;
                        by = by.with(snap.axis, along);
                        snaps.push(snap);
                    }
                }
                (by, snaps)
            }
        };

        let commands = self
            .parts
            .iter()
            .map(|id| {
                let placement = document.part(*id)?.placement.moved_by(by)?;
                Some(Command::SetPlacement {
                    part: *id,
                    placement,
                })
            })
            .collect::<Option<Vec<_>>>()
            .ok_or(TOO_FAR)?;
        let command = Command::All(commands);
        let after = session
            .preview(&command)
            .map_err(|error| error.to_string())?;

        let what = match self.parts.len() {
            1 => document
                .part(self.pressed)
                .map_or_else(|| self.pressed.to_string(), |part| part.name.clone()),
            many => format!("{many} parts"),
        };
        let how_far = how_far(by, units);
        let snapped = snaps::sentence(document, &snaps);
        let note = format!("Moving {what}: {how_far}.{snapped}");
        let moved_box = pressed_box.and_then(|held| held.moved_by(by));
        let marks = moved_box.map_or_else(Vec::new, |at| snaps::marks(at, &snaps));
        // A part that has been lifted hangs in the air, and a picture alone
        // does not show how high: a plumb line from the middle of its
        // underside to the ground does, with the height written beside it.
        let lifted = moved_box.filter(|at| self.driven[2] && at.min.z.is_positive());
        let plumb = lifted.map(|at| {
            let (low, high) = (point_mm(at.min), point_mm(at.max));
            let under = [
                f64::midpoint(low[0], high[0]),
                f64::midpoint(low[1], high[1]),
                low[2],
            ];
            (under, [under[0], under[1], 0.0])
        });
        let label = lifted.zip(plumb).map(|(at, (under, foot))| {
            let half_way = [under[0], under[1], f64::midpoint(under[2], foot[2])];
            (
                half_way,
                format!("{} off the ground", show(at.min.z, units)),
            )
        });
        let preview = Preview {
            change: Change {
                label: format!("Move {what}"),
                command,
                select: self.parts.clone(),
                revision: session.revision(),
                said: format!("Moved {what}: {how_far}.{snapped}"),
            },
            document: after,
            selected: self.parts.clone(),
            ghosted: BTreeSet::new(),
            marks,
            plumb,
            label,
        };
        Ok((preview, note))
    }
}

/// How far a part has moved, in words: `3 1/2" along X, 2" back along Y,
/// 1" up`. A distance is never written with a minus sign: the words say
/// which way.
fn how_far(by: Point3, units: Units) -> String {
    let mut words = Vec::new();
    for (axis, forward, backward) in [
        (Axis::X, "along X", "back along X"),
        (Axis::Y, "along Y", "back along Y"),
        (Axis::Z, "up", "down"),
    ] {
        let along = by.along(axis);
        if along.is_positive() {
            words.push(format!("{} {forward}", show(along, units)));
        } else if let Some(back) = along.checked_neg().filter(|back| back.is_positive()) {
            words.push(format!("{} {backward}", show(back, units)));
        }
    }
    if words.is_empty() {
        "not moved yet".to_owned()
    } else {
        words.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A move is said in the project's units, axis by axis. A move against
    /// an axis is "back along" it and never a minus sign, and a move along
    /// Z is up or down. 25.4 mm is one inch.
    #[test]
    fn a_move_is_said_axis_by_axis_with_no_minus_sign() {
        let inch = Length::from_nm(Length::NM_PER_INCH);
        let units = Units::FractionalInches;
        assert_eq!(how_far(Point3::default(), units), "not moved yet");
        assert_eq!(
            how_far(Point3::default().with(Axis::X, inch), units),
            "1\" along X"
        );
        let back = inch.checked_neg().expect("an inch back");
        assert_eq!(
            how_far(Point3::new(inch, back, inch), units),
            "1\" along X, 1\" back along Y, 1\" up"
        );
        assert_eq!(
            how_far(Point3::new(back, inch, back), Units::Millimetres),
            "25.4 mm back along X, 25.4 mm along Y, 25.4 mm down"
        );
    }
}
