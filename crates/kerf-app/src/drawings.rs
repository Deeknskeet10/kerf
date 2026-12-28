// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The toolbar's pictures, drawn by Kerf with egui's painter.
//!
//! Each is a few lines on a square of [`SIZE`] points, in one colour: the
//! button's text colour, so a picture follows the window's look and greys
//! out with its button. No picture comes from a font or a file (ADR 0019).
//!
//! A line one point wide lies on the middle of a pixel row, at half a
//! point, and a line two points wide on a whole point, so that both are
//! crisp at one pixel to the point and at two. The squares are laid on
//! whole points.
//!
//! A picture never stands alone: every button that shows one says its name,
//! its key and what it does when the pointer rests on it.

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, pos2, vec2};
use kerf_core::Axis;

use crate::session::axis_name;

/// How wide and tall a picture is, in points.
pub const SIZE: f32 = 20.0;

/// One of the pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawing {
    /// An arrow that bends back to the left.
    Undo,
    /// The same, to the right.
    Redo,
    /// The pointer with a plus beside it: each click adds a part.
    SelectSeveral,
    /// Two boards meeting at a corner.
    Join,
    /// One board, and a copy of it laid over it.
    Duplicate,
    /// A bin.
    Delete,
    /// The axis, with an arrow turning round it and its letter.
    Turn(Axis),
    /// An eye, struck through.
    Hide,
    /// One block, and a dashed frame round the place the others were.
    Isolate,
    /// An open eye, with lines round it.
    ShowAll,
    /// A box with the edges it hides dashed.
    XRay,
    /// A joint's mark in the view: a tick on a leader from a dot.
    JointMarks,
    /// A box between the four corners of a frame.
    FrameAll,
}

impl Drawing {
    /// Every picture, for the sheet that shows them all.
    #[cfg(test)]
    pub const ALL: [Self; 15] = [
        Self::Undo,
        Self::Redo,
        Self::SelectSeveral,
        Self::Join,
        Self::Duplicate,
        Self::Delete,
        Self::Turn(Axis::X),
        Self::Turn(Axis::Y),
        Self::Turn(Axis::Z),
        Self::Hide,
        Self::Isolate,
        Self::ShowAll,
        Self::XRay,
        Self::JointMarks,
        Self::FrameAll,
    ];
}

/// Draws `drawing` on the square of [`SIZE`] points whose top left corner
/// is `corner`, in `colour`. `corner` should be on a whole point.
pub fn draw(painter: &egui::Painter, corner: Pos2, drawing: Drawing, colour: Color32) {
    let pen = Pen {
        painter,
        corner,
        thin: Stroke::new(1.0, colour),
        thick: Stroke::new(2.0, colour),
        colour,
    };
    match drawing {
        Drawing::Undo => pen.bent_arrow(false),
        Drawing::Redo => pen.bent_arrow(true),
        Drawing::SelectSeveral => {
            // The pointer: an arrow head with a short tail.
            pen.outline(&[
                (4.5, 2.5),
                (4.5, 15.5),
                (7.5, 12.5),
                (10.0, 17.5),
                (12.0, 16.5),
                (9.5, 11.5),
                (13.5, 11.5),
            ]);
            // The plus: two parts at once.
            pen.thick_line((16.0, 11.0), (16.0, 19.0));
            pen.thick_line((12.0, 15.0), (20.0, 15.0));
        }
        Drawing::Join => {
            // A post, and a rail that meets its side; the line where they
            // meet is the heavy one.
            pen.rect((2.5, 2.5), (7.5, 17.5));
            pen.rect((8.5, 7.5), (17.5, 12.5));
            pen.thick_line((8.0, 6.0), (8.0, 14.0));
        }
        Drawing::Duplicate => {
            pen.rect((2.5, 2.5), (12.5, 12.5));
            pen.filled_rect((7.0, 7.0), (18.0, 18.0));
            pen.rect((7.5, 7.5), (17.5, 17.5));
        }
        Drawing::Delete => {
            // The lid and its handle.
            pen.thin_line((2.5, 4.5), (17.5, 4.5));
            pen.outline_open(&[(7.5, 4.5), (7.5, 2.5), (12.5, 2.5), (12.5, 4.5)]);
            // The bin, narrower at its foot.
            pen.outline(&[(4.5, 6.5), (15.5, 6.5), (14.5, 17.5), (5.5, 17.5)]);
            pen.thin_line((8.5, 8.5), (8.5, 15.5));
            pen.thin_line((11.5, 8.5), (11.5, 15.5));
        }
        Drawing::Turn(axis) => pen.turn(axis),
        Drawing::Hide => {
            pen.eye(false);
            pen.thick_line((3.0, 17.0), (17.0, 3.0));
        }
        Drawing::Isolate => {
            pen.dashed_rect((1.5, 1.5), (18.5, 18.5));
            pen.filled_rect((6.0, 6.0), (14.0, 14.0));
        }
        Drawing::ShowAll => {
            pen.eye(true);
            // Rays: everything comes back into sight.
            pen.thin_line((10.5, 0.5), (10.5, 3.5));
            pen.thin_line((3.5, 2.5), (5.5, 4.5));
            pen.thin_line((17.5, 2.5), (15.5, 4.5));
        }
        Drawing::XRay => {
            // A box seen from above and to one side: its front face, its
            // top, its right side, solid; the three edges behind, dashed.
            let front = [(2.5, 7.5), (12.5, 7.5), (12.5, 17.5), (2.5, 17.5)];
            pen.outline(&front);
            pen.outline_open(&[(2.5, 7.5), (7.5, 2.5), (17.5, 2.5), (12.5, 7.5)]);
            pen.outline_open(&[(17.5, 2.5), (17.5, 12.5), (12.5, 17.5)]);
            pen.dashed((7.5, 2.5), (7.5, 12.5));
            pen.dashed((7.5, 12.5), (17.5, 12.5));
            pen.dashed((7.5, 12.5), (2.5, 17.5));
        }
        Drawing::JointMarks => {
            // The leader from a dot on the joint to the mark, and the tick.
            pen.dot((4.5, 15.5), 2.0);
            pen.thin_line((4.5, 15.5), (8.5, 11.5));
            pen.thick_polyline(&[(8.0, 8.0), (11.0, 11.0), (18.0, 3.0)]);
        }
        Drawing::FrameAll => {
            for (corner, across, down) in [
                ((1.0, 1.0), 1.0, 1.0),
                ((19.0, 1.0), -1.0, 1.0),
                ((1.0, 19.0), 1.0, -1.0),
                ((19.0, 19.0), -1.0, -1.0),
            ] {
                let (x, y) = corner;
                pen.thick_polyline(&[(x, y + 5.0 * down), (x, y), (x + 5.0 * across, y)]);
            }
            pen.rect((6.5, 7.5), (13.5, 12.5));
        }
    }
}

