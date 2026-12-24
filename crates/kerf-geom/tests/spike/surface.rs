// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a mesh is as a solid, measured from its triangles and from nothing
//! else: how large its surface is, how many times it winds round a point,
//! and how it joins the four faces at a four-way edge of the reference.
//!
//! None of this is `kerf_geom::check_mesh`, and none of it knows what the
//! mesh was asked to be.

use std::collections::HashMap;

use kerf_geom::{Mesh, RigidMm};

use super::grid::{FourWay, Pairing};

fn corners(mesh: &Mesh, triangle: [u32; 3]) -> Option<[[f64; 3]; 3]> {
    let corner = |index: u32| mesh.positions.get(index as usize).copied();
    Some([
        corner(triangle[0])?,
        corner(triangle[1])?,
        corner(triangle[2])?,
    ])
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn length(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

/// The area of a mesh in square millimetres: half the length of the cross
/// product of two sides, summed over the triangles. A triangle that names a
/// corner the mesh does not have is passed over; `check_mesh` reports it.
pub fn area(mesh: &Mesh) -> f64 {
    mesh.triangles
        .iter()
        .filter_map(|triangle| corners(mesh, *triangle))
        .map(|[a, b, c]| 0.5 * length(cross(sub(b, a), sub(c, a))))
        .sum()
}

/// The mesh as it was before a placement moved it: every corner `p` becomes
/// `R^T (p - t)`.
pub fn moved_back(mesh: &Mesh, rigid: &RigidMm) -> Mesh {
    let positions = mesh
        .positions
        .iter()
        .map(|at| {
            let from = sub(*at, rigid.translation);
            [0, 1, 2].map(|column| {
                (0..3)
                    .map(|row| rigid.rotation[row][column] * from[row])
                    .sum()
            })
        })
        .collect();
    Mesh {
        positions,
        triangles: mesh.triangles.clone(),
    }
}

/// How far a triple product of three vectors can be from its true value, as
/// a share of the product of their lengths.
///
/// A triple product is two subtractions and three products for each part of
/// the cross product, then three products and two sums, on vectors that are
/// themselves differences of corners: about ten roundings of half a float
/// step each, none of a number larger than the product of the three
/// lengths. 64 float steps is six times that.
const TRIPLE_SLACK: f64 = 64.0 * f64::EPSILON;

/// How far past a triangle's box a ray must pass to be skipped without the
/// full test, in millimetres. It is a million times what rounding can do to
/// the test of the box at the sizes used here, and costs only time.
const BOX_MARGIN: f64 = 1e-6;

/// Three directions with no simple ratio between their parts, so that a ray
/// from a point on a regular grid does not run along a face or through an
/// edge of a solid cut on that grid. If one does, the next is tried.
const DIRECTIONS: [[f64; 3]; 3] = [
    [
        0.754_877_666_246_693,
        0.569_840_290_998_053,
        0.324_717_957_244_746,
    ],
    [
        0.324_717_957_244_746,
        0.754_877_666_246_693,
        0.569_840_290_998_053,
    ],
    [
        0.569_840_290_998_053,
        0.324_717_957_244_746,
        0.754_877_666_246_693,
    ],
];

struct Triangle {
    a: [f64; 3],
    side_1: [f64; 3],
    side_2: [f64; 3],
    length_1: f64,
    length_2: f64,
    /// The triangle's box, grown by [`BOX_MARGIN`].
    low: [f64; 3],
    high: [f64; 3],
}

enum Crossing {
    No,
    /// +1 if the ray leaves through the front of the triangle, -1 if it
    /// enters through it.
    Yes(i32),
    /// Rounding could change the answer.
    CannotSay,
}

/// A mesh made ready for counting how many times it winds round a point.
pub struct Winding {
    triangles: Vec<Triangle>,
}

impl Winding {
    /// Triangles that name a corner the mesh does not have, or a corner
    /// that is not a number, are left out: `check_mesh` reports those.
    pub fn of(mesh: &Mesh) -> Self {
        let triangles = mesh
            .triangles
            .iter()
            .filter_map(|triangle| corners(mesh, *triangle))
            .filter(|corners| corners.iter().flatten().all(|value| value.is_finite()))
            .map(|[a, b, c]| {
                let (side_1, side_2) = (sub(b, a), sub(c, a));
                let bound = |pick: fn(f64, f64) -> f64, by: f64| {
                    [0, 1, 2].map(|axis| pick(pick(a[axis], b[axis]), c[axis]) + by)
                };
                Triangle {
                    a,
                    side_1,
                    side_2,
                    length_1: length(side_1),
                    length_2: length(side_2),
                    low: bound(f64::min, -BOX_MARGIN),
                    high: bound(f64::max, BOX_MARGIN),
                }
            })
            .collect();
        Self { triangles }
    }

    /// How many times the mesh winds round `point`: 1 inside a solid whose
    /// triangles face outwards, 0 outside it, -1 inside one that is inside
    /// out. Nothing if the point is so near the surface that rounding
    /// could change the answer.
    ///
    /// It is the number of triangles a ray from the point leaves through,
    /// less the number it enters through. Each crossing is decided by the
    /// signs of four triple products, and counts only if every one of them
    /// is further from zero than [`TRIPLE_SLACK`] allows rounding to have
    /// moved it. If one is not, the whole count is taken again along
    /// another direction.
    pub fn round(&self, point: [f64; 3]) -> Option<i32> {
        'direction: for direction in DIRECTIONS {
            let mut count = 0;
            for triangle in &self.triangles {
                match triangle.crossed_by(point, direction) {
                    Crossing::No => {}
                    Crossing::Yes(sign) => count += sign,
                    Crossing::CannotSay => continue 'direction,
                }
            }
            return Some(count);
        }
        None
    }
}

impl Triangle {
    fn crossed_by(&self, from: [f64; 3], direction: [f64; 3]) -> Crossing {
        // Every part of a direction is positive, so a triangle whose box is
        // wholly behind the point along one axis cannot be met. This is the
        // test below for one side of the box, without the division, and
        // sends away most triangles. Written out axis by axis because this
        // is the innermost loop of the whole harness, and a build without
        // optimisation does not unroll a loop.
        if from[0] > self.high[0] || from[1] > self.high[1] || from[2] > self.high[2] {
            return Crossing::No;
        }
        // The stretch of the ray inside the triangle's box.
        let enters = ((self.low[0] - from[0]) / direction[0])
            .max((self.low[1] - from[1]) / direction[1])
            .max((self.low[2] - from[2]) / direction[2])
            .max(0.0);
        let leaves = ((self.high[0] - from[0]) / direction[0])
            .min((self.high[1] - from[1]) / direction[1])
            .min((self.high[2] - from[2]) / direction[2]);
        if enters > leaves {
            return Crossing::No;
        }

        // Möller and Trumbore's test, kept as four numerators over one
        // denominator: the ray meets the plane of the triangle at
        // `along / across` of its direction, at the point
        // `a + (first / across) side_1 + (second / across) side_2`.
        let to = sub(from, self.a);
        let p = cross(direction, self.side_2);
        let q = cross(to, self.side_1);
        let across = dot(self.side_1, p);
        let first = dot(to, p);
        let second = dot(direction, q);
        let along = dot(self.side_2, q);
        let third = across - first - second;

        // Larger than the length of `to`, and no square root.
        let reach = to[0].abs() + to[1].abs() + to[2].abs();
        let slack_across = TRIPLE_SLACK * self.length_1 * self.length_2 * length(direction);
        let slack_first = TRIPLE_SLACK * reach * self.length_2 * length(direction);
        let slack_second = TRIPLE_SLACK * reach * self.length_1 * length(direction);
        let slack_along = TRIPLE_SLACK * reach * self.length_1 * self.length_2;
        let slack_third = slack_across + slack_first + slack_second;

        if across.abs() <= slack_across {
            // The ray runs along the triangle's plane, or the triangle has
            // no area, and the ray passes within its box.
            return Crossing::CannotSay;
        }
        let sign = across.signum();
        let numerators = [
            (sign * first, slack_first),
            (sign * second, slack_second),
            (sign * third, slack_third),
            (sign * along, slack_along),
        ];
        if numerators.iter().any(|(value, slack)| *value < -slack) {
            return Crossing::No;
        }
        if numerators.iter().all(|(value, slack)| *value > *slack) {
            // `across` is the direction against the triangle's normal: below
            // zero, the ray leaves through the front.
            return Crossing::Yes(if across < 0.0 { 1 } else { -1 });
        }
        Crossing::CannotSay
    }
}

/// How near a plane of the reference a corner of a mesh must be to be read
/// as lying in it, in millimetres: 1e-9 mm, a thousandth of a nanometre.
///
/// A kernel's corners are not always bit for bit on a plane of the grid; the
/// examiners of the first run measured up to 8.9e-16 mm for Manifold and
/// 1.4e-14 mm for boolmesh, so this allows about 70,000 times the worst
/// seen. It cannot hide a fault, for three reasons. It is used for one thing
/// only: to say which edge of the grid an edge of the mesh lies along, and
/// in which of the four faces there each of its two triangles lies; planes
/// are at least 0.396875 mm apart, so a corner within 1e-9 mm of one is
/// within reach of no other, and the names cannot be mixed up. Which
/// triangles are joined is then read from the indices, where there is no
/// tolerance. And the volume, the area and the test of where the wood is
/// all use the corners as they are, so a corner that really is off its
/// plane is still measured by them. A corner further off than this makes
/// the reading fail, which is a fault with its own name.
pub const SNAP_MM: f64 = 1e-9;

/// What a mesh shows at one unit segment of a four-way edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// The faces are joined two and two, round the wood or round the air,
    /// or both ways in turn along the segment.
    Joined(Pairing),
    /// A sheet runs straight through: each face is joined to the one
    /// opposite, which is neither pairing.
    StraightThrough,
    /// Anything else: a face with no triangle along the segment, a triangle
    /// that lies in none of the four faces, or faces left unjoined.
    NotJoined,
}

