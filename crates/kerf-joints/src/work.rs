// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! From a document to its finished parts (`docs/adr/0013-what-a-joint-does-to-a-part.md`).
//!
//! Each joint is worked out from the stored boxes of its two parts and
//! from nothing another joint did. Then each part grows at each face by
//! the most any of its joints asks there, where its stock can give it, and
//! its finished solid is its stored box less everything its joints
//! remove, with everything they keep joined on after, and the corner
//! between any two growths over whole faces that share an edge
//! ([`corners`]). All of it is exact: no kernel and no float.

use std::collections::BTreeMap;

use kerf_core::{
    Axis, Direction, Document, Face, Joint, JointId, Length, Part, PartId, PartSize, Side, Sizing,
    Value, size_notes,
};
use kerf_geom::{Extent, Prism, Solid, Stance, middle, part_blank};

use crate::boxes::{beyond, face, halfway, middle as box_middle, step, with_face};
use crate::{
    Bit, Deed, Derived, Feature, Finding, JointKind, JointResult, JointState, Level, ParamKind,
    Piece, Registry, Says, Shaped, Site, Worked, says,
};

/// Works out every joint and every part of `document` with the kinds of
/// `registry`.
///
/// A joint whose kind is not known, whose rules are newer than its kind's,
/// whose parts do not stand the way it says, that has a value `Wrong`, or
/// that its kind cannot cut, does not fit: it cuts nothing, grows nothing,
/// and both its parts are `unsure`. So does a joint that would grow a part
/// wider or thicker than its stock gives: where several together would,
/// the one that asks the most at a face, until the rest fit.
#[must_use]
pub fn derive(document: &Document, registry: &Registry) -> Derived {
    let mut joints: BTreeMap<JointId, Worked> = document
        .joints()
        .iter()
        .map(|joint| (joint.id, work_one(document, registry, joint)))
        .collect();
    refuse_growth_past_stock(document, &mut joints);

    let mut parts = BTreeMap::new();
    for part in document.parts() {
        if let Some(shaped) = shape(document, part, &joints) {
            parts.insert(part.id, shaped);
        }
    }
    Derived { parts, joints }
}

/// One joint, worked out alone.
fn work_one(document: &Document, registry: &Registry, joint: &Joint) -> Worked {
    let site = Site::of(document, &joint.meeting);
    let at = site.as_ref().map_or_else(
        |_| between(document, joint),
        |site| where_they_meet(document, site),
    );
    let stands = site.as_ref().ok().map(|site| site.meeting);
    let refused = |says: Says, values: Option<_>, findings: Vec<Finding>| Worked {
        state: JointState::DoesNotFit(says),
        values,
        findings,
        result: None,
        at,
        stands,
    };
    let Some(kind) = registry.kind(&joint.kind) else {
        return refused(
            says![
                "This Kerf does not know the joint \"",
                joint.kind.clone(),
                "\". It may have been made by a newer Kerf. It is kept as it is and cuts nothing."
            ],
            None,
            Vec::new(),
        );
    };
    if joint.rules > kind.rules() {
        return refused(
            says![
                "This ",
                kind.name().to_lowercase(),
                " was made by a newer Kerf, whose rules this one does not have. It is kept as \
                 it is and cuts nothing."
            ],
            None,
            Vec::new(),
        );
    }
    let site = match site {
        Ok(site) => site,
        Err(why) => return refused(why, None, Vec::new()),
    };
    if let Err(why) = kind.accepts(&site) {
        return refused(why, None, Vec::new());
    }
    let mut findings = setting_findings(kind, joint);
    let beyond = beyond_reach(kind, joint);
    if !beyond.is_empty() {
        // The kind never sees a value past the door: the joint is worked
        // out without it, so that its other values still show, and is
        // refused in the door's words.
        let within = Joint {
            settings: joint
                .settings
                .iter()
                .filter(|setting| {
                    !beyond
                        .iter()
                        .any(|finding| finding.about == setting.key.as_str())
                })
                .cloned()
                .collect(),
            ..joint.clone()
        };
        let values = held_to_door(kind.resolve(&site, &within));
        let says = beyond[0].says.clone();
        findings.extend(beyond);
        return refused(says, Some(values), findings);
    }
    let values = held_to_door(kind.resolve(&site, joint));
    findings.extend(kind.check(&site, &values));
    if let Some(wrong) = findings
        .iter()
        .find(|finding| finding.level == Level::Wrong)
    {
        let says = wrong.says.clone();
        return refused(says, Some(values), findings);
    }
    match kind.cut(&site, &values).and_then(sound) {
        Ok(result) => Worked {
            state: JointState::Fits,
            values: Some(values),
            findings,
            result: Some(result),
            at,
            stands,
        },
        Err(why) => refused(why, Some(values), findings),
    }
}

