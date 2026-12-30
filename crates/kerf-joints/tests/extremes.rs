// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Settings at the ends of what a value can hold, on every kind.
//!
//! Two doors keep a value no kind should see from every kind:
//!
//! - A document holds no set length beyond `kerf_core::MAX_SIZE` (2^36
//!   nm, a little under 69 m) either way, and no slope without a rise or a
//!   run: `Document::new` and every command refuse them, so a file or an
//!   edit that holds one never reaches a kind. That is tighter than the
//!   grid (`MAX_COORDINATE`, 2^40 nm), and a sum of a few such lengths, or
//!   one times a count or a slope's term below 2^12, stays far inside an
//!   `i64` (2^36 x 2^12 = 2^48).
//! - A count above 4096, or a slope whose rise or run is above 4096, is
//!   refused in `work.rs` before the kind resolves it, in one sentence
//!   that names the setting and its value.
//!
//! The walk: every kind, every case's first joint, every length, count and
//! slope setting in turn set to nothing, to one, to the limit, just past
//! it, past the grid, and to the end of its type (and, for a length, the
//! same less than nothing). What the document takes, worked out and each
//! finding said, gives a result or a refusal and never panics; what is
//! past a door is refused there, and what is within it is not.
//!
//! Under `just check` the tests are built in the dev profile, with
//! overflow checks on, so there the walk is also a search for any
//! unchecked sum or product a kind does on a value the door lets through.
//! The flake's test check builds a release, where an overflowing sum wraps
//! without a word: there the walk is a search for panics only.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::panic::{AssertUnwindSafe, catch_unwind};

use kerf_core::{Document, Length, MAX_SIZE, Setting, Value};
use kerf_geom::MAX_COORDINATE;
use kerf_joints::{JointState, MOST_COUNT, ParamKind, Registry, derive};

/// Where a value is kept out, if it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    /// A kind sees it: worked out, it fits or is refused, and nothing panics.
    Seen,
    /// The door in `work.rs` refuses it.
    Door,
    /// A document cannot hold it.
    Document,
}

/// The values a parameter of `kind` is set to in turn, each with its fate.
fn extremes(kind: ParamKind) -> Vec<(Value, Fate)> {
    let length = |nm: i64, fate| (Value::Length(Length::from_nm(nm)), fate);
    let slope = |rise: u32, run: u32, fate| (Value::Slope { rise, run }, fate);
    let most = MAX_SIZE.nm();
    match kind {
        ParamKind::Length => vec![
            length(0, Fate::Seen),
            length(1, Fate::Seen),
            length(-1, Fate::Seen),
            length(most, Fate::Seen),
            length(-most, Fate::Seen),
            length(most + 1, Fate::Document),
            length(-most - 1, Fate::Document),
            length(MAX_COORDINATE + 1, Fate::Document),
            length(-MAX_COORDINATE - 1, Fate::Document),
            length(i64::MAX, Fate::Document),
            length(i64::MIN, Fate::Document),
        ],
        ParamKind::Count => vec![
            (Value::Count(0), Fate::Seen),
            (Value::Count(1), Fate::Seen),
            (Value::Count(MOST_COUNT), Fate::Seen),
            (Value::Count(MOST_COUNT + 1), Fate::Door),
            (Value::Count(u32::MAX), Fate::Door),
        ],
        ParamKind::Slope => vec![
            slope(0, 1, Fate::Document),
            slope(1, 0, Fate::Document),
            slope(1, 1, Fate::Seen),
            slope(MOST_COUNT, 1, Fate::Seen),
            slope(1, MOST_COUNT, Fate::Seen),
            slope(MOST_COUNT, MOST_COUNT, Fate::Seen),
            slope(MOST_COUNT + 1, 1, Fate::Door),
            slope(1, MOST_COUNT + 1, Fate::Door),
            slope(u32::MAX, u32::MAX, Fate::Door),
        ],
        ParamKind::Toggle | ParamKind::Choice(_) => Vec::new(),
    }
}

/// `case` with its first joint's setting `key` set to `value`, its other
/// settings kept.
fn with(case: &Document, key: &str, value: Value) -> Option<Document> {
    let mut contents = case.contents().clone();
    let settings = &mut contents.joints[0].settings;
    settings.retain(|setting| setting.key != key);
    settings.push(Setting::new(key, value));
    Document::new(contents).ok()
}

#[test]
fn no_setting_at_the_end_of_its_type_panics_and_the_door_keeps_out_what_is_beyond() {
    let registry = Registry::builtin();
    let mut faults = Vec::new();
    let mut walked = 0;
    let quiet = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    for kind in registry.kinds() {
        for case in kind.cases() {
            for param in kind.params() {
                for (value, fate) in extremes(param.kind) {
                    walked += 1;
                    let what =
                        format!("{} / {} / {} = {value:?}", kind.key(), case.name, param.key);
                    if std::env::var_os("KERF_WALK_TRACE").is_some() {
                        eprintln!("{what}");
                    }
                    let held = with(&case.document, param.key, value);
                    let document = match (held, fate) {
                        (None, Fate::Document) => continue,
                        (Some(_), Fate::Document) => {
                            faults.push(format!("{what}: a document holds it"));
                            continue;
                        }
                        (None, _) => {
                            faults.push(format!("{what}: a document cannot hold it"));
                            continue;
                        }
                        (Some(document), _) => document,
                    };
                    let worked = catch_unwind(AssertUnwindSafe(|| {
                        let derived = derive(&document, &registry);
                        let worked = derived.joints[&document.joints()[0].id].clone();
                        let said: Vec<String> = worked
                            .findings
                            .iter()
                            .map(|finding| finding.says.show(&document))
                            .collect();
                        let state = match &worked.state {
                            JointState::DoesNotFit(says) => Some(says.show(&document)),
                            JointState::Fits => None,
                        };
                        (state, said)
                    }));
                    match worked {
                        Err(panic) => {
                            let why = panic
                                .downcast_ref::<String>()
                                .cloned()
                                .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                                .unwrap_or_default();
                            faults.push(format!("{what}: panicked: {why}"));
                        }
                        Ok((state, _)) => {
                            let door = state.as_deref().is_some_and(|said| {
                                said.starts_with("The setting \"")
                                    && said.ends_with("Set it within that.")
                            });
                            if fate == Fate::Door && !door {
                                faults.push(format!("{what}: not kept out at the door: {state:?}"));
                            }
                            if fate == Fate::Seen && door {
                                faults.push(format!("{what}: kept out at the door: {state:?}"));
                            }
                        }
                    }
                }
            }
        }
    }
    std::panic::set_hook(quiet);
    eprintln!("walked {walked} settings");
    assert!(
        faults.is_empty(),
        "{} faults:\n{}",
        faults.len(),
        faults.join("\n")
    );
}
