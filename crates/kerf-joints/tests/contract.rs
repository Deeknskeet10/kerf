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
//! Every failure is collected, with the kind, the case and the check, and
//! the test fails once at the end with all of them, so that a fault shows
//! which checks it breaks.

// A test file: its helpers may unwrap, as its tests may (`clippy.toml`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, Length, Meeting, Orientation, PartId, Point3, Square};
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
    let registry = Registry::builtin();
    let mut report = Report {
        failures: Vec::new(),
    };
    let mut count = 0;
    for kind in registry.kinds() {
        for case in &with_butts(kind) {
            for across in kerf_core::Axis::ALL {
                check_mirrored(&registry, kind, case, across, &mut report);
                count += 1;
            }
        }
    }
    assert!(
        report.failures.is_empty(),
        "{} failures over {count} mirrored cases:\n{}",
        report.failures.len(),
        report.failures.join("\n")
    );
    eprintln!("the mirror clause held over {count} mirrored cases");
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
