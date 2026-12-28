// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `joint-shot` as a user runs it: a picture of a joint's own made-up case,
//! together or pulled apart, and a one-line refusal for what is not there.

// The helpers below are not `#[test]` functions, so clippy.toml's exemption
// for tests does not reach them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A folder of one test's own, removed when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("kerf-cli-joint-shot-{}-{test}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn kerf_cli(arguments: &[&str], out: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kerf-cli"))
        .arg("joint-shot")
        .args(&arguments[..1])
        .arg(out)
        .args(&arguments[1..])
        .output()
        .unwrap()
}

/// The picture's pixels, checked to be 1280 x 720 RGBA.
fn picture(file: &Path) -> Vec<u8> {
    let decoder = png::Decoder::new(std::io::BufReader::new(fs::File::open(file).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((frame.width, frame.height), (1280, 720));
    assert_eq!(frame.color_type, png::ColorType::Rgba);
    pixels.truncate(frame.buffer_size());
    pixels
}

/// How many pixels are near a shade, lit or in shadow: the same order of
/// channels (red over green over blue) and red within the band the
/// lighting gives that shade. The pale wood is (222, 186, 132) at full
/// light and the dark (150, 104, 66); lit faces in the home view land
/// between about 0.6 and 1.0 of that, so a red of 170 or more is the pale
/// wood and 80 to 160 with blue under 90 is the dark.
fn shades(pixels: &[u8]) -> (usize, usize) {
    let mut pale = 0;
    let mut dark = 0;
    for pixel in pixels.as_chunks::<4>().0 {
        let [r, g, b, _] = *pixel;
        if !(r > g && g > b) {
            continue;
        }
        if r >= 170 && b >= 90 {
            pale += 1;
        } else if (80..=160).contains(&r) && b < 90 {
            dark += 1;
        }
    }
    (pale, dark)
}

/// The mortise and tenon's first case, together and pulled apart: both
/// pictures show both woods, in many pixels each, and the two pictures
/// differ, because pulled apart the rail stands off the post.
#[test]
fn a_joint_is_drawn_together_and_apart() {
    let scratch = Scratch::new("drawn");
    let together = scratch.0.join("together.png");
    let apart = scratch.0.join("apart.png");

    let output = kerf_cli(&["mortise-and-tenon"], &together);
    let said = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{said}");
    assert!(said.contains("case 1 of "), "{said}");
    assert!(said.contains("together"), "{said}");

    let output = kerf_cli(&["mortise-and-tenon", "--apart", "2 in"], &apart);
    let said = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{said}");
    assert!(said.contains("pulled apart 2\""), "{said}");

    let (one, other) = (picture(&together), picture(&apart));
    for (name, pixels) in [("together", &one), ("apart", &other)] {
        let (pale, dark) = shades(pixels);
        assert!(pale > 5_000, "{name}: {pale} pixels of the pale wood");
        assert!(dark > 5_000, "{name}: {dark} pixels of the dark wood");
    }
    assert_ne!(one, other, "pulled apart looks the same as together");
}

/// A kind or a case that is not there is refused in one line with status
/// 1, and writes no picture. A distance less than nothing is a command line
/// that cannot be understood, status 2: Kerf's lengths have no minus sign.
#[test]
fn what_is_not_there_is_refused_in_one_line() {
    let scratch = Scratch::new("refused");
    let out = scratch.0.join("out.png");
    for (arguments, status, says) in [
        (
            vec!["no-such-joint"],
            1,
            "there is no joint \"no-such-joint\"; the joints are: butt",
        ),
        (vec!["butt", "--case", "99"], 1, "has cases 1 to "),
        (vec!["butt", "--case", "0"], 1, "there is no case 0"),
        (vec!["butt", "--apart", "-1 in"], 2, "is not a number"),
        // 9,223,372,036,854 mm is 9,223,372,036,854,000,000 nm, 775,807 nm
        // short of the most Kerf holds, 2^63 - 1 nm. A tenon's travel is far
        // more than 0.78 mm, so the rail cannot be pulled that far.
        (
            vec!["mortise-and-tenon", "--apart", "9223372036854 mm"],
            1,
            "--apart is too far: the parts would be pulled further than Kerf can hold",
        ),
    ] {
        let output = kerf_cli(&arguments, &out);
        let complained = String::from_utf8(output.stderr).unwrap();
        assert_eq!(
            output.status.code(),
            Some(status),
            "{arguments:?}: {complained}"
        );
        assert!(output.stdout.is_empty(), "{arguments:?}");
        assert_eq!(complained.trim_end().lines().count(), 1, "{complained}");
        assert!(complained.contains(says), "{arguments:?}: {complained}");
        assert!(!out.exists(), "{arguments:?} wrote a picture");
    }
}
