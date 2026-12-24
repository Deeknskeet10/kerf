// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Milestone 0, spike A, the part that runs on every `just check`: the
//! first sequences of corpus 1 on both kernels against the exact reference,
//! and the tests of the harness itself.
//!
//! The whole spike is `examples/spike_kernels.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
mod spike;

use common::boolmesh::HAND_BACK_FAILED;
use common::watchdog::Watchdog;
use common::{HANG_AFTER, kernels};
use kerf_geom::{Kernel, KernelError, Mesh, RigidMm, Solid, SolidMm, cuboid_mesh};
use spike::cuts::{
    BUILT, CUTS, Cut, Form, Kind, Sequence, Shape, corpus_hash, corpus_hash_of_the_first_run,
    cuboid, in_nm, sequence_hash,
};
use spike::dice::{Dice, Hash};
use spike::grid::{Contacts, FourWay, GBox, Grid, Pairing};
use spike::judge::{
    Class, Faults, Judged, Measured, Reference, against_reference, by_the_numbers, describe,
    disagreement, disagreement_by_reference, inside_shape, measure, measured_mesh,
    points_by_the_cutters, reference,
};
use spike::surface::{SNAP_MM, Shown, Winding, area, moved_back, pairings_shown};
use spike::sweep::{self, Contact, Op, Pair, Part};
use spike::table::{Exact, Options, Spike, Tally};
use spike::{AREA_RULE, GRID_NM, PAST_NM, VOLUME_RULE, mm2, mm3};
use std::collections::BTreeSet;

/// The generator against the numbers its authors' code gives, so that a
/// slip in the constants cannot pass for a different corpus.
#[test]
fn the_generator_is_splitmix64() {
    let mut from_zero = Dice::new(0);
    assert_eq!(from_zero.next(), 0xE220_A839_7B1D_CDAF);
    assert_eq!(from_zero.next(), 0x6E78_9E6A_A1B9_65F4);
    assert_eq!(from_zero.next(), 0x06C4_5D18_8009_454F);
    let mut other = Dice::new(1_234_567);
    assert_eq!(other.next(), 6_457_827_717_110_365_317);
    assert_eq!(other.next(), 3_203_168_211_198_807_973);
}

/// FNV-1a against its published test values.
#[test]
fn the_hash_is_fnv_1a() {
    let of = |text: &str| {
        let mut hash = Hash::new();
        hash.bytes(text.as_bytes());
        hash.finish()
    };
    assert_eq!(of(""), 0xCBF2_9CE4_8422_2325);
    assert_eq!(of("a"), 0xAF63_DC4C_8601_EC8C);
    assert_eq!(of("foobar"), 0x8594_4171_F739_67E8);
}

#[test]
fn draws_stay_in_their_range() {
    let mut dice = Dice::new(7);
    let mut seen = [false; 5];
    for _ in 0..1000 {
        let drawn = dice.between(-2, 2);
        assert!((-2..=2).contains(&drawn));
        seen[(drawn + 2) as usize] = true;
    }
    assert_eq!(seen, [true; 5], "every number of a small range turns up");
    let mut order = [0, 1, 2, 3, 4, 5, 6, 7];
    dice.shuffle(&mut order);
    let mut sorted = order;
    sorted.sort_unstable();
    assert_eq!(sorted, [0, 1, 2, 3, 4, 5, 6, 7], "a shuffle loses nothing");
}

/// What is left of `stock` after `cuts`: its volume and its shells under
/// the reference's rule and under the other pairing.
fn left(stock: GBox, cuts: &[GBox]) -> (i64, usize, usize) {
    let grid = Grid::through(cuts.iter().chain([&stock]));
    let wood = grid.fill(|cell| stock.holds(cell) && !cuts.iter().any(|cut| cut.holds(cell)));
    (
        wood.volume(),
        wood.shells(Pairing::AroundWood),
        wood.shells(Pairing::AroundAir),
    )
}

const fn b(min: [i64; 3], max: [i64; 3]) -> GBox {
    GBox::new(min, max)
}

/// The reference against cases small enough to work by hand.
#[test]
fn the_reference_on_hand_worked_solids() {
    // A box 2 x 3 x 4: 24, in one shell.
    assert_eq!(left(b([0, 0, 0], [2, 3, 4]), &[]), (24, 1, 1));

    // A 4 x 4 x 4 block with a 1 x 1 hole right through along Z:
    // 64 - 1 x 1 x 4 = 60. The hole's wall joins the top to the bottom, so
    // it is still one shell.
    let block = b([0, 0, 0], [4, 4, 4]);
    assert_eq!(left(block, &[b([1, 1, 0], [2, 2, 4])]), (60, 1, 1));

    // A 4 x 4 x 10 stick with a kerf 2 wide across it: 160 - 4 x 4 x 2 =
    // 128, in two pieces.
    assert_eq!(
        left(b([0, 0, 0], [4, 4, 10]), &[b([0, 0, 4], [4, 4, 6])]),
        (128, 2, 2)
    );

    // The block with a closed 2 x 2 x 2 hollow in its middle: 64 - 8 = 56.
    // The hollow's wall touches nothing else: a second shell.
    assert_eq!(left(block, &[b([1, 1, 1], [3, 3, 3])]), (56, 2, 2));

    // Everything removed: nothing, and no shell.
    assert_eq!(left(block, &[block]), (0, 0, 0));
    assert_eq!(left(block, &[b([-1, -1, -1], [5, 5, 5])]), (0, 0, 0));

    // A cut that misses changes nothing.
    assert_eq!(left(block, &[b([5, 0, 0], [6, 4, 4])]), (64, 1, 1));
}

/// The rule for wood that touches wood only along an edge or at a corner,
/// and for a hollow that touches the outside the same way.
#[test]
fn the_reference_where_only_an_edge_or_a_corner_touches() {
    // A tile 4 x 4 x 1 with two opposite quarters removed. The two quarters
    // left, 2 x 2 x 1 each, touch only along the edge at x = 2, y = 2.
    // Volume 16 - 4 - 4 = 8. Paired around the wood they are two shells;
    // paired around the air, the surface runs from one to the other: one.
    let tile = b([0, 0, 0], [4, 4, 1]);
    let quarters = [b([0, 0, 0], [2, 2, 1]), b([2, 2, 0], [4, 4, 1])];
    assert_eq!(left(tile, &quarters), (8, 2, 1));

    // A 2 x 2 x 2 block with six of its eight unit cubes removed. The two
    // left, at (0,0,0) and (1,1,1), touch only at the corner (1,1,1).
    // Volume 2. A corner joins nothing either way: two shells.
    let cube = b([0, 0, 0], [2, 2, 2]);
    let six = [
        b([1, 0, 0], [2, 1, 1]),
        b([0, 1, 0], [1, 2, 1]),
        b([1, 1, 0], [2, 2, 1]),
        b([0, 0, 1], [1, 1, 2]),
        b([1, 0, 1], [2, 1, 2]),
        b([0, 1, 1], [1, 2, 2]),
    ];
    assert_eq!(left(cube, &six), (2, 2, 2));

    // A 3 x 3 x 3 block with a closed unit hollow in its middle, and a unit
    // notch in an outside edge that touches the hollow only along the edge
    // at x = 2, y = 2. Volume 27 - 2 = 25. Paired around the wood, the air
    // of the hollow runs into the notch through that edge, so the hollow is
    // not a shell of its own: one shell. Paired around the air: two.
    let block = b([0, 0, 0], [3, 3, 3]);
    let hollow = b([1, 1, 1], [2, 2, 2]);
    assert_eq!(left(block, &[hollow, b([2, 2, 1], [3, 3, 2])]), (25, 1, 2));

    // The same with the notch at the corner of the block instead, touching
    // the hollow only at the point (2,2,2): the hollow stays a shell of its
    // own either way.
    assert_eq!(left(block, &[hollow, b([2, 2, 2], [3, 3, 3])]), (25, 2, 2));
}

/// Two boxes side by side: [0,2] x [0,3] x [0,4] and [2,5] x [1,2] x [1,3].
/// They touch in the plane x = 2 over 1 x 2 = 2.
#[test]
fn the_reference_measures_contact() {
    let (one, other) = (b([0, 0, 0], [2, 3, 4]), b([2, 1, 1], [5, 2, 3]));
    let grid = Grid::through([&one, &other]);
    let area = grid
        .fill(|cell| one.holds(cell))
        .contact_area(&grid.fill(|cell| other.holds(cell)));
    assert_eq!(area, 2);
}

/// One inch is 64 steps, so a cubic inch is 262,144 cubic steps and
/// 25.4^3 = 16,387.064 mm3; a square inch is 4,096 square steps and
/// 25.4^2 = 645.16 mm2.
#[test]
fn steps_become_millimetres() {
    assert_eq!(GRID_NM * 64, 25_400_000);
    assert_eq!(mm3(262_144), 16_387.064);
    assert_eq!(mm2(4_096), 645.16);
    assert_eq!(mm3(0), 0.0);
}

/// 396,875 nm and 1,000,000 nm are both whole numbers of 3,125 nm: 127 and
/// 320. In that unit a cutter that reaches 1 mm past a face still has
/// whole-number corners, and the largest stock (28,448 x 12,192 x 97,536)
/// holds 3.4e13, far inside 64 bits.
const FINE_NM: i64 = 3_125;

fn fine(shape: &Shape) -> GBox {
    let Shape::Box(one) = shape else {
        panic!("corpus 1 is boxes");
    };
    assert!(one.min.iter().chain(&one.max).all(|n| n % FINE_NM == 0));
    GBox::new(one.min.map(|n| n / FINE_NM), one.max.map(|n| n / FINE_NM))
}

/// The part of `one` that is inside `other`, if any.
fn clipped(one: &GBox, other: &GBox) -> Option<GBox> {
    let min = [0, 1, 2].map(|axis| one.min[axis].max(other.min[axis]));
    let max = [0, 1, 2].map(|axis| one.max[axis].min(other.max[axis]));
    (0..3)
        .all(|axis| min[axis] < max[axis])
        .then_some(GBox::new(min, max))
}

/// "The finished solid is the same": for every cut of corpus 1, the part of
/// the cutter that is inside the stock is the same box in both forms, so
/// what it removes is the same. And for the first sequences, in whole
/// numbers: the stock less the cutters that reach past is the stock less
/// the flush cutters after every cut, in volume and in shells.
#[test]
fn both_forms_of_corpus_1_leave_the_same_solid() {
    assert_eq!((GRID_NM / FINE_NM, PAST_NM / FINE_NM), (127, 320));
    let mut differ = 0;
    for index in 0..1000 {
        let sequence = Sequence::draw(1, index);
        let stock = GBox::new(
            sequence.stock.min.map(|n| n * 127),
            sequence.stock.max.map(|n| n * 127),
        );
        let reaching: Vec<GBox> = sequence.cuts.iter().map(|cut| fine(&cut.past)).collect();
        let flush: Vec<GBox> = sequence.cuts.iter().map(|cut| fine(&cut.flush)).collect();
        for cut in 0..CUTS {
            assert!(
                reaching[cut].holds(&flush[cut]),
                "sequence {index} cut {cut}"
            );
            assert_eq!(
                clipped(&reaching[cut], &stock),
                clipped(&flush[cut], &stock),
                "sequence {index} cut {cut}"
            );
            differ += usize::from(reaching[cut] != flush[cut]);
        }
        if index >= 12 {
            continue;
        }
        let expected = reference(&sequence);
        for cut in 1..=CUTS {
            let past_form = left(stock, &reaching[..cut]);
            assert_eq!(
                past_form,
                left(stock, &flush[..cut]),
                "sequence {index} cut {cut}"
            );
            assert_eq!(
                (past_form.1, past_form.2),
                (
                    expected[cut - 1].shells_around_wood,
                    expected[cut - 1].shells_around_air
                ),
                "sequence {index} cut {cut}"
            );
        }
    }
    assert!(
        differ > 3000,
        "most cuts stop in a face of the stock: {differ}"
    );
}

fn cross(from: [i64; 2], to: [i64; 2], point: [i64; 2]) -> i128 {
    let d = |a: i64, b: i64| i128::from(a) - i128::from(b);
    d(to[0], from[0]) * d(point[1], from[1]) - d(to[1], from[1]) * d(point[0], from[0])
}

fn edges(outline: &[[i64; 2]]) -> Vec<([i64; 2], [i64; 2])> {
    (0..outline.len())
        .map(|at| (outline[at], outline[(at + 1) % outline.len()]))
        .collect()
}