/// What is wrong with the settings a joint holds, whatever its kind works
/// out: a key the kind does not have, and a value of the wrong sort.
fn setting_findings(kind: &dyn JointKind, joint: &Joint) -> Vec<Finding> {
    let mut findings = Vec::new();
    for setting in &joint.settings {
        let Some(param) = kind.params().iter().find(|param| param.key == setting.key) else {
            findings.push(Finding {
                level: Level::Warning,
                says: says![
                    "This joint holds a setting \"",
                    setting.key.clone(),
                    "\" that a ",
                    kind.name().to_lowercase(),
                    " does not have. It does nothing."
                ],
                about: "",
            });
            continue;
        };
        let (fits, sort) = match (param.kind, &setting.value) {
            (ParamKind::Length, Value::Length(_))
            | (ParamKind::Count, Value::Count(_))
            | (ParamKind::Toggle, Value::Toggle(_))
            | (ParamKind::Slope, Value::Slope { .. }) => (true, ""),
            (ParamKind::Choice(choices), Value::Choice(choice)) => (
                choices.iter().any(|offered| offered.key == choice),
                "one of the choices listed",
            ),
            (ParamKind::Length, _) => (false, "a length"),
            (ParamKind::Count, _) => (false, "a whole number"),
            (ParamKind::Toggle, _) => (false, "yes or no"),
            (ParamKind::Choice(_), _) => (false, "one of the choices listed"),
            (ParamKind::Slope, _) => (false, "a slope"),
        };
        if !fits {
            // The label may stand for a part by `{first}` or `{second}`:
            // said by the part's name, as the panel shows it.
            let bits = [
                vec![Bit::from("The setting \"")],
                crate::naming::naming_parts(param.label, joint.meeting.parts()),
                vec![Bit::from(format!(
                    "\" holds the wrong sort of value: it takes {sort}."
                ))],
            ]
            .concat();
            findings.push(Finding {
                level: Level::Wrong,
                says: Says::of(bits),
                about: param.key,
            });
        }
    }
    findings
}

/// The most of anything a joint takes, and the most a slope's rise or run
/// may be: Kerf's own figure, far past any joint (a dovetail of 4096 tails,
/// a slope of 1 in 4096), and small enough that a set length, at most
/// `kerf_core::MAX_SIZE` (2^36 nm), times it stays far inside an `i64`.
pub const MOST_COUNT: u32 = 4096;

/// `values` with every count's most held to [`MOST_COUNT`], so that the
/// panel never offers a count the door refuses: a kind that works out its
/// most as a length over a size, a dowel's edge over its diameter, can
/// find more than that on a long part.
fn held_to_door(mut values: crate::Values) -> crate::Values {
    for resolved in &mut values.0 {
        if let crate::Limits::Count { least, most } = &mut resolved.limits {
            *most = (*most).min(MOST_COUNT);
            *least = (*least).min(*most);
        }
    }
    values
}

/// The settings of `joint` no kind may see, each refused in one sentence
/// that names it and its value: a count above [`MOST_COUNT`], and a slope
/// whose rise or run is above it. A length needs no door here: a document
/// holds none beyond `kerf_core::MAX_SIZE` either way.
fn beyond_reach(kind: &dyn JointKind, joint: &Joint) -> Vec<Finding> {
    let mut found = Vec::new();
    for setting in &joint.settings {
        let Some(param) = kind.params().iter().find(|param| param.key == setting.key) else {
            continue;
        };
        let what = match (param.kind, &setting.value) {
            (ParamKind::Count, Value::Count(count)) if *count > MOST_COUNT => {
                format!(
                    " is {count}, more than the {MOST_COUNT} of anything Kerf takes in one joint."
                )
            }
            (ParamKind::Slope, Value::Slope { rise, run })
                if *rise > MOST_COUNT || *run > MOST_COUNT =>
            {
                format!(
                    " is {rise} in {run}, and Kerf takes a slope's rise and run up to \
                     {MOST_COUNT} each."
                )
            }
            _ => continue,
        };
        let bits = [
            vec![Bit::from("The setting \"")],
            crate::naming::naming_parts(param.label, joint.meeting.parts()),
            vec![Bit::from(format!("\"{what} Set it within that."))],
        ]
        .concat();
        found.push(Finding {
            level: Level::Wrong,
            says: Says::of(bits),
            about: param.key,
        });
    }
    found
}

