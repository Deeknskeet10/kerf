// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rabbet, the dado and the groove, worked by hand.
//!
//! The stock is made up. 1/64 in is 396,875 nm, so 1/16 in is 1,587,500
//! nm, 1/4 in 6,350,000, 1/2 in 12,700,000, 3/4 in 19,050,000 and 1 in
//! 25,400,000. One cubic inch is 25,400,000^3 nm3.
//!
//! # The shelf and the side (dado and rabbet)
//!
//! The side is 11 1/4 in wide, 3/4 in thick and 36 in tall, standing with
//! its own axes along the world's, its box from the world's origin: x
//! from 0 to 11 1/4 in, y from 0 to 3/4 in, z from 0 to 36 in. In its own
//! frame (`docs/adr/0001-frames-and-the-grid.md`) its width runs from
//! -5 5/8 in to 5 5/8 in (285,750,000 nm is even, so the faces are at
//! -142,875,000 and 142,875,000), its thickness from -3/8 to 3/8 in
//! (-9,525,000 to 9,525,000), and its length from 0 up: its origin is at
//! (5 5/8 in, 3/8 in, 0) in the world.
//!
//! The shelf is the same 11 1/4 by 3/4 in stock, 20 in long, lying flat
//! along the world's +Y from the side's front face (y = 3/4 in), its edges
//! level with the side's. Its own X is the world's +X, its Z the world's
//! +Y, and so its Y is Z x X = -Z of the world: its bottom end looks along
//! -Y of the world, at the side. Its own box is x from -142,875,000 to
//! 142,875,000, y from -9,525,000 to 9,525,000, z from 0 to 508,000,000.
//!
//! # The panel and the rail (groove)
//!
//! The rail is 3 1/2 in wide, 1 1/2 in thick and 24 in tall, standing as
//! the side does: x from 0 to 3 1/2 in, y from 0 to 1 1/2 in. Its own
//! frame has x from -1 3/4 to 1 3/4 in and y from -3/4 to 3/4 in, its
//! origin at (1 3/4 in, 3/4 in, 0). The panel is 1/2 in thick and 11 1/2
//! in wide, of 12 in stock, 24 in long, standing with its width along the
//! world's +Y from the rail's front face and its thickness from x = 1 1/2
//! in to 2 in, so it is centred on the rail. Its own X is the world's +Y,
//! so its left face (-X) lies on the rail.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Document, Face, Length, PartId, Point3, Setting, Sizing, Stock, Value};
use kerf_geom::{Cuboid, Solid, Volume, box_volume, measure, part_blank};
use kerf_joints::made_up::{self, STANDING, inches_64, lying, part, part_at, plus, put_at, stock};
use kerf_joints::{
    Dado, Deed, Derived, Groove, JointKind, JointState, Level, Rabbet, Registry, Step, derive,
};

const MEETS: PartId = PartId::new(1);
const RECEIVES: PartId = PartId::new(2);

/// One cubic inch in cubic nanometres.
const CUBIC_INCH: i128 = 25_400_000 * 25_400_000 * 25_400_000;

fn side() -> Stock {
    stock("side", inches_64(720), inches_64(48))
}

/// A shelf of the side's stock with its upper face `top` sixty-fourths up.
fn shelf(kind: &dyn JointKind, top: i64, settings: Vec<Setting>) -> Document {
    let flat = lying(plus(kerf_core::Axis::X), plus(kerf_core::Axis::Y)).unwrap();
    made_up::joined(
        kind,
        vec![side()],
        vec![
            part_at(
                1,
                "Shelf",
                &side(),
                inches_64(1280),
                flat,
                Point3::new(Length::ZERO, inches_64(48), inches_64(top - 48)),
            ),
            part_at(
                2,
                "Side",
                &side(),
                inches_64(2304),
                STANDING,
                Point3::default(),
            ),
        ],
        settings,
    )
    .unwrap()
}

