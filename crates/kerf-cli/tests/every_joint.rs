// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Milestone 4's "Done when" (`docs/SPEC.md`, section 6): every joint
//! appears in a sample project. This walks the registry and every project
//! in `samples/`, and fails, naming each, for a kind or a named entry that
//! no sample holds, by [`common::holds`]'s rules. A project kept out of
//! the package ([`KEPT_OUT`]) is not counted: the sentence is about the
//! projects a user gets.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use kerf_joints::Registry;

/// Every kind and every named entry of the registry, as [`common::holds`]
/// names them: `kind dovetail`, `entry Half-blind dovetail`.
fn every_joint() -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    for kind in Registry::builtin().kinds() {
        all.insert(format!("kind {}", kind.key()));
        for variant in kind.variants() {
            all.insert(format!("entry {}", variant.name));
        }
    }
    all
}

/// The folder of sample projects, `samples/` at the top of the repository.
fn samples_folder() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .join("samples")
}

/// The projects in `samples/` kept out of the package, by name without the
/// ending: the lists' fixture, a test file and not a project a user gets.
/// This must agree with `unshippedSamples` in `flake.nix` ("Sample
/// projects"), which this test cannot read, as the Nix build's copy of the
/// source may not hold it.
const KEPT_OUT: [&str; 1] = ["reference-bench"];

/// The projects a user gets: every file in `samples/` whose name ends in
/// `.kerf`, but those [`KEPT_OUT`].
fn samples() -> Vec<std::path::PathBuf> {
    let mut files: Vec<_> = fs::read_dir(samples_folder())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|end| end == "kerf"))
        .filter(|path| {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .is_none_or(|stem| !KEPT_OUT.contains(&stem))
        })
        .collect();
    files.sort();
    files
}
#[test]
fn every_kind_and_named_entry_is_in_a_sample() {
    let files = samples();
    assert!(!files.is_empty(), "no project in samples/");
    let mut held = BTreeSet::new();
    for file in &files {
        held.extend(common::holds(&kerf_io::load(file).unwrap()));
    }
    let every = every_joint();
    let missing: Vec<&String> = every.difference(&held).collect();
    assert!(
        missing.is_empty(),
        "held by no sample in samples/ that is shipped: {}",
        missing
            .iter()
            .map(|each| each.as_str())
            .collect::<Vec<_>>()
            .join("; ")
    );
}

/// The woodshed as saved, the sample that holds the half laps' three
/// entries with settings and the finger splice.
fn woodshed() -> kerf_core::Document {
    kerf_io::load(&samples_folder().join("woodshed.kerf")).unwrap()
}

/// A cogged joint holds the settings of "Cross-lap housing" (the notch in
/// the part picked first) and of "Shouldered cross lap" (shoulders) as
/// well as its own: it is credited to the one that says most, and to
/// neither of the others. With every half lap but the cogged ones taken
/// out of the woodshed, the cogged entry is held and the other two are
/// not.
#[test]
fn a_joint_is_credited_to_the_entry_that_says_most() {
    let registry = Registry::builtin();
    let half_lap = registry.kind("half-lap").unwrap();
    let entries = half_lap.variants();
    let cogged = entries
        .iter()
        .find(|variant| variant.name == "Cogged joint")
        .unwrap();
    let mut document = woodshed();
    let others: Vec<kerf_core::JointId> = document
        .joints()
        .iter()
        .filter(|joint| {
            joint.kind == "half-lap"
                && !cogged
                    .settings
                    .iter()
                    .all(|setting| joint.setting(&setting.key) == Some(&setting.value))
        })
        .map(|joint| joint.id)
        .collect();
    assert!(!others.is_empty(), "the woodshed has no other half lap");
    for id in others {
        document.apply(kerf_core::Command::RemoveJoint(id)).unwrap();
    }
    let held = common::holds(&document);
    assert!(held.contains("entry Cogged joint"), "{held:?}");
    assert!(!held.contains("entry Cross-lap housing"), "{held:?}");
    assert!(!held.contains("entry Shouldered cross lap"), "{held:?}");
}

/// A joint that does not fit holds nothing: the woodshed's only finger
/// splice, given 5000 fingers across a 5 1/2 in board (at most one for
/// each 1/16 in, 88), no longer puts the finger splice in a sample.
#[test]
fn a_joint_that_does_not_fit_holds_nothing() {
    let mut document = woodshed();
    let splices: Vec<kerf_core::Joint> = document
        .joints()
        .iter()
        .filter(|joint| joint.kind == "finger-splice")
        .cloned()
        .collect();
    assert_eq!(splices.len(), 1);
    assert!(common::holds(&document).contains("kind finger-splice"));
    let refused = splices[0]
        .clone()
        .with_setting("fingers", Some(kerf_core::Value::Count(5000)));
    document
        .apply(kerf_core::Command::ReplaceJoint(refused))
        .unwrap();
    let held = common::holds(&document);
    assert!(!held.contains("kind finger-splice"), "{held:?}");
}
