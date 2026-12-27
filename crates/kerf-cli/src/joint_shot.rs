// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `joint-shot`: a picture of one case of a kind of joint, together or
//! pulled apart, with no window.
//!
//! The case is one of the made-up joints the kind gives the contract suite
//! (`kerf_joints::JointKind::cases`). Its project is worked out by
//! `kerf_joints::derive`, each finished part is meshed by the default
//! kernel, and the scene is built from those meshes directly: the two
//! parts in two shades of wood so that one can be told from the other.
//! Pulled apart, each step of the joint's way apart is taken in order, the
//! moving part going its travel and then the length asked for beyond it.

use std::path::Path;
use std::sync::Arc;

use kerf_core::{Axis, Document, Length, PartId, Point3};
use kerf_geom::{Extent, Stance, point_mm, rigid_mm, solid_mesh};
use kerf_joints::{JointState, Registry, derive};
use kerf_render::{Camera, Ground, Image, Item, Look, Mark, Scene, render_scene_offscreen};

use crate::error::CliError;
use crate::files;
use crate::shot::SIZE;

/// Why a command failed: why a picture of a joint could not be made, or
/// why any other command failed, as [`CliError`] says it.
#[derive(Debug, thiserror::Error)]
pub enum Failure {
    /// No kind has this key.
    #[error("there is no joint \"{key}\"; the joints are: {known}")]
    NoKind {
        /// The key asked for.
        key: String,
        /// The keys there are, in the registry's order.
        known: String,
    },
    /// The kind has no case of this number.
    #[error("the joint \"{key}\" has cases 1 to {count}, and there is no case {asked}")]
    NoCase {
        /// The kind.
        key: String,
        /// How many cases it has.
        count: usize,
        /// The case asked for.
        asked: usize,
    },
    /// The case's joint does not fit: a mistake in the kind's cases.
    #[error("case {number} of \"{key}\" does not fit: {why}")]
    DoesNotFit {
        /// The kind.
        key: String,
        /// The case.
        number: usize,
        /// Its reason, as text.
        why: String,
    },
    /// How far apart is less than nothing.
    #[error("--apart cannot be less than nothing")]
    BackwardsApart,
    /// Anything else, as the other commands say it.
    #[error(transparent)]
    Cli(#[from] CliError),
}

/// The two shades the parts are drawn in, in the order the joint's
/// meeting names them: a pale wood and a darker one.
const SHADES: [[u8; 3]; 2] = [[222, 186, 132], [150, 104, 66]];

/// Draws case `case` (counted from 1) of the kind `key`, together, or with
/// its parts pulled apart by `apart` past each step's travel, and writes
/// the picture to `out` as a PNG. Returns a line that says what was drawn.
///
/// # Errors
///
/// Returns an error if the kind or the case is not there, if its joint
/// does not fit, or if the picture cannot be drawn or written.
pub fn joint_shot(
    key: &str,
    out: &Path,
    case: usize,
    apart: Option<Length>,
) -> Result<String, Failure> {
    files::check_picture_target(out)?;
    let registry = Registry::builtin();
    let kind = registry.kind(key).ok_or_else(|| Failure::NoKind {
        key: key.to_owned(),
        known: registry
            .kinds()
            .map(|kind| kind.key())
            .collect::<Vec<_>>()
            .join(", "),
    })?;
    let cases = kind.cases();
    let chosen = case
        .checked_sub(1)
        .and_then(|place| cases.get(place))
        .ok_or_else(|| Failure::NoCase {
            key: key.to_owned(),
            count: cases.len(),
            asked: case,
        })?;
    if apart.is_some_and(|apart| apart < Length::ZERO) {
        return Err(Failure::BackwardsApart);
    }
    let document = &chosen.document;
    let derived = derive(document, &registry);
    let Some(joint) = document.joints().first() else {
        return Err(Failure::DoesNotFit {
            key: key.to_owned(),
            number: case,
            why: "it holds no joint".to_owned(),
        });
    };
    let worked = &derived.joints[&joint.id];
    let result = match (&worked.state, &worked.result) {
        (JointState::Fits, Some(result)) => result,
        (JointState::DoesNotFit(why), _) => {
            return Err(Failure::DoesNotFit {
                key: key.to_owned(),
                number: case,
                why: why.show(document),
            });
        }
        (JointState::Fits, None) => {
            return Err(Failure::DoesNotFit {
                key: key.to_owned(),
                number: case,
                why: "it has no result".to_owned(),
            });
        }
    };
    let parts = joint.meeting.parts();

    // How far each part is moved, in the world, in whole nanometres.
    let mut moved = [Point3::default(); 2];
    if let Some(apart) = apart {
        for step in &result.steps {
            let part = parts[step.moves & 1];
            let Some(stance) = stance(document, part) else {
                continue;
            };
            let way = stance.direction(step.along);
            let by = step.travel.nm().saturating_add(apart.nm());
            let offset = Point3::default().with(
                way.axis,
                Length::from_nm(if way.positive { by } else { -by }),
            );
            moved[step.moves & 1] = moved[step.moves & 1]
                .checked_add(offset)
                .ok_or(CliError::TooLong)?;
        }
    }

    // The view frames the joint, not the whole of two long parts: the box
    // round both finished parts where they stand, cut down to `reach`
    // each way of the joint's mark. `reach` is twice the largest size
    // across either part, with the distance they were pulled apart.
    let mut reach = 0_i64;
    for part in parts {
        if let Some(size) = document.size_of(part) {
            reach = reach.max(size.width.nm()).max(size.thickness.nm());
        }
    }
    let pulled = moved
        .iter()
        .map(|by| by.x.nm().abs() + by.y.nm().abs() + by.z.nm().abs())
        .max()
        .unwrap_or(0);
    let reach = reach.saturating_mul(2).saturating_add(pulled);
    let mut framed: Option<Extent> = None;

    let mut items = Vec::new();
    for (place, part) in parts.into_iter().enumerate() {
        let (Some(shaped), Some(stored)) = (derived.parts.get(&part), document.part(part)) else {
            continue;
        };
        let mesh = solid_mesh(&shaped.solid).map_err(CliError::from)?;
        let mut placement = stored.placement.clone();
        placement.origin = placement
            .origin
            .checked_add(moved[place])
            .ok_or(CliError::TooLong)?;
        if let (Some(own), Some(stance)) = (shaped.solid.bounds(), Stance::of(&placement))
            && let Some(world) = stance.extent(own)
        {
            framed = Some(match framed {
                None => world,
                Some(so_far) => hull(so_far, world),
            });
        }
        items.push(Item {
            id: part.get(),
            mesh: Arc::new(mesh),
            placement: rigid_mm(&placement),
            colour: SHADES[place],
            look: Look::Solid,
            mark: Mark::None,
            pickable: false,
            troubled: false,
        });
    }
    let scene = Scene {
        items,
        ground: Some(Ground::for_units(document.units())),
    };
    let framed = framed.ok_or(CliError::NothingLeft("joint"))?;
    let mut lowest = framed.min;
    let mut highest = framed.max;
    for axis in Axis::ALL {
        let middle = worked.at.along(axis).nm();
        let low = lowest.along(axis).nm().max(middle.saturating_sub(reach));
        let high = highest.along(axis).nm().min(middle.saturating_add(reach));
        lowest = lowest.with(axis, Length::from_nm(low.min(high)));
        highest = highest.with(axis, Length::from_nm(high.max(low)));
    }
    let (lowest, highest) = (point_mm(lowest), point_mm(highest));
    let rendered = render_scene_offscreen(&scene, &Camera::home(lowest, highest), SIZE)
        .map_err(CliError::from)?;
    kerf_io::write_in_one_step(out, &png(&rendered.image)?).map_err(CliError::from)?;
    let how = match apart {
        None => "together".to_owned(),
        Some(apart) => format!(
            "pulled apart {} past each step",
            kerf_core::units::show(apart, document.units())
        ),
    };
    Ok(format!(
        "wrote {}: {}, case {case} of {} ({}), {how}, {} x {}, drawn by {}",
        out.display(),
        kind.key(),
        cases.len(),
        chosen.name,
        SIZE.width,
        SIZE.height,
        rendered.adapter
    ))
}

/// The box round two boxes.
fn hull(one: Extent, other: Extent) -> Extent {
    let mut found = one;
    for axis in Axis::ALL {
        found.min = found
            .min
            .with(axis, one.min.along(axis).min(other.min.along(axis)));
        found.max = found
            .max
            .with(axis, one.max.along(axis).max(other.max.along(axis)));
    }
    found
}

/// How a part's frame stands in the world, if it stands square.
fn stance(document: &Document, part: PartId) -> Option<Stance> {
    Stance::of(&document.part(part)?.placement)
}

/// `image` as the bytes of a PNG file, encoded in memory so that a failure
/// leaves no half file behind. As `shot` writes its pictures.
fn png(image: &Image) -> Result<Vec<u8>, CliError> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, image.size.width, image.size.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&image.rgba)?;
    writer.finish()?;
    Ok(bytes)
}
