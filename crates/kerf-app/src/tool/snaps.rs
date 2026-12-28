// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a dragged part may snap to, and how a snap is told to the user.
//!
//! Where a part snaps is `kerf_geom::snap_move`'s business and none of this
//! app's. This module gathers the boxes that function is given, puts its
//! answer into words for the status line, and says where to paint a mark
//! for each snap.

use std::collections::BTreeSet;

use kerf_core::{Axis, Document, PartId, Visibility};
use kerf_geom::{AxisSnap, Extent, SnapKind, SnapTarget, extent, point_mm};

use crate::session::Session;

/// The boxes a dragged part may snap to: every part that is shown, stands
/// square to the world, and is not itself being dragged. A part in a ghost
/// layer or a hidden one is left out, and so is a part Hide or Isolate put
/// out of sight: a snap to what cannot be seen would leave the part
/// somewhere the hand did not aim for no reason it can see. A part at a
/// free angle is left out too, having no exact box.
#[must_use]
pub fn targets(session: &Session, moving: &BTreeSet<PartId>) -> Vec<(PartId, Extent)> {
    let document = session.document();
    document
        .parts()
        .iter()
        .filter(|part| !moving.contains(&part.id))
        .filter(|part| !session.out_of_sight().contains(&part.id))
        .filter(|part| {
            document
                .layer(part.layer)
                .is_some_and(|layer| layer.visibility == Visibility::Shown)
        })
        .filter_map(|part| {
            let size = document.size_of(part.id)?;
            Some((part.id, extent(size, &part.placement)?))
        })
        .collect()
}

/// One snap in plain words: `against Leg`, `flush with Leg`, `centred on
/// Leg`, `on the ground`.
#[must_use]
pub fn in_words(document: &Document, snap: &AxisSnap) -> String {
    let name = |part: PartId| {
        document
            .part(part)
            .map_or_else(|| part.to_string(), |part| part.name.clone())
    };
    match (snap.kind, snap.target) {
        (_, SnapTarget::Ground) => "on the ground".to_owned(),
        (SnapKind::Against, SnapTarget::Part(part)) => format!("against {}", name(part)),
        (SnapKind::Flush, SnapTarget::Part(part)) => format!("flush with {}", name(part)),
        (SnapKind::Centre, SnapTarget::Part(part)) => format!("centred on {}", name(part)),
    }
}

/// Every snap that holds, as the end of a sentence: ` Snapped: against
/// Leg, on the ground.` with the space before it, or nothing if none holds.
/// The same words are said once, however many axes they hold along.
#[must_use]
pub fn sentence(document: &Document, snaps: &[AxisSnap]) -> String {
    let mut words: Vec<String> = Vec::new();
    for snap in snaps {
        let said = in_words(document, snap);
        if !words.contains(&said) {
            words.push(said);
        }
    }
    if words.is_empty() {
        String::new()
    } else {
        format!(" Snapped: {}.", words.join(", "))
    }
}

/// Where to paint a mark for each snap, in millimetres in the world: the
/// middle of the dragged box, moved along the snap's axis onto the plane
/// where the two meet. For a face against a face or flush with one that is
/// the middle of the dragged part's own face.
#[must_use]
pub fn marks(dragged: Extent, snaps: &[AxisSnap]) -> Vec<[f64; 3]> {
    let (low, high) = (point_mm(dragged.min), point_mm(dragged.max));
    let middle = [
        f64::midpoint(low[0], high[0]),
        f64::midpoint(low[1], high[1]),
        f64::midpoint(low[2], high[2]),
    ];
    snaps
        .iter()
        .map(|snap| {
            let mut at = middle;
            at[place_of(snap.axis)] =
                point_mm(kerf_core::Point3::default().with(snap.axis, snap.plane))
                    [place_of(snap.axis)];
            at
        })
        .collect()
}

/// Which of three numbers belongs to an axis.
#[must_use]
pub const fn place_of(axis: Axis) -> usize {
    match axis {
        Axis::X => 0,
        Axis::Y => 1,
        Axis::Z => 2,
    }
}
