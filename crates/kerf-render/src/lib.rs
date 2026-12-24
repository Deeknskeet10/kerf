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
//! - [`SceneRenderer::draw`] draws a [`Scene`] into a texture on a device
//!   that the caller owns. The app uses it on the device it shares with egui.
//! - [`render_offscreen`] finds an adapter itself, draws with no window and
//!   returns the pixels. Its signature names no GPU type, so `kerf-cli` can
//!   call it and write the PNG.
//!
//! A mesh arrives in floating-point millimetres from `kerf-geom`. Nothing
//! here stores a length.

mod adapter;
mod error;
mod offscreen;
mod renderer;
mod scene;
#[cfg(test)]
mod test_shapes;

pub use adapter::{AdapterReport, Backend, DeviceType};
pub use error::RenderError;
pub use offscreen::{Image, ImageSize, Rendered, render_offscreen};
pub use renderer::{SceneRenderer, TARGET_FORMAT};
pub use scene::Scene;