/// The panel, its thickness from `at` sixty-fourths across the rail.
fn panel(kind: &dyn JointKind, at: i64) -> Document {
    let rail = stock("rail", inches_64(224), inches_64(96));
    let stock_of_panel = stock("panel", inches_64(768), inches_64(32));
    let upright = lying(plus(kerf_core::Axis::Y), plus(kerf_core::Axis::Z)).unwrap();
    let mut board = part(
        1,
        "Panel",
        &stock_of_panel,
        inches_64(1536),
        upright,
        Point3::default(),
    );
    board.width = Sizing::Own(inches_64(736));
    made_up::joined(
        kind,
        vec![stock_of_panel.clone(), rail.clone()],
        vec![
            put_at(
                board,
                &stock_of_panel,
                Point3::new(inches_64(at), inches_64(96), Length::ZERO),
            ),
            part_at(
                2,
                "Rail",
                &rail,
                inches_64(1536),
                STANDING,
                Point3::default(),
            ),
        ],
        Vec::new(),
    )
    .unwrap()
}

fn cuboid(min: [i64; 3], max: [i64; 3]) -> Solid {
    Cuboid::new(
        Point3::from_nm(min[0], min[1], min[2]),
        Point3::from_nm(max[0], max[1], max[2]),
    )
    .unwrap()
    .into()
}

fn worked(document: &Document) -> Derived {
    derive(document, &Registry::builtin())
}

/// The blank's volume less the finished part's, exactly.
fn removed(derived: &Derived, part: PartId) -> i128 {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    box_volume(&blank).unwrap() - box_volume(&shaped.solid).unwrap()
}

/// The same on the meshes.
fn removed_on_the_mesh(derived: &Derived, part: PartId) -> Volume {
    let shaped = &derived.parts[&part];
    let blank: Solid = part_blank(shaped.blank).unwrap().into();
    measure(&blank)
        .unwrap()
        .volume
        .less(measure(&shaped.solid).unwrap().volume)
}

/// The shelf level with the top of the side is a case top in a rabbet.
/// Half the side's 3/4 in is 3/8 in (9,525,000). In the side's frame the
/// rabbet runs from z = 35 1/4 in (895,350,000) to the top at 36 in
/// (914,400,000) and 1/64 in past it, and along y from 3/8 - 3/8 = 0 to
/// the front face and past it. The side loses 11 1/4 x 3/8 x 3/4 =
/// 3.1640625 in3.
#[test]
fn a_top_level_with_the_side_takes_a_rabbet_half_the_side_deep() {
    let document = shelf(&Rabbet, 2304, Vec::new());
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    assert_eq!(
        joint.values.as_ref().unwrap().length("depth"),
        Some(inches_64(24))
    );
    let side = &derived.parts[&RECEIVES];
    assert_eq!(side.features[0].piece.label, "rabbet");
    assert_eq!(
        side.features[0].piece.solid,
        cuboid(
            [-142_875_000 - 396_875, 0, 895_350_000],
            [
                142_875_000 + 396_875,
                9_525_000 + 396_875,
                914_400_000 + 396_875
            ]
        )
    );
    assert_eq!(
        removed(&derived, RECEIVES) * 10_000_000,
        31_640_625 * CUBIC_INCH
    );
    assert_eq!(derived.parts[&MEETS].blank.length, inches_64(1304));
    // 3.1640625 in3 is 51,849.1478... mm3 at 16,387.064 mm3 to the inch.
    assert!(
        removed_on_the_mesh(&derived, RECEIVES).equals(Volume::from_mm3(3.164_062_5 * 16_387.064))
    );
    assert_eq!(removed(&derived, MEETS), 0);
    // Open at the side's top, the rabbet holds nothing across that way,
    // so the contract cannot tell a travel too short: it is pinned here.
    // The top lifts back off along its own +Z by the depth, 3/8 in.
    assert_eq!(
        joint.result.as_ref().unwrap().steps,
        [Step {
            moves: 0,
            along: Face::Top.outward(),
            travel: inches_64(24),
        }]
    );
}

