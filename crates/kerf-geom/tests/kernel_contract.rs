// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What any kernel must do, on trees whose answer is known by hand.
//!
//! Every case runs on both kernels, and all but the last expect the same of
//! both. Nothing here has a flush face: a cut
//! that is open on a side reaches 1 mm past it. Flush and nearly flush faces
//! are the subject of `flush_probe.rs`.
//!
//! The boxes are in whole millimetres, so each expected volume is a few
//! multiplications written above its test.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use kerf_core::Axis;
use kerf_geom::{KernelError, MAX_DEPTH, Mesh, MeshReport, RigidMm, SolidMm, check_mesh};

use common::boolmesh::HAND_BACK_FAILED;
use common::watchdog::Watchdog;
use common::{HANG_AFTER, evaluate_watched, kernels, rotation_about};

/// The plan's rule for a right volume (section 6, spike A): within 1e-9 of
/// the stock volume.
const VOLUME_RULE: f64 = 1e-9;

fn cuboid(min: [f64; 3], max: [f64; 3]) -> SolidMm {
    SolidMm::Cuboid { min, max }
}

/// The stock of most cases: a 10 mm cube, 1,000 mm3.
fn cube() -> SolidMm {
    cuboid([0.0, 0.0, 0.0], [10.0, 10.0, 10.0])
}

const CUBE_MM3: f64 = 1000.0;

fn difference(from: SolidMm, cuts: Vec<SolidMm>) -> SolidMm {
    SolidMm::Difference(Box::new(from), cuts)
}

fn moved(solid: SolidMm, rigid: RigidMm) -> SolidMm {
    SolidMm::Moved(Box::new(solid), rigid)
}

/// A quarter turn about Z, which takes +X to +Y, then a shift. Every number
/// in it is exact.
const QUARTER_TURN: RigidMm = RigidMm {
    rotation: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
    translation: [100.0, 200.0, 300.0],
};

/// A turn of 37.123 degrees about the axis (1, 2, 3), which lies along no
/// edge, face or diagonal of a box, then a shift.
fn skew_turn() -> RigidMm {
    RigidMm {
        rotation: rotation_about([1.0, 2.0, 3.0], 37.123),
        translation: [-40.0, 55.5, 12.25],
    }
}

/// Evaluates `solid` on each kernel and hands each mesh to `check`.
fn on_each_kernel(what: &str, solid: &SolidMm, check: impl Fn(&str, Result<Mesh, KernelError>)) {
    let mut watchdog = Watchdog::start(HANG_AFTER);
    for kernel in kernels() {
        let label = format!("{} on {what}", kernel.name());
        check(
            &label,
            evaluate_watched(&mut watchdog, kernel.as_ref(), what, solid),
        );
    }
}

/// On both kernels: a sound mesh of `bodies` pieces holding `volume_mm3`,
/// to within the plan's rule on a stock of `stock_mm3`.
fn expect_solid(what: &str, solid: &SolidMm, stock_mm3: f64, bodies: usize, volume_mm3: f64) {
    on_each_kernel(what, solid, |label, result| {
        let mesh = result.unwrap_or_else(|error| panic!("{label}: {error}"));
        let report = check_mesh(&mesh);
        assert!(report.is_valid(), "{label}: {report:?}");
        assert_eq!(report.bodies, bodies, "{label}: {report:?}");
        assert!(
            (report.volume_mm3 - volume_mm3).abs() <= VOLUME_RULE * stock_mm3,
            "{label}: volume {} and not {volume_mm3}",
            report.volume_mm3
        );
    });
}

/// On both kernels: nothing left, as a value and not as an error.
fn expect_empty(what: &str, solid: &SolidMm) {
    on_each_kernel(what, solid, |label, result| {
        let mesh = result.unwrap_or_else(|error| panic!("{label}: {error}"));
        assert!(
            mesh.is_empty(),
            "{label}: {} triangles",
            mesh.triangles.len()
        );
        assert!(mesh.positions.is_empty(), "{label}");
        assert_eq!(
            check_mesh(&mesh),
            MeshReport {
                closed: true,
                consistently_oriented: true,
                finite: true,
                volume_mm3: 0.0,
                bodies: 0,
                zero_area_triangles: 0,
            },
            "{label}"
        );
    });
}

