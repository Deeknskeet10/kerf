// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The miter, worked by hand: a frame laid flat with rails as wide as
//! each other and with a wider rail, and a box corner.
//!
//! 1/64 in is 396,875 nm; 3/8 in is 9,525,000, 1 1/2 in 38,100,000, 2 in
//! 50,800,000 and 3 in 76,200,000. One cubic inch is 16,387.064 mm3.
//! Wedges are prisms, so their volumes are judged on the mesh, against
//! the figure worked here.
//!
//! # The frame
//!
//! The stile is 3 in wide and 3/4 in thick, 24 in long, lying along the
//! world's +Y with its box from the origin. The rail is 3/4 in thick, 18
//! in long, lying along +X with its bottom end on the stile's right edge
//! (x = 3 in) and its far side level with the stile's top end (y = 24
//! in). In the rail's own frame (`docs/adr/0001-frames-and-the-grid.md`)
//! its X is the world's +Y, its Y the world's +Z and its Z the world's
//! +X; its end at the joint looks along -Z, the stile's top end along +X,
//! and the wedges are pushed along Y, across the thickness, from -3/8 in
//! to 3/8 in. A prism across Y has its outline in (Z, X), in that order.
//!
//! A 3 in rail: its inner side is at x = -1 1/2 in, its outer side at
//! 1 1/2 in, its end at z = 0, and the stile's far side at z = -3 in. The
//! kept wedge is I = (z 0, x -1 1/2 in), P = (0, 1 1/2 in), O = (-3 in,
//! 1 1/2 in): a right triangle with legs of 3 in, at 45 degrees. Its
//! volume is 1/2 x 3 x 3 x 3/4 = 3.375 in3. The rail grows 3 in and its
//! growth is 3 x 3 x 3/4 = 6.75 in3, so 3.375 in3 of its blank is cut
//! away; the stile loses 3.375 in3.
//!
//! A 4 in rail on the same stile: the legs are 4 in across and 3 in deep,
//! not at 45 degrees; the wedge is 1/2 x 4 x 3 x 3/4 = 4.5 in3, the
//! growth 4 x 3 x 3/4 = 9 in3, and each part loses 4.5 in3.
//!
//! # The box corner
//!
//! Two boards 6 in wide and 1/2 in thick stand on edge: the side along
//! +Y, its thickness along X; the front along +X, its end on the side's
//! face and its back face level with the side's far end. The wedge's
//! legs are the two thicknesses, 1/2 in each, and it runs the boards'
//! 6 in width: 1/2 x 1/2 x 1/2 x 6 = 0.75 in3. A front 3/4 in thick on
//! the same side: 1/2 x 3/4 x 1/2 x 6 = 1.125 in3.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Document, Face, Length, PartId, Point3, Stock};
use kerf_geom::{Prism, Solid, Volume, measure, part_blank};
use kerf_joints::made_up::{self, inches_64, lying, part_at, plus, stock};
use kerf_joints::{Deed, Derived, JointState, Level, Miter, Registry, Step, derive};

const ONE: PartId = PartId::new(1);
const OTHER: PartId = PartId::new(2);
const CUBIC_INCH_MM3: f64 = 16_387.064; // not a length: a volume in mm3

/// A volume in cubic inches.
type CubicInches = f64; // not a length: a volume

fn frame(rail: &Stock, y: i64) -> Document {
    let stile = stock("frame", inches_64(192), inches_64(48));
    let mut stocks = vec![stile.clone()];
    if rail.id != stile.id {
        stocks.push(rail.clone());
    }
    made_up::joined(
        &Miter,
        stocks,
        vec![
            part_at(
                1,
                "Rail",
                rail,
                inches_64(1152),
                lying(plus(Axis::Y), plus(Axis::X)).unwrap(),
                Point3::new(inches_64(192), inches_64(y), Length::ZERO),
            ),
            part_at(
                2,
                "Stile",
                &stile,
                inches_64(1536),
                lying(plus(Axis::X), plus(Axis::Y)).unwrap(),
                Point3::default(),
            ),
        ],
        Vec::new(),
    )
    .unwrap()
}

fn boxed(front: &Stock) -> Document {
    let side = stock("box-board", inches_64(384), inches_64(32));
    let mut stocks = vec![side.clone()];
    if front.id != side.id {
        stocks.push(front.clone());
    }
    let thickness = front.thickness.starting();
    made_up::joined(
        &Miter,
        stocks,
        vec![
            part_at(
                1,
                "Front",
                front,
                inches_64(1280),
                lying(plus(Axis::Z), plus(Axis::X)).unwrap(),
                Point3::new(
                    inches_64(32),
                    Length::from_nm(inches_64(768).nm() - thickness.nm()),
                    Length::ZERO,
                ),
            ),
            part_at(
                2,
                "Side",
                &side,
                inches_64(768),
                lying(plus(Axis::Z), plus(Axis::Y)).unwrap(),
                Point3::default(),
            ),
        ],
        Vec::new(),
    )
    .unwrap()
}

