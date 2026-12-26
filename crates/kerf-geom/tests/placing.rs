// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Placing parts, from the outside: what the app and the renderer's callers
//! see of `kerf-geom`.
//!
//! Three things are checked here that no one module can check alone:
//!
//! - `kerf-core` folds quarter turns in front of free turns, by a rule its
//!   own tests can only check in whole numbers. Here the rule is checked
//!   with matrices, on turns drawn from a fixed seed.
//! - The SPEC's words for snapping, "end to face, face to face, flush edge
//!   to edge, and to centres", each as a part of a given size at a given
//!   placement, worked by hand.
//! - What a snap promises, on boxes drawn from a fixed seed: the faces it
//!   names are at the same nanometre afterwards, and the contact test sees
//!   the touch.
//!
//! The sizes are made up for the arithmetic: a leg 60 mm square and 700 mm
//! long, a rail and a board 90 mm by 30 mm, a strip 70 mm by 20 mm. None is
//! a size lumber is sold in, and none is meant to be.

#![allow(clippy::unwrap_used, clippy::expect_used)]

// The generator the kernel corpora are drawn with, written out in whole
// numbers so that no library can change what a seed gives.
#[allow(dead_code, reason = "this file uses the generator and not the hash")]
#[path = "spike/dice.rs"]
mod dice;

use dice::Dice;
use kerf_core::{Angle, Axis, Length, Orientation, PartId, PartSize, Placement, Point3, Square};
use kerf_geom::{
    AxisSnap, Contact, Extent, SnapKind, SnapTarget, Snapped, Which, contact, extent, overlaps,
    rigid_mm, snap_move,
};

const X: Axis = Axis::X;
const Y: Axis = Axis::Y;
const Z: Axis = Axis::Z;

/// The seed of everything drawn here: "KERF-M1A" in ASCII.
const SEED: u64 = 0x4B45_5246_2D4D_3141;

type Rows = [[f64; 3]; 3];

/// The rotation by `angle` about a world axis, written out for each axis as
/// it is in any textbook: about Z, +X goes to (cos, sin, 0) and +Y to
/// (-sin, cos, 0), and so round for X and Y.
fn plain_rotation(about: Axis, angle: Angle) -> Rows {
    let (s, c) = (f64::from(angle.microdegrees()) / 1e6)
        .to_radians()
        .sin_cos();
    match about {
        Axis::X => [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]],
        Axis::Y => [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]],
        Axis::Z => [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]],
    }
}

/// `second` times `first`: the matrix that does `first` and then `second`.
fn times(second: &Rows, first: &Rows) -> Rows {
    let mut product = [[0.0; 3]; 3];
    for row in 0..3 {
        for column in 0..3 {
            product[row][column] = (0..3)
                .map(|middle| second[row][middle] * first[middle][column])
                .sum();
        }
    }
    product
}

fn matrix(orientation: &Orientation) -> Rows {
    rigid_mm(&Placement {
        origin: Point3::default(),
        orientation: orientation.clone(),
    })
    .rotation
}

fn assert_close(found: &Rows, expected: &Rows, what: &str) {
    for row in 0..3 {
        for column in 0..3 {
            assert!(
                (found[row][column] - expected[row][column]).abs() <= 1e-12,
                "{what}: {found:?} is not {expected:?}"
            );
        }
    }
}

/// An angle to turn by: three times in ten a whole number of quarter turns,
/// three times in ten a round angle (so that two about one axis can add up
/// to a quarter turn, or to nothing), and otherwise any millionth of a
/// degree.
fn draw_angle(dice: &mut Dice) -> Angle {
    const QUARTERS: [i32; 4] = [90, -90, 180, 0];
    const ROUND: [i64; 10] = [
        30_000_000,
        -30_000_000,
        45_000_000,
        -45_000_000,
        60_000_000,
        120_000_000,
        135_000_000,
        -150_000_000,
        15_000_000,
        22_500_000,
    ];
    match dice.below(10) {
        0..=2 => Angle::from_degrees(dice.pick(&QUARTERS)),
        3..=5 => Angle::from_microdegrees(dice.pick(&ROUND)),
        _ => Angle::from_microdegrees(dice.between(-179_999_999, 180_000_000)),
    }
}

