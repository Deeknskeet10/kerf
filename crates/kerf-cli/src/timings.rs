// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `timings`: how long the steps from a document to its finished parts
//! take, on a made-up project of 200 parts and 300 joints.
//!
//! `docs/milestone-2-plan.md` asks for these times against the SPEC's
//! targets, reported and not gating. So the command reports and never fails
//! on a time: it fails only if the project cannot be built.
//!
//! The project is made up, and its output says so. It is 25 ladders, each
//! of two posts and six rails between them: 8 parts and 12 joints a ladder,
//! one joint at each end of each rail. The stock is `kerf_joints::made_up`'s,
//! which says in its source that no mill sells it. The kind of joint is
//! found through the registry and named by none here: the first kind that
//! fits and cuts something, which the line names.

use std::time::{Duration, Instant};

use kerf_core::{Axis, Contents, Document, Joint, Length, Part, PartId, Point3, Square};
use kerf_geom::{Meshes, solid_mesh};
use kerf_joints::made_up::{self, inches_64, plus};
use kerf_joints::{JointState, Registry, clashes, derive, new_joint, offers};

use crate::error::CliError;

/// How many ladders the project has.
const LADDERS: usize = 25;

/// How many rails each ladder has between its two posts.
const RAILS: usize = 6;

/// What the made-up project holds and how long each step took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timed {
    /// How many parts.
    pub parts: usize,
    /// How many joints.
    pub joints: usize,
    /// What the kinds of the joints are called, each once, in the order
    /// they first come.
    pub kinds: Vec<&'static str>,
    /// How many of them fit.
    pub fitting: usize,
    /// How many distinct finished solids were meshed.
    pub solids: usize,
    /// How many pairs of parts run into each other. None, as it is built.
    pub clashes: usize,
    /// How long `derive` took.
    pub derive: Duration,
    /// How long meshing every part's finished solid took, one by one, with
    /// nothing shared.
    pub every_mesh: Duration,
    /// How long meshing them took with equal solids meshed once, as `shot`
    /// and the app do, with nothing kept from before.
    pub meshes: Duration,
    /// How long the clash check took.
    pub clash_check: Duration,
}

/// Builds the made-up project, works it out, meshes it and checks it for
/// clashes, timing each step, and says what it found in one line.
///
/// # Errors
///
/// Returns an error if the project cannot be built, a part has no mesh, or
/// the registry has no kind that fits a rail and a post.
pub fn timings() -> Result<String, CliError> {
    let timed = run(&Registry::builtin())?;
    Ok(said(&timed))
}

/// The one line `timings` says.
fn said(timed: &Timed) -> String {
    let ms = |duration: Duration| format!("{:.1} ms", duration.as_secs_f64() * 1000.0);
    format!(
        "a made-up project, not a design: {} parts and {} joints ({}), {} of which fit; derive \
         took {}, meshing every part took {}, or {} for its {} distinct solids, the clash check \
         took {} and found {}",
        timed.parts,
        timed.joints,
        timed.kinds.join(", "),
        timed.fitting,
        ms(timed.derive),
        ms(timed.every_mesh),
        ms(timed.meshes),
        timed.solids,
        ms(timed.clash_check),
        match timed.clashes {
            0 => "no clash".to_owned(),
            1 => "1 clash".to_owned(),
            many => format!("{many} clashes"),
        }
    )
}

/// Builds, works out and times the made-up project with `registry`.
fn run(registry: &Registry) -> Result<Timed, CliError> {
    let document = project(registry)?;

    let started = Instant::now();
    let derived = derive(&document, registry);
    let derive_took = started.elapsed();

    // Every part through the kernel, as when nothing is shared.
    let started = Instant::now();
    for shaped in derived.parts.values() {
        solid_mesh(&shaped.solid)?;
    }
    let each_took = started.elapsed();

    // As `shot` and the app do it: equal solids once.
    let started = Instant::now();
    let mut meshes = Meshes::new();
    for shaped in derived.parts.values() {
        meshes.mesh(&shaped.solid)?;
    }
    let meshes_took = started.elapsed();

    let started = Instant::now();
    let found = clashes(&document, &derived);
    let clash_took = started.elapsed();

    let mut kinds = Vec::new();
    for joint in document.joints() {
        if let Some(kind) = registry.kind(&joint.kind)
            && !kinds.contains(&kind.name())
        {
            kinds.push(kind.name());
        }
    }

    Ok(Timed {
        parts: document.parts().len(),
        joints: document.joints().len(),
        kinds,
        fitting: derived
            .joints
            .values()
            .filter(|worked| worked.state == JointState::Fits)
            .count(),
        solids: meshes.len(),
        clashes: found.found.len(),
        derive: derive_took,
        every_mesh: each_took,
        meshes: meshes_took,
        clash_check: clash_took,
    })
}

