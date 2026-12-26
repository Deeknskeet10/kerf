// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `shot`: a picture with no window, of a project or of the built-in demo
//! part.
//!
//! The two are drawn by different paths of the renderer, on purpose. The
//! demo part goes through the plain one, one mesh in one colour, whose
//! picture is held against `nix/reference/shot.png` byte for byte and must
//! not change. A project goes through `kerf_render::SceneBuilder`, the one
//! place a document becomes a scene, so the picture shows the project the
//! way the app's view does.

use std::path::Path;

use kerf_core::{Length, Point3, Units, demo};
use kerf_geom::RigidMm;
use kerf_render::{
    Camera, Ground, Image, ImageSize, SceneBuilder, Showing, render_offscreen,
    render_scene_offscreen,
};

use crate::demo::{blank, mesh};
use crate::error::CliError;
use crate::files;

/// The size of the picture, from `docs/milestone-0-plan.md`, section 6C.
pub const SIZE: ImageSize = ImageSize {
    width: 1280,
    height: 720,
};

/// The grid under a project shown in inches: a line every inch, and a
/// stronger one every 12, which is every foot. A choice of how to draw, not
/// a size of anything.
const INCH_GRID: (Length, u32) = (Length::from_nm(Length::NM_PER_INCH), 12);

/// The grid under a project shown in millimetres: a line every 10 mm, and a
/// stronger one every 10, which is every 100 mm.
const MM_GRID: (Length, u32) = (Length::from_nm(10 * Length::NM_PER_MM), 10);

/// How far the view of a project with nothing to draw reaches from the
/// origin, each way along the ground: a metre. That is the patch of grid
/// the renderer lays under an empty scene, where a first part would be set
/// down.
const EMPTY_REACH: Length = Length::from_nm(1000 * Length::NM_PER_MM);

/// Draws the demo part in its home view and writes the picture to `out` as
/// a PNG. Returns a line that says what was written and which adapter drew
/// it.
///
/// # Errors
///
/// Returns an error if `out` cannot be written, the part cannot be built, or
/// the picture cannot be drawn or encoded.
pub fn shot(out: &Path) -> Result<String, CliError> {
    files::check_picture_target(out)?;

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

/// Draws the project file `project` and writes the picture to `out` as a
/// PNG. Returns a line that says what was written, how much of the project
/// is in it and which adapter drew it.
///
/// The picture is the project as the app shows it when it is opened, with
/// nothing selected: every part in the colour of its species with its edges
/// drawn, the parts of a ghosted layer faint, the parts of a hidden layer
/// left out, and the ground grid under them. The view is the home view of
/// the box round everything that is drawn, so the whole project is in the
/// picture.
///
/// A project with nothing to draw, because it has no parts or all of them
/// are in hidden layers, gives the ground grid alone: the patch about the
/// origin, seen from the home view of a square of ground [`EMPTY_REACH`]
/// each way.
///
/// # Errors
///
/// Returns an error that names the file if `out` cannot be written or is a
/// project itself, or if `project` cannot be opened or drawn; and an error
/// if the picture cannot be drawn or encoded.
pub fn shot_project(project: &Path, out: &Path) -> Result<String, CliError> {
    files::check_picture_target(out)?;
    let document = kerf_io::load(project)?;
    // Both folders are there by now: the project was read from one, and the
    // picture's passed the check.
    if files::same_place(project, out)? {
        return Err(CliError::OverTheProject(out.to_owned()));
    }

    let scene = SceneBuilder::new()
        .build(
            &document,
            &Showing::default(),
            Some(ground(document.units())),
        )
        .map_err(|source| CliError::NoShape {
            file: project.to_owned(),
            source,
        })?;
    let (lowest, highest) = scene.bounds_mm().unwrap_or_else(empty_view);
    let rendered = render_scene_offscreen(&scene, &Camera::home(lowest, highest), SIZE)?;

    kerf_io::write_in_one_step(out, &png(&rendered.image)?)?;
    Ok(format!(
        "wrote {}: {}, {} x {}, drawn by {}",
        out.display(),
        drawn(project, scene.items.len(), document.parts().len()),
        SIZE.width,
        SIZE.height,
        rendered.adapter
    ))
}

/// `length` in floating-point millimetres, for the renderer. `kerf-geom`
/// does the conversion, as for everything that is drawn: this crate holds
/// lengths as whole nanometres.
fn mm(length: Length) -> f64 {
    RigidMm::shift(Point3::new(length, Length::ZERO, Length::ZERO)).translation[0]
}

/// The grid a project is drawn on: in steps the project's units count in.
fn ground(units: Units) -> Ground {
    let (spacing, major_every) = match units {
        Units::FractionalInches | Units::DecimalInches => INCH_GRID,
        Units::Millimetres => MM_GRID,
    };
    Ground {
        spacing_mm: mm(spacing),
        major_every,
    }
}

/// The box the view frames when a project has nothing to draw: a square of
/// ground about the origin, as its lowest corner and its highest.
fn empty_view() -> ([f64; 3], [f64; 3]) {
    let reach = mm(EMPTY_REACH);
    ([-reach, -reach, 0.0], [reach, reach, 0.0])
}

/// What a picture of `project` holds, in words: `shown` of its `all` parts.
/// The parts left out are those of hidden layers.
fn drawn(project: &Path, shown: usize, all: usize) -> String {
    let project = project.display();
    let parts = |count: usize| {
        if count == 1 {
            "1 part".to_owned()
        } else {
            format!("{count} parts")
        }
    };
    if all == 0 {
        format!("the ground alone, because {project} has no parts")
    } else if shown == 0 {
        format!("the ground alone, because every part of {project} is in a hidden layer")
    } else if shown == all {
        format!("{} of {project}", parts(all))
    } else {
        format!(
            "{shown} of the {} of {project}, the rest being in hidden layers",
            parts(all)
        )
    }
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

    /// An inch is 25.4 mm by definition, so the grid of an inch project has
    /// a line every 25.4 mm and a stronger one every 12 x 25.4 = 304.8 mm, a
    /// foot. A millimetre project has a line every 10 mm and a stronger one
    /// every 10 x 10 = 100 mm.
    #[test]
    fn the_grid_counts_in_the_projects_units() {
        for units in [Units::FractionalInches, Units::DecimalInches] {
            assert_eq!(
                ground(units),
                Ground {
                    spacing_mm: 25.4,
                    major_every: 12
                }
            );
        }
        assert_eq!(
            ground(Units::Millimetres),
            Ground {
                spacing_mm: 10.0,
                major_every: 10
            }
        );
    }

    /// A metre is 1,000 mm each way from the origin, and the ground is at
    /// Z = 0.
    #[test]
    fn a_project_with_nothing_to_draw_is_seen_as_a_square_of_ground() {
        assert_eq!(
            empty_view(),
            ([-1000.0, -1000.0, 0.0], [1000.0, 1000.0, 0.0])
        );
    }

    #[test]
    fn the_line_says_how_much_of_the_project_is_in_the_picture() {
        let bench = Path::new("bench.kerf");
        assert_eq!(drawn(bench, 13, 13), "13 parts of bench.kerf");
        assert_eq!(drawn(bench, 1, 1), "1 part of bench.kerf");
        assert_eq!(
            drawn(bench, 12, 13),
            "12 of the 13 parts of bench.kerf, the rest being in hidden layers"
        );
        assert_eq!(
            drawn(bench, 0, 13),
            "the ground alone, because every part of bench.kerf is in a hidden layer"
        );
        assert_eq!(
            drawn(bench, 0, 0),
            "the ground alone, because bench.kerf has no parts"
        );
    }
}