/// `orientation.turned(axis, angle)` must turn the part by that angle about
/// that world axis, whatever the orientation was. As matrices: the matrix
/// after is the plain rotation about the axis times the matrix before.
///
/// `kerf-core` does not simply add the turn to its list. A quarter turn is
/// moved in front of the free turns and into the square facing, with each
/// free turn it passes carried onto another axis, and two turns about one
/// axis are added. 500 sequences of 1 to 12 turns from a fixed seed, each
/// starting from one of the 24 facings, are checked turn by turn, and each
/// whole sequence against the product of its plain rotations, to 1e-12.
///
/// The counts at the end are not results: they show that the sequences did
/// what the test is for, often.
#[test]
fn a_turn_is_the_plain_rotation_times_the_matrix_before() {
    let mut dice = Dice::new(SEED);
    let facings = Square::all();
    // Quarter turns that had free turns to move in front of, free turns
    // added to a turn about the same axis, and such sums that came to a
    // whole number of quarters and folded away.
    let (mut moved_in_front, mut added, mut folded_away) = (0, 0, 0);
    for sequence in 0..500 {
        let mut orientation = Orientation::from_square(dice.pick(&facings));
        let mut product = matrix(&orientation);
        for step in 0..dice.between(1, 12) {
            let axis = dice.pick(&Axis::ALL);
            let angle = draw_angle(&mut dice);
            let before = matrix(&orientation);
            let turns_before = orientation.turns().len();
            let last_axis = orientation.turns().last().map(|turn| turn.axis);

            orientation = orientation.turned(axis, angle);

            let what = format!("sequence {sequence}, turn {step}: {angle:?} about {axis:?}");
            let rotation = plain_rotation(axis, angle);
            assert_close(&matrix(&orientation), &times(&rotation, &before), &what);
            product = times(&rotation, &product);
            assert_close(&matrix(&orientation), &product, &what);

            let quarters = angle.quarter_turns();
            if quarters.is_some_and(|count| count != 0) && turns_before > 0 {
                moved_in_front += 1;
            }
            if quarters.is_none() && last_axis == Some(axis) {
                added += 1;
                if orientation.turns().len() < turns_before {
                    folded_away += 1;
                }
            }
        }
        // Built again from its own parts, an orientation is the same one.
        assert_eq!(
            Orientation::new(orientation.square(), orientation.turns().to_vec()),
            orientation
        );
    }
    assert!(moved_in_front >= 200, "{moved_in_front}");
    assert!(added >= 200, "{added}");
    assert!(folded_away >= 5, "{folded_away}");
}

const MM: i64 = Length::NM_PER_MM;

fn mm(mm: i64) -> Length {
    Length::from_nm(mm * MM)
}

fn point_mm(x: i64, y: i64, z: i64) -> Point3 {
    Point3::new(mm(x), mm(y), mm(z))
}

fn box_mm(min: [i64; 3], max: [i64; 3]) -> Extent {
    Extent {
        min: point_mm(min[0], min[1], min[2]),
        max: point_mm(max[0], max[1], max[2]),
    }
}

fn size_mm(width: i64, thickness: i64, length: i64) -> PartSize {
    PartSize {
        width: mm(width),
        thickness: mm(thickness),
        length: mm(length),
    }
}

/// A made-up leg, 60 mm square and 700 mm long.
fn leg() -> PartSize {
    size_mm(60, 60, 700)
}

/// A made-up rail, 90 mm wide, 30 mm thick and 500 mm long.
fn rail() -> PartSize {
    size_mm(90, 30, 500)
}

/// A made-up board, 90 mm wide, 30 mm thick and 600 mm long.
fn board() -> PartSize {
    size_mm(90, 30, 600)
}

/// A made-up strip, 70 mm wide, 20 mm thick and 600 mm long.
fn strip() -> PartSize {
    size_mm(70, 20, 600)
}