/// The made-up project: [`LADDERS`] ladders of two posts and [`RAILS`]
/// rails, each rail joined at both ends.
///
/// Sizes, in sixty-fourths of an inch, all made up and all even so that
/// every part's middle is a whole nanometre:
///
/// - A post is 224 by 224 (3 1/2 in square) and, in ladder l (from 0),
///   3,072 + 16 l long (48 in, and a quarter inch more for each ladder). It
///   stands with its foot centred on its origin, so its faces across X are
///   112 either side of it.
/// - A rail is 224 wide and 96 thick (3 1/2 by 1 1/2 in) and, in ladder l,
///   1,280 + 16 l long (20 in and up), on edge along +X. It starts at the
///   first post's face at X = 112 and ends at 112 + span, which is the
///   second post's face: that post stands at span + 224.
/// - Rail k (from 0) has its top edge 384 (6 in) higher than the one
///   below, from 768 (12 in) up: the highest is at 768 + 5 x 384 = 2,688
///   (42 in), below the posts' tops at 3,072 or more. Its origin is half
///   its width below that edge.
/// - Ladder l stands at Y = l x 2,560 (40 in), well clear of the next.
///
/// So each ladder has three solids of its own: a rail, a post with six
/// mortises on its right side, and one with six on its left.
fn project(registry: &Registry) -> Result<Document, CliError> {
    let post = made_up::stock("post", inches_64(224), inches_64(224));
    let rail = made_up::stock("rail", inches_64(224), inches_64(96));
    let on_edge = made_up::lying(plus(Axis::Z), plus(Axis::X))
        .ok_or_else(|| CliError::MadeUp("no facing lays a rail on edge along X".to_owned()))?;
    let mut parts: Vec<Part> = Vec::new();
    let mut pairs = Vec::new();
    let mut next = 1_u64;
    let mut add = |parts: &mut Vec<Part>, name: &str, stock, length, facing: Square, at: Point3| {
        let id = next;
        next += 1;
        parts.push(made_up::part(id, name, stock, length, facing, at));
        kerf_core::PartId::new(id)
    };
    for ladder in 0..LADDERS {
        let count = i64::try_from(ladder).unwrap_or(0);
        let y = Length::from_nm(inches_64(2560).nm().saturating_mul(count));
        let at = |x: i64, z: i64| Point3::new(inches_64(x), y, inches_64(z));
        // Each ladder is a quarter inch wider and taller than the one
        // before, so that its parts' solids are its own.
        let span = 1280 + 16 * count;
        let tall = 3072 + 16 * count;
        let first = add(
            &mut parts,
            "Post",
            &post,
            inches_64(tall),
            made_up::STANDING,
            at(0, 0),
        );
        let second = add(
            &mut parts,
            "Post",
            &post,
            inches_64(tall),
            made_up::STANDING,
            at(span + 224, 0),
        );
        for step in 0..RAILS {
            let top = 768 + 384 * i64::try_from(step).unwrap_or(0);
            let id = add(
                &mut parts,
                "Rail",
                &rail,
                inches_64(span),
                on_edge,
                at(112, top - 112),
            );
            pairs.push((id, first));
            pairs.push((id, second));
        }
    }
    let loose = made_up::document(vec![post, rail], parts, Vec::new())
        .map_err(|error| CliError::MadeUp(error.to_string()))?;

    let mut joints: Vec<Joint> = Vec::new();
    let mut contents = loose.contents().clone();
    for (one, other) in pairs {
        let mut joint = first_that_cuts(&loose, registry, one, other)?;
        joint.id = kerf_core::JointId::new(u64::try_from(joints.len()).unwrap_or(0) + 1);
        joints.push(joint);
    }
    contents.joints = joints;
    Document::new(contents).map_err(|error| CliError::MadeUp(error.to_string()))
}

