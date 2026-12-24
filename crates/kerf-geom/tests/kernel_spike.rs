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
use spike::cuts::{CUTS, Form, Kind, Sequence, Shape, corpus_hash};
use spike::dice::{Dice, Hash};
use spike::grid::{GBox, Grid, Pairing};
use spike::judge::{Class, Expected, Faults, Measured, against_reference, disagreement, reference};
use spike::sweep::{self, Contact, Op, Pair, Part};
use spike::table::{Options, Spike, Tally};
use spike::{GRID_NM, PAST_NM, mm2, mm3};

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
                    expected[cut - 1].shells,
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
#[test]
fn the_corpora_have_not_changed() {
    assert_eq!(
        corpus_hash(1, 1000),
        CORPUS_1_HASH,
        "{:#018x}",
        corpus_hash(1, 1000)
    );
    assert_eq!(
        corpus_hash(2, 200),
        CORPUS_2_HASH,
        "{:#018x}",
        corpus_hash(2, 200)
    );
    // One sequence can be drawn again on its own.
    let (first, again) = (Sequence::draw(1, 123), Sequence::draw(1, 123));
    assert_eq!(first.stock, again.stock);
    assert!(
        first
            .cuts
            .iter()
            .zip(&again.cuts)
            .all(|(a, b)| a.flush == b.flush && a.past == b.past)
    );
}

const CORPUS_1_HASH: u64 = 0xB881_EA94_674F_0093;
const CORPUS_2_HASH: u64 = 0xEC94_25A0_9D67_7673;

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

