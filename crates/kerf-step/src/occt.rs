// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The bridge to the C++ shim over OpenCASCADE. Built only with the `step`
//! feature.
//!
//! Two rules keep a failure inside OpenCASCADE from ending the process:
//!
//! - **Every bridge function returns a `Result`.** `cxx` then wraps the call
//!   in a C++ `try`, and what is thrown comes back as an error. An exception
//!   through a function declared without `Result` ends the process.
//! - **The `try` catches everything**, through the handler in `cpp/shim.h`.
//!   `cxx`'s own handler catches `std::exception` only, and OpenCASCADE 7.9
//!   throws `Standard_Failure`, which is not one.
//!
//! A crash inside C++ that is not an exception cannot be caught at all. That
//! is why the callers check their input first, and why export runs in
//! `kerf-cli` and not in the app.

use std::sync::{Mutex, PoisonError};

use crate::{BoxMm, StepError};

// The one place in Kerf where `unsafe` code is allowed, and only inside this
// module. The `cxx::bridge` macro writes the `unsafe` calls into C++ itself,
// from the declarations below, and checks at compile time that both sides
// agree on every type. No `unsafe` is written by hand here.
//
// `allow` and not the workspace's usual `expect`: cxx 1.0.206 refuses
// `expect` on a bridge module as an unsupported attribute.
#[allow(
    unsafe_code,
    reason = "the cxx::bridge macro expands to an `unsafe extern` block and `unsafe` calls"
)]
#[cxx::bridge(namespace = "kerf_step")]
mod ffi {
    /// An axis-aligned box in millimetres, between two opposite corners.
    struct BoxMm {
        min: [f64; 3],
        max: [f64; 3],
    }

    unsafe extern "C++" {
        include!("kerf-step/cpp/shim.h");

        /// Cuts `cut` out of `stock`, writes the one solid that is left to
        /// `path`, and returns its volume in cubic millimetres.
        fn write_box_cut_step(stock: &BoxMm, cut: &BoxMm, path: &str) -> Result<f64>;
    }
}

impl From<BoxMm> for ffi::BoxMm {
    fn from(value: BoxMm) -> Self {
        Self {
            min: value.min,
            max: value.max,
        }
    }
}

/// OpenCASCADE's STEP writer keeps its settings in variables shared by the
/// whole process, so only one thread may be inside the shim at a time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Calls the shim with exactly what it is given.
///
/// Nothing is checked here: [`crate::write_box_with_cut`] does that first.
/// The tests below call this directly, to see what happens when bad input
/// does reach OpenCASCADE.
pub fn write_box_cut(path: &str, stock: BoxMm, cut: BoxMm) -> Result<f64, StepError> {
    // The lock guards no data of ours, so a panic in another thread that
    // held it leaves nothing half-changed.
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    ffi::write_box_cut_step(&stock.into(), &cut.into(), path)
        .map_err(|exception| StepError::OpenCascade(exception.what().to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 40 x 60 x 100 mm.
    const STOCK: BoxMm = BoxMm {
        min: [10.0, 20.0, 30.0],
        max: [50.0, 80.0, 130.0],
    };

    /// A path in the system's temporary folder. Nothing in these tests gets
    /// as far as writing to it, except where the test says so.
    fn unused_path(name: &str) -> String {
        std::env::temp_dir()
            .join(format!("kerf-step-{}-{name}.step", std::process::id()))
            .to_str()
            .unwrap()
            .to_owned()
    }

    fn message(result: Result<f64, StepError>) -> String {
        match result {
            Err(StepError::OpenCascade(message)) => message,
            other => panic!("expected an error from OpenCASCADE, got {other:?}"),
        }
    }

    /// The failure this design exists to rule out. A box with no thickness
    /// makes OpenCASCADE throw `Standard_DomainError`, which is not a
    /// `std::exception`. If the handler in `cpp/shim.h` were not in use, this
    /// test would not fail: the whole test program would be ended by
    /// `std::terminate`.
    #[test]
    fn an_opencascade_exception_becomes_an_error() {
        let flat = BoxMm {
            min: [0.0, 0.0, 0.0],
            max: [40.0, 60.0, 0.0],
        };
        let path = unused_path("flat-stock");

        let text = message(write_box_cut(&path, flat, STOCK));
        assert!(
            text.contains("Standard_DomainError"),
            "the error does not name the exception: {text}"
        );
        // The same for the second argument, and the process is still alive
        // to make the call.
        let text = message(write_box_cut(&path, STOCK, flat));
        assert!(text.contains("Standard_DomainError"), "{text}");
        assert!(!std::path::Path::new(&path).exists());
    }

    /// A `std::exception` thrown by the shim itself takes the same road. The
    /// cutter covers the stock with 1 mm to spare on every side, so nothing
    /// is left.
    #[test]
    fn a_cut_that_removes_everything_is_an_error() {
        let all = BoxMm {
            min: [9.0, 19.0, 29.0],
            max: [51.0, 81.0, 131.0],
        };
        let path = unused_path("nothing-left");

        assert_eq!(
            message(write_box_cut(&path, STOCK, all)),
            "the cut left 0 solids, and exactly 1 is needed"
        );
        assert!(!std::path::Path::new(&path).exists());
    }

    /// A slab 10 mm thick right through the middle of the 100 mm length
    /// leaves two pieces.
    #[test]
    fn a_cut_that_splits_the_stock_is_an_error() {
        let slab = BoxMm {
            min: [0.0, 10.0, 75.0],
            max: [60.0, 90.0, 85.0],
        };
        let path = unused_path("two-pieces");

        assert_eq!(
            message(write_box_cut(&path, STOCK, slab)),
            "the cut left 2 solids, and exactly 1 is needed"
        );
        assert!(!std::path::Path::new(&path).exists());
    }

    /// The writer reports a file it cannot open through its return value,
    /// and the shim turns that into an exception too.
    #[test]
    fn a_folder_that_does_not_exist_is_an_error() {
        let missing =
            std::env::temp_dir().join(format!("kerf-step-{}-no-such-folder", std::process::id()));
        assert!(!missing.exists());
        let path = missing.join("probe.step");
        let pocket = BoxMm {
            min: [20.0, 35.0, 90.0],
            max: [40.0, 65.0, 140.0],
        };

        let text = message(write_box_cut(path.to_str().unwrap(), STOCK, pocket));
        assert!(
            text.starts_with("OpenCASCADE could not write the file "),
            "{text}"
        );
        assert!(!missing.exists());
    }
}
