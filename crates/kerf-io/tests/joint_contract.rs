// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The joint contract's seventh check, saved and loaded
//! (`docs/adr/0014-the-joint-contract.md`).
//!
//! The other checks live in `kerf-joints`, which may not depend on this
//! crate. This one runs over the same registry and the same made-up
//! documents: every case and every refusal of every kind that
//! `kerf_joints::Registry::builtin` lists, and a joint made from every
//! named entry of every kind (`docs/adr/0021-the-library-and-joining-several.md`).
//! A kind or an entry added to the registry is covered here with no new
//! line.
//!
//! For each document:
//!
//! - written by `to_text` and read back by `from_text`, it is the same
//!   document;
//! - written again, it is the same bytes;
//! - worked out by `kerf_joints::derive`, the document read back comes to
//!   exactly what the original does: every joint's state, values,
//!   findings, cuts and accessories, and every part's blank and finished
//!   solid; and the accessories as the lists and the view take them, each
//!   with its joint and the part it sits in
//!   (`docs/adr/0020-what-a-joint-brings-with-it.md`), are the same;
//! - and a refusal still refuses, in the words the kind expects.
//!
//! Kinds in the registry bring things with them and give named entries
//! now, and the check above holds them. It also runs over a made-up kind
//! that does both in one, a mortise and tenon with a peg and an entry
//! that sets it through, so that the contract stays held to both however
//! the real kinds change.

use kerf_core::{Document, Joint, Setting, Value};
use kerf_io::{from_text, to_text};
use kerf_joints::{
    Accessory, Case, Finding, JointKind, JointResult, JointState, MortiseAndTenon, Param, Refusal,
    Registry, Says, Site, Size, Source, Values, Variant, derive, new_joint_as,
};

/// What [`saved_and_loaded`] compared: how many accessories.
struct Compared {
    accessories: usize,
}

/// Saves `document`, loads it, and holds the two against each other as the
/// check asks. Returns the document read back and what was compared.
fn saved_and_loaded(registry: &Registry, what: &str, document: &Document) -> (Document, Compared) {
    let text = to_text(document);
    let read = from_text(&text).unwrap_or_else(|error| panic!("{what}: {error}\n{text}"));
    assert!(read == *document, "{what}: read back as another document");
    assert_eq!(to_text(&read), text, "{what}: written again, other bytes");
    let (before, after) = (derive(document, registry), derive(&read, registry));
    let (brought, brought_after) = (before.accessories(document), after.accessories(&read));
    assert!(
        brought == brought_after,
        "{what}: what the joints bring with them is not the same after loading"
    );
    assert!(
        before == after,
        "{what}: worked out again after loading, it comes to something else"
    );
    let accessories = brought.len();
    (read, Compared { accessories })
}

