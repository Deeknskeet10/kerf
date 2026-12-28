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

use std::collections::{BTreeMap, BTreeSet};

use kerf_core::{
    Angle, Axis, Command, Document, GroupId, Joint, JointId, Length, Part, PartId, PartSize,
    Placement, Point3,
};
use kerf_geom::{
    Extent, bounds_mm, extent, length_from_mm, middle, mirrored_placement, overlaps, point_from_mm,
    turned_about,
};
use kerf_joints::Registry;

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

    let mut numbers = Numbers::of(document);
    let mut commands = Vec::with_capacity(originals.len());
    let copies = copy_set(
        &originals,
        &mut numbers,
        |original| {
            original
                .placement
                .moved_by(shift)
                .ok_or(SessionError::TooFar)
        },
        Joint::clone,
        document,
        &mut commands,
    )?;
    Ok((Command::All(commands), copies.into_iter().collect()))
}

/// The numbers the next copies take, and where in the document's lists
/// they go: each set of copies takes the next ones, so that several sets
/// can be made in one step.
#[derive(Debug, Clone)]
pub struct Numbers {
    part: u64,
    joint: u64,
    /// The group numbers taken: those the document's parts carry, and
    /// those already handed out to copies in this step.
    groups: BTreeSet<u64>,
    parts_at: usize,
    joints_at: usize,
}

impl Numbers {
    /// The first free numbers of `document`.
    pub fn of(document: &Document) -> Self {
        Self {
            part: document.next_part_id().get(),
            joint: document.next_joint_id().get(),
            groups: document
                .parts()
                .iter()
                .filter_map(|part| part.group.map(GroupId::get))
                .collect(),
            parts_at: document.parts().len(),
            joints_at: document.joints().len(),
        }
    }

    /// The lowest group number not taken, which is then taken. A number
    /// is searched for rather than counted on from the highest, which may
    /// be the last there is, or have numbers in use above it.
    fn next_group(&mut self) -> Result<GroupId, SessionError> {
        let mut free = 1_u64;
        for &number in &self.groups {
            if number == free {
                free = free.checked_add(1).ok_or(SessionError::TooFar)?;
            } else if number > free {
                break;
            }
        }
        self.groups.insert(free);
        Ok(GroupId::new(free))
    }
}

/// One set of copies of `originals`, added to `commands`, and the copies'
/// numbers in the originals' order.
///
/// - Each copy is its original but for its number, its place, which
///   `place` gives, and its group.
/// - **Copies of grouped parts are grouped among themselves** (ADR 0018):
///   the copies of the selected members of one group share one new group
///   number if there are two or more of them, and a lone copy has none. A
///   copy is never in its original's group.
/// - Every joint whose two parts are both copied is copied with them, as
///   `carry` gives it (as it is, or mirrored), with a number of its own and
///   the copies' numbers. A joint to a part that is not copied is not.
///
/// # Errors
///
/// What `place` refuses, and [`SessionError::TooFar`] when the numbers run
/// out.
pub fn copy_set(
    originals: &[&Part],
    numbers: &mut Numbers,
    place: impl Fn(&Part) -> Result<Placement, SessionError>,
    carry: impl Fn(&Joint) -> Joint,
    document: &Document,
    commands: &mut Vec<Command>,
) -> Result<Vec<PartId>, SessionError> {
    // A new number for each group that has two copies or more.
    let mut members: BTreeMap<GroupId, usize> = BTreeMap::new();
    for original in originals {
        if let Some(group) = original.group {
            *members.entry(group).or_default() += 1;
        }
    }
    let mut regrouped: BTreeMap<GroupId, GroupId> = BTreeMap::new();
    for (group, count) in members {
        if count >= 2 {
            regrouped.insert(group, numbers.next_group()?);
        }
    }

    let mut pairs = Vec::with_capacity(originals.len());
    for original in originals {
        let number = PartId::new(numbers.part);
        numbers.part = numbers.part.checked_add(1).ok_or(SessionError::TooFar)?;
        let mut copy = (*original).clone();
        copy.id = number;
        copy.placement = place(original)?;
        copy.group = original
            .group
            .and_then(|group| regrouped.get(&group).copied());
        pairs.push((original.id, number));
        commands.push(Command::AddPart {
            part: copy,
            at: numbers.parts_at,
        });
        numbers.parts_at += 1;
    }

    let copy_of = |part: PartId| {
        pairs
            .iter()
            .find(|(original, _)| *original == part)
            .map(|(_, copy)| *copy)
    };
    for joint in document.joints() {
        if copied_meeting(&joint.meeting, copy_of).is_none() {
            continue;
        }
        let carried = carry(joint);
        let Some(meeting) = copied_meeting(&carried.meeting, copy_of) else {
            continue;
        };
        let id = JointId::new(numbers.joint);
        numbers.joint = numbers.joint.checked_add(1).ok_or(SessionError::TooFar)?;
        commands.push(Command::AddJoint {
            joint: Joint {
                id,
                meeting,
                ..carried
            },
            at: numbers.joints_at,
        });
        numbers.joints_at += 1;
    }
    Ok(pairs.into_iter().map(|(_, copy)| copy).collect())
}

// ----- Mirror and array ------------------------------------------------------

