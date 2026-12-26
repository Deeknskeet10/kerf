// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How things are told apart in a picture: every colour, strength and width
//! that is a choice and not a fact, in one place.
//!
//! The rule from `AGENTS.md` is that colour is never the only signal. So a
//! mark changes the weight of an item's edges as well as their colour, and
//! a selected item's outline is drawn through whatever stands in front of
//! it. The numbers were settled by drawing the pictures and looking at them
//! on a pale wood and on a dark one.

use crate::light::{linear_colour, linear_from_level};
use crate::scene::Mark;

/// One way of drawing lines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stroke {
    /// The colour, as a screen shows it.
    pub(crate) colour: [u8; 3],
    /// How much of what is behind it the line covers, from 0 to 1.
    pub(crate) cover: f64,
    /// The width in pixels, before the renderer's line scale.
    pub(crate) width_px: f64,
    /// How many pixels nearer the eye than it lies the line is drawn, so
    /// that the face it lies on cannot hide it. Below zero for farther.
    pub(crate) nearer_px: f64,
}

/// The edges of a solid item: thin and nearly black, so that two faces of
/// one shade, or two parts of one wood, are told apart by the line between
/// them.
pub(crate) const EDGE: Stroke = Stroke {
    colour: [12, 10, 9],
    cover: 0.85,
    width_px: 1.25,
    nearer_px: 2.0,
};

/// How much of what is behind it a ghost's face covers.
///
/// It is a share of light, and a pale wood is a great deal of light beside
/// the dark background: at 0.3 a pale ghost looked nearly solid, and a dark
/// part behind it could not be told from the background behind it.
pub(crate) const GHOST_COVER: f64 = 0.18;

/// The edges of a ghost: thinner and fainter than a solid's, and light, so
/// that the outline of a faint thing shows against the dark background.
pub(crate) const GHOST_EDGE: Stroke = Stroke {
    colour: [255, 255, 255],
    cover: 0.4,
    width_px: 1.0,
    nearer_px: 2.0,
};

/// The colour marks are drawn in: a light blue, which no wood is.
const ACCENT: [u8; 3] = [80, 190, 255];

/// How far the faces of a hovered item are moved towards white. It is
/// little: a dark wood must stay that wood. The lines carry the mark.
const HOVER_LIGHTENS: f64 = 0.05;

/// The dark rim of a hovered item's edges. A white line alone is lost on a
/// pale wood, and takes the item's dark edges away with it.
pub(crate) const HOVER_RIM: Stroke = Stroke {
    colour: [0, 0, 0],
    cover: 0.65,
    width_px: 3.5,
    nearer_px: 3.0,
};

/// The light line of a hovered item's edges, drawn over the rim.
pub(crate) const HOVER_EDGE: Stroke = Stroke {
    colour: [255, 255, 255],
    cover: 0.9,
    width_px: 1.5,
    nearer_px: 4.0,
};

/// How far the faces of a selected item are moved towards the accent. As
/// little as the hover's lightening, for the same reason.
const SELECTION_TINTS: f64 = 0.08;

/// The dark rim of a selected item's outline. It keeps the bright line
/// inside it plain to see against a pale wood.
pub(crate) const SELECTED_RIM: Stroke = Stroke {
    colour: [0, 0, 0],
    cover: 0.9,
    width_px: 5.5,
    nearer_px: 3.0,
};

/// The bright line of a selected item's outline, drawn over the rim.
pub(crate) const SELECTED_LINE: Stroke = Stroke {
    colour: ACCENT,
    cover: 1.0,
    width_px: 2.5,
    nearer_px: 4.0,
};

/// A selected item's outline where something stands in front of it: the
/// same line, faint, drawn over everything.
pub(crate) const SELECTED_BEHIND: Stroke = Stroke {
    colour: ACCENT,
    cover: 0.4,
    width_px: 2.0,
    nearer_px: 0.0,
};

/// The grid's stronger lines: thin and faint.
const GROUND_MAJOR: Stroke = Stroke {
    colour: [255, 255, 255],
    cover: 0.11,
    width_px: 1.0,
    nearer_px: -1.0,
};

/// The grid's fine lines: fainter still.
const GROUND_MINOR: Stroke = Stroke {
    cover: 0.03,
    ..GROUND_MAJOR
};

/// The stroke of one of the grid's four sets of lines, in the order
/// [`crate::ground::GroundLines`] has them: the strong lines one way and the
/// other, then the fine ones.
///
/// Every set is drawn farther from the eye than it lies, so that a part
/// standing on the ground hides the grid under it from any side, and each
/// set one pixel farther than the one before, so that it gives way to that
/// one where they cross.
pub(crate) fn ground_stroke(set: usize) -> Stroke {
    let base = if set < 2 { GROUND_MAJOR } else { GROUND_MINOR };
    Stroke {
        nearer_px: GROUND_MAJOR.nearer_px - set as f64,
        ..base
    }
}