/// A back panel along the side of the rail takes a rabbet, at half the
/// rail's 1 1/2 in: 3/4 in. The panel is solid made-up board housed by its
/// long-grain edge, so 1/8 in of room is left at the bottom and it grows
/// 3/4 - 1/8 = 5/8 in. That would make the 11 1/2 in panel 12 1/8 in
/// wide, 1/8 in more than its 12 in stock gives, so the joint says so.
#[test]
fn a_rabbet_along_a_side_grows_the_panel_only_as_far_as_its_stock() {
    let document = panel(&Rabbet, 192);
    let derived = worked(&document);
    let JointState::DoesNotFit(why) = &derived.joints[&document.joints()[0].id].state else {
        panic!("the panel cannot grow 3/4 in");
    };
    assert_eq!(
        why.show(&document),
        "Panel would have to be 1/8\" wider than its stock gives to take this joint. Make \
         Panel smaller by that much, or the joint shallower."
    );
}

/// A third of the side's 3/4 in is 1/4 in, on the 1/16 in grid. The shelf
/// grows 1/4 in at its bottom end and keeps it all: the housed end, x
/// and y across the shelf, z from -1/4 in to 0. In the side's frame the
/// shelf's upper face at 24 in and its lower at 23 1/4 in (590,550,000 nm)
/// bound the dado along z; across the side's width it runs out through
/// both edges and reaches 1/64 in past each; along y it runs from 3/8 -
/// 1/4 = 1/8 in (3,175,000) to the front face, and 1/64 in past it.
///
/// The side loses 11 1/4 x 1/4 x 3/4 = 2.109375 in3, the shelf nothing:
/// its blank is its box grown 1/4 in, and it keeps all of that.
#[test]
fn a_shelf_takes_a_dado_a_third_of_the_side_deep() {
    let document = shelf(&Dado, 1536, Vec::new());
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("depth"), Some(inches_64(16)));

    let shelf = &derived.parts[&MEETS];
    assert_eq!(shelf.growth, [(Face::Bottom, inches_64(16))]);
    assert_eq!(shelf.blank.length, inches_64(1296));
    assert_eq!(shelf.features[0].deed, Deed::Kept);
    assert_eq!(shelf.features[0].piece.label, "housed end");
    assert_eq!(
        shelf.features[0].piece.solid,
        cuboid(
            [-142_875_000, -9_525_000, -6_350_000],
            [142_875_000, 9_525_000, 0]
        )
    );
    let side = &derived.parts[&RECEIVES];
    assert_eq!(side.features[0].deed, Deed::Removed);
    assert_eq!(side.features[0].piece.label, "dado");
    assert_eq!(
        side.features[0].piece.solid,
        cuboid(
            [-142_875_000 - 396_875, 3_175_000, 590_550_000],
            [142_875_000 + 396_875, 9_525_000 + 396_875, 609_600_000]
        )
    );
    assert_eq!(
        removed(&derived, RECEIVES) * 1_000_000,
        2_109_375 * CUBIC_INCH
    );
    assert_eq!(removed(&derived, MEETS), 0);
    assert!(
        removed_on_the_mesh(&derived, RECEIVES).equals(Volume::from_mm3(2.109_375 * 16_387.064))
    );
    let result = joint.result.as_ref().unwrap();
    assert_eq!(
        result.steps,
        [Step {
            moves: 0,
            along: Face::Top.outward(),
            travel: inches_64(16),
        }]
    );
}

/// A dado set past half the side warns, with the sizes: 1/2 in of 3/4 in.
#[test]
fn a_deep_dado_is_warned_about() {
    let document = shelf(
        &Dado,
        1536,
        vec![Setting::new("depth", Value::Length(inches_64(32)))],
    );
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    assert_eq!(joint.findings.len(), 1);
    assert_eq!(joint.findings[0].level, Level::Warning);
    assert_eq!(
        joint.findings[0].says.show(&document),
        "The dado is 1/2\" deep in Side, which is 3/4\" thick there. A dado deeper than half \
         the part it is cut in weakens that part."
    );
}

