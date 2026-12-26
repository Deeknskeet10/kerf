// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The light, the colours, and the two ways a colour is written down.
//!
//! A colour is written here the way a screen and a PNG file hold it: three
//! bytes that are not proportional to light (sRGB). Light is added up and
//! averaged in linear values, where twice the number is twice the light.
//! [`linear_from_shown`] goes from the first to the second; the adapter goes
//! back once, when it stores the finished picture.

/// The direction towards the light, in the camera's own frame: to the
/// viewer's right, up, and back towards the viewer.
///
/// The light is fixed to the camera and not to the world: it comes over the
/// viewer's right shoulder, mostly from behind and above. So whichever way
/// the view is turned, the faces towards the viewer are the lit ones.
///
/// A face gets no direct light if it is turned 90 degrees or more from this
/// direction. A face the viewer can see is that far round only if it is
/// close to edge-on and points down or to the left in the picture: within
/// 27 degrees of edge-on if it points straight down (the tangent is 4/8),
/// within 8 degrees if it points straight left (1/8). Looking down on a
/// part more steeply than 63 degrees puts its upright faces there, and they
/// show the ambient share alone.
///
/// (1, 4, 8) has length exactly 9, so these three already have length one.
pub(crate) const TOWARD_LIGHT: [f64; 3] = [1.0 / 9.0, 4.0 / 9.0, 8.0 / 9.0];

/// How faces and what is behind them are coloured and lit.
///
/// Everything Kerf shows uses [`Shading::PLAN`]. A test may use another, for
/// example white on black, where the right answer is known without a
/// colour table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shading {
    /// What a pixel shows where there is no solid: red, green and blue as a
    /// screen holds them.
    pub(crate) background: [u8; 3],
    /// The colour of a face that the light meets squarely, as a screen
    /// holds it, for the one part of the plain picture
    /// ([`crate::SceneRenderer::set_mesh`]). In a scene each item brings its
    /// own colour.
    pub(crate) part: [u8; 3],
    /// The share of its colour's light that a face gives off whichever way
    /// it points, so that no face is black.
    pub(crate) ambient: f64,
    /// The further share that a face gives off when the light meets it
    /// squarely. It falls with the cosine of the angle between the face's
    /// normal and [`TOWARD_LIGHT`], to nothing at 90 degrees.
    pub(crate) direct: f64,
}

impl Shading {
    /// The background and the light of every picture, and the colour of the
    /// plain picture's one part.
    ///
    /// That part colour is a pale softwood colour: (230, 205, 160). The two
    /// shares add up to one, so the brightest a face can be is its own
    /// colour and nothing is ever brighter than a byte can hold.
    pub(crate) const PLAN: Self = Self {
        background: [32, 36, 40],
        part: [230, 205, 160],
        ambient: 0.3,
        direct: 0.7,
    };

    /// The background as the pixel a picture holds: opaque.
    #[cfg(test)]
    pub(crate) const fn background_pixel(&self) -> [u8; 4] {
        let [red, green, blue] = self.background;
        [red, green, blue, 255]
    }
}

/// The linear value, from 0 to 1, of a colour byte as a screen holds it.
///
/// This is the sRGB standard's curve (IEC 61966-2-1): a straight piece near
/// black, then a power of 2.4.
pub(crate) fn linear_from_shown(byte: u8) -> f64 {
    linear_from_level(f64::from(byte) / 255.0)
}

/// [`linear_from_shown`] for a level between two bytes: `shown` runs from 0
/// to 1 where a byte runs from 0 to 255.
pub(crate) fn linear_from_level(shown: f64) -> f64 {
    if shown <= 0.040_45 {
        shown / 12.92
    } else {
        ((shown + 0.055) / 1.055).powf(2.4)
    }
}

/// [`linear_from_shown`] for the three bytes of a colour.
pub(crate) fn linear_colour(shown: [u8; 3]) -> [f64; 3] {
    shown.map(linear_from_shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (1/9)^2 + (4/9)^2 + (8/9)^2 = (1 + 16 + 64) / 81 = 1.
    #[test]
    fn the_light_direction_has_length_one() {
        let length_squared: f64 = TOWARD_LIGHT.iter().map(|part| part * part).sum();
        assert!((length_squared - 1.0).abs() < 1e-15, "{length_squared}");
        // Right of the viewer, above, and behind: all three are positive.
        assert!(TOWARD_LIGHT.iter().all(|part| *part > 0.0));
    }

    /// The two ends and three values in between, worked by hand from the
    /// standard's curve:
    ///
    /// - 10 is on the straight piece: 10 / 255 = 0.039216, / 12.92 =
    ///   0.003035.
    /// - 128: 128 / 255 = 0.501961; (0.501961 + 0.055) / 1.055 = 0.527925;
    ///   to the power 2.4 = 0.215861.
    /// - 188: 188 / 255 = 0.737255; (0.737255 + 0.055) / 1.055 = 0.750952;
    ///   to the power 2.4 = 0.502886. Half the light is byte 188, not 128.
    #[test]
    fn a_colour_byte_becomes_a_linear_value() {
        assert_eq!(linear_from_shown(0), 0.0);
        assert!((linear_from_shown(255) - 1.0).abs() < 1e-12);
        for (byte, linear) in [(10, 0.003_035), (128, 0.215_861), (188, 0.502_886)] {
            let found = linear_from_shown(byte);
            assert!((found - linear).abs() < 1e-6, "{byte}: {found}");
        }
    }

    #[test]
    fn the_plan_look_never_overflows_a_byte() {
        let shading = Shading::PLAN;
        assert!(shading.ambient > 0.0 && shading.direct > 0.0);
        assert!((shading.ambient + shading.direct - 1.0).abs() < 1e-12);
    }
}
