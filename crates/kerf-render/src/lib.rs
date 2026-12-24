// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The wgpu viewport, picking and offscreen rendering.
//!
//! This crate draws into a texture it is given, or offscreen, and knows
//! nothing about windows or egui.
