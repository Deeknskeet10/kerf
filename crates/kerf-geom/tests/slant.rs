// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The band, a cut on a slant (`docs/adr/0022-round-and-slanted-cuts.md`):
//! its corners worked by hand on a heading whose unit is exact, mirrored
//! to the nanometre, and its volume on the kernel.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Axis, Length};
use kerf_geom::{Kernel, band, band_outline, check_mesh, check_tree, default_kernel};

fn nm(value: i64) -> Length {
    Length::from_nm(value)
}

fn offsets(outline: &[[Length; 2]], start: [i64; 2]) -> Vec<[i64; 2]> {
    outline
        .iter()
        .map(|[x, y]| [x.nm() - start[0], y.nm() - start[1]])
        .collect()
}

/// A band heading 4 along and 3 up, 5,000 nm long and 2,000 nm wide,
/// from (100, -200). The unit along it is (4, 3) / 5 = (0.8, 0.6), and
/// across it, to the left, (-0.6, 0.8). Half the width is 1,000 nm:
///
/// - the start's left corner: 1,000 x (-0.6, 0.8) = (-600, 800);
/// - the far end's left corner: 5,000 x (0.8, 0.6) + (-600, 800) = (3,400,
///   3,800);
/// - the far end's right corner: (4,000, 3,000) - (-600, 800) = (4,600,
///   2,200);
/// - the start's right corner: (600, -800).
///
/// Every product is exact, so nothing is rounded.
#[test]
fn a_band_on_a_three_four_five_heading_is_that_worked_by_hand() {
    let start = [100, -200];
    let outline = band_outline([nm(100), nm(-200)], [4, 3], nm(5_000), nm(2_000));
    assert_eq!(
        offsets(&outline, start),
        vec![[-600, 800], [3_400, 3_800], [4_600, 2_200], [600, -800]]
    );
    // Its heading mirrored in the first axis: the corners are mirrored.
    let mut mirrored = offsets(
        &band_outline([nm(100), nm(-200)], [-4, 3], nm(5_000), nm(2_000)),
        start,
    );
    let mut image: Vec<[i64; 2]> = offsets(&outline, start)
        .iter()
        .map(|[x, y]| [-x, *y])
        .collect();
    mirrored.sort_unstable();
    image.sort_unstable();
    assert_eq!(mirrored, image);
    assert!(band_outline([nm(0), nm(0)], [0, 0], nm(5), nm(5)).is_empty());
}

/// A pocket's slope, 267,949 in 1,000,000 (15 degrees to within a
/// hundred-thousandth of one), at lengths and widths that are odd numbers
/// of nanometres, each of the four ways: the corners of a band whose
/// heading is mirrored in either axis are the mirror images, to the
/// nanometre, and every band is a convex prism whose area is within its
/// outline's length times a nanometre of its length times its width.
#[test]
fn a_band_mirrored_is_the_mirror_image_to_the_nanometre() {
    let slope = [1_000_000, 267_949];
    for (length, width) in [
        (31_750_001, 9_525_000),
        (15_875_000, 3_571_875),
        (1_000_003, 777),
    ] {
        let base = offsets(
            &band_outline([nm(0), nm(0)], slope, nm(length), nm(width)),
            [0, 0],
        );
        for (signs, map) in [
            (
                [-1, 1],
                (|[x, y]: [i64; 2]| [-x, y]) as fn([i64; 2]) -> [i64; 2],
            ),
            ([1, -1], |[x, y]: [i64; 2]| [x, -y]),
            ([-1, -1], |[x, y]: [i64; 2]| [-x, -y]),
        ] {
            let heading = [slope[0] * signs[0], slope[1] * signs[1]];
            let mut got = offsets(
                &band_outline([nm(0), nm(0)], heading, nm(length), nm(width)),
                [0, 0],
            );
            let mut image: Vec<[i64; 2]> = base.iter().map(|corner| map(*corner)).collect();
            got.sort_unstable();
            image.sort_unstable();
            assert_eq!(got, image, "{length} {width} {heading:?}");
        }
        let solid = band(
            Axis::X,
            [nm(5), nm(7)],
            slope,
            nm(length),
            nm(width),
            nm(0),
            nm(9_525_000),
        )
        .unwrap();
        check_tree(&solid.to_mm()).unwrap();
        let outline = band_outline([nm(5), nm(7)], slope, nm(length), nm(width));
        let count = outline.len();
        let twice: i128 = (0..count)
            .map(|index| {
                let (one, two) = (outline[index], outline[(index + 1) % count]);
                i128::from(one[0].nm()) * i128::from(two[1].nm())
                    - i128::from(two[0].nm()) * i128::from(one[1].nm())
            })
            .sum();
        let area = (twice.abs() / 2) as f64;
        let regular = length as f64 * width as f64;
        let around = 2.0 * (length + width) as f64;
        assert!((area - regular).abs() <= around, "{area} against {regular}");
    }
}

/// A band 1 in long and 3/8 in wide on the pocket's slope, pushed 3/8 in,
/// holds on the kernel 1 x 3/8 x 3/8 in3, 2,304.43 mm3, to within the
/// rounding of its corners: under a nanometre each, over sides of about
/// 2 3/4 in pushed 3/8 in, 0.0007 mm3.
#[test]
fn a_band_holds_its_length_times_its_width_on_the_kernel() {
    let inch = 25_400_000;
    let three_eighths = 9_525_000;
    let solid = band(
        Axis::Z,
        [nm(0), nm(0)],
        [1_000_000, 267_949],
        nm(inch),
        nm(three_eighths),
        nm(0),
        nm(three_eighths),
    )
    .unwrap();
    let report = check_mesh(&default_kernel().evaluate(&solid.to_mm()).unwrap());
    assert!(report.is_valid());
    let figure = 25.4 * 9.525 * 9.525;
    assert!(
        (report.volume_mm3 - figure).abs() <= 0.0007,
        "{} against {figure}",
        report.volume_mm3
    );
}
