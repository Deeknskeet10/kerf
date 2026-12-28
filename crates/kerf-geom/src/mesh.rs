// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Triangle meshes, and the check that says whether one is a sound solid.

use std::collections::HashMap;

use crate::RigidMm;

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

    /// The box around the mesh, in millimetres: its lowest corner, then its
    /// highest.
    ///
    /// Only corners that a triangle uses count, so a corner left over in
    /// `positions` does not stretch the box. `None` if the mesh has no
    /// triangles: an empty solid has no box.
    ///
    /// Also `None` if any coordinate of a corner in use is not a finite
    /// number. A box with such a coordinate would put a camera nowhere and
    /// a size check on nothing, and a box over the finite corners alone
    /// would hide that the mesh is broken. A caller that must tell "empty"
    /// from "broken" asks [`Mesh::is_empty`] or [`check_mesh`].
    ///
    /// An index past the last corner names no position and is passed over;
    /// [`check_mesh`] reports such a mesh as not closed.
    #[must_use]
    pub fn bounds(&self) -> Option<([f64; 3], [f64; 3])> {
        let mut bounds: Option<([f64; 3], [f64; 3])> = None;
        for &index in self.triangles.iter().flatten() {
            let Some(corner) = self.positions.get(index as usize) else {
                continue;
            };
            if !corner.iter().all(|value| value.is_finite()) {
                return None;
            }
            let (lowest, highest) = bounds.get_or_insert((*corner, *corner));
            for ((low, high), value) in lowest.iter_mut().zip(highest.iter_mut()).zip(corner) {
                *low = low.min(*value);
                *high = high.max(*value);
            }
        }
        bounds
    }

    /// The mesh where `stands` puts it: every corner turned and then
    /// shifted, the triangles as they were.
    ///
    /// A part's mesh is worked out in the part's own frame. This is the
    /// same mesh where the part stands in the project, for a file that
    /// holds the whole model. A crate that writes such a file is handed
    /// corners already in millimetres in the project's frame, and does no
    /// sums of its own on them (`AGENTS.md`: lengths become floats in this
    /// crate).
    ///
    /// `stands` must be a rotation and a shift, as [`RigidMm`] says, so the
    /// triangles keep facing outwards and the solid keeps its volume.
    #[must_use]
    pub fn placed(&self, stands: &RigidMm) -> Self {
        Self {
            positions: self
                .positions
                .iter()
                .map(|corner| stands.apply(*corner))
                .collect(),
            triangles: self.triangles.clone(),
        }
    }

    /// The centre of mass of the solid the mesh encloses, in millimetres,
    /// taking the wood to weigh the same everywhere.
    ///
    /// The volume alone cannot say where a cut is: a mortise moved along a
    /// part leaves the volume, the box around the part and the number of
    /// faces as they were. The centre of mass moves with it.
    ///
    /// Only meaningful for a mesh that [`check_mesh`] calls valid. `None` if
    /// the mesh has no triangles, if a corner in use is not a finite number,
    /// or if the enclosed volume is not above zero, as for a mesh that is
    /// inside out. An index past the last corner is passed over, as in
    /// [`Mesh::bounds`].
    #[must_use]
    pub fn centre_of_mass(&self) -> Option<[f64; 3]> {
        // Summed about a corner of the mesh and not the origin, for the
        // reason given in `check_mesh`.
        let mut reference: Option<[f64; 3]> = None;
        let mut volume_times_six = 0.0;
        // The sum, over the tetrahedra from the reference corner to each
        // triangle, of six times the volume times four times the centre.
        let mut moment = [0.0_f64; 3];
        for &[a, b, c] in &self.triangles {
            let corner = |index: u32| self.positions.get(index as usize).copied();
            let (Some(at_a), Some(at_b), Some(at_c)) = (corner(a), corner(b), corner(c)) else {
                continue;
            };
            let reference = *reference.get_or_insert(at_a);
            let (to_a, to_b, to_c) = (
                subtract(at_a, reference),
                subtract(at_b, reference),
                subtract(at_c, reference),
            );
            let six_volumes = dot(to_a, cross(to_b, to_c));
            volume_times_six += six_volumes;
            // A tetrahedron's centre is the mean of its four corners, and
            // the reference corner is at zero here.
            for (axis, sum) in moment.iter_mut().enumerate() {
                *sum += six_volumes * (to_a[axis] + to_b[axis] + to_c[axis]);
            }
        }
        let reference = reference?;
        if !(volume_times_six > 0.0 && volume_times_six.is_finite()) {
            return None;
        }
        let centre =
            [0, 1, 2].map(|axis| reference[axis] + moment[axis] / (4.0 * volume_times_six));
        centre
            .iter()
            .all(|value| value.is_finite())
            .then_some(centre)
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
    /// Every coordinate is a finite number. This looks at every corner in
    /// `positions`, also one that no triangle uses.
    pub finite: bool,
    /// The enclosed volume in cubic millimetres. Negative if the mesh is
    /// inside out: the three flags do not see that, only this sign does.
    /// Only meaningful if the mesh is valid.
    pub volume_mm3: f64,
    /// How many closed shells there are: groups of triangles joined through
    /// shared edges. Zero for an empty mesh. A solid piece is one shell, and
    /// a closed hollow inside a piece is a shell of its own, so a part with
    /// one such hollow reports two.
    ///
    /// Only a shared edge joins triangles. Two shells that meet at one
    /// corner and use the same index for it are still two shells, and the
    /// mesh is still valid.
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
///
/// # What it does not see
///
/// It looks at how the triangles are joined by their indices, never at
/// where they are. So it calls some meshes valid that are not a solid. The
/// review of milestone 0 ran these:
///
/// - Two shells in the same place, each with its own corners: valid, twice
///   the volume, 2 bodies.
/// - A shell and its inside-out copy, each with its own corners: valid, a
///   volume of zero, 2 bodies. Two triangles back to back are the same in
///   small: valid, zero, 1 body.
/// - Surfaces that pass through each other: nothing here looks for that.
/// - A coordinate near the largest float is finite, so the mesh is valid,
///   and the volume worked out from it is not a number.
///
/// # Where the volume loses digits
///
/// The volume here and [`Mesh::centre_of_mass`] are each summed about one
/// corner of the whole mesh. For one compact part that costs no digits,
/// wherever the part is. With bodies far apart in one mesh, that corner is
/// far from all of them but one, and digits go. Measured in the review on
/// two boxes of about two litres each at opposite corners of a cube: with
/// the cube 10 m across, the volume is off by 5e-12 of the whole, well
/// inside the plan's rule of 1e-9; 100 m across, by 5e-9; 1 km across, by
/// 1e-5, and the centre of mass by 3 mm. Apart along one axis only, at
/// 2.2 km, it is still off by under 1e-11. Hundreds of kilometres apart,
/// further than a [`crate::Solid`] reaches but not further than moves can
/// put two parts, the sign of the volume is lost too.
#[must_use]
pub fn check_mesh(mesh: &Mesh) -> MeshReport {
    let finite = mesh
        .positions
        .iter()
        .flatten()
        .all(|value| value.is_finite());
    let corner = |index: u32| mesh.positions.get(index as usize).copied();

    // Volumes are summed about a corner of the mesh, not the origin, so that
    // one part far from the origin does not lose digits. Bodies far apart in
    // one mesh still do: see this function's documentation. The corner is
    // the first one a counted triangle uses: a corner that no triangle uses
    // may lie anywhere, and summing about one far away loses the same
    // digits.
    let mut reference: Option<[f64; 3]> = None;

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
        let reference = *reference.get_or_insert(at_a);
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

    /// A box of 88.9 x 38.1 x 2438.4 mm, sizes that no float holds exactly,
    /// with a corner at (10000.1, 10000.1, 10000.1): about 10 m from the
    /// origin along every axis, and with no corner on a whole number, so
    /// that a sum about the origin would not come out exact by luck.
    ///
    /// 88.9 x 38.1 = 3,387.09, and 3,387.09 x 2,438.4 = 6,774,180 +
    /// 1,354,836 + 130,064.256 = 8,259,080.256 mm3.
    ///
    /// The volume is summed about a corner of the mesh and is right to
    /// 1e-6 mm3. Summed about the origin it would be off by about 5e-5.
    /// A box 2 by 3 by 4 mm at the origin, turned a quarter turn about Z
    /// (X to Y, Y to minus X) and then shifted by (10, 20, 30). Its corner
    /// (2, 3, 4) turns to (-3, 2, 4) and lands at (7, 22, 34). So the box
    /// runs from 7 to 10 along X, 20 to 22 along Y and 30 to 34 along Z,
    /// and still holds 2 x 3 x 4 = 24 mm3 as one sound body.
    #[test]
    fn a_placed_mesh_is_the_same_solid_where_it_stands() {
        let at_home = box_mesh([0.0; 3], [2.0, 3.0, 4.0]);
        let stands = RigidMm {
            rotation: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            translation: [10.0, 20.0, 30.0],
        };
        let placed = at_home.placed(&stands);
        assert_eq!(placed.triangles, at_home.triangles);
        assert_eq!(placed.positions[7], [7.0, 22.0, 34.0]);
        assert_eq!(
            placed.bounds(),
            Some(([7.0, 20.0, 30.0], [10.0, 22.0, 34.0]))
        );
        let report = check_mesh(&placed);
        assert!(report.is_valid());
        assert_eq!((report.volume_mm3, report.bodies), (24.0, 1));
        // Standing where it is, it is the mesh it was.
        assert_eq!(at_home.placed(&RigidMm::IDENTITY), at_home);
    }

    #[test]
    fn a_box_far_from_the_origin_keeps_its_volume() {
        let far = 10_000.1;
        let report = check_mesh(&box_mesh(
            [far, far, far],
            [far + 88.9, far + 38.1, far + 2438.4],
        ));
        assert!(report.is_valid());
        assert!(
            (report.volume_mm3 - 8_259_080.256).abs() <= 1e-6,
            "{}",
            report.volume_mm3
        );
    }

    /// The 10 x 10 x 10 mm cube, 1,000 mm3, with one more corner in
    /// `positions` that no triangle uses, 9,000 km away and first in the
    /// list. The volume is summed about a corner that a triangle uses, so it
    /// is still exactly 1,000.
    #[test]
    fn a_corner_no_triangle_uses_does_not_spoil_the_volume() {
        let cube = box_mesh([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        let mut positions = vec![[9e9, 9e9, 9e9]];
        positions.extend(&cube.positions);
        let mesh = Mesh {
            positions,
            triangles: cube
                .triangles
                .iter()
                .map(|triangle| triangle.map(|index| index + 1))
                .collect(),
        };
        let report = check_mesh(&mesh);
        assert!(report.is_valid());
        assert_eq!(report.volume_mm3, 1000.0);
        assert_eq!(report.bodies, 1);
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

    /// The middle of a box from (10, 20, 30) to (40, 40, 40) is at
    /// (10 + 40) / 2 = 25, (20 + 40) / 2 = 30 and (30 + 40) / 2 = 35.
    #[test]
    fn the_centre_of_mass_of_a_box_is_its_middle() {
        let mesh = box_mesh([10.0, 20.0, 30.0], [40.0, 40.0, 40.0]);
        assert_eq!(mesh.centre_of_mass(), Some([25.0, 30.0, 35.0]));
    }

    /// Two boxes weigh in by volume. A 10 mm cube with its middle at
    /// (5, 5, 5) holds 1,000 mm3. A box 20 x 10 x 10 from X = 100 has its
    /// middle at (110, 5, 5) and holds 2,000 mm3. Along X the centre is at
    /// (1,000 x 5 + 2,000 x 110) / 3,000 = 225,000 / 3,000 = 75. Along Y and
    /// Z both middles are at 5.
    #[test]
    fn the_centre_of_mass_weighs_each_piece_by_its_volume() {
        let small = box_mesh([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        let large = box_mesh([100.0, 0.0, 0.0], [120.0, 10.0, 10.0]);
        let centre = together(small, &large).centre_of_mass().unwrap();
        for (found, expected) in centre.iter().zip([75.0, 5.0, 5.0]) {
            assert!((found - expected).abs() < 1e-12, "{centre:?}");
        }
    }

    /// A hollow takes away what it would have weighed. A box 30 x 10 x 10
    /// holds 3,000 mm3 with its middle at X = 15. A closed hollow 10 x 10 x
    /// 10 inside it from X = 20, which here reaches the faces only so that
    /// the numbers stay whole, would hold 1,000 mm3 with its middle at
    /// X = 25. What is left holds 2,000 mm3, with its centre at
    /// (3,000 x 15 - 1,000 x 25) / 2,000 = 20,000 / 2,000 = 10.
    #[test]
    fn a_hollow_moves_the_centre_of_mass_away_from_itself() {
        let outer = box_mesh([0.0, 0.0, 0.0], [30.0, 10.0, 10.0]);
        let mut hollow = box_mesh([20.0, 0.0, 0.0], [30.0, 10.0, 10.0]);
        for triangle in &mut hollow.triangles {
            triangle.swap(1, 2);
        }
        let centre = together(outer, &hollow).centre_of_mass().unwrap();
        for (found, expected) in centre.iter().zip([10.0, 5.0, 5.0]) {
            assert!((found - expected).abs() < 1e-12, "{centre:?}");
        }
    }

    /// About a kilometre from the origin along every axis, which is inside
    /// the reach of a solid, a box still has its centre in its middle: the
    /// sum is taken about a corner of the mesh, so the distance costs no
    /// digits.
    ///
    /// The numbers are ones no float holds exactly, so that a sum about the
    /// origin cannot come out right by luck. The box has a corner at
    /// (1,000,000.1, 900,000.3, -800,000.7) and is 70.3 x 25.7 x 1200.9 mm,
    /// so its middle is at
    ///
    /// - 1,000,000.1 + 70.3 / 2 = 1,000,000.1 + 35.15 = 1,000,035.25
    /// - 900,000.3 + 25.7 / 2 = 900,000.3 + 12.85 = 900,013.15
    /// - -800,000.7 + 1200.9 / 2 = -800,000.7 + 600.45 = -799,400.25
    ///
    /// Every coordinate here is between 2^19 and 2^20 mm from zero, where
    /// one float step is 2^-33 mm, about 1.2e-10 mm. A corner as stored is
    /// within a step of its decimal and the answer is rounded again, so the
    /// centre is held to 1e-9 mm, under nine steps. Summed about the origin
    /// it misses by about 3 mm along each axis: 3.6, 3.2 and 2.9 mm, with
    /// that fault planted.
    #[test]
    fn the_centre_of_mass_far_from_the_origin_keeps_its_digits() {
        let corner = [1_000_000.1, 900_000.3, -800_000.7];
        let mesh = box_mesh(
            corner,
            [corner[0] + 70.3, corner[1] + 25.7, corner[2] + 1200.9],
        );
        let centre = mesh.centre_of_mass().unwrap();
        for (found, expected) in centre.iter().zip([1_000_035.25, 900_013.15, -799_400.25]) {
            assert!((found - expected).abs() <= 1e-9, "{centre:?}");
        }
    }

    #[test]
    fn there_is_no_centre_of_mass_without_a_volume_above_zero() {
        assert_eq!(Mesh::default().centre_of_mass(), None);

        let mut inside_out = box_mesh([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]);
        for triangle in &mut inside_out.triangles {
            triangle.swap(1, 2);
        }
        assert_eq!(inside_out.centre_of_mass(), None);

        let mut broken = box_mesh([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]);
        broken.positions[3][1] = f64::NAN;
        assert_eq!(broken.centre_of_mass(), None);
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

    /// `finite` looks at every corner in `positions`, also one that no
    /// triangle uses. A box that is sound in every other way, 10 x 20 x 30 =
    /// 6,000 mm3, with one more corner that is not a finite number: not
    /// finite and so not valid, and nothing else about it changes.
    #[test]
    fn a_coordinate_that_is_not_a_number_is_reported_in_a_corner_no_triangle_uses() {
        for broken in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut mesh = box_mesh([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]);
            mesh.positions.push([0.0, broken, 0.0]);
            let report = check_mesh(&mesh);
            assert!(!report.finite, "{broken}");
            assert!(!report.is_valid(), "{broken}");
            assert!(report.closed && report.consistently_oriented, "{broken}");
            assert_eq!((report.volume_mm3, report.bodies), (6000.0, 1));
        }
    }

    #[test]
    fn an_index_past_the_last_corner_is_reported_as_open() {
        let mut mesh = box_mesh([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]);
        mesh.triangles[0][0] = 8;
        let report = check_mesh(&mesh);
        assert!(!report.closed);
        assert!(!report.is_valid());

        // A whole closed box and one more triangle that names a corner which
        // is not there. That triangle adds to no edge, so every edge still
        // has its two triangles: only the missing corner makes it open.
        let mut mesh = box_mesh([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]);
        mesh.triangles.push([0, 1, 99]);
        let report = check_mesh(&mesh);
        assert!(!report.closed);
        assert!(!report.is_valid());
        assert!(report.consistently_oriented);
    }

    /// Two unit cubes that meet at the corner (1, 1, 1) and use one index
    /// for it. No edge is shared, so they are two shells, every edge has its
    /// two triangles, and the mesh is valid: 1 + 1 = 2 mm3.
    #[test]
    fn two_shells_that_share_one_corner_index_are_two_valid_shells() {
        let first = box_mesh([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
        let second = box_mesh([1.0, 1.0, 1.0], [2.0, 2.0, 2.0]);
        let mut mesh = together(first, &second);
        // The second cube's corner 0 is the first's corner 7.
        for triangle in &mut mesh.triangles[12..] {
            for index in triangle {
                if *index == 8 {
                    *index = 7;
                }
            }
        }
        assert_eq!(mesh.positions[7], mesh.positions[8]);
        let report = check_mesh(&mesh);
        assert!(report.is_valid());
        assert_eq!(report.bodies, 2);
        assert_eq!(report.volume_mm3, 2.0);
    }

    /// A box from (-5, 2, 7) to (5, 22, 37): 5 - -5 = 10 wide, 22 - 2 = 20
    /// deep, 37 - 7 = 30 high.
    #[test]
    fn the_bounds_of_a_box_are_its_two_corners() {
        let mesh = box_mesh([-5.0, 2.0, 7.0], [5.0, 22.0, 37.0]);
        let (lowest, highest) = mesh.bounds().unwrap();
        assert_eq!(lowest, [-5.0, 2.0, 7.0]);
        assert_eq!(highest, [5.0, 22.0, 37.0]);
        assert_eq!(
            [
                highest[0] - lowest[0],
                highest[1] - lowest[1],
                highest[2] - lowest[2]
            ],
            [10.0, 20.0, 30.0]
        );
    }

    /// A 10 x 20 x 30 box at the origin and a 1 x 1 x 1 box from X = 50:
    /// together they reach from (0, 0, 0) to (51, 20, 30). A corner at
    /// (1000, 1000, 1000) that no triangle uses changes nothing.
    #[test]
    fn the_bounds_cover_every_triangle_and_no_unused_corner() {
        let mut mesh = together(
            box_mesh([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]),
            &box_mesh([50.0, 0.0, 0.0], [51.0, 1.0, 1.0]),
        );
        mesh.positions.push([1000.0, 1000.0, 1000.0]);
        assert_eq!(mesh.bounds(), Some(([0.0, 0.0, 0.0], [51.0, 20.0, 30.0])));

        // An index past the last corner names nothing and is passed over.
        mesh.triangles.push([0, 1, 99]);
        assert_eq!(mesh.bounds(), Some(([0.0, 0.0, 0.0], [51.0, 20.0, 30.0])));
    }

    #[test]
    fn a_mesh_without_triangles_has_no_bounds() {
        assert_eq!(Mesh::default().bounds(), None);
        let corners_only = Mesh {
            positions: vec![[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]],
            triangles: Vec::new(),
        };
        assert_eq!(corners_only.bounds(), None);
        // Nor has one whose only triangle names no corner that exists.
        let nothing_named = Mesh {
            positions: vec![[1.0, 2.0, 3.0]],
            triangles: vec![[7, 8, 9]],
        };
        assert_eq!(nothing_named.bounds(), None);
    }

    /// A coordinate in use that is not a finite number: no bounds, and no
    /// panic. The same value in a corner no triangle uses is not looked at.
    #[test]
    fn a_coordinate_that_is_not_a_number_leaves_no_bounds() {
        let sound = box_mesh([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]);
        for broken in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut mesh = sound.clone();
            mesh.positions[3][1] = broken;
            assert_eq!(mesh.bounds(), None);

            let mut unused = sound.clone();
            unused.positions.push([broken, 0.0, 0.0]);
            assert_eq!(unused.bounds(), Some(([0.0, 0.0, 0.0], [10.0, 20.0, 30.0])));
        }
    }
}