/// A rail lying along the world's X: turned a quarter about Y, which carries
/// its grain (+Z) onto +X and its width (+X) onto -Z.
fn lying_along_x(origin: Point3) -> Placement {
    Placement {
        origin,
        orientation: Orientation::from_square(Square::IDENTITY.turned(Y, 1)),
    }
}

/// How near counts in these tests: 5 mm.
fn reach() -> Length {
    mm(5)
}

const LEG: PartId = PartId::new(1);
const BOARD: PartId = PartId::new(2);

fn snap(axis: Axis, kind: SnapKind, to: PartId, plane_mm: i64) -> AxisSnap {
    AxisSnap {
        axis,
        kind,
        target: SnapTarget::Part(to),
        plane: mm(plane_mm),
    }
}

/// The part's box once it has been moved by what the snap says to add to its
/// origin.
fn after(size: PartSize, placement: &Placement, snapped: &Snapped) -> Extent {
    extent(size, &placement.moved_by(snapped.by).unwrap()).unwrap()
}

/// **End to face.** The leg stands at the world's origin: from (-30, -30, 0)
/// to (30, 30, 700) mm. The rail lies along X with its bottom end towards
/// the leg and its origin at (32, 8, 400) mm. Lying, its own box (-45, -15,
/// 0) to (45, 15, 500) becomes X from 0 to 500, Y from -15 to 15 and Z from
/// -45 to 45, so in the world it runs from (32, -7, 355) to (532, 23, 445):
/// its end is 2 mm short of the leg's face at X = 30.
///
/// Along X: the end against the face is 30 - 32 = -2. The rest are -30 - 532
/// = -562, -30 - 32 = -62, 30 - 532 = -502 and (0 - 564) / 2 = -282. Along
/// Y (-7 to 23 against -30 to 30): 37, -53, -23, 7 and (0 - 16) / 2 = -8.
/// Along Z (355 to 445 against 0 to 700): 345, -445, -355, 255 and
/// (700 - 800) / 2 = -50. Only the -2 is within 5 mm.
///
/// After the move the rail's whole end, 30 mm by 90 mm, lies on the leg's
/// face: the shared rectangle is Y from -7 to 23 and Z from 355 to 445.
#[test]
fn a_part_snaps_end_to_face() {
    let leg_box = extent(leg(), &Placement::default()).unwrap();
    assert_eq!(leg_box, box_mm([-30, -30, 0], [30, 30, 700]));
    let placement = lying_along_x(point_mm(32, 8, 400));
    let rail_box = extent(rail(), &placement).unwrap();
    assert_eq!(rail_box, box_mm([32, -7, 355], [532, 23, 445]));

    let snapped = snap_move(rail_box, &[(LEG, leg_box)], reach(), false);
    assert_eq!(
        snapped,
        Snapped {
            by: point_mm(-2, 0, 0),
            snaps: vec![snap(X, SnapKind::Against, LEG, 30)],
        }
    );
    let moved = after(rail(), &placement, &snapped);
    assert_eq!(moved.min.x, leg_box.max.x);
    assert_eq!(
        contact(moved, leg_box),
        Some(Contact {
            axis: X,
            low: Which::Other,
            plane: mm(30),
            min: point_mm(30, -7, 355),
            max: point_mm(30, 23, 445),
        })
    );
    assert!(!overlaps(moved, leg_box));
}