/// The result of a kind, if it keeps the rules of
/// `docs/adr/0013-what-a-joint-does-to-a-part.md`: growth of more than
/// nothing, at most once at a face, and at least one step apart; and
/// nothing moved, brought or left empty in a part other than its two.
fn sound(result: JointResult) -> Result<JointResult, Says> {
    let fault = |what: &str| {
        Err(says![
            "Kerf could not work this joint out (",
            what.to_owned(),
            "). Please report it."
        ])
    };
    if result.steps.is_empty() {
        return fault("it gives no way to take it apart");
    }
    if result.steps.iter().any(|step| step.moves > 1) {
        return fault("a step moves a third part");
    }
    if result
        .accessories
        .iter()
        .any(|accessory| accessory.within > 1)
    {
        return fault("an accessory sits in a third part");
    }
    if result.voids.iter().any(|void| void.within > 1) {
        return fault("a void is in a third part");
    }
    for cut in &result.cuts {
        for (place, growth) in cut.grows.iter().enumerate() {
            if !growth.by.is_positive() {
                return fault("it grows a part by nothing");
            }
            if cut.grows[..place]
                .iter()
                .any(|earlier| earlier.face == growth.face)
            {
                return fault("it grows one face twice");
            }
        }
    }
    Ok(result)
}

/// Where the parts of a joint meet, in the world: the middle of the
/// shared rectangle or box.
fn where_they_meet(document: &Document, site: &Site) -> kerf_core::Point3 {
    let middle_there = box_middle(site.shared(0));
    document
        .part(site.parts[0].part)
        .and_then(|part| Stance::of(&part.placement))
        .and_then(|stance| stance.point(middle_there))
        .unwrap_or(middle_there)
}

/// The point halfway between the middles of a joint's two parts, in the
/// world, for a joint whose parts do not meet the way it says.
fn between(document: &Document, joint: &Joint) -> kerf_core::Point3 {
    let middle_of = |id: PartId| {
        let part = document.part(id)?;
        Some(middle(document.size_of(id)?, &part.placement))
    };
    let [one, other] = joint.meeting.parts();
    match (middle_of(one), middle_of(other)) {
        (Some(one), Some(other)) => halfway(one, other),
        (Some(only), None) | (None, Some(only)) => only,
        (None, None) => kerf_core::Point3::default(),
    }
}

/// How far a part grows at each face: the most any joint that fits asks
/// there.
fn growth_of(
    part: PartId,
    document: &Document,
    joints: &BTreeMap<JointId, Worked>,
) -> BTreeMap<Face, Length> {
    let mut found: BTreeMap<Face, Length> = BTreeMap::new();
    for joint in document.joints_of(part) {
        let Some(result) = joints
            .get(&joint.id)
            .and_then(|worked| worked.result.as_ref())
        else {
            continue;
        };
        for (place, id) in joint.meeting.parts().into_iter().enumerate() {
            if id != part {
                continue;
            }
            for growth in &result.cuts[place].grows {
                let most = found.entry(growth.face).or_insert(Length::ZERO);
                *most = (*most).max(growth.by);
            }
        }
    }
    found
}

/// Refuses the joints that would grow a part past what its stock gives
/// across the width or the thickness, and says by how much.
///
/// Where a part's growth on a side passes its stock, the joint or joints
/// that ask the most at one face there are refused: the face that grows
/// further, or the first of the two where they grow as far. Then it goes
/// round again with what is left, until every part fits its stock. So a
/// joint that fits alone is not refused for one that does not. Each round
/// refuses at least one joint that fitted, so it ends.
fn refuse_growth_past_stock(document: &Document, joints: &mut BTreeMap<JointId, Worked>) {
    loop {
        let refusals = growth_refusals(document, joints);
        if refusals.is_empty() {
            return;
        }
        for (id, says) in refusals {
            if let Some(worked) = joints.get_mut(&id)
                && worked.result.is_some()
            {
                worked.result = None;
                worked.state = JointState::DoesNotFit(says);
            }
        }
    }
}