/// What a picture is drawn with: the painter, the square's corner, and the
/// two weights of line.
struct Pen<'a> {
    painter: &'a egui::Painter,
    corner: Pos2,
    thin: Stroke,
    thick: Stroke,
    colour: Color32,
}

impl Pen<'_> {
    /// A place on the square, in points from its corner.
    fn at(&self, (x, y): (f32, f32)) -> Pos2 {
        self.corner + vec2(x, y)
    }

    fn thin_line(&self, from: (f32, f32), to: (f32, f32)) {
        self.painter
            .line_segment([self.at(from), self.at(to)], self.thin);
    }

    fn thick_line(&self, from: (f32, f32), to: (f32, f32)) {
        self.painter
            .line_segment([self.at(from), self.at(to)], self.thick);
    }

    fn thick_polyline(&self, points: &[(f32, f32)]) {
        let points = points.iter().map(|point| self.at(*point)).collect();
        self.painter.add(Shape::line(points, self.thick));
    }

    /// A closed outline, one point wide.
    fn outline(&self, points: &[(f32, f32)]) {
        let points = points.iter().map(|point| self.at(*point)).collect();
        self.painter.add(Shape::closed_line(points, self.thin));
    }

    /// An open run of lines, one point wide.
    fn outline_open(&self, points: &[(f32, f32)]) {
        let points = points.iter().map(|point| self.at(*point)).collect();
        self.painter.add(Shape::line(points, self.thin));
    }

    fn rect(&self, from: (f32, f32), to: (f32, f32)) {
        self.painter.rect_stroke(
            Rect::from_two_pos(self.at(from), self.at(to)),
            0.0,
            self.thin,
            egui::StrokeKind::Middle,
        );
    }

    fn filled_rect(&self, from: (f32, f32), to: (f32, f32)) {
        self.painter.rect_filled(
            Rect::from_two_pos(self.at(from), self.at(to)),
            0.0,
            self.colour,
        );
    }

    /// A line of dashes two points long with gaps of two, one point wide.
    fn dashed(&self, from: (f32, f32), to: (f32, f32)) {
        let points = [self.at(from), self.at(to)];
        self.painter
            .extend(Shape::dashed_line(&points, self.thin, 2.0, 2.0));
    }

    fn dashed_rect(&self, from: (f32, f32), to: (f32, f32)) {
        let (left, top) = from;
        let (right, bottom) = to;
        let corners = [
            self.at((left, top)),
            self.at((right, top)),
            self.at((right, bottom)),
            self.at((left, bottom)),
            self.at((left, top)),
        ];
        self.painter
            .extend(Shape::dashed_line(&corners, self.thin, 2.0, 2.0));
    }

    fn dot(&self, at: (f32, f32), radius: f32) {
        self.painter.circle_filled(self.at(at), radius, self.colour);
    }

    /// An arrow that runs along the top of a half circle and comes down at
    /// the end it points from: Undo bends back to the left, Redo to the
    /// right.
    fn bent_arrow(&self, to_the_right: bool) {
        let flip = |(x, y): (f32, f32)| if to_the_right { (SIZE - x, y) } else { (x, y) };
        // Half a circle about (11, 12), from its right end over the top to
        // its left end.
        let arc: Vec<Pos2> = (0..=12)
            .map(|step| {
                let angle = std::f32::consts::PI * step as f32 / 12.0;
                let (x, y) = (11.0 + 6.0 * angle.cos(), 12.0 - 6.0 * angle.sin());
                self.at(flip((x, y)))
            })
            .collect();
        self.painter.add(Shape::line(arc, self.thick));
        // The tail goes down from the right end; the head points down at
        // the left end.
        self.thick_line(flip((17.0, 12.0)), flip((17.0, 17.0)));
        self.painter.add(Shape::convex_polygon(
            vec![
                self.at(flip((1.5, 11.0))),
                self.at(flip((8.5, 11.0))),
                self.at(flip((5.0, 16.0))),
            ],
            self.colour,
            Stroke::NONE,
        ));
    }

    /// An eye: two arcs that meet at its corners, and its pupil, open or
    /// half shut.
    fn eye(&self, open: bool) {
        let lid = |above: bool| -> Vec<Pos2> {
            (0..=12)
                .map(|step| {
                    let along = step as f32 / 12.0;
                    let x = 1.5 + 17.0 * along;
                    let bulge = (std::f32::consts::PI * along).sin() * 5.5;
                    let y = if above { 10.5 - bulge } else { 10.5 + bulge };
                    self.at((x, y))
                })
                .collect()
        };
        self.painter.add(Shape::line(lid(true), self.thin));
        self.painter.add(Shape::line(lid(false), self.thin));
        if open {
            self.dot((10.0, 10.5), 3.0);
        } else {
            self.painter
                .circle_stroke(self.at((10.0, 10.5)), 2.5, self.thin);
        }
    }

    /// A quarter turn about an axis: the axis as a line through the middle
    /// the way the view shows it, an arrow round it, and its letter in the
    /// corner.
    fn turn(&self, axis: Axis) {
        let middle = (10.0, 11.0);
        // The axis, and the ring round it: square to the axis, so seen
        // nearly edge on as a flat ellipse across it.
        let (from, to, across, along) = match axis {
            // Up the picture, as the view's Z.
            Axis::Z => ((10.0, 2.0), (10.0, 19.0), (7.0, 0.0), (0.0, 2.5)),
            // Across the picture.
            Axis::X => ((1.0, 11.0), (19.0, 11.0), (0.0, 6.5), (2.5, 0.0)),
            // Slanting back into the picture.
            Axis::Y => ((4.0, 17.0), (16.0, 5.0), (4.6, 4.6), (-1.8, 1.8)),
        };
        self.thin_line(from, to);
        // The arrow round the axis: most of an ellipse about the middle,
        // with a head at its end.
        let point = |angle: f32| {
            let (sine, cosine) = angle.sin_cos();
            (
                middle.0 + across.0 * cosine + along.0 * sine,
                middle.1 + across.1 * cosine + along.1 * sine,
            )
        };
        let start = 0.35 * std::f32::consts::PI;
        let end = 1.75 * std::f32::consts::PI;
        let ring: Vec<Pos2> = (0..=20)
            .map(|step| self.at(point(start + (end - start) * step as f32 / 20.0)))
            .collect();
        self.painter.add(Shape::line(ring, self.thick));
        // The head: a small triangle on the end of the ring, pointing on
        // round it.
        let tip = point(end + 0.35);
        let back = point(end - 0.15);
        let (dx, dy) = (tip.0 - back.0, tip.1 - back.1);
        let length = (dx * dx + dy * dy).sqrt().max(0.01);
        let (ux, uy) = (dx / length, dy / length);
        let side = (-uy * 2.5, ux * 2.5);
        self.painter.add(Shape::convex_polygon(
            vec![
                self.at(tip),
                self.at((back.0 + side.0, back.1 + side.1)),
                self.at((back.0 - side.0, back.1 - side.1)),
            ],
            self.colour,
            Stroke::NONE,
        ));
        // The axis's letter, in the top left corner, clear of the ring.
        self.painter.text(
            self.at((0.0, -1.0)),
            egui::Align2::LEFT_TOP,
            axis_name(axis),
            egui::FontId::proportional(9.0),
            self.colour,
        );
    }
}

/// Where a picture is drawn in a button of `rect`: its middle, on a whole
/// point.
#[must_use]
pub fn corner_in(rect: Rect) -> Pos2 {
    let corner = rect.center() - vec2(SIZE, SIZE) / 2.0;
    pos2(corner.x.round(), corner.y.round())
}