/// On both kernels: refused as a tree with no meaning, for the reason `why`.
fn expect_refused(what: &str, solid: &SolidMm, why: &str) {
    on_each_kernel(what, solid, |label, result| {
        assert_eq!(
            result,
            Err(KernelError::InvalidTree(why.to_owned())),
            "{label}"
        );
    });
}

/// The corners of a mesh in a fixed order, as bits, so that two sets of
/// corners can be compared exactly.
fn sorted_bits(positions: &[[f64; 3]]) -> Vec<[u64; 3]> {
    let mut bits: Vec<[u64; 3]> = positions
        .iter()
        .map(|position| position.map(f64::to_bits))
        .collect();
    bits.sort_unstable();
    bits
}

/// The eight corners of a box.
fn corners(min: [f64; 3], max: [f64; 3]) -> Vec<[f64; 3]> {
    (0..8)
        .map(|corner| {
            [
                if corner & 1 == 0 { min[0] } else { max[0] },
                if corner & 2 == 0 { min[1] } else { max[1] },
                if corner & 4 == 0 { min[2] } else { max[2] },
            ]
        })
        .collect()
}

/// 10 x 20 x 30 mm = 6,000 mm3.
#[test]
fn a_single_box() {
    expect_solid(
        "a single box",
        &cuboid([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]),
        6000.0,
        1,
        6000.0,
    );
}

/// A box with sizes that no float holds exactly comes back with exactly the
/// eight corners it went in with: a kernel must not round, weld or nudge a
/// shape it was only asked to hand back.
#[test]
fn a_single_box_keeps_its_corners() {
    let (min, max) = ([-44.45, -19.05, 0.0], [44.45, 19.05, 609.6]);
    on_each_kernel(
        "a box of awkward sizes",
        &cuboid(min, max),
        |label, result| {
            let mesh = result.unwrap();
            assert_eq!(
                sorted_bits(&mesh.positions),
                sorted_bits(&corners(min, max)),
                "{label}"
            );
            assert_eq!(mesh.triangles.len(), 12, "{label}");
        },
    );
}

/// A right triangle with legs 3 and 4 has area 6. Pushed from -2 to 8 along
/// X, 10 mm: 60 mm3.
#[test]
fn a_prism() {
    let wedge = SolidMm::Prism {
        axis: Axis::X,
        outline: vec![[0.0, 0.0], [3.0, 0.0], [0.0, 4.0]],
        from: -2.0,
        to: 8.0,
    };
    expect_solid("a prism", &wedge, 60.0, 1, 60.0);
}

/// The box from (0, 0, 0) to (10, 20, 30), turned a quarter about Z and
/// shifted by (100, 200, 300). The turn takes (x, y, z) to (-y, x, z), so
/// the box ends up from (100 - 20, 200 + 0, 300 + 0) = (80, 200, 300) to
/// (100 - 0, 200 + 10, 300 + 30) = (100, 210, 330). Every step is exact.
#[test]
fn a_moved_box_is_where_the_move_puts_it() {
    let solid = moved(cuboid([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]), QUARTER_TURN);
    expect_solid("a box after a quarter turn", &solid, 6000.0, 1, 6000.0);
    on_each_kernel("a box after a quarter turn", &solid, |label, result| {
        assert_eq!(
            sorted_bits(&result.unwrap().positions),
            sorted_bits(&corners([80.0, 200.0, 300.0], [100.0, 210.0, 330.0])),
            "{label}"
        );
    });
}