/// One round of [`refuse_growth_past_stock`]: the joints that ask the most
/// at a face of a part that its stock cannot give, with what each is told.
fn growth_refusals(
    document: &Document,
    joints: &BTreeMap<JointId, Worked>,
) -> Vec<(JointId, Says)> {
    let mut refusals: Vec<(JointId, Says)> = Vec::new();
    for part in document.parts() {
        let (Some(stock), Some(size)) = (document.stock(&part.stock), document.size_of(part.id))
        else {
            continue;
        };
        let growth = growth_of(part.id, document, joints);
        let at = |face: Face| growth.get(&face).copied().unwrap_or(Length::ZERO);
        for (side, faces, stored, wider) in [
            (Side::Width, [Face::Right, Face::Left], size.width, "wider"),
            (
                Side::Thickness,
                [Face::Front, Face::Back],
                size.thickness,
                "thicker",
            ),
        ] {
            let grown = at(faces[0]).nm() + at(faces[1]).nm();
            if grown == 0 {
                continue;
            }
            let Some(most) = stock.side(side).most() else {
                continue;
            };
            let excess = stored.nm() + grown - most.nm();
            if excess <= 0 {
                continue;
            }
            // The face that grows further; the first where both grow as far.
            let face = if at(faces[1]) > at(faces[0]) {
                faces[1]
            } else {
                faces[0]
            };
            let asked = at(face);
            for joint in document.joints_of(part.id) {
                let Some(result) = joints
                    .get(&joint.id)
                    .and_then(|worked| worked.result.as_ref())
                else {
                    continue;
                };
                let asks_most = joint
                    .meeting
                    .parts()
                    .into_iter()
                    .enumerate()
                    .filter(|(_, id)| *id == part.id)
                    .any(|(place, _)| {
                        result.cuts[place]
                            .grows
                            .iter()
                            .any(|growth| growth.face == face && growth.by == asked)
                    });
                if asks_most {
                    refusals.push((
                        joint.id,
                        says![
                            part.id,
                            " would have to be ",
                            Length::from_nm(excess),
                            " ",
                            wider,
                            " than its stock gives to take this joint. Make ",
                            part.id,
                            " smaller by that much, or the joint shallower."
                        ],
                    ));
                }
            }
        }
    }
    refusals
}

/// One part, worked out. `None` only for a part whose stock is missing,
/// which a document does not hold.
fn shape(document: &Document, part: &Part, joints: &BTreeMap<JointId, Worked>) -> Option<Shaped> {
    let stock = document.stock(&part.stock)?;
    let size = part.size(stock);
    let stored = part_blank(size).ok()?;
    let growth = growth_of(part.id, document, joints);
    let at = |face: Face| growth.get(&face).copied().unwrap_or(Length::ZERO);
    let add = |length: Length, one: Face, other: Face| {
        Length::from_nm(length.nm() + at(one).nm() + at(other).nm())
    };
    let blank = PartSize {
        width: add(size.width, Face::Right, Face::Left),
        thickness: add(size.thickness, Face::Front, Face::Back),
        length: add(size.length, Face::Top, Face::Bottom),
    };

    let mut features = Vec::new();
    let mut unsure = false;
    for joint in document.joints_of(part.id) {
        let Some(worked) = joints.get(&joint.id) else {
            continue;
        };
        let Some(result) = &worked.result else {
            unsure = true;
            continue;
        };
        for (place, id) in joint.meeting.parts().into_iter().enumerate() {
            if id != part.id {
                continue;
            }
            let cut = &result.cuts[place];
            for growth in &cut.grows {
                features.extend(growth.keeps.iter().map(|piece| Feature {
                    joint: joint.id,
                    deed: Deed::Kept,
                    piece: piece.clone(),
                }));
            }
            features.extend(cut.removes.iter().map(|piece| Feature {
                joint: joint.id,
                deed: Deed::Removed,
                piece: piece.clone(),
            }));
        }
    }

    let own = Extent {
        min: stored.min(),
        max: stored.max(),
    };
    let corners = corners(own, &faces_of(part.id, document, joints));
    // The corners come last: `carried_on` knows them by their place.
    let first_corner = features.len();
    features.extend(corners);
    carried_on(own, &growth, &mut features, first_corner);
    let solid = finished(Solid::Cuboid(stored), &features);
    let mut grown_part = part.clone();
    grown_part.length = blank.length;
    if blank.width != size.width {
        grown_part.width = Sizing::Own(blank.width);
    }
    if blank.thickness != size.thickness {
        grown_part.thickness = Sizing::Own(blank.thickness);
    }
    Some(Shaped {
        blank,
        growth: growth.into_iter().collect(),
        solid,
        features,
        notes: size_notes(&grown_part, stock),
        unsure,
    })
}

