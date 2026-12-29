// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The wedged through tenon, the mortise and tenon's entry, worked by hand.
//!
//! The pegged tenon's rail and post, shorter, the rail behind the post so
//! that the picture shows the far face: a rail 3 1/2 by 1 1/2 in and 5 in
//! long, on edge along -Y, x from -3/4 to 3/4 in, its bottom end against
//! the back face of a post 3 1/2 in square and 8 in tall, at y = -1 3/4
//! in, the rail from 2 to 5 1/2 in up. The tenon goes through: 1/2 in
//! thick (x from -1/4 to 1/4 in), 1 3/4 in wide, set back 7/8 in from the
//! rail's upper edge, from 2 7/8 to 4 5/8 in up. Wedged, it stands 1/8 in
//! proud of the post's far (front) face at y = 1 3/4 in,
//! to be sawn flush (Burton's "1/8 in – 1/4 in longer", the least of it):
//! 3 1/2 + 1/8 = 3 5/8 in long.
//!
//! The wedges spread the tenon along the post's grain, which is the
//! tenon's width, upright. The mortise flares at its upper and lower ends
//! from three quarters of the post's depth in from the far face, 2 5/8 in,
//! to the far face, at a slope of 1 in 19 (about Caspar's 3 degrees):
//! each end opens by 2 5/8 / 19 in there, to the nearest nanometre, call
//! it w = 0.13816 in. Each
//! flare is a triangle, 2 5/8 in long and w across, 1/2 in thick:
//! 1/2 x 2 5/8 x w x 1/2 = 0.65625 w in3.
//!
//! The rail grows 3 5/8 in, 3 5/8 x 3 1/2 x 1 1/2 = 19.03125 in3, and keeps
//! the tenon, 3 5/8 x 1 3/4 x 1/2 = 3.171875 in3: it loses 15.859375 in3.
//! The post loses the straight mortise, 3 1/2 x 1 3/4 x 1/2 = 3.0625 in3, and the two flares,
//! 1.3125 w in3. Each wedge fills one flare: 0.65625 w in3, 2 5/8 in long,
//! w thick and 1/2 in wide at its head.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Direction, Document, Length, PartId, Value};
use kerf_geom::{Solid, Stance, Volume, measure, part_blank};
use kerf_joints::made_up::inches_64;
use kerf_joints::{
    Derived, JointKind, JointState, MortiseAndTenon, Registry, Size, Source, derive,
};

const RAIL: PartId = PartId::new(1);
const POST: PartId = PartId::new(2);

type CubicInches = f64; // not a length: a volume
type Inches = f64; // not a length: a width worked by hand, compared through `in3`

fn in3(cubic_inches: CubicInches) -> Volume {
    Volume::from_mm3(cubic_inches * 16_387.064)
}

fn removed(derived: &Derived, part: PartId) -> Volume {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    measure(&blank)
        .unwrap()
        .volume
        .less(measure(&shaped.solid).unwrap().volume)
}

const WEDGED: &str = "a wedged through tenon, rail into a post from the far side";

fn case(name: &str) -> Document {
    MortiseAndTenon
        .cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("no case \"{name}\""))
        .document
}

