// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A joint laid out for a picture: how far each of its parts and each of
//! its accessories is moved, and the box to frame the picture on.
//!
//! The window's chooser and `kerf-cli`'s `joint-library` and `joint-shot`
//! all draw a joint this way, so the rule is here, once, in whole
//! nanometres; they mesh, colour and draw what it lays out.
//!
//! - Each step of the joint's way apart moves its part past the step's
//!   travel by the distance asked ([`Pull`]), in the step's own direction
//!   in the world.
//! - An accessory rides with the part it sits in, as it does when the
//!   joint is taken apart. One that locks the joint is moved further, half
//!   its travel out along its own way, so that it is seen both as a piece
//!   of its own and where it goes. Together, nothing moves.
//! - A locking accessory whose solid, as the joint stands together, lies
//!   wholly inside the other part's stored box (a wedge driven into a
//!   flared mortise beside the tenon it belongs to) comes out before the
//!   parts move, from the place it is driven in: it is drawn with that
//!   other part, moved by what the other part is moved, and half its travel
//!   out along its own way. It still sits in its own part ([`Carried`]'s
//!   `within`), whose frame its solid is read in; only how far it is moved
//!   changes. One that stands even partly outside the other part, as a
//!   tusk proud of the post's far face, rides with its own.
//! - The frame is on the joint, not on the whole of two long parts: the
//!   box round everything drawn, cut down along each axis to the box where
//!   the two parts meet as they stand together grown by `reach` each way.
//!   `reach` is the larger of that box's middle side and the thicker
//!   part's thickness, plus how far the further part was pulled (the sum
//!   of its moves along the three axes).
//! - Together, nothing is pulled, and that box grown by a thickness is too
//!   near to see a joint by: a corner of two thin boards fills the picture
//!   with one face. The frame is then cut down to the joint's mark
//!   (`Worked::at`) grown by twice the largest width or thickness of either
//!   part, as `joint-shot` framed every picture before this rule was
//!   shared.
//!
//! Every sum is checked: a pull too far for 64 bits of nanometres is
//! [`NotLaid::TooFar`], never a saturated length or a panic.

use std::fmt;

use kerf_core::{Axis, Document, JointId, Length, PartId, Point3};
use kerf_geom::{Extent, Stance};

use crate::{Derived, JointState, Says};

/// How far a joint's parts are pulled for a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pull {
    /// As they stand joined.
    Together,
    /// Each part past its step's travel by this much.
    By(Length),
    /// Each part past its step's travel by half the largest width or
    /// thickness of either part: enough to see between them.
    ToSee,
}

/// Where one accessory of a joint is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carried {
    /// The part it sits in: 0 or 1, by its place in the joint's meeting.
    pub within: usize,
    /// How far it is moved from where it stands in that part, in the world.
    pub by: Point3,
}

/// A joint laid out for a picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Laid {
    /// How far each of the joint's two parts is moved, in the world, in the
    /// order of the joint's meeting.
    pub parts: [Point3; 2],
    /// For each accessory of the joint's result, in order: the part it sits
    /// in (0 or 1) and how far it is moved, in the world. It rides with its
    /// part, and one that locks the joint is moved further, out along its own
    /// way. One with no solid is here too, and adds nothing to the frame.
    pub accessories: Vec<Carried>,
    /// The box to frame the picture on.
    pub frame: Extent,
    /// How far past each step's travel the parts were pulled: `None`
    /// together.
    pub past: Option<Length>,
}

/// Why a joint could not be laid out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotLaid {
    /// The document holds no joint of that number.
    NoJoint,
    /// `derived` has nothing for the joint: it was worked out from another
    /// document.
    NotWorkedOut,
    /// The joint does not fit, for this reason; `None` where it is said to
    /// fit and has no result.
    DoesNotFit(Option<Says>),
    /// A part of the joint has no shape in `derived`, or stands at a free
    /// angle, so that it has no box.
    NoShape,
    /// The joint's result puts an accessory in, or moves, a part other than
    /// its two. `derive` refuses such a result, so a `Derived` it made has
    /// none.
    ThirdPart,
    /// The distance asked is less than nothing.
    Backwards,
    /// A length would not fit in 64 bits of nanometres.
    TooFar,
}

