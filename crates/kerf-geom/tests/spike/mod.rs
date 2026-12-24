// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Milestone 0, spike A: the boolean kernels against many cuts.
//!
//! `docs/milestone-0-plan.md`, section 6A, is the specification, with its
//! amendment of 2026-12-24, and every number in it is used here unchanged.
//! The parts:
//!
//! - [`dice`]: the generator and the hash, written out so that nothing can
//!   change a corpus from outside;
//! - [`grid`]: the exact reference, in whole numbers;
//! - [`surface`]: what a mesh is as a solid, read from its triangles;
//! - [`cuts`]: the three corpora;
//! - [`judge`]: one sequence on both kernels, and what counts as clean;
//! - [`sweep`]: the near-coincident sweep;
//! - [`table`]: the whole run and its table.
//!
//! The test `tests/kernel_spike.rs` runs the first sequences on every
//! `just check`. The example `examples/spike_kernels.rs` runs everything.

// The test and the example each use their own part of this.
#![allow(dead_code)]

pub mod cuts;
pub mod dice;
pub mod grid;
pub mod judge;
pub mod surface;
pub mod sweep;
pub mod table;

/// The seed of every corpus. Sequence `i` of a corpus depends on this
/// number, the corpus and `i`, and on nothing else.
pub const SEED: u64 = 0x4B45_5246_2D30_3041;

/// One step of the grid, 1/64 in, in nanometres: 25,400,000 / 64.
pub const GRID_NM: i64 = 396_875;

/// How far a cutter reaches past an open face of the stock in the second
/// form of a cut: 1 mm.
pub const PAST_NM: i64 = 1_000_000;

/// The plan's rule for a right volume: within 1e-9 of the stock volume.
pub const VOLUME_RULE: f64 = 1e-9;

/// The amended plan's rule for a right surface: an area within 1e-9,
/// relative, of the exact area of the wood's surface.
pub const AREA_RULE: f64 = 1e-9;

/// A volume in cubic grid steps as cubic millimetres.
///
/// One step is 0.396875 mm = 127/320 mm, so a cubic step is
/// 127^3 / 320^3 = 2,048,383 / 32,768,000 mm3. The product is taken in whole
/// numbers and rounded once; the division rounds once more.
pub fn mm3(cubic_steps: i64) -> f64 {
    (i128::from(cubic_steps) * 2_048_383) as f64 / 32_768_000.0
}

/// An area in square grid steps as square millimetres: 127^2 / 320^2 =
/// 16,129 / 102,400 mm2 each.
pub fn mm2(square_steps: i64) -> f64 {
    (i128::from(square_steps) * 16_129) as f64 / 102_400.0
}
