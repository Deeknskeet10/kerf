// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The exact reference: what a solid made of boxes with whole-number
//! corners holds, and in how many shells, by whole-number arithmetic alone.
//!
//! No kernel and no float is involved. The planes of all the boxes cut space
//! into cells; a cell is all wood or all air; the volume is the sum of the
//! wood cells.
//!
//! **What a shell is here.** [`kerf_geom::MeshReport::bodies`] counts groups
//! of triangles joined through shared edges, so the reference counts the
//! same thing: groups of surface squares joined through shared edges. Along
//! most edges that is plain, because two squares meet there. Where wood
//! touches wood along an edge only, four squares meet, and a mesh must pair
//! them one way or the other. The rule, chosen before any kernel was run:
//!
//! - **Along an edge, the squares are paired around the wood.** Two pieces
//!   of wood that touch only along an edge are two pieces, each with its own
//!   shell. It follows that a hollow which touches the outside, or another
//!   hollow, only along an edge is joined to it through that edge, and is
//!   not a shell of its own: the air is what runs through there.
//! - **A corner joins nothing**, because shells are joined through edges and
//!   never through a corner alone. Two pieces that touch only at a corner
//!   are two shells, and a hollow that touches the outside only at a corner
//!   is a shell of its own.
//!
//! The reason for the first rule: the solid is the wood. Wood that meets
//! along a line of no width is not joined, so its surface is not either.
//! [`Pairing::AroundAir`] is the other way round. It is here only so that
//! the table can say when a count differs for that reason and no other.

/// A box with whole-number corners. The unit is the caller's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GBox {
    pub min: [i64; 3],
    pub max: [i64; 3],
}

impl GBox {
    pub const fn new(min: [i64; 3], max: [i64; 3]) -> Self {
        Self { min, max }
    }

    /// True if all of `other` is inside this box.
    pub fn holds(&self, other: &Self) -> bool {
        (0..3).all(|axis| self.min[axis] <= other.min[axis] && other.max[axis] <= self.max[axis])
    }

    pub fn size(&self, axis: usize) -> i64 {
        self.max[axis] - self.min[axis]
    }

    pub fn volume(&self) -> i64 {
        self.size(0) * self.size(1) * self.size(2)
    }
}

/// How four surface squares that meet along one edge are paired.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pairing {
    /// The reference's rule: wood that touches along an edge is not joined.
    AroundWood,
    /// The other way: air that touches along an edge is not joined.
    AroundAir,
}

/// The planes of a set of boxes.
pub struct Grid {
    planes: [Vec<i64>; 3],
}

impl Grid {
    /// The grid through every face of `boxes`.
    pub fn through<'a>(boxes: impl IntoIterator<Item = &'a GBox>) -> Self {
        let mut planes = [Vec::new(), Vec::new(), Vec::new()];
        for one in boxes {
            for (axis, along) in planes.iter_mut().enumerate() {
                along.extend([one.min[axis], one.max[axis]]);
            }
        }
        for along in &mut planes {
            along.sort_unstable();
            along.dedup();
        }
        Self { planes }
    }

    /// The cells for which `wood` says yes. `wood` is asked about each cell
    /// as a box.
    pub fn fill(&self, wood: impl Fn(&GBox) -> bool) -> Filled {
        // One layer of air all round, so that every surface square has a
        // cell on both sides.
        let count: [usize; 3] = [0, 1, 2].map(|axis| self.planes[axis].len().max(1) + 1);
        let sizes: [Vec<i64>; 3] = [0, 1, 2].map(|axis| {
            let mut sizes = vec![0];
            sizes.extend(self.planes[axis].windows(2).map(|pair| pair[1] - pair[0]));
            sizes.push(0);
            sizes
        });
        let mut filled = Filled {
            count,
            sizes,
            wood: vec![false; count[0] * count[1] * count[2]],
        };
        for i in 1..count[0] - 1 {
            for j in 1..count[1] - 1 {
                for k in 1..count[2] - 1 {
                    let cell = GBox::new(
                        [
                            self.planes[0][i - 1],
                            self.planes[1][j - 1],
                            self.planes[2][k - 1],
                        ],
                        [self.planes[0][i], self.planes[1][j], self.planes[2][k]],
                    );
                    let at = filled.index([i, j, k]);
                    filled.wood[at] = wood(&cell);
                }
            }
        }
        filled
    }
}