/// The highest point of a part along `axis`: exact for a part that stands
/// square. For one at a free angle the float box's top, to the nearest
/// nanometre, and one nanometre more, so that it is never below the true
/// top and a mirrored copy never overlaps its original.
fn top_along(size: PartSize, placement: &Placement, axis: Axis) -> Option<Length> {
    if let Some(exact) = extent(size, placement) {
        return Some(exact.max.along(axis));
    }
    let (_, highest) = bounds_mm(size, placement);
    let index = match axis {
        Axis::X => 0,
        Axis::Y => 1,
        Axis::Z => 2,
    };
    length_from_mm(highest[index])?.checked_add(Length::from_nm(1))
}

/// The command that makes mirrored copies of `parts` in a plane square to
/// `across`, standing against them on its high side (ADR 0017), and the
/// copies' numbers.
///
/// The plane is at the highest point of the parts along `across`, so the
/// copies touch the originals and do not overlap them. Each copy stands
/// where [`kerf_geom::mirrored_placement`] puts it; each joint between two
/// of the parts is copied through [`kerf_joints::mirrored`]. Grouped parts'
/// copies are grouped among themselves ([`copy_set`]).
///
/// # Errors
///
/// [`SessionError::NoSuchPart`], [`SessionError::NothingSelected`] for no
/// parts, [`SessionError::NoBox`], and [`SessionError::TooFar`] for a copy
/// beyond the document's reach.
pub fn mirrored(
    document: &Document,
    registry: &Registry,
    parts: &[PartId],
    across: Axis,
) -> Result<(Command, Vec<PartId>), SessionError> {
    let held = held(document, parts)?;
    let mut at: Option<Length> = None;
    for (part, size) in &held {
        let top = top_along(*size, &part.placement, across).ok_or(SessionError::NoBox)?;
        at = Some(at.map_or(top, |at| at.max(top)));
    }
    let at = at.ok_or(SessionError::NothingSelected)?;
    let originals: Vec<&Part> = held.iter().map(|(part, _)| *part).collect();
    let mut numbers = Numbers::of(document);
    let mut commands = Vec::new();
    let copies = copy_set(
        &originals,
        &mut numbers,
        |original| {
            let length = document
                .size_of(original.id)
                .ok_or(SessionError::NoBox)?
                .length;
            mirrored_placement(&original.placement, length, across, at).ok_or(SessionError::TooFar)
        },
        |joint| kerf_joints::mirrored(registry, document, joint),
        document,
        &mut commands,
    )?;
    Ok((Command::All(commands), copies))
}

/// The fewest copies an array makes.
pub const LEAST_COPIES: u32 = 1;
/// The most copies an array makes in one step.
pub const MOST_COPIES: u32 = 200;

/// How far `parts` reach along `axis`, end to end: the distance that makes
/// an array's copies touch.
///
/// # Errors
///
/// [`SessionError::NoSuchPart`], [`SessionError::NothingSelected`], and
/// [`SessionError::NoBox`].
pub fn reach_along(
    document: &Document,
    parts: &[PartId],
    axis: Axis,
) -> Result<Length, SessionError> {
    let boxes = held(document, parts)?
        .into_iter()
        .map(|(part, size)| box_at(size, &part.placement))
        .collect::<Option<Vec<_>>>()
        .ok_or(SessionError::NoBox)?;
    let all = round_all(&boxes).ok_or(SessionError::NothingSelected)?;
    all.max
        .along(axis)
        .checked_sub(all.min.along(axis))
        .ok_or(SessionError::TooFar)
}

/// The command that makes `count` copies of `parts` in a row along
/// `along`, each `step` beyond the one before, from a point of one to the
/// same point of the next, and the copies' numbers. Each copy is a set of
/// its own: the joints among the parts are copied with each, and each
/// set's grouped parts are grouped among themselves.
///
/// # Errors
///
/// [`SessionError::CopiesOutOfRange`] for fewer than [`LEAST_COPIES`] or
/// more than [`MOST_COPIES`], [`SessionError::NoDistance`] for a step of
/// nothing, [`SessionError::TooFar`] for a copy out of reach, and what
/// [`copy_set`] refuses.
pub fn arrayed(
    document: &Document,
    parts: &[PartId],
    count: u32,
    step: Length,
    along: Axis,
) -> Result<(Command, Vec<PartId>), SessionError> {
    if !(LEAST_COPIES..=MOST_COPIES).contains(&count) {
        return Err(SessionError::CopiesOutOfRange {
            asked: count,
            least: LEAST_COPIES,
            most: MOST_COPIES,
        });
    }
    if step == Length::ZERO {
        return Err(SessionError::NoDistance);
    }
    let held = held(document, parts)?;
    if held.is_empty() {
        return Err(SessionError::NothingSelected);
    }
    let originals: Vec<&Part> = held.iter().map(|(part, _)| *part).collect();
    let mut numbers = Numbers::of(document);
    let mut commands = Vec::new();
    let mut copies = Vec::new();
    let mut shift = Length::ZERO;
    for _ in 0..count {
        shift = shift.checked_add(step).ok_or(SessionError::TooFar)?;
        let by = Point3::default().with(along, shift);
        copies.extend(copy_set(
            &originals,
            &mut numbers,
            |original| original.placement.moved_by(by).ok_or(SessionError::TooFar),
            Joint::clone,
            document,
            &mut commands,
        )?);
    }
    Ok((Command::All(commands), copies))
}