/// For every slanted cut of corpus 2: the cutter that reaches past cuts the
/// same planes inside the stock as the flush one. Each of its sides either
/// lies along a side of the flush outline, or runs square to an axis at or
/// beyond a face of the stock; each flush side lies along one of its sides
/// or in a face of the stock; and it holds the flush outline.
#[test]
fn both_forms_of_a_prism_cut_the_same_planes() {
    let mut prisms = 0;
    for index in 0..200 {
        let sequence = Sequence::draw(2, index);
        for cut in &sequence.cuts {
            let (
                Shape::Prism {
                    axis,
                    outline: flush,
                    from,
                    to,
                },
                Shape::Prism {
                    outline: reaching,
                    from: from_past,
                    to: to_past,
                    ..
                },
            ) = (&cut.flush, &cut.past)
            else {
                continue;
            };
            prisms += 1;
            let what = format!("sequence {index}, {} ({})", cut.kind.name(), cut.variant);
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let low = [
                sequence.stock.min[u] * GRID_NM,
                sequence.stock.min[v] * GRID_NM,
            ];
            let high = [
                sequence.stock.max[u] * GRID_NM,
                sequence.stock.max[v] * GRID_NM,
            ];
            let along = |edge: &([i64; 2], [i64; 2]), others: &[[i64; 2]]| {
                edges(others).iter().any(|(from, to)| {
                    cross(*from, *to, edge.0) == 0 && cross(*from, *to, edge.1) == 0
                })
            };
            let outside = |edge: &([i64; 2], [i64; 2])| {
                (0..2).any(|c| {
                    edge.0[c] == edge.1[c] && (edge.0[c] <= low[c] || edge.0[c] >= high[c])
                })
            };
            let in_a_face = |edge: &([i64; 2], [i64; 2])| {
                (0..2).any(|c| {
                    edge.0[c] == edge.1[c] && (edge.0[c] == low[c] || edge.0[c] == high[c])
                })
            };
            for edge in edges(reaching) {
                assert!(along(&edge, flush) || outside(&edge), "{what}: {edge:?}");
            }
            for edge in edges(flush) {
                assert!(
                    along(&edge, reaching) || in_a_face(&edge),
                    "{what}: {edge:?}"
                );
            }
            for corner in flush {
                let sides: Vec<i128> = edges(reaching)
                    .iter()
                    .map(|(from, to)| cross(*from, *to, *corner).signum())
                    .collect();
                assert!(
                    sides.iter().all(|s| *s >= 0) || sides.iter().all(|s| *s <= 0),
                    "{what}: the flush corner {corner:?} is outside"
                );
            }
            let (bottom, top) = (
                sequence.stock.min[*axis] * GRID_NM,
                sequence.stock.max[*axis] * GRID_NM,
            );
            assert_eq!(
                *from_past,
                if *from == bottom {
                    from - PAST_NM
                } else {
                    *from
                },
                "{what}"
            );
            assert_eq!(
                *to_past,
                if *to == top { to + PAST_NM } else { *to },
                "{what}"
            );
            // Both build: convex, with a length.
            let _ = (cut.flush.solid(), cut.past.solid());
        }
    }
    assert!(
        prisms > 400,
        "corpus 2 is about half prisms, and has {prisms}"
    );
}

/// The corpora are what they were when the spike was run. A change to the
/// generator or to a draw changes these, and then the table is about
/// another corpus.
///
/// Corpus 1 and corpus 2 are held twice. The first run pinned a hash that
/// left out the way each kind was made and the box the reference reads; the
/// same sum over today's sequences still gives the numbers pinned then, so
/// the sequences are bit for bit what they were. The hash that covers
/// everything was taken once, on those same sequences, and is pinned beside
/// it. Corpus 3 has only the second.
#[test]
fn the_corpora_have_not_changed() {
    for (corpus, count, first_run, whole) in [
        (1, 1000, Some(CORPUS_1_HASH_OF_THE_FIRST_RUN), CORPUS_1_HASH),
        (2, 200, Some(CORPUS_2_HASH_OF_THE_FIRST_RUN), CORPUS_2_HASH),
        (3, 200, None, CORPUS_3_HASH),
    ] {
        if let Some(first_run) = first_run {
            let found = corpus_hash_of_the_first_run(corpus, count);
            assert_eq!(found, first_run, "corpus {corpus}: {found:#018x}");
        }
        let found = corpus_hash(corpus, count);
        assert_eq!(found, whole, "corpus {corpus}: {found:#018x}");
    }
    // One sequence can be drawn again on its own.
    for corpus in 1..=3 {
        let (first, again) = (Sequence::draw(corpus, 123), Sequence::draw(corpus, 123));
        assert_eq!(first.stock, again.stock);
        assert!(
            first
                .cuts
                .iter()
                .zip(&again.cuts)
                .all(|(a, b)| a.flush == b.flush && a.past == b.past)
        );
    }
}

/// What the first run pinned, with its coverage.
const CORPUS_1_HASH_OF_THE_FIRST_RUN: u64 = 0xB881_EA94_674F_0093;
const CORPUS_2_HASH_OF_THE_FIRST_RUN: u64 = 0xEC94_25A0_9D67_7673;
/// With the way each kind was made and the box the reference reads.
const CORPUS_1_HASH: u64 = 0xB85D_52B5_B710_0D77;
const CORPUS_2_HASH: u64 = 0x0D9A_B7BC_EC5E_59FA;
/// Pinned after the generator was settled on the census, and before any
/// kernel was run on the corpus.
const CORPUS_3_HASH: u64 = 0xF857_A91D_4B3D_1BF2;

/// The hash that names a corpus covers the way each kind was made, which
/// the table counts, and the box in grid steps, which the reference reads.
/// The first run's hash covered neither: a change to either went unseen.
#[test]
fn the_corpus_hash_covers_the_variant_and_the_grid() {
    let drawn = Sequence::draw(1, 0);
    let (whole, first_run) = (sequence_hash(&drawn, true), sequence_hash(&drawn, false));
    assert_ne!(whole, first_run);

    let mut renamed = Sequence::draw(1, 0);
    renamed.cuts[3].variant = "made another way";
    assert_ne!(sequence_hash(&renamed, true), whole);
    assert_eq!(sequence_hash(&renamed, false), first_run);

    let mut moved = Sequence::draw(1, 0);
    moved.cuts[3].grid.as_mut().unwrap().max[2] += 1;
    assert_ne!(sequence_hash(&moved, true), whole);
    assert_eq!(sequence_hash(&moved, false), first_run);

    // A box cut that loses its box, as a prism has none.
    let mut lost = Sequence::draw(1, 0);
    lost.cuts[3].grid = None;
    assert_ne!(sequence_hash(&lost, true), whole);
    assert_eq!(sequence_hash(&lost, false), first_run);

    // Both still cover the cutters themselves.
    let mut cut = Sequence::draw(1, 0);
    cut.cuts[3].past = cut.cuts[3].flush.clone();
    cut.cuts[3].flush = Shape::Box(b([0, 0, 0], [1, 1, 1]));
    assert_ne!(sequence_hash(&cut, true), whole);
    assert_ne!(sequence_hash(&cut, false), first_run);
}

/// Every kind of the plan's list is drawn, in every way the harness makes
/// it, and the stock is always on the grid with room for a cut.
#[test]
fn corpus_1_holds_every_kind() {
    let mut ways = std::collections::BTreeMap::new();
    for index in 0..1000 {
        let sequence = Sequence::draw(1, index);
        assert_eq!(sequence.cuts.len(), CUTS);
        assert!((0..3).all(|axis| sequence.stock.size(axis) >= 8));
        for cut in &sequence.cuts {
            *ways.entry((cut.kind, cut.variant)).or_insert(0_u32) += 1;
            let grid = cut.grid.expect("corpus 1 is boxes");
            assert!((0..3).all(|axis| grid.size(axis) >= 1), "sequence {index}");
            let _ = (cut.flush.solid(), cut.past.solid());
        }
    }
    for kind in Kind::BOXES {
        assert!(
            ways.keys().any(|(one, _)| *one == kind),
            "{} is never drawn",
            kind.name()
        );
    }
    // 2 + 1 + 2 + 1 + 2 + 2 + 5 + 1 + 2 + 2 + 1 ways of making the kinds.
    assert_eq!(ways.len(), 21, "{ways:?}");
    assert!(ways.values().all(|count| *count >= 20), "{ways:?}");
}

fn part_volume(part: &Part) -> i64 {
    left(part.stock, &part.cuts).0
}

fn pair(name: &str) -> Pair {
    sweep::pairs()
        .into_iter()
        .find(|pair| pair.name == name)
        .unwrap()
}

/// The sweep's pairs by hand. One inch is 64 steps, so a square inch is
/// 4,096 square steps and a cubic inch 262,144 cubic steps.
#[test]
fn the_sweep_pairs_are_what_the_arithmetic_says() {
    const IN2: i64 = 4_096;
    const IN3: i64 = 262_144;
    // In inches: the volume of each part times 32, and the contact area
    // times 8, so that every number is whole.
    let by_hand: [(&str, i64, i64, i64); 7] = [
        // Stock 3.5 x 1.5 x 6 = 31.5. Cutter 1.5 x 0.5 x 2 = 1.5. Its open
        // side is 1.5 x 2 = 3.
        ("pocket", 1008, 48, 24),
        // Cutter 3.5 x 0.75 x 3.5 = 9.1875. Front 3.5 x 3.5 = 12.25, two
        // sides and the end 0.75 x 3.5 = 2.625 each: 20.125.
        ("end lap", 1008, 294, 161),
        // Second box 3.5 x 1.5 x 4 = 21. They touch over 3.5 x 1.5 = 5.25.
        ("end to end", 1008, 672, 42),
        // Second box 2.5 x 0.75 x 2 = 3.75. Its end is 0.75 x 2 = 1.5.
        ("butt", 1008, 120, 12),
        // Each board 3.75 x 0.75 x 3.5 = 9.84375; a slot 0.75 x 0.75 x 0.5 =
        // 0.28125. The first has 3 slots: 9; the second 4: 8.71875.
        // Finger sides: 6 planes of 0.75 x 0.75 = 3.375. Slot bottoms: 7 of
        // 0.75 x 0.5 = 2.625. Together 6.
        ("finger comb", 288, 279, 48),
        // Each board 31.5 less a lap of 9.1875: 22.3125 (the second is
        // 3.5 x 1.5 x 6 as well). Cheeks 3.5 x 3.5 = 12.25; two shoulders
        // of 3.5 x 0.75 = 2.625: 17.5.
        ("lap pair", 714, 714, 140),
        // Stock 31.5 less a mortise 1 x 0.5 x 2 = 1: 30.5. Rail 5 x 1.5 x 3 =
        // 22.5 less 1 x (1.5 x 3 - 0.5 x 2) = 3.5 around the tenon: 19.
        // Cheeks 2 x (1 x 2) = 4; edges 2 x (1 x 0.5) = 1; end 0.5 x 2 = 1;
        // shoulders 1.5 x 3 - 0.5 x 2 = 3.5: 9.5.
        ("mortise and tenon", 976, 608, 76),
    ];
    assert_eq!(sweep::pairs().len(), by_hand.len());
    for (name, first_32, second_32, contact_8) in by_hand {
        let pair = pair(name);
        assert_eq!(part_volume(&pair.parts[0]) * 32, first_32 * IN3, "{name}");
        assert_eq!(part_volume(&pair.parts[1]) * 32, second_32 * IN3, "{name}");
        assert_eq!(pair.contact_steps() * 8, contact_8 * IN2, "{name}");

        // With no offset: a cutter takes its own volume out of the stock;
        // parts that only touch add up, share nothing, and taking one from
        // the other takes nothing.
        let first = mm3(part_volume(&pair.parts[0]));
        let second = mm3(part_volume(&pair.parts[1]));
        for op in &pair.ops {
            let exact = pair.exact(*op);
            let (volume, shells) = match (pair.contact, op) {
                (Contact::OpenFaces, _) => (
                    mm3(part_volume(&pair.parts[0]) - part_volume(&pair.parts[1])),
                    1,
                ),
                (Contact::BetweenParts, Op::Union) => (
                    mm3(part_volume(&pair.parts[0]) + part_volume(&pair.parts[1])),
                    1,
                ),
                (Contact::BetweenParts, Op::Difference) => (first, 1),
                (Contact::BetweenParts, Op::Intersection) => (0.0, 0),
            };
            assert_eq!(
                (exact.volume_mm3, exact.shells),
                (volume, shells),
                "{name} {op:?}"
            );
            assert_eq!(exact.stock_mm3, mm3(pair.parts[0].stock.volume()), "{name}");
        }
        let _ = second;
    }
    // In millimetres, for two of them: 30.5 in3 = 30 x 16,387.064 +
    // 8,193.532 = 499,805.452 mm3, and 9.5 in2 = 9 x 645.16 + 322.58 =
    // 6,129.02 mm2.
    let joint = pair("mortise and tenon");
    assert_eq!(joint.exact(Op::Difference).volume_mm3, 499_805.452);
    assert_eq!(joint.exact(Op::Union).contact_mm2, 6_129.02);
}

/// The parts of `pair` with every coordinate times `scale` and every
/// touching face moved by `offset` of those finer steps.
fn nudged(pair: &Pair, scale: i64, offset: i64) -> [Part; 2] {
    let mut parts = [0, 1].map(|part| Part {
        stock: GBox::new(
            pair.parts[part].stock.min.map(|n| n * scale),
            pair.parts[part].stock.max.map(|n| n * scale),
        ),
        cuts: pair.parts[part]
            .cuts
            .iter()
            .map(|cut| GBox::new(cut.min.map(|n| n * scale), cut.max.map(|n| n * scale)))
            .collect(),
    });
    for moving in &pair.moving {
        let part = &mut parts[moving.part];
        let leaf = if moving.leaf == 0 {
            &mut part.stock
        } else {
            &mut part.cuts[moving.leaf - 1]
        };
        let value = if moving.high {
            &mut leaf.max[moving.axis]
        } else {
            &mut leaf.min[moving.axis]
        };
        *value += offset * moving.direction as i64;
    }
    parts
}

