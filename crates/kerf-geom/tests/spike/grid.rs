// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The exact reference: what a solid made of boxes with whole-number
//! corners holds, how large its surface is, and in how many shells it can
//! be meshed, by whole-number arithmetic alone.
//!
//! No kernel and no float is involved. The planes of all the boxes cut space
//! into cells; a cell is all wood or all air; the volume is the sum of the
//! wood cells, and the surface is every square between a wood cell and an
//! air cell.
//!
//! **What a shell is here.** [`kerf_geom::MeshReport::bodies`] counts groups
//! of triangles joined through shared edges, so the reference counts the
//! same thing: groups of surface squares joined through shared edges. Along
//! most edges that is plain, because two squares meet there. A corner joins
//! nothing, because shells are joined through edges and never through a
//! corner alone.
//!
//! **A four-way edge.** Where wood, air, wood and air meet in turn round one
//! edge, four squares meet, and a sound mesh must pair them: round the wood
//! or round the air. The solid does not say which, and a kernel's choice can
//! change with the order of its work. So the number of shells belongs to a
//! mesh and not to the solid. The reference therefore counts with a pairing
//! given for every unit segment of every such edge ([`Filled::shells_as`]),
//! and the judge reads that pairing from the mesh it is judging. The first
//! run of the spike paired every such edge round the wood; that count is
//! still here ([`Filled::shells`]), and so is the other one, so that the
//! table can say between which two numbers a mesh's count may lie.

use std::collections::BTreeSet;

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

    /// How this box and `other` meet, both taken with their faces: 3 if
    /// they share volume, 2 if only some area of a face, 1 if only some
    /// length of an edge, 0 if only a point, and nothing if they are apart.
    pub fn meets(&self, other: &Self) -> Option<u8> {
        let mut shared = 0;
        for axis in 0..3 {
            let length = self.max[axis].min(other.max[axis]) - self.min[axis].max(other.min[axis]);
            if length < 0 {
                return None;
            }
            shared += u8::from(length > 0);
        }
        Some(shared)
    }
}

/// How the four surface squares that meet along one four-way edge are
/// joined.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pairing {
    /// Each piece of wood keeps its own two squares: wood that touches along
    /// the edge is not joined through it.
    AroundWood,
    /// The other way: each of the two airs keeps its own two squares.
    AroundAir,
    /// Both at once, so that all four squares are in one shell. A mesh shows
    /// this if it changes from one pairing to the other part of the way
    /// along the segment.
    Both,
}