/// **Face to face.** A board stands at the origin: from (-45, -15, 0) to
/// (45, 15, 600) mm. A second, of the same size, stands with its origin at
/// (60, 33, 150): from (15, 18, 150) to (105, 48, 750). Its back face is
/// 3 mm from the first board's front face at Y = 15.
///
/// Along Y: face against face is 15 - 18 = -3. The rest are -15 - 48 = -63,
/// -15 - 18 = -33, 15 - 48 = -33 and (0 - 66) / 2 = -33. Along X (15 to 105
/// against -45 to 45): 30, -150, -60, -60 and -60. Along Z (150 to 750
/// against 0 to 600): 450, -750, -150, -150 and -150. Only the -3 is within
/// 5 mm.
///
/// The two wide faces then meet in the plane Y = 15, over X from 15 to 45
/// and Z from 150 to 600.
#[test]
fn a_part_snaps_face_to_face() {
    let fixed = extent(board(), &Placement::default()).unwrap();
    let placement = Placement::at(point_mm(60, 33, 150));
    let moving = extent(board(), &placement).unwrap();
    assert_eq!(moving, box_mm([15, 18, 150], [105, 48, 750]));

    let snapped = snap_move(moving, &[(BOARD, fixed)], reach(), false);
    assert_eq!(
        snapped,
        Snapped {
            by: point_mm(0, -3, 0),
            snaps: vec![snap(Y, SnapKind::Against, BOARD, 15)],
        }
    );
    assert_eq!(
        contact(after(board(), &placement, &snapped), fixed),
        Some(Contact {
            axis: Y,
            low: Which::Other,
            plane: mm(15),
            min: point_mm(15, 15, 150),
            max: point_mm(45, 15, 600),
        })
    );
}

/// **Flush edge to edge.** The board stands at the origin, from (-45, -15,
/// 0) to (45, 15, 600) mm. The strip, 70 by 20 by 600, stands with its
/// origin at (8, 27, 4): from (8 - 35, 27 - 10, 4) = (-27, 17, 4) to
/// (43, 37, 604).
///
/// - Along Y: its back face against the board's front face is 15 - 17 = -2.
///   The rest are -15 - 37 = -52, -15 - 17 = -32, 15 - 37 = -22 and
///   (0 - 54) / 2 = -27.
/// - Along X: its right edge flush with the board's right edge is 45 - 43 =
///   2. The rest are 45 - -27 = 72, -45 - 43 = -88, -45 - -27 = -18 and
///   (0 - 16) / 2 = -8.
/// - Along Z: low end flush with low end is 0 - 4 = -4, high end flush with
///   high end is 600 - 604 = -4, and the centre is (600 - 608) / 2 = -4. A
///   three-way tie, the two parts being the same length: flush wins over
///   centre, and the low face is the one named. The rest are 596 and -604.
///
/// The strip ends from (-25, 15, 0) to (45, 35, 600): against the board's
/// face, its right edge level with the board's right edge at X = 45 and its
/// ends level with the board's ends.
#[test]
fn a_part_snaps_flush_edge_to_edge() {
    let fixed = extent(board(), &Placement::default()).unwrap();
    let placement = Placement::at(point_mm(8, 27, 4));
    let moving = extent(strip(), &placement).unwrap();
    assert_eq!(moving, box_mm([-27, 17, 4], [43, 37, 604]));

    let snapped = snap_move(moving, &[(BOARD, fixed)], reach(), false);
    assert_eq!(
        snapped,
        Snapped {
            by: point_mm(2, -2, -4),
            snaps: vec![
                snap(X, SnapKind::Flush, BOARD, 45),
                snap(Y, SnapKind::Against, BOARD, 15),
                snap(Z, SnapKind::Flush, BOARD, 0),
            ],
        }
    );
    let moved = after(strip(), &placement, &snapped);
    assert_eq!(moved, box_mm([-25, 15, 0], [45, 35, 600]));
    assert_eq!(moved.max.x, fixed.max.x);
    assert_eq!((moved.min.z, moved.max.z), (fixed.min.z, fixed.max.z));
    let touch = contact(moved, fixed).unwrap();
    assert_eq!((touch.axis, touch.plane), (Y, mm(15)));
}