/// The same box after a turn that is not exact. A rigid move keeps the
/// volume, 6,000 mm3, and every corner lands where [`RigidMm::apply`] puts
/// it. A library that does the multiplication itself may round the last
/// bit the other way, so the corners are compared to within 1e-12 mm: a
/// hundred steps of a float at this size, and a millionth of a nanometre.
#[test]
fn a_box_moved_by_a_free_turn_keeps_its_shape() {
    let (min, max) = ([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]);
    let turn = skew_turn();
    let solid = moved(cuboid(min, max), turn);
    expect_solid("a box after a free turn", &solid, 6000.0, 1, 6000.0);

    let mut wanted: Vec<[f64; 3]> = corners(min, max)
        .into_iter()
        .map(|corner| turn.apply(corner))
        .collect();
    wanted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    on_each_kernel("a box after a free turn", &solid, |label, result| {
        let mut found = result.unwrap().positions;
        found.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(found.len(), 8, "{label}");
        for (found, wanted) in found.iter().zip(&wanted) {
            for axis in 0..3 {
                assert!(
                    (found[axis] - wanted[axis]).abs() <= 1e-12,
                    "{label}: {found:?} and not {wanted:?}"
                );
            }
        }
    });
}

#[test]
fn an_empty_union_is_an_empty_mesh() {
    expect_empty("a union of nothing", &SolidMm::Union(vec![]));
    // Nothing, moved, is still nothing.
    expect_empty(
        "a union of nothing, moved",
        &moved(SolidMm::Union(vec![]), skew_turn()),
    );
    // And nothing can be cut from, cut away and added.
    expect_empty(
        "nothing with a cube cut from it",
        &difference(SolidMm::Union(vec![]), vec![cube()]),
    );
    expect_solid(
        "a cube with nothing cut from it",
        &difference(cube(), vec![SolidMm::Union(vec![])]),
        CUBE_MM3,
        1,
        CUBE_MM3,
    );
    expect_solid(
        "a union of nothing and a cube",
        &SolidMm::Union(vec![SolidMm::Union(vec![]), cube()]),
        CUBE_MM3,
        1,
        CUBE_MM3,
    );
    expect_empty(
        "what a cube and nothing share",
        &SolidMm::Intersection(vec![cube(), SolidMm::Union(vec![])]),
    );
}

/// The cube with a box cut from it that reaches 1 mm past it on every side:
/// nothing is left.
#[test]
fn a_cut_that_removes_everything_leaves_an_empty_mesh() {
    let all = cuboid([-1.0, -1.0, -1.0], [11.0, 11.0, 11.0]);
    expect_empty("a cube cut away", &difference(cube(), vec![all]));
}

#[test]
fn a_tree_with_no_meaning_is_an_error_and_not_a_panic() {
    expect_refused(
        "an intersection of nothing",
        &SolidMm::Intersection(vec![]),
        "it has an intersection of nothing",
    );
    expect_refused(
        "a corner that is not a number",
        &difference(cube(), vec![cuboid([2.0, 2.0, 2.0], [8.0, f64::NAN, 8.0])]),
        "a box has a corner that is not a finite number",
    );
    expect_refused(
        "an infinite shift",
        &moved(
            cube(),
            RigidMm {
                translation: [0.0, f64::INFINITY, 0.0],
                ..RigidMm::IDENTITY
            },
        ),
        "a move has a number that is not a finite number",
    );
    expect_refused(
        "a mirror image",
        &moved(
            cube(),
            RigidMm {
                rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]],
                translation: [0.0; 3],
            },
        ),
        "a move is not a rotation and a shift",
    );
}

/// The cube and a 10 x 6 x 6 bar from x = 5 to 15 that pokes out of one
/// face: 1,000 + 10 x 6 x 6 = 1,360, less the 5 x 6 x 6 = 180 they share,
/// is 1,180 mm3 in one piece.
#[test]
fn a_union_of_two_boxes_that_overlap() {
    let bar = cuboid([5.0, 2.0, 2.0], [15.0, 8.0, 8.0]);
    expect_solid(
        "a cube and a bar through one face",
        &SolidMm::Union(vec![cube(), bar]),
        CUBE_MM3,
        1,
        1180.0,
    );
}

