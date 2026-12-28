// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Numbers that say how two pictures differ, and whether one shows a part.
//!
//! No picture is compared with a file in the repository (ADR 0007, the
//! image rule). Every comparison here is between two pictures made in the
//! same run.

/// A picture in memory: four bytes a pixel, red, green, blue and alpha, in
/// rows from the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Picture {
    /// The pixel `x` from the left and `y` from the top.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        assert!(x < self.width && y < self.height, "({x}, {y}) is outside");
        let at = (y as usize * self.width as usize + x as usize) * 4;
        [
            self.rgba[at],
            self.rgba[at + 1],
            self.rgba[at + 2],
            self.rgba[at + 3],
        ]
    }

    pub fn pixels(&self) -> impl Iterator<Item = &[u8; 4]> {
        self.rgba.as_chunks::<4>().0.iter()
    }

    pub fn pixel_count(&self) -> f64 {
        f64::from(self.width) * f64::from(self.height)
    }

    /// The part of the picture that starts `left` from the left and `top`
    /// from the top and is `width` by `height`.
    pub fn crop(&self, left: u32, top: u32, width: u32, height: u32) -> Self {
        assert!(
            left + width <= self.width && top + height <= self.height,
            "{width} x {height} at ({left}, {top}) is not inside {} x {}",
            self.width,
            self.height
        );
        let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
        for y in top..top + height {
            let from = (y as usize * self.width as usize + left as usize) * 4;
            rgba.extend_from_slice(&self.rgba[from..from + width as usize * 4]);
        }
        Self {
            width,
            height,
            rgba,
        }
    }

    /// The picture without its alpha: three bytes a pixel.
    pub fn rgb(&self) -> Vec<u8> {
        self.pixels()
            .flat_map(|pixel| &pixel[..3])
            .copied()
            .collect()
    }
}

/// The largest difference between two pixels in any of the channels given.
fn furthest(a: &[u8; 4], b: &[u8; 4], channels: usize) -> u8 {
    a.iter()
        .zip(b)
        .take(channels)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0)
}

fn same_size(a: &Picture, b: &Picture) -> Result<(), String> {
    if (a.width, a.height) == (b.width, b.height)
        && a.rgba.len() == b.rgba.len()
        && a.rgba.len() == a.width as usize * a.height as usize * 4
    {
        Ok(())
    } else {
        Err(format!(
            "the pictures are {} x {} ({} bytes) and {} x {} ({} bytes)",
            a.width,
            a.height,
            a.rgba.len(),
            b.width,
            b.height,
            b.rgba.len()
        ))
    }
}

/// How far apart two pictures are on average, in 255ths: the mean, over
/// every pixel and its red, green and blue, of the difference between the
/// two bytes.
///
/// Alpha is left out so that it cannot water the mean down: every picture
/// here is opaque, and three equal alphas in every four bytes would make
/// any difference look a quarter smaller.
pub fn mean_difference(a: &Picture, b: &Picture) -> Result<f64, String> {
    same_size(a, b)?;
    let total: u64 = a
        .pixels()
        .zip(b.pixels())
        .flat_map(|(a, b)| a.iter().zip(b).take(3))
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    Ok(total as f64 / (a.pixel_count() * 3.0))
}

/// The share of pixels in which red, green, blue or alpha differs by more
/// than `by` 255ths.
pub fn share_differing(a: &Picture, b: &Picture, by: u8) -> Result<f64, String> {
    same_size(a, b)?;
    let differing = a
        .pixels()
        .zip(b.pixels())
        .filter(|(a, b)| furthest(a, b, 4) > by)
        .count();
    Ok(differing as f64 / a.pixel_count())
}

/// How far a pixel must be from the background, in 255ths in any colour
/// channel, to count as part of the part. The darkest face of the part is
/// much further than this from the background, and a driver's rounding is
/// much nearer.
const CLEARLY_NOT_BACKGROUND: u8 = 40;

/// How far a corner of the picture may be from another and still count as
/// the same background, in 255ths in any channel.
///
/// The view has a grid on the ground, and a corner of the picture may fall
/// on one of its lines. The strong lines are white laid on at 11%: over a
/// background of 32, 36 and 40 that is at most 0.11 x (255 - 32) = 24.5
/// lighter. Milestone 0 had no grid and allowed 2 here.
///
/// Where a strong line of one way crosses one of the other, a pixel may be
/// covered by both, each 11%: 1 - 0.89 x 0.89 = 0.208, and 0.208 x 223 =
/// 46.4 lighter, which is more than [`CLEARLY_NOT_BACKGROUND`]: a corner
/// on a crossing would count as on the part. Once the toolbar took a row
/// the view at 1280 by 800 had its corner on such a crossing, 27 lighter.
/// So a corner is not one pixel but the pixel nearest the background in a
/// block of [`CORNER_BLOCK`] at the picture's corner: the lines are a pixel
/// or two wide, and a block that size holds pixels off any crossing. The
/// allowance is then one line's, 24.5, which stays below
/// [`CLEARLY_NOT_BACKGROUND`].
const A_GRID_LINE_AT_MOST: u8 = 26;