/// The touching faces are all listed, each with the right way to move. In
/// whole numbers, with every size 64 times finer and the faces moved by one
/// fine step: loosened, the parts of a joint no longer touch anywhere and
/// share nothing; tightened, they share the contact area times one step, to
/// within the corners (under 1 in 100). For a cutter in a box: short by a
/// step it leaves the contact area times one step more wood; past the face
/// it changes nothing.
#[test]
fn the_sweep_moves_the_faces_that_touch() {
    const FINER: i64 = 64;
    for pair in sweep::pairs() {
        let name = pair.name;
        let contact = pair.contact_steps() * FINER * FINER;
        let measure = |parts: &[Part; 2]| {
            let [first, second] = parts;
            let boxes = [first, second]
                .into_iter()
                .flat_map(|part| part.cuts.iter().chain([&part.stock]));
            let grid = Grid::through(boxes);
            let wood = |part: &Part, cell: &GBox| {
                part.stock.holds(cell) && !part.cuts.iter().any(|cut| cut.holds(cell))
            };
            let shared = grid
                .fill(|cell| wood(first, cell) && wood(second, cell))
                .volume();
            let only_first = grid
                .fill(|cell| wood(first, cell) && !wood(second, cell))
                .volume();
            let touching = grid
                .fill(|cell| wood(first, cell))
                .contact_area(&grid.fill(|cell| wood(second, cell)));
            (shared, only_first, touching)
        };
        let (_, exact_first_only, _) = measure(&nudged(&pair, FINER, 0));
        let (tight_shared, tight_first_only, _) = measure(&nudged(&pair, FINER, 1));
        let (loose_shared, loose_first_only, loose_touching) = measure(&nudged(&pair, FINER, -1));
        let near = |found: i64, wanted: i64| (found - wanted).abs() * 100 <= wanted;
        match pair.contact {
            Contact::BetweenParts => {
                assert_eq!((loose_shared, loose_touching), (0, 0), "{name}, loose");
                assert!(
                    near(tight_shared, contact),
                    "{name}, tight: {tight_shared} against {contact}"
                );
            }
            Contact::OpenFaces => {
                assert_eq!(tight_first_only, exact_first_only, "{name}, past the face");
                assert!(
                    near(loose_first_only - exact_first_only, contact),
                    "{name}, short: {} against {contact}",
                    loose_first_only - exact_first_only
                );
            }
        }
    }
}

/// The plan's offsets and placements, counted.
#[test]
fn the_sweep_has_the_plans_offsets_and_placements() {
    let offsets = sweep::offsets();
    // None, 4 float steps each way, 11 decades each way.
    assert_eq!(offsets.len(), 1 + 8 + 22);
    assert_eq!(offsets.iter().filter(|offset| offset.is_none()).count(), 1);
    assert_eq!(offsets.first().unwrap().label(), "-1e-3 mm");
    assert_eq!(offsets.last().unwrap().label(), "+1e-3 mm");
    assert!(offsets.contains(&sweep::Offset::Mm(1e-13)));
    assert!(offsets.contains(&sweep::Offset::Steps(-4)));

    let placements = sweep::placements();
    assert_eq!(placements.len(), 6);
    // The 10 m shift is 10 m long, and the quarter turns are exact and
    // right-handed: each takes (1, 2, 3) to the same three numbers.
    let shift = placements[1].1.unwrap().translation;
    assert_eq!(
        shift.iter().map(|part| part * part).sum::<f64>(),
        10_000.0 * 10_000.0
    );
    assert_eq!(
        placements[2].1.unwrap().apply([1.0, 2.0, 3.0]),
        [-2.0, 1.0, 3.0]
    );
    assert_eq!(
        placements[3].1.unwrap().apply([1.0, 2.0, 3.0]),
        [1.0, -3.0, 2.0]
    );
    // About X first, (1, 2, 3) goes to (1, -3, 2); then about Z, to (3, 1, 2).
    assert_eq!(
        placements[4].1.unwrap().apply([1.0, 2.0, 3.0]),
        [3.0, 1.0, 2.0]
    );
}

/// The eight offsets more, ten metres from the origin, and the count of
/// rows: 17 pairs-with-an-operation, five placements of 31 offsets and one
/// of 31 + 8 = 39, so 17 x (5 x 31 + 39) = 17 x 194 = 3,298.
#[test]
fn the_sweep_has_the_amended_plans_rows() {
    assert_eq!(sweep::offsets_there().len(), 8);
    let lines: usize = sweep::pairs().iter().map(|pair| pair.ops.len()).sum();
    assert_eq!(lines, 17);
    let per_line: usize = sweep::placements()
        .iter()
        .map(|(placement, _)| sweep::offsets_at(placement).len())
        .sum();
    assert_eq!(per_line, 5 * 31 + 39);
    assert_eq!(lines * per_line, 3_298);
    assert_eq!(sweep::placements()[1].0, sweep::FAR);
    assert_eq!(sweep::Offset::StepsThere(-3).label(), "-3 steps there");
}

/// "1 to 4 float steps of the coordinate as it is after the move": for
/// every pair and every one of the eight offsets, each touching face, moved
/// as the tree moves it, stands exactly that many floats from where it
/// stands with no offset. And those floats are the size the examiners
/// gave: between 2,048 and 4,096 mm one step is 2^-41 mm = 4.5e-13, and
/// between 4,096 and 8,192 mm it is 2^-40 mm = 9.1e-13.
#[test]
fn the_sweep_steps_the_coordinate_where_it_stands() {
    let far = sweep::placements()[1].1.unwrap();
    assert_eq!(far.translation, [3600.0, 4800.0, 8000.0]);
    assert_eq!(3600.0_f64.next_up() - 3600.0, 2.0_f64.powi(-41));
    assert_eq!(4800.0_f64.next_up() - 4800.0, 2.0_f64.powi(-40));
    let mut faces_checked = 0;
    for pair in sweep::pairs() {
        for offset in sweep::offsets_there() {
            let sweep::Offset::StepsThere(steps) = offset else {
                panic!("only steps there");
            };
            let (_, furthest, faces) = pair.parts_offset(offset, Some(&far));
            assert_eq!(faces.len(), pair.moving.len());
            for ((axis, before, after), moving) in faces.iter().zip(&pair.moving) {
                let shift = far.translation[*axis];
                let signed = if moving.direction > 0.0 {
                    steps
                } else {
                    -steps
                };
                // What the kernel is handed: the part's own coordinate, and
                // a move that adds the shift to it.
                let there = after + shift;
                assert_eq!(
                    there.to_bits(),
                    sweep::stepped(before + shift, signed).to_bits(),
                    "{}, {offset:?}",
                    pair.name
                );
                assert_ne!(there.to_bits(), (before + shift).to_bits());
                faces_checked += 1;
            }
            // No face moved further than 4 steps of the largest coordinate
            // there, 8,000 + 152.4 mm, where a step is 2^-40 mm; half a
            // step more for the rounding of the coordinate before the move.
            assert!(furthest > 0.0 && furthest <= 4.5 * 2.0_f64.powi(-40));
        }
    }
    assert!(faces_checked >= 7 * 8);

    // As built, a step taken before the move is rounded away by it: the
    // first run's rows. The butt joint's touching face is at x = 44.45 mm,
    // where a step is 2^-47 mm, 64 times smaller than a step at 3,644 mm.
    let butt = pair("butt");
    let (_, _, faces) = butt.parts_offset(sweep::Offset::Steps(1), Some(&far));
    let (axis, before, after) = faces[0];
    assert_ne!(before.to_bits(), after.to_bits());
    assert_eq!(
        (after + far.translation[axis]).to_bits(),
        (before + far.translation[axis]).to_bits()
    );
}

/// With no offset, no pair of the sweep has a four-way edge under any of
/// its operations. So the shell count the sweep holds a kernel to there is
/// the only one a sound mesh can have, and the amended rule for bodies
/// changes nothing in the sweep.
#[test]
fn no_pair_of_the_sweep_has_a_four_way_edge() {
    for pair in sweep::pairs() {
        for op in &pair.ops {
            assert_eq!(pair.exact(*op).four_way, 0, "{} {op:?}", pair.name);
        }
    }
}

/// One grid step in millimetres, as `Solid::to_mm` makes it.
fn step_mm(steps: i64) -> f64 {
    (steps * GRID_NM) as f64 / 1e6
}

/// A box in grid steps as a mesh of twelve triangles.
fn box_mesh(one: &GBox) -> Mesh {
    cuboid_mesh(one.min.map(step_mm), one.max.map(step_mm)).unwrap()
}

/// Several meshes as one, each keeping its own corners.
fn together(meshes: &[Mesh]) -> Mesh {
    let mut all = Mesh::default();
    for mesh in meshes {
        let first = all.positions.len() as u32;
        all.positions.extend(&mesh.positions);
        all.triangles
            .extend(mesh.triangles.iter().map(|t| t.map(|index| index + first)));
    }
    all
}

/// The same triangles facing the other way.
fn facing_inwards(mesh: &Mesh) -> Mesh {
    Mesh {
        positions: mesh.positions.clone(),
        triangles: mesh
            .triangles
            .iter()
            .map(|[a, b, c]| [*a, *c, *b])
            .collect(),
    }
}

/// `stock` less `cuts`, all in grid steps, as one difference.
fn all_at_once(stock: &GBox, cuts: &[GBox]) -> SolidMm {
    Solid::Difference(
        Box::new(cuboid(&in_nm(stock)).into()),
        cuts.iter().map(|cut| cuboid(&in_nm(cut)).into()).collect(),
    )
    .to_mm()
}

/// The same, each cut taken from the result of the one before.
fn one_at_a_time(stock: &GBox, cuts: &[GBox]) -> SolidMm {
    cuts.iter()
        .fold(cuboid(&in_nm(stock)).into(), |so_far: Solid, cut| {
            Solid::Difference(Box::new(so_far), vec![cuboid(&in_nm(cut)).into()])
        })
        .to_mm()
}

/// The signed volume of each shell of a mesh, in cubic millimetres, the
/// largest first. Shells are triangles joined through shared edges.
fn shell_volumes(mesh: &Mesh) -> Vec<f64> {
    fn find(groups: &mut [usize], mut one: usize) -> usize {
        while groups[one] != one {
            groups[one] = groups[groups[one]];
            one = groups[one];
        }
        one
    }
    let mut groups: Vec<usize> = (0..mesh.triangles.len()).collect();
    let mut first_with = std::collections::HashMap::new();
    for (number, triangle) in mesh.triangles.iter().enumerate() {
        for side in 0..3 {
            let (a, b) = (triangle[side], triangle[(side + 1) % 3]);
            let first = *first_with.entry((a.min(b), a.max(b))).or_insert(number);
            let (one, other) = (find(&mut groups, first), find(&mut groups, number));
            groups[one] = other;
        }
    }
    let mut volumes = std::collections::BTreeMap::new();
    for (number, triangle) in mesh.triangles.iter().enumerate() {
        let [a, b, c] = triangle.map(|index| mesh.positions[index as usize]);
        let six = a[0] * (b[1] * c[2] - b[2] * c[1])
            + a[1] * (b[2] * c[0] - b[0] * c[2])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
        *volumes.entry(find(&mut groups, number)).or_insert(0.0) += six / 6.0;
    }
    let mut volumes: Vec<f64> = volumes.into_values().collect();
    volumes.sort_by(|a, b| b.total_cmp(a));
    volumes
}

/// The reference measures the surface: every square between wood and air.
#[test]
fn the_reference_measures_the_surface() {
    let area = |stock: GBox, cuts: &[GBox]| Reference::after(&stock, cuts).filled.area();
    // A box 2 x 3 x 4: 2 x (2 x 3 + 3 x 4 + 2 x 4) = 2 x 26 = 52.
    assert_eq!(area(b([0, 0, 0], [2, 3, 4]), &[]), 52);
    // A 4 x 4 x 4 block: 6 x 16 = 96. With a 1 x 1 hole right through along
    // Z it loses 1 at each end and gains four walls of 1 x 4: 96 - 2 + 16.
    let block = b([0, 0, 0], [4, 4, 4]);
    assert_eq!(area(block, &[]), 96);
    assert_eq!(area(block, &[b([1, 1, 0], [2, 2, 4])]), 110);
    // With a closed 2 x 2 x 2 hollow: 96 + 6 x 4 = 120.
    assert_eq!(area(block, &[b([1, 1, 1], [3, 3, 3])]), 120);
    // A tile 4 x 4 x 1 with two opposite quarters removed leaves two pieces
    // of 2 x 2 x 1, each 2 x (4 + 2 + 2) = 16: 32. The edge they share has
    // no area.
    let tile = b([0, 0, 0], [4, 4, 1]);
    let quarters = [b([0, 0, 0], [2, 2, 1]), b([2, 2, 0], [4, 4, 1])];
    assert_eq!(area(tile, &quarters), 32);
    // Nothing left: no surface.
    assert_eq!(area(block, &[block]), 0);

    // In millimetres: the reference of a box of 64 x 64 x 64 steps is one
    // cubic inch with six square inches of surface, 6 x 645.16 = 3,870.96.
    let inch = Reference::after(&b([0, 0, 0], [64, 64, 64]), &[]);
    assert_eq!(
        (inch.volume_mm3, inch.area_mm2, inch.cells()),
        (16_387.064, 3_870.96, 1)
    );
    assert_eq!(AREA_RULE, 1e-9);
}

/// The six unit cubes round a closed middle cell, and the cup and its lid,
/// of the examiners' report: the two hand cases of the amended rule. In
/// units of `unit` grid steps.
fn six_cubes(unit: i64) -> (GBox, Vec<GBox>) {
    let u = |min: [i64; 3], max: [i64; 3]| b(min.map(|n| n * unit), max.map(|n| n * unit));
    let cuts = vec![
        u([1, 1, 1], [2, 2, 2]),
        u([0, 0, 0], [3, 1, 1]),
        u([0, 0, 0], [1, 3, 1]),
        u([0, 0, 0], [1, 1, 3]),
        u([0, 0, 2], [3, 1, 3]),
        u([0, 0, 2], [1, 3, 3]),
        u([0, 2, 0], [1, 3, 3]),
        u([0, 2, 0], [3, 3, 1]),
        u([2, 0, 0], [3, 3, 1]),
        u([2, 0, 0], [3, 1, 3]),
        u([0, 2, 2], [3, 3, 3]),
        u([2, 0, 2], [3, 3, 3]),
        u([2, 2, 0], [3, 3, 3]),
    ];
    (u([0, 0, 0], [3, 3, 3]), cuts)
}

