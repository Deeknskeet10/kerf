// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Milestone 4's "Done when" (`docs/SPEC.md`, section 6): every joint
//! appears in a sample project. This walks the registry and every project
//! in `samples/`, and fails, naming each, for a kind or a named entry that
//! no sample holds, by [`common::holds`]'s rules.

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

/// The projects in `samples/`: every file whose name ends in `.kerf`.
fn samples() -> Vec<std::path::PathBuf> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .join("samples");
    let mut files: Vec<_> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|end| end == "kerf"))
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
        "held by no sample in samples/: {}",
        missing
            .iter()
            .map(|each| each.as_str())
            .collect::<Vec<_>>()
            .join("; ")
    );
}
