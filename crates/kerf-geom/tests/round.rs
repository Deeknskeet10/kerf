// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The round and its slice (`docs/adr/0022-round-and-slanted-cuts.md`):
//! the corners worked by hand, the area held to the regular outline's, the
//! eight symmetries, convex from 1/32 in to 6 in, and a peg in its hole
//! through both kernels.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use kerf_core::{Axis, Length, Point3};
use kerf_geom::{
    Cuboid, Kernel, ROUND_CORNERS, Slice, Solid, check_mesh, check_tree, lens, lens_area,
    lens_outline, round, round_area, round_outline, round_slice, slice_area, slice_outline,
};

use common::kernels;

const NM_PER_64TH: i64 = 396_875;

fn nm(value: i64) -> Length {
    Length::from_nm(value)
}

fn corners(list: &[[i64; 2]]) -> Vec<[Length; 2]> {
    list.iter().map(|[x, y]| [nm(*x), nm(*y)]).collect()
}

/// A round of 1,000 nm. Each coordinate of the first eighth is 1,000 times
/// cos or sin of k x 11.25 degrees, to the nearest nanometre:
///
/// | k | cos       | sin       | corner     |
/// |---|-----------|-----------|------------|
/// | 0 | 1         | 0         | (1000, 0)  |
/// | 1 | 0.980785  | 0.195090  | (981, 195) |
/// | 2 | 0.923880  | 0.382683  | (924, 383) |
/// | 3 | 0.831470  | 0.555570  | (831, 556) |
/// | 4 | 0.707107  | 0.707107  | (707, 707) |
///
/// The second eighth is the first with its coordinates swapped, read back
/// from 45 degrees; the next quarter is the first turned a quarter turn,
/// (x, y) to (-y, x). The centre is added to each.
#[test]
fn the_corners_of_a_small_round_are_those_worked_by_hand() {
    let first_quarter = [
        [1000, 0],
        [981, 195],
        [924, 383],
        [831, 556],
        [707, 707],
        [556, 831],
        [383, 924],
        [195, 981],
    ];
    let outline = round_outline([nm(0), nm(0)], nm(1000));
    assert_eq!(outline.len(), ROUND_CORNERS);
    assert_eq!(outline[..8], corners(&first_quarter)[..]);
    let second_quarter: Vec<[i64; 2]> = first_quarter.iter().map(|[x, y]| [-y, *x]).collect();
    assert_eq!(outline[8..16], corners(&second_quarter)[..]);
    assert_eq!(outline[16], [nm(-1000), nm(0)]);
    assert_eq!(outline[24], [nm(0), nm(-1000)]);
    assert_eq!(outline[31], [nm(981), nm(-195)]);

    // About a centre at (5, -7) every corner is moved by it.
    let moved = round_outline([nm(5), nm(-7)], nm(1000));
    for (here, there) in outline.iter().zip(&moved) {
        assert_eq!(
            [here[0].nm() + 5, here[1].nm() - 7],
            [there[0].nm(), there[1].nm()]
        );
    }
}

/// The same round's area. Taken about the centre, twice the area is the
/// sum over the sides of x0 y1 - x1 y0. The four sides of the first eighth
/// give
///
/// - (1000, 0) to (981, 195): 1000 x 195 - 981 x 0 = 195,000
/// - (981, 195) to (924, 383): 375,723 - 180,180 = 195,543
/// - (924, 383) to (831, 556): 513,744 - 318,273 = 195,471
/// - (831, 556) to (707, 707): 707 x (831 - 556) = 194,425
///
/// 780,439 in all, and each of the eight eighths gives the same, so twice
/// the area is 6,243,512 and the area 3,121,756 nm2. The regular outline's
/// is 16 x 1000^2 x sin(pi/16) = 3,121,445.2 nm2: 311 nm2 apart, within
/// the outline's length (about 6,270 nm) times one nanometre.
#[test]
fn the_area_of_a_small_round_is_that_worked_by_hand() {
    assert_eq!(round_area(nm(1000)), 3_121_756);
    let regular = 16.0 * 1.0e6 * (std::f64::consts::PI / 16.0).sin();
    assert!((3_121_756.0 - regular).abs() < 6_270.0);
}

fn perimeter_nm(outline: &[[Length; 2]]) -> f64 {
    let count = outline.len();
    (0..count)
        .map(|index| {
            let (one, two) = (outline[index], outline[(index + 1) % count]);
            let dx = (two[0].nm() - one[0].nm()) as f64;
            let dy = (two[1].nm() - one[1].nm()) as f64;
            dx.hypot(dy)
        })
        .sum()
}