fn cup_and_lid(unit: i64) -> (GBox, Vec<GBox>) {
    let u = |min: [i64; 3], max: [i64; 3]| b(min.map(|n| n * unit), max.map(|n| n * unit));
    let cuts = vec![
        u([1, 1, 1], [2, 2, 2]),
        u([0, 0, 2], [3, 1, 3]),
        u([0, 2, 2], [3, 3, 3]),
        u([0, 1, 2], [1, 2, 3]),
        u([2, 1, 2], [3, 2, 3]),
    ];
    (u([0, 0, 0], [3, 3, 3]), cuts)
}

/// The shells of a solid with a pairing given for each unit segment of a
/// four-way edge.
#[test]
fn the_reference_counts_shells_with_a_pairing_for_each_segment() {
    use Pairing::{AroundAir, AroundWood, Both};

    // No four-way edge: nothing to give, and one count.
    let plain = Reference::after(&b([0, 0, 0], [4, 4, 4]), &[b([1, 1, 1], [3, 3, 3])]);
    assert!(plain.four_way.is_empty());
    assert_eq!(plain.filled.shells_as(&[]), 2);

    // The tile with two opposite quarters removed. The pieces left are
    // [2,4] x [0,2] and [0,2] x [2,4]; they share the edge x = 2, y = 2
    // from z = 0 to z = 1: one unit segment along Z, in the second plane
    // across X and the second across Y, starting in the first plane across
    // Z. The wood is not in the low-low quarter, which was removed.
    let tile = b([0, 0, 0], [4, 4, 1]);
    let quarters = [b([0, 0, 0], [2, 2, 1]), b([2, 2, 0], [4, 4, 1])];
    let two = Reference::after(&tile, &quarters);
    assert_eq!(
        two.four_way,
        [FourWay {
            along: 2,
            line: [1, 1],
            from: 0,
            wood_low_low: false
        }]
    );
    // Round the wood each piece is its own shell: 2. Round the air the
    // surface runs from one piece into the other: 1. Both ways: 1.
    assert_eq!(two.filled.shells_as(&[AroundWood]), 2);
    assert_eq!(two.filled.shells_as(&[AroundAir]), 1);
    assert_eq!(two.filled.shells_as(&[Both]), 1);
    assert_eq!((two.shells_around_wood, two.shells_around_air), (2, 1));

    // The same tile twice as thick, with a box beside it that puts a plane
    // at z = 1: the edge is now two unit segments. One of them paired round
    // the air is enough to join the two pieces.
    let thick = b([0, 0, 0], [4, 4, 2]);
    let thick_quarters = [
        b([0, 0, 0], [2, 2, 2]),
        b([2, 2, 0], [4, 4, 2]),
        b([5, 0, 0], [6, 4, 1]),
    ];
    let split = Reference::after(&thick, &thick_quarters);
    assert_eq!(split.four_way.len(), 2);
    assert_eq!(split.filled.shells_as(&[AroundWood, AroundWood]), 2);
    assert_eq!(split.filled.shells_as(&[AroundWood, AroundAir]), 1);
    assert_eq!(split.filled.shells_as(&[AroundAir, AroundWood]), 1);
    assert_eq!(split.filled.shells_as(&[AroundAir, AroundAir]), 1);

    // Six unit cubes round a closed middle cell. 27 - 1 - 20 = 6 of volume;
    // every cube has all six faces bare: 36 of area. Each of the middle
    // cell's 12 edges has two cubes, the middle cell and the open air round
    // it: 12 unit segments.
    //   All round the wood: six cubes, six shells.
    //   All round the air: the middle cell's six walls are one shell, and
    //   the 30 other faces run from cube to cube round the outside: 2.
    //   One segment round the air and eleven round the wood: the two cubes
    //   at that edge are joined through it, the others are not: 5.
    let (stock, cuts) = six_cubes(1);
    let cubes = Reference::after(&stock, &cuts);
    assert_eq!((cubes.filled.volume(), cubes.filled.area()), (6, 36));
    assert_eq!(cubes.four_way.len(), 12);
    assert_eq!((cubes.shells_around_wood, cubes.shells_around_air), (6, 2));
    let mut one_round_the_air = vec![AroundWood; 12];
    one_round_the_air[0] = AroundAir;
    assert_eq!(cubes.filled.shells_as(&one_round_the_air), 5);

    // The cup and its lid. Volume 27 - 1 - 8 = 18. Area: flat squares 9
    // under the cup, 1 the floor of the hollow, 8 the rim and 1 between the
    // hollow and the lid, 1 on top of the lid: 20; upright squares 12 round
    // the bottom layer, 12 + 4 round and inside the middle one, 4 round the
    // lid: 32. 52 in all. The lid stands on the four edges of the hollow's
    // top: 4 unit segments.
    //   All round the wood: the cup, with the hollow's walls reached over
    //   its rim, and the lid: 2.
    //   All round the air: the hollow closed by the lid's underside, and
    //   everything else: 2.
    //   One round the wood and three round the air: the hollow's walls reach
    //   the rim over that one edge, and the rim reaches the lid's sides
    //   over the other three, so everything is one shell: 1.
    let (stock, cuts) = cup_and_lid(1);
    let cup = Reference::after(&stock, &cuts);
    assert_eq!((cup.filled.volume(), cup.filled.area()), (18, 52));
    assert_eq!(cup.four_way.len(), 4);
    assert_eq!((cup.shells_around_wood, cup.shells_around_air), (2, 2));
    assert_eq!(
        cup.filled
            .shells_as(&[AroundWood, AroundAir, AroundAir, AroundAir]),
        1
    );
}

/// What touches what, on solids small enough to see: the eight classes of
/// the census of corpus 3.
#[test]
fn the_reference_says_what_touches_what() {
    let contacts = |stock: GBox, cuts: &[GBox]| Reference::after(&stock, cuts).filled.contacts();
    let only = |classes: &[usize]| {
        let mut flags = [false; 8];
        classes.iter().for_each(|class| flags[*class] = true);
        flags
    };
    assert_eq!(Contacts::CLASSES.len(), 8);
    let block = b([0, 0, 0], [5, 5, 5]);
    let hollow = b([1, 1, 1], [2, 2, 2]);

    // A plain block: one piece and nothing else.
    let plain = contacts(block, &[]);
    assert_eq!(
        (plain.pieces, plain.hollows, plain.four_way, plain.classes),
        (1, 0, 0, only(&[]))
    );
    // 0: a closed hollow that touches no other air.
    let alone = contacts(block, &[hollow]);
    assert_eq!(
        (alone.pieces, alone.hollows, alone.classes),
        (1, 1, only(&[0]))
    );
    // A pocket open in a face is no hollow.
    assert_eq!(contacts(block, &[b([1, 1, 0], [2, 2, 2])]).hollows, 0);
    // 1: the hollow and a slot from the face x = 5 that share the edge
    //    x = 2, y = 2 from z = 1 to z = 2.
    let slot = contacts(block, &[hollow, b([2, 2, 1], [5, 3, 2])]);
    assert_eq!(
        (slot.hollows, slot.four_way, slot.classes),
        (1, 1, only(&[1]))
    );
    // 2: the same slot one cell higher, sharing only the corner (2, 2, 2).
    let higher = contacts(block, &[hollow, b([2, 2, 2], [5, 3, 3])]);
    assert_eq!(
        (higher.hollows, higher.four_way, higher.classes),
        (1, 0, only(&[2]))
    );
    // 3: two hollows that share that edge. 4: that corner only.
    let second = contacts(block, &[hollow, b([2, 2, 1], [3, 3, 2])]);
    assert_eq!((second.hollows, second.classes), (2, only(&[3])));
    let across = contacts(block, &[hollow, b([2, 2, 2], [3, 3, 3])]);
    assert_eq!((across.hollows, across.classes), (2, only(&[4])));
    // 5: the tile's two quarters, on one edge.
    let tile = b([0, 0, 0], [4, 4, 1]);
    let quarters = contacts(tile, &[b([0, 0, 0], [2, 2, 1]), b([2, 2, 0], [4, 4, 1])]);
    assert_eq!(
        (quarters.pieces, quarters.four_way, quarters.classes),
        (2, 1, only(&[5]))
    );
    // 6: two unit cubes of a 2 x 2 x 2 block, at one corner.
    let six = [
        b([1, 0, 0], [2, 1, 1]),
        b([0, 1, 0], [1, 2, 1]),
        b([1, 1, 0], [2, 2, 1]),
        b([0, 0, 1], [1, 1, 2]),
        b([1, 0, 1], [2, 1, 2]),
        b([0, 1, 1], [1, 2, 2]),
    ];
    let corner = contacts(b([0, 0, 0], [2, 2, 2]), &six);
    assert_eq!(
        (corner.pieces, corner.four_way, corner.classes),
        (2, 0, only(&[6]))
    );
    // 7: the cup and its lid. The lid and the cup are two pieces on an edge
    //    (5), the hollow touches the open air along those edges (1), and
    //    round each of the four lie two pieces and two airs (7).
    let (stock, cuts) = cup_and_lid(1);
    let cup = contacts(stock, &cuts);
    assert_eq!(
        (cup.pieces, cup.hollows, cup.four_way, cup.classes),
        (2, 1, 4, only(&[1, 5, 7]))
    );
    // And the six cubes: six pieces, one hollow, twelve such edges. Cubes
    // on opposite sides of the middle cell do not touch at all.
    let (stock, cuts) = six_cubes(1);
    let cubes = contacts(stock, &cuts);
    assert_eq!(
        (cubes.pieces, cubes.hollows, cubes.four_way, cubes.classes),
        (6, 1, 12, only(&[1, 5, 7]))
    );
}

/// A mesh measured from its triangles alone: area, how many times it winds
/// round a point, and where it was before a move.
#[test]
fn a_mesh_is_measured_from_its_triangles() {
    // A box 2 x 3 x 4 mm has 52 mm2 of surface.
    let boxed = cuboid_mesh([0.0, 0.0, 0.0], [2.0, 3.0, 4.0]).unwrap();
    assert_eq!(area(&boxed), 52.0);
    assert_eq!(area(&Mesh::default()), 0.0);
    // Facing either way, and twice over: area has no sign.
    assert_eq!(area(&facing_inwards(&boxed)), 52.0);
    assert_eq!(area(&together(&[boxed.clone(), boxed.clone()])), 104.0);

    // Inside once, outside not at all; inside out, minus once; two boxes on
    // one another, twice. A point in a face or on an edge cannot be told.
    let inside = [1.0, 1.5, 2.0];
    let winding = Winding::of(&boxed);
    assert_eq!(winding.round(inside), Some(1));
    for outside in [
        [-1.0, 1.5, 2.0],
        [3.0, 1.5, 2.0],
        [1.0, -0.5, 2.0],
        [1.0, 3.5, 2.0],
        [1.0, 1.5, -2.0],
        [1.0, 1.5, 4.5],
        [-5.0, -5.0, -5.0],
    ] {
        assert_eq!(winding.round(outside), Some(0), "{outside:?}");
    }
    assert_eq!(Winding::of(&facing_inwards(&boxed)).round(inside), Some(-1));
    assert_eq!(
        Winding::of(&together(&[boxed.clone(), boxed.clone()])).round(inside),
        Some(2)
    );
    assert_eq!(Winding::of(&Mesh::default()).round(inside), Some(0));
    assert_eq!(winding.round([2.0, 1.5, 2.0]), None, "in a face");
    assert_eq!(winding.round([0.0, 0.0, 2.0]), None, "on an edge");
    assert_eq!(winding.round([0.0, 0.0, 0.0]), None, "at a corner");
    // A thousandth of a nanometre inside a face is inside.
    assert_eq!(winding.round([2.0 - 1e-9, 1.5, 2.0]), Some(1));
    assert_eq!(winding.round([2.0 + 1e-9, 1.5, 2.0]), Some(0));

    // A grid of points in and round the box, each against plain
    // comparison: a ray that grazed an edge or a corner would show here.
    let mut points = 0;
    for i in 0..9 {
        for j in 0..9 {
            for k in 0..9 {
                let at = [
                    f64::from(i) * 0.5 - 1.25,
                    f64::from(j) * 0.5 - 0.75,
                    f64::from(k) * 0.75 - 1.125,
                ];
                let wood = (0.0..2.0).contains(&at[0])
                    && (0.0..3.0).contains(&at[1])
                    && (0.0..4.0).contains(&at[2]);
                assert_eq!(winding.round(at), Some(i32::from(wood)), "{at:?}");
                points += 1;
            }
        }
    }
    assert_eq!(points, 729);

    // Moved and moved back: a quarter turn about Z takes (x, y, z) to
    // (-y, x, z), and the shift adds (10, 20, 30).
    let rigid = RigidMm {
        rotation: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        translation: [10.0, 20.0, 30.0],
    };
    let moved = Mesh {
        positions: boxed.positions.iter().map(|at| rigid.apply(*at)).collect(),
        triangles: boxed.triangles.clone(),
    };
    assert!(moved.positions.contains(&[7.0, 22.0, 34.0]), "(2, 3, 4)");
    assert_eq!(moved_back(&moved, &rigid).positions, boxed.positions);
}

/// The one four-way segment of the tile's two quarters, and the one of two
/// closed hollows on an edge inside a block.
fn pieces_on_an_edge() -> (Reference, GBox, GBox) {
    let tile = b([0, 0, 0], [4, 4, 1]);
    let quarters = [b([0, 0, 0], [2, 2, 1]), b([2, 2, 0], [4, 4, 1])];
    (
        Reference::after(&tile, &quarters),
        b([2, 0, 0], [4, 2, 1]),
        b([0, 2, 0], [2, 4, 1]),
    )
}

/// The index of the corner of `mesh` at a place given in grid steps, among
/// the corners from `from` on.
fn corner_at(mesh: &Mesh, from: usize, steps: [i64; 3]) -> u32 {
    let at = steps.map(step_mm);
    (from..mesh.positions.len())
        .find(|index| mesh.positions[*index] == at)
        .unwrap() as u32
}