/// The colour of an item's faces in linear light, before the light falls on
/// them: the item's own colour, a little lighter if it is hovered and a
/// little towards the accent if it is selected.
///
/// The colour is moved as a screen holds it, not as light. Moved as light,
/// the same share that can hardly be seen on a pale wood turns a dark one
/// into another colour, because a dark colour is very little light.
pub(crate) fn face_colour(colour: [u8; 3], mark: Mark) -> [f64; 3] {
    let (towards, share) = match mark {
        Mark::None => return linear_colour(colour),
        Mark::Hovered => ([255; 3], HOVER_LIGHTENS),
        Mark::Selected => (ACCENT, SELECTION_TINTS),
    };
    [0, 1, 2].map(|channel| {
        let (own, towards) = (f64::from(colour[channel]), f64::from(towards[channel]));
        linear_from_level((own + (towards - own) * share) / 255.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::linear_from_shown;

    /// An unmarked item keeps its colour exactly, so the plain picture of
    /// one part does not change by a byte.
    #[test]
    fn an_unmarked_item_keeps_its_colour() {
        for colour in [[230, 205, 160], [0, 0, 0], [255, 255, 255], [92, 64, 51]] {
            assert_eq!(face_colour(colour, Mark::None), linear_colour(colour));
        }
    }

    /// A mark moves every channel of a colour towards its own, and never
    /// past it: no channel leaves the range a byte can hold.
    #[test]
    fn a_mark_moves_a_colour_part_of_the_way() {
        for colour in [[230, 205, 160], [0, 0, 0], [255, 255, 255], [92, 64, 51]] {
            let own = linear_colour(colour);
            let hovered = face_colour(colour, Mark::Hovered);
            let selected = face_colour(colour, Mark::Selected);
            let accent = linear_colour(ACCENT);
            for channel in 0..3 {
                assert!(hovered[channel] >= own[channel] && hovered[channel] <= 1.0);
                let (low, high) = (
                    own[channel].min(accent[channel]),
                    own[channel].max(accent[channel]),
                );
                assert!((low..=high).contains(&selected[channel]));
            }
        }
        // Black, hovered, is 0.05 of the way to white as a screen holds it:
        // a level of 0.05, between bytes 12 and 13. As light that is
        // ((0.05 + 0.055) / 1.055) ^ 2.4 = 0.0995261 ^ 2.4 = 0.003936.
        for channel in face_colour([0, 0, 0], Mark::Hovered) {
            assert!((channel - 0.003_936).abs() < 1e-6, "{channel}");
        }
        // White, selected, is 0.08 of the way to the accent, (80, 190, 255):
        // red 255 - 0.08 x 175 = 241, green 255 - 0.08 x 65 = 249.8, and
        // blue stays 255, which is all the light there is.
        let selected = face_colour([255, 255, 255], Mark::Selected);
        assert!((selected[0] - linear_from_shown(241)).abs() < 1e-12);
        assert!(selected[1] > linear_from_shown(249) && selected[1] < linear_from_shown(250));
        assert!((selected[2] - 1.0).abs() < 1e-12);
    }

    // The marks differ in weight and not in colour alone: a hovered item's
    // edges are heavier than an unmarked one's, and a selected item's
    // heavier again. Each mark's line has a dark rim wider than itself.
    //
    // These are numbers against numbers, so they are checked when the tests
    // are built: a value that breaks one stops the build and names the
    // line.
    const _: () = {
        assert!(HOVER_RIM.width_px > EDGE.width_px * 2.0);
        assert!(HOVER_RIM.width_px > HOVER_EDGE.width_px + 1.5);
        assert!(SELECTED_LINE.width_px > HOVER_EDGE.width_px);
        assert!(SELECTED_RIM.width_px > HOVER_RIM.width_px);
        assert!(SELECTED_RIM.width_px > SELECTED_LINE.width_px + 2.0);
        // A ghost's edges are fainter than a solid's.
        assert!(GHOST_EDGE.cover < EDGE.cover);
        // A mark's lines win over the item's own edges where both lie, and
        // its line over its rim.
        assert!(HOVER_RIM.nearer_px > EDGE.nearer_px);
        assert!(HOVER_EDGE.nearer_px > HOVER_RIM.nearer_px);
        assert!(SELECTED_RIM.nearer_px > EDGE.nearer_px);
        assert!(SELECTED_LINE.nearer_px > SELECTED_RIM.nearer_px);
        // Edges are drawn nearer than they lie, and the grid farther.
        assert!(EDGE.nearer_px > 0.0);
        assert!(GROUND_MAJOR.nearer_px < 0.0);
    };

    /// The grid's four sets: the strong lines are stronger than the fine
    /// ones, every set is drawn farther than it lies, and each set a whole
    /// pixel farther than the one before.
    #[test]
    fn the_grids_sets_are_drawn_one_behind_another() {
        let sets = [0, 1, 2, 3].map(ground_stroke);
        assert_eq!(sets.map(|set| set.nearer_px), [-1.0, -2.0, -3.0, -4.0]);
        assert_eq!(sets[0].cover, sets[1].cover);
        assert_eq!(sets[2].cover, sets[3].cover);
        assert!(sets[0].cover > sets[2].cover * 2.0);
    }
}