/// The cube and a second one 10 mm away: 2 x 1,000 mm3 in two pieces.
#[test]
fn a_union_of_two_boxes_apart() {
    let other = cuboid([20.0, 0.0, 0.0], [30.0, 10.0, 10.0]);
    expect_solid(
        "two cubes apart",
        &SolidMm::Union(vec![cube(), other]),
        CUBE_MM3,
        2,
        2000.0,
    );
}

/// A slot 6 wide and 5 deep across the top of the cube, through from side
/// to side: 6 x 10 x 5 = 300 removed, 700 mm3 left.
fn slot() -> SolidMm {
    cuboid([2.0, -1.0, 5.0], [8.0, 11.0, 11.0])
}

#[test]
fn a_through_slot() {
    expect_solid(
        "a cube with a slot",
        &difference(cube(), vec![slot()]),
        CUBE_MM3,
        1,
        700.0,
    );
}

/// A cut 2 wide right through the cube from top to bottom and side to side:
/// 2 x 10 x 10 = 200 removed, 800 mm3 left in two pieces.
#[test]
fn a_cut_that_splits_the_stock() {
    let kerf = cuboid([4.0, -1.0, -1.0], [6.0, 11.0, 11.0]);
    expect_solid(
        "a cube sawn in two",
        &difference(cube(), vec![kerf]),
        CUBE_MM3,
        2,
        800.0,
    );
}

/// A 2 mm cube removed from the middle of the cube, touching no face:
/// 1,000 - 8 = 992 mm3. The part is one piece, but its surface is two
/// closed shells, the outside and the wall of the hole, and
/// `MeshReport::bodies` counts shells.
#[test]
fn a_closed_hole_is_a_second_shell() {
    let hole = cuboid([4.0, 4.0, 4.0], [6.0, 6.0, 6.0]);
    expect_solid(
        "a cube with a closed hole",
        &difference(cube(), vec![hole]),
        CUBE_MM3,
        2,
        992.0,
    );
}

/// Two slots, each 2 wide and 5 deep: 2 x (2 x 10 x 5) = 200 removed,
/// 800 mm3 left.
#[test]
fn two_cuts_apart() {
    let first = cuboid([2.0, -1.0, 5.0], [4.0, 11.0, 11.0]);
    let second = cuboid([6.0, -1.0, 5.0], [8.0, 11.0, 11.0]);
    expect_solid(
        "a cube with two slots",
        &difference(cube(), vec![first, second]),
        CUBE_MM3,
        1,
        800.0,
    );
}

/// Two slots that overlap. Seen from the side, the first is 4 wide (x from
/// 2 to 6) and 5 deep, 20 mm2; the second is 4 wide (x from 4 to 8) and 3
/// deep, 12 mm2; they share 2 wide by 3 deep, 6 mm2. Together 26 mm2, times
/// the 10 mm they run: 260 removed, 740 mm3 left. The same whether both
/// are cut at once or one after the other.
#[test]
fn two_cuts_that_overlap() {
    let first = || cuboid([2.0, -1.0, 5.0], [6.0, 11.0, 11.0]);
    let second = || cuboid([4.0, -1.0, 7.0], [8.0, 11.0, 11.0]);
    expect_solid(
        "a cube with two overlapping slots cut at once",
        &difference(cube(), vec![first(), second()]),
        CUBE_MM3,
        1,
        740.0,
    );
    expect_solid(
        "a cube with two overlapping slots cut in turn",
        &difference(difference(cube(), vec![first()]), vec![second()]),
        CUBE_MM3,
        1,
        740.0,
    );
}