/// The triangle of `mesh` that lies in the plane `axis = steps` and has the
/// corners `p` and `q`.
fn triangle_in_plane(mesh: &Mesh, axis: usize, steps: i64, p: u32, q: u32) -> usize {
    let found: Vec<usize> = (0..mesh.triangles.len())
        .filter(|number| {
            let triangle = mesh.triangles[*number];
            triangle.contains(&p)
                && triangle.contains(&q)
                && triangle
                    .iter()
                    .all(|index| mesh.positions[*index as usize][axis] == step_mm(steps))
        })
        .collect();
    assert_eq!(found.len(), 1, "one triangle of a box's face has each side");
    found[0]
}

/// The two quarters of the tile as two boxes, with the sheets joined
/// straight through the edge they share: the face of each box in the plane
/// x = 2 joined to the other's, and the same in the plane y = 2.
fn straight_through() -> (Reference, Mesh) {
    let (reference, one, other) = pieces_on_an_edge();
    let mut mesh = together(&[box_mesh(&one), box_mesh(&other)]);
    let (p_one, q_one) = (
        corner_at(&mesh, 0, [2, 2, 0]),
        corner_at(&mesh, 0, [2, 2, 1]),
    );
    let (p_other, q_other) = (
        corner_at(&mesh, 8, [2, 2, 0]),
        corner_at(&mesh, 8, [2, 2, 1]),
    );
    // The first box's face in y = 2 takes the second box's two corners, and
    // the second box's face in x = 2 takes the first's.
    let in_y = triangle_in_plane(&mesh, 1, 2, p_one, q_one);
    let in_x = triangle_in_plane(&mesh, 0, 2, p_other, q_other);
    for (triangle, from, to) in [
        (in_y, [p_one, q_one], [p_other, q_other]),
        (in_x, [p_other, q_other], [p_one, q_one]),
    ] {
        for index in &mut mesh.triangles[triangle] {
            if *index == from[0] {
                *index = to[0];
            } else if *index == from[1] {
                *index = to[1];
            }
        }
    }
    (reference, mesh)
}

/// The pairing at a four-way segment is read from the mesh, on meshes whose
/// pairing is known because they were put together by hand.
#[test]
fn the_pairing_is_read_from_the_mesh() {
    use Pairing::AroundWood;
    assert_eq!(SNAP_MM, 1e-9);
    let judge = |reference: &Reference, mesh: Mesh| {
        let measured = measured_mesh(mesh);
        let stock = mm3(64);
        let judged = against_reference(&measured, reference, stock, None);
        println!(
            "{:?}: {}",
            judged.shown,
            describe(&judged, &measured, reference)
        );
        (judged, measured)
    };

    // Two boxes, each with its own corners: round the wood, by making. Two
    // shells, 2 x 4 = 8 of volume, 32 of area, and the reference has 2
    // shells with that pairing. Clean.
    let (reference, one, other) = pieces_on_an_edge();
    assert_eq!(
        (reference.volume_mm3, reference.area_mm2),
        (mm3(8), mm2(32))
    );
    let two_boxes = together(&[box_mesh(&one), box_mesh(&other)]);
    let planes = [
        vec![0.0, step_mm(2), step_mm(4)],
        vec![0.0, step_mm(2), step_mm(4)],
        vec![0.0, step_mm(1)],
    ];
    assert_eq!(
        pairings_shown(&two_boxes, &planes, &reference.four_way),
        [Shown::Joined(AroundWood)]
    );
    let (judged, measured) = judge(&reference, two_boxes.clone());
    assert!(judged.clean(), "{judged:?}");
    assert_eq!(
        (judged.shown, judged.shells_expected, measured.shells),
        ([1, 0, 0, 0, 0], Some(2), 2)
    );
    assert!(judged.all_around_wood() && !judged.all_around_air());

    // The same with the two corners at each end of the edge made one: all
    // four faces hang on one edge of the mesh. Both pairings at once, and
    // the reference has 1 shell with that, as the mesh has. The mesh is not
    // closed, and that is the fault named.
    let mut welded = two_boxes.clone();
    for (from, to) in [
        (
            corner_at(&welded, 8, [2, 2, 0]),
            corner_at(&welded, 0, [2, 2, 0]),
        ),
        (
            corner_at(&welded, 8, [2, 2, 1]),
            corner_at(&welded, 0, [2, 2, 1]),
        ),
    ] {
        for index in welded.triangles.iter_mut().flatten() {
            if *index == from {
                *index = to;
            }
        }
    }
    let (judged, measured) = judge(&reference, welded);
    assert_eq!(
        (judged.shown, judged.shells_expected, measured.shells),
        ([0, 0, 1, 0, 0], Some(1), 1)
    );
    assert_eq!(
        judged.faults,
        Faults {
            unsound: true,
            ..Faults::default()
        }
    );

    // One of the two boxes alone: two of the four faces have no triangle
    // at the edge. Not joined, which is neither pairing.
    assert_eq!(
        pairings_shown(&box_mesh(&one), &planes, &reference.four_way),
        [Shown::NotJoined]
    );
    // A corner a millionth of a millimetre off its plane is in no plane of
    // the grid: the reading fails and does not guess.
    let mut off = two_boxes.clone();
    let moved = corner_at(&off, 0, [2, 2, 0]) as usize;
    off.positions[moved][0] += 1e-6;
    assert_eq!(
        pairings_shown(&off, &planes, &reference.four_way),
        [Shown::NotJoined]
    );
    // A tenth of the snap distance off, it is read as before.
    let mut near = two_boxes;
    near.positions[moved][0] += SNAP_MM / 10.0;
    assert_eq!(
        pairings_shown(&near, &planes, &reference.four_way),
        [Shown::Joined(AroundWood)]
    );

    // A block 4 x 4 x 4 with two closed unit hollows that share the edge
    // x = 2, y = 2 from z = 1 to z = 2, as the block and the two hollows
    // facing inwards, each with its own corners: round the air, by making.
    // Volume 64 - 2 = 62; area 96 + 2 x 6 = 108; three shells. The
    // reference has 3 with that pairing, and 2 with the hollows' walls
    // joined round the wood.
    let block = b([0, 0, 0], [4, 4, 4]);
    let hollows = [b([1, 1, 1], [2, 2, 2]), b([2, 2, 1], [3, 3, 2])];
    let reference = Reference::after(&block, &hollows);
    assert_eq!(
        (reference.volume_mm3, reference.area_mm2),
        (mm3(62), mm2(108))
    );
    assert_eq!(
        (
            reference.four_way.len(),
            reference.shells_around_wood,
            reference.shells_around_air
        ),
        (1, 2, 3)
    );
    let three = together(&[
        box_mesh(&block),
        facing_inwards(&box_mesh(&hollows[0])),
        facing_inwards(&box_mesh(&hollows[1])),
    ]);
    let (judged, measured) = judge(&reference, three);
    assert!(judged.clean(), "{judged:?}");
    assert_eq!(
        (judged.shown, judged.shells_expected, measured.shells),
        ([0, 1, 0, 0, 0], Some(3), 3)
    );
    assert!(judged.all_around_air());
}

/// Corpus 3 is what the amended plan describes: "one box and 8 box cuts,
/// built to leave closed hollows, and pieces or hollows that touch
/// something along an edge only or at a corner only". From the cuts and the
/// reference alone: no kernel is run here.
///
/// The fixed list has, of its 20 entries: a closed hollow once (1 box); a
/// hollow and a pocket on one edge twice and at one corner twice, two
/// hollows on one edge twice and at one corner twice, two pieces on one
/// edge twice (2 boxes each); two pieces at one corner three times (4
/// boxes); a cup and a lid four times (5 boxes); nothing twice. Each entry
/// comes 10 times in 200 sequences, so the built boxes are
/// 10 x (1 + 10 x 2 + 3 x 4 + 4 x 5) = 10 x 53 = 530 of the 1,600 cuts.
#[test]
fn corpus_3_is_one_box_and_eight_boxes_of_a_lattice() {
    let boxes_of = |what: &str| match what {
        "a closed hollow" => 1,
        "nothing: eight boxes of the lattice" => 0,
        "two pieces at one corner" => 4,
        "a cup and a lid" => 5,
        _ => 2,
    };
    // The class of the census that each is built to leave.
    let class_of = |what: &str| {
        [
            "a closed hollow",
            "a hollow and a pocket on one edge",
            "a hollow and a pocket at one corner",
            "two hollows on one edge",
            "two hollows at one corner",
            "two pieces on one edge",
            "two pieces at one corner",
            "a cup and a lid",
        ]
        .iter()
        .position(|one| *one == what)
    };
    assert_eq!(BUILT.len(), 20);
    assert_eq!(BUILT.iter().map(|what| boxes_of(what)).sum::<usize>(), 53);

    let mut built_cuts = 0;
    for index in 0..200 {
        let sequence = Sequence::draw(3, index);
        let what = BUILT[(index % 20) as usize];
        assert_eq!(
            (sequence.corpus, sequence.index, sequence.cuts.len()),
            (3, index, CUTS)
        );
        // The stock as in corpus 1: centred across the width and the
        // thickness, standing on its end.
        let stock = sequence.stock;
        assert_eq!(
            (stock.min[0], stock.min[1], stock.min[2]),
            (-stock.max[0], -stock.max[1], 0)
        );
        let mut planes = [0, 1, 2].map(|axis| BTreeSet::from([stock.min[axis], stock.max[axis]]));
        let mut built = Vec::new();
        for cut in &sequence.cuts {
            let grid = cut.grid.unwrap();
            for (axis, planes) in planes.iter_mut().enumerate() {
                assert!(
                    stock.min[axis] <= grid.min[axis]
                        && grid.min[axis] < grid.max[axis]
                        && grid.max[axis] <= stock.max[axis],
                    "sequence {index}: a box inside the stock, with a size"
                );
                planes.extend([grid.min[axis], grid.max[axis]]);
            }
            assert_eq!(cut.flush, Shape::Box(in_nm(&grid)));
            assert_eq!(cut.past, Shape::Box(spike::cuts::past(&grid, &stock)));
            match cut.kind {
                Kind::Built => {
                    assert_eq!(cut.variant, what);
                    built.push(grid);
                }
                Kind::Filler => {
                    assert!(["closed in", "open in a face", "right through"].contains(&cut.variant))
                }
                other => panic!("sequence {index}: {other:?} in corpus 3"),
            }
        }
        // Every box lies between planes of one lattice: the two faces of
        // the stock and four planes inside it, across each axis.
        for planes in &planes {
            assert!(planes.len() <= 6, "sequence {index}: {planes:?}");
        }
        assert_eq!(built.len(), boxes_of(what), "sequence {index}: {what}");
        built_cuts += built.len();
        // The built boxes alone, with no other cut, leave what they are
        // named for.
        if let Some(class) = class_of(what) {
            let contacts = Reference::after(&stock, &built).filled.contacts();
            assert!(
                contacts.classes[class],
                "sequence {index}: {what}: {contacts:?}"
            );
        }
    }
    assert_eq!(built_cuts, 530);
}

/// The census of corpus 3, from the reference alone: no kernel is run here.
/// The coordinator's bar: each class of contact in at least 50 of the
/// 200 x 8 = 1,600 states. The generator was settled on this census before
/// the hash was pinned and before a kernel was run on the corpus.
#[test]
fn corpus_3_holds_every_contact_in_at_least_50_states() {
    let census = Exact::census(3, 200);
    println!("{}", census.census_table());
    assert_eq!((census.sequences, census.states), (200, 1_600));
    for (class, [states, sequences]) in Contacts::CLASSES.iter().zip(census.census) {
        assert!(
            states >= 50,
            "{class}: in {states} states of {sequences} sequences"
        );
    }
    assert_eq!(census.built.values().sum::<u64>(), 200);
}

/// What the first run's corpus held, by the same census, to show that the
/// census counts what the examiners counted with their own code: 78 states
/// of corpus 1 in which the two pairings give different counts, and 1,198
/// states with nothing left. No kernel is run.
///
/// Not part of `just check`, because the 8,000 references take three
/// minutes in a build without optimisation. The whole run prints the same
/// two numbers in its table. To run this one:
/// `cargo test -p kerf-geom --test kernel_spike -- --ignored the_census_of_corpus_1`.
#[test]
#[ignore = "three minutes without optimisation; the whole run prints the same numbers"]
fn the_census_of_corpus_1_is_what_the_examiners_counted() {
    let census = Exact::census(1, 1000);
    println!("{}", census.census_table());
    assert_eq!(census.states, 8_000);
    assert_eq!((census.turning_states, census.empty_states), (78, 1_198));
}

/// Base A for the planted faults: a board 16 x 8 x 4 steps with a notch
/// 4 x 4 through its corner and a pocket 4 x 4 x 2 sunk into its top.
///
/// Volume: 512 - 64 - 32 = 416. Area: the board has
/// 2 x (16 x 8 + 8 x 4 + 16 x 4) = 448. The notch takes 16 from the top, 16
/// from the bottom, 16 from the end and 16 from the side, and adds two walls
/// of 16: 448 - 64 + 32 = 416. The pocket takes 16 from the top and adds a
/// floor of 16 and four walls of 4 x 2: 416 - 16 + 16 + 32 = 448.
///
/// The reference's planes are x = 0, 4, 9, 13, 16; y = 0, 2, 4, 6, 8;
/// z = 0, 2, 4: 4 x 4 x 2 = 32 cells. The notch is 1 x 2 x 2 = 4 of them
/// and the pocket 1 x 2 x 1 = 2, so 6 are air and 26 are wood. Nothing
/// touches along an edge only: there is no four-way edge and one shell.
fn base_a() -> (GBox, [GBox; 2]) {
    (
        b([0, 0, 0], [16, 8, 4]),
        [b([0, 0, 0], [4, 4, 4]), b([9, 2, 2], [13, 6, 4])],
    )
}