/// The radii the tests sweep: every 1/64 in from 1/32 in to 6 in, and a
/// few that are odd numbers of nanometres.
fn radii() -> Vec<Length> {
    let mut found: Vec<Length> = (2..=384).map(|count| nm(count * NM_PER_64TH)).collect();
    found.extend(
        [793_751, 1_000_003, 4_762_499, 12_345_679, 152_399_999]
            .into_iter()
            .map(nm),
    );
    found
}

/// Over every radius swept: the area is within the outline's length times
/// one nanometre of 16 r^2 sin(pi/16), the round is a convex prism by
/// `Prism::new` and by `check_tree`, and its outline is the same outline
/// under the eight symmetries of a square about its centre.
#[test]
fn every_round_is_convex_symmetric_and_of_the_area_of_the_regular_outline() {
    let centre = [nm(1_234_567), nm(-7_654_321)];
    for radius in radii() {
        let outline = round_outline(centre, radius);
        let r = radius.nm() as f64;
        let regular = 16.0 * r * r * (std::f64::consts::PI / 16.0).sin();
        let area = round_area(radius) as f64;
        assert!(
            (area - regular).abs() <= perimeter_nm(&outline),
            "{radius:?}: {area} against {regular}"
        );

        let solid = round(Axis::Z, centre, radius, nm(0), nm(25_400_000)).unwrap();
        check_tree(&solid.to_mm()).unwrap();
        // Across its corners on the axes the round is its diameter.
        let bounds = solid.bounds().unwrap();
        assert_eq!(bounds.max.x.nm() - bounds.min.x.nm(), 2 * radius.nm());
        assert_eq!(bounds.max.y.nm() - bounds.min.y.nm(), 2 * radius.nm());

        let offsets: Vec<[i64; 2]> = outline
            .iter()
            .map(|[x, y]| [x.nm() - centre[0].nm(), y.nm() - centre[1].nm()])
            .collect();
        let mut sorted = offsets.clone();
        sorted.sort_unstable();
        let maps: [fn([i64; 2]) -> [i64; 2]; 8] = [
            |[x, y]| [x, y],
            |[x, y]| [-y, x],
            |[x, y]| [-x, -y],
            |[x, y]| [y, -x],
            |[x, y]| [-x, y],
            |[x, y]| [x, -y],
            |[x, y]| [y, x],
            |[x, y]| [-y, -x],
        ];
        for map in maps {
            let mut image: Vec<[i64; 2]> = offsets.iter().map(|corner| map(*corner)).collect();
            image.sort_unstable();
            assert_eq!(image, sorted, "{radius:?}");
        }
    }
}

/// A slice of the 1,000 nm round beyond a line 500 nm from its centre,
/// square to the first axis, on its positive side. The corners with x at
/// least 500 are kept: (1000, 0) to (556, 831) going round, and their
/// mirror images below. The side from (556, 831) to (383, 924) crosses
/// the line at y = 831 + (500 - 556) x (924 - 831) / (383 - 556) = 831 +
/// 5,208 / 173 = 861.10, so at (500, 861), and the side below at
/// (500, -861).
///
/// Twice its area about the centre: the six sides above the axis give
/// 195,000 + 195,543 + 195,471 + 194,425 + 194,425 (the side from 45
/// degrees, the mirror of the one before) + (556 x 861 - 500 x 831 =
/// 63,216), 1,038,080, and the six below as much; the cut side, from
/// (500, 861) to (500, -861), gives 500 x -861 - 500 x 861 = -861,000. So
/// 2,076,160 - 861,000 = 1,215,160, and the area is 607,580 nm2. The
/// circle's segment is r^2 acos(1/2) - 500 x sqrt(1000^2 - 500^2) =
/// 614,184.9 nm2; the outline cuts a little off it, as for the round.
#[test]
fn a_slice_of_a_small_round_is_that_worked_by_hand() {
    let slice = Slice {
        across: 0,
        positive: true,
        beyond: nm(500),
    };
    let outline = slice_outline([nm(0), nm(0)], nm(1000), slice);
    assert_eq!(
        outline,
        corners(&[
            [1000, 0],
            [981, 195],
            [924, 383],
            [831, 556],
            [707, 707],
            [556, 831],
            [500, 861],
            [500, -861],
            [556, -831],
            [707, -707],
            [831, -556],
            [924, -383],
            [981, -195],
        ])
    );
    assert_eq!(slice_area(nm(1000), slice), 607_580);
    // The same slice towards the other end of the other axis is the same
    // outline turned three quarters: y at most -500.
    let turned = Slice {
        across: 1,
        positive: false,
        beyond: nm(500),
    };
    let mut expected: Vec<[Length; 2]> = outline.iter().map(|[x, y]| [*y, nm(-x.nm())]).collect();
    let mut got = slice_outline([nm(0), nm(0)], nm(1000), turned);
    expected.sort_unstable();
    got.sort_unstable();
    assert_eq!(got, expected);
    assert_eq!(slice_area(nm(1000), turned), 607_580);
}

