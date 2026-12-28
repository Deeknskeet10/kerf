// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Finished parts that share space (`docs/adr/0013-what-a-joint-does-to-a-part.md`).
//!
//! Two tenons that meet inside a leg, or two parts standing in one place
//! with no joint between them. A part's accessories are taken with it
//! (`docs/adr/0020-what-a-joint-brings-with-it.md`): a dowel that runs into
//! a third part, or into another joint's dowel, is a clash as two tenons
//! are, and is said as the part it sits in.
//!
//! The pairs are narrowed down exactly, on the world boxes of the blanks
//! and the accessories; the space a pair shares is then measured with the
//! kernel, except for two plain boxes, which need none. A joint's own
//! sizes never depend on this.

use std::collections::BTreeMap;

use kerf_core::{Axis, Document, PartId};
use kerf_geom::{Extent, Solid, Stance, Volume, measure, overlaps};

use crate::boxes::{face, shared, step, volume, with_face};
use crate::{Derived, Says, Shaped, says};

/// Two finished parts that share space.
#[derive(Debug, Clone, PartialEq)]
pub struct Clash {
    /// The two parts, the lower number first.
    pub parts: [PartId; 2],
    /// A third part that both are joined to, where the space they share
    /// lies inside its stored box: the leg two tenons meet in.
    pub inside: Option<PartId>,
    /// How much space they share.
    pub volume: Volume,
}

impl Clash {
    /// What to tell the user: "Front apron and Side apron run into each
    /// other inside Leg 1."
    #[must_use]
    pub fn says(&self) -> Says {
        let [one, other] = self.parts;
        match self.inside {
            Some(inside) => says![
                one,
                " and ",
                other,
                " run into each other inside ",
                inside,
                "."
            ],
            None => says![one, " and ", other, " run into each other."],
        }
    }
}

/// Every clash of a project, and what could not be looked at.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Clashes {
    /// The pairs of parts that share space, in the order of their numbers.
    pub found: Vec<Clash>,
    /// How many parts were left out because they stand at a free angle.
    pub left_out: usize,
    /// Pairs whose shared space the kernel could not measure, with its
    /// reason. They may or may not clash.
    pub unmeasured: Vec<([PartId; 2], String)>,
}

/// One part, ready to be held against the others.
struct Standing<'a> {
    id: PartId,
    stance: Stance,
    shaped: &'a Shaped,
    /// The solids of the accessories that sit in it, in its own frame.
    accessories: Vec<Solid>,
    /// The box in the world of the blank and of every accessory in it.
    world: Extent,
    /// The stored box in the world.
    stored: Extent,
}

/// The blank's box in the part's own frame: the stored box grown at each
/// face that grows.
fn blank_box(stored: Extent, shaped: &Shaped) -> Extent {
    let mut found = stored;
    for (grows, by) in &shaped.growth {
        let outward = grows.outward();
        found = with_face(found, outward, step(face(found, outward), *by, outward));
    }
    found
}

/// The finished parts of `derived` that share space.
#[must_use]
pub fn clashes(document: &Document, derived: &Derived) -> Clashes {
    let mut result = Clashes::default();
    let mut standing = Vec::new();
    let mut carried: BTreeMap<PartId, Vec<Solid>> = BTreeMap::new();
    for fitted in derived.accessories(document) {
        if let Some(solid) = &fitted.accessory.solid {
            carried.entry(fitted.part).or_default().push(solid.clone());
        }
    }
    for part in document.parts() {
        let (Some(shaped), Some(size)) = (derived.parts.get(&part.id), document.size_of(part.id))
        else {
            continue;
        };
        let Some(stance) = Stance::of(&part.placement) else {
            result.left_out += 1;
            continue;
        };
        let Ok(stored) = kerf_geom::part_blank(size) else {
            continue;
        };
        let own = Extent {
            min: stored.min(),
            max: stored.max(),
        };
        let (Some(mut world), Some(stored)) =
            (stance.extent(blank_box(own, shaped)), stance.extent(own))
        else {
            continue;
        };
        let accessories = carried.remove(&part.id).unwrap_or_default();
        for bounds in accessories.iter().filter_map(Solid::bounds) {
            if let Some(there) = stance.extent(bounds) {
                world = hull(world, there);
            }
        }
        standing.push(Standing {
            id: part.id,
            stance,
            shaped,
            accessories,
            world,
            stored,
        });
    }
    // Sorted along X, a part can only run into the parts after it that
    // start before it ends.
    standing.sort_by_key(|part| (part.world.min.x, part.id));
    for (place, one) in standing.iter().enumerate() {
        for other in &standing[place + 1..] {
            if other.world.min.x >= one.world.max.x {
                break;
            }
            if !overlaps(one.world, other.world) {
                continue;
            }
            let (first, second) = if one.id < other.id {
                (one, other)
            } else {
                (other, one)
            };
            let pair = [first.id, second.id];
            match shared_volume(first, second) {
                Ok(Some(volume)) => result.found.push(Clash {
                    parts: pair,
                    inside: inside(document, &standing, first, second),
                    volume,
                }),
                Ok(None) => {}
                Err(why) => result.unmeasured.push((pair, why)),
            }
        }
    }
    result.found.sort_by_key(|clash| clash.parts);
    result.unmeasured.sort_by_key(|(pair, _)| *pair);
    result
}