fn judge_planted(
    what: &str,
    reference: &Reference,
    stock_mm3: f64,
    mesh: Mesh,
) -> (Judged, String) {
    let measured = measured_mesh(mesh);
    let judged = against_reference(&measured, reference, stock_mm3, None);
    let words = describe(&judged, &measured, reference);
    println!(
        "   {what}: {}",
        if words.is_empty() { "clean" } else { &words }
    );
    (judged, words)
}

fn area_of(mesh: &Mesh, triangle: usize) -> f64 {
    area(&Mesh {
        positions: mesh.positions.clone(),
        triangles: vec![mesh.triangles[triangle]],
    })
}

/// A triangle replaced by three that meet at a new corner beyond one of its
/// sides, in its own plane: `d = a + b - c`. The three cover the triangle
/// once and the far half of the parallelogram `a d b c` twice, once facing
/// each way: a fin of no thickness, lying in the plane of the face and
/// joined to it along `a b`. The mesh stays closed and consistently
/// oriented, with the same shells and the same volume; its area grows by
/// twice the triangle's.
fn with_fin(mesh: &Mesh, triangle: usize) -> Mesh {
    let [a, b, c] = mesh.triangles[triangle];
    let at = |index: u32| mesh.positions[index as usize];
    let d = mesh.positions.len() as u32;
    let mut planted = mesh.clone();
    planted
        .positions
        .push([0, 1, 2].map(|axis| at(a)[axis] + at(b)[axis] - at(c)[axis]));
    planted.triangles[triangle] = [a, b, d];
    planted.triangles.extend([[b, c, d], [c, a, d]]);
    planted
}

/// Two triangles on the same three corners, facing opposite ways: a closed
/// skin of no thickness and no volume, joined to nothing.
fn with_skin(mesh: &Mesh, corners: [[f64; 3]; 3]) -> Mesh {
    let first = mesh.positions.len() as u32;
    let mut planted = mesh.clone();
    planted.positions.extend(corners);
    planted
        .triangles
        .extend([[first, first + 1, first + 2], [first, first + 2, first + 1]]);
    planted
}

/// The harness's own judge can fail: each fault the examiners planted in
/// the first run's rule, planted here in a kernel's own result, and named.
///
/// The numbers are worked on base A (see `base_a`) and are the same for
/// both kernels, because a planted fault does not depend on how the mesh
/// is cut into triangles.
#[test]
fn the_judge_names_every_planted_fault() {
    let (stock, cuts) = base_a();
    let reference = Reference::after(&stock, &cuts);
    let stock_mm3 = mm3(stock.volume());
    assert_eq!(
        (reference.volume_mm3, reference.area_mm2, reference.cells()),
        (mm3(416), mm2(448), 32)
    );
    assert!(reference.four_way.is_empty());
    assert_eq!(reference.shells_around_wood, 1);
    let near = |found: f64, exact: f64| (found - exact).abs() <= 1e-12 * exact;

    for kernel in kernels() {
        println!("{}:", kernel.name());
        let honest = kernel.evaluate(&all_at_once(&stock, &cuts)).unwrap();
        let judge = |what: &str, mesh: Mesh| judge_planted(what, &reference, stock_mm3, mesh);

        // As the kernel gave it: clean, every one of the 32 cells right.
        let (judged, _) = judge("as the kernel gave it", honest.clone());
        assert!(judged.clean(), "{judged:?}");
        assert_eq!(
            (judged.cells, judged.cells_wrong, judged.shells_expected),
            (32, 0, Some(1))
        );

        // 1. Mirrored: x becomes 16 - x, with every triangle turned over so
        //    that the mesh still faces outwards. Volume, area, shells and
        //    soundness are those of the right solid. The notch is now at
        //    x in [12, 16] and the pocket at x in [3, 7]. Cell centres are
        //    at x = 2, 6.5, 11, 14.5; y = 1, 3, 5, 7; z = 1, 3.
        //      The 4 cells of the notch (x = 2; y = 1, 3) are now wood.
        //      The 2 cells of the pocket (x = 11; y = 3, 5; z = 3) are wood.
        //      The 4 cells at x = 14.5; y = 1, 3 are now air.
        //      The 2 cells at x = 6.5; y = 3, 5; z = 3 are now air.
        //    12 cells on the wrong side, and nothing else.
        let mirrored = Mesh {
            positions: honest
                .positions
                .iter()
                .map(|[x, y, z]| [step_mm(16) - x, *y, *z])
                .collect(),
            triangles: facing_inwards(&honest).triangles,
        };
        let (judged, words) = judge("mirrored", mirrored);
        assert_eq!(
            judged.faults,
            Faults {
                position: true,
                ..Faults::default()
            }
        );
        assert_eq!(judged.cells_wrong, 12);
        assert!(words.starts_with("the wood is not where the reference has it: 12 of 32"));

        // 2. Moved 1 m along X. No cell centre is inside it any more: the
        //    26 wood cells are on the wrong side and the 6 air cells are
        //    air still.
        let moved = Mesh {
            positions: honest
                .positions
                .iter()
                .map(|[x, y, z]| [x + 1000.0, *y, *z])
                .collect(),
            triangles: honest.triangles.clone(),
        };
        let (judged, words) = judge("moved 1 m", moved);
        assert_eq!(
            judged.faults,
            Faults {
                position: true,
                ..Faults::default()
            }
        );
        assert_eq!(judged.cells_wrong, 26);
        assert!(words.starts_with("the wood is not where the reference has it: 26 of 32"));

        // 3. A detached skin of no thickness: a triangle with legs of 2
        //    steps, twice, back to back, in the air of the notch half a
        //    step above the bottom. One shell more than the reference's 1,
        //    and 2 x (2 x 2 / 2) = 4 more of area: 452 where there are 448.
        //    It has no volume and winds round nothing.
        let half = step_mm(1) / 2.0;
        let skin =
            [[1, 1], [5, 1], [1, 5]].map(|[x, y]| [f64::from(x) * half, f64::from(y) * half, half]);
        let planted = with_skin(&honest, skin);
        assert!(near(area(&planted), mm2(452)));
        let (judged, words) = judge("a detached skin of no thickness", planted);
        assert_eq!(
            judged.faults,
            Faults {
                shells: true,
                area: true,
                ..Faults::default()
            }
        );
        assert_eq!(judged.shells_expected, Some(1));
        assert!(words.starts_with("2 shells where the reference has 1; area "));

        // 4. A fin of no thickness attached to a face: the first triangle
        //    of the far side, y = 8, with a fin on one of its sides. The
        //    area grows by twice that triangle's, and nothing else changes.
        let far_side = (0..honest.triangles.len())
            .find(|number| {
                honest.triangles[*number].iter().all(|index| {
                    (honest.positions[*index as usize][1] - step_mm(8)).abs() <= SNAP_MM
                }) && area_of(&honest, *number) > 0.0
            })
            .unwrap();
        let planted = with_fin(&honest, far_side);
        assert!(near(
            area(&planted),
            mm2(448) + 2.0 * area_of(&honest, far_side)
        ));
        let (judged, words) = judge("a fin of no thickness attached to a face", planted);
        assert_eq!(
            judged.faults,
            Faults {
                area: true,
                ..Faults::default()
            }
        );
        assert!(words.starts_with("area "));

        // 5. The previous cut's mesh: the board with the notch and without
        //    the pocket. Volume 448 where there is 416; area 416 where
        //    there is 448; the pocket's 2 cells are wood. One shell, sound.
        let previous = kernel.evaluate(&all_at_once(&stock, &cuts[..1])).unwrap();
        let (judged, words) = judge("the previous cut's mesh", previous);
        assert_eq!(
            judged.faults,
            Faults {
                volume: true,
                position: true,
                area: true,
                ..Faults::default()
            }
        );
        assert_eq!(judged.cells_wrong, 2);
        assert!(words.starts_with("volume "));

        // 6. A dropped triangle: the largest one. The mesh is no longer
        //    closed, and its area is short by that triangle's. What a ray
        //    through the hole counts is not asserted.
        let largest = (0..honest.triangles.len())
            .max_by(|one, other| area_of(&honest, *one).total_cmp(&area_of(&honest, *other)))
            .unwrap();
        let mut dropped = honest.clone();
        dropped.triangles.remove(largest);
        let (judged, words) = judge("a dropped triangle", dropped);
        assert!(judged.faults.unsound && judged.faults.area, "{judged:?}");
        assert!(words.starts_with("mesh not sound ("));

        // 7. Flipped winding: every triangle turned over. Still closed and
        //    consistently oriented, with one shell and the right area; the
        //    volume is -416, and each of the 26 wood cells has the mesh
        //    round it -1 times.
        let (judged, words) = judge("flipped winding", facing_inwards(&honest));
        assert_eq!(
            judged.faults,
            Faults {
                inside_out: true,
                volume: true,
                position: true,
                ..Faults::default()
            }
        );
        assert_eq!(judged.cells_wrong, 26);
        assert!(words.starts_with("a solid with a negative volume"));

        // 8. Scaled by 1 + 1e-7 on a small remnant. A block of 64 steps
        //    cut down to the cube [0, 8]^3 at its corner: 512 of 262,144.
        //    The rule for volume allows 1e-9 x 262,144 = 2.62e-4; the scale
        //    adds 512 x 3e-7 = 1.54e-4, which is inside it. That is how the
        //    first rule passed it. The area grows by 2e-7 of itself, which
        //    is 200 times the rule for area. The planes are 0, 8 and 64, so
        //    the 8 cell centres are at 4 or 36 and none changes side.
        let block = b([0, 0, 0], [64, 64, 64]);
        let down_to = [
            b([8, 0, 0], [64, 64, 64]),
            b([0, 8, 0], [8, 64, 64]),
            b([0, 0, 8], [8, 8, 64]),
        ];
        let remnant = Reference::after(&block, &down_to);
        assert_eq!(
            (remnant.volume_mm3, remnant.area_mm2, remnant.cells()),
            (mm3(512), mm2(6 * 64), 8)
        );
        let small = kernel.evaluate(&all_at_once(&block, &down_to)).unwrap();
        let block_mm3 = mm3(block.volume());
        assert!(
            judge_planted(
                "the remnant as the kernel gave it",
                &remnant,
                block_mm3,
                small.clone()
            )
            .0
            .clean()
        );
        let scaled = Mesh {
            positions: small
                .positions
                .iter()
                .map(|at| at.map(|value| value * (1.0 + 1e-7)))
                .collect(),
            triangles: small.triangles.clone(),
        };
        let (judged, words) = judge_planted(
            "scaled by 1 + 1e-7 on a small remnant",
            &remnant,
            block_mm3,
            scaled,
        );
        assert_eq!(
            judged.faults,
            Faults {
                area: true,
                ..Faults::default()
            }
        );
        assert_eq!((judged.cells, judged.cells_wrong), (8, 0));
        assert!(words.ends_with("(+2.000e-7 of it)"), "{words}");
    }

    // 9. A straight-through pairing at a four-way edge: two boxes that
    //    share an edge, with each face at the edge joined to the face
    //    opposite. No kernel is involved. The reading names it; the mesh is
    //    also not closed, because a sheet cannot run straight through for
    //    the length of one edge only. No shell count is held against it:
    //    there is no pairing to count with. The triangles are where they
    //    were, so volume, area and every cell are right.
    let (reference, mesh) = straight_through();
    let (judged, words) = judge_planted(
        "a straight-through pairing at a four-way edge",
        &reference,
        mm3(16),
        mesh,
    );
    assert_eq!(
        judged.faults,
        Faults {
            unsound: true,
            pairing: true,
            ..Faults::default()
        }
    );
    assert_eq!(
        (judged.shown, judged.shells_expected),
        ([0, 0, 0, 1, 0], None)
    );
    assert!(words.contains(
        "neither pairing at a four-way edge: of 1 unit segments, a sheet runs straight through at 1"
    ));
}

/// The fin and the skin on a mesh made by hand, where the areas are whole
/// numbers: a cube of 64 steps has 6 x 4,096 = 24,576 of area in twelve
/// triangles of 2,048 each. A fin on any of them adds 2 x 2,048: 28,672.
/// The skin of the test above adds 4: 24,580.
#[test]
fn a_fin_and_a_skin_have_area_and_no_volume() {
    let cube = b([0, 0, 0], [64, 64, 64]);
    let reference = Reference::after(&cube, &[]);
    let honest = box_mesh(&cube);
    for triangle in 0..12 {
        let planted = with_fin(&honest, triangle);
        let measured = measured_mesh(planted);
        assert!(measured.closed && measured.oriented && measured.finite);
        assert_eq!((measured.shells, measured.triangles), (1, 14));
        assert_eq!(measured.area_mm2, mm2(28_672), "triangle {triangle}");
        assert!((measured.volume_mm3 - mm3(262_144)).abs() <= 1e-9);
        let judged = against_reference(&measured, &reference, mm3(262_144), None);
        assert_eq!(
            judged.faults,
            Faults {
                area: true,
                ..Faults::default()
            }
        );
    }
    let half = step_mm(1) / 2.0;
    let skin =
        [[1, 1], [5, 1], [1, 5]].map(|[x, y]| [f64::from(x) * half, f64::from(y) * half, -half]);
    let measured = measured_mesh(with_skin(&honest, skin));
    assert!(measured.closed && measured.oriented);
    assert_eq!(measured.shells, 2);
    assert!((measured.area_mm2 - mm2(24_580)).abs() <= 1e-9);
    assert!((measured.volume_mm3 - mm3(262_144)).abs() <= 1e-9);
}