/// A third of the rail's 1 1/2 in is 1/2 in. The panel is made-up solid
/// board, housed by its long-grain edge, so 1/8 in of room is left between
/// that edge and the bottom of the groove (Paul Anthony's "at least 1/8""):
/// its left face grows 1/2 - 1/8 = 3/8 in, which makes it 11 7/8 in to
/// cut, not the 12 in to the bottom of the groove. In the rail's frame the
/// groove runs across x from 1 1/2 - 1 3/4 = -1/4 in to 2 - 1 3/4 =
/// 1/4 in; along y from 3/4 - 1/2 = 1/4 in to the front face and 1/64 in
/// past it; along z out through both ends. The rail loses 1/2 x 1/2 x 24
/// = 6 in3. In the panel's frame its left face is at -(11 1/2 in / 2) =
/// -146,050,000, and the housed edge runs from there 3/8 in further,
/// across its whole thickness and length. The room is a declared void in
/// the rail: x from -1/4 to 1/4 in, y from 1/4 to 3/8 in (3,175,000 to
/// 9,525,000), z the rail's length, 1/2 x 1/8 x 24 = 1.5 in3.
#[test]
fn a_panel_takes_a_groove_a_third_of_the_rail_deep() {
    let document = panel(&Groove, 96);
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("depth"), Some(inches_64(32)));
    assert_eq!(values.length("room"), Some(inches_64(8)));
    let board = &derived.parts[&MEETS];
    assert_eq!(board.growth, [(Face::Left, inches_64(24))]);
    assert_eq!(board.blank.width, inches_64(760));
    assert_eq!(board.features[0].piece.label, "housed edge");
    assert_eq!(
        board.features[0].piece.solid,
        cuboid(
            [-146_050_000 - 9_525_000, -6_350_000, 0],
            [-146_050_000, 6_350_000, 609_600_000]
        )
    );
    let result = joint.result.as_ref().unwrap();
    assert_eq!(result.voids.len(), 1);
    assert_eq!(result.voids[0].within, 1);
    assert_eq!(
        result.voids[0].solid,
        cuboid(
            [-6_350_000, 6_350_000, 0],
            [6_350_000, 9_525_000, 609_600_000]
        )
    );
    assert_eq!(
        box_volume(&result.voids[0].solid).unwrap() * 10,
        15 * CUBIC_INCH
    );
    assert_eq!(result.steps[0].travel, inches_64(24));
    let rail = &derived.parts[&RECEIVES];
    assert_eq!(rail.features[0].piece.label, "groove");
    assert_eq!(
        rail.features[0].piece.solid,
        cuboid(
            [-6_350_000, 6_350_000, -396_875],
            [6_350_000, 19_050_000 + 396_875, 609_600_000 + 396_875]
        )
    );
    assert_eq!(removed(&derived, RECEIVES), 6 * CUBIC_INCH);
    assert!(removed_on_the_mesh(&derived, RECEIVES).equals(Volume::from_mm3(6.0 * 16_387.064)));
}

/// Each of the three takes only its own housing, and names the one that
/// fits.
#[test]
fn each_housing_names_the_one_the_parts_want() {
    let says = |_kind: &dyn JointKind, document: &Document| {
        let derived = worked(document);
        match &derived.joints[&document.joints()[0].id].state {
            JointState::DoesNotFit(why) => why.show(document),
            JointState::Fits => "fits".to_owned(),
        }
    };
    let across = shelf(&Groove, 1536, Vec::new());
    assert_eq!(
        says(&Groove, &across),
        "This housing runs across the grain of Side, away from its ends: that is a dado."
    );
    let along = panel(&Dado, 96);
    assert_eq!(
        says(&Dado, &along),
        "This housing runs along the grain of Rail, away from its sides: that is a groove."
    );
    let at_end = shelf(&Dado, 2304, Vec::new());
    assert_eq!(
        says(&Dado, &at_end),
        "This housing is open at the end of Side: that is a rabbet."
    );
    let at_side = panel(&Groove, 192);
    assert_eq!(
        says(&Groove, &at_side),
        "This housing is open along the side of Rail: that is a rabbet."
    );
}

// # Housings in an edge
//
// A made-up stile 2 1/2 in wide and 3/4 in thick, 24 in tall, stands with
// its box from the world's origin: x from 0 to 2 1/2 in, y from 0 to
// 3/4 in. In its own frame x runs from -1 1/4 to 1 1/4 in (31,750,000
// nm) and y from -3/8 to 3/8 in (9,525,000 nm). Its right face, at x =
// 2 1/2 in, is an edge 3/4 in wide: the stile is larger along a trench's
// depth there (2 1/2 in) than across the trench (3/4 in), so a trench cut
// in it is cut in a narrow face.

