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

/// A kind for the test below: it cuts nothing and brings a peg 3/8 in
/// across that sits in the part that meets and stands 1 in proud of its
/// upper edge (its +X, upright for the rail of `rail_and_post`), halfway
/// along it.
struct ProudPeg;

impl kerf_joints::JointKind for ProudPeg {
    fn key(&self) -> &'static str {
        "proud-peg"
    }
    fn rules(&self) -> u32 {
        1
    }
    fn name(&self) -> &'static str {
        "Proud peg"
    }
    fn about(&self) -> &'static str {
        "A peg standing proud of an edge, for tests."
    }
    fn params(&self) -> &'static [kerf_joints::Param] {
        &[]
    }
    fn accepts(&self, _site: &kerf_joints::Site) -> Result<(), kerf_joints::Says> {
        Ok(())
    }
    fn resolve(&self, _site: &kerf_joints::Site, _joint: &kerf_core::Joint) -> kerf_joints::Values {
        kerf_joints::Values::default()
    }
    fn check(
        &self,
        _site: &kerf_joints::Site,
        _values: &kerf_joints::Values,
    ) -> Vec<kerf_joints::Finding> {
        Vec::new()
    }
    fn cut(
        &self,
        site: &kerf_joints::Site,
        _values: &kerf_joints::Values,
    ) -> Result<kerf_joints::JointResult, kerf_joints::Says> {
        let own = site.own_box(0);
        let middle = Length::from_nm((own.min.z.nm() + own.max.z.nm()) / 2);
        let peg = kerf_geom::round(
            Axis::X,
            [Length::ZERO, middle],
            inches_64(12),
            own.max.x,
            Length::from_nm(own.max.x.nm() + inches_64(64).nm()),
        )
        .unwrap();
        Ok(kerf_joints::JointResult {
            cuts: Default::default(),
            voids: Vec::new(),
            accessories: vec![kerf_joints::Accessory {
                label: "peg",
                source: kerf_joints::Source::Made,
                size: kerf_joints::Size::Round {
                    diameter: inches_64(24),
                    length: inches_64(64),
                },
                trimmed: false,
                within: 0,
                solid: Some(peg),
                out: kerf_core::Face::Right.outward(),
                travel: inches_64(64),
                locks: false,
            }],
            steps: vec![kerf_joints::Step {
                moves: 0,
                along: kerf_core::Face::Top.outward(),
                travel: Length::ZERO,
            }],
        })
    }
    fn cases(&self) -> Vec<kerf_joints::Case> {
        Vec::new()
    }
    fn refusals(&self) -> Vec<kerf_joints::Refusal> {
        Vec::new()
    }
}

/// An accessory is taken with the part it sits in. The rail of
/// `rail_and_post`, its upper edge 26 in up, joined to the post by the
/// proud peg, which stands from 26 to 27 in up halfway along the rail.
/// A shelf 6 in wide and 3/4 in thick lies flat on the rail's upper edge,
/// over the whole rail: the peg runs through its 3/4 in, and the rail and
/// the shelf clash by that much of the peg, the round's area from
/// `kerf-geom` times 3/4 in. Raised 1 1/4 in, the shelf is clear of the
/// peg, and nothing clashes.
#[test]
fn an_accessory_that_runs_into_a_third_part_clashes() {
    let (rail, post) = (rail(), post());
    let shelf = stock("shelf", inches_64(384), inches_64(48));
    let scene = |raised: i64| {
        let mut parts = rail_and_post(
            &rail,
            &post,
            inches_64(1280),
            inches_64(1920),
            inches_64(1664),
            false,
        );
        parts.push(made_up::part_at(
            3,
            "Shelf",
            &shelf,
            inches_64(1280),
            lying(plus(Axis::Y), plus(Axis::X)).unwrap(),
            Point3::new(inches_64(112), inches_64(-192), inches_64(1664 + raised)),
        ));
        let loose = made_up::document(
            vec![rail.clone(), post.clone(), shelf.clone()],
            parts,
            Vec::new(),
        )
        .unwrap();
        let meeting = detect(&loose, PartId::new(1), PartId::new(2)).unwrap();
        let mut contents = loose.contents().clone();
        contents.joints.push(new_joint(&loose, &ProudPeg, meeting));
        Document::new(contents).unwrap()
    };
    let registry = Registry::of(vec![Box::new(ProudPeg)]);

    let on_the_rail = scene(0);
    let found = clashes(&on_the_rail, &derive(&on_the_rail, &registry));
    assert_eq!(found.found.len(), 1, "{found:?}");
    let clash = &found.found[0];
    assert_eq!(clash.parts, [PartId::new(1), PartId::new(3)]);
    let figure = kerf_geom::round_area(inches_64(12)) * i128::from(inches_64(48).nm());
    assert!(
        clash.volume.equals(Volume::from_nm3(figure)),
        "{} against {}",
        clash.volume,
        Volume::from_nm3(figure)
    );
    assert_eq!(
        clash.says().show(&on_the_rail),
        "Rail and Shelf run into each other."
    );

    let raised = scene(80);
    let found = clashes(&raised, &derive(&raised, &registry));
    assert!(found.found.is_empty(), "{found:?}");
}
