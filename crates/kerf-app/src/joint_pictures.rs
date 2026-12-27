// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A picture of each kind of joint, for the chooser.
//!
//! The picture is of the kind's first case (`kerf_joints::JointKind::cases`)
//! pulled apart by its own steps, so that what each part is cut to can be
//! seen: the way `kerf-cli joint-shot` draws a case, which this follows.
//! The two parts are in two shades of wood. Each is drawn once, on the
//! shapes worker ([`crate::shaper`]), and kept for as long as the app runs.
//! A kind with no case, or whose case does not fit, has no picture, and the
//! chooser shows its name and its words alone.

use std::sync::Arc;

use kerf_core::{Axis, Document, Length, PartId, Point3};
use kerf_geom::{Extent, Stance, point_mm, rigid_mm, solid_mesh};
use kerf_joints::{Derived, JointState};
use kerf_render::{Camera, Ground, ImageSize, Item, Look, Mark, Scene, render_scene_offscreen};

use crate::session::Session;
use crate::shaper::{PictureJob, Shaper};

/// How big a picture is drawn, in pixels: four to three, as the chooser
/// shows it, at twice its size there so that it is sharp.
pub const SIZE: ImageSize = ImageSize {
    width: 240,
    height: 180,
};

/// The two shades the parts are drawn in, in the order the joint's meeting
/// names them: a pale wood and a darker one, as `kerf-cli joint-shot` has
/// them.
const SHADES: [[u8; 3]; 2] = [[222, 186, 132], [150, 104, 66]];

/// Asks the worker for the picture of every kind in the session's registry
/// that has not been asked for.
pub fn ask_all(shaper: &mut Shaper, session: &Session) {
    for kind in session.registry().kinds() {
        if shaper.picture_asked(kind.key()) {
            continue;
        }
        let Some(case) = kind.cases().into_iter().next() else {
            continue;
        };
        // Worked out here, where it is quick; meshed and drawn there.
        let derived = session.derive(&case.document);
        let document = case.document;
        shaper.ask_picture(PictureJob {
            key: kind.key().to_owned(),
            draw: Box::new(move || draw(&document, &derived)),
        });
    }
}

/// Draws the one joint of `document`, pulled apart.
///
/// # Errors
///
/// Why not, in words: the joint does not fit, a mesh or the picture could
/// not be made.
pub fn draw(document: &Document, derived: &Derived) -> Result<kerf_render::Image, String> {
    let joint = document.joints().first().ok_or("the case holds no joint")?;
    let worked = derived
        .joints
        .get(&joint.id)
        .ok_or("the joint is not worked out")?;
    let result = match (&worked.state, &worked.result) {
        (JointState::Fits, Some(result)) => result,
        _ => return Err("the case's joint does not fit".to_owned()),
    };
    let parts = joint.meeting.parts();

    // Pulled apart past each step's travel by half the largest size
    // across either part: enough to see between them.
    let mut across = 0_i64;
    for part in parts {
        if let Some(size) = document.size_of(part) {
            across = across.max(size.width.nm()).max(size.thickness.nm());
        }
    }
    let apart = across / 2;
    let mut moved = [Point3::default(); 2];
    for step in &result.steps {
        let part = parts[step.moves & 1];
        let Some(stance) = stance(document, part) else {
            continue;
        };
        let way = stance.direction(step.along);
        let by = step.travel.nm().saturating_add(apart);
        let offset = Point3::default().with(
            way.axis,
            Length::from_nm(if way.positive { by } else { -by }),
        );
        moved[step.moves & 1] = moved[step.moves & 1]
            .checked_add(offset)
            .ok_or("the parts would be pulled too far")?;
    }

    // Framed on the joint, not on the whole of two long parts.
    let pulled = moved
        .iter()
        .map(|by| by.x.nm().abs() + by.y.nm().abs() + by.z.nm().abs())
        .max()
        .unwrap_or(0);
    let reach = across.saturating_mul(2).saturating_add(pulled);
    let mut framed: Option<Extent> = None;
    let mut items = Vec::new();
    for (place, part) in parts.into_iter().enumerate() {
        let (Some(shaped), Some(stored)) = (derived.parts.get(&part), document.part(part)) else {
            continue;
        };
        let mesh = solid_mesh(&shaped.solid).map_err(|error| error.to_string())?;
        let mut placement = stored.placement.clone();
        placement.origin = placement
            .origin
            .checked_add(moved[place])
            .ok_or("the parts would be pulled too far")?;
        if let (Some(own), Some(stance)) = (shaped.solid.bounds(), Stance::of(&placement))
            && let Some(world) = stance.extent(own)
        {
            framed = Some(framed.map_or(world, |so_far| hull(so_far, world)));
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
    let framed = framed.ok_or("nothing to draw")?;
    let (mut lowest, mut highest) = (framed.min, framed.max);
    for axis in Axis::ALL {
        let middle = worked.at.along(axis).nm();
        let low = lowest.along(axis).nm().max(middle.saturating_sub(reach));
        let high = highest.along(axis).nm().min(middle.saturating_add(reach));
        lowest = lowest.with(axis, Length::from_nm(low.min(high)));
        highest = highest.with(axis, Length::from_nm(high.max(low)));
    }
    let scene = Scene {
        items,
        ground: Some(Ground::for_units(document.units())),
    };
    render_scene_offscreen(
        &scene,
        &Camera::home(point_mm(lowest), point_mm(highest)),
        SIZE,
    )
    .map(|rendered| rendered.image)
    .map_err(|error| error.to_string())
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