/// The side of the block of pixels at each corner of the picture that its
/// corner colour is taken from, in pixels.
const CORNER_BLOCK: u32 = 6;

/// The colour of the corner of `picture` at the far end of the block that
/// starts at `(x0, y0)`: of the block's pixels, the one nearest `to`, so that
/// a line of the grid through the corner is passed over.
fn corner_colour(picture: &Picture, x0: u32, y0: u32, to: &[u8; 4]) -> [u8; 4] {
    let mut nearest = picture.pixel(x0, y0);
    for y in y0..(y0 + CORNER_BLOCK).min(picture.height) {
        for x in x0..(x0 + CORNER_BLOCK).min(picture.width) {
            let pixel = picture.pixel(x, y);
            if furthest(&pixel, to, 4) < furthest(&nearest, to, 4) {
                nearest = pixel;
            }
        }
    }
    nearest
}

/// The smallest and the largest share of the picture the part may take.
///
/// The home view keeps the whole part inside a ball that takes nine tenths
/// of the picture's shorter side, so the part can never fill the picture,
/// and a board seen from any side but end-on takes a good few hundredths of
/// it.
const PART_SHARE: std::ops::RangeInclusive<f64> = 0.02..=0.60;

/// How a picture shows that the view is not blank. Returns the share of
/// the picture the part takes.
///
/// A blank view is one colour all over, whether that colour is the
/// background, black, or nothing at all. This asks for three things a blank
/// view cannot have:
///
/// 1. The four corners are one colour, give or take a line of the ground
///    grid. That is the background: the part is framed well inside the
///    picture, however the view is turned.
/// 2. The pixel in the middle is clearly another colour. The camera looks
///    at the middle of the part's box, and the part is solid there, so the
///    middle of the picture is on the part.
/// 3. The pixels that are clearly not the background make up a share of
///    the picture that a part can: not a speck, and not all of it.
pub fn not_blank(picture: &Picture) -> Result<f64, String> {
    same_size(picture, picture)?;
    if picture.width == 0 || picture.height == 0 {
        return Err("the picture has no pixels".to_owned());
    }
    let (right, bottom) = (
        picture.width.saturating_sub(CORNER_BLOCK),
        picture.height.saturating_sub(CORNER_BLOCK),
    );
    // The background is the darkest pixel of the top left block: a line of
    // the grid only ever lightens it.
    let darkest = (0..CORNER_BLOCK.min(picture.height))
        .flat_map(|y| (0..CORNER_BLOCK.min(picture.width)).map(move |x| (x, y)))
        .map(|(x, y)| picture.pixel(x, y))
        .min_by_key(|pixel| {
            pixel[..3]
                .iter()
                .map(|channel| u32::from(*channel))
                .sum::<u32>()
        });
    let background = darkest.unwrap_or_else(|| picture.pixel(0, 0));
    for (x, y) in [(right, 0), (0, bottom), (right, bottom)] {
        let corner = corner_colour(picture, x, y, &background);
        if furthest(&corner, &background, 4) > A_GRID_LINE_AT_MOST {
            return Err(format!(
                "the corners are not one colour: {background:?} at the top left and {corner:?} \
                 at ({x}, {y})"
            ));
        }
    }

    let middle = picture.pixel(picture.width / 2, picture.height / 2);
    if furthest(&middle, &background, 3) <= CLEARLY_NOT_BACKGROUND {
        return Err(format!(
            "the middle of the picture is {middle:?}, which is the background {background:?} \
             or close to it: the part is not there"
        ));
    }

    let on_the_part = picture
        .pixels()
        .filter(|pixel| furthest(pixel, &background, 3) > CLEARLY_NOT_BACKGROUND)
        .count();
    let share = on_the_part as f64 / picture.pixel_count();
    if PART_SHARE.contains(&share) {
        Ok(share)
    } else {
        Err(format!(
            "{:.1}% of the picture is clearly not background, and a part takes from {:.0}% to \
             {:.0}%",
            share * 100.0,
            PART_SHARE.start() * 100.0,
            PART_SHARE.end() * 100.0
        ))
    }
}

/// The measures are themselves checked on pictures small enough to work
/// out by hand.
mod tests {
    use super::*;

    /// A picture of one colour with a block of another in it.
    fn block(
        size: u32,
        colour: [u8; 4],
        inner: std::ops::Range<u32>,
        inner_colour: [u8; 4],
    ) -> Picture {
        let mut rgba = Vec::new();
        for y in 0..size {
            for x in 0..size {
                let inside = inner.contains(&x) && inner.contains(&y);
                rgba.extend_from_slice(if inside { &inner_colour } else { &colour });
            }
        }
        Picture {
            width: size,
            height: size,
            rgba,
        }
    }

    const DARK: [u8; 4] = [30, 30, 30, 255];
    const LIGHT: [u8; 4] = [230, 200, 160, 255];

