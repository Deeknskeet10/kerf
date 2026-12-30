// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The joint contract (`docs/adr/0014-the-joint-contract.md`), checks 1 to
//! 6, over every kind in `Registry::builtin()` and every case each gives,
//! and every refusal each gives. A kind added to the registry is in here
//! with no other line. Check 7, saved and loaded, is `kerf-io`'s.
//!
//! And the mirror clause (`docs/adr/0017-a-mirrored-copy.md`): for every
//! case, in a mirror square to each world axis that passes through
//! neither part, the mirrored copies of the two parts
//! (`kerf_geom::mirrored_placement`) with the joint between them
//! (`kerf_joints::mirrored`), worked out, are the mirror image of the
//! originals: each finished part's solid and the image of the original's
//! differ by nothing either way, by the suite's "nothing", the joint fits
//! or does not as before with the same findings, and each part is cut
//! from the same blank, grown past the faces that are the images of the
//! ones grown before.
//!
//! And what milestone 4 added (ADR 0014, "Accessories, named entries and
//! rounds"): every accessory is held as a finished part is in checks 1, 2
//! and 4 and in the mirror; check 5 draws the locking ones first, holds
//! each to being a lock, runs the steps with the others riding, then draws
//! those out; an accessory's size is its solid's, or for one cut long and
//! trimmed a blank of the same sort no smaller than its solid, larger in
//! some way and at most 2 in larger in any; a round's volume is its
//! outline's area times its length; and every named entry has its picture
//! among its kind's cases, with its settings, under a name of its own.
//! Check 6 compares each joint's whole result, accessories and all. A
//! step that a later step of the same part follows is a leg of one move:
//! it may leave the part still held, it is checked for overlap at every
//! place along its travel but not past it, and the part stops where it
//! ends; the last leg frees it (milestone 4's wedged half dovetail).
//! Check 5 looks at the places [`places`] gives along each travel: eight
//! even steps, 1/64 in inside each end where the travel is more than 1/16
//! in, and 10 mm past the end. A clash that begins and ends between two of
//! them is not seen.
//!
//! Every failure is collected, with the kind, the case and the check, and
//! the test fails once at the end with all of them, so that a fault shows
//! which checks it breaks.

// A test file: its helpers may unwrap, as its tests may (`clippy.toml`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "contract/dropped.rs"]
mod dropped;
#[path = "contract/pegged.rs"]
mod pegged;

use kerf_core::{Direction, Document, Length, Meeting, Orientation, PartId, Point3, Square};
use kerf_geom::{
    Cuboid, Extent, Solid, Stance, Volume, box_volume, measure, part_blank, round_area,
};
use kerf_joints::{
    Case, Deed, Derived, JointKind, JointResult, JointState, Registry, Size, Step, derive,
};

/// 10 mm, how far past its travel a part that comes away is checked.
const PAST: Length = Length::from_nm(10 * Length::NM_PER_MM);

/// 1 mm, how far a part that has travelled its distance is moved across
/// each other axis to show that nothing holds it.
const ACROSS: Length = Length::from_nm(Length::NM_PER_MM);

fn stance(document: &Document, part: PartId) -> Stance {
    Stance::of(&document.part(part).unwrap().placement).expect("a case's parts stand square")
}

fn in_world(document: &Document, part: PartId, solid: &Solid) -> Solid {
    stance(document, part).solid(solid).unwrap()
}

fn volume(solid: &Solid) -> Volume {
    measure(solid).unwrap().volume
}

fn stored(document: &Document, part: PartId) -> Cuboid {
    part_blank(document.size_of(part).unwrap()).unwrap()
}

/// The blank of a part in its own frame: the stored box grown at each
/// face.
fn blank(document: &Document, derived: &Derived, part: PartId) -> Solid {
    let stored = stored(document, part);
    let mut found = Extent {
        min: stored.min(),
        max: stored.max(),
    };
    for (face, by) in &derived.parts[&part].growth {
        let outward = face.outward();
        let at = found.min.along(outward.axis);
        if outward.positive {
            let to = found.max.along(outward.axis).nm() + by.nm();
            found.max = found.max.with(outward.axis, Length::from_nm(to));
        } else {
            found.min = found
                .min
                .with(outward.axis, Length::from_nm(at.nm() - by.nm()));
        }
    }
    Cuboid::new(found.min, found.max).unwrap().into()
}

struct Report {
    failures: Vec<String>,
}

impl Report {
    fn fail(&mut self, kind: &dyn JointKind, case: &str, check: &str, what: String) {
        self.failures
            .push(format!("{} / {case} / {check}: {what}", kind.key()));
    }
}

fn the_result(
    kind: &dyn JointKind,
    case: &Case,
    derived: &Derived,
    report: &mut Report,
) -> Option<JointResult> {
    let joint = case.document.joints().first()?;
    let worked = &derived.joints[&joint.id];
    match &worked.state {
        JointState::Fits => worked.result.clone(),
        JointState::DoesNotFit(why) => {
            report.fail(kind, &case.name, "fits", why.show(&case.document));
            None
        }
    }
}

/// An accessory of a case, as it stands in the world.
struct Held {
    label: &'static str,
    /// The place of the part it sits in.
    within: usize,
    locks: bool,
    solid: Option<Solid>,
    /// The way it is drawn out, in the world.
    out: Direction,
    travel: i64,
}

/// `solid` moved `by` nanometres along the world direction `way`.
fn shifted(solid: &Solid, way: Direction, by: i64) -> Solid {
    let offset = Point3::default().with(
        way.axis,
        Length::from_nm(if way.positive { by } else { -by }),
    );
    solid.moved(Square::IDENTITY, offset).unwrap()
}

/// 1/64 in, how far inside each end of a travel the two places at its ends
/// are; and 1/16 in, the least travel that takes them.
const NEAR_END: i64 = Length::SIXTY_FOURTH_INCH.nm();
const SHORTEST_WITH_ENDS: i64 = 4 * NEAR_END;

/// The places along a travel at which a moving solid is checked: eight
/// even steps; 1/64 in inside each end, where the travel is more than 1/16
/// in; and, last, 10 mm past the end. A clash that begins and ends between
/// two of these places is not seen: the ends are added because a fault
/// planted in a leg (the wedged half dovetail's first leg 1/64 in short)
/// clashed only over the last 1.5% of the next leg's travel.
fn places(travel: i64) -> Vec<i64> {
    let mut found: Vec<i64> = (0..=8).map(|eighth| travel * eighth / 8).collect();
    if travel > SHORTEST_WITH_ENDS {
        found.extend([NEAR_END, travel - NEAR_END]);
    }
    found.push(travel + PAST.nm());
    found
}

/// Whether `one` and `other` share more than nothing. A union of nothing
/// shares nothing.
fn share(one: &[Solid], other: &[Solid]) -> Volume {
    if one.is_empty() || other.is_empty() {
        return Volume::ZERO;
    }
    volume(&Solid::Intersection(vec![
        Solid::Union(one.to_vec()),
        Solid::Union(other.to_vec()),
    ]))
}

