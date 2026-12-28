// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The toolbar's pictures, drawn by Kerf with egui's painter.
//!
//! Each is a few lines on a square of [`SIZE`] points, in one colour: the
//! button's text colour, so a picture follows the window's look and greys
//! out with its button. No picture comes from a font or a file (ADR 0019),
//! but for the letter of an axis.
//!
//! The lines are heavy enough to be read at a glance at one pixel to the
//! point: two points for an outline, three for what the picture is about.
//! A line two points wide lies on a whole point, so it is crisp at one
//! pixel to the point and at two; a line three wide lies on a half point.
//! The squares are laid on whole points.
//!
//! A picture never stands alone: every button that shows one says its name,
//! its key and what it does when the pointer rests on it.

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, pos2, vec2};
use kerf_core::Axis;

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
    Lift,
    /// Two boards meeting at a corner.
    Join,
    /// One board, and a copy of it laid over it.
    Duplicate,
    /// A bin.
    Delete,
    /// The axis's letter, large, with an arrow going round it.
    Turn(Axis),
    /// A shape, the mirror as a dashed line, and the shape's image.
    Mirror,
    /// A row of three blocks, the first solid.
    Array,
    /// Two blocks in one dashed frame.
    Group,
    /// The same two blocks, their frame struck through.
    Ungroup,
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
    /// A rule with its marks: the tape measure.
    Measure,
    /// A box between the four corners of a frame.
    FrameAll,
}