/// The stile, and a panel of `stock_of_panel`, cut 11 in wide and 24 in
/// long, standing beside it with its grain the same way and its width
/// along the world's X from the stile's right edge; its thickness from
/// `at` sixty-fourths across the stile's 3/4 in. The panel's own frame
/// has x from -5 1/2 in (-139,700,000) to 5 1/2 in: its left edge is on
/// the stile's.
fn in_an_edge(
    kind: &dyn JointKind,
    stock_of_panel: &Stock,
    at: i64,
    settings: Vec<Setting>,
) -> Document {
    let stile = stock("stile", inches_64(160), inches_64(48));
    let mut board = part(
        1,
        "Panel",
        stock_of_panel,
        inches_64(1536),
        STANDING,
        Point3::default(),
    );
    board.width = Sizing::Own(inches_64(704));
    made_up::joined(
        kind,
        vec![stock_of_panel.clone(), stile.clone()],
        vec![
            put_at(
                board,
                stock_of_panel,
                Point3::new(inches_64(160), inches_64(at), Length::ZERO),
            ),
            part_at(
                2,
                "Stile",
                &stile,
                inches_64(1536),
                STANDING,
                Point3::default(),
            ),
        ],
        settings,
    )
    .unwrap()
}

fn quarter_panel() -> Stock {
    stock("panel", inches_64(768), inches_64(16))
}

fn said(document: &Document) -> Vec<String> {
    worked(document).joints[&document.joints()[0].id]
        .findings
        .iter()
        .map(|finding| finding.says.show(document))
        .collect()
}

/// A 1/4 in panel centred on the stile's edge, y from 1/4 to 1/2 in: the
/// two edges are of two widths, so the panel's meets (a butt), and a
/// groove fits. In an edge the depth is half the stile's thickness across
/// the groove, 3/8 in, Woodcraft's figure for a 3/4 in stile (by a third
/// of the 2 1/2 in it would have been 13/16 in). The panel is solid wood
/// housed by its long-grain edge, so 1/8 in of room is left: it grows
/// 3/8 - 1/8 = 1/4 in, 11 1/4 in to cut. The walls beside the groove are
/// (3/4 - 1/4) / 2 = 1/4 in each, a third of the edge's 3/4 in, which is
/// not thinner than a third: nothing is said.
///
/// In the stile's frame the groove is x from 1 1/4 - 3/8 = 7/8 in
/// (22,225,000) to its right face and 1/64 in past it, y from -1/8 to
/// 1/8 in, z out through both ends; the stile loses 3/8 x 1/4 x 24 =
/// 2.25 in3. The room is the void x from 7/8 to 1 in, 1/8 x 1/4 x 24 =
/// 0.75 in3. In the panel's frame the housed edge is x from -5 1/2 - 1/4
/// to -5 1/2 in, y from -1/8 to 1/8 in. The panel comes out along its own
/// +X by the 1/4 in it went in.
#[test]
fn a_panel_in_a_stiles_edge_takes_a_groove_half_the_edge_deep() {
    let document = in_an_edge(&Groove, &quarter_panel(), 16, Vec::new());
    assert!(matches!(
        document.joints()[0].meeting,
        kerf_core::Meeting::Butt { .. }
    ));
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("depth"), Some(inches_64(24)));
    assert_eq!(values.length("room"), Some(inches_64(8)));

    let board = &derived.parts[&MEETS];
    assert_eq!(board.growth, [(Face::Left, inches_64(16))]);
    assert_eq!(board.blank.width, inches_64(720));
    assert_eq!(
        board.features[0].piece.solid,
        cuboid(
            [-139_700_000 - 6_350_000, -3_175_000, 0],
            [-139_700_000, 3_175_000, 609_600_000]
        )
    );
    let stile = &derived.parts[&RECEIVES];
    assert_eq!(stile.features[0].piece.label, "groove");
    assert_eq!(
        stile.features[0].piece.solid,
        cuboid(
            [22_225_000, -3_175_000, -396_875],
            [31_750_000 + 396_875, 3_175_000, 609_600_000 + 396_875]
        )
    );
    assert_eq!(removed(&derived, RECEIVES) * 100, 225 * CUBIC_INCH);
    assert!(removed_on_the_mesh(&derived, RECEIVES).equals(Volume::from_mm3(2.25 * 16_387.064)));
    let result = joint.result.as_ref().unwrap();
    assert_eq!(
        result.voids[0].solid,
        cuboid(
            [22_225_000, -3_175_000, 0],
            [25_400_000, 3_175_000, 609_600_000]
        )
    );
    assert_eq!(
        box_volume(&result.voids[0].solid).unwrap() * 100,
        75 * CUBIC_INCH
    );
    assert_eq!(
        result.steps,
        [Step {
            moves: 0,
            along: Face::Right.outward(),
            travel: inches_64(16),
        }]
    );
}