/// Check 5 with the accessories (ADR 0014, "Accessories"): the locking
/// accessories come out first, in order, each sharing nothing with what
/// is still there; each of them is a lock, the first step running into
/// it; the steps run with every other accessory riding with its part;
/// then each of those comes out of its part.
fn comes_apart(
    steps: &[Step],
    ways: &[Direction],
    finished: &[Solid],
    held: &[Held],
    fail: &mut impl FnMut(&str, String),
) {
    let check = "5 comes apart";
    // A lock must be a lock: with it in, the first step runs into it.
    if let (Some(first), Some(way)) = (steps.first(), ways.first()) {
        let mover = first.moves;
        for accessory in held.iter().filter(|accessory| accessory.locks) {
            let Some(solid) = &accessory.solid else {
                continue;
            };
            let riders: Vec<Solid> = held
                .iter()
                .filter(|other| other.within == mover && !other.locks)
                .filter_map(|other| other.solid.clone())
                .chain([finished[mover].clone()])
                .collect();
            let runs_into = places(first.travel.nm()).into_iter().any(|by| {
                if accessory.within == mover {
                    share(&[shifted(solid, *way, by)], &[finished[1 - mover].clone()])
                        .is_something()
                } else {
                    let moved: Vec<Solid> = riders
                        .iter()
                        .map(|rider| shifted(rider, *way, by))
                        .collect();
                    share(&moved, std::slice::from_ref(solid)).is_something()
                }
            });
            if !runs_into {
                fail(
                    check,
                    format!(
                        "the {} is said to lock, and the first step does not run into it",
                        accessory.label
                    ),
                );
            }
        }
    }

    // The locks come out, in order.
    let mut out = vec![false; held.len()];
    for (number, accessory) in held.iter().enumerate() {
        if !accessory.locks {
            continue;
        }
        if let Some(solid) = &accessory.solid {
            let rest: Vec<Solid> = finished
                .iter()
                .cloned()
                .chain(
                    held.iter()
                        .enumerate()
                        .filter(|(other, _)| *other != number && !out[*other])
                        .filter_map(|(_, other)| other.solid.clone()),
                )
                .collect();
            for by in places(accessory.travel) {
                let shared = share(&[shifted(solid, accessory.out, by)], &rest);
                if !shared.is_nothing() {
                    fail(
                        check,
                        format!(
                            "the {} shares {shared} {by} nm along its way out",
                            accessory.label
                        ),
                    );
                }
            }
        }
        out[number] = true;
    }

    // The steps, every other accessory riding with its part. Each part's
    // wood is kept where it now stands.
    let mut groups: [Vec<Solid>; 2] = [vec![finished[0].clone()], vec![finished[1].clone()]];
    let mut riders: Vec<(usize, Solid)> = Vec::new();
    for (number, accessory) in held.iter().enumerate() {
        if let (false, Some(solid)) = (out[number], &accessory.solid) {
            groups[accessory.within].push(solid.clone());
            riders.push((number, solid.clone()));
        }
    }
    let mut moved_by: [Vec<(Direction, i64)>; 2] = [Vec::new(), Vec::new()];
    for (number, (step, way)) in steps.iter().zip(ways).enumerate() {
        let mover = step.moves;
        let travel = step.travel.nm();
        // A leg of a move: a later step moves the same part, so this one
        // may leave it still held. It is checked at the places along its
        // travel ([`places`]) and not past it, and the part stops where the leg
        // ends; the last leg frees it.
        let leg = steps[number + 1..].iter().any(|later| later.moves == mover);
        let moved = |by: i64| -> Vec<Solid> {
            groups[mover]
                .iter()
                .map(|solid| shifted(solid, *way, by))
                .collect()
        };
        let mut along = places(travel);
        if leg {
            along.pop();
        }
        for by in along {
            let shared = share(&moved(by), &groups[1 - mover]);
            if !shared.is_nothing() {
                fail(
                    check,
                    format!("step {number}: {shared} shared {by} nm along the way"),
                );
            }
        }
        // Having travelled that far it is held by nothing: across each of
        // the two other axes it can move 1 mm one way or the other and
        // still share nothing. A travel too short leaves it held.
        if leg {
            groups[mover] = moved(travel);
            moved_by[mover].push((*way, travel));
            continue;
        }
        let there = moved(travel);
        for axis in kerf_core::Axis::ALL
            .into_iter()
            .filter(|axis| *axis != way.axis)
        {
            let free = [true, false].into_iter().any(|positive| {
                let across: Vec<Solid> = there
                    .iter()
                    .map(|solid| shifted(solid, Direction { axis, positive }, ACROSS.nm()))
                    .collect();
                share(&across, &groups[1 - mover]).is_nothing()
            });
            if !free {
                fail(
                    check,
                    format!(
                        "step {number}: after {travel} nm it is still held across {axis:?}: \
                         1 mm either way shares wood"
                    ),
                );
            }
        }
        groups[mover] = moved(travel + PAST.nm());
        moved_by[mover].push((*way, travel + PAST.nm()));
    }

    // Each accessory that rode comes out of its part, wherever the parts
    // now stand.
    let parts_now: Vec<Solid> = (0..2).map(|place| groups[place][0].clone()).collect();
    for (number, solid) in riders {
        let accessory = &held[number];
        let mut there = solid;
        for (way, by) in &moved_by[accessory.within] {
            there = shifted(&there, *way, *by);
        }
        for by in places(accessory.travel) {
            let shared = share(&[shifted(&there, accessory.out, by)], &parts_now);
            if !shared.is_nothing() {
                fail(
                    check,
                    format!(
                        "the {} shares {shared} {by} nm along its way out of its part",
                        accessory.label
                    ),
                );
            }
        }
    }
}

/// Why an accessory's size is not its solid's, if it is not: the extents
/// of the solid along its own axes are the sizes the lists print
/// (ADR 0020). A round is so long along its axis and its diameter across
/// both others; a flat piece's three extents are its width, thickness and
/// length in some order, its width the larger across; a long one's
/// longest extent is its length. A size known by a name has nothing to
/// hold.
/// A flat piece that lies on a slant: one prism whose outline is four
/// corners and is not square to the axes, such as the spline of a splined
/// miter. Its length along the prism's axis, and the squares of its
/// outline's four sides, in nanometres.
struct Slant {
    along: i64,
    sides: [i128; 4],
    /// Whether each corner is square, to within the grid's bound.
    square: bool,
}

fn slanted(solid: &Solid) -> Option<Slant> {
    let Solid::Prism(prism) = solid else {
        return None;
    };
    let outline = prism.outline();
    if outline.len() != 4 {
        return None;
    }
    let square = |[one, other]: [[kerf_core::Length; 2]; 2]| {
        let across = i128::from(other[0].nm() - one[0].nm());
        let up = i128::from(other[1].nm() - one[1].nm());
        (across * up != 0).then_some(across * across + up * up)
    };
    let mut sides = [0_i128; 4];
    for (at, side) in sides.iter_mut().enumerate() {
        *side = square([outline[at], outline[(at + 1) % 4]])?;
    }
    // Each corner square: the dot product of its two sides is nothing to
    // within the grid's bound. A corner on the slant is within 0.71 nm of
    // where it would be, so each side's ends are, and a side of length l
    // turns the product by at most 1.42 nm times the other side's length,
    // and 2.02 nm2 for both at once: under 3 (a + b) / 2 + 3 for sides a
    // and b. A parallelogram with sides a and b does not fit in an a by b
    // blank, so a leaning piece is not one.
    let step = |from: usize, to: usize| {
        [
            i128::from(outline[to % 4][0].nm() - outline[from % 4][0].nm()),
            i128::from(outline[to % 4][1].nm() - outline[from % 4][1].nm()),
        ]
    };
    let square = (0..4).all(|at| {
        let (one, other) = (step(at, at + 1), step(at, at + 3));
        let dot = one[0] * other[0] + one[1] * other[1];
        let bound = 3 * (isqrt(sides[at]) + 1 + isqrt(sides[(at + 3) % 4]) + 1) / 2 + 3;
        dot.abs() <= bound
    });
    Some(Slant {
        along: prism.to().nm() - prism.from().nm(),
        sides,
        square,
    })
}

/// Whether a slanted flat piece is not the size it is listed at: its
/// length along its axis is one of the sizes exactly, its opposite sides
/// are as long as each other, and each side is one of the other two
/// sizes to within 2 nm. That is the grid's bound, not a tolerance on the
/// joint: a corner on the slant is the nearest point of the nanometre
/// grid, under half a nanometre each way, so 0.71 nm from where it would
/// be, and a side with both ends moved is at most 1.42 nm out.
fn slant_fault(slant: &Slant, sizes: &[i64], narrow: bool) -> Option<String> {
    let found = format!(
        "its slanted solid is {} nm along its axis with sides whose squares are {:?} nm2",
        slant.along, slant.sides
    );
    if !slant.square {
        return Some(format!("{found}, and its corners are not square"));
    }
    let Some(at) = sizes.iter().position(|size| *size == slant.along) else {
        return Some(found);
    };
    let others: Vec<i128> = sizes
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != at)
        .map(|(_, size)| i128::from(*size))
        .collect();
    let near = |square: i128, size: i128| {
        let (low, high) = ((size - 2).max(0), size + 2);
        low * low <= square && square <= high * high
    };
    let [one, two, three, four] = slant.sides;
    let pairs_match = (near(one, others[0])
        && near(three, others[0])
        && near(two, others[1])
        && near(four, others[1]))
        || (near(one, others[1])
            && near(three, others[1])
            && near(two, others[0])
            && near(four, others[0]));
    (!pairs_match || narrow).then_some(found)
}