impl Drawing {
    /// Every picture, with the words of the offer it stands for, for the
    /// sheet that shows them all.
    #[cfg(test)]
    pub const ALL: [(Self, &'static str); 21] = [
        (Self::Undo, "Undo"),
        (Self::Redo, "Redo"),
        (Self::SelectSeveral, "Select several"),
        (Self::Lift, "Lift"),
        (Self::Join, "Join"),
        (Self::Duplicate, "Duplicate"),
        (Self::Delete, "Delete"),
        (Self::Turn(Axis::X), "Quarter turn about X"),
        (Self::Turn(Axis::Y), "Quarter turn about Y"),
        (Self::Turn(Axis::Z), "Quarter turn about Z"),
        (Self::Mirror, "Mirror"),
        (Self::Array, "Array"),
        (Self::Group, "Group"),
        (Self::Ungroup, "Ungroup"),
        (Self::Hide, "Hide"),
        (Self::Isolate, "Isolate"),
        (Self::ShowAll, "Show all"),
        (Self::XRay, "X-ray"),
        (Self::JointMarks, "Joint marks"),
        (Self::Measure, "Tape measure"),
        (Self::FrameAll, "Frame all"),
    ];
}

/// Draws `drawing` on the square of [`SIZE`] points whose top left corner
/// is `corner`, in `colour`. `corner` should be on a whole point.
pub fn draw(painter: &egui::Painter, corner: Pos2, drawing: Drawing, colour: Color32) {
    let pen = Pen {
        painter,
        corner,
        thin: Stroke::new(2.0, colour),
        thick: Stroke::new(3.0, colour),
        colour,
    };
    match drawing {
        Drawing::Undo => pen.bent_arrow(false),
        Drawing::Redo => pen.bent_arrow(true),
        Drawing::SelectSeveral => {
            // The pointer: a solid arrow head and its tail.
            pen.solid(&[(3.0, 1.0), (3.0, 15.0), (13.0, 10.5)]);
            pen.thick_line((6.0, 11.0), (9.5, 18.0));
            // The plus: two parts at once.
            pen.thick_line((16.5, 10.0), (16.5, 20.0));
            pen.thick_line((11.5, 15.0), (20.0, 15.0));
        }
        Drawing::Lift => {
            // A board, and an arrow up from it and one down: up and down only.
            pen.filled_rect((3.0, 8.5), (17.0, 11.5));
            pen.thick_line((10.0, 7.0), (10.0, 1.5));
            pen.solid(&[(6.0, 4.5), (14.0, 4.5), (10.0, 0.0)]);
            pen.thick_line((10.0, 13.0), (10.0, 18.5));
            pen.solid(&[(6.0, 15.5), (14.0, 15.5), (10.0, 20.0)]);
        }
        Drawing::Join => {
            // A post, and a rail that meets its side, solid.
            pen.rect((2.0, 1.0), (8.0, 19.0));
            pen.filled_rect((9.0, 7.0), (19.0, 13.0));
        }
        Drawing::Duplicate => {
            pen.rect((2.0, 2.0), (12.0, 12.0));
            pen.filled_rect((7.0, 7.0), (19.0, 19.0));
        }
        Drawing::Delete => {
            // The lid and its handle.
            pen.thin_line((1.0, 4.0), (19.0, 4.0));
            pen.open(&[(7.0, 4.0), (7.0, 1.0), (13.0, 1.0), (13.0, 4.0)]);
            // The bin, narrower at its foot.
            pen.outline(&[(4.0, 6.0), (16.0, 6.0), (15.0, 19.0), (5.0, 19.0)]);
            pen.thin_line((8.0, 9.0), (8.0, 16.0));
            pen.thin_line((12.0, 9.0), (12.0, 16.0));
        }
        Drawing::Turn(axis) => pen.turn(axis),
        Drawing::Mirror => {
            // The mirror: a dashed upright line down the middle.
            pen.dashed((10.0, 0.0), (10.0, 20.0));
            // A shape on the left, solid, and its image on the right.
            pen.solid(&[(1.0, 3.0), (7.0, 17.0), (1.0, 17.0)]);
            pen.outline(&[(19.0, 3.0), (13.0, 17.0), (19.0, 17.0)]);
        }
        Drawing::Array => {
            pen.filled_rect((0.0, 6.0), (6.0, 14.0));
            pen.rect((8.0, 7.0), (12.0, 13.0));
            pen.rect((15.0, 7.0), (19.0, 13.0));
        }
        Drawing::Group => pen.tied(),
        Drawing::Ungroup => {
            pen.tied();
            pen.thick_line((1.5, 18.5), (18.5, 1.5));
        }
        Drawing::Hide => {
            pen.eye(false);
            pen.thick_line((2.5, 17.5), (17.5, 2.5));
        }
        Drawing::Isolate => {
            pen.dashed_rect((1.0, 1.0), (19.0, 19.0));
            pen.filled_rect((6.0, 6.0), (14.0, 14.0));
        }
        Drawing::ShowAll => {
            pen.eye(true);
            // Rays: everything comes back into sight.
            pen.thin_line((10.0, 0.0), (10.0, 3.0));
            pen.thin_line((3.0, 1.0), (5.0, 4.0));
            pen.thin_line((17.0, 1.0), (15.0, 4.0));
        }
        Drawing::XRay => {
            // A box seen from above and to one side: its front face, its
            // top, its right side, solid; the three edges behind, dashed.
            pen.outline(&[(2.0, 7.0), (12.0, 7.0), (12.0, 18.0), (2.0, 18.0)]);
            pen.open(&[(2.0, 7.0), (7.0, 2.0), (18.0, 2.0), (12.0, 7.0)]);
            pen.open(&[(18.0, 2.0), (18.0, 13.0), (12.0, 18.0)]);
            pen.dashed((7.0, 2.0), (7.0, 13.0));
            pen.dashed((7.0, 13.0), (18.0, 13.0));
        }
        Drawing::JointMarks => {
            // The leader from a dot on the joint to the mark, and the tick.
            pen.dot((3.5, 16.5), 2.5);
            pen.thin_line((3.5, 16.5), (8.0, 12.0));
            pen.thick_polyline(&[(7.0, 7.5), (10.5, 11.0), (18.5, 2.0)]);
        }
        Drawing::Measure => {
            // A rule, its marks along its top edge, long at each inch.
            pen.rect((1.0, 7.0), (19.0, 15.0));
            for (place, x) in [4.0_f32, 7.0, 10.0, 13.0, 16.0].into_iter().enumerate() {
                let reach = if place % 2 == 0 { 12.0 } else { 10.0 };
                pen.thin_line((x, 7.0), (x, reach));
            }
        }
        Drawing::FrameAll => {
            for (corner, across, down) in [
                ((1.0, 1.0), 1.0, 1.0),
                ((19.0, 1.0), -1.0, 1.0),
                ((1.0, 19.0), 1.0, -1.0),
                ((19.0, 19.0), -1.0, -1.0),
            ] {
                let (x, y) = corner;
                pen.polyline(&[(x, y + 5.0 * down), (x, y), (x + 5.0 * across, y)]);
            }
            pen.filled_rect((6.0, 7.0), (14.0, 13.0));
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

    fn polyline(&self, points: &[(f32, f32)]) {
        let points = points.iter().map(|point| self.at(*point)).collect();
        self.painter.add(Shape::line(points, self.thin));
    }

    fn thick_polyline(&self, points: &[(f32, f32)]) {
        let points = points.iter().map(|point| self.at(*point)).collect();
        self.painter.add(Shape::line(points, self.thick));
    }

    /// A closed outline.
    fn outline(&self, points: &[(f32, f32)]) {
        let points = points.iter().map(|point| self.at(*point)).collect();
        self.painter.add(Shape::closed_line(points, self.thin));
    }

    /// An open run of lines.
    fn open(&self, points: &[(f32, f32)]) {
        self.polyline(points);
    }

    /// A filled shape. egui fills convex shapes only, so a shape that is
    /// not convex is filled as a fan of triangles from its first corner,
    /// which is right for the shapes drawn here: each can be seen whole
    /// from that corner.
    fn solid(&self, points: &[(f32, f32)]) {
        let Some((first, rest)) = points.split_first() else {
            return;
        };
        for pair in rest.windows(2) {
            self.painter.add(Shape::convex_polygon(
                vec![self.at(*first), self.at(pair[0]), self.at(pair[1])],
                self.colour,
                Stroke::NONE,
            ));
        }
        self.outline(points);
    }

    fn rect(&self, from: (f32, f32), to: (f32, f32)) {
        // A two-point line drawn inside the box, so that the box is as big
        // as it says and its lines fall on whole points.
        self.painter.rect_stroke(
            Rect::from_two_pos(self.at(from), self.at(to)),
            0.0,
            self.thin,
            egui::StrokeKind::Inside,
        );
    }

    fn filled_rect(&self, from: (f32, f32), to: (f32, f32)) {
        self.painter.rect_filled(
            Rect::from_two_pos(self.at(from), self.at(to)),
            0.0,
            self.colour,
        );
    }

    /// A line of dashes three points long with gaps of two.
    fn dashed(&self, from: (f32, f32), to: (f32, f32)) {
        let points = [self.at(from), self.at(to)];
        self.painter
            .extend(Shape::dashed_line(&points, self.thin, 3.0, 2.0));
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
            .extend(Shape::dashed_line(&corners, self.thin, 3.0, 2.0));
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
                let (x, y) = (11.0 + 6.5 * angle.cos(), 12.0 - 6.5 * angle.sin());
                self.at(flip((x, y)))
            })
            .collect();
        self.painter.add(Shape::line(arc, self.thick));
        // The tail goes down from the right end; the head points down at
        // the left end.
        self.thick_line(flip((17.5, 12.0)), flip((17.5, 18.0)));
        self.painter.add(Shape::convex_polygon(
            vec![
                self.at(flip((0.5, 10.5))),
                self.at(flip((8.5, 10.5))),
                self.at(flip((4.5, 17.0))),
            ],
            self.colour,
            Stroke::NONE,
        ));
    }

    /// An eye: two arcs that meet at its corners, and its pupil, open or
    /// half shut.
    /// Two parts standing side by side, tied together by a band round
    /// both with a knot: a group. No dashed frame, which is Isolate's.
    fn tied(&self) {
        self.rect((1.0, 3.0), (8.0, 17.0));
        self.rect((12.0, 3.0), (19.0, 17.0));
        // The band, round the two, and its knot in the gap between them.
        self.thick_line((0.0, 10.0), (20.0, 10.0));
        self.dot((10.0, 10.0), 2.5);
        self.thin_line((10.0, 10.0), (8.0, 14.5));
        self.thin_line((10.0, 10.0), (12.0, 14.5));
    }

    fn eye(&self, open: bool) {
        let lid = |above: bool| -> Vec<Pos2> {
            (0..=12)
                .map(|step| {
                    let along = step as f32 / 12.0;
                    let x = 1.0 + 18.0 * along;
                    let bulge = (std::f32::consts::PI * along).sin() * 6.0;
                    let y = if above { 11.0 - bulge } else { 11.0 + bulge };
                    self.at((x, y))
                })
                .collect()
        };
        self.painter.add(Shape::line(lid(true), self.thin));
        self.painter.add(Shape::line(lid(false), self.thin));
        if open {
            self.dot((10.0, 11.0), 3.5);
        } else {
            self.painter
                .circle_stroke(self.at((10.0, 11.0)), 3.0, self.thin);
        }
    }

    /// A quarter turn about an axis: the axis's letter, large, in the
    /// middle, so that the axis is the first thing seen, and an arrow going
    /// round it.
    fn turn(&self, axis: Axis) {
        let middle = (10.0, 10.0);
        let radius = 8.5;
        let point = |angle: f32| {
            let (sine, cosine) = angle.sin_cos();
            (middle.0 + radius * cosine, middle.1 - radius * sine)
        };
        // Most of a circle, counter-clockwise from the lower right round
        // over the top, ending at the lower left: a gap at the foot for the
        // head.
        let start = -0.3 * std::f32::consts::PI;
        let end = 1.15 * std::f32::consts::PI;
        let ring: Vec<Pos2> = (0..=24)
            .map(|step| self.at(point(start + (end - start) * step as f32 / 24.0)))
            .collect();
        self.painter.add(Shape::line(ring, self.thin));
        // The head on the ring's end, pointing on round it.
        let tip = point(end + 0.42);
        let back = point(end - 0.05);
        let (dx, dy) = (tip.0 - back.0, tip.1 - back.1);
        let length = (dx * dx + dy * dy).sqrt().max(0.01);
        let (ux, uy) = (dx / length, dy / length);
        let side = (-uy * 3.5, ux * 3.5);
        self.painter.add(Shape::convex_polygon(
            vec![
                self.at(tip),
                self.at((back.0 + side.0, back.1 + side.1)),
                self.at((back.0 - side.0, back.1 - side.1)),
            ],
            self.colour,
            Stroke::NONE,
        ));
        // The letter, large and drawn in lines as heavy as the ring's, from
        // (7, 6) to (13, 14): a letter from a font is grey at its edges at
        // one pixel to the point, and the three would look alike.
        match axis {
            Axis::X => {
                self.thin_line((7.0, 6.0), (13.0, 14.0));
                self.thin_line((13.0, 6.0), (7.0, 14.0));
            }
            Axis::Y => {
                self.polyline(&[(7.0, 6.0), (10.0, 10.0), (13.0, 6.0)]);
                self.thin_line((10.0, 10.0), (10.0, 14.0));
            }
            Axis::Z => {
                self.polyline(&[(7.0, 6.0), (13.0, 6.0), (7.0, 14.0), (13.0, 14.0)]);
            }
        }
    }
}

/// Where a picture is drawn in a button of `rect`: its middle, on a whole
/// point.
#[must_use]
pub fn corner_in(rect: Rect) -> Pos2 {
    let corner = rect.center() - vec2(SIZE, SIZE) / 2.0;
    pos2(corner.x.round(), corner.y.round())
}
