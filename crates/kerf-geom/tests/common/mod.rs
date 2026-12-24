// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the kernel tests share: the second kernel, and the watchdog every
//! kernel call runs under.
//!
//! `boolmesh` is a test-only dependency (`docs/adr/0003-boolean-kernel.md`),
//! so its adapter lives here and not in the crate.

// Each file in `tests/` is its own crate and uses its own part of this
// module, so the rest looks unused to the compiler.
#![allow(dead_code)]

pub mod boolmesh;
pub mod watchdog;

use std::time::Duration;

use kerf_geom::{Kernel, KernelError, ManifoldKernel, Mesh, SolidMm};

use self::boolmesh::BoolmeshKernel;
use self::watchdog::Watchdog;

/// The plan's definition of a hang: "no result from one operation in 10
/// seconds".
pub const HANG_AFTER: Duration = Duration::from_secs(10);

/// The two kernels, the one Kerf ships first.
pub fn kernels() -> [Box<dyn Kernel>; 2] {
    [Box::new(ManifoldKernel), Box::new(BoolmeshKernel)]
}

/// Evaluates `solid` with `kernel` under `watchdog`. `what` names the case,
/// for the message if the call never comes back.
pub fn evaluate_watched(
    watchdog: &mut Watchdog,
    kernel: &dyn Kernel,
    what: &str,
    solid: &SolidMm,
) -> Result<Mesh, KernelError> {
    watchdog.watch(&format!("{} on {what}", kernel.name()), || {
        kernel.evaluate(solid)
    })
}

/// The rows of the rotation by `degrees` about `axis`, which may have any
/// length but zero.
///
/// By Rodrigues' formula: `R = cos(t) I + sin(t) K + (1 - cos(t)) u u^T`,
/// with `u` the axis at length one and `K` the matrix that takes a vector
/// `v` to `u x v`.
pub fn rotation_about(axis: [f64; 3], degrees: f64) -> [[f64; 3]; 3] {
    let length = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    let u = axis.map(|part| part / length);
    let (sin, cos) = degrees.to_radians().sin_cos();
    let k = [[0.0, -u[2], u[1]], [u[2], 0.0, -u[0]], [-u[1], u[0], 0.0]];
    let mut rotation = [[0.0; 3]; 3];
    for row in 0..3 {
        for column in 0..3 {
            let identity = if row == column { 1.0 } else { 0.0 };
            rotation[row][column] =
                cos * identity + sin * k[row][column] + (1.0 - cos) * u[row] * u[column];
        }
    }
    rotation
}
