// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The joint contract (`docs/adr/0014-the-joint-contract.md`), checks 1 to
//! 6, over every kind in `Registry::builtin()` and every case each gives,
//! and every refusal each gives. A kind added to the registry is in here
//! with no other line. Check 7, saved and loaded, is `kerf-io`'s.
//!
//! Every failure is collected, with the kind, the case and the check, and
//! the test fails once at the end with all of them, so that a fault shows
//! which checks it breaks.

// A test file: its helpers may unwrap, as its tests may (`clippy.toml`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, Length, Orientation, PartId, Point3, Square};
use kerf_geom::{Cuboid, Extent, Solid, Stance, Volume, box_volume, measure, part_blank};
use kerf_joints::{Case, Deed, Derived, JointKind, JointResult, JointState, Registry, derive};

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

    // 1. No overlap.
    let shared = volume(&Solid::Intersection(finished.clone()));
    if !shared.is_nothing() {
        fail("1 no overlap", format!("the finished parts share {shared}"));
    }

    // 2. No gap that was not meant.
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
    let gap = volume(&Solid::Union(envelope)).less(volume(&Solid::Union(finished.clone())));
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
            format!("the envelope less the finished parts is {gap}, the declared voids {declared}"),
        );
    }
    for void in &voids {
        for part in &finished {
            let inside = volume(&Solid::Intersection(vec![void.clone(), part.clone()]));
            if !inside.is_nothing() {
                fail(
                    "2 no gap",
                    format!("a void shares {inside} with a finished part"),
                );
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

    // 4. Sound solids, each in one piece.
    for part in parts {
        let measured = measure(&derived.parts[&part].solid).unwrap();
        if !(measured.sound && measured.pieces == 1 && measured.volume.is_something()) {
            fail("4 sound", format!("{part}: {measured:?}"));
        }
    }

    // 5. Comes apart.
    if result.steps.is_empty() {
        fail("5 comes apart", "no steps".to_owned());
    }
    let mut placed = finished.clone();
    for (number, step) in result.steps.iter().enumerate() {
        let mover = step.moves;
        let world = stance(document, parts[mover]).direction(step.along);
        let shifted = |by: i64| {
            let offset = Point3::default().with(
                world.axis,
                Length::from_nm(if world.positive { by } else { -by }),
            );
            placed[mover].moved(Square::IDENTITY, offset).unwrap()
        };
        let travel = step.travel.nm();
        let mut places: Vec<i64> = (0..=8).map(|eighth| travel * eighth / 8).collect();
        places.push(travel + PAST.nm());
        for by in places {
            let both = Solid::Intersection(vec![shifted(by), placed[1 - mover].clone()]);
            let shared = volume(&both);
            if !shared.is_nothing() {
                fail(
                    "5 comes apart",
                    format!("step {number}: {shared} shared {by} nm along the way"),
                );
            }
        }
        // Having travelled that far it is held by nothing: across each of
        // the two other axes it can move 1 mm one way or the other and
        // still share nothing. A travel too short leaves it held.
        let there = shifted(travel);
        for axis in kerf_core::Axis::ALL
            .into_iter()
            .filter(|axis| *axis != world.axis)
        {
            let free = [ACROSS.nm(), -ACROSS.nm()].into_iter().any(|by| {
                let offset = Point3::default().with(axis, Length::from_nm(by));
                let moved = there.moved(Square::IDENTITY, offset).unwrap();
                volume(&Solid::Intersection(vec![moved, placed[1 - mover].clone()])).is_nothing()
            });
            if !free {
                fail(
                    "5 comes apart",
                    format!(
                        "step {number}: after {travel} nm it is still held across {axis:?}: \
                         1 mm either way shares wood"
                    ),
                );
            }
        }
        placed[mover] = shifted(travel + PAST.nm());
    }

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
}

#[test]
fn every_kind_keeps_the_contract_on_every_case() {
    let registry = Registry::builtin();
    let mut report = Report {
        failures: Vec::new(),
    };
    let mut count = 0;
    for kind in registry.kinds() {
        let cases = kind.cases();
        assert!(!cases.is_empty(), "{} gives no cases", kind.key());
        for case in &cases {
            check_case(&registry, kind, case, &mut report);
            count += 1;
        }
    }
    assert!(
        report.failures.is_empty(),
        "{} failures over {count} cases:\n{}",
        report.failures.len(),
        report.failures.join("\n")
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
    use kerf_core::Axis;
    let registry = Registry::builtin();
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
                    check_case(&registry, kind, &turned(case, [first, second]), &mut report);
                    count += 1;
                }
            }
        }
    }
    assert!(
        report.failures.is_empty(),
        "{} failures over {count} turned cases:\n{}",
        report.failures.len(),
        report.failures.join("\n")
    );
    eprintln!("the contract held over {count} turned cases");
}

#[test]
fn every_kind_refuses_what_it_must_with_the_words_expected() {
    let registry = Registry::builtin();
    let mut failures = Vec::new();
    for kind in registry.kinds() {
        let refusals = kind.refusals();
        assert!(!refusals.is_empty(), "{} gives no refusals", kind.key());
        for refusal in refusals {
            let document = &refusal.case.document;
            let derived = derive(document, &registry);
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
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
