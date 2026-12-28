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
use kerf_joints::{Deed, Derived, JointKind, JointState, Level, Miter, Registry, Step, derive};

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
    // Its one setting, the spline, is off, and its sizes do not apply.
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.toggle("splined"), Some(false));
    assert!(
        values
            .0
            .iter()
            .all(|value| value.key == "splined" || !value.applies)
    );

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
         which takes almost no glue. Plan keys across the corner, or nails for a picture frame."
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
         which takes almost no glue. Plan keys across the corner, or nails for a picture \
         frame. The two are not as wide as each other, so the cut is not \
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

/// The splined box corner: boards 4 in wide and 3/4 in thick, T =
/// 19,050,000 nm, the joint 4 in = 101,600,000 nm long.
///
/// Shares along each axis on the 45-degree slant, a size over the square
/// root of two (0.70710678118) to the nearest nanometre:
///
/// - the slot's middle, 1/8 in + 1/16 in = 4,762,500 from the inside
///   corner along the miter: m = 3,367,595.99, so 3,367,596;
/// - half the 1/8 in spline, 1,587,500: a = 1,122,531.99, so 1,122,532;
/// - the depth: the deepest corner two thirds across, 12,700,000, leaves
///   12,700,000 - 3,367,596 - 1,122,532 = 8,209,872 along each axis,
///   8,209,872 x 1.41421356 = 11,610,512 square to the miter; down to a
///   whole 1/16 in (1,587,500), 7/16 in = 11,112,500, so b =
///   7,857,724.1, 7,857,724.
///
/// The slot is a square-cornered outline with sides (2a, 2a) and (-2b,
/// 2b) along the two axes: its area is 2a x 2b + 2a x 2b = 8ab =
/// 8 x 1,122,532 x 7,857,724 = 70,564,373,097,344 nm2, against 1/8 in x
/// 7/8 in = 70,564,375,000,000 nominal. Its middle is on the miter, so
/// each board holds half, 4ab.
/// The front's blank runs out to the outside corner, its growth
/// included; it keeps the wedge of the T by T square on its side of the
/// miter, less its half of the slot. The side loses the other wedge and
/// its half. So per nanometre of the joint's length each board loses T^2
/// / 2 + 4ab from its blank. The spline is 8ab x 101,600,000.
#[test]
fn a_spline_bridges_a_box_corner() {
    let document = Miter
        .cases()
        .into_iter()
        .find(|case| case.name == "a splined box corner, defaults")
        .unwrap()
        .document;
    let derived = derive(&document, &Registry::builtin());
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.toggle("splined"), Some(true));
    assert_eq!(values.length("spline-thickness").unwrap().nm(), 3_175_000);
    assert_eq!(values.length("slot-depth").unwrap().nm(), 11_112_500);
    assert_eq!(
        joint.findings[0].says.show(&document),
        "Saw the slots with a full-kerf blade tilted to 45 degrees, square to the mitered \
         faces, 1/8\" wide and 7/16\" deep, 1/8\" from the inside corner, and make the spline \
         with its grain across the joint."
    );

    let (a, b, t, long) = (
        1_122_532_i128,
        7_857_724_i128,
        19_050_000_i128,
        101_600_000_i128,
    );
    let blank = |part: PartId| -> Volume {
        let solid: Solid = part_blank(derived.parts[&part].blank).unwrap().into();
        measure(&solid).unwrap().volume
    };
    let finished = |part: PartId| measure(&derived.parts[&part].solid).unwrap().volume;
    let wedge = t * t / 2 * long;
    let half_slot = 4 * a * b * long;
    let lost = blank(ONE).less(finished(ONE));
    assert!(
        lost.equals(Volume::from_nm3(wedge + half_slot)),
        "the front loses {lost}"
    );
    let lost = blank(OTHER).less(finished(OTHER));
    assert!(
        lost.equals(Volume::from_nm3(wedge + half_slot)),
        "the side loses {lost}"
    );

    let result = joint.result.as_ref().unwrap();
    assert_eq!(result.accessories.len(), 1);
    let spline = &result.accessories[0];
    assert_eq!(spline.label, "spline");
    assert_eq!(spline.source, kerf_joints::Source::Made);
    // Its grain across the joint: its length is its size across the
    // miter, twice the depth; its width the joint's length.
    assert_eq!(
        spline.size,
        kerf_joints::Size::Flat {
            width: Length::from_nm(101_600_000),
            thickness: Length::from_nm(3_175_000),
            length: Length::from_nm(22_225_000),
        }
    );
    assert!(spline.locks);
    let held = measure(spline.solid.as_ref().unwrap()).unwrap().volume;
    assert!(held.equals(Volume::from_nm3(8 * a * b * long)), "{held}");
    // The front is drawn back as far as the side is thick.
    assert_eq!(result.steps[0].travel.nm(), 19_050_000);
}
