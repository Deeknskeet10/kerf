// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Laying out the grid on the ground.

use glam::DVec3;

use crate::RenderError;
use crate::drawable::Reach;
use crate::scene::Ground;

/// How far the grid of an empty scene reaches from the origin each way, in
/// millimetres: a metre, which is room to set down a first part.
const EMPTY_REACH_MM: f64 = 1000.0;

/// The grid reaches past what stands on it by this share of the longer side
/// of what stands on it, and by one strong line's spacing at the least.
const MARGIN_SHARE: f64 = 0.25;

/// The most lines drawn each way. Past this the finer lines are left out,
/// and then every second strong one, and so on. It keeps a grid of
/// sixteenths under a house from being a million lines.
const MOST_LINES: f64 = 400.0;

/// Where the grid's lines are: what a [`Ground`] comes to over one scene.
///
/// Two scenes with the same layout have the same lines, so a renderer keeps
/// the lines it has sent for as long as the layout stays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Layout {
    /// From one line to the next, in millimetres.
    step: f64,
    /// Every line whose count from the origin is a multiple of this is a
    /// strong one.
    major_every: f64,
    /// The count from the origin of the first and the last line that runs
    /// along Y. They are whole numbers.
    across_x: (f64, f64),
    /// The same for the lines that run along X.
    across_y: (f64, f64),
}

/// The grid's lines in four sets, each line as its two ends in millimetres
/// in the world: the strong lines that run along Y, the strong lines that
/// run along X, and then the fine lines likewise.
///
/// The sets are drawn one after another, each a little farther from the eye
/// than the one before, and a line is not drawn where an earlier set
/// already is. Lines of one set never cross, so no place is drawn twice:
/// where two lines cross there is no brighter dot, and where a fine line
/// crosses a strong one the strong one shows.
pub(crate) struct GroundLines {
    pub(crate) sets: [Vec<[DVec3; 2]>; 4],
}

impl GroundLines {
    /// How many strong lines there are, both ways together.
    #[cfg(test)]
    pub(crate) fn strong(&self) -> usize {
        self.sets[0].len() + self.sets[1].len()
    }

    /// How many fine lines there are, both ways together.
    #[cfg(test)]
    pub(crate) fn fine(&self) -> usize {
        self.sets[2].len() + self.sets[3].len()
    }
}

impl Layout {
    /// Lays the grid out under a scene whose items reach over `standing`,
    /// or about the origin if nothing stands in it.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::BadScene`] if the spacing is not a length
    /// above zero or if no line would be a strong one.
    pub(crate) fn new(ground: &Ground, standing: Option<Reach>) -> Result<Self, RenderError> {
        let spacing = ground.spacing_mm;
        let has_spacing = spacing.is_finite() && spacing > 0.0;
        if !has_spacing {
            return Err(RenderError::BadScene(format!(
                "the ground's grid lines are {spacing} mm apart, and that must be more than 0"
            )));
        }
        if ground.major_every == 0 {
            return Err(RenderError::BadScene(
                "the ground's grid has a stronger line every 0 lines, and that must be at least 1"
                    .to_owned(),
            ));
        }
        let every = f64::from(ground.major_every);
        let major = spacing * every;

        // The ground is flat, so only X and Y count.
        let (lowest, highest) = match standing {
            Some((lowest, highest)) => {
                let longer = (highest.x - lowest.x).max(highest.y - lowest.y);
                let margin = (longer * MARGIN_SHARE).max(major);
                (
                    [lowest.x - margin, lowest.y - margin],
                    [highest.x + margin, highest.y + margin],
                )
            }
            None => (
                [-EMPTY_REACH_MM.max(major); 2],
                [EMPTY_REACH_MM.max(major); 2],
            ),
        };
        // Out to the next strong line each way, counted in strong lines.
        let strong = |axis: usize| {
            (
                (lowest[axis] / major).floor(),
                (highest[axis] / major).ceil(),
            )
        };
        let (strong_x, strong_y) = (strong(0), strong(1));
        let most_strong = (strong_x.1 - strong_x.0).max(strong_y.1 - strong_y.0);

        Ok(if most_strong * every < MOST_LINES {
            Self {
                step: spacing,
                major_every: every,
                across_x: (strong_x.0 * every, strong_x.1 * every),
                across_y: (strong_y.0 * every, strong_y.1 * every),
            }
        } else {
            // Too many fine lines: only every `thin`-th strong line is
            // drawn, and all of those alike.
            let thin = (most_strong / MOST_LINES).ceil().max(1.0);
            let thinned =
                |(first, last): (f64, f64)| ((first / thin).floor(), (last / thin).ceil());
            Self {
                step: major * thin,
                major_every: 1.0,
                across_x: thinned(strong_x),
                across_y: thinned(strong_y),
            }
        })
    }

