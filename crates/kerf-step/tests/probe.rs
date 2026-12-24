// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Milestone 0, probe (b): the bridge to OpenCASCADE writes a box with a box
//! cut out of it (`docs/milestone-0-plan.md`, section 4).
//!
//! These tests need OpenCASCADE, so they are compiled only with the `step`
//! feature. They run inside the Nix sandbox as part of the flake's `test`
//! check, which is what shows that the bridge builds and writes there.
//!
//! The file is then read back by FreeCAD, outside this test, with
//! `tests/verify_step.py`. Set `KERF_STEP_KEEP_DIR` to a folder and the test
//! leaves `probe.step` there, with `probe.expect.json` holding the numbers
//! below for that script:
//!
//! ```text
//! KERF_STEP_KEEP_DIR=/some/folder cargo test -p kerf-step --features step --test probe
//! env -i PATH="$PATH" HOME=/some/writable/folder PYTHONDONTWRITEBYTECODE=1 \
//!     freecadcmd "$PWD/crates/kerf-step/tests/verify_step.py" \
//!     --pass /some/folder/probe.step /some/folder/probe.expect.json </dev/null
//! ```

#![cfg(feature = "step")]
// The helpers below are not `#[test]` functions, so clippy.toml's exemption
// for tests does not reach them.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};

use kerf_geom::MAX_COORDINATE_MM;
use kerf_step::{BoxMm, StepError, write_box_with_cut};

// ---------------------------------------------------------------------------
// The test piece, with its arithmetic. Worked out by hand before the code
// first ran. Plain round numbers, not a lumber size.
//
// Stock: a box from (10, 20, 30) to (50, 80, 130) mm. It is off the origin
// and its three sizes differ, so a shifted or turned result shows in the
// bounding box.
//
//   size    50 - 10 = 40,  80 - 20 = 60,  130 - 30 = 100
//   volume  40 x 60 x 100 = 240,000 mm3
//
// Cut: a box from (20, 35, 90) to (40, 65, 140) mm. It lies inside the stock
// in X (20..40 within 10..50) and in Y (35..65 within 20..80), and reaches
// 10 mm past the top of the stock in Z (140 against 130). So it makes a
// pocket that is open at the top and closed everywhere else.
//
//   size of the cutter         20 x 30 x 50
//   part of it inside the stock, Z from 90 to 130:
//                              20 x 30 x 40 = 24,000 mm3
//
// What is left:
//
//   volume        240,000 - 24,000 = 216,000 mm3
//   bounding box  the stock's, since a pocket removes no outer corner:
//                 (10, 20, 30) to (50, 80, 130)
//   faces         6 of the stock (the top now has a hole in it)
//                 + 4 walls of the pocket + 1 floor = 11, all flat
//
// The wrong answers are far away: no cut at all gives 240,000, and the whole
// cutter removed gives 240,000 - 30,000 = 210,000. Both are more than 2 %
// off, against a tolerance of one part in a million.
// ---------------------------------------------------------------------------

const STOCK: BoxMm = BoxMm {
    min: [10.0, 20.0, 30.0],
    max: [50.0, 80.0, 130.0],
};
const CUT: BoxMm = BoxMm {
    min: [20.0, 35.0, 90.0],
    max: [40.0, 65.0, 140.0],
};
const VOLUME_MM3: f64 = 216_000.0;
const BOUNDING_BOX_MM: [f64; 6] = [10.0, 20.0, 30.0, 50.0, 80.0, 130.0];
const FACES: usize = 11;

/// The plan's tolerances for the FreeCAD check: volume within one part in a
/// million, bounding box within a thousandth of a millimetre.
const RELATIVE_TOLERANCE: f64 = 1e-6;
const BOUNDING_BOX_TOLERANCE_MM: f64 = 0.001;

/// A folder of this test's own in the system's temporary folder, removed
/// again when the test ends, whether it passed or not.
struct TemporaryFolder(PathBuf);