/// A joint between `one` and `other` of the first kind of `registry`, in
/// its order, that `offers` says fits where they meet and that cuts
/// something from one of them, so that the timings take in the kernel's
/// work. No kind is named here: which one it is is the registry's to say.
///
/// Whether a kind cuts is found by working out the two parts alone with a
/// joint of that kind between them.
fn first_that_cuts(
    loose: &Document,
    registry: &Registry,
    one: PartId,
    other: PartId,
) -> Result<Joint, CliError> {
    let offered = offers(loose, registry, one, other);
    let meeting = offered
        .meeting
        .map_err(|why| CliError::MadeUp(why.show(loose)))?;
    for offer in offered.kinds.iter().filter(|offer| offer.fits.is_ok()) {
        let Some(kind) = registry.kind(offer.key) else {
            continue;
        };
        let joint = new_joint(loose, kind, meeting);
        let alone = Document::new(Contents {
            parts: loose
                .parts()
                .iter()
                .filter(|part| part.id == one || part.id == other)
                .cloned()
                .collect(),
            joints: vec![joint.clone()],
            ..loose.contents().clone()
        })
        .map_err(|error| CliError::MadeUp(error.to_string()))?;
        let cuts = derive(&alone, registry)
            .joints
            .get(&joint.id)
            .and_then(|worked| worked.result.as_ref())
            .is_some_and(|result| result.cuts.iter().any(|cut| !cut.removes.is_empty()));
        if cuts {
            return Ok(joint);
        }
    }
    Err(CliError::MadeUp(format!(
        "no kind of joint fits {one} and {other} and cuts either"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 25 ladders of 2 posts and 6 rails is 25 x 8 = 200 parts, and a joint
    /// at each end of each rail is 25 x 6 x 2 = 300 joints. Every joint
    /// fits and nothing clashes: the two tenons in a post come from its two
    /// sides at heights 6 in apart.
    #[test]
    fn the_made_up_project_is_200_parts_and_300_joints_that_fit() {
        let timed = run(&Registry::builtin()).unwrap();
        assert_eq!((timed.parts, timed.joints), (200, 300));
        assert_eq!(timed.fitting, 300);
        assert_eq!(timed.clashes, 0);
        // Each ladder has its own sizes, and three solids: its rail, which
        // all six rails share, and its two posts, mortised on one side or
        // the other. 25 x 3 = 75.
        assert_eq!(timed.solids, 75);
        // Every rail meets its posts alike, so one kind joins them all.
        assert_eq!(timed.kinds.len(), 1, "{:?}", timed.kinds);
        let line = said(&timed);
        assert!(
            line.starts_with(&format!(
                "a made-up project, not a design: 200 parts and 300 joints ({}), 300 of which \
                 fit; derive took ",
                timed.kinds[0]
            )),
            "{line}"
        );
        assert!(line.ends_with("and found no clash"), "{line}");
    }

    /// Each joint of the made-up project fits and cuts something, so the
    /// timings take in the kernel's work on every joint.
    #[test]
    fn every_joint_of_the_made_up_project_cuts_something() {
        let registry = Registry::builtin();
        let document = project(&registry).unwrap();
        let derived = derive(&document, &registry);
        for joint in document.joints() {
            let worked = &derived.joints[&joint.id];
            let result = worked.result.as_ref().unwrap();
            assert!(
                result.cuts.iter().any(|cut| !cut.removes.is_empty()),
                "{} cuts nothing",
                joint.id
            );
        }
    }

    /// The line, with times set here: 1.25 ms is shown to a tenth as 1.2
    /// or 1.3 by the float's own rounding, so the times are chosen whole
    /// tenths.
    #[test]
    fn the_line_says_each_time_and_that_the_project_is_made_up() {
        let timed = Timed {
            parts: 200,
            joints: 300,
            kinds: vec!["One kind", "Another"],
            fitting: 299,
            solids: 75,
            clashes: 2,
            derive: Duration::from_micros(700),
            every_mesh: Duration::from_millis(12),
            meshes: Duration::from_micros(4_500),
            clash_check: Duration::from_micros(190_100),
        };
        assert_eq!(
            said(&timed),
            "a made-up project, not a design: 200 parts and 300 joints (One kind, Another), 299 \
             of which fit; derive took 0.7 ms, meshing every part took 12.0 ms, or 4.5 ms for its 75 distinct solids, \
             the clash check took 190.1 ms and found 2 clashes"
        );
    }
}
