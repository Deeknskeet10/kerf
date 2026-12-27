// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Finished parts that share space. Made-up stock: a rail 3 1/2 by
//! 1 1/2 in and a post 3 1/2 in square.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Angle, Axis, Document, JointId, Length, Orientation, Part, PartId, Point3, Stock};
use kerf_geom::Volume;
use kerf_joints::made_up::{self, inches_64, lying, plus, rail_and_post, stock};
use kerf_joints::{MortiseAndTenon, Registry, clashes, derive, detect, new_joint};

fn rail() -> Stock {
    stock("rail", inches_64(224), inches_64(96))
}

fn post() -> Stock {
    stock("post", inches_64(224), inches_64(224))
}

/// Joins each pair given with a mortise and tenon, as `detect` finds them.
fn joined(stock: Vec<Stock>, parts: Vec<Part>, pairs: &[(u64, u64)]) -> Document {
    let loose = made_up::document(stock, parts, Vec::new()).unwrap();
    let mut contents = loose.contents().clone();
    for (number, (one, other)) in pairs.iter().enumerate() {
        let meeting = detect(&loose, PartId::new(*one), PartId::new(*other)).unwrap();
        let mut joint = new_joint(&loose, &MortiseAndTenon, meeting);
        joint.id = JointId::new(number as u64 + 1);
        contents.joints.push(joint);
    }
    Document::new(contents).unwrap()
}

/// Two posts standing 1 in into each other, with no joint: they share
/// 1 x 3 1/2 x 30 = 105 in3, found exactly from their boxes. A third at a
/// free angle is left out and counted.
#[test]
fn two_plain_parts_in_one_place_clash() {
    let post = post();
    let mut turned = made_up::part(
        3,
        "Turned",
        &post,
        inches_64(640),
        made_up::STANDING,
        Point3::new(inches_64(1000), Length::ZERO, Length::ZERO),
    );
    turned.placement.orientation = Orientation::default().turned(Axis::Z, Angle::from_degrees(30));
    let document = made_up::document(
        vec![post.clone()],
        vec![
            made_up::part(
                1,
                "Left",
                &post,
                inches_64(1920),
                made_up::STANDING,
                Point3::default(),
            ),
            made_up::part(
                2,
                "Right",
                &post,
                inches_64(1920),
                made_up::STANDING,
                Point3::new(inches_64(160), Length::ZERO, Length::ZERO),
            ),
            turned,
        ],
        Vec::new(),
    )
    .unwrap();
    let found = clashes(&document, &derive(&document, &Registry::builtin()));
    assert_eq!(found.left_out, 1);
    assert_eq!(found.found.len(), 1);
    let clash = &found.found[0];
    assert_eq!(clash.parts, [PartId::new(1), PartId::new(2)]);
    assert_eq!(clash.inside, None);
    assert!(clash.volume.equals(Volume::from_mm3(105.0 * 16_387.064)));
    assert_eq!(
        clash.says().show(&document),
        "Left and Right run into each other."
    );

    // Moved apart until they touch: no clash.
    let mut contents = document.contents().clone();
    contents.parts[1].placement.origin.x = inches_64(224);
    let touching = Document::new(contents).unwrap();
    assert!(
        clashes(&touching, &derive(&touching, &Registry::builtin()))
            .found
            .is_empty()
    );
}

/// A post and two rails at one height, one along X into its right face
/// and one along Y into its front face. Centred on the post, their
/// default tenons of 2 1/2 in reach 3/4 in past the post's middle and run
/// into each other there, 1/2 x 1/2 x 1 3/4 = 0.4375 in3, inside the post.
///
/// With each rail flush to an outer face of the post instead, as a table's
/// aprons are, the tenons just meet: the front rail's tenon is 1/4 to
/// 3/4 in in from the left face, and the side rail's tenon ends 3/4 in
/// short of that face, so they touch in a plane and share nothing. Their
/// blanks' boxes do share space, so this is measured with the kernel, on
/// faces that are flush.
#[test]
fn tenons_that_meet_inside_a_leg() {
    let (rail, post) = (rail(), post());
    let scene = |flush: bool| {
        let mut parts = rail_and_post(
            &rail,
            &post,
            inches_64(1280),
            inches_64(1920),
            inches_64(1664),
            false,
        );
        // Along Y, width upright: the rail's X is the world's +Z and its Z
        // the world's +Y, so its Y is the world's +X.
        let along_y = lying(plus(Axis::Z), plus(Axis::Y)).unwrap();
        let height = parts[0].placement.origin.z;
        let mut side = made_up::part(
            3,
            "Side rail",
            &rail,
            inches_64(1280),
            along_y,
            Point3::new(Length::ZERO, inches_64(112), height),
        );
        if flush {
            // The front rail flush with the post's back face, y from
            // -1 3/4 to -1/4 in; the side rail flush with its left face,
            // x from -1 3/4 to -1/4 in.
            parts[0].placement.origin.y = Length::from_nm(-inches_64(64).nm());
            side.placement.origin.x = Length::from_nm(-inches_64(64).nm());
        }
        parts.push(side);
        joined(vec![rail.clone(), post.clone()], parts, &[(1, 2), (3, 2)])
    };

    let centred = scene(false);
    let derived = derive(&centred, &Registry::builtin());
    let found = clashes(&centred, &derived);
    assert_eq!(found.found.len(), 1, "{found:?}");
    let clash = &found.found[0];
    assert_eq!(clash.parts, [PartId::new(1), PartId::new(3)]);
    assert_eq!(clash.inside, Some(PartId::new(2)));
    assert!(
        clash.volume.equals(Volume::from_mm3(0.4375 * 16_387.064)),
        "{}",
        clash.volume
    );
    assert_eq!(
        clash.says().show(&centred),
        "Rail and Side rail run into each other inside Post."
    );

    let flush = scene(true);
    let derived = derive(&flush, &Registry::builtin());
    let found = clashes(&flush, &derived);
    assert!(found.found.is_empty(), "{found:?}");
    assert!(found.unmeasured.is_empty());
}