/// Over every radius and lines from far short of the centre to near the
/// edge, a slice is a convex prism, whole in area, symmetric in the axis
/// it is cut across, and no larger than the round. A line that leaves
/// nothing beyond it is refused, as an error.
#[test]
fn every_slice_is_convex_and_symmetric() {
    for radius in radii().into_iter().step_by(7) {
        let r = radius.nm();
        for eighths in [-7, -4, -1, 0, 1, 3, 5, 7] {
            for (across, positive) in [(0, true), (0, false), (1, true), (1, false)] {
                let slice = Slice {
                    across,
                    positive,
                    beyond: nm(r * eighths / 8 + 3),
                };
                let solid =
                    round_slice(Axis::X, [nm(10), nm(-20)], radius, slice, nm(-5), nm(5)).unwrap();
                check_tree(&solid.to_mm()).unwrap();
                let outline = slice_outline([nm(0), nm(0)], radius, slice);
                let other = 1 - across;
                let mut image: Vec<[Length; 2]> = outline
                    .iter()
                    .map(|corner| {
                        let mut mirrored = *corner;
                        mirrored[other] = nm(-corner[other].nm());
                        mirrored
                    })
                    .collect();
                let mut sorted = outline.clone();
                image.sort_unstable();
                sorted.sort_unstable();
                assert_eq!(image, sorted, "{radius:?} {slice:?}");
                assert!(slice_area(radius, slice) < round_area(radius));
            }
        }
        let past = Slice {
            across: 0,
            positive: true,
            beyond: nm(r),
        };
        assert!(round_slice(Axis::Z, [nm(0), nm(0)], radius, past, nm(0), nm(1)).is_err());
    }
}

fn evaluate(kernel: &dyn Kernel, solid: &Solid) -> f64 {
    let report = check_mesh(&kernel.evaluate(&solid.to_mm()).unwrap());
    assert!(report.is_valid(), "{}", kernel.name());
    report.volume_mm3
}

/// A 3/8 in peg in its hole in a block, on each kernel, along each axis.
/// The block is 1 in on a side from the origin; the hole is the round of
/// 3/16 in (4,762,500 nm) about the block's middle, cut 1/64 in past both
/// faces it runs out through; the peg is the same outline, from face to
/// face. The block with its hole and the peg share nothing, and together
/// they are the block: their union leaves nothing of the block's volume,
/// 16,387.064 mm3, out.
#[test]
fn a_round_peg_fills_its_round_hole_on_both_kernels() {
    let inch = 25_400_000;
    let block: Solid = Cuboid::new(Point3::from_nm(0, 0, 0), Point3::from_nm(inch, inch, inch))
        .unwrap()
        .into();
    let centre = [nm(inch / 2), nm(inch / 2)];
    let radius = nm(4_762_500);
    let block_mm3 = 16_387.064;
    for axis in Axis::ALL {
        let hole = round(
            axis,
            centre,
            radius,
            nm(-NM_PER_64TH),
            nm(inch + NM_PER_64TH),
        )
        .unwrap();
        let peg = round(axis, centre, radius, nm(0), nm(inch)).unwrap();
        let holed = Solid::Difference(Box::new(block.clone()), vec![hole]);
        for kernel in kernels() {
            let shared = evaluate(
                kernel.as_ref(),
                &Solid::Intersection(vec![holed.clone(), peg.clone()]),
            );
            assert!(shared.abs() <= 1e-6, "{} {axis:?}: {shared}", kernel.name());
            let whole = evaluate(
                kernel.as_ref(),
                &Solid::Union(vec![holed.clone(), peg.clone()]),
            );
            assert!(
                (whole - block_mm3).abs() <= 1e-9 * block_mm3,
                "{} {axis:?}: {whole}",
                kernel.name()
            );
            // The peg alone holds its area times its length.
            let peg_mm3 = evaluate(kernel.as_ref(), &peg);
            let figure = round_area(radius) as f64 * inch as f64 / 1e18;
            assert!(
                (peg_mm3 - figure).abs() <= 1e-9 * figure,
                "{} {axis:?}: {peg_mm3} against {figure}",
                kernel.name()
            );
        }
    }
}