/// The space two parts share, if it is more than nothing.
fn shared_volume(one: &Standing<'_>, other: &Standing<'_>) -> Result<Option<Volume>, String> {
    let plain = |part: &Standing<'_>| {
        matches!(part.shaped.solid, Solid::Cuboid(_)) && part.accessories.is_empty()
    };
    if plain(one) && plain(other) {
        // Two plain boxes: the space they share is the box their boxes
        // share, exactly.
        return Ok(shared(one.world, other.world).map(|both| Volume::from_nm3(volume(both))));
    }
    let placed = |part: &Standing<'_>| {
        let own = if part.accessories.is_empty() {
            part.shaped.solid.clone()
        } else {
            let mut all = vec![part.shaped.solid.clone()];
            all.extend(part.accessories.iter().cloned());
            Solid::Union(all)
        };
        own.moved(part.stance.facing, part.stance.origin)
            .map_err(|error| error.to_string())
    };
    let both = Solid::Intersection(vec![placed(one)?, placed(other)?]);
    let measured = measure(&both).map_err(|error| error.to_string())?;
    Ok(measured.volume.is_something().then_some(measured.volume))
}

/// A third part that both are joined to, whose stored box holds all the
/// space their blanks share.
fn inside(
    document: &Document,
    standing: &[Standing<'_>],
    one: &Standing<'_>,
    other: &Standing<'_>,
) -> Option<PartId> {
    let both = shared(one.world, other.world)?;
    document
        .joints_of(one.id)
        .flat_map(|joint| joint.meeting.parts())
        .filter(|third| *third != one.id && *third != other.id)
        .filter(|third| document.joint_between(other.id, *third).is_some())
        .find(|third| {
            standing
                .iter()
                .find(|part| part.id == *third)
                .is_some_and(|part| holds(part.stored, both))
        })
}

/// The box round two boxes.
fn hull(one: Extent, other: Extent) -> Extent {
    let mut found = one;
    for axis in Axis::ALL {
        found.min = found
            .min
            .with(axis, one.min.along(axis).min(other.min.along(axis)));
        found.max = found
            .max
            .with(axis, one.max.along(axis).max(other.max.along(axis)));
    }
    found
}

/// Whether the box `outer` holds the box `inner`.
fn holds(outer: Extent, inner: Extent) -> bool {
    Axis::ALL.into_iter().all(|axis| {
        outer.min.along(axis) <= inner.min.along(axis)
            && inner.max.along(axis) <= outer.max.along(axis)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use kerf_core::Point3;

    #[test]
    fn a_box_holds_what_lies_within_it() {
        let outer = Extent {
            min: Point3::from_nm(0, 0, 0),
            max: Point3::from_nm(10, 10, 10),
        };
        let flush = Extent {
            min: Point3::from_nm(0, 2, 2),
            max: Point3::from_nm(10, 3, 3),
        };
        assert!(holds(outer, flush));
        let out = Extent {
            min: Point3::from_nm(-1, 2, 2),
            max: Point3::from_nm(3, 3, 3),
        };
        assert!(!holds(outer, out));
    }
}