impl fmt::Display for NotLaid {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NoJoint => "the joint is not in the document",
            Self::NotWorkedOut => "the joint is not worked out",
            Self::DoesNotFit(_) => "the joint does not fit",
            Self::NoShape => "the parts have no shape",
            Self::ThirdPart => "an accessory sits in a third part",
            Self::Backwards => "the parts would be pulled into each other",
            Self::TooFar => "the parts would be pulled too far",
        })
    }
}

impl std::error::Error for NotLaid {}

/// Lays out `joint` of `document`, worked out in `derived`, pulled as
/// `pull` says (this module's notes give the rule).
///
/// # Errors
///
/// [`NotLaid`]: the joint is not there or not worked out, does not fit,
/// a part has no box, or a length would not fit.
pub fn pulled_apart(
    document: &Document,
    derived: &Derived,
    joint: JointId,
    pull: Pull,
) -> Result<Laid, NotLaid> {
    if matches!(pull, Pull::By(by) if by < Length::ZERO) {
        return Err(NotLaid::Backwards);
    }
    let stored = document.joint(joint).ok_or(NotLaid::NoJoint)?;
    let worked = derived.joints.get(&joint).ok_or(NotLaid::NotWorkedOut)?;
    let result = match (&worked.state, &worked.result) {
        (JointState::Fits, Some(result)) => result,
        (JointState::Fits, None) => return Err(NotLaid::DoesNotFit(None)),
        (JointState::DoesNotFit(why), _) => return Err(NotLaid::DoesNotFit(Some(why.clone()))),
    };
    let parts = stored.meeting.parts();
    let stances = parts.map(|part| {
        document
            .part(part)
            .and_then(|part| Stance::of(&part.placement))
    });
    let [Some(first), Some(second)] = stances else {
        return Err(NotLaid::NoShape);
    };
    let stances = [first, second];
    let boxes = [0, 1].map(|place| own_box(derived, parts[place], stances[place]));
    let [Some(first), Some(second)] = boxes else {
        return Err(NotLaid::NoShape);
    };
    let boxes = [first, second];

    let past = match pull {
        Pull::Together => None,
        Pull::By(by) => Some(by),
        Pull::ToSee => Some(Length::from_nm(across(document, parts) / 2)),
    };

    // Each step moves its part past its travel, in the world.
    let mut moved = [Point3::default(); 2];
    if let Some(past) = past {
        for step in &result.steps {
            let (Some(stance), Some(at)) = (stances.get(step.moves), moved.get_mut(step.moves))
            else {
                return Err(NotLaid::ThirdPart);
            };
            let far = step
                .travel
                .nm()
                .checked_add(past.nm())
                .ok_or(NotLaid::TooFar)?;
            *at = at
                .checked_add(toward(stance.direction(step.along), far)?)
                .ok_or(NotLaid::TooFar)?;
        }
    }

    // Everything drawn, where it is drawn.
    let mut drawn = boxes[0]
        .moved_by(moved[0])
        .ok_or(NotLaid::TooFar)?
        .hull(boxes[1].moved_by(moved[1]).ok_or(NotLaid::TooFar)?);
    // Each part's stored box in the world, for the accessories driven into
    // the other part.
    let stored = parts.map(|part| {
        document
            .part(part)
            .zip(document.size_of(part))
            .and_then(|(found, size)| kerf_geom::extent(size, &found.placement))
    });
    let mut accessories = Vec::with_capacity(result.accessories.len());
    for accessory in &result.accessories {
        let within = accessory.within;
        let (Some(by), Some(stance)) = (moved.get(within), stances.get(within)) else {
            return Err(NotLaid::ThirdPart);
        };
        let there = accessory
            .solid
            .as_ref()
            .and_then(kerf_geom::Solid::bounds)
            .and_then(|own| stance.extent(own));
        let mut by = *by;
        if past.is_some() && accessory.locks {
            // `within` is 0 or 1 here: `moved` has two places.
            let other = 1 - within;
            let driven = there
                .zip(stored[other])
                .is_some_and(|(at, other_box)| inside(at, other_box));
            if driven {
                by = moved[other];
            }
            let way = stance.direction(accessory.out);
            by = by
                .checked_add(toward(way, accessory.travel.nm() / 2)?)
                .ok_or(NotLaid::TooFar)?;
        }
        if let Some(there) = there {
            drawn = drawn.hull(there.moved_by(by).ok_or(NotLaid::TooFar)?);
        }
        accessories.push(Carried { within, by });
    }

    // Cut down to the joint.
    let meet = meeting_box(boxes[0], boxes[1]);
    let mut sides = [0_i64; 3];
    for (side, axis) in sides.iter_mut().zip(Axis::ALL) {
        *side = meet
            .max
            .along(axis)
            .nm()
            .checked_sub(meet.min.along(axis).nm())
            .ok_or(NotLaid::TooFar)?;
    }
    sides.sort_unstable();
    let thickest = parts
        .iter()
        .filter_map(|part| document.size_of(*part))
        .map(|size| size.thickness.nm())
        .max()
        .unwrap_or(0);
    let mut pulled = 0_i64;
    for by in moved {
        let mut far = 0_i64;
        for axis in Axis::ALL {
            far = by
                .along(axis)
                .nm()
                .checked_abs()
                .and_then(|along| far.checked_add(along))
                .ok_or(NotLaid::TooFar)?;
        }
        pulled = pulled.max(far);
    }
    let (meet, reach) = if past.is_some() {
        let reach = sides[1]
            .max(thickest)
            .checked_add(pulled)
            .ok_or(NotLaid::TooFar)?;
        (meet, reach)
    } else {
        // Together: on the joint's mark (this module's notes say why).
        let reach = across(document, parts)
            .checked_mul(2)
            .ok_or(NotLaid::TooFar)?;
        (
            Extent {
                min: worked.at,
                max: worked.at,
            },
            reach,
        )
    };
    let mut frame = drawn;
    for axis in Axis::ALL {
        let from = meet
            .min
            .along(axis)
            .nm()
            .checked_sub(reach)
            .ok_or(NotLaid::TooFar)?;
        let to = meet
            .max
            .along(axis)
            .nm()
            .checked_add(reach)
            .ok_or(NotLaid::TooFar)?;
        let low = drawn.min.along(axis).nm().max(from);
        let high = drawn.max.along(axis).nm().min(to);
        frame.min = frame.min.with(axis, Length::from_nm(low.min(high)));
        frame.max = frame.max.with(axis, Length::from_nm(high.max(low)));
    }
    Ok(Laid {
        parts: moved,
        accessories,
        frame,
        past,
    })
}

