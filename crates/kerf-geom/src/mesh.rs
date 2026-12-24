// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Triangle meshes, and the check that says whether one is a sound solid.

use std::collections::HashMap;

/// A triangle mesh in millimetres.
///
/// A mesh is always derived from a [`crate::Solid`] and is never saved or
/// edited (`AGENTS.md`: "The document stores intent; geometry is derived").
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mesh {
    /// The corners.
    pub positions: Vec<[f64; 3]>,
    /// The triangles, each three indices into `positions`, counter-clockwise
    /// seen from outside the solid.
    pub triangles: Vec<[u32; 3]>,
}

impl Mesh {
    /// True if the mesh has no triangles: the solid is empty.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }
}

/// What [`check_mesh`] found.
///
/// The three flags say whether the mesh is a sound solid. The three numbers
/// are reported separately and are never folded into the verdict here: a
/// test decides what volume and how many bodies it expects.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshReport {
    /// Every edge is shared by exactly two triangles, and every index points
    /// at a corner that exists. Nothing leaks.
    pub closed: bool,
    /// No edge is walked twice in the same direction, so neighbouring
    /// triangles agree about which side is outside.
    pub consistently_oriented: bool,
    /// Every coordinate is a finite number.
    pub finite: bool,
    /// The enclosed volume in cubic millimetres. Negative if the mesh is
    /// inside out. Only meaningful if the mesh is valid.
    pub volume_mm3: f64,
    /// How many closed shells there are: groups of triangles joined through
    /// shared edges. Zero for an empty mesh. A solid piece is one shell, and
    /// a closed hollow inside a piece is a shell of its own, so a part with
    /// one such hollow reports two.
    pub bodies: usize,
    /// How many triangles have no area: two corners with the same index, or
    /// an area that is exactly zero. Counted, and not a fault.
    pub zero_area_triangles: usize,
}

impl MeshReport {
    /// True if the mesh is closed, consistently oriented and finite.
    #[must_use]
    pub const fn is_valid(&self) -> bool {
        self.closed && self.consistently_oriented && self.finite
    }
}

/// How often an edge between two corners is walked each way.
#[derive(Default)]
struct EdgeUse {
    low_to_high: u32,
    high_to_low: u32,
    /// The first triangle seen on this edge, to join later ones to.
    first_triangle: usize,
}

/// The group a triangle belongs to, with the path to it shortened.
fn find(groups: &mut [usize], mut triangle: usize) -> usize {
    while groups[triangle] != triangle {
        groups[triangle] = groups[groups[triangle]];
        triangle = groups[triangle];
    }
    triangle
}