/// **To centres.** The leg and the lying rail of the first test, with the
/// rail's origin at (32, 3, 400) mm: it runs from (32, -12, 355) to
/// (532, 18, 445).
///
/// Along X the end snaps against the leg's face as before, by -2. Along Y
/// (-12 to 18 against -30 to 30) the candidates are 30 - -12 = 42, -30 - 18
/// = -48, -30 - -12 = -18, 30 - 18 = 12 and, to the centre, (0 - 6) / 2 =
/// -3. The rail moves 3 mm, to run from -15 to 15: centred on the leg.
#[test]
fn a_part_snaps_to_a_centre() {
    let leg_box = extent(leg(), &Placement::default()).unwrap();
    let placement = lying_along_x(point_mm(32, 3, 400));
    let rail_box = extent(rail(), &placement).unwrap();
    assert_eq!(rail_box, box_mm([32, -12, 355], [532, 18, 445]));

    let snapped = snap_move(rail_box, &[(LEG, leg_box)], reach(), false);
    assert_eq!(
        snapped,
        Snapped {
            by: point_mm(-2, -3, 0),
            snaps: vec![
                snap(X, SnapKind::Against, LEG, 30),
                snap(Y, SnapKind::Centre, LEG, 0),
            ],
        }
    );
    let moved = after(rail(), &placement, &snapped);
    assert_eq!(moved, box_mm([30, -15, 355], [530, 15, 445]));
    assert_eq!(
        moved.min.y.nm() + moved.max.y.nm(),
        leg_box.min.y.nm() + leg_box.max.y.nm()
    );
}

/// A leg dropped 3 mm above the ground, with nothing near it, lands on the
/// plane Z = 0. Its origin, the centre of its bottom end, is then at Z = 0.
#[test]
fn a_part_snaps_down_onto_the_ground() {
    let placement = Placement::at(point_mm(500, 500, 3));
    let leg_box = extent(leg(), &placement).unwrap();
    let snapped = snap_move(leg_box, &[], reach(), true);
    assert_eq!(snapped.by, point_mm(0, 0, -3));
    assert_eq!(
        snapped.snaps,
        [AxisSnap {
            axis: Z,
            kind: SnapKind::Against,
            target: SnapTarget::Ground,
            plane: Length::ZERO,
        }]
    );
    assert_eq!(
        placement.moved_by(snapped.by).unwrap().origin,
        point_mm(500, 500, 0)
    );
}

/// A part at a free angle has no exact box, so there is nothing to hand to
/// `snap_move`: it does not snap, and nothing snaps to it.
#[test]
fn a_part_at_a_free_angle_has_no_box_to_snap() {
    let tilted = Placement {
        origin: Point3::default(),
        orientation: Orientation::default().turned(Z, Angle::from_degrees(30)),
    };
    assert_eq!(extent(board(), &tilted), None);
}

/// A box whose low faces are drawn between -150 and 150 nm, 1 to 300 nm long
/// along each axis. The low Z face is on either side of the ground about as
/// often, and within a reach of up to 40 nm of it about one time in seven.
fn draw_box(dice: &mut Dice) -> Extent {
    let mut found = Extent {
        min: Point3::default(),
        max: Point3::default(),
    };
    for axis in Axis::ALL {
        let low = dice.between(-150, 150);
        let high = low + dice.between(1, 300);
        found.min = found.min.with(axis, Length::from_nm(low));
        found.max = found.max.with(axis, Length::from_nm(high));
    }
    found
}

/// Twice the middle of a box along an axis: a whole number even where the
/// middle is not.
fn twice_middle(extent: Extent, axis: Axis) -> i64 {
    extent.min.along(axis).nm() + extent.max.along(axis).nm()
}

/// Whether what a snap says is true of the two boxes, to the nanometre.
/// Written from the meaning of each kind, not from how a snap is worked
/// out.
fn holds(snap: &AxisSnap, moved: Extent, other: Extent) -> bool {
    let axis = snap.axis;
    let faces = |extent: Extent| (extent.min.along(axis), extent.max.along(axis));
    let ((moved_low, moved_high), (other_low, other_high)) = (faces(moved), faces(other));
    let plane = snap.plane;
    match (snap.target, snap.kind) {
        (SnapTarget::Ground, kind) => {
            kind == SnapKind::Against
                && axis == Z
                && plane == Length::ZERO
                && moved_low == Length::ZERO
        }
        (SnapTarget::Part(_), SnapKind::Against) => {
            (moved_low == plane && other_high == plane)
                || (moved_high == plane && other_low == plane)
        }
        (SnapTarget::Part(_), SnapKind::Flush) => {
            (moved_low == plane && other_low == plane)
                || (moved_high == plane && other_high == plane)
        }
        (SnapTarget::Part(_), SnapKind::Centre) => {
            let (moved_twice, other_twice) = (twice_middle(moved, axis), twice_middle(other, axis));
            // The same middle, or half a nanometre apart with the odd-sized
            // box's the higher.
            let in_line = moved_twice == other_twice
                || (moved_twice % 2 != 0 && moved_twice == other_twice + 1)
                || (other_twice % 2 != 0 && other_twice == moved_twice + 1);
            in_line && plane.nm() == other_twice.div_euclid(2)
        }
    }
}