/// One unit segment of a four-way edge: a piece of an edge of the grid, from
/// one plane to the next, with wood, air, wood and air round it in turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FourWay {
    /// The axis the edge runs along.
    pub along: usize,
    /// The two planes the edge lies in, as indices into the grid's planes
    /// across the axes `(along + 1) % 3` and `(along + 2) % 3`, in turn.
    pub line: [usize; 2],
    /// The plane the segment starts in along its own axis. It ends in the
    /// next one.
    pub from: usize,
    /// True if the wood is on the low side of both planes and on the high
    /// side of both; false if it is in the other two quarters.
    pub wood_low_low: bool,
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
            planes: self.planes.clone(),
            count,
            sizes,
            wood: vec![false; count[0] * count[1] * count[2]],
        };
        for i in 1..count[0] - 1 {
            for j in 1..count[1] - 1 {
                for k in 1..count[2] - 1 {
                    let cell = filled.cell_box([i, j, k]);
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
    planes: [Vec<i64>; 3],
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

fn step(cell: [usize; 3], axis: usize) -> [usize; 3] {
    let mut moved = cell;
    moved[axis] -= 1;
    moved
}

/// What touches what in a solid: the census of corpus 3 is counted from
/// this. A piece is wood joined through faces. An air is air joined through
/// faces; the open air is the one that reaches the outside, and every other
/// air is a closed hollow. Two of them touch along an edge if they share
/// some length of an edge of the grid, and at a corner only if they share a
/// corner and no such length. (Two different pieces cannot share a face,
/// and nor can two different airs.)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Contacts {
    pub pieces: usize,
    pub hollows: usize,
    /// Unit segments of four-way edges.
    pub four_way: usize,
    /// One flag for each of [`Contacts::CLASSES`].
    pub classes: [bool; 8],
}

impl Contacts {
    /// The classes the census counts, in the order of the flags.
    pub const CLASSES: [&'static str; 8] = [
        "a closed hollow that touches no other air",
        "a hollow that touches the open air along an edge only",
        "a hollow that touches the open air at a corner only",
        "two hollows that touch along an edge",
        "two hollows that touch at a corner only",
        "two pieces that touch along an edge only",
        "two pieces that touch at a corner only",
        "an edge with two different pieces and two different airs",
    ];
}

impl Filled {
    const fn index(&self, cell: [usize; 3]) -> usize {
        (cell[0] * self.count[1] + cell[1]) * self.count[2] + cell[2]
    }

    fn is_wood(&self, cell: [usize; 3]) -> bool {
        self.wood[self.index(cell)]
    }

    /// The cell with a given place in `wood`: the inverse of `index`.
    const fn cell_at(&self, index: usize) -> [usize; 3] {
        let [_, b, c] = self.count;
        [index / (b * c), index / c % b, index % c]
    }

    /// Every cell, the layer of air included, in the order of `wood`: the
    /// first axis slowest. One step of one adapter for each cell, because
    /// a build without optimisation pays for every adapter it nests.
    fn cells(&self) -> impl Iterator<Item = [usize; 3]> + '_ {
        (0..self.wood.len()).map(|index| self.cell_at(index))
    }

    /// A cell that is not in the layer of air, as a box.
    fn cell_box(&self, cell: [usize; 3]) -> GBox {
        GBox::new(
            [0, 1, 2].map(|axis| self.planes[axis][cell[axis] - 1]),
            [0, 1, 2].map(|axis| self.planes[axis][cell[axis]]),
        )
    }

    /// The planes of the grid along each axis, in rising order.
    pub const fn planes(&self) -> &[Vec<i64>; 3] {
        &self.planes
    }

    /// Every cell of the grid as a box, with whether it is wood. The layer
    /// of air round the grid has no size and is left out.
    pub fn sized_cells(&self) -> impl Iterator<Item = (GBox, bool)> + '_ {
        self.cells()
            .filter(|cell| (0..3).all(|axis| cell[axis] >= 1 && cell[axis] + 1 < self.count[axis]))
            .map(|cell| (self.cell_box(cell), self.is_wood(cell)))
    }

    /// The volume of the wood, in the unit of the boxes, cubed.
    pub fn volume(&self) -> i64 {
        self.cells()
            .filter(|cell| self.is_wood(*cell))
            .map(|[i, j, k]| self.sizes[0][i] * self.sizes[1][j] * self.sizes[2][k])
            .sum()
    }

    /// The area of the wood's surface, in the unit of the boxes, squared:
    /// every square between a wood cell and an air cell, once.
    pub fn area(&self) -> i64 {
        let mut area = 0;
        for cell in self.cells() {
            for axis in 0..3 {
                if cell[axis] == 0 {
                    continue;
                }
                if self.is_wood(cell) != self.is_wood(step(cell, axis)) {
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    area += self.sizes[u][cell[u]] * self.sizes[v][cell[v]];
                }
            }
        }
        area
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
                let before = step(cell, axis);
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

    /// Every edge of the grid that has four cells round it: the axis it
    /// runs along, the corner cell it is named by, the four cells going
    /// round it, and for each of them whether it is wood.
    ///
    /// The cells go round in the order low-low, high-low, high-high,
    /// low-high, across the axes `(along + 1) % 3` and `(along + 2) % 3`.
    fn edges(&self) -> impl Iterator<Item = (usize, [usize; 3], [[usize; 3]; 4], [bool; 4])> + '_ {
        (0..3 * self.wood.len()).filter_map(|edge| {
            let (at, along) = (self.cell_at(edge / 3), edge % 3);
            let (u, v) = ((along + 1) % 3, (along + 2) % 3);
            if at[u] == 0 || at[v] == 0 {
                return None;
            }
            let around = [step(step(at, u), v), step(at, v), at, step(at, u)];
            Some((along, at, around, around.map(|cell| self.is_wood(cell))))
        })
    }

    /// Every unit segment of every four-way edge, in the order in which
    /// [`Filled::shells_as`] takes their pairings.
    pub fn four_way(&self) -> Vec<FourWay> {
        self.edges()
            .filter(|(_, _, _, wood)| four_way(*wood))
            .map(|(along, at, _, wood)| {
                let (u, v) = ((along + 1) % 3, (along + 2) % 3);
                FourWay {
                    along,
                    line: [at[u] - 1, at[v] - 1],
                    from: at[along] - 1,
                    wood_low_low: wood[0],
                }
            })
            .collect()
    }

    /// How many shells the surface of the wood has with every four-way edge
    /// paired the same way.
    pub fn shells(&self, pairing: Pairing) -> usize {
        self.shells_as(&vec![pairing; self.four_way().len()])
    }

    /// How many shells the surface of the wood has, with the pairing given
    /// for each unit segment of a four-way edge, in the order of
    /// [`Filled::four_way`]. See the module documentation.
    pub fn shells_as(&self, pairings: &[Pairing]) -> usize {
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
                if self.is_wood(cell) != self.is_wood(step(cell, axis)) {
                    on_surface[square(axis, cell)] = true;
                }
            }
        }

        let mut pairings = pairings.iter();
        for (along, at, _, wood) in self.edges() {
            let (u, v) = ((along + 1) % 3, (along + 2) % 3);
            // The square between each of the four cells and the next.
            let between = [
                square(u, step(at, v)),
                square(v, at),
                square(u, at),
                square(v, step(at, u)),
            ];
            // Round the wood, round the air, or both. Where the edge is not
            // four-way the two give the same joins.
            let (round_wood, round_air) = if four_way(wood) {
                match pairings.next() {
                    Some(Pairing::AroundWood) => (true, false),
                    Some(Pairing::AroundAir) => (false, true),
                    Some(Pairing::Both) => (true, true),
                    None => panic!("a pairing for every four-way segment"),
                }
            } else {
                (true, false)
            };
            for (wanted, solid) in [(round_wood, wood), (round_air, wood.map(|is| !is))] {
                if !wanted {
                    continue;
                }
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
        assert!(
            pairings.next().is_none(),
            "no more pairings than four-way segments"
        );

        (0..3 * cells)
            .filter(|one| on_surface[*one] && find(&mut groups, *one) == *one)
            .count()
    }

    /// For each cell, the number of the piece or of the air it belongs to:
    /// cells of one kind joined through faces. The open air is number 0.
    fn parts(&self) -> (Vec<usize>, usize) {
        const NONE: usize = usize::MAX;
        let mut part = vec![NONE; self.wood.len()];
        let mut parts = 0;
        // Cell 0 is in the layer of air, so the open air comes first.
        for start in self.cells() {
            if part[self.index(start)] != NONE {
                continue;
            }
            let wood = self.is_wood(start);
            part[self.index(start)] = parts;
            let mut open = vec![start];
            while let Some(cell) = open.pop() {
                for axis in 0..3 {
                    for up in [false, true] {
                        let mut next = cell;
                        if up {
                            if next[axis] + 1 == self.count[axis] {
                                continue;
                            }
                            next[axis] += 1;
                        } else {
                            if next[axis] == 0 {
                                continue;
                            }
                            next[axis] -= 1;
                        }
                        let at = self.index(next);
                        if part[at] == NONE && self.wood[at] == wood {
                            part[at] = parts;
                            open.push(next);
                        }
                    }
                }
            }
            parts += 1;
        }
        (part, parts)
    }

    /// What touches what in the solid.
    pub fn contacts(&self) -> Contacts {
        let (part, parts) = self.parts();
        let is_wood: Vec<bool> = {
            let mut wood = vec![false; parts];
            for cell in self.cells() {
                wood[part[self.index(cell)]] = self.is_wood(cell);
            }
            wood
        };
        let pair = |one: usize, other: usize| (one.min(other), one.max(other));

        // Along an edge: only at a four-way edge can the two cells of one
        // kind belong to different parts.
        let mut along_an_edge = BTreeSet::new();
        let mut contacts = Contacts::default();
        for (_, _, around, wood) in self.edges() {
            if !four_way(wood) {
                continue;
            }
            contacts.four_way += 1;
            let of = |which: usize| part[self.index(around[which])];
            let (first, second) = ((of(0), of(2)), (of(1), of(3)));
            if first.0 != first.1 {
                along_an_edge.insert(pair(first.0, first.1));
            }
            if second.0 != second.1 {
                along_an_edge.insert(pair(second.0, second.1));
            }
            contacts.classes[7] |= first.0 != first.1 && second.0 != second.1;
        }

        // At a corner: two cells across a corner of the grid from each
        // other, of one kind and of different parts.
        let mut at_a_corner = BTreeSet::new();
        for at in self.cells() {
            if at.contains(&0) {
                continue;
            }
            for across in 0..4 {
                let mut one = at;
                let mut other = at;
                for axis in 0..3 {
                    // One of each pair of opposite cells has the high side
                    // along axis 0.
                    let high = axis == 0 || (across >> (axis - 1)) & 1 == 1;
                    if high {
                        other[axis] -= 1;
                    } else {
                        one[axis] -= 1;
                    }
                }
                let (a, b) = (part[self.index(one)], part[self.index(other)]);
                if a != b && is_wood[a] == is_wood[b] {
                    at_a_corner.insert(pair(a, b));
                }
            }
        }

        let hollow = |one: usize| !is_wood[one] && one != 0;
        contacts.pieces = is_wood.iter().filter(|wood| **wood).count();
        contacts.hollows = (0..parts).filter(|one| hollow(*one)).count();
        let touches = |one: usize| {
            along_an_edge
                .iter()
                .chain(&at_a_corner)
                .any(|(a, b)| *a == one || *b == one)
        };
        contacts.classes[0] = (0..parts).any(|one| hollow(one) && !touches(one));
        for (corner_only, pairs) in [(false, &along_an_edge), (true, &at_a_corner)] {
            for (a, b) in pairs {
                if corner_only && along_an_edge.contains(&(*a, *b)) {
                    continue;
                }
                let class = if is_wood[*a] {
                    5
                } else if *a == 0 {
                    // `a` is the smaller number, and the open air is 0.
                    1
                } else {
                    3
                };
                contacts.classes[class + usize::from(corner_only)] = true;
            }
        }
        contacts
    }
}

/// True if wood, air, wood and air meet in turn round an edge.
const fn four_way(wood: [bool; 4]) -> bool {
    wood[0] == wood[2] && wood[1] == wood[3] && wood[0] != wood[1]
}
