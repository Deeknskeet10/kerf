// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the joints bring with them, counted for the lists
//! (`docs/adr/0020-what-a-joint-brings-with-it.md`): the made ones for the
//! cut list's "Also make", the bought ones for the shopping list's
//! "Hardware".

use kerf_core::{Document, JointId};
use kerf_joints::{Derived, JointState};

use super::{Accessories, Scope, Source};

/// Every accessory from `source` of the joints of `document` that fit,
/// where the part it sits in is in `scope`, those with the same label,
/// size and trimming counted together. In order of label, then of size (a
/// trade name first, then round, flat and long sizes, each smallest
/// first), then those cut to size before those to trim.
///
/// `derived` is `document` worked out. A joint that does not fit has no
/// accessories, so it adds none.
#[must_use]
pub fn accessories(
    document: &Document,
    derived: &Derived,
    scope: &Scope,
    source: Source,
) -> Vec<Accessories> {
    let mut counted: Vec<Accessories> = Vec::new();
    for fitted in derived.accessories(document) {
        let accessory = fitted.accessory;
        if accessory.source != source {
            continue;
        }
        // A part the document does not hold, which a sound derived
        // document never names, is in no scope.
        let Some(part) = document.part(fitted.part) else {
            continue;
        };
        if !scope.covers(part) {
            continue;
        }
        // A peg cut to size and a peg blank to trim are different things to
        // cut, though their label and size agree, so they are not merged.
        match counted.iter_mut().find(|each| {
            each.label == accessory.label
                && each.size == accessory.size
                && each.trimmed == accessory.trimmed
        }) {
            Some(each) => {
                each.count += 1;
                if !each.parts.contains(&part.id) {
                    each.parts.push(part.id);
                }
            }
            None => counted.push(Accessories {
                label: accessory.label,
                source,
                size: accessory.size,
                trimmed: accessory.trimmed,
                count: 1,
                parts: vec![part.id],
            }),
        }
    }
    // The parts in the document's order.
    let place = |id| {
        document
            .parts()
            .iter()
            .position(|part| part.id == id)
            .unwrap_or(usize::MAX)
    };
    for each in &mut counted {
        each.parts.sort_by_key(|id| place(*id));
    }
    counted.sort_by(|one, other| {
        (one.label, one.size, one.trimmed).cmp(&(other.label, other.size, other.trimmed))
    });
    counted
}

/// The joints of `document` that do not fit and have a part in `scope`,
/// in the order of their numbers. Such a joint brings nothing with it, so
/// the lists say that what it would need is missing. A part flagged for
/// another reason, such as one not yet worked out, has no joint here.
#[must_use]
pub fn misfits(document: &Document, derived: &Derived, scope: &Scope) -> Vec<JointId> {
    derived
        .joints
        .iter()
        .filter(|(_, worked)| matches!(worked.state, JointState::DoesNotFit(_)))
        .filter(|(id, _)| {
            document.joint(**id).is_some_and(|joint| {
                joint
                    .meeting
                    .parts()
                    .iter()
                    .filter_map(|part| document.part(*part))
                    .any(|part| scope.covers(part))
            })
        })
        .map(|(id, _)| *id)
        .collect()
}
