// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The edges of a solid that are drawn as lines.
//!
//! A mesh is all triangles, and most of the lines between them are not edges
//! of the part: a flat face is two triangles or more, and the line across it
//! is nothing a woodworker would see. An edge is drawn where the surface
//! turns a corner.

use std::collections::{BTreeMap, HashMap};

use glam::DVec3;
use kerf_geom::Mesh;

use crate::lines::Line;

/// Two faces that meet at less than this angle are drawn as one surface,
/// with no line between them.
///
/// Every edge a saw or a chisel leaves turns the surface further than this:
/// a chamfer turns it by 45 degrees. What turns it by less is a round shape
/// made of flats, such as a dowel drawn with 24 sides, which turn by 15
/// degrees each and must not show as stripes.
const SMALLEST_TURN_DEGREES: f64 = 20.0;

/// What is known about the line between two corners of a mesh.
struct Meeting {
    /// The two ends.
    ends: [DVec3; 2],
    /// The way the first triangle found on this line faces, of length one.
    first_faces: DVec3,
    /// The way the last one found faces. With two triangles on the line,
    /// this is the other one.
    last_faces: DVec3,
    /// How many triangles lie on this line.
    triangles: usize,
    /// Whether any triangle on it faces more than the smallest turn away
    /// from the first.
    turns: bool,
}