/// Every case and every refusal of every kind in `registry`, and a joint
/// made from each of its named entries, saved and loaded. At least one
/// case and one refusal per kind, so that a kind that gave none would not
/// pass by having nothing to check. Returns how many entries were held
/// and how many accessories compared.
fn hold(registry: &Registry) -> (usize, usize) {
    let mut kinds = 0;
    let mut entries = 0;
    let mut accessories = 0;
    for kind in registry.kinds() {
        kinds += 1;
        let cases = kind.cases();
        assert!(!cases.is_empty(), "{} gives no cases", kind.key());
        for case in &cases {
            let what = format!("{}, case \"{}\"", kind.key(), case.name);
            let (read, compared) = saved_and_loaded(registry, &what, &case.document);
            accessories += compared.accessories;
            // A case fits before saving, so it still fits after.
            for worked in derive(&read, registry).joints.values() {
                assert_eq!(worked.state, JointState::Fits, "{what}");
            }
        }
        for (place, entry) in kind.variants().iter().enumerate() {
            entries += 1;
            let what = format!("{}, entry \"{}\"", kind.key(), entry.name);
            let document = from_entry(kind, place, entry, &cases, &what);
            let (read, compared) = saved_and_loaded(registry, &what, &document);
            accessories += compared.accessories;
            let worked = derive(&read, registry);
            assert!(
                worked
                    .joints
                    .values()
                    .all(|worked| worked.state == JointState::Fits),
                "{what}: the entry's joint does not fit its own picture's parts"
            );
        }
        let refusals = kind.refusals();
        assert!(!refusals.is_empty(), "{} gives no refusals", kind.key());
        for refusal in &refusals {
            let what = format!("{}, refusal \"{}\"", kind.key(), refusal.case.name);
            let (read, _) = saved_and_loaded(registry, &what, &refusal.case.document);
            let reasons: Vec<String> = derive(&read, registry)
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
    assert!(kinds >= 1, "the registry lists no kinds");
    (entries, accessories)
}

/// The parts of the case `entry` names as its picture, joined afresh by a
/// joint of `kind` made from the entry by `kerf_joints::new_joint_as`, as
/// the chooser makes one. The joint carries the entry's settings.
fn from_entry(
    kind: &dyn JointKind,
    place: usize,
    entry: &Variant,
    cases: &[Case],
    what: &str,
) -> Document {
    let case = cases
        .get(entry.case)
        .unwrap_or_else(|| panic!("{what}: its picture, case {}, is not there", entry.case));
    let joined = case
        .document
        .joints()
        .first()
        .unwrap_or_else(|| panic!("{what}: its picture holds no joint"));
    let mut contents = case.document.contents().clone();
    contents.joints.clear();
    let loose = Document::new(contents.clone()).unwrap_or_else(|error| panic!("{what}: {error}"));
    let joint = new_joint_as(&loose, kind, Some(place), joined.meeting);
    assert_eq!(
        joint.settings, entry.settings,
        "{what}: made without its settings"
    );
    contents.joints.push(joint);
    Document::new(contents).unwrap_or_else(|error| panic!("{what}: {error}"))
}

#[test]
fn every_case_refusal_and_entry_of_every_kind_survives_saving_and_loading() {
    let (entries, _) = hold(&Registry::builtin());
    // Whatever entries the registry gives were each held above. None is
    // asked for: no kind gives one yet.
    let _ = entries;
}

// ----- A made-up kind that brings a peg and gives an entry ----------------

/// The key of [`Pegged`].
const PEGGED: &str = "made-up-pegged-tenon";

/// The mortise and tenon, with a made peg 1/4 across and as long as the
/// post is wide sitting in the post, and a named entry that sets the tenon
/// through. Made up for this test.
struct Pegged;

impl JointKind for Pegged {
    fn key(&self) -> &'static str {
        PEGGED
    }

    fn rules(&self) -> u32 {
        MortiseAndTenon.rules()
    }

    fn name(&self) -> &'static str {
        "Made-up pegged tenon"
    }

    fn about(&self) -> &'static str {
        "Made up for the test of saving and loading."
    }

    fn params(&self) -> &'static [Param] {
        MortiseAndTenon.params()
    }

    fn accepts(&self, site: &Site) -> Result<(), Says> {
        MortiseAndTenon.accepts(site)
    }

    fn resolve(&self, site: &Site, joint: &Joint) -> Values {
        MortiseAndTenon.resolve(site, joint)
    }

    fn check(&self, site: &Site, values: &Values) -> Vec<Finding> {
        MortiseAndTenon.check(site, values)
    }

    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says> {
        let mut result = MortiseAndTenon.cut(site, values)?;
        result.accessories.push(Accessory {
            label: "peg",
            source: Source::Made,
            size: Size::Round {
                diameter: kerf_joints::made_up::inches_64(16),
                length: site.parts[1].size.width,
            },
            trimmed: false,
            within: 1,
            solid: None,
            out: site.parts[1].face.outward(),
            travel: kerf_core::Length::ZERO,
            locks: true,
        });
        Ok(result)
    }

    fn cases(&self) -> Vec<Case> {
        MortiseAndTenon
            .cases()
            .into_iter()
            .map(|case| Case {
                name: case.name,
                document: as_pegged(&case.document),
            })
            .collect()
    }

    fn refusals(&self) -> Vec<Refusal> {
        MortiseAndTenon
            .refusals()
            .into_iter()
            .map(|refusal| Refusal {
                case: Case {
                    name: refusal.case.name,
                    document: as_pegged(&refusal.case.document),
                },
                says: refusal.says,
            })
            .collect()
    }

    fn variants(&self) -> Vec<Variant> {
        vec![Variant {
            name: "Made-up through pegged tenon",
            about: "Made up: the tenon goes right through.",
            settings: vec![Setting {
                key: "through".to_owned(),
                value: Value::Toggle(true),
            }],
            case: 0,
        }]
    }
}

/// `document` with every joint made a joint of [`Pegged`].
fn as_pegged(document: &Document) -> Document {
    let mut contents = document.contents().clone();
    for joint in &mut contents.joints {
        PEGGED.clone_into(&mut joint.kind);
    }
    Document::new(contents).unwrap_or_else(|error| panic!("{error}"))
}

/// The same check over the made-up kind: its cases bring a peg each, and
/// its one entry is held, so neither half of the check passes by having
/// nothing to compare.
#[test]
fn a_kind_that_brings_a_peg_and_gives_an_entry_survives_saving_and_loading() {
    let registry = Registry::of(vec![Box::new(Pegged)]);
    let (entries, accessories) = hold(&registry);
    assert_eq!(entries, 1);
    assert!(
        accessories >= MortiseAndTenon.cases().len(),
        "{accessories} accessories compared"
    );
}