/// What a snap promises, on 3,000 pairs of boxes from a fixed seed, with a
/// reach from 0 to 40 nm and the ground on for half of them:
///
/// - no axis moves further than the reach, and one that did not snap does
///   not move;
/// - there is at most one snap for each axis, in the order X, Y, Z;
/// - after the move, what each snap says is true to the nanometre;
/// - a part snapped against another, where their faces share a rectangle,
///   is found touching there by the contact test;
/// - with the ground off, snapping again from where it ended moves nothing
///   and names the same snaps.
///
/// The counts at the end show that every kind of snap came up often.
#[test]
fn a_snap_is_exact_and_with_one_box_final() {
    let mut dice = Dice::new(SEED ^ 0x5EED);
    let other_part = PartId::new(7);
    let (mut against, mut flush, mut centre, mut on_ground, mut touching) = (0, 0, 0, 0, 0);
    for scene in 0..3000 {
        let (moving, other) = (draw_box(&mut dice), draw_box(&mut dice));
        let reach = Length::from_nm(dice.between(0, 40));
        let ground = dice.chance(1, 2);
        let others = [(other_part, other)];
        let snapped = snap_move(moving, &others, reach, ground);
        let what = format!("scene {scene}: {moving:?} to {other:?} within {reach:?}: {snapped:?}");

        let snapped_axes: Vec<Axis> = snapped.snaps.iter().map(|snap| snap.axis).collect();
        let in_order: Vec<Axis> = Axis::ALL
            .into_iter()
            .filter(|axis| snapped_axes.contains(axis))
            .collect();
        assert_eq!(snapped_axes, in_order, "{what}");
        for axis in Axis::ALL {
            let by = snapped.by.along(axis).nm();
            assert!(by.abs() <= reach.nm(), "{what}");
            assert!(by == 0 || snapped_axes.contains(&axis), "{what}");
        }

        let moved = moving.moved_by(snapped.by).unwrap();
        for snap in &snapped.snaps {
            assert!(holds(snap, moved, other), "{what}");
            match (snap.target, snap.kind) {
                (SnapTarget::Ground, _) => on_ground += 1,
                (_, SnapKind::Against) => against += 1,
                (_, SnapKind::Flush) => flush += 1,
                (_, SnapKind::Centre) => centre += 1,
            }
            if snap.target == SnapTarget::Part(other_part) && snap.kind == SnapKind::Against {
                let share = |across: Axis| {
                    moved.min.along(across).max(other.min.along(across))
                        < moved.max.along(across).min(other.max.along(across))
                };
                if share(snap.axis.next()) && share(snap.axis.next().next()) {
                    let touch = contact(moved, other).expect(&what);
                    assert_eq!((touch.axis, touch.plane), (snap.axis, snap.plane), "{what}");
                    assert!(!overlaps(moved, other), "{what}");
                    touching += 1;
                }
            }
        }

        if !ground {
            let again = snap_move(moved, &others, reach, ground);
            assert_eq!(again.by, Point3::default(), "{what}");
            assert_eq!(again.snaps, snapped.snaps, "{what}");
        }
    }
    for (kind, count) in [
        ("against", against),
        ("flush", flush),
        ("centre", centre),
        ("on the ground", on_ground),
        ("touching", touching),
    ] {
        assert!(count >= 100, "{kind}: only {count}");
    }
}
