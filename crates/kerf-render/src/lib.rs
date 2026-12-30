// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The wgpu viewport, picking and offscreen rendering.
//!
//! This crate draws into a texture it is given, or offscreen, and knows
//! nothing about windows or egui. The drawing code is handed meshes, where
//! they stand, and colours. One module, [`SceneBuilder`]'s, knows the
//! document: it is the single place where a project becomes a [`Scene`], so
//! the app and `kerf-cli shot` show a project the same way.
//!
//! This crate does not know joints either. A part's finished shape, with its
//! joints cut, is worked out by whoever calls and handed over in [`Shapes`];
//! [`SceneBuilder::build_with_shapes`] draws each part with the mesh it was
//! handed, and a part that was handed none as the box of its three sizes. A
//! part whose shape could not be worked out is named there too, and is
//! drawn with the trouble mark, so that its blank is not taken for the part
//! as it will be cut.
//!
//! What is drawn is a [`Scene`]: a list of [`Item`]s, each a mesh from
//! `kerf-geom` with a placement, a colour, a [`Look`] (solid or ghost) and a
//! [`Mark`] (hovered, selected or neither), and an optional [`Ground`] grid.
//! Solid items get dark lines along their edges, so that two faces of one
//! shade, or two parts of one wood, are told apart. An item that is
//! [troubled](Item::troubled) has slanting stripes across its faces, like a
//! caution tape: a pattern, since colour is never the only signal.
//!
//! There are two ways to draw, and they run the same drawing code:
//!
//! - [`SceneRenderer`] draws on a device that the caller owns. The scene is
//!   handed over with [`SceneRenderer::set_scene`], which sends each mesh to
//!   the adapter once; after that [`SceneRenderer::draw`] draws it from any
//!   [`Camera`] into a texture. The app uses it on the device it shares with
//!   egui.
//! - [`render_scene_offscreen`] finds an adapter itself, draws with no
//!   window and returns the pixels. Its signature names no GPU type, so
//!   `kerf-cli` can call it and write the PNG.
//!
//! [`render_offscreen`] and [`SceneRenderer::set_mesh`] are the plain way
//! in: one mesh in one colour, with no edge lines and no grid. That picture
//! is held against a reference image and does not change.
//!
//! A [`Camera`] is plain numbers: a target, a distance, two angles and a
//! field of view. [`Camera::home`] gives the usual view of a box, and
//! [`Camera::panned`] and [`Camera::zoomed`] move it as the pointer asks.
//! The light is fixed to the camera, and the nearest and farthest depths are
//! worked out here, so there is nothing else for a caller to set.
//!
//! Finding what is under the pointer needs no adapter. [`Camera::ray`] gives
//! the line of sight through a pixel as a [`Ray`], [`Scene::pick`] follows
//! it to the nearest item and reports a [`Hit`], and [`Ray::meets_plane`]
//! follows it to the ground or to a face. [`Camera::project`] goes the other
//! way, from a point of the world to its pixel.
//!
//! A mesh arrives in floating-point millimetres from `kerf-geom`. Nothing
//! here stores a length.

mod adapter;
mod camera;
mod drawable;
mod edges;
mod error;
mod ground;
mod light;
mod lines;
mod offscreen;
mod pick;
mod project;
mod renderer;
mod scene;
mod style;
#[cfg(test)]
mod test_shapes;

pub use adapter::{AdapterReport, Backend, DeviceType};
pub use camera::Camera;
pub use error::RenderError;
pub use offscreen::{Image, ImageSize, Rendered, render_offscreen, render_scene_offscreen};
pub use pick::{Corner, Hit, Ray};
pub use project::{AccessoryShape, NoShape, SceneBuilder, Shapes, Showing};
pub use renderer::{SceneRenderer, TARGET_FORMAT};
pub use scene::{Ground, Item, Look, Mark, Scene};
pub use style::{JOINT_PICTURE_SIZE, JOINT_SHADES, accessory_colour};