/// A lens of the 1,000 nm round, reaching 500 nm each side of its line:
/// the slice worked out above, moved 500 nm back so that its cut side is
/// on the line, and its mirror image in the line. The slice's thirteen
/// corners moved by -500 in x are (500, 0), (481, +-195), (424, +-383),
/// (331, +-556), (207, +-707), (56, +-831) and the two tips (0, +-861);
/// the mirror image adds the eleven that are not tips with x negated: 24
/// corners. Its area is twice the slice's, 2 x 607,580 = 1,215,160 nm2.
#[test]
fn a_lens_of_a_small_round_is_that_worked_by_hand() {
    let outline = lens_outline([nm(0), nm(0)], nm(1000), 0, nm(500));
    assert_eq!(outline.len(), 24);
    let half: [[i64; 2]; 7] = [
        [500, 0],
        [481, 195],
        [424, 383],
        [331, 556],
        [207, 707],
        [56, 831],
        [0, 861],
    ];
    let mut expected: Vec<[i64; 2]> = Vec::new();
    for [x, y] in half {
        for corner in [[x, y], [-x, y], [x, -y], [-x, -y]] {
            if !expected.contains(&corner) {
                expected.push(corner);
            }
        }
    }
    let mut got: Vec<[i64; 2]> = outline.iter().map(|[x, y]| [x.nm(), y.nm()]).collect();
    expected.sort_unstable();
    let in_order = got.clone();
    got.sort_unstable();
    assert_eq!(got, expected);
    // Counter-clockwise from the corner on the first axis.
    assert_eq!(in_order[0], [500, 0]);
    assert_eq!(in_order[1], [481, 195]);
    assert_eq!(in_order[6], [0, 861]);
    assert_eq!(in_order[7], [-56, 831]);
    assert_eq!(lens_area(nm(1000), nm(500)), 1_215_160);
    // Across the other axis it is the same lens turned a quarter.
    let mut turned: Vec<[i64; 2]> = lens_outline([nm(0), nm(0)], nm(1000), 1, nm(500))
        .iter()
        .map(|[x, y]| [y.nm(), -x.nm()])
        .collect();
    turned.sort_unstable();
    assert_eq!(turned, expected);
}

/// Over the radii swept and halves from a sliver to nearly the radius,
/// each way across: a lens is a convex prism by `Prism::new` and
/// `check_tree`, the same lens mirrored in either axis through its
/// centre, and holds on the kernel its area times its length.
#[test]
fn every_lens_is_convex_symmetric_and_of_its_area() {
    for radius in radii().into_iter().step_by(11) {
        let r = radius.nm();
        for sixteenths in [1, 4, 8, 15] {
            for across in [0, 1] {
                let half = nm(r * sixteenths / 16 + 1);
                let centre = [nm(1_000_001), nm(-2_000_003)];
                let solid =
                    lens(Axis::Y, centre, radius, across, half, nm(0), nm(3_175_000)).unwrap();
                check_tree(&solid.to_mm()).unwrap();
                let offsets: Vec<[i64; 2]> = lens_outline(centre, radius, across, half)
                    .iter()
                    .map(|[x, y]| [x.nm() - centre[0].nm(), y.nm() - centre[1].nm()])
                    .collect();
                let mut sorted = offsets.clone();
                sorted.sort_unstable();
                for map in [|[x, y]: [i64; 2]| [-x, y], |[x, y]: [i64; 2]| [x, -y]] {
                    let mut image: Vec<[i64; 2]> = offsets.iter().map(|c| map(*c)).collect();
                    image.sort_unstable();
                    assert_eq!(image, sorted, "{radius:?} {half:?} {across}");
                }
                let bounds = solid.bounds().unwrap();
                let wide = if across == 0 {
                    bounds.max.z.nm() - bounds.min.z.nm()
                } else {
                    bounds.max.x.nm() - bounds.min.x.nm()
                };
                assert_eq!(wide, 2 * half.nm(), "{radius:?} {half:?} {across}");
                assert!(lens_area(radius, half) < round_area(radius));
            }
        }
    }
    let kernel = kerf_geom::default_kernel();
    let radius = nm(50_800_000);
    let half = nm(11_500_000);
    let solid = lens(
        Axis::Z,
        [nm(0), nm(0)],
        radius,
        0,
        half,
        nm(0),
        nm(4_000_000),
    )
    .unwrap();
    let measured = evaluate(&kernel, &solid);
    let figure = lens_area(radius, half) as f64 * 4_000_000.0 / 1e18;
    assert!(
        (measured - figure).abs() <= 1e-9 * figure,
        "{measured} against {figure}"
    );
}