/// The face each piece a part keeps is kept past, by joint: for each joint
/// of `part` that fits, the face of each growth and the pieces it keeps.
fn faces_of(
    part: PartId,
    document: &Document,
    joints: &BTreeMap<JointId, Worked>,
) -> Vec<(JointId, Face, Vec<Solid>)> {
    let mut found = Vec::new();
    for joint in document.joints_of(part) {
        let Some(result) = joints
            .get(&joint.id)
            .and_then(|worked| worked.result.as_ref())
        else {
            continue;
        };
        for (place, id) in joint.meeting.parts().into_iter().enumerate() {
            if id != part {
                continue;
            }
            for growth in &result.cuts[place].grows {
                found.push((
                    joint.id,
                    growth.face,
                    growth
                        .keeps
                        .iter()
                        .map(|piece| piece.solid.clone())
                        .collect(),
                ));
            }
        }
    }
    found
}

/// What a corner between two growths is called among a part's features.
const CORNER: &str = "corner";

/// The corners a part keeps between two of its growths.
///
/// The rule: where two growths of one part, at two faces that share an
/// edge, each keep a piece that covers the whole of its face (a box that
/// spans the part's stored box across both of the face's own directions),
/// the block between them is part of the part: as far out past the one
/// face as the furthest such piece there reaches, as far past the other as
/// the furthest such piece there reaches, and the part's whole stored size
/// along the edge the two faces share. A growth that keeps less than its
/// whole face, a tenon at an end or a tongue along an edge, gets no
/// corner. So a panel grown into a rail at its end and into a stile at its
/// edge is one block, as its blank is, and as the cut list gives it.
///
/// The corner is counted as kept by the joint of the first of the two
/// faces, in the order of [`Face`], but it is both joints' wood:
/// [`carried_on`] cuts it with a removal by either. Corners are found two
/// faces at a time, so with whole-face growths on three axes the block at
/// the vertex where the three meet, past all three faces, is left empty.
fn corners(stored: Extent, growths: &[(JointId, Face, Vec<Solid>)]) -> Vec<Feature> {
    // The furthest whole-face piece past each face, and its joint.
    let mut whole: BTreeMap<Face, (Length, JointId)> = BTreeMap::new();
    for (joint, grown, pieces) in growths {
        let outward = grown.outward();
        for piece in pieces {
            let Solid::Cuboid(cuboid) = piece else {
                continue;
            };
            let spans = Axis::ALL
                .into_iter()
                .filter(|axis| *axis != outward.axis)
                .all(|axis| {
                    cuboid.min().along(axis) <= stored.min.along(axis)
                        && stored.max.along(axis) <= cuboid.max().along(axis)
                });
            if !spans {
                continue;
            }
            let piece_box = Extent {
                min: cuboid.min(),
                max: cuboid.max(),
            };
            let reach = beyond(face(piece_box, outward), face(stored, outward), outward);
            if !reach.is_positive() {
                continue;
            }
            let entry = whole.entry(*grown).or_insert((Length::ZERO, *joint));
            if reach > entry.0 {
                *entry = (reach, *joint);
            }
        }
    }
    let mut found = Vec::new();
    let faces: Vec<(Face, (Length, JointId))> = whole.into_iter().collect();
    for (place, (one, (one_reach, joint))) in faces.iter().enumerate() {
        for (other, (other_reach, _)) in &faces[place + 1..] {
            let (a, b) = (one.outward(), other.outward());
            if a.axis == b.axis {
                continue;
            }
            let mut block = stored;
            for (way, reach) in [(a, *one_reach), (b, *other_reach)] {
                let at = face(stored, way);
                block = with_face(
                    with_face(block, way.reversed(), at),
                    way,
                    step(at, reach, way),
                );
            }
            if let Ok(solid) = crate::boxes::solid(block) {
                found.push(Feature {
                    joint: *joint,
                    deed: Deed::Kept,
                    piece: Piece {
                        label: CORNER,
                        solid,
                    },
                });
            }
        }
    }
    found
}