/// The box of `part`'s finished solid in the world, standing as `stance`
/// says.
fn own_box(derived: &Derived, part: PartId, stance: Stance) -> Option<Extent> {
    stance.extent(derived.parts.get(&part)?.solid.bounds()?)
}

/// Whether `inner` lies wholly within `outer`, faces allowed to meet.
fn inside(inner: Extent, outer: Extent) -> bool {
    Axis::ALL.into_iter().all(|axis| {
        outer.min.along(axis) <= inner.min.along(axis)
            && inner.max.along(axis) <= outer.max.along(axis)
    })
}

/// The largest width or thickness of either part, in nanometres.
fn across(document: &Document, parts: [PartId; 2]) -> i64 {
    parts
        .iter()
        .filter_map(|part| document.size_of(*part))
        .map(|size| size.width.nm().max(size.thickness.nm()))
        .max()
        .unwrap_or(0)
}

/// `far` nanometres along `way`, as a move.
fn toward(way: kerf_core::Direction, far: i64) -> Result<Point3, NotLaid> {
    let far = if way.positive {
        far
    } else {
        far.checked_neg().ok_or(NotLaid::TooFar)?
    };
    Ok(Point3::default().with(way.axis, Length::from_nm(far)))
}

/// The box where two parts meet as they stand together: per axis, from
/// the larger of their low sides to the smaller of their high ones, the
/// two swapped where they do not overlap. Where the two only touch, or
/// stand a little apart, it is the box between them, flat or thin on that
/// side.
fn meeting_box(one: Extent, other: Extent) -> Extent {
    let mut found = one;
    for axis in Axis::ALL {
        let low = one.min.along(axis).max(other.min.along(axis));
        let high = one.max.along(axis).min(other.max.along(axis));
        found.min = found.min.with(axis, low.min(high));
        found.max = found.max.with(axis, high.max(low));
    }
    found
}
