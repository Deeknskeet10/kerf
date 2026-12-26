// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The wgpu viewport, picking and offscreen rendering.
//!
//! This crate draws into a texture it is given, or offscreen, and knows
//! nothing about windows or egui.
//!
//! There are two ways in, and they run the same drawing code:
//!
//! - [`SceneRenderer`] draws on a device that the caller owns. The mesh is
//!   handed over once with [`SceneRenderer::set_mesh`]; after that
//!   [`SceneRenderer::draw`] draws it from any [`Camera`] into a texture. The
//!   app uses it on the device it shares with egui.
//! - [`render_offscreen`] finds an adapter itself, draws with no window and
//!   returns the pixels. Its signature names no GPU type, so `kerf-cli` can
//!   call it and write the PNG.
//!
//! A [`Camera`] is plain numbers: a target, a distance, two angles and a
//! field of view. [`Camera::home`] gives the usual view of a box. The light
//! is fixed to the camera, and the nearest and farthest depths are worked
//! out here, so there is nothing else for a caller to set.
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
mod renderer;
mod scene;
mod style;
#[cfg(test)]
mod test_shapes;

pub use adapter::{AdapterReport, Backend, DeviceType};
pub use camera::Camera;
pub use error::RenderError;
pub use offscreen::{Image, ImageSize, Rendered, render_offscreen};
pub use pick::{Hit, Ray};
pub use renderer::{SceneRenderer, TARGET_FORMAT};
pub use scene::{Ground, Item, Look, Mark, Scene};