#[test]
fn two_wedges_fill_the_flares_at_the_ends_of_the_mortise() {
    let document = case(WEDGED);
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits, "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.toggle("wedged"), Some(true));
    assert_eq!(values.slope("flare"), Some((1, 19)));
    assert_eq!(values.length("flare-depth"), Some(inches_64(168)));
    assert_eq!(values.length("proud"), Some(inches_64(8)));

    // 2 5/8 in is 66,675,000 nm; over 19 is 3,509,210.53 nm, which Kerf
    // rounds to the nearest whole nanometre, as every corner is.
    let w: Inches = 3_509_211.0 / 25_400_000.0;
    assert!(removed(&derived, RAIL).equals(in3(15.859_375)));
    assert!(
        removed(&derived, POST).equals(in3(3.0625 + 1.3125 * w)),
        "{:?}",
        removed(&derived, POST)
    );

    let result = joint.result.as_ref().unwrap();
    assert_eq!(result.accessories.len(), 2);
    let rail = Stance::of(&document.part(RAIL).unwrap().placement).unwrap();
    let mut ends = Vec::new();
    for wedge in &result.accessories {
        assert_eq!(wedge.label, "wedge");
        assert_eq!(wedge.source, Source::Made);
        assert!(wedge.locks);
        assert_eq!(wedge.within, 0);
        assert_eq!(wedge.travel, inches_64(168));
        let Size::Flat {
            width,
            thickness,
            length,
        } = wedge.size
        else {
            panic!("a wedge is flat: {:?}", wedge.size);
        };
        // Listed as the blank to cut (a trimmed accessory, ADR 0020): Caspar's
        // "about 1\" longer than the tenon", here 1 in longer than the flare
        // it goes into, 2 5/8 + 1 = 3 5/8 in; and at its head the flare's w
        // (to the nearest nanometre: 2 5/8 in is 66,675,000 nm, over 19)
        // and 1/8 in more for the saw kerf it is driven into, 3,509,211 +
        // 3,175,000 = 6,684,211 nm, under the tenon's 1/2 in across.
        assert!(wedge.trimmed);
        assert_eq!(width, inches_64(32));
        assert_eq!(length, inches_64(232));
        assert_eq!(thickness, Length::from_nm(6_684_211));
        let w_nm = Length::from_nm(3_509_211);
        let solid = wedge.solid.as_ref().unwrap();
        assert!(measure(solid).unwrap().volume.equals(in3(0.65625 * w)));
        // Carried with the rail, which it is within. In the world: from 2
        // 5/8 in in from the far face, at y = 1 3/4 - 2 5/8 = -7/8 in, to
        // the far face at y = 1 3/4 in; 1/2 in thick about x = 0; the flat
        // side on the tenon's end, at 2 7/8 or 4 5/8 in up.
        let bounds = rail.solid(solid).unwrap().bounds().unwrap();
        assert_eq!(bounds.min.y, inches_64(112 - 168));
        assert_eq!(bounds.max.y, inches_64(112));
        assert_eq!(bounds.min.x, inches_64(-16));
        assert_eq!(bounds.max.x, inches_64(16));
        if bounds.max.z == inches_64(184) {
            ends.push("below");
            assert_eq!(
                bounds.min.z,
                Length::from_nm(inches_64(184).nm() - w_nm.nm())
            );
        } else {
            ends.push("above");
            assert_eq!(bounds.min.z, inches_64(296));
            assert_eq!(
                bounds.max.z,
                Length::from_nm(inches_64(296).nm() + w_nm.nm())
            );
        }
        // Driven in from the far face, so knocked back out through it:
        // along the rail, which is its own -Z, world +Y.
        assert_eq!(wedge.out, Direction::minus(Axis::Z));
    }
    ends.sort_unstable();
    assert_eq!(ends, vec!["above", "below"]);
}

/// A wedged tenon must go through, and leave wood past its flares.
#[test]
fn wedges_need_a_through_tenon() {
    let names: Vec<_> = MortiseAndTenon
        .refusals()
        .into_iter()
        .map(|refusal| refusal.case.name)
        .collect();
    assert!(names.iter().any(|name| name == "wedges in a blind tenon"));
    assert!(
        names
            .iter()
            .any(|name| name == "a flare that breaks out of the post")
    );
}

#[test]
fn the_wedged_through_tenon_is_an_entry() {
    let entry = MortiseAndTenon
        .variants()
        .into_iter()
        .find(|entry| entry.name == "Wedged through tenon")
        .unwrap();
    assert_eq!(
        entry.settings,
        vec![
            kerf_core::Setting::new("through", Value::Toggle(true)),
            kerf_core::Setting::new("wedged", Value::Toggle(true)),
        ]
    );
    assert_eq!(MortiseAndTenon.cases()[entry.case].name, WEDGED);
}

/// The note on sawing: Caspar's 1/4 in hole, 1/4 in in from the tenon's
/// edge, at the flare's start, 2 5/8 in in from the far face, which the
/// tenon's end stands 1/8 in past: 2 3/4 in from the end.
#[test]
fn a_note_says_where_to_saw_the_kerfs() {
    let document = case(WEDGED);
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    let notes: Vec<String> = joint
        .findings
        .iter()
        .map(|finding| format!("{:?}: {}", finding.level, finding.says.show(&document)))
        .collect();
    assert!(
        notes.iter().any(|note| note
            == "Note: Before glue-up, drill a 1/4\" hole through the tenon for each wedge, \
                centred 1/4\" in from its edge and 2 3/4\" from its end, where the flare starts, \
                and saw a kerf from the end to the hole's inside edge, so that the strip beside \
                it bends into the flare and does not split. Make the wedges of straight-grained \
                wood. Kerf draws neither the holes nor the kerfs."),
        "{notes:?}"
    );
    assert!(
        notes.iter().all(|note| note.starts_with("Note: ")),
        "{notes:?}"
    );
}