/// The edges of a mesh that are drawn: each as its two ends, in millimetres
/// in the mesh's own frame, with the way the faces on either side of it
/// face.
///
/// A line between two triangles is an edge where their faces differ in
/// direction by more than 20 degrees. A line with one triangle on it is the
/// rim of an open sheet and is drawn, with that one face for both of its
/// sides. So is a line with three or more, which is where two solids touch
/// along an edge: it has no two sides, and its faces are left at zero.
///
/// Corners at the same place count as one corner whatever their numbers in
/// the mesh, so a mesh that lists a corner once for each face it touches
/// gets the same edges as one that lists it once. A triangle with no area
/// faces nowhere and is passed over, and so is one that names a corner the
/// mesh lacks: [`crate::drawable::drawable`] reports that mesh.
///
/// The edges come in the same order every time, so that two pictures of one
/// scene are the same byte for byte.
pub(crate) fn feature_edges(mesh: &Mesh) -> Vec<Line> {
    // Each place gets one number, in the order the places are first used.
    let mut number_of: HashMap<[u64; 3], usize> = HashMap::new();
    let mut numbered = |place: DVec3| -> usize {
        // Adding zero turns a minus zero into a plus zero, which is the
        // same place written with other bits.
        let key = place.to_array().map(|value| (value + 0.0).to_bits());
        let next = number_of.len();
        *number_of.entry(key).or_insert(next)
    };
    let corner = |index: u32| {
        usize::try_from(index)
            .ok()
            .and_then(|index| mesh.positions.get(index))
            .map(|position| DVec3::from_array(*position))
    };

    let closest = SMALLEST_TURN_DEGREES.to_radians().cos();
    let mut meetings: BTreeMap<(usize, usize), Meeting> = BTreeMap::new();
    for &[a, b, c] in &mesh.triangles {
        let (Some(a), Some(b), Some(c)) = (corner(a), corner(b), corner(c)) else {
            continue;
        };
        let faces = (b - a).cross(c - a).normalize_or_zero();
        if faces == DVec3::ZERO {
            continue;
        }
        let corners = [(numbered(a), a), (numbered(b), b), (numbered(c), c)];
        for (from, to) in [(0, 1), (1, 2), (2, 0)] {
            let ((first, first_place), (second, second_place)) = (corners[from], corners[to]);
            let (key, ends) = if first <= second {
                ((first, second), [first_place, second_place])
            } else {
                ((second, first), [second_place, first_place])
            };
            let meeting = meetings.entry(key).or_insert(Meeting {
                ends,
                first_faces: faces,
                last_faces: faces,
                triangles: 0,
                turns: false,
            });
            meeting.triangles += 1;
            meeting.last_faces = faces;
            meeting.turns |= meeting.first_faces.dot(faces) < closest;
        }
    }
    meetings
        .into_values()
        .filter(|meeting| meeting.triangles != 2 || meeting.turns)
        .map(|meeting| Line {
            ends: meeting.ends,
            faces: if meeting.triangles <= 2 {
                [meeting.first_faces, meeting.last_faces]
            } else {
                [DVec3::ZERO; 2]
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_shapes::{box_mesh, together};

    /// The length of each edge, sorted, to the nearest thousandth.
    fn lengths(edges: &[Line]) -> Vec<f64> {
        let mut lengths: Vec<f64> = edges
            .iter()
            .map(|line| (line.ends[0].distance(line.ends[1]) * 1000.0).round() / 1000.0)
            .collect();
        lengths.sort_by(f64::total_cmp);
        lengths
    }

    /// A box has twelve edges, four of each of its three sizes. Its twelve
    /// triangles have 18 lines between them; the six that cross a face are
    /// not edges. The box is 30 x 20 x 10 mm, so a line across a face would
    /// be 36.056, 31.623 or 22.361 mm long, and none of the twelve is.
    #[test]
    fn a_box_has_twelve_edges_and_no_line_across_a_face() {
        let edges = feature_edges(&box_mesh([1.0, 2.0, 3.0], [31.0, 22.0, 13.0]));
        assert_eq!(
            lengths(&edges),
            [
                10.0, 10.0, 10.0, 10.0, 20.0, 20.0, 20.0, 20.0, 30.0, 30.0, 30.0, 30.0
            ]
        );
        // Every end is a corner of the box.
        for end in edges.iter().flat_map(|line| line.ends) {
            assert!(
                [1.0, 31.0].contains(&end.x)
                    && [2.0, 22.0].contains(&end.y)
                    && [3.0, 13.0].contains(&end.z),
                "{end:?}"
            );
        }
    }

    /// Each edge of a box knows the two faces that meet at it.
    ///
    /// The box runs from (1, 2, 3) to (31, 22, 13). Its edge along X at the
    /// lowest y and the lowest z, from (1, 2, 3) to (31, 2, 3), is where the
    /// face that points along -Y meets the one that points along -Z. The
    /// upright edge at the highest x and y is where +X meets +Y.
    ///
    /// For every edge: both faces have length one, are square to the edge
    /// and to each other, and point away from the middle of the box, which
    /// is (16, 12, 8).
    #[test]
    fn an_edge_of_a_box_knows_the_two_faces_beside_it() {
        let edges = feature_edges(&box_mesh([1.0, 2.0, 3.0], [31.0, 22.0, 13.0]));
        let faces_of = |ends: [DVec3; 2]| {
            let edge = edges
                .iter()
                .find(|edge| edge.ends == ends || edge.ends == [ends[1], ends[0]])
                .unwrap();
            let mut faces = edge.faces.map(|face| face.to_array());
            faces.sort_by(|a, b| a.partial_cmp(b).unwrap());
            faces
        };
        assert_eq!(
            faces_of([DVec3::new(1.0, 2.0, 3.0), DVec3::new(31.0, 2.0, 3.0)]),
            [[0.0, -1.0, 0.0], [0.0, 0.0, -1.0]]
        );
        assert_eq!(
            faces_of([DVec3::new(31.0, 22.0, 3.0), DVec3::new(31.0, 22.0, 13.0)]),
            [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0]]
        );

        let middle = DVec3::new(16.0, 12.0, 8.0);
        for edge in &edges {
            let along = edge.ends[1] - edge.ends[0];
            let outward = (edge.ends[0] + edge.ends[1]) / 2.0 - middle;
            let [first, second] = edge.faces;
            assert_eq!(first.dot(second), 0.0, "{edge:?}");
            for face in [first, second] {
                assert_eq!(face.length(), 1.0, "{edge:?}");
                assert_eq!(face.dot(along), 0.0, "{edge:?}");
                assert!(face.dot(outward) > 0.0, "{edge:?}");
            }
        }
    }

    /// Two triangles that share the line from (0, 0, 0) to (1, 0, 0), the
    /// second folded up from the first by `degrees` about that line.
    ///
    /// The first lies flat and faces +Z. The second has its third corner at
    /// (0, -cos, sin) and its corners in the order that makes it face (0,
    /// sin, cos): (0, -cos, sin) x (1, 0, 0) = (0, sin, cos). The angle
    /// between (0, 0, 1) and that is `degrees`.
    fn folded(degrees: f64) -> Mesh {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Mesh {
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, -cos, sin],
            ],
            triangles: vec![[0, 1, 2], [0, 3, 1]],
        }
    }

    /// The line between two faces is an edge when the surface turns by more
    /// than 20 degrees there, and not when it turns by less. The four lines
    /// round the outside have one triangle each and are always drawn.
    #[test]
    fn a_fold_is_an_edge_only_when_it_is_sharp_enough() {
        let shared = [DVec3::ZERO, DVec3::X];
        for (degrees, is_an_edge) in [
            (0.0, false),
            (15.0, false),
            (19.0, false),
            (21.0, true),
            (45.0, true),
            (90.0, true),
            (170.0, true),
        ] {
            let edges = feature_edges(&folded(degrees));
            assert_eq!(
                edges.iter().any(|line| line.ends == shared),
                is_an_edge,
                "a fold of {degrees} degrees"
            );
            assert_eq!(
                edges.len(),
                if is_an_edge { 5 } else { 4 },
                "a fold of {degrees} degrees"
            );
            // A line round the outside has its one face on both sides. The
            // fold itself has the flat face, +Z, and the folded one.
            for edge in &edges {
                if edge.ends == shared {
                    assert_eq!(edge.faces[0], DVec3::Z);
                    assert!(edge.faces[1].dot(DVec3::Z) < 0.94, "{edge:?}");
                } else {
                    assert_eq!(edge.faces[0], edge.faces[1], "{edge:?}");
                }
            }
        }
    }

    /// A box whose every triangle has three corners of its own, 36 in all
    /// where a box has 8 places, still has twelve edges: corners are known
    /// by where they are. A minus zero is the same place as a zero.
    #[test]
    fn corners_at_one_place_are_one_corner() {
        let whole = box_mesh([0.0, 0.0, 0.0], [30.0, 20.0, 10.0]);
        let mut apart = Mesh::default();
        for triangle in &whole.triangles {
            let first = u32::try_from(apart.positions.len()).unwrap();
            for index in triangle {
                let mut place = whole.positions[*index as usize];
                // Every other triangle writes its zeros as minus zero.
                if first % 2 == 0 {
                    place = place.map(|value| if value == 0.0 { -0.0 } else { value });
                }
                apart.positions.push(place);
            }
            apart.triangles.push([first, first + 1, first + 2]);
        }
        assert_eq!(apart.positions.len(), 36);
        assert_eq!(
            lengths(&feature_edges(&apart)),
            lengths(&feature_edges(&whole))
        );
        assert_eq!(feature_edges(&apart).len(), 12);
    }

    /// Two boxes in one mesh that share an edge: the line they share has
    /// four triangles on it and is drawn once. The boxes are 10 mm cubes,
    /// one from the origin and one from (10, 10, 0), so they touch along the
    /// upright line at x = 10, y = 10. Twelve edges each, less the one that
    /// is the same line: 23.
    #[test]
    fn a_line_where_two_solids_touch_is_one_edge() {
        let both = together(
            box_mesh([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]),
            &box_mesh([10.0, 10.0, 0.0], [20.0, 20.0, 10.0]),
        );
        let edges = feature_edges(&both);
        assert_eq!(edges.len(), 23);
        let shared = [DVec3::new(10.0, 10.0, 0.0), DVec3::new(10.0, 10.0, 10.0)];
        let found = edges
            .iter()
            .filter(|edge| edge.ends == shared || edge.ends == [shared[1], shared[0]])
            .count();
        assert_eq!(found, 1);
        // With four faces on it, it has no two sides, and is seen from
        // anywhere. Every other edge has its two.
        for edge in &edges {
            let touching = edge.ends == shared || edge.ends == [shared[1], shared[0]];
            assert_eq!(edge.faces == [DVec3::ZERO; 2], touching, "{edge:?}");
        }
    }

    /// A triangle with no area and one that names a corner the mesh lacks
    /// add no edge and cause no panic, and an empty mesh has no edges.
    #[test]
    fn a_triangle_that_faces_nowhere_adds_no_edge() {
        let mut mesh = box_mesh([0.0, 0.0, 0.0], [30.0, 20.0, 10.0]);
        // Two corners at one place, then a corner that is not there.
        mesh.triangles.push([0, 1, 1]);
        mesh.triangles.push([0, 1, 99]);
        assert_eq!(feature_edges(&mesh).len(), 12);
        assert!(feature_edges(&Mesh::default()).is_empty());
    }

    /// The same mesh gives the same edges in the same order every time.
    #[test]
    fn the_edges_come_in_the_same_order_every_time() {
        let mesh = box_mesh([-5.0, 0.0, 2.0], [5.0, 7.0, 9.0]);
        let first = feature_edges(&mesh);
        for _ in 0..20 {
            assert_eq!(feature_edges(&mesh), first);
        }
    }
}