impl TemporaryFolder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("kerf-step-{}-{name}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TemporaryFolder {
    fn drop(&mut self) {
        // Nothing useful can be done if the clean-up itself fails.
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// How many times `word` opens a record in a STEP file, such as
/// `#12 = ADVANCED_FACE(...)`.
fn records(text: &str, word: &str) -> usize {
    text.matches(&format!("{word}(")).count()
}

/// What `tests/verify_step.py` must find in the file. Written from the
/// constants above, so the FreeCAD check uses the same hand arithmetic.
fn expectations() -> String {
    let [x0, y0, z0, x1, y1, z1] = BOUNDING_BOX_MM;
    format!(
        "{{\n  \
           \"rel_tol\": {RELATIVE_TOLERANCE:e},\n  \
           \"abs_tol_mm\": {BOUNDING_BOX_TOLERANCE_MM},\n  \
           \"solids\": [\n    \
             {{\n      \
               \"volume_mm3\": {VOLUME_MM3:?},\n      \
               \"bbox_mm\": [{x0:?}, {y0:?}, {z0:?}, {x1:?}, {y1:?}, {z1:?}],\n      \
               \"faces\": {FACES},\n      \
               \"all_flat\": true\n    \
             }}\n  \
           ]\n\
         }}\n"
    )
}

#[test]
fn the_probe_writes_one_solid_with_the_hand_calculated_volume() {
    let folder = TemporaryFolder::new("probe");
    let path = folder.0.join("probe.step");

    let volume = write_box_with_cut(&path, STOCK, CUT).unwrap();

    // OpenCASCADE's own measure of the solid it wrote.
    assert!(
        (volume - VOLUME_MM3).abs() <= RELATIVE_TOLERANCE * VOLUME_MM3,
        "OpenCASCADE measures {volume} mm3, and the hand value is {VOLUME_MM3} mm3"
    );

    // The file is there and is not empty.
    let size = fs::metadata(&path).unwrap().len();
    assert!(size > 0, "{} is empty", path.display());

    // It is a complete STEP file holding one closed solid with 11 faces.
    // Whether that solid is valid, and its volume and position as another
    // program reads them, is FreeCAD's part of the check.
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("ISO-10303-21;"), "not a STEP file");
    assert!(text.trim_end().ends_with("END-ISO-10303-21;"), "cut short");
    assert_eq!(records(&text, "MANIFOLD_SOLID_BREP"), 1);
    assert_eq!(records(&text, "CLOSED_SHELL"), 1);
    assert_eq!(records(&text, "ADVANCED_FACE"), FACES);

    if let Some(keep) = std::env::var_os("KERF_STEP_KEEP_DIR") {
        let keep = Path::new(&keep);
        fs::create_dir_all(keep).unwrap();
        fs::copy(&path, keep.join("probe.step")).unwrap();
        fs::write(keep.join("probe.expect.json"), expectations()).unwrap();
    }
}

/// Bad input is refused on the Rust side, with a reason, and never reaches
/// OpenCASCADE. No file is written.
#[test]
fn a_box_that_is_not_a_box_is_refused_before_opencascade() {
    let folder = TemporaryFolder::new("refused");
    let path = folder.0.join("refused.step");
    let refused = |stock: BoxMm, cut: BoxMm| match write_box_with_cut(&path, stock, cut) {
        Err(StepError::InvalidInput(reason)) => reason,
        other => panic!("expected the input to be refused, got {other:?}"),
    };

    // No thickness: Z runs from 30 to 30.
    let flat = BoxMm {
        max: [50.0, 80.0, 30.0],
        ..STOCK
    };
    assert_eq!(
        refused(flat, CUT),
        "the stock needs a size above zero along Z, and runs from 30 mm to 30 mm"
    );

    // Corners the wrong way round along X.
    let inside_out = BoxMm {
        min: [40.0, 35.0, 90.0],
        max: [20.0, 65.0, 140.0],
    };
    assert_eq!(
        refused(STOCK, inside_out),
        "the cut needs a size above zero along X, and runs from 40 mm to 20 mm"
    );

    // Not a number, and not finite.
    let not_a_number = BoxMm {
        min: [10.0, f64::NAN, 30.0],
        ..STOCK
    };
    assert_eq!(
        refused(not_a_number, CUT),
        "the stock has a coordinate along Y that is not a finite number"
    );
    let endless = BoxMm {
        max: [40.0, 65.0, f64::INFINITY],
        ..CUT
    };
    assert_eq!(
        refused(STOCK, endless),
        "the cut has a coordinate along Z that is not a finite number"
    );

    assert!(!path.exists());
}

/// A finite number is not yet a safe one. OpenCASCADE 7.9.3 was given a box
/// from `f64::MIN` to `f64::MAX`, whose corners are finite and whose size
/// overflows, and had not returned after five minutes. It threw nothing, so
/// no handler could turn that into an error. The check therefore stops at
/// the reach of `kerf-geom`'s solids, `kerf_geom::MAX_COORDINATE_MM`. The
/// limit is read from that constant here, as it is in the library, and is
/// written as a number in neither.
///
/// Expected of every box here: `StepError::InvalidInput` that names the
/// box, the limit and the axis, and no file.
#[test]
fn a_box_beyond_the_reach_of_kerfs_solids_is_refused() {
    let folder = TemporaryFolder::new("beyond");
    let path = folder.0.join("beyond.step");

    // The case that hung.
    let everything = BoxMm {
        min: [f64::MIN; 3],
        max: [f64::MAX; 3],
    };
    // Just beyond: the very next float after the limit, along one axis
    // only, with every other corner well inside. Once on the far side of
    // the origin and once on the near side.
    let one_step_too_far = BoxMm {
        min: [0.0, 0.0, 0.0],
        max: [40.0, MAX_COORDINATE_MM.next_up(), 100.0],
    };
    let one_step_too_far_back = BoxMm {
        min: [0.0, 0.0, -MAX_COORDINATE_MM.next_up()],
        max: [40.0, 60.0, 100.0],
    };
    assert!(one_step_too_far.max[1] > MAX_COORDINATE_MM);
    assert!(one_step_too_far_back.min[2] < -MAX_COORDINATE_MM);

    for (stock, cut, name, axis) in [
        (everything, CUT, "the stock", "X"),
        (STOCK, everything, "the cut", "X"),
        (one_step_too_far, CUT, "the stock", "Y"),
        (STOCK, one_step_too_far, "the cut", "Y"),
        (one_step_too_far_back, CUT, "the stock", "Z"),
    ] {
        assert_eq!(
            write_box_with_cut(&path, stock, cut),
            Err(StepError::InvalidInput(format!(
                "{name} lies more than {MAX_COORDINATE_MM} mm from the origin along {axis}, \
                 which is further than a solid in Kerf can reach"
            )))
        );
        assert!(!path.exists());
    }
}

/// The limit itself is allowed, so a box whose far corner lies exactly on it
/// is just inside the reach.
///
/// The stock is 40 x 60 x 100 mm with its far corner at the limit on all
/// three axes. The cut is a pocket 10 x 10 mm that starts 50 mm below the
/// top and ends flush with it, because anything past the top would be
/// beyond the reach:
///
///   40 x 60 x 100 - 10 x 10 x 50 = 240,000 - 5,000 = 235,000 mm3
///
/// Expected: a file is written, and OpenCASCADE's own measure of the solid
/// is 235,000 mm3 within one part in a million.
///
/// This shows that the check lets a box at the limit through and that this
/// one shape comes out with the hand volume. It is one shape. It is not a
/// measure of how accurate OpenCASCADE is at that distance: the bound is
/// there to rule out the hang and the overflow, and nothing more.
#[test]
fn a_box_just_inside_the_reach_of_kerfs_solids_is_written() {
    let folder = TemporaryFolder::new("inside");
    let path = folder.0.join("inside.step");
    let limit = MAX_COORDINATE_MM;

    let far_stock = BoxMm {
        min: [limit - 40.0, limit - 60.0, limit - 100.0],
        max: [limit, limit, limit],
    };
    let far_cut = BoxMm {
        min: [limit - 30.0, limit - 40.0, limit - 50.0],
        max: [limit - 20.0, limit - 30.0, limit],
    };
    // The hand arithmetic needs the sizes to be exactly what they are
    // called. They are: floats this far out are 2^-32 mm apart, and a whole
    // millimetre is a whole number of those steps, so no subtraction above
    // rounds.
    let sizes = |shape: BoxMm| [0, 1, 2].map(|axis| shape.max[axis] - shape.min[axis]);
    assert_eq!(sizes(far_stock), [40.0, 60.0, 100.0]);
    assert_eq!(sizes(far_cut), [10.0, 10.0, 50.0]);

    let volume = write_box_with_cut(&path, far_stock, far_cut).unwrap();

    assert!(
        (volume - 235_000.0).abs() <= RELATIVE_TOLERANCE * 235_000.0,
        "OpenCASCADE measures {volume} mm3 at the limit, and the hand value is 235000 mm3"
    );
    assert!(path.exists());
}

/// The expectations handed to FreeCAD are the constants above, digit for
/// digit.
#[test]
fn the_expectations_for_freecad_hold_the_hand_values() {
    assert_eq!(
        expectations(),
        "{\n  \
           \"rel_tol\": 1e-6,\n  \
           \"abs_tol_mm\": 0.001,\n  \
           \"solids\": [\n    \
             {\n      \
               \"volume_mm3\": 216000.0,\n      \
               \"bbox_mm\": [10.0, 20.0, 30.0, 50.0, 80.0, 130.0],\n      \
               \"faces\": 11,\n      \
               \"all_flat\": true\n    \
             }\n  \
           ]\n\
         }\n"
    );
}