fn size_fault(accessory: &kerf_joints::Accessory) -> Option<String> {
    let solid = accessory.solid.as_ref()?;
    let Some(bounds) = solid.bounds() else {
        return Some("its solid holds nothing".to_owned());
    };
    let extent = |axis: kerf_core::Axis| bounds.max.along(axis).nm() - bounds.min.along(axis).nm();
    let mut extents: Vec<i64> = kerf_core::Axis::ALL.into_iter().map(extent).collect();
    let found = |extents: &[i64]| format!("its solid is {extents:?} nm");
    if accessory.trimmed {
        return trimmed_fault(accessory, solid, &extents, extent);
    }
    match accessory.size {
        Size::Named(_) => None,
        Size::Round { diameter, length } => {
            let along = match solid {
                Solid::Prism(prism) => prism.axis(),
                _ => return Some("a round that is not one prism".to_owned()),
            };
            let across: Vec<i64> = kerf_core::Axis::ALL
                .into_iter()
                .filter(|axis| *axis != along)
                .map(extent)
                .collect();
            (extent(along) != length.nm() || across.iter().any(|size| *size != diameter.nm()))
                .then(|| format!("{:?}, and {}", accessory.size, found(&extents)))
        }
        Size::Flat {
            width,
            thickness,
            length,
        } => {
            let mut sizes = vec![width.nm(), thickness.nm(), length.nm()];
            sizes.sort_unstable();
            if let Some(slant) = slanted(solid) {
                return slant_fault(&slant, &sizes, width < thickness)
                    .map(|what| format!("{:?}, and {what}", accessory.size));
            }
            extents.sort_unstable();
            (sizes != extents || width < thickness)
                .then(|| format!("{:?}, and {}", accessory.size, found(&extents)))
        }
        Size::Long { length } => (extents.iter().max() != Some(&length.nm()))
            .then(|| format!("{:?}, and {}", accessory.size, found(&extents))),
    }
}

/// 2 in, the most a trimmed accessory's blank may be larger than its solid
/// in any direction: a guard against a slip (a blank sized from the wrong
/// part, or in the wrong unit), not a rule of the trade. The allowances
/// the kinds give for driving and trimming are 1 in or less.
const TRIM_MOST: i64 = 2 * Length::NM_PER_INCH;