fn subtract(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Checks whether `mesh` is a sound closed solid and measures it.
///
/// This is the yardstick for every geometry test, so it trusts nothing about
/// the mesh: indices may be out of range and coordinates may be anything.
#[must_use]
pub fn check_mesh(mesh: &Mesh) -> MeshReport {
    let finite = mesh
        .positions
        .iter()
        .flatten()
        .all(|value| value.is_finite());
    let corner = |index: u32| mesh.positions.get(index as usize).copied();

    // Volumes are summed about a corner of the mesh, not the origin, so that
    // a part far from the origin does not lose digits.
    let reference = mesh.positions.first().copied().unwrap_or_default();

    let mut indices_exist = true;
    let mut volume_times_six = 0.0;
    let mut zero_area_triangles = 0;
    let mut edges: HashMap<(u32, u32), EdgeUse> = HashMap::new();
    let mut groups: Vec<usize> = (0..mesh.triangles.len()).collect();
    let mut in_a_body = vec![false; mesh.triangles.len()];

    for (triangle, &[a, b, c]) in mesh.triangles.iter().enumerate() {
        let (Some(at_a), Some(at_b), Some(at_c)) = (corner(a), corner(b), corner(c)) else {
            indices_exist = false;
            continue;
        };
        if a == b || b == c || c == a {
            // Its edges cancel out, so it neither opens nor closes anything.
            zero_area_triangles += 1;
            continue;
        }
        let (to_a, to_b, to_c) = (
            subtract(at_a, reference),
            subtract(at_b, reference),
            subtract(at_c, reference),
        );
        if cross(subtract(to_b, to_a), subtract(to_c, to_a)) == [0.0, 0.0, 0.0] {
            zero_area_triangles += 1;
        }
        volume_times_six += dot(to_a, cross(to_b, to_c));

        in_a_body[triangle] = true;
        for (from, to) in [(a, b), (b, c), (c, a)] {
            let edge = edges
                .entry((from.min(to), from.max(to)))
                .or_insert(EdgeUse {
                    first_triangle: triangle,
                    ..EdgeUse::default()
                });
            if from < to {
                edge.low_to_high += 1;
            } else {
                edge.high_to_low += 1;
            }
            let (mine, theirs) = (
                find(&mut groups, triangle),
                find(&mut groups, edge.first_triangle),
            );
            groups[mine] = theirs;
        }
    }

    let closed = indices_exist
        && edges
            .values()
            .all(|edge| edge.low_to_high + edge.high_to_low == 2);
    let consistently_oriented = edges
        .values()
        .all(|edge| edge.low_to_high <= 1 && edge.high_to_low <= 1);
    let bodies = (0..mesh.triangles.len())
        .filter(|triangle| in_a_body[*triangle] && find(&mut groups, *triangle) == *triangle)
        .count();

    MeshReport {
        closed,
        consistently_oriented,
        finite,
        volume_mm3: volume_times_six / 6.0,
        bodies,
        zero_area_triangles,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box as eight corners and twelve triangles, counter-clockwise seen
    /// from outside. Corner `i` has bit 0 for X, bit 1 for Y, bit 2 for Z.
    fn box_mesh(min: [f64; 3], max: [f64; 3]) -> Mesh {
        let positions = (0..8)
            .map(|corner| {
                [
                    if corner & 1 == 0 { min[0] } else { max[0] },
                    if corner & 2 == 0 { min[1] } else { max[1] },
                    if corner & 4 == 0 { min[2] } else { max[2] },
                ]
            })
            .collect();
        let triangles = vec![
            // bottom (Z low), seen from below
            [0, 2, 1],
            [1, 2, 3],
            // top (Z high)
            [4, 5, 6],
            [5, 7, 6],
            // back (Y low)
            [0, 1, 4],
            [1, 5, 4],
            // front (Y high)
            [2, 6, 3],
            [3, 6, 7],
            // left (X low)
            [0, 4, 2],
            [2, 4, 6],
            // right (X high)
            [1, 3, 5],
            [3, 7, 5],
        ];
        Mesh {
            positions,
            triangles,
        }
    }

    /// Two meshes as one, the second's indices shifted past the first's.
    fn together(mut first: Mesh, second: &Mesh) -> Mesh {
        let offset = u32::try_from(first.positions.len()).unwrap();
        first.positions.extend(&second.positions);
        first.triangles.extend(
            second
                .triangles
                .iter()
                .map(|triangle| triangle.map(|index| index + offset)),
        );
        first
    }

    /// 10 x 20 x 30 mm = 6,000 mm3.
    #[test]
    fn a_box_is_one_sound_body_of_the_right_volume() {
        let report = check_mesh(&box_mesh([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]));
        assert_eq!(
            report,
            MeshReport {
                closed: true,
                consistently_oriented: true,
                finite: true,
                volume_mm3: 6000.0,
                bodies: 1,
                zero_area_triangles: 0,
            }
        );
        assert!(report.is_valid());
    }

    /// The same box 10 m from the origin along every axis. The volume is
    /// summed about a corner of the mesh, so it is still exact.
    #[test]
    fn a_box_far_from_the_origin_keeps_its_volume() {
        let far = 10_000.0;
        let report = check_mesh(&box_mesh(
            [far, far, far],
            [far + 10.0, far + 20.0, far + 30.0],
        ));
        assert!(report.is_valid());
        assert_eq!(report.volume_mm3, 6000.0);
    }

    #[test]
    fn an_empty_mesh_is_sound_and_has_no_bodies() {
        let report = check_mesh(&Mesh::default());
        assert!(report.is_valid());
        assert_eq!(report.volume_mm3, 0.0);
        assert_eq!(report.bodies, 0);
        assert!(Mesh::default().is_empty());
    }

    /// 6,000 mm3 and 1 x 1 x 1 = 1 mm3, apart from each other.
    #[test]
    fn two_separate_boxes_are_two_bodies() {
        let mesh = together(
            box_mesh([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]),
            &box_mesh([50.0, 0.0, 0.0], [51.0, 1.0, 1.0]),
        );
        let report = check_mesh(&mesh);
        assert!(report.is_valid());
        assert_eq!(report.bodies, 2);
        assert_eq!(report.volume_mm3, 6001.0);
    }

    #[test]
    fn a_missing_triangle_leaves_the_mesh_open() {
        let mut mesh = box_mesh([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]);
        mesh.triangles.pop();
        let report = check_mesh(&mesh);
        assert!(!report.closed);
        assert!(!report.is_valid());
        // What is left still agrees about its outside.
        assert!(report.consistently_oriented);
    }

    #[test]
    fn a_flipped_triangle_is_closed_but_not_consistently_oriented() {
        let mut mesh = box_mesh([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]);
        mesh.triangles[0].swap(1, 2);
        let report = check_mesh(&mesh);
        assert!(report.closed);
        assert!(!report.consistently_oriented);
        assert!(!report.is_valid());
    }

    /// Every triangle flipped: sound, but the volume is negative.
    #[test]
    fn an_inside_out_box_has_negative_volume() {
        let mut mesh = box_mesh([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]);
        for triangle in &mut mesh.triangles {
            triangle.swap(1, 2);
        }
        let report = check_mesh(&mesh);
        assert!(report.is_valid());
        assert_eq!(report.volume_mm3, -6000.0);
    }

    /// Three surfaces through one edge: two boxes that share an edge and its
    /// two corners. Each box is closed alone, but the shared edge has four
    /// triangles.
    #[test]
    fn an_edge_with_four_triangles_is_not_closed() {
        let first = box_mesh([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
        let second = box_mesh([1.0, 1.0, 0.0], [2.0, 2.0, 1.0]);
        let mut mesh = together(first, &second);
        // The second box's corners 0 and 4 are the first's corners 3 and 7.
        for triangle in &mut mesh.triangles[12..] {
            for index in triangle {
                *index = match *index {
                    8 => 3,
                    12 => 7,
                    other => other,
                };
            }
        }
        let report = check_mesh(&mesh);
        assert!(!report.closed);
    }

    #[test]
    fn triangles_without_area_are_counted_and_are_not_a_fault() {
        let mut mesh = box_mesh([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]);
        // Two corners with the same index.
        mesh.triangles.push([0, 0, 1]);
        let report = check_mesh(&mesh);
        assert!(report.is_valid());
        assert_eq!(report.zero_area_triangles, 1);
        assert_eq!(report.bodies, 1);
        assert_eq!(report.volume_mm3, 6000.0);

        // Three different corners in a line.
        let sliver = Mesh {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]],
            triangles: vec![[0, 1, 2]],
        };
        let report = check_mesh(&sliver);
        assert_eq!(report.zero_area_triangles, 1);
        assert!(!report.closed);
    }

    #[test]
    fn a_coordinate_that_is_not_a_number_is_reported() {
        let mut mesh = box_mesh([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]);
        mesh.positions[3][1] = f64::NAN;
        assert!(!check_mesh(&mesh).finite);
        mesh.positions[3][1] = f64::INFINITY;
        assert!(!check_mesh(&mesh).finite);
    }

    #[test]
    fn an_index_past_the_last_corner_is_reported_as_open() {
        let mut mesh = box_mesh([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]);
        mesh.triangles[0][0] = 8;
        let report = check_mesh(&mesh);
        assert!(!report.closed);
        assert!(!report.is_valid());
    }
}
