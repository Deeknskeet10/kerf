// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Lines in the form they are handed to the adapter in.
//!
//! The graphics library draws a line one pixel wide and no wider, and each
//! driver has its own idea of which pixels that is. So a line here is a thin
//! rectangle of two triangles that always faces the eye: its width is in
//! pixels and is set when it is drawn, which is how a selected part gets a
//! heavier outline than an unmarked one from the same corners. `lines.wgsl`
//! does the widening.

use glam::DVec3;

/// A line to draw: an edge of a part, or a line of the ground's grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Line {
    /// The two ends, in millimetres in the frame of whatever the line is
    /// part of.
    pub(crate) ends: [DVec3; 2],
    /// For an edge of a solid, the way the faces on either side of it face,
    /// each of length one. An edge with one face on it has that face twice.
    /// All zero for a line that is no edge between two faces.
    ///
    /// A selected part's outline is drawn through whatever stands in front
    /// of it. Drawn whole, that would show the part's far edges through its
    /// own near faces, like a box made of glass. So that pass leaves out an
    /// edge whose faces both turn away from the eye, and these say which
    /// those are.
    pub(crate) faces: [DVec3; 2],
}

impl Line {
    /// A line that is no edge between two faces, and is seen from anywhere.
    pub(crate) const fn plain(ends: [DVec3; 2]) -> Self {
        Self {
            ends,
            faces: [DVec3::ZERO; 2],
        }
    }
}

/// One corner of the rectangle a line is drawn as.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct LineCorner {
    /// The end of the line this corner belongs to, in millimetres in the
    /// frame of whatever the line is part of.
    pub(crate) at: [f32; 3],
    /// The line's other end.
    pub(crate) toward: [f32; 3],
    /// Which side of the line the corner is on, looking from `at` towards
    /// `toward`: 1 for the left, -1 for the right.
    pub(crate) side: f32,
    /// [`Line::faces`], the same at all six corners of a line.
    pub(crate) faces: [[f32; 3]; 2],
}

/// Six corners for each line: the two triangles of its rectangle.
///
/// Seen from the first end looking at the second, the rectangle's corners
/// are the first end's left and right and the second end's left and right.
/// The second end looks back the other way, so what is its own right is the
/// first end's left.
pub(crate) fn line_corners(lines: &[Line]) -> Vec<LineCorner> {
    let mut corners = Vec::with_capacity(lines.len().saturating_mul(6));
    for line in lines {
        let [first, second] = line.ends.map(|end| end.as_vec3().to_array());
        let faces = line.faces.map(|face| face.as_vec3().to_array());
        let at_first = |side| LineCorner {
            at: first,
            toward: second,
            side,
            faces,
        };
        let at_second = |side| LineCorner {
            at: second,
            toward: first,
            side,
            faces,
        };
        corners.extend([
            at_first(1.0),
            at_first(-1.0),
            at_second(1.0),
            at_first(1.0),
            at_second(1.0),
            at_second(-1.0),
        ]);
    }
    corners
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the shader puts a corner, for a line that already lies in the
    /// picture: out to the side by half the width, and back past its own end
    /// by as much, so that two lines that meet at a corner of a part leave
    /// no notch. This is the arithmetic of `lines.wgsl`, in two dimensions.
    fn widened(corner: &LineCorner, half_width: f32) -> [f32; 2] {
        let along = [
            corner.toward[0] - corner.at[0],
            corner.toward[1] - corner.at[1],
        ];
        let length = along[0].hypot(along[1]);
        let along = [along[0] / length, along[1] / length];
        let left = [-along[1], along[0]];
        [
            corner.at[0] + (left[0] * corner.side - along[0]) * half_width,
            corner.at[1] + (left[1] * corner.side - along[1]) * half_width,
        ]
    }

    /// A line from (10, 5) to (30, 5), 4 wide, by hand: its rectangle runs
    /// from x = 8 to 32, two past each end, and from y = 3 to 7. The two
    /// triangles cover it once: their areas are 48 each, and the rectangle's
    /// is 24 x 4 = 96.
    #[test]
    fn a_line_becomes_two_triangles_that_cover_its_rectangle() {
        let corners = line_corners(&[Line::plain([
            DVec3::new(10.0, 5.0, 0.0),
            DVec3::new(30.0, 5.0, 0.0),
        ])]);
        assert_eq!(corners.len(), 6);
        let places: Vec<[f32; 2]> = corners.iter().map(|corner| widened(corner, 2.0)).collect();
        assert_eq!(
            places,
            [
                [8.0, 7.0],
                [8.0, 3.0],
                [32.0, 3.0],
                [8.0, 7.0],
                [32.0, 3.0],
                [32.0, 7.0]
            ]
        );
        let area = |[a, b, c]: [[f32; 2]; 3]| {
            ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.0
        };
        assert_eq!(area([places[0], places[1], places[2]]), 48.0);
        assert_eq!(area([places[3], places[4], places[5]]), 48.0);
    }

    /// All six corners of a line carry the line's two faces, so the shader
    /// decides the same way at each of them whether the line is drawn.
    #[test]
    fn every_corner_of_a_line_carries_its_faces() {
        let line = Line {
            ends: [DVec3::ZERO, DVec3::X],
            faces: [DVec3::Y, DVec3::NEG_Z],
        };
        let corners = line_corners(&[line, Line::plain([DVec3::ZERO, DVec3::Z])]);
        assert_eq!(corners.len(), 12);
        for corner in &corners[..6] {
            assert_eq!(corner.faces, [[0.0, 1.0, 0.0], [0.0, 0.0, -1.0]]);
        }
        for corner in &corners[6..] {
            assert_eq!(corner.faces, [[0.0; 3]; 2]);
        }
    }

    #[test]
    fn no_lines_are_no_corners() {
        assert!(line_corners(&[]).is_empty());
    }

    /// The shader reads a corner as three numbers, three numbers, one, and
    /// twice three more: thirteen numbers of four bytes, with nothing
    /// between them.
    #[test]
    fn a_line_corner_is_laid_out_as_the_shader_reads_it() {
        assert_eq!(size_of::<LineCorner>(), 52);
        assert_eq!(std::mem::offset_of!(LineCorner, toward), 12);
        assert_eq!(std::mem::offset_of!(LineCorner, side), 24);
        assert_eq!(std::mem::offset_of!(LineCorner, faces), 28);
    }
}