/// The two hand cases of the examiners' report, on both kernels, as one
/// difference and one cut at a time, in units of 1/4 in (16 grid steps).
///
/// The rule asks that each comes out clean: the mesh's shells are the
/// reference's with the pairings the mesh itself shows. Which pairing a
/// kernel shows is its own business; the numbers below are what the
/// examiners saw, and the hand arithmetic says what each pairing must then
/// give (see `the_reference_counts_shells_with_a_pairing_for_each_segment`):
///
/// Six cubes round a closed middle cell, 12 four-way segments. Round the
/// wood: six shells of one cube each. Round the air: two shells, the outer
/// one holding the six cubes and the middle cell, 7, and the middle cell's
/// walls facing inwards, -1.
///
/// The cup and its lid, 4 segments, 18 in all. Round the wood: the cup, 17,
/// and the lid, 1. Round the air: everything with the hollow filled, 19,
/// and the hollow, -1.
#[test]
fn the_two_hand_cases_come_out_clean_on_both_kernels() {
    /// What the examiners saw of one result: the pairing it shows at every
    /// segment, and the volume of each shell in units, the largest first.
    type Seen = (usize, &'static [f64]);
    /// A case: its name, the stock and the cuts, the unit segments of its
    /// four-way edges, and what was seen by kernel, then by tree shape.
    type Case = (&'static str, (GBox, Vec<GBox>), usize, [[Seen; 2]; 2]);
    const WOOD: usize = 0;
    const AIR: usize = 1;
    let unit = 16;
    let unit_mm3 = mm3(unit * unit * unit);
    let seen: [Case; 2] = [
        (
            "six cubes round a closed cell",
            six_cubes(unit),
            12,
            [
                [(WOOD, &[1.0; 6]), (AIR, &[7.0, -1.0])],
                [(AIR, &[7.0, -1.0]), (AIR, &[7.0, -1.0])],
            ],
        ),
        (
            "a cup and its lid",
            cup_and_lid(unit),
            4,
            [
                [(WOOD, &[17.0, 1.0]), (AIR, &[19.0, -1.0])],
                [(AIR, &[19.0, -1.0]), (AIR, &[19.0, -1.0])],
            ],
        ),
    ];
    let mut watchdog = Watchdog::start(HANG_AFTER);
    let kernels = kernels();
    assert_eq!(
        kernels
            .iter()
            .map(|kernel| kernel.name())
            .collect::<Vec<_>>(),
        ["manifold", "boolmesh"]
    );
    for (name, (stock, cuts), segments, by_kernel) in seen {
        let reference = Reference::after(&stock, &cuts);
        let stock_mm3 = mm3(stock.volume());
        assert_eq!(reference.four_way.len(), segments);
        for (kernel, by_tree) in kernels.iter().zip(by_kernel) {
            let trees = [
                ("as one difference", all_at_once(&stock, &cuts)),
                ("one cut at a time", one_at_a_time(&stock, &cuts)),
            ];
            for ((shape, tree), (pairing, volumes)) in trees.iter().zip(by_tree) {
                let what = format!("{name}, {shape}, {}", kernel.name());
                let measured = measure(&mut watchdog, kernel.as_ref(), &what, tree);
                let judged = against_reference(&measured, &reference, stock_mm3, None);
                let shells = shell_volumes(&measured.mesh);
                println!(
                    "{what}: {} shells {:?}, pairings shown {:?}: {}",
                    measured.shells,
                    shells
                        .iter()
                        .map(|volume| (volume / unit_mm3).round())
                        .collect::<Vec<_>>(),
                    judged.shown,
                    describe(&judged, &measured, &reference)
                );
                // The rule.
                assert!(judged.clean(), "{what}: {judged:?}");
                assert_eq!(judged.shells_expected, Some(measured.shells), "{what}");
                // What the examiners saw.
                let mut shown = [0; 5];
                shown[pairing] = segments;
                assert_eq!(judged.shown, shown, "{what}");
                assert_eq!(measured.shells, volumes.len(), "{what}");
                assert_eq!(shells.len(), volumes.len(), "{what}");
                for (found, units) in shells.iter().zip(volumes) {
                    assert!(
                        (found - units * unit_mm3).abs() <= VOLUME_RULE * stock_mm3,
                        "{what}: a shell of {found} mm3 where {units} units were seen"
                    );
                }
            }
        }
    }
}

/// A result with made-up numbers, for the part of the rule that needs only
/// numbers.
fn made_up(class: Class, shells: usize, volume_mm3: f64, rounding_mm3: f64) -> Measured {
    Measured {
        class,
        closed: true,
        oriented: true,
        finite: true,
        shells,
        zero_area: 3,
        triangles: 40,
        volume_mm3,
        rounding_mm3,
        area_mm2: 0.0,
        message: None,
        seconds: 0.0,
        bits: 0,
        mesh: Mesh::default(),
    }
}

/// The measure before the measured: made-up results against made-up
/// numbers, so that a bad row cannot pass for a clean one.
#[test]
fn a_result_is_judged_by_the_plans_numbers() {
    // A stock of 1,000,000 mm3 allows 1e-3 mm3.
    let stock = 1_000_000.0;
    let judged = |measured: &Measured| by_the_numbers(measured, Class::Solid, 5_000.0, stock);
    let result = |volume_mm3: f64| made_up(Class::Solid, 2, volume_mm3, 0.0);
    assert!(
        judged(&result(5_000.0)).clean(),
        "zero-area triangles are not a fault"
    );
    assert!(judged(&result(5_000.000_9)).clean());
    for volume in [5_000.001_1, 4_999.998_9, f64::NAN] {
        assert_eq!(
            judged(&result(volume)),
            Faults {
                volume: true,
                ..Faults::default()
            }
        );
    }
    for flaw in 0..3 {
        let mut broken = result(5_000.0);
        match flaw {
            0 => broken.closed = false,
            1 => broken.oriented = false,
            _ => broken.finite = false,
        }
        assert_eq!(
            judged(&broken),
            Faults {
                unsound: true,
                ..Faults::default()
            }
        );
    }
    let nothing = made_up(Class::Empty, 0, 0.0, 0.0);
    assert_eq!(
        judged(&nothing),
        Faults {
            class: true,
            volume: true,
            ..Faults::default()
        }
    );
    let error = Measured {
        message: Some("no".to_owned()),
        ..made_up(Class::Error, 0, 0.0, 0.0)
    };
    assert_eq!(
        judged(&error),
        Faults {
            no_answer: true,
            ..Faults::default()
        }
    );
    assert!(by_the_numbers(&nothing, Class::Empty, 0.0, stock).clean());
    assert!(!by_the_numbers(&error, Class::Empty, 0.0, stock).clean());

    // Against a reference with nothing left, by the whole rule: an empty
    // answer is clean, with no shell, no area and every cell air.
    let block = b([0, 0, 0], [4, 4, 4]);
    let gone = Reference::after(&block, &[block]);
    assert_eq!(
        (gone.class(), gone.area_mm2, gone.shells_around_wood),
        (Class::Empty, 0.0, 0)
    );
    let empty = measured_mesh(Mesh::default());
    let judged = against_reference(&empty, &gone, mm3(64), None);
    assert!(judged.clean(), "{judged:?}");
    assert_eq!((judged.cells, judged.cells_wrong), (1, 0));
    // The block itself where nothing should be left: a solid where the
    // reference is empty, the wrong volume, a shell, its one cell wood, and
    // an area where there is none.
    let whole = measured_mesh(box_mesh(&block));
    assert_eq!(
        against_reference(&whole, &gone, mm3(64), None).faults,
        Faults {
            class: true,
            volume: true,
            shells: true,
            position: true,
            area: true,
            ..Faults::default()
        }
    );
}

/// The table's columns for four-way edges count what the judge read.
///
/// The tile's two quarters as two boxes: clean, one state with a four-way
/// edge, paired round the wood at its one unit segment; the grid has
/// 2 x 2 x 1 = 4 cells. Then the straight-through mesh: not clean, and
/// counted under "neither pairing".
#[test]
fn the_tally_counts_pairings_cells_and_area() {
    let (reference, one, other) = pieces_on_an_edge();
    let mut tally = Tally::default();
    let two_boxes = measured_mesh(together(&[box_mesh(&one), box_mesh(&other)]));
    let judged = against_reference(&two_boxes, &reference, mm3(16), None);
    spike::table::count_for_test(&mut tally, &judged, &two_boxes, &reference);
    assert_eq!((tally.states, tally.clean), (1, 1));
    assert_eq!(
        (tally.four_way, tally.segments),
        ([1, 0, 0, 0], [1, 0, 0, 0, 0])
    );
    assert_eq!((tally.cells, tally.cells_wrong), (4, 0));
    assert!(tally.worst_area <= 1e-15);

    let (reference, mesh) = straight_through();
    let through = measured_mesh(mesh);
    let judged = against_reference(&through, &reference, mm3(16), None);
    spike::table::count_for_test(&mut tally, &judged, &through, &reference);
    assert_eq!((tally.states, tally.clean), (2, 1));
    assert_eq!((tally.pairing, tally.unsound, tally.shells), (1, 1, 0));
    assert_eq!(
        (tally.four_way, tally.segments),
        ([1, 0, 0, 1], [1, 0, 0, 1, 0])
    );

    // Two kernels' results agree, where there is a reference, if each has
    // the reference's shells with its own pairings: two boxes (2 shells,
    // round the wood) and the same solid as one shell that goes round the
    // air at the edge would agree. Here the second is the straight-through
    // mesh, which is not sound: no agreement.
    let clean = (
        &two_boxes,
        &against_reference(&two_boxes, &reference, mm3(16), None),
    );
    assert!(disagreement_by_reference(clean, clean, mm3(16)).is_none());
    assert!(
        disagreement_by_reference(clean, (&through, &judged), mm3(16))
            .is_some_and(|reason| reason.starts_with("a mesh is not sound"))
    );
    // And a mesh whose shells are not the reference's with its own
    // pairings: the two boxes and a detached skin, three shells for two.
    let skin = [[0.1, 0.1, -1.0], [0.2, 0.1, -1.0], [0.1, 0.2, -1.0]];
    let extra = measured_mesh(with_skin(&two_boxes.mesh, skin));
    let judged = against_reference(&extra, &reference, mm3(16), None);
    assert!(judged.faults.shells);
    assert!(
        disagreement_by_reference(clean, (&extra, &judged), mm3(16)).is_some_and(|reason| {
            reason.starts_with("a shell count is not the reference's with that mesh's own pairings")
        })
    );
}

/// A solid with a negative volume is a fault of its own, also where the
/// volume rule alone would let it pass.
///
/// Made-up numbers. The stock is 1,000,000 mm3, so the rule allows
/// 1e-3 mm3. The reference has a sliver of 1e-4 mm3. A result of -1e-10 mm3
/// is 1.000001e-4 away, inside the rule, and sound by the three flags: only
/// its sign is wrong.
#[test]
fn a_solid_with_a_negative_volume_is_a_fault() {
    let stock = 1_000_000.0;
    let judged = |measured: &Measured| by_the_numbers(measured, Class::Solid, 1e-4, stock);
    assert!(judged(&made_up(Class::Solid, 2, 2e-4, 0.0)).clean());
    let inside_out = made_up(Class::Solid, 2, -1e-10, 1e-12);
    assert_eq!(
        judged(&inside_out),
        Faults {
            inside_out: true,
            ..Faults::default()
        }
    );
    // Two results of one solid do not agree if one of them is inside out,
    // however close the volumes.
    let right_way = made_up(Class::Solid, 2, 1e-10, 1e-12);
    assert!(disagreement(&right_way, &right_way, stock).is_none());
    assert!(
        disagreement(&right_way, &inside_out, stock)
            .is_some_and(|reason| reason.starts_with("a solid has a negative volume"))
    );

    // Whether the sign can be depended on: -1e-10 is further below zero
    // than a rounding of 1e-12, and not further than one of 1e-9.
    assert!(inside_out.beyond_rounding());
    assert!(!made_up(Class::Solid, 2, -1e-10, 1e-9).beyond_rounding());
    // An empty result has no inside: volume -0.0 or 0.0, and no fault.
    assert!(!made_up(Class::Empty, 2, -0.0, 0.0).inside_out());

    // The sweep: an intersection of two faces one float step into each
    // other, where nothing is the volume with no offset. The bound here
    // is 1e-3 mm3, so -1e-10 mm3 is inside it by size.
    let touching = sweep::Exact {
        volume_mm3: 0.0,
        shells: 0,
        four_way: 0,
        contact_mm2: 1_000.0,
        stock_mm3: stock,
    };
    for one_step in [sweep::Offset::Steps(1), sweep::Offset::StepsThere(1)] {
        assert_eq!(sweep::outside(&right_way, &touching, one_step, 1e-3), None);
        assert!(
            sweep::outside(&inside_out, &touching, one_step, 1e-3).is_some_and(
                |reason| reason.starts_with("a solid with a negative volume, -1.000e-10 mm3")
            )
        );
    }
}

/// A kernel that only ever says what `0` holds.
struct Says(fn() -> KernelError);

impl Kernel for Says {
    fn name(&self) -> &'static str {
        "says"
    }
    fn evaluate(&self, _: &SolidMm) -> Result<Mesh, KernelError> {
        Err(self.0())
    }
}

fn cannot_hand_back() -> KernelError {
    KernelError::Library {
        kernel: "says",
        message: format!("{HAND_BACK_FAILED}: four faces on an edge"),
    }
}

/// A hand-back that failed is its own class: not an answer, not an error of
/// the kernel. And it is a disagreement: the amended plan's "a result that
/// could not be handed back to its library counts as a disagreement".
#[test]
fn a_hand_back_that_failed_is_a_disagreement() {
    let cube = SolidMm::Cuboid {
        min: [0.0; 3],
        max: [step_mm(1); 3],
    };
    let mut watchdog = Watchdog::start(HANG_AFTER);
    let handed_back = measure(
        &mut watchdog,
        &Says(cannot_hand_back),
        "a made-up hand-back",
        &cube,
    );
    let failed = measure(
        &mut watchdog,
        &Says(|| KernelError::Library {
            kernel: "says",
            message: "the boolean failed".to_owned(),
        }),
        "a made-up failure",
        &cube,
    );
    assert_eq!(
        (handed_back.class, failed.class),
        (Class::HandBack, Class::Error)
    );
    assert!(!handed_back.class.answered());

    let reference = Reference::after(&b([0, 0, 0], [1, 1, 1]), &[]);
    assert_eq!(
        against_reference(&handed_back, &reference, mm3(1), None).faults,
        Faults {
            hand_back: true,
            ..Faults::default()
        }
    );
    assert_eq!(
        against_reference(&failed, &reference, mm3(1), None).faults,
        Faults {
            no_answer: true,
            ..Faults::default()
        }
    );

    // Against a good answer of the same solid, with and without a
    // reference: no agreement, and the reason says why.
    let good = measured_mesh(box_mesh(&b([0, 0, 0], [1, 1, 1])));
    let judged_good = against_reference(&good, &reference, mm3(1), None);
    assert!(judged_good.clean());
    let judged_back = against_reference(&handed_back, &reference, mm3(1), None);
    for reason in [
        disagreement(&good, &handed_back, mm3(1)),
        disagreement(&handed_back, &good, mm3(1)),
        disagreement_by_reference((&good, &judged_good), (&handed_back, &judged_back), mm3(1)),
    ] {
        assert!(reason.is_some_and(|reason| {
            reason.starts_with("a result could not be handed back to its library")
        }));
    }

    // In the table: Manifold beside a kernel that can hand nothing back, on
    // the first sequence of corpus 2. 8 cuts in 2 forms are 16 states; the
    // two agree on none of them, and the condition says no. In the first
    // run such a state was left out of the count and the condition held.
    let [first, _] = kernels();
    let both: [Box<dyn Kernel>; 2] = [first, Box::new(Says(cannot_hand_back))];
    let spike = Spike::run(
        &mut watchdog,
        &both,
        Options {
            corpus_1: 0,
            corpus_2: 1,
            corpus_3: 0,
            sweep: false,
            also: false,
        },
    );
    let agree = spike.kernels_agree_2;
    assert_eq!(
        (
            agree[0].states,
            agree[0].clean,
            agree[1].states,
            agree[1].clean
        ),
        (8, 0, 8, 0)
    );
    let conditions = spike.conditions();
    assert_eq!(conditions.len(), 1, "{conditions:?}");
    assert!(conditions[0].0.starts_with("corpus 2 agrees"));
    assert!(!conditions[0].1 && !spike.every_condition_holds());

    // Where a moved result feeds another operation: a move of anything
    // but a simple shape, anywhere but at the top of the tree.
    let shift = RigidMm {
        rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        translation: [5.0, 0.0, 0.0],
    };
    let moved = |solid: &SolidMm| SolidMm::Moved(Box::new(solid.clone()), shift);
    let cut = SolidMm::Difference(Box::new(cube.clone()), vec![cube.clone()]);
    let fed_on = spike::judge::moved_results_fed_on;
    assert_eq!(fed_on(&cut), 0);
    assert_eq!(fed_on(&moved(&cut)), 0, "a move at the top feeds nothing");
    assert_eq!(fed_on(&SolidMm::Union(vec![moved(&cube), cube.clone()])), 0);
    assert_eq!(
        fed_on(&SolidMm::Union(vec![moved(&moved(&cube)), cube.clone()])),
        0
    );
    assert_eq!(fed_on(&SolidMm::Union(vec![moved(&cut), cube.clone()])), 1);
    assert_eq!(
        fed_on(&SolidMm::Difference(
            Box::new(moved(&cut)),
            vec![moved(&moved(&cut))]
        )),
        3,
        "one below the difference, and two in a row among its cuts"
    );
}

/// Whether a point is inside a box or a prism, by whole numbers, with
/// nothing said for a point in a face or within a nanometre of a slanted
/// one.
#[test]
fn a_point_is_placed_by_whole_number_arithmetic() {
    let cube = Shape::Box(b([0, 0, 0], [10, 10, 10]));
    assert_eq!(inside_shape(&cube, [5, 5, 5]), Some(true));
    assert_eq!(inside_shape(&cube, [1, 9, 1]), Some(true));
    assert_eq!(inside_shape(&cube, [11, 5, 5]), Some(false));
    assert_eq!(inside_shape(&cube, [5, 5, -1]), Some(false));
    assert_eq!(inside_shape(&cube, [10, 5, 5]), None, "in a face");
    assert_eq!(inside_shape(&cube, [5, 0, 5]), None, "in a face");
    assert_eq!(inside_shape(&cube, [0, 20, 5]), None, "in the plane of one");

    // A prism along Z from 0 to 100 on the triangle (0, 0), (1000, 0),
    // (0, 1000), and the same outline the other way round. The slanted
    // side is the line x + y = 1000, and it is 1,000 x sqrt 2 long. The
    // test skips a point if (x + y - 1000) x 1000 is no more than
    // 1000 + 1000 in size, which is |x + y - 1000| <= 2: within
    // 2 / sqrt 2 = 1.4 nm of the line.
    for outline in [
        vec![[0, 0], [1000, 0], [0, 1000]],
        vec![[0, 0], [0, 1000], [1000, 0]],
    ] {
        let prism = Shape::Prism {
            axis: 2,
            outline,
            from: 0,
            to: 100,
        };
        assert_eq!(inside_shape(&prism, [100, 100, 50]), Some(true));
        assert_eq!(inside_shape(&prism, [500, 497, 50]), Some(true));
        assert_eq!(inside_shape(&prism, [500, 498, 50]), None);
        assert_eq!(inside_shape(&prism, [500, 499, 50]), None);
        assert_eq!(inside_shape(&prism, [500, 500, 50]), None);
        assert_eq!(inside_shape(&prism, [500, 502, 50]), None);
        assert_eq!(inside_shape(&prism, [500, 503, 50]), Some(false));
        assert_eq!(inside_shape(&prism, [900, 900, 50]), Some(false));
        assert_eq!(inside_shape(&prism, [-5, 100, 50]), Some(false));
        assert_eq!(inside_shape(&prism, [100, 100, 150]), Some(false));
        assert_eq!(inside_shape(&prism, [100, 100, 0]), None, "in an end");
        assert_eq!(inside_shape(&prism, [100, 0, 50]), None, "in a side");
        assert_eq!(inside_shape(&prism, [100, 1, 50]), None, "1 nm from a side");
        assert_eq!(inside_shape(&prism, [100, 2, 50]), Some(true));
    }
    // Along X, the outline is in Y and Z.
    let along_x = Shape::Prism {
        axis: 0,
        outline: vec![[0, 0], [1000, 0], [0, 1000]],
        from: 0,
        to: 100,
    };
    assert_eq!(inside_shape(&along_x, [50, 100, 800]), Some(true));
    assert_eq!(inside_shape(&along_x, [50, 800, 800]), Some(false));
}

/// Corpus 2 has no exact reference, so each of its meshes is tested at
/// points whose side the cutters as drawn decide. Here: a block of 16
/// steps with its corner at x = 0, y = 0 cut off by a prism along Z whose
/// outline is the triangle (0, 0), (8, 0), (0, 8) in steps.
///
/// The points are the 8 octants, at 2 distances, round every corner of the
/// stock, of the cutter and of the mesh. The stock has 8 corners and the
/// prism 6, of which the 2 at (0, 0) are corners of the stock: 12. The
/// mesh's 10 corners are among them. 12 x 16 = 192 points. None is skipped:
/// every point is at least 731 nm from each plane, and at least
/// 1193 - 731 = 462 nm, in x + y, from the slanted face.
///
/// Mirrored (x becomes 16 - x, facing outwards still), the mesh has two
/// corners more, at (16, 8): 14 x 16 = 224 points. The mirrored solid lacks
/// the corner at x = 16, y = 0 and has the one at x = 0, y = 0. In the
/// plane of the outline, with the offsets (a, b) = (73111, 119317) or
/// (731, 1193) nm, so that a < b:
///   round (0, 0): (+a, +b) is in the cut corner: air, and the mesh has wood.
///   round (16, 0): (-a, +b) is in the mirrored corner: wood, and the mesh
///     has air.
///   round (0, 8): (+a, -b) has x + y = 8 + a - b < 8: in the cut corner.
///   round (16, 8): (-a, -b) has (16 - x) + y = 8 + a - b < 8: in the
///     mirrored corner.
///   round (8, 0), (0, 16) and (16, 16): no point is in either corner.
/// 4 points in the plane, at 2 distances, at 2 ends of the block, on the
/// one side of each end that is inside the block: 16 points wrong.
#[test]
fn a_mesh_is_tested_at_points_the_cutters_decide() {
    let g = GRID_NM;
    let stock = b([0, 0, 0], [16, 16, 16]);
    let corner = Shape::Prism {
        axis: 2,
        outline: vec![[0, 0], [8 * g, 0], [0, 8 * g]],
        from: 0,
        to: 16 * g,
    };
    let sequence = Sequence {
        corpus: 2,
        index: 0,
        stock,
        cuts: vec![Cut {
            kind: Kind::Miter,
            variant: "by hand",
            grid: None,
            flush: corner.clone(),
            past: corner,
        }],
    };
    for kernel in kernels() {
        let honest = kernel
            .evaluate(&sequence.tree(Form::Flush, 1).to_mm())
            .unwrap();
        let points = points_by_the_cutters(&sequence, Form::Flush, 1, &[&honest]);
        println!("{}: as the kernel gave it: {:?}", kernel.name(), points[0]);
        assert_eq!(
            (points[0].tried, points[0].wrong, points[0].skipped),
            (192, 0, 0)
        );

        let mirrored = Mesh {
            positions: honest
                .positions
                .iter()
                .map(|[x, y, z]| [step_mm(16) - x, *y, *z])
                .collect(),
            triangles: facing_inwards(&honest).triangles,
        };
        // By every number the first rule had, it is the same solid.
        let (one, other) = (
            measured_mesh(honest.clone()),
            measured_mesh(mirrored.clone()),
        );
        assert!(disagreement(&one, &other, mm3(4096)).is_none());
        let points = points_by_the_cutters(&sequence, Form::Flush, 1, &[&mirrored]);
        println!("{}: mirrored: {:?}", kernel.name(), points[0]);
        assert_eq!(
            (points[0].tried, points[0].wrong, points[0].skipped),
            (224, 16, 0)
        );
        assert!(points[0].first_wrong.is_some());
    }

    // A point in a plane of the stock or of a cutter is skipped, not
    // guessed: the same block with a box cut whose corners are corners of
    // the mesh. Every point round them is off every plane, so none is
    // skipped here either; a cutter one offset away from another's corner
    // would be. That is counted in the table, not here.
    assert_eq!(inside_shape(&Shape::Box(in_nm(&stock)), [g, g, 0]), None);
}

/// The plan: "`just check` on all three systems runs the first 50 sequences
/// of both kernels against the exact reference."
///
/// 50 sequences of 8 cuts are 50 x 8 = 400 states, in each of the two
/// forms. Clean means, by the amended rule: an answer of the reference's
/// class; a sound mesh; a volume within 1e-9 of the stock's volume of the
/// reference's; at every four-way edge one of the two pairings, and the
/// reference's number of shells with those pairings; every cell centre on
/// the side the reference has it; and an area within 1e-9 of the exact
/// one. Triangles without area are counted in the table and are not a
/// fault, so nothing is asserted about them.
///
/// The plan's rule is applied to Manifold. boolmesh is held to the same
/// here because that is what it does on these 50; the plan says a boolmesh
/// failure alone does not stop the milestone, so if this fails for boolmesh
/// only, that is to be reported and decided, not loosened here.
#[test]
fn the_first_50_sequences_against_the_exact_reference() {
    let mut watchdog = Watchdog::start(HANG_AFTER);
    let spike = Spike::run(&mut watchdog, &kernels(), Options::first(50));
    println!("{}", spike.table());

    assert_eq!(spike.kernels, ["manifold", "boolmesh"]);
    let corpus = &spike.corpus_1;
    assert_eq!(corpus.hash, corpus_hash(1, 50));
    assert_eq!(
        corpus.hash_of_the_first_run,
        Some(corpus_hash_of_the_first_run(1, 50))
    );
    // These 50 put the amended rule for bodies to work: they hold states
    // with a four-way edge.
    assert!(corpus.four_way_states > 0);
    // No kernel is run on corpus 3 here.
    assert_eq!((spike.corpus_3.sequences, spike.corpus_3.states), (0, 0));

    for (form, by_kernel) in Form::BOTH.iter().zip(&corpus.against_reference) {
        for (kernel, tally) in spike.kernels.iter().zip(by_kernel) {
            assert_eq!(
                (
                    tally.states,
                    tally.clean,
                    tally.sequences,
                    tally.sequences_clean
                ),
                (400, 400, 50, 50),
                "{kernel}, {form:?} form: {tally:?}\n{}",
                corpus.faulty_rows.join("\n")
            );
            // The new checks were made, and found nothing.
            assert!(tally.cells > 0 && tally.cells_wrong == 0, "{tally:?}");
            assert!(tally.worst_area <= AREA_RULE, "{tally:?}");
            assert_eq!(
                tally.four_way.iter().sum::<u64>(),
                corpus.four_way_states,
                "every state with a four-way edge had its pairings read"
            );
            assert_eq!(tally.four_way[3], 0, "{tally:?}");
        }
    }
    for (form, agree) in Form::BOTH.iter().zip(&corpus.kernels_agree) {
        assert_eq!(
            (agree.states, agree.clean),
            (400, 400),
            "the two kernels, {form:?} form:\n{}",
            corpus.disagreements.join("\n")
        );
    }
    assert!(spike.every_condition_holds());
}