/// One corner of the cube sawn off at 45 degrees by a prism along Z. The
/// prism's outline is the triangle (11, 11), (3, 11), (11, 3), whose long
/// side is the line x + y = 14. Inside the cube that leaves the triangle
/// (10, 4), (10, 10), (4, 10) with legs of 6: area 18, times 10 high, 180
/// removed and 820 mm3 left.
#[test]
fn a_prism_cut() {
    let miter = SolidMm::Prism {
        axis: Axis::Z,
        outline: vec![[11.0, 11.0], [3.0, 11.0], [11.0, 3.0]],
        from: -1.0,
        to: 11.0,
    };
    expect_solid(
        "a cube with a corner sawn off",
        &difference(cube(), vec![miter]),
        CUBE_MM3,
        1,
        820.0,
    );
}

/// The cube and the bar from x = 5 to 15 share x from 5 to 10, 6 by 6:
/// 5 x 6 x 6 = 180 mm3. A third box from (0, 0, 0) to (7, 5, 10) narrows
/// that to x from 5 to 7, y from 2 to 5, z from 2 to 8: 2 x 3 x 6 = 36 mm3.
#[test]
fn an_intersection() {
    let bar = || cuboid([5.0, 2.0, 2.0], [15.0, 8.0, 8.0]);
    expect_solid(
        "what a cube and a bar share",
        &SolidMm::Intersection(vec![cube(), bar()]),
        CUBE_MM3,
        1,
        180.0,
    );
    let third = cuboid([0.0, 0.0, 0.0], [7.0, 5.0, 10.0]);
    expect_solid(
        "what three boxes share",
        &SolidMm::Intersection(vec![cube(), bar(), third]),
        CUBE_MM3,
        1,
        36.0,
    );
    expect_solid(
        "what one box shares with itself",
        &SolidMm::Intersection(vec![cube()]),
        CUBE_MM3,
        1,
        CUBE_MM3,
    );
}

#[test]
fn an_intersection_of_boxes_apart_is_empty() {
    let other = cuboid([20.0, 0.0, 0.0], [30.0, 10.0, 10.0]);
    expect_empty(
        "what two cubes apart share",
        &SolidMm::Intersection(vec![cube(), other]),
    );
}

/// The slotted cube, 700 mm3, in three arrangements with a move. A rigid
/// move changes no volume.
#[test]
fn a_move_can_be_anywhere_in_a_tree() {
    let turn = skew_turn();
    // Cut in the part's own frame, then placed: how a part is evaluated.
    expect_solid(
        "a slotted cube, then moved",
        &moved(difference(cube(), vec![slot()]), turn),
        CUBE_MM3,
        1,
        700.0,
    );
    // Stock and cutter placed first, then cut.
    expect_solid(
        "a moved cube with a moved slot",
        &difference(moved(cube(), turn), vec![moved(slot(), turn)]),
        CUBE_MM3,
        1,
        700.0,
    );
    // A moved result used again: joined to a second cube that is 300 mm
    // away, so two pieces and 700 + 1,000 mm3.
    let far = cuboid([300.0, 0.0, 0.0], [310.0, 10.0, 10.0]);
    expect_solid(
        "a slotted cube, moved, with another cube",
        &SolidMm::Union(vec![moved(difference(cube(), vec![slot()]), turn), far]),
        CUBE_MM3,
        2,
        1700.0,
    );
}

