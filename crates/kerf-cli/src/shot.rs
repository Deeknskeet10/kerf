// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `shot`: a picture of the built-in demo part, with no window.

use std::path::Path;

use kerf_core::demo;
use kerf_geom::RigidMm;
use kerf_render::{Camera, Image, ImageSize, render_offscreen};

use crate::demo::{blank, mesh};
use crate::error::CliError;
use crate::files;

/// The size of the picture, from `docs/milestone-0-plan.md`, section 6C.
pub const SIZE: ImageSize = ImageSize {
    width: 1280,
    height: 720,
};

/// Draws the demo part in its home view and writes the picture to `out` as
/// a PNG. Returns a line that says what was written and which adapter drew
/// it.
///
/// # Errors
///
/// Returns an error if `out` cannot be written, the part cannot be built, or
/// the picture cannot be drawn or encoded.
pub fn shot(out: &Path) -> Result<String, CliError> {
    files::check_target(out)?;

    let mesh = mesh(&blank(demo::LENGTH)?, &RigidMm::IDENTITY)?;
    let (lowest, highest) = mesh.bounds().ok_or(CliError::NothingLeft("demo part"))?;
    let rendered = render_offscreen(&mesh, &Camera::home(lowest, highest), SIZE)?;

    kerf_io::write_in_one_step(out, &png(&rendered.image)?)?;
    Ok(format!(
        "wrote {}: {} x {}, drawn by {}",
        out.display(),
        SIZE.width,
        SIZE.height,
        rendered.adapter
    ))
}

/// `image` as the bytes of a PNG file.
///
/// The picture is encoded in memory first, so that a failure leaves no half
/// file behind.
fn png(image: &Image) -> Result<Vec<u8>, CliError> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, image.size.width, image.size.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    // The renderer hands over sRGB-encoded bytes, and the file says so.
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&image.rgba)?;
    writer.finish()?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 2 x 1 picture, one red pixel and one half-clear blue one, comes
    /// back from a PNG decoder as the same eight bytes.
    #[test]
    fn a_picture_survives_the_trip_through_a_png() {
        let image = Image {
            size: ImageSize {
                width: 2,
                height: 1,
            },
            rgba: vec![255, 0, 0, 255, 0, 0, 255, 128],
        };
        let bytes = png(&image).unwrap();

        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut reader = decoder.read_info().unwrap();
        let info = reader.info();
        assert_eq!((info.width, info.height), (2, 1));
        assert_eq!(info.color_type, png::ColorType::Rgba);
        assert_eq!(info.bit_depth, png::BitDepth::Eight);
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let frame = reader.next_frame(&mut pixels).unwrap();
        assert_eq!(&pixels[..frame.buffer_size()], &image.rgba[..]);
    }

    /// The encoder refuses a picture whose bytes do not fill its size, and
    /// that comes back as an error.
    #[test]
    fn a_picture_with_too_few_bytes_is_an_error() {
        let image = Image {
            size: ImageSize {
                width: 2,
                height: 2,
            },
            rgba: vec![0; 8],
        };
        assert!(matches!(png(&image), Err(CliError::Png(_))));
    }
}