/// A 5/8 in panel centred on the 3/4 in edge, y from 1/16 to 11/16 in,
/// leaves 1/16 in of wood on each side of its groove, less than a third of
/// the edge: one warning, for the thinner wall (here both are as thin).
#[test]
fn a_groove_that_leaves_thin_walls_in_an_edge_is_warned_about() {
    let thick = stock("thick-panel", inches_64(768), inches_64(40));
    let document = in_an_edge(&Groove, &thick, 4, Vec::new());
    assert_eq!(
        worked(&document).joints[&document.joints()[0].id].state,
        JointState::Fits
    );
    assert_eq!(
        said(&document),
        [
            "The groove leaves only 1/16\" of wood beside it in the edge of Stile, less than a \
          third of the edge's 3/4\". A wall that thin breaks away: use a thinner Panel, or a \
          thicker Stile."
        ]
    );
}

/// Set 1 in deep, the groove in the edge is deeper than the edge is thick:
/// a warning. It still leaves 1 1/2 in behind it.
#[test]
fn a_groove_deeper_than_its_edge_is_thick_is_warned_about() {
    let document = in_an_edge(
        &Groove,
        &quarter_panel(),
        16,
        vec![Setting::new("depth", Value::Length(inches_64(64)))],
    );
    assert_eq!(
        said(&document),
        [
            "The groove is 1\" deep in the edge of Stile, deeper than that edge is thick \
          (3/4\"). Its walls would be weak: make it shallower. Half the edge's thickness is \
          usual."
        ]
    );
}

/// A solid panel set with no room at the bottom of its groove is warned
/// about in the shop's words, and grows the whole 3/8 in. Room as much as
/// the depth is wrong: the panel would not reach into the groove.
#[test]
fn a_solid_panel_wants_room_to_move() {
    let tight = in_an_edge(
        &Groove,
        &quarter_panel(),
        16,
        vec![Setting::new("room", Value::Length(Length::ZERO))],
    );
    assert_eq!(
        said(&tight),
        [
            "Panel is solid wood, and it swells and shrinks across its grain. Housed tight to \
          the bottom of the groove it will burst the frame or crack: leave room there (1/8\" \
          at each edge for each foot of its width, built in winter), and do not glue it in."
        ]
    );
    assert_eq!(
        worked(&tight).parts[&MEETS].growth,
        [(Face::Left, inches_64(24))]
    );

    let none = in_an_edge(
        &Groove,
        &quarter_panel(),
        16,
        vec![Setting::new("room", Value::Length(inches_64(24)))],
    );
    let JointState::DoesNotFit(why) = &worked(&none).joints[&none.joints()[0].id].state else {
        panic!("room as deep as the groove does not fit");
    };
    assert_eq!(
        why.show(&none),
        "The room left at the bottom of the groove, 3/8\", is as much as the groove is deep: \
         Panel would not reach into it. Leave less room, or cut the groove deeper."
    );
}