    /// The box the grid covers, in millimetres in the world. It is flat: it
    /// lies in the plane Z = 0.
    pub(crate) fn reach(&self) -> Reach {
        (
            DVec3::new(
                self.across_x.0 * self.step,
                self.across_y.0 * self.step,
                0.0,
            ),
            DVec3::new(
                self.across_x.1 * self.step,
                self.across_y.1 * self.step,
                0.0,
            ),
        )
    }

    /// The lines themselves.
    pub(crate) fn lines(&self) -> GroundLines {
        let (lowest, highest) = self.reach();
        let mut lines = GroundLines {
            sets: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
        };
        // `way` is 0 for the lines that run along Y and 1 for those that
        // run along X.
        let mut lay = |way: usize, (first, last): (f64, f64), ends: &dyn Fn(f64) -> [DVec3; 2]| {
            let mut count = first;
            // The layout holds the number of lines to a few hundred. The
            // limit here is for a layout whose numbers are too large to
            // count with, where adding one changes nothing.
            let mut drawn = 0.0;
            while count <= last && drawn <= 2.0 * MOST_LINES {
                let line = ends(count * self.step);
                let strong = count % self.major_every == 0.0;
                lines.sets[if strong { way } else { 2 + way }].push(line);
                count += 1.0;
                drawn += 1.0;
            }
        };
        lay(0, self.across_x, &|x| {
            [DVec3::new(x, lowest.y, 0.0), DVec3::new(x, highest.y, 0.0)]
        });
        lay(1, self.across_y, &|y| {
            [DVec3::new(lowest.x, y, 0.0), DVec3::new(highest.x, y, 0.0)]
        });
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ground(spacing_mm: f64, major_every: u32) -> Ground {
        Ground {
            spacing_mm,
            major_every,
        }
    }

    fn standing(lowest: [f64; 3], highest: [f64; 3]) -> Option<Reach> {
        Some((DVec3::from_array(lowest), DVec3::from_array(highest)))
    }

    /// A grid of 10 mm with a strong line every 5, under a box that stands
    /// from (20, 30) to (220, 130), by hand.
    ///
    /// - A strong line every 5 x 10 = 50 mm.
    /// - The box is 200 x 100, so the margin is a quarter of 200: 50 mm,
    ///   which is also one strong spacing.
    /// - With the margin the grid must reach x from -30 to 270 and y from
    ///   -20 to 180. Out to the next strong line: x from -50 to 300 and y
    ///   from -50 to 200.
    /// - Lines along Y at x = -50, -40, ... 300: 36 of them, of which those
    ///   at -50, 0, 50, ... 300 are strong: 8. Lines along X at y = -50 ...
    ///   200: 26, of which 6 are strong.
    ///
    /// So 14 strong lines and 62 - 14 = 48 fine ones. Its height above the
    /// ground does not matter: the box is 80 mm up here.
    #[test]
    fn the_grid_covers_what_stands_on_it_with_a_margin() {
        let layout = Layout::new(
            &ground(10.0, 5),
            standing([20.0, 30.0, 80.0], [220.0, 130.0, 95.0]),
        )
        .unwrap();
        assert_eq!(
            layout.reach(),
            (DVec3::new(-50.0, -50.0, 0.0), DVec3::new(300.0, 200.0, 0.0))
        );
        let lines = layout.lines();
        assert_eq!((lines.strong(), lines.fine()), (14, 48));
        // The four sets: strong along Y, strong along X, and the fine ones
        // likewise, 36 - 8 and 26 - 6.
        assert_eq!(lines.sets.each_ref().map(Vec::len), [8, 6, 28, 20]);

        // Every line lies on the ground, on a whole multiple of 10 mm, and
        // runs from one side of the grid to the other. The lines of a set
        // all run the same way, so no two of them cross.
        for (set, lines) in lines.sets.iter().enumerate() {
            for [from, to] in lines {
                assert_eq!((from.z, to.z), (0.0, 0.0));
                if set % 2 == 0 {
                    assert_eq!(from.x, to.x);
                    assert_eq!(from.x % 10.0, 0.0);
                    assert_eq!((from.y, to.y), (-50.0, 200.0));
                } else {
                    assert_eq!(from.y, to.y);
                    assert_eq!(from.y % 10.0, 0.0);
                    assert_eq!((from.x, to.x), (-50.0, 300.0));
                }
            }
        }
        // The strong ones are the multiples of 50 mm, and only those.
        for [from, to] in lines.sets[..2].iter().flatten() {
            let place = if from.x == to.x { from.x } else { from.y };
            assert_eq!(place % 50.0, 0.0, "{from:?} to {to:?}");
        }
        for [from, to] in lines.sets[2..].iter().flatten() {
            let place = if from.x == to.x { from.x } else { from.y };
            assert_ne!(place % 50.0, 0.0, "{from:?} to {to:?}");
        }
    }

    /// The lines stay on whole multiples of the spacing from the origin
    /// wherever the scene is, so they do not slide when a part is dragged.
    ///
    /// A cube of 10 mm at (1003, -2017): one strong spacing of margin, 100
    /// mm, since a quarter of 10 is less. The grid must reach x from 903 to
    /// 1,113 and y from -2,117 to -1,907, and out to the next strong line
    /// that is x from 900 to 1,200 and y from -2,200 to -1,900.
    #[test]
    fn the_lines_stay_on_multiples_of_the_spacing_from_the_origin() {
        let layout = Layout::new(
            &ground(25.0, 4),
            standing([1003.0, -2017.0, 0.0], [1013.0, -2007.0, 10.0]),
        )
        .unwrap();
        assert_eq!(
            layout.reach(),
            (
                DVec3::new(900.0, -2200.0, 0.0),
                DVec3::new(1200.0, -1900.0, 0.0)
            )
        );
        for [from, to] in layout.lines().sets[2..].iter().flatten() {
            let place = if from.x == to.x { from.x } else { from.y };
            assert_eq!(place % 25.0, 0.0);
        }
    }

    /// An empty scene gets a grid about the origin, a metre each way: with
    /// lines 10 mm apart and a strong one every 10, that is 201 lines each
    /// way, 21 of them strong.
    #[test]
    fn an_empty_scene_gets_a_grid_about_the_origin() {
        let layout = Layout::new(&ground(10.0, 10), None).unwrap();
        assert_eq!(
            layout.reach(),
            (
                DVec3::new(-1000.0, -1000.0, 0.0),
                DVec3::new(1000.0, 1000.0, 0.0)
            )
        );
        let lines = layout.lines();
        assert_eq!((lines.strong(), lines.fine()), (42, 360));

        // A grid whose strong lines are farther apart than a metre still
        // has one each side of the origin.
        let wide = Layout::new(&ground(500.0, 4), None).unwrap();
        assert_eq!(
            wide.reach(),
            (
                DVec3::new(-2000.0, -2000.0, 0.0),
                DVec3::new(2000.0, 2000.0, 0.0)
            )
        );
    }

    /// Over a large scene the fine lines are left out, and over a huge one
    /// most of the strong ones too, so there are never more than a few
    /// hundred lines each way.
    ///
    /// - A grid of 1 mm with a strong line every 10, under a floor 5 m
    ///   square from the origin: the margin is 1,250 mm, so the grid runs
    ///   from -1,250 to 6,250: 750 strong spacings, which would be 7,500
    ///   fine lines. The fine ones go. 750 strong lines are still more than
    ///   400, so every second one goes too: a line every 20 mm, from -1,260
    ///   to 6,260, which is 377 each way and 754 in all.
    /// - The same grid under a box 2 m square: the margin is 500 mm, from
    ///   -500 to 2,500, 300 strong spacings and 3,000 fine lines. The fine
    ///   ones go and all 301 strong lines stay, each way.
    #[test]
    fn a_large_scene_gets_fewer_lines() {
        let floor = Layout::new(
            &ground(1.0, 10),
            standing([0.0, 0.0, 0.0], [5000.0, 5000.0, 10.0]),
        )
        .unwrap();
        assert_eq!(
            floor.reach(),
            (
                DVec3::new(-1260.0, -1260.0, 0.0),
                DVec3::new(6260.0, 6260.0, 0.0)
            )
        );
        let lines = floor.lines();
        assert_eq!((lines.strong(), lines.fine()), (754, 0));

        let smaller = Layout::new(
            &ground(1.0, 10),
            standing([0.0, 0.0, 0.0], [2000.0, 2000.0, 10.0]),
        )
        .unwrap();
        let lines = smaller.lines();
        assert_eq!((lines.strong(), lines.fine()), (602, 0));
    }

    /// Numbers far too large to count lines with still give a layout with
    /// few lines, and no endless loop.
    #[test]
    fn a_scene_too_large_to_count_still_gets_a_grid() {
        let layout = Layout::new(
            &ground(1e-6, 1),
            standing([-1e300, -1e300, 0.0], [1e300, 1e300, 0.0]),
        )
        .unwrap();
        let lines = layout.lines();
        assert!(lines.strong() + lines.fine() <= 1700);
    }

    #[test]
    fn a_grid_that_cannot_be_laid_out_is_an_error() {
        for spacing in [0.0, -5.0, f64::NAN, f64::INFINITY] {
            let error = Layout::new(&ground(spacing, 10), None).unwrap_err();
            assert_eq!(
                error.to_string(),
                format!(
                    "the scene cannot be drawn: the ground's grid lines are {spacing} mm apart, \
                     and that must be more than 0"
                )
            );
        }
        let error = Layout::new(&ground(10.0, 0), None).unwrap_err();
        assert_eq!(
            error.to_string(),
            "the scene cannot be drawn: the ground's grid has a stronger line every 0 lines, \
             and that must be at least 1"
        );
    }
}