    /// Two pictures of 10 x 10. In one, a block of 4 x 4 is lighter by
    /// 200, 170 and 130. The sum of the differences is 16 x 500 = 8000 over
    /// 100 pixels x 3 channels: a mean of 26.67 255ths. 16 pixels of 100
    /// differ by more than 4: 16%.
    #[test]
    fn the_mean_and_the_share_are_as_worked_by_hand() {
        let plain = block(10, DARK, 0..0, DARK);
        let marked = block(10, DARK, 3..7, LIGHT);

        let mean = mean_difference(&plain, &marked).expect("the same size");
        assert!((mean - 8000.0 / 300.0).abs() < 1e-12, "{mean}");
        assert_eq!(share_differing(&plain, &marked, 4), Ok(0.16));
        assert_eq!(share_differing(&plain, &marked, 200), Ok(0.0));
        assert_eq!(mean_difference(&plain, &plain), Ok(0.0));
    }

    /// Alpha does not count towards the mean, and does count towards the
    /// share: a picture that differs only in the alpha of one pixel of 100
    /// has a mean of 0 and a share of 1%.
    #[test]
    fn alpha_counts_towards_the_share_and_not_the_mean() {
        let plain = block(10, DARK, 0..0, DARK);
        let mut see_through = plain.clone();
        see_through.rgba[3] = 0;
        assert_eq!(mean_difference(&plain, &see_through), Ok(0.0));
        assert_eq!(share_differing(&plain, &see_through, 4), Ok(0.01));
    }

    #[test]
    fn pictures_of_two_sizes_are_not_compared() {
        let small = block(10, DARK, 0..0, DARK);
        let large = block(12, DARK, 0..0, DARK);
        assert!(mean_difference(&small, &large).is_err());
        assert!(share_differing(&small, &large, 4).is_err());
    }

    /// A block of 4 x 4 in 10 x 10 covers the middle and 16% of the
    /// picture: a part.
    #[test]
    fn a_picture_with_a_part_in_the_middle_is_not_blank() {
        assert_eq!(not_blank(&block(10, DARK, 3..7, LIGHT)), Ok(0.16));
    }

    /// One colour all over, whatever the colour; a part that fills the
    /// picture; a speck; a part that is not in the middle; and a picture
    /// with no corners to call background. The odd corner is a whole block
    /// of [`CORNER_BLOCK`]: one odd pixel there is what a line of the grid
    /// makes, and is passed over (see the next test).
    #[test]
    fn every_kind_of_blank_is_refused() {
        let all_background = block(10, DARK, 0..0, DARK);
        let nothing_at_all = block(10, [0; 4], 0..0, [0; 4]);
        let all_part = block(10, LIGHT, 0..0, LIGHT);
        let fills_the_picture = block(10, DARK, 1..9, LIGHT);
        let a_speck = block(100, DARK, 50..51, LIGHT);
        let off_to_one_side = block(10, DARK, 1..4, LIGHT);
        let mut odd_corner = block(20, DARK, 7..13, LIGHT);
        for y in 0..CORNER_BLOCK {
            for x in 0..CORNER_BLOCK {
                let at = (y * 20 + x) as usize * 4;
                odd_corner.rgba[at..at + 4].copy_from_slice(&LIGHT);
            }
        }

        for (name, picture) in [
            ("all background", all_background),
            ("nothing at all", nothing_at_all),
            ("all part", all_part),
            ("fills the picture", fills_the_picture),
            ("a speck", a_speck),
            ("off to one side", off_to_one_side),
            ("an odd corner", odd_corner),
        ] {
            assert!(
                not_blank(&picture).is_err(),
                "{name} passed as a view of a part"
            );
        }
    }

    /// A corner on a crossing of two strong lines of the grid, each white
    /// at 11% over the background: 0.208 x 223 = 46 lighter, more than a
    /// part's pixel need be. The corner is taken from the pixels beside it,
    /// off the crossing, and the picture is a part's; a crossing as wide as
    /// the whole block is not passed over.
    #[test]
    fn a_corner_on_a_crossing_of_the_grid_is_passed_over() {
        // One line along the bottom row and one down the right column, each
        // 24 lighter, and 46 lighter where they cross, at the corner. The
        // crossing alone is clearly not background, so the part's share is
        // its 36 pixels and that one.
        let line = [DARK[0] + 24, DARK[1] + 24, DARK[2] + 24, 255];
        let crossing = [DARK[0] + 46, DARK[1] + 46, DARK[2] + 46, 255];
        let mut picture = block(20, DARK, 7..13, LIGHT);
        for along in 0..20 {
            for at in [
                (19 * 20 + along) as usize * 4,
                (along * 20 + 19) as usize * 4,
            ] {
                picture.rgba[at..at + 4].copy_from_slice(&line);
            }
        }
        let corner = (19 * 20 + 19) * 4;
        picture.rgba[corner..corner + 4].copy_from_slice(&crossing);
        assert_eq!(not_blank(&picture), Ok(37.0 / 400.0));

        let mut covered = block(20, DARK, 7..13, LIGHT);
        for y in 20 - CORNER_BLOCK..20 {
            for x in 20 - CORNER_BLOCK..20 {
                let at = (y * 20 + x) as usize * 4;
                covered.rgba[at..at + 4].copy_from_slice(&crossing);
            }
        }
        assert!(not_blank(&covered).is_err());
    }
}