/// A sheet moves too little to need room to swell, but is left 1/8 in to go
/// in (the groove's second rules, `stopped.rs` has the source); an end is
/// not where a solid panel moves: a plywood panel in the stile's edge grows
/// 3/8 - 1/8 = 1/4 in, with the 1/8 in under it a void, and a solid
/// panel's end in a rail's edge is housed to the bottom.
///
/// The rail is the stile's stock lying on edge along the world's X, 20 in
/// long, its box x from 0 to 20 in, y from 0 to 3/4 in, z from 0 to
/// 2 1/2 in: its upper edge is 3/4 in wide. A made-up solid panel 1/4 in
/// thick, cut 20 in wide from 24 in stock and 12 in long, stands on it
/// with its grain upright, y from 1/4 to 1/2 in: its bottom end is on the
/// rail's edge, and its sides are level with the rail's ends, so the
/// trench runs along the rail and out through both ends, a groove. Half
/// of 3/4 in is 3/8 in: the panel grows 3/8 in past its end, 12 3/8 in to
/// cut, and the rail loses 3/8 x 1/4 x 20 = 1.875 in3.
#[test]
fn a_sheet_is_left_room_to_go_in_and_a_solid_end_none() {
    let mut plywood = quarter_panel();
    plywood.category = kerf_core::Category::Sheet;
    let document = in_an_edge(&Groove, &plywood, 16, Vec::new());
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(
        joint.values.as_ref().unwrap().length("room"),
        Some(inches_64(8))
    );
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    assert_eq!(joint.result.as_ref().unwrap().voids.len(), 1);
    assert_eq!(derived.parts[&MEETS].growth, [(Face::Left, inches_64(16))]);

    let rail = stock("stile", inches_64(160), inches_64(48));
    let wide = stock("wide-panel", inches_64(1536), inches_64(16));
    let mut board = part(
        1,
        "Panel",
        &wide,
        inches_64(768),
        STANDING,
        Point3::default(),
    );
    board.width = Sizing::Own(inches_64(1280));
    let document = made_up::joined(
        &Groove,
        vec![wide.clone(), rail.clone()],
        vec![
            put_at(
                board,
                &wide,
                Point3::new(Length::ZERO, inches_64(16), inches_64(160)),
            ),
            part_at(
                2,
                "Rail",
                &rail,
                inches_64(1280),
                lying(plus(kerf_core::Axis::Z), plus(kerf_core::Axis::X)).unwrap(),
                Point3::default(),
            ),
        ],
        Vec::new(),
    )
    .unwrap();
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("depth"), Some(inches_64(24)));
    assert_eq!(values.length("room"), Some(Length::ZERO));
    let board = &derived.parts[&MEETS];
    assert_eq!(board.growth, [(Face::Bottom, inches_64(24))]);
    assert_eq!(board.blank.length, inches_64(792));
    assert_eq!(removed(&derived, RECEIVES) * 1_000, 1_875 * CUBIC_INCH);
}

/// The 1/4 in panel level with the stile's face at y = 0, y from 0 to
/// 1/4 in: open along that face, a rabbet in the edge. Half the edge's 3/4 in is
/// 3/8 in; with 1/8 in of room the panel grows 1/4 in. One wall is left,
/// 3/4 - 1/4 = 1/2 in, more than a third of the edge. In the stile's frame
/// the rabbet is x from 7/8 in to the right face and 1/64 in past it, y
/// from 1/64 in past that face (-3/8 in) to -3/8 + 1/4 = -1/8 in, z
/// out through both ends: 3/8 x 1/4 x 24 = 2.25 in3.
#[test]
fn a_panel_level_with_a_stiles_face_takes_a_rabbet_in_its_edge() {
    let document = in_an_edge(&Rabbet, &quarter_panel(), 0, Vec::new());
    let derived = worked(&document);
    let joint = &derived.joints[&document.joints()[0].id];
    assert_eq!(joint.state, JointState::Fits);
    assert!(joint.findings.is_empty(), "{:?}", joint.findings);
    let values = joint.values.as_ref().unwrap();
    assert_eq!(values.length("depth"), Some(inches_64(24)));
    assert_eq!(values.length("room"), Some(inches_64(8)));
    assert_eq!(derived.parts[&MEETS].growth, [(Face::Left, inches_64(16))]);
    assert_eq!(
        derived.parts[&RECEIVES].features[0].piece.solid,
        cuboid(
            [22_225_000, -9_525_000 - 396_875, -396_875],
            [31_750_000 + 396_875, -3_175_000, 609_600_000 + 396_875]
        )
    );
    assert_eq!(removed(&derived, RECEIVES) * 100, 225 * CUBIC_INCH);
}