/// The whole square root of `n`, rounded down.
fn isqrt(n: i128) -> i128 {
    if n <= 0 {
        return 0;
    }
    let (mut x, mut y) = (n, (n + 1) / 2);
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

/// Why a trimmed accessory's size is not a blank its solid can be cut
/// from, if it is not (ADR 0020, as amended by milestone 4's review of the
/// timber tenons). The size is of the sort the solid's shape gives: a
/// round solid (one prism of 32 corners, ADR 0022) is listed round, any
/// other solid flat. It is no smaller than the solid in any direction,
/// larger in at least one, and no more than [`TRIM_MOST`] larger in any.
/// A round is held along its axis and across it; a flat piece's three
/// sizes are held against the solid's three extents each in order of
/// size, smallest to smallest, which is the one pairing that can hold if
/// any can. A trimmed piece's width is still the larger across.
fn trimmed_fault(
    accessory: &kerf_joints::Accessory,
    solid: &Solid,
    extents: &[i64],
    extent: impl Fn(kerf_core::Axis) -> i64,
) -> Option<String> {
    let round = match solid {
        Solid::Prism(prism) if prism.outline().len() == 32 => Some(prism.axis()),
        _ => None,
    };
    // Each size against the extent it must cover: (size, extent).
    let pairs: Vec<(i64, i64)> = match (accessory.size, round) {
        (Size::Round { diameter, length }, Some(along)) => {
            let mut pairs = vec![(length.nm(), extent(along))];
            pairs.extend(
                kerf_core::Axis::ALL
                    .into_iter()
                    .filter(|axis| *axis != along)
                    .map(|axis| (diameter.nm(), extent(axis))),
            );
            pairs
        }
        (
            Size::Flat {
                width,
                thickness,
                length,
            },
            None,
        ) => {
            if width < thickness {
                return Some(format!(
                    "{:?} is a trimmed piece listed thicker than it is wide",
                    accessory.size
                ));
            }
            let mut sizes = vec![width.nm(), thickness.nm(), length.nm()];
            sizes.sort_unstable();
            // A flat piece that lies on a slant, a key turned on a scarf's
            // slope, is held against its own sides and its length along
            // its axis, not against its extents square to the axes: each
            // side is the longer of the two opposite it, rounded down to a
            // whole nanometre (the grid's bound, as for an untrimmed one).
            let mut sorted = match slanted(solid) {
                Some(slant) if !slant.square => {
                    return Some(format!(
                        "{:?}, and its slanted solid's corners are not square",
                        accessory.size
                    ));
                }
                Some(slant) => {
                    let side = |one: i128, other: i128| {
                        i64::try_from(isqrt(one.max(other))).unwrap_or(i64::MAX)
                    };
                    vec![
                        slant.along,
                        side(slant.sides[0], slant.sides[2]),
                        side(slant.sides[1], slant.sides[3]),
                    ]
                }
                None => extents.to_vec(),
            };
            sorted.sort_unstable();
            sizes.into_iter().zip(sorted).collect()
        }
        (size, _) => {
            return Some(format!(
                "{size:?} is not the sort of size its solid's shape gives (round {})",
                round.is_some()
            ));
        }
    };
    let short = pairs.iter().any(|(size, solid)| size < solid);
    let longer = pairs.iter().any(|(size, solid)| size > solid);
    let too_long = pairs.iter().any(|(size, solid)| size - solid > TRIM_MOST);
    (short || !longer || too_long).then(|| {
        format!(
            "{:?} is a blank to cut and trim, and its solid is {extents:?} nm: as (size, solid) \
             {pairs:?}, a blank must be no smaller than its solid, larger in at least one way, \
             and no more than 2 in larger in any",
            accessory.size
        )
    })
}

fn check_case(registry: &Registry, kind: &dyn JointKind, case: &Case, report: &mut Report) {
    let document = &case.document;
    let derived = derive(document, registry);
    let Some(result) = the_result(kind, case, &derived, report) else {
        return;
    };
    let joint = &document.joints()[0];
    let parts = joint.meeting.parts();
    let finished: Vec<Solid> = parts
        .iter()
        .map(|part| in_world(document, *part, &derived.parts[part].solid))
        .collect();
    let mut fail = |check: &str, what: String| report.fail(kind, &case.name, check, what);

    // Every accessory, where it stands in the world.
    let held: Vec<Held> = result
        .accessories
        .iter()
        .map(|accessory| {
            let part = parts[accessory.within];
            Held {
                label: accessory.label,
                within: accessory.within,
                locks: accessory.locks,
                solid: accessory
                    .solid
                    .as_ref()
                    .map(|solid| in_world(document, part, solid)),
                out: stance(document, part).direction(accessory.out),
                travel: accessory.travel.nm(),
            }
        })
        .collect();
    // Every solid that is wood of the joint: the two finished parts, then
    // each accessory that has a shape, with a name for a report.
    let mut wood: Vec<(String, Solid)> = parts
        .iter()
        .zip(&finished)
        .map(|(part, solid)| (part.to_string(), solid.clone()))
        .collect();
    for (number, accessory) in held.iter().enumerate() {
        if let Some(solid) = &accessory.solid {
            wood.push((format!("{} {number}", accessory.label), solid.clone()));
        }
    }

    // 1. No overlap: no two of the parts and accessories share space.
    for (place, (one, one_solid)) in wood.iter().enumerate() {
        for (other, other_solid) in &wood[place + 1..] {
            let shared = volume(&Solid::Intersection(vec![
                one_solid.clone(),
                other_solid.clone(),
            ]));
            if !shared.is_nothing() {
                fail("1 no overlap", format!("{one} and {other} share {shared}"));
            }
        }
    }

    // A growth reaches as far as the pieces it keeps, and no further: the
    // blank, and so the cut list, is the stored length and the growth, and
    // a growth past its pieces lists the board too long. A growth that
    // keeps nothing is not a growth.
    for (place, part) in parts.iter().enumerate() {
        let stored = stored(document, *part);
        for growth in &result.cuts[place].grows {
            let outward = growth.face.outward();
            let face = if outward.positive {
                stored.max().along(outward.axis).nm()
            } else {
                stored.min().along(outward.axis).nm()
            };
            let end = if outward.positive {
                face + growth.by.nm()
            } else {
                face - growth.by.nm()
            };
            let kept = Solid::Union(
                growth
                    .keeps
                    .iter()
                    .map(|piece| piece.solid.clone())
                    .collect(),
            )
            .bounds();
            let reached = kept.map(|kept| {
                if outward.positive {
                    kept.max.along(outward.axis).nm()
                } else {
                    kept.min.along(outward.axis).nm()
                }
            });
            if reached != Some(end) {
                fail(
                    "growth reach",
                    format!(
                        "{part} grows {} nm at {:?}, to {end} nm along its {:?}, and the pieces \
                         it keeps reach {reached:?}",
                        growth.by.nm(),
                        growth.face,
                        outward.axis
                    ),
                );
            }
        }
    }

    // What a part grows into is the other part's wood: across the way it
    // grows, every piece it keeps lies within the other's stored box. A
    // piece past it would stand out in the air beside the other board, as
    // fingers laid across a wider board's whole width would past a
    // narrower board's edge. Along the way it grows a piece may stand past
    // the other, as a through tenon left proud does.
    for (place, part) in parts.iter().enumerate() {
        let other = parts[1 - place];
        let room = stance(document, other)
            .extent(Extent {
                min: stored(document, other).min(),
                max: stored(document, other).max(),
            })
            .unwrap();
        for growth in &result.cuts[place].grows {
            let along = stance(document, *part)
                .direction(growth.face.outward())
                .axis;
            for piece in &growth.keeps {
                let solid = in_world(document, *part, &piece.solid);
                let Some(bounds) = solid.bounds() else {
                    continue;
                };
                for axis in kerf_core::Axis::ALL
                    .into_iter()
                    .filter(|axis| *axis != along)
                {
                    if bounds.min.along(axis) < room.min.along(axis)
                        || bounds.max.along(axis) > room.max.along(axis)
                    {
                        fail(
                            "growth within",
                            format!(
                                "{part} keeps a {} from {:?} to {:?} along the world's \
                                 {axis:?}, past {other}'s stored box, from {:?} to {:?}",
                                piece.label,
                                bounds.min.along(axis),
                                bounds.max.along(axis),
                                room.min.along(axis),
                                room.max.along(axis)
                            ),
                        );
                    }
                }
            }
        }
    }

    // 2. No gap that was not meant. The accessories are wood.
    let mut envelope: Vec<Solid> = parts
        .iter()
        .map(|part| in_world(document, *part, &stored(document, *part).into()))
        .collect();
    for (place, part) in parts.iter().enumerate() {
        for growth in &result.cuts[place].grows {
            for piece in &growth.keeps {
                envelope.push(in_world(document, *part, &piece.solid));
            }
        }
    }
    let all_wood: Vec<Solid> = wood.iter().map(|(_, solid)| solid.clone()).collect();
    envelope.extend(all_wood[2..].iter().cloned());
    let gap = volume(&Solid::Union(envelope)).less(volume(&Solid::Union(all_wood.clone())));
    let voids: Vec<Solid> = result
        .voids
        .iter()
        .map(|void| in_world(document, parts[void.within], &void.solid))
        .collect();
    let declared = voids
        .iter()
        .fold(Volume::ZERO, |total, void| total.plus(volume(void)));
    if !gap.equals(declared) {
        fail(
            "2 no gap",
            format!(
                "the envelope less the finished parts and the accessories is {gap}, the \
                 declared voids {declared}"
            ),
        );
    }
    for void in &voids {
        for (name, solid) in &wood {
            let inside = volume(&Solid::Intersection(vec![void.clone(), solid.clone()]));
            if !inside.is_nothing() {
                fail("2 no gap", format!("a void shares {inside} with {name}"));
            }
        }
    }

    // 3. Removed volume: the mesh against the exact figure, where every
    // solid is a box.
    for part in parts {
        let blank = blank(document, &derived, part);
        let solid = &derived.parts[&part].solid;
        let removed = volume(&blank).less(volume(solid));
        if let (Some(whole), Some(left)) = (box_volume(&blank), box_volume(solid)) {
            let exact = Volume::from_nm3(whole - left);
            if !removed.equals(exact) {
                fail(
                    "3 removed volume",
                    format!("{part} loses {removed} on the mesh and {exact} exactly"),
                );
            }
        }
        // What is removed is taken from the blank: nothing of the finished
        // part lies outside it.
        let outside = volume(&Solid::Difference(
            Box::new(solid.clone()),
            vec![blank.clone()],
        ));
        if !outside.is_nothing() {
            fail(
                "3 removed volume",
                format!("{outside} of {part} lies outside its blank"),
            );
        }
    }
    // A round's figure is its outline's area, from `kerf-geom`, times its
    // length (ADR 0022). A trimmed round is listed at the blank to cut,
    // and the room it fills is as long as its solid along its axis.
    for accessory in &result.accessories {
        if let (Size::Round { diameter, length }, Some(solid)) = (accessory.size, &accessory.solid)
        {
            let length = match solid {
                Solid::Prism(prism) if accessory.trimmed => prism.to().nm() - prism.from().nm(),
                _ => length.nm(),
            };
            let figure = Volume::from_nm3(
                round_area(Length::from_nm(diameter.nm() / 2)) * i128::from(length),
            );
            let measured = volume(solid);
            if !measured.equals(figure) {
                fail(
                    "3 removed volume",
                    format!(
                        "the {} holds {measured}, and a round of its size {figure}",
                        accessory.label
                    ),
                );
            }
        }
    }

    // 4. Sound solids, each in one piece: the parts and the accessories.
    for part in parts {
        let measured = measure(&derived.parts[&part].solid).unwrap();
        if !(measured.sound && measured.pieces == 1 && measured.volume.is_something()) {
            fail("4 sound", format!("{part}: {measured:?}"));
        }
    }
    for accessory in &result.accessories {
        if let Some(solid) = &accessory.solid {
            let measured = measure(solid).unwrap();
            if !(measured.sound && measured.pieces == 1 && measured.volume.is_something()) {
                fail("4 sound", format!("the {}: {measured:?}", accessory.label));
            }
        }
    }

    // The size the lists print is the solid's.
    for accessory in &result.accessories {
        if let Some(fault) = size_fault(accessory) {
            fail("size", format!("the {}: {fault}", accessory.label));
        }
    }

    // 5. Comes apart.
    if result.steps.is_empty() {
        fail("5 comes apart", "no steps".to_owned());
    }
    let ways: Vec<Direction> = result
        .steps
        .iter()
        .map(|step| stance(document, parts[step.moves]).direction(step.along))
        .collect();
    comes_apart(&result.steps, &ways, &finished, &held, &mut fail);

    // 6. Moved and turned together.
    let turned_and_moved = [
        Point3::from_nm(1, 0, 0),
        Point3::from_nm(-7, 13, 396_875),
        Point3::from_nm(25_400_001, -3, 1_000_000_007),
    ];
    for facing in Square::all() {
        for origin in turned_and_moved {
            let by = Stance { facing, origin };
            let mut contents = document.contents().clone();
            for part in &mut contents.parts {
                let now = Stance::of(&part.placement).unwrap().then(by).unwrap();
                part.placement.origin = now.origin;
                part.placement.orientation = Orientation::from_square(now.facing);
            }
            let again = derive(&Document::new(contents).unwrap(), registry);
            for part in parts {
                if again.parts[&part] != derived.parts[&part] {
                    fail(
                        "6 moved and turned",
                        format!("{part} differs after {facing:?} and {origin:?}"),
                    );
                }
            }
            let (one, other) = (&again.joints[&joint.id], &derived.joints[&joint.id]);
            if (&one.state, &one.values, &one.findings, &one.result)
                != (&other.state, &other.values, &other.findings, &other.result)
            {
                fail(
                    "6 moved and turned",
                    format!("the joint differs after {facing:?} and {origin:?}"),
                );
            }
        }
    }

    // Every kept piece is labelled and every removed one too.
    for part in parts {
        for feature in &derived.parts[&part].features {
            if feature.piece.label.is_empty() {
                let deed = if feature.deed == Deed::Kept {
                    "kept"
                } else {
                    "removed"
                };
                fail("labels", format!("a {deed} piece of {part} has no label"));
            }
        }
    }
    for accessory in &result.accessories {
        if accessory.label.is_empty() {
            fail("labels", "an accessory has no label".to_owned());
        }
    }
}

/// Checks 1 to 6 over every case of every kind of `registry`: the failures,
/// and how many cases were run.
fn case_failures(registry: &Registry) -> (Vec<String>, usize) {
    let mut report = Report {
        failures: Vec::new(),
    };
    let mut count = 0;
    for kind in registry.kinds() {
        let cases = kind.cases();
        assert!(!cases.is_empty(), "{} gives no cases", kind.key());
        for case in &cases {
            check_case(registry, kind, case, &mut report);
            count += 1;
        }
    }
    (report.failures, count)
}

#[test]
fn every_kind_keeps_the_contract_on_every_case() {
    let (failures, count) = case_failures(&Registry::builtin());
    assert!(
        failures.is_empty(),
        "{} failures over {count} cases:\n{}",
        failures.len(),
        failures.join("\n")
    );
    eprintln!("the contract held over {count} cases");
}

/// `case` with each of its two parts turned half round in place about the
/// world axis given for it, or left as it is for `None`: its box stays
/// where it was, so the parts meet as before, but its low faces are now
/// its high ones across two of its axes. The joint's stored faces are
/// those that now look where the old ones looked, its settings as they
/// were.
///
/// Every case of a kind meets with the meeting part's bottom end, at the
/// receiver's top, in the receiver's front face: turned this way, a kind
/// that has the sign of a face wrong cuts the wrong side, and fails.
fn turned(case: &Case, turns: [Option<kerf_core::Axis>; 2]) -> Case {
    let document = &case.document;
    let joint = &document.joints()[0];
    let parts = joint.meeting.parts();
    let mut contents = document.contents().clone();
    let mut squares = Vec::new();
    for (part, turn) in parts.iter().zip(turns) {
        let index = contents
            .parts
            .iter()
            .position(|stored| stored.id == *part)
            .unwrap();
        let stored = contents.parts[index].clone();
        let stock = document.stock(&stored.stock).unwrap().clone();
        let old = stance(document, *part).facing;
        let new = turn.map_or(old, |axis| old.turned(axis, 2));
        let low = kerf_geom::extent(stored.size(&stock), &stored.placement)
            .unwrap()
            .min;
        let mut moved = stored;
        moved.placement.orientation = Orientation::from_square(new);
        contents.parts[index] = kerf_joints::made_up::put_at(moved, &stock, low);
        squares.push((*part, old, new));
    }
    let face = |part: PartId, face: kerf_core::Face| {
        let &(_, old, new) = squares.iter().find(|(id, _, _)| *id == part).unwrap();
        new.face_towards(old.facing(face))
    };
    let member = |member: kerf_core::Member| {
        kerf_core::Member::new(member.part, face(member.part, member.face))
    };
    use kerf_core::Meeting;
    contents.joints[0].meeting = match joint.meeting {
        Meeting::Butt { meets, receives } => Meeting::Butt {
            meets: member(meets),
            receives: member(receives),
        },
        Meeting::Corner {
            meets,
            receives,
            end,
        } => Meeting::Corner {
            meets: member(meets),
            receives: member(receives),
            end: face(receives.part, end),
        },
        Meeting::Cross { one, other } => Meeting::Cross {
            one: member(one),
            other: member(other),
        },
        Meeting::Splice { one, other } => Meeting::Splice {
            one: member(one),
            other: member(other),
        },
        Meeting::EdgeToEdge { one, other } => Meeting::EdgeToEdge {
            one: member(one),
            other: member(other),
        },
    };
    let name =
        |turn: Option<kerf_core::Axis>| turn.map_or("not".to_owned(), |axis| format!("{axis:?}"));
    Case {
        name: format!(
            "{}, the first turned {} and the second {}",
            case.name,
            name(turns[0]),
            name(turns[1])
        ),
        document: Document::new(contents).unwrap(),
    }
}

/// Checks 1 to 6 over every case with either part, or both, turned half
/// round in place about each axis: every one of the fifteen ways but the
/// case as it is, so that every face of each part takes the place of the
/// one opposite it at least once. All fifteen are run, about sixteen times
/// the work of the cases alone, which in a debug build stays well under a
/// minute.
#[test]
fn every_kind_keeps_the_contract_with_its_parts_turned_in_place() {
    let (failures, count) = turned_failures(&Registry::builtin());
    assert!(
        failures.is_empty(),
        "{} failures over {count} turned cases:\n{}",
        failures.len(),
        failures.join("\n")
    );
    eprintln!("the contract held over {count} turned cases");
}

/// Checks 1 to 6 over every case of `registry` turned in place each of
/// the fifteen ways: the failures, and how many were run.
fn turned_failures(registry: &Registry) -> (Vec<String>, usize) {
    use kerf_core::Axis;
    let mut report = Report {
        failures: Vec::new(),
    };
    let ways = [None, Some(Axis::X), Some(Axis::Y), Some(Axis::Z)];
    let mut count = 0;
    for kind in registry.kinds() {
        for case in &kind.cases() {
            for first in ways {
                for second in ways {
                    if first.is_none() && second.is_none() {
                        continue;
                    }
                    check_case(registry, kind, &turned(case, [first, second]), &mut report);
                    count += 1;
                }
            }
        }
    }
    (report.failures, count)
}

#[test]
fn every_kind_refuses_what_it_must_with_the_words_expected() {
    let failures = refusal_failures(&Registry::builtin());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Every refusal of every kind of `registry`, held to its words: the
/// failures.
fn refusal_failures(registry: &Registry) -> Vec<String> {
    let mut failures = Vec::new();
    for kind in registry.kinds() {
        let refusals = kind.refusals();
        assert!(!refusals.is_empty(), "{} gives no refusals", kind.key());
        for refusal in refusals {
            let document = &refusal.case.document;
            let derived = derive(document, registry);
            let joint = &document.joints()[0];
            let worked = &derived.joints[&joint.id];
            match &worked.state {
                JointState::DoesNotFit(why) if why.show(document) == refusal.says => {
                    for part in joint.meeting.parts() {
                        let shaped = &derived.parts[&part];
                        if !shaped.unsure || !shaped.growth.is_empty() || worked.result.is_some() {
                            failures.push(format!(
                                "{} / {}: {part} was cut or not marked unsure",
                                kind.key(),
                                refusal.case.name
                            ));
                        }
                    }
                }
                JointState::DoesNotFit(why) => failures.push(format!(
                    "{} / {}: said \"{}\", not \"{}\"",
                    kind.key(),
                    refusal.case.name,
                    why.show(document),
                    refusal.says
                )),
                JointState::Fits => {
                    failures.push(format!("{} / {}: it fits", kind.key(), refusal.case.name))
                }
            }
        }
    }
    failures
}

/// Where the mirror stands for `case`, square to `across`: 10 mm and 7 nm
/// past the highest point of either part along that axis, so that it
/// passes through neither part and a copy put back at the wrong place
/// shows.
fn mirror_at(document: &Document, across: kerf_core::Axis) -> Length {
    let highest = document
        .parts()
        .iter()
        .map(|part| {
            let stock = document.stock(&part.stock).unwrap();
            kerf_geom::extent(part.size(stock), &part.placement)
                .unwrap()
                .max
                .along(across)
                .nm()
        })
        .max()
        .unwrap();
    Length::from_nm(highest + 10 * Length::NM_PER_MM + 7)
}

/// `document` with every part replaced by its mirrored copy in the mirror
/// square to `across` at `at`, and every joint by the joint between the
/// copies (`docs/adr/0017-a-mirrored-copy.md`). The copies keep the
/// originals' numbers, so the two documents can be held part by part.
fn mirrored_document(
    registry: &Registry,
    document: &Document,
    across: kerf_core::Axis,
    at: Length,
) -> Document {
    let mut contents = document.contents().clone();
    for part in &mut contents.parts {
        let length = document.size_of(part.id).unwrap().length;
        part.placement =
            kerf_geom::mirrored_placement(&part.placement, length, across, at).unwrap();
    }
    for joint in &mut contents.joints {
        *joint = kerf_joints::mirrored(registry, document, joint);
    }
    Document::new(contents).unwrap()
}

/// `case` as it would be had its joint been stored as a butt, if its parts
/// stand at a corner: a joint made before a part was shortened to a
/// corner is stored so. A butt and a corner are one stored relation, and a
/// site takes the corner from where the parts stand, so the joint is the
/// same joint; a stand level with both ends of a part is the one where
/// the two could differ in a mirror. `None` for any other case.
fn stored_as_butt(case: &Case) -> Option<Case> {
    let joint = case.document.joints().first()?;
    let Meeting::Corner {
        meets, receives, ..
    } = kerf_joints::Site::of(&case.document, &joint.meeting)
        .ok()?
        .meeting
    else {
        return None;
    };
    let mut contents = case.document.contents().clone();
    contents.joints[0].meeting = Meeting::Butt { meets, receives };
    Some(Case {
        name: format!("{}, stored as a butt", case.name),
        document: Document::new(contents).unwrap(),
    })
}

/// Every case of `kind`, and those of them that stand at a corner stored
/// as a butt as well.
fn with_butts(kind: &dyn JointKind) -> Vec<Case> {
    let cases = kind.cases();
    let butts: Vec<Case> = cases.iter().filter_map(stored_as_butt).collect();
    cases.into_iter().chain(butts).collect()
}

/// The mirror clause, for one case and one mirror: each part's finished
/// shape in the mirrored document is the mirror image of its finished shape
/// in the original, and nothing else changes.
fn check_mirrored(
    registry: &Registry,
    kind: &dyn JointKind,
    case: &Case,
    across: kerf_core::Axis,
    report: &mut Report,
) {
    let document = &case.document;
    let at = mirror_at(document, across);
    let copy = mirrored_document(registry, document, across, at);
    let (derived, again) = (derive(document, registry), derive(&copy, registry));
    let name = format!("{}, mirrored across {across:?}", case.name);
    let mut fail = |what: String| report.fail(kind, &name, "mirror", what);

    let joint = &document.joints()[0];
    let (one, other) = (&derived.joints[&joint.id], &again.joints[&joint.id]);
    if one.state != other.state {
        fail(format!(
            "the joint {:?} becomes {:?}",
            one.state, other.state
        ));
    }
    if one.findings != other.findings {
        fail(format!(
            "the findings {:?} become {:?}",
            one.findings, other.findings
        ));
    }
    // The accessories, one for one: the same label, source, size, part,
    // travel and lock, drawn out along the image of the way, and each
    // solid the mirror image of the original's. The locking ones come out
    // in the order they are listed, so they are held in that order. The
    // others are matched in any order: a row of dowels along a part's own
    // Z, which the mirror turns over, is listed from the copy's other end
    // (ADR 0017), and which dowel is listed first is nothing the lists or
    // the view show.
    let parts = joint.meeting.parts();
    let listed = |worked: &kerf_joints::Worked| {
        worked
            .result
            .as_ref()
            .map_or_else(Vec::new, |result| result.accessories.clone())
    };
    let (originals, copies) = (listed(one), listed(other));
    if originals.len() != copies.len() {
        fail(format!(
            "{} accessories become {}",
            originals.len(),
            copies.len()
        ));
    }
    // Why `is` is not the mirror image of `was`, if it is not.
    let differs = |was: &kerf_joints::Accessory, is: &kerf_joints::Accessory| -> Option<String> {
        let label = was.label;
        if (
            was.label,
            was.source,
            was.size,
            was.trimmed,
            was.within,
            was.travel,
            was.locks,
        ) != (
            is.label, is.source, is.size, is.trimmed, is.within, is.travel, is.locks,
        ) {
            return Some(format!("the {label} becomes {is:?}"));
        }
        let part = parts[was.within];
        let mut way = stance(document, part).direction(was.out);
        if way.axis == across {
            way = way.reversed();
        }
        if stance(&copy, part).direction(is.out) != way {
            return Some(format!("the {label} comes out another way"));
        }
        match (&was.solid, &is.solid) {
            (None, None) => None,
            (Some(was_solid), Some(is_solid)) => {
                let image = in_world(document, part, was_solid)
                    .mirrored(across, at)
                    .unwrap();
                let shape = in_world(&copy, part, is_solid);
                // A cheap look first: an image elsewhere is not this one.
                if image.bounds() != shape.bounds() {
                    return Some(format!("the {label} is not where its image is"));
                }
                [
                    (&image, &shape, "of the mirror image is not in the copy"),
                    (&shape, &image, "of the copy is not in the mirror image"),
                ]
                .into_iter()
                .find_map(|(from, less, what)| {
                    let left = volume(&Solid::Difference(
                        Box::new(from.clone()),
                        vec![less.clone()],
                    ));
                    (!left.is_nothing()).then(|| format!("{left} {what} of the {label}"))
                })
            }
            _ => Some(format!("the {label} has a shape on one side only")),
        }
    };
    let mut taken = vec![false; copies.len()];
    for (number, was) in originals.iter().enumerate() {
        // The same place first, then, for one that does not lock, any
        // other not yet matched.
        let mut tried = vec![number];
        if !was.locks {
            tried.extend((0..copies.len()).filter(|other| *other != number));
        }
        let mut first_reason = None;
        let found = tried.into_iter().find(|candidate| {
            if *candidate >= copies.len() || taken[*candidate] {
                return false;
            }
            match differs(was, &copies[*candidate]) {
                None => true,
                Some(reason) => {
                    first_reason.get_or_insert(reason);
                    false
                }
            }
        });
        match found {
            Some(candidate) => taken[candidate] = true,
            None => fail(first_reason.unwrap_or_else(|| {
                format!(
                    "the {} has no image among the copy's accessories",
                    was.label
                )
            })),
        }
    }
    for part in joint.meeting.parts() {
        let (was, is) = (&derived.parts[&part], &again.parts[&part]);
        // The same piece of wood to cut, grown past the faces that are the
        // images of the ones grown before: top and bottom change names.
        let mut grown: Vec<_> = was
            .growth
            .iter()
            .map(|(face, by)| (face.mirrored(), *by))
            .collect();
        grown.sort();
        let mut grows = is.growth.clone();
        grows.sort();
        if (was.blank, &was.notes, was.unsure, &grown) != (is.blank, &is.notes, is.unsure, &grows) {
            fail(format!(
                "{part} is cut from {:?} grown {:?}, and its copy from {:?} grown {:?}",
                was.blank, was.growth, is.blank, is.growth
            ));
        }
        let labels = |shaped: &kerf_joints::Shaped| {
            let mut found: Vec<_> = shaped
                .features
                .iter()
                .map(|feature| (feature.piece.label, feature.deed == Deed::Kept))
                .collect();
            found.sort_unstable();
            found
        };
        if labels(was) != labels(is) {
            fail(format!("{part} and its copy have different pieces"));
        }

        // The shapes, through the kernel.
        let image = in_world(document, part, &was.solid)
            .mirrored(across, at)
            .unwrap();
        let shape = in_world(&copy, part, &is.solid);
        let (image_volume, shape_volume) = (volume(&image), volume(&shape));
        if !image_volume.equals(shape_volume) {
            fail(format!(
                "{part}'s copy holds {shape_volume}, its mirror image {image_volume}"
            ));
        }
        for (from, less, what) in [
            (&image, &shape, "of the mirror image is not in the copy"),
            (&shape, &image, "of the copy is not in the mirror image"),
        ] {
            let left = volume(&Solid::Difference(
                Box::new(from.clone()),
                vec![less.clone()],
            ));
            if !left.is_nothing() {
                fail(format!("{left} {what} of {part}"));
            }
        }
    }
}

/// ADR 0017, held by every kind: for every case, in a mirror square to
/// each of the three world axes, the mirrored copies of the two parts with
/// the joint `kerf_joints::mirrored` gives between them are, worked out,
/// the mirror image of the originals, with the same findings and the same
/// wood to cut.
#[test]
fn every_kind_keeps_the_contract_in_a_mirror() {
    let (failures, count) = mirror_failures(&Registry::builtin());
    assert!(
        failures.is_empty(),
        "{} failures over {count} mirrored cases:\n{}",
        failures.len(),
        failures.join("\n")
    );
    eprintln!("the mirror clause held over {count} mirrored cases");
}

/// The mirror clause over every case of `registry`: the failures, and
/// how many were run.
fn mirror_failures(registry: &Registry) -> (Vec<String>, usize) {
    let mut report = Report {
        failures: Vec::new(),
    };
    let mut count = 0;
    for kind in registry.kinds() {
        for case in &with_butts(kind) {
            for across in kerf_core::Axis::ALL {
                check_mirrored(registry, kind, case, across, &mut report);
                count += 1;
            }
        }
    }
    (report.failures, count)
}

/// The named entries (ADR 0021, held by ADR 0014): every entry of a kind
/// names one of its cases as its picture, sets only the kind's own
/// parameters, each once, and that case's joint has exactly the entry's
/// settings, no more and no fewer, so that the picture is of the entry
/// and nothing else; and no two entries or kinds in the registry have the
/// same name.
fn entry_failures(registry: &Registry) -> Vec<String> {
    let mut failures = Vec::new();
    let mut names: Vec<&'static str> = Vec::new();
    for kind in registry.kinds() {
        names.push(kind.name());
        let cases = kind.cases();
        let params: Vec<&str> = kind.params().iter().map(|param| param.key).collect();
        for variant in kind.variants() {
            names.push(variant.name);
            let mut fail = |what: String| {
                failures.push(format!("{} / {}: {what}", kind.key(), variant.name));
            };
            for (place, setting) in variant.settings.iter().enumerate() {
                if !params.contains(&setting.key.as_str()) {
                    fail(format!(
                        "it sets {}, which is not one of the kind's parameters",
                        setting.key
                    ));
                }
                if variant.settings[..place]
                    .iter()
                    .any(|earlier| earlier.key == setting.key)
                {
                    fail(format!("it sets {} twice", setting.key));
                }
            }
            let Some(case) = cases.get(variant.case) else {
                fail(format!(
                    "its picture is case {}, and the kind has {}",
                    variant.case,
                    cases.len()
                ));
                continue;
            };
            let Some(joint) = case.document.joints().first() else {
                fail(format!("its picture, \"{}\", holds no joint", case.name));
                continue;
            };
            for setting in &variant.settings {
                if joint.setting(&setting.key) != Some(&setting.value) {
                    fail(format!(
                        "its picture, \"{}\", does not hold {} = {:?}",
                        case.name, setting.key, setting.value
                    ));
                }
            }
            for setting in &joint.settings {
                if !variant.settings.iter().any(|own| own.key == setting.key) {
                    fail(format!(
                        "its picture, \"{}\", also sets {} = {:?}, which the entry does not",
                        case.name, setting.key, setting.value
                    ));
                }
            }
        }
    }
    let mut sorted = names.clone();
    sorted.sort_unstable();
    for pair in sorted.windows(2) {
        if pair[0] == pair[1] {
            failures.push(format!("two entries or kinds are named \"{}\"", pair[0]));
        }
    }
    failures
}

/// Whether `character` is in one of Unicode's private use areas: U+E000
/// to U+F8FF, and planes 15 and 16.
fn private_use(character: char) -> bool {
    matches!(
        u32::from(character),
        0xE000..=0xF8FF | 0xF_0000..=0xF_FFFD | 0x10_0000..=0x10_FFFD
    )
}

/// Every text that can name the joint's parts (a parameter's label, its
/// help, and its choices' labels) holds a brace only in `{first}` or
/// `{second}`, spelled so, which `kerf_joints::naming` fills in; and no
/// text a kind declares (those, its name and about, and its variants'
/// names and abouts) holds a character of a private use area, which
/// `naming` takes for the marks it splits a message at.
fn naming_failures(registry: &Registry) -> Vec<String> {
    let mut failures = Vec::new();
    for kind in registry.kinds() {
        let mut declared = vec![("name", kind.name()), ("about", kind.about())];
        for variant in kind.variants() {
            declared.push(("a variant's name", variant.name));
            declared.push(("a variant's about", variant.about));
        }
        for param in kind.params() {
            declared.extend([("a label", param.label), ("a help", param.help)]);
            if let kerf_joints::ParamKind::Choice(choices) = param.kind {
                declared.extend(
                    choices
                        .iter()
                        .map(|choice| ("a choice's label", choice.label)),
                );
            }
        }
        for (what, text) in declared {
            if text.chars().any(private_use) {
                failures.push(format!(
                    "{}: {what} holds a character of a private use area: {text:?}",
                    kind.key()
                ));
            }
        }
        for param in kind.params() {
            let mut texts = vec![("label", param.label), ("help", param.help)];
            if let kerf_joints::ParamKind::Choice(choices) = param.kind {
                texts.extend(
                    choices
                        .iter()
                        .map(|choice| ("a choice's label", choice.label)),
                );
            }
            for (what, text) in texts {
                if kerf_joints::stray_brace(text) {
                    failures.push(format!(
                        "{} / {}: {what} has a brace that is not {{first}} or {{second}}: {text}",
                        kind.key(),
                        param.key
                    ));
                }
            }
        }
    }
    failures
}

#[test]
fn every_text_that_names_the_parts_spells_the_words_so() {
    let failures = naming_failures(&Registry::builtin());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_named_entry_has_its_picture_and_a_name_of_its_own() {
    let failures = entry_failures(&Registry::builtin());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The whole widened suite over a kind made up to bring a peg that locks
/// and a dowel that does not (`contract/pegged.rs`): checks 1 to 6 on its
/// cases as they stand and turned in place, its refusal, the mirror
/// clause, the size rule, the round's figure and its named entry. Before
/// any real kind had an accessory this is what showed the suite's new
/// checks could pass; the faults planted in it to show they could fail
/// are in the report of milestone 4's ground work, not in the tree.
#[test]
fn a_made_up_kind_with_a_peg_and_a_dowel_keeps_the_widened_contract() {
    let registry = Registry::of(vec![Box::new(pegged::PeggedStub)]);
    let (mut failures, cases) = case_failures(&registry);
    let (turned, turned_count) = turned_failures(&registry);
    let (mirrored, mirrored_count) = mirror_failures(&registry);
    failures.extend(turned);
    failures.extend(mirrored);
    failures.extend(refusal_failures(&registry));
    failures.extend(entry_failures(&registry));
    failures.extend(naming_failures(&registry));
    assert!(
        failures.is_empty(),
        "{} failures over {cases} cases, {turned_count} turned and {mirrored_count} \
         mirrored:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// A slanted flat piece must be square in its outline: a parallelogram
/// with sides (10, 1) and (2, 5) mm, the square roots of 101 and 29 mm, 20
/// mm long, whose dot product is 20 + 5 = 25 mm2, though its sides match a
/// 10.049876 by 5.385165 by 20 mm blank to the nanometre, is turned away, untrimmed or trimmed; a rectangle on the
/// slant, sides (10, 4) and (-2, 5) mm, is held.
#[test]
fn a_leaning_slanted_piece_is_turned_away() {
    let mm = |value: i64| Length::from_nm(value * Length::NM_PER_MM);
    let prism = |corners: [[i64; 2]; 4]| {
        Solid::Prism(
            kerf_geom::Prism::new(
                kerf_core::Axis::Z,
                corners
                    .iter()
                    .map(|[a, b]| [Length::from_nm(*a), Length::from_nm(*b)])
                    .collect(),
                Length::ZERO,
                mm(20),
            )
            .unwrap(),
        )
    };
    let (ten, two, five) = (10_000_000, 2_000_000, 5_000_000);
    let one = 1_000_000;
    let leaning = prism([[0, 0], [ten, one], [ten + two, one + five], [two, five]]);
    // The square one: sides (10, 4) and (-2, 5) mm, whose dot product is
    // -20 + 20 = 0, sqrt 116 and sqrt 29 mm long.
    let upright = prism([
        [0, 0],
        [ten, 2 * two],
        [ten - two, 2 * two + five],
        [-two, five],
    ]);
    let size = |width: i64, thickness: i64| Size::Flat {
        width: Length::from_nm(width),
        thickness: Length::from_nm(thickness),
        length: mm(20),
    };
    let piece = |solid: Solid, size: Size, trimmed: bool| kerf_joints::Accessory {
        label: "spline",
        source: kerf_joints::Source::Made,
        size,
        trimmed,
        within: 1,
        solid: Some(solid),
        out: kerf_core::Direction::plus(kerf_core::Axis::Z),
        travel: mm(20),
        locks: false,
    };
    // sqrt 29 mm = 5,385,164.8 nm; sqrt 101 mm = 10,049,875.6 nm; sqrt 116
    // mm = 10,770,329.6 nm.
    let leaning_size = size(10_049_876, 5_385_165);
    let fault = size_fault(&piece(leaning.clone(), leaning_size, false)).unwrap();
    assert!(fault.ends_with("its corners are not square"), "{fault}");
    let fault = size_fault(&piece(leaning, size(ten + 1_000_000, 6_000_000), true)).unwrap();
    assert!(fault.ends_with("corners are not square"), "{fault}");
    assert_eq!(
        size_fault(&piece(upright, size(10_770_330, 5_385_165), false)),
        None
    );
}

/// A move in two legs (ADR 0014, check 5): a step may leave its part still
/// held where a later step moves the same part, and every place along each
/// leg is still checked. The dropped stub rises 1/4 in into the room above
/// its tenon, still held across its Y, then comes out: it keeps the whole
/// suite, turned and mirrored. A first leg 1/64 in too long runs the tenon
/// into the mortise's top, 1/64 x 1/2 x 2 in = 1/64 in3 (about 0.256 mm3)
/// at the end of the leg; and a move that stops after the first leg leaves
/// the part held, which the last leg may not.
#[test]
fn a_move_in_two_legs_is_checked_along_both() {
    use dropped::{DroppedStub, Legs};
    let registry = Registry::of(vec![Box::new(DroppedStub(Legs::Both))]);
    let (mut failures, _) = case_failures(&registry);
    failures.extend(turned_failures(&registry).0);
    failures.extend(mirror_failures(&registry).0);
    assert!(failures.is_empty(), "{}", failures.join("\n"));

    let too_long = Registry::of(vec![Box::new(DroppedStub(Legs::FirstTooLong))]);
    let (failures, _) = case_failures(&too_long);
    assert!(
        failures
            .iter()
            .any(|failure| failure.contains("step 0: ") && failure.contains("shared")),
        "{}",
        failures.join("\n")
    );

    let first_only = Registry::of(vec![Box::new(DroppedStub(Legs::FirstOnly))]);
    let (failures, _) = case_failures(&first_only);
    assert!(
        failures
            .iter()
            .any(|failure| failure.contains("step 0: ") && failure.contains("still held")),
        "{}",
        failures.join("\n")
    );
}

/// The pegged stub under its own key, with its peg said to sit in a third
/// part, `within` 2 where a joint has parts 0 and 1 only; or, `void`, with
/// a void there instead (its post's mortise again). Made up to show that
/// the suite reports such a kind rather than failing on it.
struct InAThirdPart {
    void: bool,
}

impl JointKind for InAThirdPart {
    fn key(&self) -> &'static str {
        pegged::PeggedStub.key()
    }
    fn rules(&self) -> u32 {
        pegged::PeggedStub.rules()
    }
    fn name(&self) -> &'static str {
        "In a third part"
    }
    fn about(&self) -> &'static str {
        "The pegged stub with its peg, or a void, in a part the joint does not have."
    }
    fn params(&self) -> &'static [kerf_joints::Param] {
        pegged::PeggedStub.params()
    }
    fn accepts(&self, site: &kerf_joints::Site) -> Result<(), kerf_joints::Says> {
        pegged::PeggedStub.accepts(site)
    }
    fn resolve(&self, site: &kerf_joints::Site, joint: &kerf_core::Joint) -> kerf_joints::Values {
        pegged::PeggedStub.resolve(site, joint)
    }
    fn check(
        &self,
        site: &kerf_joints::Site,
        values: &kerf_joints::Values,
    ) -> Vec<kerf_joints::Finding> {
        pegged::PeggedStub.check(site, values)
    }
    fn cut(
        &self,
        site: &kerf_joints::Site,
        values: &kerf_joints::Values,
    ) -> Result<JointResult, kerf_joints::Says> {
        let mut result = pegged::PeggedStub.cut(site, values)?;
        if self.void {
            let solid = result.cuts[1].removes[0].solid.clone();
            result.voids.push(kerf_joints::Void { within: 2, solid });
        } else {
            result.accessories[0].within = 2;
        }
        Ok(result)
    }
    fn cases(&self) -> Vec<Case> {
        pegged::PeggedStub.cases()
    }
    fn refusals(&self) -> Vec<kerf_joints::Refusal> {
        Vec::new()
    }
}

/// An accessory or a void in a third part is refused by `derive`, as a
/// step that moves one is, and the suite reports each case of such a kind
/// as one that does not fit, in those words, rather than looking for the
/// part. Before `derive` refused them the suite failed on the index.
#[test]
fn a_kind_with_an_accessory_or_a_void_in_a_third_part_is_reported() {
    for (void, words) in [
        (false, "an accessory sits in a third part"),
        (true, "a void is in a third part"),
    ] {
        let registry = Registry::of(vec![Box::new(InAThirdPart { void })]);
        let (failures, cases) = case_failures(&registry);
        assert_eq!(cases, 2);
        assert_eq!(failures.len(), 2, "{}", failures.join("\n"));
        for failure in &failures {
            assert!(
                failure.contains("/ fits: ") && failure.contains(words),
                "{failure}"
            );
        }
    }
}

/// The mirror clause by hand, so that it is not only the code agreeing
/// with itself: a mortise and tenon whose tenon is set off centre, flush
/// with the end of the post ("corner, tenon flush with the end of the
/// post"), mirrored square to Z at 1,000 mm.
///
/// The post is 3 1/2 in (88.9 mm) square and 30 in (762 mm) tall, standing
/// at the origin: it runs from -44.45 to 44.45 mm across X and Y, and up
/// from 0 to 762 mm. The rail is 3 1/2 by 1 1/2 in (88.9 by 38.1 mm), on
/// edge along +X with its end on the post's face at X = 44.45 mm and its
/// upper edge level with the post's top: from 762 - 88.9 = 673.1 mm up to
/// 762 mm.
///
/// The tenon is worked out as the kind's rules say: a third of the rail's
/// 38.1 mm, 12.7 mm (1/2 in), centred across the rail, so from -6.35 to
/// 6.35 mm across Y; half the rail's width, 44.45 mm (1 3/4 in), set back
/// nothing from the post's top, so from 762 - 44.45 = 717.55 mm up to
/// 762 mm; and five times its thickness, 63.5 mm, long, which is less
/// than three quarters of the post's 88.9 mm depth (66.675 mm), so into
/// the post from 44.45 mm to 44.45 - 63.5 = -19.05 mm across X. The
/// mortise takes 63.5 x 12.7 x 44.45 = 35,846.7025 mm3 from the post.
///
/// In the mirror at 1,000 mm, a height z goes to 2,000 - z. The copy of
/// the post stands from 2,000 - 762 = 1,238 mm up to 2,000 mm, and its
/// mortise must be the image of the original's: X from -19.05 to 44.45
/// mm, Y from -6.35 to 6.35 mm, and Z from 2,000 - 762 = 1,238 mm up to
/// 2,000 - 717.55 = 1,282.45 mm, at the copy's bottom end. Had the
/// set-back been measured from the copy's top, it would be up at 1,955.55
/// to 2,000 mm.
#[test]
fn a_mirrored_mortise_lies_where_the_hand_puts_it() {
    use kerf_core::Axis;
    let registry = Registry::builtin();
    let case = kerf_joints::MortiseAndTenon
        .cases()
        .into_iter()
        .find(|case| case.name == "corner, tenon flush with the end of the post")
        .unwrap();
    // Every size worked by hand here is a whole number of hundredths of a
    // millimetre (10,000 nm each), so it is written as one.
    let hundredths = |count: i64| Length::from_nm(count * 10_000);
    let point = |x: i64, y: i64, z: i64| Point3::new(hundredths(x), hundredths(y), hundredths(z));
    let copy = mirrored_document(&registry, &case.document, Axis::Z, hundredths(100_000));
    let post = PartId::new(2);
    let derived = derive(&copy, &registry);
    assert_eq!(
        derived.joints.values().next().unwrap().state,
        JointState::Fits
    );

    // -44.45..44.45 mm across, 1238..2000 mm up.
    let blank: Solid = Cuboid::new(point(-4445, -4445, 123_800), point(4445, 4445, 200_000))
        .unwrap()
        .into();
    assert_eq!(in_world(&copy, post, &stored(&copy, post).into()), blank);
    let finished = in_world(&copy, post, &derived.parts[&post].solid);
    let removed = Solid::Difference(Box::new(blank), vec![finished.clone()]);
    // x -19.05..44.45, y -6.35..6.35, z 1238..1282.45 mm.
    let by_hand: Solid = Cuboid::new(point(-1905, -635, 123_800), point(4445, 635, 128_245))
        .unwrap()
        .into();
    let expected = Volume::from_nm3(63_500_000 * 12_700_000 * 44_450_000);
    assert!(volume(&by_hand).equals(expected));
    assert!(volume(&removed).equals(expected), "{}", volume(&removed));
    // All of what is removed is in the box worked by hand, and none of the
    // finished post is.
    let in_the_box = Solid::Intersection(vec![removed, by_hand.clone()]);
    assert!(volume(&in_the_box).equals(expected));
    assert!(volume(&Solid::Intersection(vec![by_hand, finished])).is_nothing());
}
