// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Turning the selected parts, and copying them.
//!
//! Each function here reads the document and gives back the one command
//! that makes the change, so that the session runs it as one step. The
//! arithmetic that needs a sine is `kerf-geom`'s; nothing here is a float.
//!
//! # Turning
//!
//! The selected parts turn together about a world axis, through one point:
//!
//! - **One part turns about its own middle** (`kerf_geom::middle`), which
//!   is a point of the part. A quarter turn about it is exact, so four
//!   quarter turns bring a part that stands square back to the nanometre.
//! - **Several parts turn about the middle of the box round them all.**
//!   Where that box is an odd number of nanometres across, its middle falls
//!   between two of them and the lower one is taken, so four quarter turns
//!   of such a group can leave it a nanometre from where it started. Sizes
//!   in whole steps of a drag are never odd.
//!
//! After a turn about X or Y the parts are lifted or lowered together so
//! that their lowest point is as high as it was. A board lying on the
//! ground and turned on edge stands on the ground, and is not left half
//! sunk in it. A turn about Z changes no height and needs none of this.
//!
//! A part at a free angle has no exact box. Its box is then the float one
//! of `kerf_geom::bounds_mm`, rounded to the nanometre.
//!
//! # Copying
//!
//! The copies keep the places the originals have among themselves. As a
//! group they start one [`gap`] beyond the originals along +Y, and while
//! any copy shares volume with any part of the project they move on along
//! +Y to one gap beyond the farthest part they meet: the same rule as for a
//! part added from the library (`place`).
//!
//! A joint between two copied parts is copied too, in the same step, with a
//! number of its own and the copies' part numbers: its kind, how its parts
//! meet and what was set are the original's. A joint to a part that is not
//! copied is not.

use std::collections::BTreeSet;

use kerf_core::{
    Angle, Axis, Command, Document, Joint, JointId, Length, Part, PartId, PartSize, Placement,
    Point3,
};
use kerf_geom::{Extent, bounds_mm, extent, middle, overlaps, point_from_mm, turned_about};

use super::SessionError;
use super::joints::copied_meeting;
use super::place::{gap, reach_of};

/// The box a part of `size` fills at `placement`: exact if it stands
/// square, and otherwise the float box round it, to the nanometre.
fn box_at(size: PartSize, placement: &Placement) -> Option<Extent> {
    if let Some(exact) = extent(size, placement) {
        return Some(exact);
    }
    let (lowest, highest) = bounds_mm(size, placement);
    Some(Extent {
        min: point_from_mm(lowest)?,
        max: point_from_mm(highest)?,
    })
}

/// The point half way between two, each coordinate rounded down.
fn half_way(low: Point3, high: Point3) -> Option<Point3> {
    let mut middle = low;
    for axis in Axis::ALL {
        let across = high.along(axis).checked_sub(low.along(axis))?;
        let half = Length::from_nm(across.nm().div_euclid(2));
        middle = middle.with(axis, low.along(axis).checked_add(half)?);
    }
    Some(middle)
}

/// The box round several boxes.
fn round_all(boxes: &[Extent]) -> Option<Extent> {
    let mut all = *boxes.first()?;
    for one in boxes {
        for axis in Axis::ALL {
            all.min = all
                .min
                .with(axis, all.min.along(axis).min(one.min.along(axis)));
            all.max = all
                .max
                .with(axis, all.max.along(axis).max(one.max.along(axis)));
        }
    }
    Some(all)
}

/// The parts with these numbers, each with its size.
fn held<'a>(
    document: &'a Document,
    parts: &[PartId],
) -> Result<Vec<(&'a Part, PartSize)>, SessionError> {
    parts
        .iter()
        .map(|id| {
            document
                .part(*id)
                .zip(document.size_of(*id))
                .ok_or(SessionError::NoSuchPart(*id))
        })
        .collect()
}

/// The command that turns `parts` together by `angle` about the world axis
/// `about`. The module documentation has the rule.
///
/// # Errors
///
/// [`SessionError::NoSuchPart`], [`SessionError::NothingSelected`] for no
/// parts, and [`SessionError::TooFar`] if a place does not fit in a length.
pub fn turned(
    document: &Document,
    parts: &[PartId],
    about: Axis,
    angle: Angle,
) -> Result<Command, SessionError> {
    let held = held(document, parts)?;
    let boxes = |placements: &[Placement]| -> Option<Vec<Extent>> {
        held.iter()
            .zip(placements)
            .map(|((_, size), placement)| box_at(*size, placement))
            .collect()
    };
    let before: Vec<Placement> = held
        .iter()
        .map(|(part, _)| part.placement.clone())
        .collect();
    let round_before = boxes(&before)
        .and_then(|boxes| round_all(&boxes))
        .ok_or(SessionError::NothingSelected)?;
    let pivot = match held.as_slice() {
        [(part, size)] => middle(*size, &part.placement),
        _ => half_way(round_before.min, round_before.max).ok_or(SessionError::TooFar)?,
    };

    let mut after = before
        .iter()
        .map(|placement| turned_about(placement, about, angle, pivot))
        .collect::<Option<Vec<_>>>()
        .ok_or(SessionError::TooFar)?;
    if about != Axis::Z {
        let round_after = boxes(&after)
            .and_then(|boxes| round_all(&boxes))
            .ok_or(SessionError::TooFar)?;
        let lift = round_before
            .min
            .z
            .checked_sub(round_after.min.z)
            .ok_or(SessionError::TooFar)?;
        let by = Point3::default().with(Axis::Z, lift);
        after = after
            .iter()
            .map(|placement| placement.moved_by(by))
            .collect::<Option<Vec<_>>>()
            .ok_or(SessionError::TooFar)?;
    }
    Ok(Command::All(
        held.iter()
            .zip(after)
            .map(|((part, _), placement)| Command::SetPlacement {
                part: part.id,
                placement,
            })
            .collect(),
    ))
}