/// Which cells of a grid are wood.
pub struct Filled {
    /// How many cells there are along each axis, with the layer of air.
    count: [usize; 3],
    /// The size of each cell along each axis. The air layer has none.
    sizes: [Vec<i64>; 3],
    wood: Vec<bool>,
}

fn find(groups: &mut [usize], mut one: usize) -> usize {
    while groups[one] != one {
        groups[one] = groups[groups[one]];
        one = groups[one];
    }
    one
}

impl Filled {
    const fn index(&self, cell: [usize; 3]) -> usize {
        (cell[0] * self.count[1] + cell[1]) * self.count[2] + cell[2]
    }

    fn is_wood(&self, cell: [usize; 3]) -> bool {
        self.wood[self.index(cell)]
    }

    fn cells(&self) -> impl Iterator<Item = [usize; 3]> + '_ {
        let [a, b, c] = self.count;
        (0..a).flat_map(move |i| (0..b).flat_map(move |j| (0..c).map(move |k| [i, j, k])))
    }

    /// The volume of the wood, in the unit of the boxes, cubed.
    pub fn volume(&self) -> i64 {
        self.cells()
            .filter(|cell| self.is_wood(*cell))
            .map(|[i, j, k]| self.sizes[0][i] * self.sizes[1][j] * self.sizes[2][k])
            .sum()
    }

    /// The area over which the wood here touches the wood of `other`, which
    /// must be on the same grid and share no cell with this one.
    pub fn contact_area(&self, other: &Self) -> i64 {
        assert_eq!(self.count, other.count, "two fillings of one grid");
        let mut area = 0;
        for cell in self.cells() {
            for axis in 0..3 {
                if cell[axis] == 0 {
                    continue;
                }
                let mut before = cell;
                before[axis] -= 1;
                let touching = (self.is_wood(cell) && other.is_wood(before))
                    || (other.is_wood(cell) && self.is_wood(before));
                if touching {
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    area += self.sizes[u][cell[u]] * self.sizes[v][cell[v]];
                }
            }
        }
        area
    }

    /// How many shells the surface of the wood has. See the module
    /// documentation for what that means along an edge and at a corner.
    pub fn shells(&self, pairing: Pairing) -> usize {
        // A surface square is named by the axis it is square to and the cell
        // on its high side.
        let cells = self.wood.len();
        let square = |axis: usize, cell: [usize; 3]| axis * cells + self.index(cell);
        let mut groups: Vec<usize> = (0..3 * cells).collect();
        let mut on_surface = vec![false; 3 * cells];

        for cell in self.cells() {
            for axis in 0..3 {
                if cell[axis] == 0 {
                    continue;
                }
                let mut before = cell;
                before[axis] -= 1;
                if self.is_wood(cell) != self.is_wood(before) {
                    on_surface[square(axis, cell)] = true;
                }
            }
        }

        // Every edge of the grid: it runs along `along` from the corner
        // `at`, and four cells lie around it.
        for at in self.cells() {
            for along in 0..3 {
                let (u, v) = ((along + 1) % 3, (along + 2) % 3);
                if at[u] == 0 || at[v] == 0 {
                    continue;
                }
                let step = |cell: [usize; 3], axis: usize| {
                    let mut moved = cell;
                    moved[axis] -= 1;
                    moved
                };
                // The four cells, going round the edge, and the square
                // between each and the next.
                let around = [step(step(at, u), v), step(at, v), at, step(at, u)];
                let between = [
                    square(u, step(at, v)),
                    square(v, at),
                    square(u, at),
                    square(v, step(at, u)),
                ];
                let solid = around.map(|cell| match pairing {
                    Pairing::AroundWood => self.is_wood(cell),
                    Pairing::AroundAir => !self.is_wood(cell),
                });
                // Each run of solid cells has a square at each end. Those
                // two are joined.
                for first in 0..4 {
                    if !solid[first] || solid[(first + 3) % 4] {
                        continue;
                    }
                    let mut last = first;
                    while solid[(last + 1) % 4] {
                        last = (last + 1) % 4;
                    }
                    let (one, other) = (between[(first + 3) % 4], between[last]);
                    debug_assert!(on_surface[one] && on_surface[other]);
                    let (one, other) = (find(&mut groups, one), find(&mut groups, other));
                    groups[one] = other;
                }
            }
        }

        (0..3 * cells)
            .filter(|one| on_surface[*one] && find(&mut groups, *one) == *one)
            .count()
    }
}
