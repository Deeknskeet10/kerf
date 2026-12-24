// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The generator the corpora are drawn with, and the hash that names them.
//!
//! Both are written out here, so that no library upgrade can change a
//! corpus. The generator is `SplitMix64` (Steele, Lea and Flood, "Fast
//! splittable pseudorandom number generators", 2014) and the hash is
//! 64-bit FNV-1a (Fowler, Noll and Vo). Both are a few lines of whole-number
//! arithmetic, the same on every machine.

/// A stream of numbers that depends only on where it was started.
pub struct Dice(u64);

impl Dice {
    /// The stream that starts at `state`.
    pub const fn new(state: u64) -> Self {
        Self(state)
    }

    /// The stream for sequence `sequence` of corpus `corpus`. Each sequence
    /// has its own, so one sequence can be drawn again without the others.
    pub fn for_sequence(seed: u64, corpus: u64, sequence: u64) -> Self {
        // Three draws from the seed's own stream, mixed with the two numbers,
        // so that neighbouring sequences start far apart.
        let mut mixer = Self::new(seed);
        let start = mixer.next()
            ^ mixer.next().wrapping_mul(corpus.wrapping_add(1))
            ^ mixer.next().wrapping_mul(sequence.wrapping_add(1));
        Self::new(start)
    }

    /// The next number of the stream.
    pub const fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A whole number from 0 to `count - 1`. `count` must not be zero.
    pub fn below(&mut self, count: u64) -> u64 {
        assert!(count > 0, "a draw needs something to draw from");
        // The high half of a 128-bit product: no division, and the same on
        // every machine.
        ((u128::from(self.next()) * u128::from(count)) >> 64) as u64
    }

    /// A whole number from `low` to `high`, both included.
    pub fn between(&mut self, low: i64, high: i64) -> i64 {
        assert!(low <= high, "an empty range: {low} to {high}");
        let count = (high - low) as u64 + 1;
        low + self.below(count) as i64
    }

    /// True `times` times in `of`.
    pub fn chance(&mut self, times: u64, of: u64) -> bool {
        self.below(of) < times
    }

    /// One of `items`.
    pub fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len() as u64) as usize]
    }

    /// Puts `items` in a drawn order (Fisher and Yates).
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for last in (1..items.len()).rev() {
            let other = self.below(last as u64 + 1) as usize;
            items.swap(last, other);
        }
    }
}

/// A 64-bit FNV-1a hash.
pub struct Hash(u64);

impl Hash {
    pub const fn new() -> Self {
        Self(0xCBF2_9CE4_8422_2325)
    }

    pub fn bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01B3);
        }
    }

    pub fn whole(&mut self, number: i64) {
        self.bytes(&number.to_le_bytes());
    }

    pub fn bits(&mut self, number: u64) {
        self.bytes(&number.to_le_bytes());
    }

    pub const fn finish(&self) -> u64 {
        self.0
    }
}