fn removed_on_the_mesh(derived: &Derived, part: PartId) -> Volume {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    measure(&blank)
        .unwrap()
        .volume
        .less(measure(&shaped.solid).unwrap().volume)
}

/// Both parts lose `cubic_inches` on the mesh.
fn both_lose(derived: &Derived, cubic_inches: CubicInches) {
    for part in [ONE, OTHER] {
        let lost = removed_on_the_mesh(derived, part);
        assert!(
            lost.equals(Volume::from_mm3(cubic_inches * CUBIC_INCH_MM3)),
            "{part} lost {lost}"
        );
    }
}

fn nm(nm: i64) -> Length {
    Length::from_nm(nm)
}

#[test]
fn a_flat_frame_of_equal_rails_is_cut_at_45_degrees() {
    let document = frame(&stock("frame", inches_64(192), inches_64(48)), 1344);
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    assert!(joint.values.as_ref().unwrap().0.is_empty());

    let rail = &derived.parts[&ONE];
    assert_eq!(rail.growth, [(Face::Bottom, inches_64(192))]);
    assert_eq!(rail.features[0].deed, Deed::Kept);
    assert_eq!(rail.features[0].piece.label, "miter");
    let wedge = Prism::new(
        Axis::Y,
        vec![
            [nm(0), nm(-38_100_000)],
            [nm(0), nm(38_100_000)],
            [nm(-76_200_000), nm(38_100_000)],
        ],
        nm(-9_525_000),
        nm(9_525_000),
    )
    .unwrap();
    assert_eq!(rail.features[0].piece.solid, Solid::Prism(wedge));
    assert_eq!(derived.parts[&OTHER].features[0].deed, Deed::Removed);
    both_lose(&derived, 3.375);

    // Nothing holds it: it comes apart at once, the rail drawing back.
    assert_eq!(
        joint.result.as_ref().unwrap().steps,
        [Step {
            moves: 0,
            along: Face::Top.outward(),
            travel: Length::ZERO,
        }]
    );
    // And the note every miter carries: true of every glued miter, so it
    // is a note, not a warning, and it asks for nothing Kerf cannot draw.
    assert_eq!(joint.findings.len(), 1);
    assert_eq!(joint.findings[0].level, Level::Note);
    assert_eq!(
        joint.findings[0].says.show(&document),
        "Glue alone holds a miter poorly: the end grain of Rail meets the end grain of Stile, \
         which takes almost no glue. Kerf does not draw splines yet: plan splines or keys, or \
         nails for a picture frame."
    );
}

/// The 4 in rail: O is 4 in across from I and 3 in deep, so the cut is
/// not at 45 degrees and still runs from corner to corner.
#[test]
fn a_wider_rail_is_cut_from_corner_to_corner() {
    let document = frame(&stock("wide-rail", inches_64(256), inches_64(48)), 1280);
    let derived = derive(&document, &Registry::builtin());
    let rail = &derived.parts[&ONE];
    let wedge = Prism::new(
        Axis::Y,
        vec![
            [nm(0), nm(-50_800_000)],
            [nm(0), nm(50_800_000)],
            [nm(-76_200_000), nm(50_800_000)],
        ],
        nm(-9_525_000),
        nm(9_525_000),
    )
    .unwrap();
    assert_eq!(rail.features[0].piece.solid, Solid::Prism(wedge));
    assert_eq!(rail.growth, [(Face::Bottom, inches_64(192))]);
    both_lose(&derived, 4.5);
    // Not 45 degrees, so the note says how to mark it by lengths: the
    // cut on the rail crosses its own 4 in while it runs the stile's 3 in
    // along it, and the cut on the stile crosses its 3 in while it runs
    // 4 in along it.
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.findings.len(), 1);
    assert_eq!(joint.findings[0].level, Level::Note);
    assert_eq!(
        joint.findings[0].says.show(&document),
        "Glue alone holds a miter poorly: the end grain of Rail meets the end grain of Stile, \
         which takes almost no glue. Kerf does not draw splines yet: plan splines or keys, or \
         nails for a picture frame. The two are not as wide as each other, so the cut is not \
         at 45 degrees: mark it by lengths. On Rail it crosses its 4\" while it runs 3\" along \
         it; on Stile it crosses its 3\" while it runs 4\" along it."
    );
}

#[test]
fn a_box_corner_is_cut_across_the_thickness() {
    let board = stock("box-board", inches_64(384), inches_64(32));
    let derived = derive(&boxed(&board), &Registry::builtin());
    assert_eq!(derived.parts[&ONE].growth, [(Face::Bottom, inches_64(32))]);
    both_lose(&derived, 0.75);

    let thick = stock("thick-board", inches_64(384), inches_64(48));
    let derived = derive(&boxed(&thick), &Registry::builtin());
    assert_eq!(derived.parts[&ONE].growth, [(Face::Bottom, inches_64(32))]);
    both_lose(&derived, 1.125);
}