/// Carries each housing that runs out through an end of a part on through
/// whatever the part is grown by at that end.
///
/// The rule (ADR 0013): a housing that runs out through an end of a part
/// runs on through whatever the part is grown by at that end, as the saw
/// or the router does. A piece one joint removes that crosses the face of
/// an end of the stored part, starting inside it and passing out through
/// it, is carried on past that face to as far as the part grows there,
/// and [`crate::REACH`] more; and what it is carried on through is taken
/// from every piece another joint keeps past that end. So a drawer side's
/// groove for the bottom runs on through the tail a half-blind dovetail
/// grows past the side's end, and the bottom's corner sits in it. A
/// removal that stops short of the end is left as it is, as is one that is
/// neither a box nor a prism along the part's length; a joint's own pieces
/// are never cut by its own removals, but for a corner between two
/// growths, which is the wood of both its joints and is cut by every
/// removal carried on. The corners are the features from `first_corner`
/// on.
fn carried_on(
    stored: Extent,
    growth: &BTreeMap<Face, Length>,
    features: &mut [Feature],
    first_corner: usize,
) {
    for end in [Face::Top, Face::Bottom] {
        let by = growth.get(&end).copied().unwrap_or(Length::ZERO);
        if !by.is_positive() {
            continue;
        }
        let outward = end.outward();
        let at = face(stored, outward);
        let reach_to = step(at, Length::from_nm(by.nm() + crate::REACH.nm()), outward);
        let housings: Vec<(JointId, Solid)> = features
            .iter()
            .filter(|feature| feature.deed == Deed::Removed)
            .filter_map(|feature| {
                let bounds = feature.piece.solid.bounds()?;
                let out_past = beyond(face(bounds, outward), at, outward).is_positive();
                let starts_inside = beyond(face(bounds, outward.reversed()), at, outward).nm() < 0;
                if !(out_past && starts_inside) {
                    return None;
                }
                run_on(&feature.piece.solid, bounds, outward, reach_to)
                    .map(|solid| (feature.joint, solid))
            })
            .collect();
        if housings.is_empty() {
            continue;
        }
        for (place, feature) in features
            .iter_mut()
            .enumerate()
            .filter(|(_, feature)| feature.deed == Deed::Kept)
        {
            let Some(bounds) = feature.piece.solid.bounds() else {
                continue;
            };
            if !beyond(face(bounds, outward), at, outward).is_positive() {
                continue;
            }
            let corner = place >= first_corner;
            let through: Vec<Solid> = housings
                .iter()
                .filter(|(joint, _)| corner || *joint != feature.joint)
                .map(|(_, solid)| solid.clone())
                .collect();
            if through.is_empty() {
                continue;
            }
            feature.piece.solid = Solid::Difference(Box::new(feature.piece.solid.clone()), through);
        }
    }
}

/// `solid`, a removal whose box is `bounds`, carried on along `outward` to
/// `to`: a box made longer, or a prism along that axis pushed further.
/// `None` for any other shape, which is left as it is.
fn run_on(solid: &Solid, bounds: Extent, outward: Direction, to: Length) -> Option<Solid> {
    match solid {
        Solid::Cuboid(_) => crate::boxes::solid(with_face(bounds, outward, to)).ok(),
        Solid::Prism(prism) if prism.axis() == outward.axis => {
            let (from, until) = if outward.positive {
                (prism.from(), prism.to().max(to))
            } else {
                (prism.from().min(to), prism.to())
            };
            Prism::new(prism.axis(), prism.outline().to_vec(), from, until)
                .ok()
                .map(Solid::Prism)
        }
        _ => None,
    }
}

/// The finished solid: `Union[Difference(stored box, [everything
/// removed]), everything kept]`, with no union or difference where there
/// is nothing to add or take away, so the tree stays shallow.
///
/// The removals are taken from the stored box alone and the kept wood is
/// joined on after (`docs/adr/0013-what-a-joint-does-to-a-part.md`). A
/// removal that runs out through a face is cut [`crate::REACH`] past it,
/// and past an end that may be where another joint keeps a tenon: taken
/// after the kept wood, a groove so notched the tenon's root. A housing
/// that runs out through an end is carried on through what is kept past
/// that end before this, by [`carried_on`], so the kept pieces come here
/// with it already cut through them.
pub(crate) fn finished(stored: Solid, features: &[Feature]) -> Solid {
    let kept: Vec<Solid> = features
        .iter()
        .filter(|feature| feature.deed == Deed::Kept)
        .map(|feature| feature.piece.solid.clone())
        .collect();
    let removed: Vec<Solid> = features
        .iter()
        .filter(|feature| feature.deed == Deed::Removed)
        .map(|feature| feature.piece.solid.clone())
        .collect();
    let cut = if removed.is_empty() {
        stored
    } else {
        Solid::Difference(Box::new(stored), removed)
    };
    if kept.is_empty() {
        cut
    } else {
        let mut all = vec![cut];
        all.extend(kept);
        Solid::Union(all)
    }
}