/// What `mesh` shows at each of `segments`, which are four-way segments of a
/// reference whose planes, in millimetres, are `planes`.
pub fn pairings_shown(mesh: &Mesh, planes: &[Vec<f64>; 3], segments: &[FourWay]) -> Vec<Shown> {
    if segments.is_empty() {
        return Vec::new();
    }
    // For each corner and axis: the plane it lies in, if it lies in one.
    let on_plane = |value: f64, axis: usize| -> Option<usize> {
        let along = &planes[axis];
        let after = along.partition_point(|plane| *plane < value);
        [after.checked_sub(1), Some(after)]
            .into_iter()
            .flatten()
            .find(|index| {
                along
                    .get(*index)
                    .is_some_and(|plane| (plane - value).abs() <= SNAP_MM)
            })
    };
    let snapped: Vec<[Option<usize>; 3]> = mesh
        .positions
        .iter()
        .map(|at| [0, 1, 2].map(|axis| on_plane(at[axis], axis)))
        .collect();
    // Where a corner is along an axis: on a plane exactly, or where it is.
    let place = |corner: usize, axis: usize| {
        snapped[corner][axis].map_or(mesh.positions[corner][axis], |plane| planes[axis][plane])
    };

    // Every side of every triangle that lies along an edge of the grid, by
    // that edge: (axis, plane, plane).
    let mut along_lines: HashMap<(usize, usize, usize), Vec<Side>> = HashMap::new();
    for (number, triangle) in mesh.triangles.iter().enumerate() {
        if triangle
            .iter()
            .any(|index| *index as usize >= mesh.positions.len())
        {
            continue;
        }
        for side in 0..3 {
            let (a, b, third) = (
                triangle[side],
                triangle[(side + 1) % 3],
                triangle[(side + 2) % 3],
            );
            let (at_a, at_b) = (snapped[a as usize], snapped[b as usize]);
            for along in 0..3 {
                let (u, v) = ((along + 1) % 3, (along + 2) % 3);
                let (Some(plane_u), Some(plane_v)) = (at_a[u], at_a[v]) else {
                    continue;
                };
                if at_b[u] != Some(plane_u) || at_b[v] != Some(plane_v) {
                    continue;
                }
                let (from, to) = (place(a as usize, along), place(b as usize, along));
                if from == to {
                    continue;
                }
                along_lines
                    .entry((along, plane_u, plane_v))
                    .or_default()
                    .push(Side {
                        ends: (a.min(b), a.max(b)),
                        low: from.min(to),
                        high: from.max(to),
                        triangle: number,
                        third: third as usize,
                    });
            }
        }
    }

    segments
        .iter()
        .map(|segment| {
            let (u, v) = ((segment.along + 1) % 3, (segment.along + 2) % 3);
            let [plane_u, plane_v] = segment.line;
            let (start, end) = (
                planes[segment.along][segment.from],
                planes[segment.along][segment.from + 1],
            );
            let sides: Vec<&Side> = along_lines
                .get(&(segment.along, plane_u, plane_v))
                .into_iter()
                .flatten()
                .filter(|side| side.low < end && side.high > start)
                .collect();

            // Triangles that share a side, by index, are joined.
            let mut triangles: Vec<usize> = sides.iter().map(|side| side.triangle).collect();
            triangles.sort_unstable();
            triangles.dedup();
            let node = |triangle: usize| triangles.binary_search(&triangle).unwrap_or(0);
            let mut groups: Vec<usize> = (0..triangles.len()).collect();
            let mut first_with: HashMap<(u32, u32), usize> = HashMap::new();
            for side in &sides {
                let this = node(side.triangle);
                let first = *first_with.entry(side.ends).or_insert(this);
                let (one, other) = (find(&mut groups, first), find(&mut groups, this));
                groups[one] = other;
            }

            // The face each triangle lies in, by where its third corner is
            // from the edge. The faces go round the edge in the order of
            // the cells of `Filled::shells_as`: face `n` is between cell
            // `n` and the next, so cell `n` has faces `n - 1` and `n`.
            let mut groups_of_face: [Vec<usize>; 4] = Default::default();
            for side in &sides {
                let off = |axis: usize, plane: usize| {
                    if snapped[side.third][axis] == Some(plane) {
                        0
                    } else if mesh.positions[side.third][axis] > planes[axis][plane] {
                        1
                    } else {
                        -1
                    }
                };
                let face = match (off(u, plane_u), off(v, plane_v)) {
                    (0, -1) => 0,
                    (1, 0) => 1,
                    (0, 1) => 2,
                    (-1, 0) => 3,
                    // Flat along the edge: it joins what it touches and
                    // lies in no face.
                    (0, 0) => continue,
                    _ => return Shown::NotJoined,
                };
                let group = find(&mut groups, node(side.triangle));
                groups_of_face[face].push(group);
            }
            if groups_of_face.iter().any(Vec::is_empty) {
                return Shown::NotJoined;
            }
            // Faces that share a group of triangles are joined through the edge.
            let mut faces = [0, 1, 2, 3];
            for one in 0..4 {
                for other in one + 1..4 {
                    let shared = groups_of_face[one]
                        .iter()
                        .any(|group| groups_of_face[other].contains(group));
                    if shared {
                        let (one, other) = (find(&mut faces, one), find(&mut faces, other));
                        faces[one] = other;
                    }
                }
            }
            let faces = [0, 1, 2, 3].map(|face| find(&mut faces, face));
            let same = |one: usize, other: usize| faces[one] == faces[other];
            let around = |wood: bool| {
                if wood {
                    Pairing::AroundWood
                } else {
                    Pairing::AroundAir
                }
            };
            // Faces 3 and 0 wrap the low-low cell and faces 1 and 2 the
            // high-high one; faces 0 and 1, and 2 and 3, wrap the other two.
            match (same(3, 0), same(0, 1), same(1, 2)) {
                (true, true, true) => Shown::Joined(Pairing::Both),
                (true, false, true) => Shown::Joined(around(segment.wood_low_low)),
                (false, true, false) if same(2, 3) => Shown::Joined(around(!segment.wood_low_low)),
                (false, false, false) if same(0, 2) && same(1, 3) => Shown::StraightThrough,
                _ => Shown::NotJoined,
            }
        })
        .collect()
}

/// One side of a triangle that lies along an edge of the grid.
struct Side {
    /// The side's two corners, the smaller index first.
    ends: (u32, u32),
    /// Where the side starts and ends along the edge.
    low: f64,
    high: f64,
    triangle: usize,
    /// The triangle's third corner.
    third: usize,
}

fn find(groups: &mut [usize], mut one: usize) -> usize {
    while groups[one] != one {
        groups[one] = groups[groups[one]];
        one = groups[one];
    }
    one
}
