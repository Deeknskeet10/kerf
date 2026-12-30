// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the tests of the samples share: which kinds and named entries a
//! project holds ([`holds`]), for the cabinet's own list and for the test
//! that every joint is in a sample (`every_joint.rs`).

use std::collections::BTreeSet;

use kerf_core::{Document, Length, Meeting, PartId};
use kerf_joints::{JointState, Registry, Variant, derive};

/// The part a joint houses or that meets the other: for a groove, the
/// panel.
pub fn meets(meeting: &Meeting) -> Option<PartId> {
    match meeting {
        Meeting::Butt { meets, .. } | Meeting::Corner { meets, .. } => Some(meets.part),
        _ => None,
    }
}

/// Every kind and every named entry that a joint of `document` is, by
/// walking its joints against the registry: `kind dovetail`, `entry
/// Half-blind dovetail`.
///
/// A joint that does not fit (its state not [`JointState::Fits`]) holds
/// nothing, neither its kind nor an entry: it is not cut, so the sample
/// does not show it.
///
/// A kind is held by any joint of it that fits. An entry with settings is
/// held by a joint that holds every one of them, but only where no other
/// entry it holds says more: among the entries with settings that a joint
/// matches, it is credited to each whose settings no other matching
/// entry's strictly contain. So a cogged joint, which holds the settings
/// of "Cross-lap housing" and of "Shouldered cross lap" as well as its
/// own, is credited to "Cogged joint" alone.
///
/// An entry with no settings is a stand of its kind's parts, and each such
/// entry is told by its own rule, which the rule above does not touch:
///
/// - "Stopped dado" and "Stopped groove": the cut stops short of an end of
///   the part it is in, its worked-out stop at one end more than nothing.
/// - "Tee bridle": the parts stand as a tee, a butt away from the ends.
/// - "Panel in a groove": the housed part is in a groove in four parts,
///   each member of a frame.
///
/// An entry with no settings and no rule here is held by no joint, so a
/// new one must be given its rule before a sample can be said to hold it.
pub fn holds(document: &Document) -> BTreeSet<String> {
    let registry = Registry::builtin();
    let derived = derive(document, &registry);
    let grooves_in = |panel: PartId| {
        document
            .joints()
            .iter()
            .filter(|joint| joint.kind == "groove" && meets(&joint.meeting) == Some(panel))
            .count()
    };
    let mut held = BTreeSet::new();
    for joint in document.joints() {
        let Some(kind) = registry.kind(&joint.kind) else {
            continue;
        };
        let worked = &derived.joints[&joint.id];
        if worked.state != JointState::Fits {
            continue;
        }
        held.insert(format!("kind {}", kind.key()));
        let variants = kind.variants();
        let has = |variant: &Variant| {
            variant
                .settings
                .iter()
                .all(|setting| joint.setting(&setting.key) == Some(&setting.value))
        };
        // The entries with settings that this joint holds every one of.
        let matching: Vec<&Variant> = variants
            .iter()
            .filter(|variant| !variant.settings.is_empty() && has(variant))
            .collect();
        // Whether `more` says all that `less` says, and more.
        let says_more = |more: &Variant, less: &Variant| {
            more.settings.len() > less.settings.len()
                && less
                    .settings
                    .iter()
                    .all(|setting| more.settings.contains(setting))
        };
        for variant in &matching {
            if !matching.iter().any(|other| says_more(other, variant)) {
                held.insert(format!("entry {}", variant.name));
            }
        }
        for variant in variants
            .iter()
            .filter(|variant| variant.settings.is_empty())
        {
            let stopped = || {
                worked.values.as_ref().is_some_and(|values| {
                    ["stop-low", "stop-high"]
                        .iter()
                        .any(|key| values.length(key).is_some_and(|stop| stop > Length::ZERO))
                })
            };
            let is = match variant.name {
                "Stopped dado" | "Stopped groove" => stopped(),
                "Tee bridle" => matches!(worked.stands, Some(Meeting::Butt { .. })),
                "Panel in a groove" => {
                    meets(&joint.meeting).is_some_and(|panel| grooves_in(panel) == 4)
                }
                // An entry with no settings and no rule here is held by no
                // joint, so the test that walks the registry names it as
                // held by no sample until it is given one.
                _ => false,
            };
            if is {
                held.insert(format!("entry {}", variant.name));
            }
        }
    }
    held
}