/// The helper that builds the free turn, on two answers known by hand: a
/// quarter turn about Z takes +X to +Y and +Y to -X, and any turn leaves
/// its own axis where it was. Sines and cosines are rounded, so each number
/// is right to within a few steps of a float near one, 2.2e-16 each.
#[test]
fn the_free_turn_is_the_turn_it_says() {
    let close = |found: [f64; 3], wanted: [f64; 3]| {
        (0..3).all(|axis| (found[axis] - wanted[axis]).abs() <= 1e-15)
    };
    let quarter = RigidMm {
        rotation: rotation_about([0.0, 0.0, 5.0], 90.0),
        translation: [0.0; 3],
    };
    assert!(close(quarter.apply([1.0, 0.0, 0.0]), [0.0, 1.0, 0.0]));
    assert!(close(quarter.apply([0.0, 1.0, 0.0]), [-1.0, 0.0, 0.0]));
    assert!(close(quarter.apply([0.0, 0.0, 1.0]), [0.0, 0.0, 1.0]));

    let skew = RigidMm {
        rotation: skew_turn().rotation,
        translation: [0.0; 3],
    };
    assert!(close(skew.apply([1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]));
    // It is a turn and not the identity: a point off the axis moves.
    assert!(!close(skew.apply([1.0, 0.0, 0.0]), [1.0, 0.0, 0.0]));
}

/// The one case here on which the two kernels are expected to differ, and
/// it is the test adapter's doing, not a boolean's.
///
/// The cube with two opposite quarters cut away, each cut reaching 1 mm past
/// every face it comes out of: 1,000 - 5 x 5 x 10 - 5 x 5 x 10 = 500 mm3 in
/// two posts of 5 x 5 x 10 that touch only along the edge x = 5, y = 5. Two
/// pieces of wood that touch only along an edge are two shells.
///
/// Moved and left at that, both kernels give the 500 mm3 in 2 shells. Moved
/// and then joined with a 10 mm cube that stands apart, 1,000 mm3, the
/// answer is 500 + 1,000 = 1,500 mm3 in 3 shells:
///
/// - Manifold gives that.
/// - boolmesh has no move, so its adapter takes the two posts out as a
///   mesh, moves the corners, and hands the mesh back for the union. The
///   library joins corners with the same coordinates, the shared edge then
///   has four faces, and the library refuses the mesh. The adapter reports
///   that as a hand-back that failed, with the library's words after it. It
///   is the same with a move that moves nothing.
#[test]
fn a_moved_result_with_two_shells_on_one_edge_feeds_another_operation() {
    let posts = difference(
        cube(),
        vec![
            cuboid([-1.0, -1.0, -1.0], [5.0, 5.0, 11.0]),
            cuboid([5.0, 5.0, -1.0], [11.0, 11.0, 11.0]),
        ],
    );
    let shift = RigidMm {
        rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        translation: [100.0, 0.0, 0.0],
    };
    let nowhere = RigidMm {
        translation: [0.0; 3],
        ..shift
    };
    let apart = cuboid([300.0, 0.0, 0.0], [310.0, 10.0, 10.0]);

    expect_solid("two posts on one edge", &posts, CUBE_MM3, 2, 500.0);
    for (name, rigid) in [("shifted", shift), ("moved nowhere", nowhere)] {
        expect_solid(
            &format!("two posts on one edge, {name}"),
            &moved(posts.clone(), rigid),
            CUBE_MM3,
            2,
            500.0,
        );

        let joined = SolidMm::Union(vec![moved(posts.clone(), rigid), apart.clone()]);
        let what = format!("two posts on one edge, {name}, then joined with a cube apart");
        on_each_kernel(&what, &joined, |label, result| {
            if label.starts_with("manifold") {
                let mesh = result.unwrap_or_else(|error| panic!("{label}: {error}"));
                let report = check_mesh(&mesh);
                assert!(report.is_valid(), "{label}: {report:?}");
                assert_eq!(report.bodies, 3, "{label}: {report:?}");
                assert!(
                    (report.volume_mm3 - 1500.0).abs() <= VOLUME_RULE * 2.0 * CUBE_MM3,
                    "{label}: volume {}",
                    report.volume_mm3
                );
            } else {
                assert!(label.starts_with("boolmesh"), "{label}");
                match result {
                    Err(KernelError::Library { kernel, message }) => {
                        assert_eq!(kernel, "boolmesh", "{label}");
                        assert!(
                            message.starts_with(HAND_BACK_FAILED)
                                && message.len() > HAND_BACK_FAILED.len() + 2,
                            "{label}: {message}"
                        );
                    }
                    other => panic!(
                        "{label}: a hand-back that failed was expected, not {:?}",
                        other.map(|mesh| check_mesh(&mesh))
                    ),
                }
            }
        });
    }
}

/// The cube grown by `by` millimetres on every side: it holds the smaller
/// ones with 1 mm to spare all round, so no two faces are flush.
fn grown(by: usize) -> SolidMm {
    let by = by as f64;
    cuboid([-by; 3], [10.0 + by; 3])
}

/// A tree exactly `levels` deep, nested through `wrap`: level 1 is the cube
/// grown by 1 mm, and each level after it wraps the one before together
/// with the cube grown by 1 mm more.
fn nested(levels: usize, wrap: impl Fn(SolidMm, SolidMm) -> SolidMm) -> SolidMm {
    (2..=levels).fold(grown(1), |inner, level| wrap(grown(level), inner))
}

/// The deepest tree that is allowed is evaluated, on each kernel, in a debug
/// build, on the stack of a default test thread. Adapters walk a tree by
/// recursion and a stack that runs out ends the process, so this test is
/// what says the limit is low enough. One level more is the typed error.
///
/// The hand numbers are for a limit of 128, where the largest cube has sides
/// of 10 + 2 x 128 = 266 mm:
///
/// - **Through a union member.** Each level joins a larger cube to what is
///   inside it, so the answer is the largest: 266 x 266 = 70,756, and
///   70,756 x 266 = 18,821,096 mm3, in one shell.
/// - **Through an intersection member.** What is in all of them is the
///   smallest, the cube grown by 1 mm: 12 x 12 x 12 = 1,728 mm3.
/// - **Through a cut list.** Each level is a cube with the level before cut
///   out of it, so the wood alternates: cube 128 less cube 127, cube 126
///   less cube 125, and so on down to cube 2 less cube 1. That is 64 hollow
///   boxes one inside the other, each with an outer and an inner wall: 128
///   shells. The pair with sides `b + 2` and `b` holds
///   `(b + 2)^3 - b^3 = 6 b^2 + 12 b + 8`, and `b = 8 + 4 j` for `j` from 1
///   to 64, which is `96 j^2 + 432 j + 488`. The sum of `j` is 64 x 65 / 2 =
///   2,080 and of `j^2` is 64 x 65 x 129 / 6 = 89,440, so the volume is
///   96 x 89,440 + 432 x 2,080 + 488 x 64 = 8,586,240 + 898,560 + 31,232 =
///   9,516,032 mm3.
#[test]
fn the_deepest_tree_allowed_is_evaluated_on_a_default_thread() {
    assert_eq!(MAX_DEPTH, 128, "the hand numbers below are for 128 levels");
    let largest_mm3 = 18_821_096.0;
    let union = |outer, inner| SolidMm::Union(vec![outer, inner]);
    let intersection = |outer, inner| SolidMm::Intersection(vec![outer, inner]);
    let cut = |outer, inner| difference(outer, vec![inner]);

    expect_solid(
        "128 levels through a union member",
        &nested(MAX_DEPTH, union),
        largest_mm3,
        1,
        largest_mm3,
    );
    expect_solid(
        "128 levels through an intersection member",
        &nested(MAX_DEPTH, intersection),
        largest_mm3,
        1,
        1728.0,
    );
    expect_solid(
        "128 levels through a cut list",
        &nested(MAX_DEPTH, cut),
        largest_mm3,
        128,
        9_516_032.0,
    );

    let why = "it is nested more than 128 levels deep";
    expect_refused(
        "129 levels through a union member",
        &nested(MAX_DEPTH + 1, union),
        why,
    );
    expect_refused(
        "129 levels through an intersection member",
        &nested(MAX_DEPTH + 1, intersection),
        why,
    );
    expect_refused(
        "129 levels through a cut list",
        &nested(MAX_DEPTH + 1, cut),
        why,
    );
}