/// The command that adds a copy of each of `parts`, and of every joint
/// between two of them, and the numbers of the part copies. The module
/// documentation has the rule for where they go.
///
/// # Errors
///
/// [`SessionError::NoSuchPart`], [`SessionError::NothingSelected`] for no
/// parts, [`SessionError::NoBox`] for a part whose sizes make no box,
/// [`SessionError::TooFar`] if a place or a number does not fit, and
/// [`SessionError::NoRoom`] if no free place was found, which cannot
/// happen: each step clears one part more for good.
pub fn copies(
    document: &Document,
    parts: &[PartId],
) -> Result<(Command, BTreeSet<PartId>), SessionError> {
    let originals: Vec<&Part> = held(document, parts)?
        .into_iter()
        .map(|(part, _)| part)
        .collect();
    let boxes = originals
        .iter()
        .map(|part| reach_of(document, part))
        .collect::<Option<Vec<_>>>()
        .ok_or(SessionError::NoBox)?;
    let group = round_all(&boxes).ok_or(SessionError::NothingSelected)?;
    let others: Vec<Extent> = document
        .parts()
        .iter()
        .filter_map(|part| reach_of(document, part))
        .collect();
    let gap = gap(document.units());
    let beyond = |side: Length| -> Result<Length, SessionError> {
        side.checked_add(gap)
            .and_then(|to| to.checked_sub(group.min.y))
            .ok_or(SessionError::TooFar)
    };

    // Each pass moves the group beyond every part a copy meets, and it only
    // ever moves along +Y, so a part once cleared stays cleared: one pass
    // more than there are parts is enough.
    let mut along = beyond(group.max.y)?;
    let mut shift = None;
    for _ in 0..=others.len() {
        let by = Point3::default().with(Axis::Y, along);
        let moved = boxes
            .iter()
            .map(|original| original.moved_by(by))
            .collect::<Option<Vec<_>>>()
            .ok_or(SessionError::TooFar)?;
        let farthest = others
            .iter()
            .filter(|other| moved.iter().any(|copy| overlaps(*copy, **other)))
            .map(|other| other.max.y)
            .max();
        match farthest {
            Some(farthest) => along = beyond(farthest)?,
            None => {
                shift = Some(by);
                break;
            }
        }
    }
    let shift = shift.ok_or(SessionError::NoRoom)?;

    let first = document.next_part_id().get();
    let mut numbers = BTreeSet::new();
    let mut pairs = Vec::with_capacity(originals.len());
    let mut commands = Vec::with_capacity(originals.len());
    for (place, original) in originals.iter().enumerate() {
        let number = u64::try_from(place)
            .ok()
            .and_then(|place| first.checked_add(place))
            .map(PartId::new)
            .ok_or(SessionError::TooFar)?;
        let mut copy = (*original).clone();
        copy.id = number;
        copy.placement = original
            .placement
            .moved_by(shift)
            .ok_or(SessionError::TooFar)?;
        numbers.insert(number);
        pairs.push((original.id, number));
        commands.push(Command::AddPart {
            part: copy,
            at: document.parts().len() + place,
        });
    }

    // Every joint whose two parts are both copied is copied with them, with
    // a number of its own and the copies' numbers. A joint to a part that
    // is not copied stays with the original.
    let copy_of = |part: PartId| {
        pairs
            .iter()
            .find(|(original, _)| *original == part)
            .map(|(_, copy)| *copy)
    };
    let first_joint = document.next_joint_id().get();
    let mut joined = 0_u64;
    for joint in document.joints() {
        let Some(meeting) = copied_meeting(&joint.meeting, copy_of) else {
            continue;
        };
        let id = first_joint
            .checked_add(joined)
            .map(JointId::new)
            .ok_or(SessionError::TooFar)?;
        let at =
            document.joints().len() + usize::try_from(joined).map_err(|_| SessionError::TooFar)?;
        commands.push(Command::AddJoint {
            joint: Joint {
                id,
                meeting,
                ..joint.clone()
            },
            at,
        });
        joined += 1;
    }
    Ok((Command::All(commands), numbers))
}
