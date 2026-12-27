// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The joint contract's seventh check, saved and loaded
//! (`docs/adr/0014-the-joint-contract.md`).
//!
//! The other six checks live in `kerf-joints`, which may not depend on this
//! crate. This one runs over the same registry and the same made-up
//! documents: every case and every refusal of every kind that
//! `kerf_joints::Registry::builtin` lists. A kind added to the registry is
//! covered here with no new line.
//!
//! For each document:
//!
//! - written by `to_text` and read back by `from_text`, it is the same
//!   document;
//! - written again, it is the same bytes;
//! - worked out by `kerf_joints::derive`, the document read back comes to
//!   exactly what the original does: every joint's state, values, findings
//!   and cuts, and every part's blank and finished solid;
//! - and a refusal still refuses, in the words the kind expects.

use kerf_core::Document;
use kerf_io::{from_text, to_text};
use kerf_joints::{JointState, Registry, derive};

/// Saves `document`, loads it, and holds the two against each other as the
/// check asks. Returns the document read back.
fn saved_and_loaded(registry: &Registry, what: &str, document: &Document) -> Document {
    let text = to_text(document);
    let read = from_text(&text).unwrap_or_else(|error| panic!("{what}: {error}\n{text}"));
    assert!(read == *document, "{what}: read back as another document");
    assert_eq!(to_text(&read), text, "{what}: written again, other bytes");
    let (before, after) = (derive(document, registry), derive(&read, registry));
    assert!(
        before == after,
        "{what}: worked out again after loading, it comes to something else"
    );
    read
}

/// Every case and every refusal of every kind in the registry, saved and
/// loaded. At least one of each per kind, so that a kind that gave none
/// would not pass by having nothing to check.
#[test]
fn every_case_and_refusal_of_every_kind_survives_saving_and_loading() {
    let registry = Registry::builtin();
    let mut kinds = 0;
    for kind in registry.kinds() {
        kinds += 1;
        let cases = kind.cases();
        assert!(!cases.is_empty(), "{} gives no cases", kind.key());
        for case in &cases {
            let what = format!("{}, case \"{}\"", kind.key(), case.name);
            let read = saved_and_loaded(&registry, &what, &case.document);
            // A case fits before saving, so it still fits after.
            for worked in derive(&read, &registry).joints.values() {
                assert_eq!(worked.state, JointState::Fits, "{what}");
            }
        }
        let refusals = kind.refusals();
        assert!(!refusals.is_empty(), "{} gives no refusals", kind.key());
        for refusal in &refusals {
            let what = format!("{}, refusal \"{}\"", kind.key(), refusal.case.name);
            let read = saved_and_loaded(&registry, &what, &refusal.case.document);
            let reasons: Vec<String> = derive(&read, &registry)
                .joints
                .values()
                .filter_map(|worked| match &worked.state {
                    JointState::DoesNotFit(why) => Some(why.show(&read)),
                    JointState::Fits => None,
                })
                .collect();
            assert_eq!(reasons, std::slice::from_ref(&refusal.says), "{what}");
        }
    }
    // Each kind was held above to give a case and a refusal; this holds
    // that there were kinds to hold at all.
    assert!(kinds >= 2, "the registry lists butt and mortise and tenon");
}