/// The measure before the measured: made-up results against a made-up
/// reference, so that a bad row cannot pass for a clean one.
#[test]
fn a_result_is_judged_by_the_plans_rule() {
    // A stock of 1,000,000 mm3 allows 1e-3 mm3.
    let stock = 1_000_000.0;
    let expected = Expected {
        volume_mm3: 5_000.0,
        shells: 2,
        shells_around_air: 1,
    };
    let result = |shells: usize, volume_mm3: f64| Measured {
        class: Class::Solid,
        closed: true,
        oriented: true,
        finite: true,
        shells,
        zero_area: 3,
        triangles: 40,
        volume_mm3,
        rounding_mm3: 0.0,
        message: None,
        seconds: 0.0,
        bits: 0,
    };
    let judged = |measured: &Measured| against_reference(measured, &expected, stock);
    assert!(
        judged(&result(2, 5_000.0)).clean(),
        "zero-area triangles are not a fault"
    );
    assert!(judged(&result(2, 5_000.000_9)).clean());
    assert_eq!(
        judged(&result(2, 5_000.001_1)),
        Faults {
            volume: true,
            ..Faults::default()
        }
    );
    assert_eq!(
        judged(&result(2, 4_999.998_9)),
        Faults {
            volume: true,
            ..Faults::default()
        }
    );
    assert_eq!(
        judged(&result(2, f64::NAN)),
        Faults {
            volume: true,
            ..Faults::default()
        }
    );
    assert_eq!(
        judged(&result(1, 5_000.0)),
        Faults {
            shells: true,
            ..Faults::default()
        }
    );
    for flaw in 0..3 {
        let mut broken = result(2, 5_000.0);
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
    let nothing = Measured {
        class: Class::Empty,
        shells: 0,
        volume_mm3: 0.0,
        ..result(0, 0.0)
    };
    assert_eq!(
        judged(&nothing),
        Faults {
            class: true,
            shells: true,
            volume: true,
            ..Faults::default()
        }
    );
    let error = Measured {
        class: Class::Error,
        message: Some("no".to_owned()),
        ..result(0, 0.0)
    };
    assert_eq!(
        judged(&error),
        Faults {
            no_answer: true,
            ..Faults::default()
        }
    );
    let empty = Expected {
        volume_mm3: 0.0,
        shells: 0,
        shells_around_air: 0,
    };
    assert!(against_reference(&nothing, &empty, stock).clean());
    assert!(!against_reference(&error, &empty, stock).clean());

    // The edge-pairing column: one shell where the reference has two and the
    // other pairing has one.
    let mut tally = Tally::default();
    let one_shell = result(1, 5_000.0);
    spike::table::count_for_test(&mut tally, &judged(&one_shell), &one_shell, &expected);
    assert_eq!(
        (
            tally.states,
            tally.clean,
            tally.shells,
            tally.shells_by_edge_pairing_only
        ),
        (1, 0, 1, 1)
    );
}

/// A solid with a negative volume is a fault of its own, also where the
/// volume rule alone would let it pass.
///
/// Made-up numbers. The stock is 1,000,000 mm3, so the rule allows
/// 1e-3 mm3. The reference has a sliver of 1e-4 mm3 in two shells. A result
/// of two shells and -1e-10 mm3 is 1.000001e-4 away, inside the rule, and
/// sound by the three flags: only its sign is wrong.
#[test]
fn a_solid_with_a_negative_volume_is_a_fault() {
    let sliver = Expected {
        volume_mm3: 1e-4,
        shells: 2,
        shells_around_air: 2,
    };
    let result = |class: Class, volume_mm3: f64, rounding_mm3: f64| Measured {
        class,
        closed: true,
        oriented: true,
        finite: true,
        shells: 2,
        zero_area: 0,
        triangles: 8,
        volume_mm3,
        rounding_mm3,
        message: None,
        seconds: 0.0,
        bits: 0,
    };
    let stock = 1_000_000.0;
    assert!(against_reference(&result(Class::Solid, 2e-4, 0.0), &sliver, stock).clean());
    let inside_out = result(Class::Solid, -1e-10, 1e-12);
    assert_eq!(
        against_reference(&inside_out, &sliver, stock),
        Faults {
            inside_out: true,
            ..Faults::default()
        }
    );
    // Two results of one solid do not agree if one of them is inside out,
    // however close the volumes.
    let right_way = result(Class::Solid, 1e-10, 1e-12);
    assert!(disagreement(&right_way, &right_way, stock).is_none());
    assert!(
        disagreement(&right_way, &inside_out, stock)
            .is_some_and(|reason| reason.starts_with("a solid has a negative volume"))
    );

    // Whether the sign can be depended on: -1e-10 is further below zero
    // than a rounding of 1e-12, and not further than one of 1e-9.
    assert!(inside_out.beyond_rounding());
    assert!(!result(Class::Solid, -1e-10, 1e-9).beyond_rounding());
    // An empty result has no inside: volume -0.0 or 0.0, and no fault.
    assert!(!result(Class::Empty, -0.0, 0.0).inside_out());

    // The sweep: an intersection of two faces one float step into each
    // other, where nothing is the volume with no offset. The bound here
    // is 1e-3 mm3, so -1e-10 mm3 is inside it by size.
    let touching = sweep::Exact {
        volume_mm3: 0.0,
        shells: 0,
        contact_mm2: 1_000.0,
        stock_mm3: stock,
    };
    let one_step = sweep::Offset::Steps(1);
    assert_eq!(sweep::outside(&right_way, &touching, one_step, 1e-3), None);
    assert!(
        sweep::outside(&inside_out, &touching, one_step, 1e-3).is_some_and(
            |reason| reason.starts_with("a solid with a negative volume, -1.000e-10 mm3")
        )
    );
}

/// A hand-back that failed is its own class: not an answer, not an error of
/// the kernel, and nothing two kernels can be compared on.
#[test]
fn a_hand_back_that_failed_is_counted_on_its_own() {
    use kerf_geom::{KernelError, Mesh, RigidMm, SolidMm};

    /// A kernel that only ever says what `0` holds.
    struct Says(fn() -> KernelError);
    impl kerf_geom::Kernel for Says {
        fn name(&self) -> &'static str {
            "says"
        }
        fn evaluate(&self, _: &SolidMm) -> Result<Mesh, KernelError> {
            Err(self.0())
        }
    }
    let cube = SolidMm::Cuboid {
        min: [0.0; 3],
        max: [1.0; 3],
    };
    let mut watchdog = Watchdog::start(HANG_AFTER);
    let handed_back = spike::judge::measure(
        &mut watchdog,
        &Says(|| KernelError::Library {
            kernel: "says",
            message: format!("{HAND_BACK_FAILED}: four faces on an edge"),
        }),
        "a made-up hand-back",
        &cube,
    );
    let failed = spike::judge::measure(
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

    let expected = Expected {
        volume_mm3: 1.0,
        shells: 1,
        shells_around_air: 1,
    };
    assert_eq!(
        against_reference(&handed_back, &expected, 1.0),
        Faults {
            hand_back: true,
            ..Faults::default()
        }
    );
    assert_eq!(
        against_reference(&failed, &expected, 1.0),
        Faults {
            no_answer: true,
            ..Faults::default()
        }
    );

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

/// The plan: "`just check` on all three systems runs the first 50 sequences
/// of both kernels against the exact reference."
///
/// 50 sequences of 8 cuts are 50 x 8 = 400 states, in each of the two
/// forms. Clean means: an answer of the reference's class, a sound mesh,
/// the reference's number of shells, and a volume within 1e-9 of the
/// stock's volume of the reference's. Triangles without area are counted in
/// the table and are not a fault, so nothing is asserted about them.
///
/// The plan's rule is applied to Manifold. boolmesh is held to the same
/// here because that is what it does on these 50; the plan says a boolmesh
/// failure alone does not stop the milestone, so if this fails for boolmesh
/// only, that is to be reported and decided, not loosened here.
///
/// What these 50 do not hold: a state in which a closed hollow touches
/// other air along an edge only. The whole corpus has such states, and
/// there both kernels count one shell more than the reference does. That
/// is in the table of the whole run (`examples/spike_kernels.rs`).
#[test]
fn the_first_50_sequences_against_the_exact_reference() {
    let mut watchdog = Watchdog::start(HANG_AFTER);
    let spike = Spike::run(&mut watchdog, &kernels(), Options::first(50));
    println!("{}", spike.table());

    assert_eq!(spike.kernels, ["manifold", "boolmesh"]);
    assert_eq!(spike.hash_1, corpus_hash(1, 50));
    // These 50 put the reference's rule for an edge to work: there are
    // states in which two pieces of wood touch along an edge only.
    assert!(spike.edge_states[0] > 0, "{:?}", spike.edge_states);

    for (form, by_kernel) in Form::BOTH.iter().zip(&spike.against_reference) {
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
                spike.faulty_rows.join("\n")
            );
        }
    }
    for (form, agree) in Form::BOTH.iter().zip(&spike.kernels_agree_1) {
        assert_eq!(
            (agree.states, agree.clean),
            (400, 400),
            "the two kernels, {form:?} form:\n{}",
            spike.disagreements_1.join("\n")
        );
    }
    assert!(spike.every_condition_holds());
}
