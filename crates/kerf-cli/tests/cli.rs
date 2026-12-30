// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The program as a user runs it: its exit status, what it prints, and the
//! files it writes.
//!
//! `src/main.rs` documents the exit status: 0 for done, 1 for a command that
//! failed, 2 for a command line that could not be understood. A failure is
//! one line on standard error, nothing on standard output, and no file. The
//! one failure that does print on standard output is `validate --strict` on
//! a project with warnings, which gives its report first.
//!
//! The projects these tests make are cut from stock that is made up for
//! them, as in `kerf-core`'s and `kerf-io`'s own tests: round metric sizes
//! that no catalogue lists. The one project with real stock is the sample
//! workbench, which `tests/workbench.rs` builds from the catalogue.

// The helpers below are not `#[test]` functions, so clippy.toml's exemption
// for tests does not reach them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use kerf_core::{
    Angle, Axis, Category, Colour, Dimension, Document, Grain, Length, Part, PartId, Placement,
    Point3, Side, Sizing, Species, SpeciesId, SpeciesKind, Stock, StockId, Units,
};

/// 25 December 2026, 00:00:00 UTC, in seconds since 1970.
///
/// From 1970 to 2026 is 56 years, 14 of them leap years (1972 to 2024):
/// 56 x 365 + 14 = 20,454 days. January to November of 2026 add 334 days
/// and the first 24 days of December 24 more: 20,812 days. 20,812 x 86,400
/// = 1,798,156,800.
const EPOCH: &str = "1798156800";

/// A folder of one test's own, removed when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("kerf-cli-test-{}-{test}", std::process::id()));
        // Left over from a run that was killed.
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// The names of everything in the folder.
    fn holds(&self) -> Vec<OsString> {
        let mut names: Vec<_> = fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// One argument: text or a path.
fn word(argument: impl Into<OsString>) -> OsString {
    argument.into()
}

/// Runs the program with the time fixed.
fn kerf_cli(arguments: &[OsString]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kerf-cli"))
        .args(arguments)
        .env("SOURCE_DATE_EPOCH", EPOCH)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// Holds a run against what `src/main.rs` promises for a failure, and
/// returns the one line it printed.
fn failed_with(case: &str, output: &Output, status: i32, says: &str) -> String {
    let (printed, complained) = (text(&output.stdout), text(&output.stderr));
    assert_eq!(
        output.status.code(),
        Some(status),
        "{case}: exit status; it said: {complained}"
    );
    assert_eq!(
        printed, "",
        "{case}: a failure prints nothing on standard output"
    );
    assert!(
        complained.ends_with('\n') && complained.trim_end().lines().count() == 1,
        "{case}: a failure is one line, and this is: {complained:?}"
    );
    assert!(
        complained.starts_with("kerf-cli: "),
        "{case}: the line says who is speaking: {complained:?}"
    );
    assert!(
        !complained.contains("panicked"),
        "{case}: the program panicked: {complained}"
    );
    assert!(
        complained.contains(says),
        "{case}: expected the line to hold {says:?}, and it is: {complained:?}"
    );
    complained
}

/// Holds a run against what `src/main.rs` promises for a command that did
/// its work, and returns what it printed.
fn done(case: &str, output: &Output) -> String {
    let (printed, complained) = (text(&output.stdout), text(&output.stderr));
    assert_eq!(
        output.status.code(),
        Some(0),
        "{case}: exit status; it said: {complained}"
    );
    assert_eq!(complained, "", "{case}: nothing on standard error");
    assert!(printed.ends_with('\n'), "{case}: {printed:?}");
    printed
}

fn mm(millimetres: i64) -> Length {
    Length::from_nm(millimetres * Length::NM_PER_MM)
}

/// A made-up wood, in a colour no part of the picture has but the parts:
/// more red than green and more green than blue.
fn pine() -> Species {
    Species {
        id: SpeciesId::new("pine"),
        name: "Pine".to_owned(),
        kind: SpeciesKind::Softwood,
        colour: Colour::new(200, 170, 120),
    }
}

/// A made-up plank: 90 mm wide and 30 mm thick, with no lengths listed.
fn plank() -> Stock {
    Stock {
        id: StockId::new("plank"),
        name: "plank".to_owned(),
        category: Category::Dimension,
        width: Dimension::Fixed(mm(90)),
        thickness: Dimension::Fixed(mm(30)),
        suggested_length: mm(600),
        lengths: Vec::new(),
        grain: Grain::AlongLength,
        species: Vec::new(),
        source: "made up for the tests".to_owned(),
        rough_thickness: None,
    }
}

/// A project in millimetres with one layer and no parts.
fn empty_project() -> Document {
    Document::empty(Units::Millimetres, pine(), "Frame").unwrap()
}

/// Adds a plank named `name`, 600 mm long, standing square with the middle
/// of its bottom end at `at` millimetres. So it fills X from 45 mm before
/// `at` to 45 mm past it, Y from 15 mm before to 15 mm past, and 600 mm up.
fn stand(document: &mut Document, name: &str, at: [i64; 3]) -> PartId {
    let id = document.next_part_id();
    let layer = document.layers()[0].id;
    let part = Part::of_stock(
        id,
        name,
        &plank(),
        SpeciesId::new("pine"),
        layer,
        Placement::at(Point3::new(mm(at[0]), mm(at[1]), mm(at[2]))),
    );
    let command = kerf_core::Command::place(document, part, &plank(), &pine());
    document.apply(command).unwrap();
    id
}

/// Saves `document` as a project file in `scratch` and returns its path.
fn saved(scratch: &Scratch, name: &str, document: &Document) -> PathBuf {
    let file = scratch.file(name);
    kerf_io::save(&file, document).unwrap();
    file
}

/// The sample workbench that is kept in the repository, in `samples` at its
/// root: this crate's folder is two below that.
fn workbench() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    root.join("samples").join("workbench.kerf")
}

/// A picture as the program wrote it: checked to be 1280 x 720 with four
/// bytes a pixel, and returned as those bytes, row after row from the top.
fn picture(file: &Path) -> Vec<u8> {
    let decoder = png::Decoder::new(std::io::BufReader::new(fs::File::open(file).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((frame.width, frame.height), (1280, 720));
    assert_eq!(frame.color_type, png::ColorType::Rgba);
    assert_eq!(frame.bit_depth, png::BitDepth::Eight);
    pixels.truncate(frame.buffer_size());
    pixels
}

/// The background of every picture, `docs/adr/0007-viewport-and-image-rule.md`:
/// sRGB (32, 36, 40). A graphics card may round a colour one step either
/// way, so a pixel is the background if it is within 2 in every channel,
/// the allowance the renderer's own tests use.
fn is_background(pixel: [u8; 4]) -> bool {
    pixel
        .iter()
        .zip([32_u8, 36, 40, 255])
        .all(|(found, expected)| found.abs_diff(expected) <= 2)
}

/// Whether a pixel shows the made-up pine, lit or in shade: more red than
/// green, more green than blue, and bright. The background and the grid's
/// lines, which are white laid thinly over it, have more blue than red, and
/// the lines along a part's edges are nearly black.
fn is_pine(pixel: [u8; 4]) -> bool {
    pixel[0] > pixel[1] && pixel[1] > pixel[2] && pixel[0] >= 100
}

fn count(pixels: &[u8], is: fn([u8; 4]) -> bool) -> usize {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| is(**pixel))
        .count()
}

/// What an export says and how it ends when this program was built without
/// STEP export, or `otherwise` when it was built with it.
fn step_says(otherwise: &'static str) -> &'static str {
    if cfg!(feature = "step") {
        otherwise
    } else {
        "STEP support was not built into this program"
    }
}

/// The plan's bad inputs (`docs/milestone-0-plan.md`, section 6B), and a few
/// more. Each must end with the documented status and one line, print no
/// "panicked", and write nothing.
#[test]
fn every_bad_input_is_refused_in_one_line_and_writes_nothing() {
    let scratch = Scratch::new("bad-inputs");
    let step = scratch.file("out.step");
    // A file is not a folder that can hold another file. This program is a
    // file that is certainly there.
    let inside_a_file = Path::new(env!("CARGO_BIN_EXE_kerf-cli")).join("out.png");
    // No system this program is built for allows a file name of 300
    // letters, so the picture is drawn and then cannot be written.
    let name_too_long = scratch.file(&format!("{}.png", "a".repeat(300)));

    let demo_step = |options: &[&str]| -> Vec<OsString> {
        let mut arguments = vec![word("demo-step"), word(&step)];
        arguments.extend(options.iter().map(word));
        arguments
    };

    let cases: Vec<(&str, Vec<OsString>, i32, &str)> = vec![
        (
            "picture: missing output folder",
            vec![word("shot"), word(scratch.file("no-such-folder/out.png"))],
            1,
            "does not exist",
        ),
        (
            "picture: the output is a folder",
            vec![word("shot"), word(&scratch.0)],
            1,
            "it is a folder",
        ),
        (
            "picture: the output folder is a file",
            vec![word("shot"), word(&inside_a_file)],
            1,
            "is not a folder",
        ),
        (
            "picture: unwritable path",
            vec![word("shot"), word(&name_too_long)],
            1,
            "cannot write",
        ),
        ("picture: no output named", vec![word("shot")], 2, "<OUT>"),
        ("no command", vec![], 2, "no command was given"),
        (
            "unknown subcommand",
            vec![word("frobnicate")],
            2,
            "frobnicate",
        ),
        (
            "unknown option",
            vec![word("shot"), word("--colour"), word(scratch.file("o.png"))],
            2,
            "--colour",
        ),
        (
            // With the picture's file forgotten, the one path given is the
            // place for a picture of the demo part. A project's name is
            // refused as that, whether or not the project is there.
            "picture: the one path is a project by its name",
            vec![word("shot"), word(scratch.file("bench.kerf"))],
            1,
            "its name says it is a Kerf project",
        ),
        (
            "picture: a third path",
            vec![
                word("shot"),
                word(scratch.file("bench.kerf")),
                word(scratch.file("out.png")),
                word(scratch.file("more.png")),
            ],
            2,
            "more.png",
        ),
        (
            "project picture: no such project",
            vec![
                word("shot"),
                word(scratch.file("no-such.kerf")),
                word(scratch.file("out.png")),
            ],
            1,
            "cannot open",
        ),
        (
            "project picture: missing output folder",
            vec![
                word("shot"),
                word(scratch.file("no-such.kerf")),
                word(scratch.file("no-such-folder/out.png")),
            ],
            1,
            "does not exist",
        ),
        (
            "project picture: the picture is named as a project",
            vec![
                word("shot"),
                word(scratch.file("no-such.kerf")),
                word(scratch.file("out.KERF")),
            ],
            1,
            "its name says it is a Kerf project",
        ),
        (
            "check: no project named",
            vec![word("validate")],
            2,
            "<PROJECT>",
        ),
        (
            "check: no such project",
            vec![word("validate"), word(scratch.file("no-such.kerf"))],
            1,
            "cannot open",
        ),
        (
            "check: the project is a folder",
            vec![word("validate"), word("--strict"), word(&scratch.0)],
            1,
            "cannot open",
        ),
        (
            "check: an unknown option",
            vec![
                word("validate"),
                word("--lenient"),
                word(scratch.file("no-such.kerf")),
            ],
            2,
            "--lenient",
        ),
        (
            "STEP: missing output folder",
            vec![
                word("demo-step"),
                word(scratch.file("no-such-folder/out.step")),
            ],
            1,
            "does not exist",
        ),
        (
            "STEP: missing folder for the expectations",
            vec![
                word("demo-step"),
                word(&step),
                word("--expect"),
                word(scratch.file("no-such-folder/expect.json")),
            ],
            1,
            "does not exist",
        ),
        (
            "STEP: a size of zero",
            demo_step(&["--length", "0 in"]),
            1,
            "a size above zero",
        ),
        (
            "STEP: a mortise of no length",
            demo_step(&["--mortise-length", "0 mm"]),
            1,
            "a size above zero",
        ),
        (
            "STEP: a negative size",
            demo_step(&["--length", "-3 in"]),
            2,
            "-3 in",
        ),
        (
            "STEP: a size that is not a length",
            demo_step(&["--mortise-width", "wide"]),
            2,
            "wide",
        ),
        (
            "STEP: a size with no unit",
            demo_step(&["--length", "24"]),
            2,
            "--length",
        ),
        (
            "STEP: a size too large to hold",
            demo_step(&["--length", "99999999999999 in"]),
            2,
            "too large",
        ),
        (
            // The mortise is as wide as the part, so it cuts it in two.
            "STEP: a cut that splits the part",
            demo_step(&["--mortise-width", "3 1/2 in"]),
            1,
            step_says("is in 2 pieces"),
        ),
        (
            // The mortise is as wide as the part and runs from the bottom
            // end to the tip of the tenon: 24 + 1 = 25 in.
            "STEP: a cut that removes everything",
            demo_step(&[
                "--mortise-from",
                "0 in",
                "--mortise-length",
                "25 in",
                "--mortise-width",
                "3 1/2 in",
            ]),
            1,
            step_says("nothing is left"),
        ),
    ];
    assert!(cases.len() >= 8, "the plan asks for eight bad inputs");

    for (case, arguments, status, says) in &cases {
        let output = kerf_cli(arguments);
        failed_with(case, &output, *status, says);
        assert_eq!(
            scratch.holds(),
            Vec::<OsString>::new(),
            "{case}: wrote a file"
        );
    }
}

/// A time that is not a time is refused before anything is written, with
/// the feature and without it.
#[test]
fn a_bad_source_date_epoch_is_refused() {
    let scratch = Scratch::new("bad-epoch");
    for epoch in ["yesterday", "-1", "253402300800", ""] {
        let output = Command::new(env!("CARGO_BIN_EXE_kerf-cli"))
            .arg("demo-step")
            .arg(scratch.file("out.step"))
            .env("SOURCE_DATE_EPOCH", epoch)
            .output()
            .unwrap();
        failed_with(epoch, &output, 1, "SOURCE_DATE_EPOCH");
        assert_eq!(
            scratch.holds(),
            Vec::<OsString>::new(),
            "{epoch}: wrote a file"
        );
    }
}

/// One path given for both files of an export is refused before any work
/// is done, however the path is written the second time.
#[test]
fn one_path_for_both_files_of_an_export_is_refused() {
    let scratch = Scratch::new("one-path-twice");
    let step = scratch.file("out.step");
    let the_same = scratch.0.join(".").join("out.step");

    for command in ["demo-step", "demo-legs"] {
        let output = kerf_cli(&[
            word(command),
            word(&step),
            word("--expect"),
            word(&the_same),
        ]);
        failed_with(command, &output, 1, "are the same file");
        assert!(scratch.holds().is_empty(), "{command}: wrote a file");
    }
}

/// A pipe that nobody reads: every write to it fails.
fn nobody_reads() -> std::io::PipeWriter {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    writer
}

/// When the program cannot say its one line it does not panic, and the exit
/// status is still one of the three that `src/main.rs` documents.
#[test]
fn output_that_cannot_be_written_is_not_a_panic() {
    // A command line that cannot be understood, and nowhere to say so.
    let output = Command::new(env!("CARGO_BIN_EXE_kerf-cli"))
        .arg("no-such-command")
        .stderr(nobody_reads())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(text(&output.stdout), "");

    // A picture that is drawn and written, and nowhere to say so: the one
    // failure that leaves its file, as `src/main.rs` says.
    let scratch = Scratch::new("nobody-reads");
    let picture = scratch.file("out.png");
    let output = Command::new(env!("CARGO_BIN_EXE_kerf-cli"))
        .arg("shot")
        .arg(&picture)
        .stdout(nobody_reads())
        .output()
        .unwrap();
    let complained = text(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{complained}");
    assert!(!complained.contains("panicked"), "{complained}");
    assert!(
        complained.starts_with("kerf-cli: the work is done, but standard output cannot be written")
            && complained.trim_end().lines().count() == 1,
        "{complained:?}"
    );
    assert_eq!(scratch.holds(), ["out.png"]);
}

/// A failed export leaves the file that was there as it was.
#[test]
fn a_failed_export_does_not_touch_the_file_it_was_to_replace() {
    let scratch = Scratch::new("keeps-the-old-file");
    let step = scratch.file("out.step");
    fs::write(&step, "the export before this one").unwrap();

    let output = kerf_cli(&[
        word("demo-step"),
        word(&step),
        word("--mortise-width"),
        word("3 1/2 in"),
    ]);
    failed_with("split", &output, 1, step_says("is in 2 pieces"));
    assert_eq!(
        fs::read_to_string(&step).unwrap(),
        "the export before this one"
    );
}

#[test]
fn help_and_version_are_answers_and_not_mistakes() {
    let help = kerf_cli(&[word("--help")]);
    assert_eq!(help.status.code(), Some(0));
    let shown = text(&help.stdout);
    for command in ["shot", "validate", "demo-step", "demo-legs"] {
        assert!(shown.contains(command), "{shown}");
    }
    assert_eq!(text(&help.stderr), "");

    // The picture's file comes last, and the project before it may be left
    // out. `validate` takes the project and may be made strict. The program's
    // own name is left out of what is looked for: on Windows it ends in .exe.
    let shot = done("shot --help", &kerf_cli(&[word("shot"), word("--help")]));
    // `--hide` and `--ghost` came with joints, and clap lists them as
    // `[OPTIONS]` before the arguments.
    assert!(shot.contains(" shot [OPTIONS] [PROJECT] <OUT>"), "{shot}");
    let validate = done(
        "validate --help",
        &kerf_cli(&[word("validate"), word("--help")]),
    );
    assert!(
        validate.contains(" validate [OPTIONS] <PROJECT>") && validate.contains("--strict"),
        "{validate}"
    );

    let version = kerf_cli(&[word("--version")]);
    assert_eq!(version.status.code(), Some(0));
    assert_eq!(
        text(&version.stdout).trim_end(),
        format!("kerf-cli {}", env!("CARGO_PKG_VERSION"))
    );
}

/// `shot` draws the demo part with no window and writes a PNG of the plan's
/// size, 1280 x 720, and says which adapter drew it.
///
/// The colours are `docs/adr/0007-viewport-and-image-rule.md`'s: the
/// background is sRGB (32, 36, 40), and the part is lighter than that in
/// every channel. In the home view the part stands in the middle of the
/// picture and the corners are empty.
#[test]
fn shot_writes_a_picture_of_the_part() {
    let scratch = Scratch::new("shot");
    let picture = scratch.file("out.png");

    let output = kerf_cli(&[word("shot"), word(&picture)]);
    let (printed, complained) = (text(&output.stdout), text(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "{complained}");
    assert_eq!(complained, "");
    assert_eq!(printed.trim_end().lines().count(), 1, "{printed}");
    assert!(printed.contains("1280 x 720, drawn by "), "{printed}");
    assert!(printed.contains("backend "), "{printed}");

    let decoder = png::Decoder::new(std::io::BufReader::new(fs::File::open(&picture).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((frame.width, frame.height), (1280, 720));
    assert_eq!(frame.color_type, png::ColorType::Rgba);
    assert_eq!(frame.bit_depth, png::BitDepth::Eight);

    let pixel = |x: usize, y: usize| -> [u8; 4] {
        let at = 4 * (y * 1280 + x);
        [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
    };
    // A graphics card may round a colour one step either way, so a pixel
    // is the background if it is within 2 in every channel, the allowance
    // the renderer's own tests use.
    let background = [32_u8, 36, 40, 255];
    let is_background = |found: [u8; 4]| {
        found
            .iter()
            .zip(background)
            .all(|(found, expected)| found.abs_diff(expected) <= 2)
    };
    for (x, y) in [(0, 0), (1279, 0), (0, 719), (1279, 719)] {
        assert!(is_background(pixel(x, y)), "corner ({x}, {y})");
    }
    let middle = pixel(640, 360);
    assert!(
        middle[0] > 100 && middle[1] > 100 && middle[2] > 80 && middle[3] == 255,
        "the middle of the picture is not the part: {middle:?}"
    );
    // The part is a narrow board on end: it fills some of the picture and
    // far from all of it.
    let of_the_part = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| !is_background(**pixel))
        .count();
    assert!(
        (20_000..200_000).contains(&of_the_part),
        "{of_the_part} of 921,600 pixels are not background"
    );
}

/// `shot` with a project before the picture's file draws the project: a
/// picture of the plan's size that shows its parts, and says how many.
///
/// The project is two of the made-up planks standing face to face, so the
/// parts are one block 180 mm wide, 30 mm thick and 600 mm tall. In the home
/// view that block takes up roughly a tenth of the picture: far more than
/// 30,000 of its 921,600 pixels and far fewer than 300,000.
///
/// A project with no parts gives the ground grid alone: no pixel of the
/// wood, and the grid's lines on the background. A project whose parts are
/// all in a hidden layer has nothing to draw either, and its picture is the
/// empty project's, byte for byte: hiding a layer hides exactly its parts.
#[test]
fn shot_draws_a_project_and_an_empty_one_is_the_ground_alone() {
    let scratch = Scratch::new("shot-project");
    let mut document = empty_project();
    stand(&mut document, "Leg", [0, 0, 0]);
    stand(&mut document, "Leg", [90, 0, 0]);
    let bench = saved(&scratch, "bench.kerf", &document);
    let empty = saved(&scratch, "empty.kerf", &empty_project());
    let layer = document.layers()[0].id;
    document
        .apply(kerf_core::Command::SetVisibility {
            layer,
            visibility: kerf_core::Visibility::Hidden,
        })
        .unwrap();
    let hidden = saved(&scratch, "hidden.kerf", &document);

    let shot = |project: &Path, what: &str| -> Vec<u8> {
        let out = project.with_extension("png");
        let printed = done(what, &kerf_cli(&[word("shot"), word(project), word(&out)]));
        assert_eq!(printed.trim_end().lines().count(), 1, "{printed}");
        let starts_with = format!("wrote {}: {what}, 1280 x 720, drawn by ", out.display());
        assert!(printed.starts_with(&starts_with), "{printed}");
        assert!(printed.contains("backend "), "{printed}");
        picture(&out)
    };
    let with_parts = shot(&bench, &format!("2 parts of {}", bench.display()));
    let ground_alone = shot(
        &empty,
        &format!("the ground alone, because {} has no parts", empty.display()),
    );
    let all_hidden = shot(
        &hidden,
        &format!(
            "the ground alone, because every part of {} is in a hidden layer",
            hidden.display()
        ),
    );

    assert!(
        with_parts != ground_alone,
        "the project's picture is the empty one's"
    );
    let of_the_wood = count(&with_parts, is_pine);
    assert!(
        (30_000..300_000).contains(&of_the_wood),
        "{of_the_wood} of 921,600 pixels show the wood"
    );
    assert_eq!(count(&ground_alone, is_pine), 0);
    let of_the_grid = count(&ground_alone, |pixel| !is_background(pixel));
    assert!(
        (5_000..460_800).contains(&of_the_grid),
        "{of_the_grid} of 921,600 pixels are not background"
    );
    assert!(all_hidden == ground_alone, "a hidden layer left a mark");

    assert_eq!(
        scratch.holds(),
        [
            "bench.kerf",
            "bench.png",
            "empty.kerf",
            "empty.png",
            "hidden.kerf",
            "hidden.png"
        ]
    );
}

/// A project with a joint is drawn with its parts cut. The first case of
/// each kind in the registry is drawn with no part marked, and the first
/// refusal with both its parts marked, which the line counts.
///
/// The pictures are held as well as the line. The refusal's picture
/// differs from the same parts drawn with no joint between them: a joint
/// that does not fit cuts nothing, so the only difference is the mark that
/// its parts wear. And the case that fits is not drawn as the refusal is.
#[test]
fn shot_draws_joints_and_marks_the_parts_of_one_that_does_not_fit() {
    let scratch = Scratch::new("shot-joints");
    let registry = kerf_joints::Registry::builtin();
    for kind in registry.kinds() {
        let fits = saved(
            &scratch,
            &format!("{}-fits.kerf", kind.key()),
            &kind.cases()[0].document,
        );
        let refusal = &kind.refusals()[0].case.document;
        let refused = saved(&scratch, &format!("{}-refused.kerf", kind.key()), refusal);
        let unjoined = saved(
            &scratch,
            &format!("{}-unjoined.kerf", kind.key()),
            &Document::new(kerf_core::Contents {
                joints: Vec::new(),
                ..refusal.contents().clone()
            })
            .unwrap(),
        );
        let shot = |project: &Path| {
            let out = project.with_extension("png");
            let printed = done(
                kind.key(),
                &kerf_cli(&[word("shot"), word(project), word(&out)]),
            );
            (printed, picture(&out))
        };
        let (fits_said, fits_drawn) = shot(&fits);
        assert!(
            fits_said.contains(&format!("2 parts of {}, 1280 x 720", fits.display())),
            "{fits_said}"
        );
        let (refused_said, refused_drawn) = shot(&refused);
        assert!(
            refused_said.contains(&format!(
                "2 parts of {}, 2 of them marked because a joint in each does not fit or its \
                 shape cannot be worked out, 1280 x 720",
                refused.display()
            )),
            "{refused_said}"
        );
        let (unjoined_said, unjoined_drawn) = shot(&unjoined);
        assert!(
            unjoined_said.contains(&format!("2 parts of {}, 1280 x 720", unjoined.display())),
            "{unjoined_said}"
        );
        assert!(
            refused_drawn != unjoined_drawn,
            "{}: the parts of a joint that does not fit wear no mark",
            kind.key()
        );
        assert!(
            refused_drawn != fits_drawn,
            "{}: a joint that does not fit is drawn as one that fits",
            kind.key()
        );
    }
}

/// `--hide` leaves out every layer of a name and `--ghost` draws every
/// part of a name faintly; the file is not changed. A name the project
/// does not have is refused, and either with no project is refused.
///
/// The Leg and the Rail are in two layers that are both named "Frame", as
/// a project may have them, so hiding "Frame" hides both.
#[test]
fn shot_hides_a_layer_and_ghosts_parts_only_in_the_picture() {
    let scratch = Scratch::new("shot-hide");
    let mut document = empty_project();
    stand(&mut document, "Leg", [0, 0, 0]);
    let rail = stand(&mut document, "Rail", [200, 0, 0]);
    let second = kerf_core::LayerId::new(2);
    document
        .apply(kerf_core::Command::All(vec![
            kerf_core::Command::AddLayer {
                layer: kerf_core::Layer::new(second, "Frame"),
                at: 1,
            },
            kerf_core::Command::SetLayer {
                part: rail,
                layer: second,
            },
        ]))
        .unwrap();
    let bench = saved(&scratch, "bench.kerf", &document);
    let before = fs::read(&bench).unwrap();
    let out = scratch.file("bench.png");

    let plain = done(
        "plain",
        &kerf_cli(&[word("shot"), word(&bench), word(&out)]),
    );
    assert!(plain.contains("2 parts of"), "{plain}");
    let drawn_plain = picture(&out);

    let printed = done(
        "hide",
        &kerf_cli(&[
            word("shot"),
            word(&bench),
            word(&out),
            word("--hide"),
            word("Frame"),
        ]),
    );
    assert!(
        printed.contains(&format!(
            "the ground alone, because every part of {} is in a hidden layer",
            bench.display()
        )),
        "{printed}"
    );
    let printed = done(
        "ghost",
        &kerf_cli(&[
            word("shot"),
            word(&bench),
            word(&out),
            word("--ghost"),
            word("Leg"),
        ]),
    );
    assert!(printed.contains("2 parts of"), "{printed}");
    assert!(
        picture(&out) != drawn_plain,
        "the Leg ghosted is drawn as the Leg plain"
    );
    assert_eq!(fs::read(&bench).unwrap(), before, "the project was changed");

    failed_with(
        "no such layer",
        &kerf_cli(&[
            word("shot"),
            word(&bench),
            word(&out),
            word("--hide"),
            word("Top"),
        ]),
        1,
        "has no layer named \"Top\"",
    );
    failed_with(
        "no such part",
        &kerf_cli(&[
            word("shot"),
            word(&bench),
            word(&out),
            word("--ghost"),
            word("Apron"),
        ]),
        1,
        "has no part named \"Apron\"",
    );
    failed_with(
        "no project",
        &kerf_cli(&[word("shot"), word(&out), word("--hide"), word("Top")]),
        1,
        "--hide and --ghost need a project to draw",
    );
}

/// A joint that does not fit is a warning, and `--strict` fails it after
/// the report, as for any warning: the first refusal of each kind in the
/// registry, saved as a project.
#[test]
fn validate_strict_fails_a_joint_that_does_not_fit() {
    let scratch = Scratch::new("validate-joint");
    let registry = kerf_joints::Registry::builtin();
    for kind in registry.kinds() {
        let refusal = &kind.refusals()[0];
        let file = saved(
            &scratch,
            &format!("{}.kerf", kind.key()),
            &refusal.case.document,
        );
        let output = kerf_cli(&[word("validate"), word("--strict"), word(&file)]);
        let printed = text(&output.stdout);
        assert_eq!(output.status.code(), Some(1), "{printed}");
        let document = &refusal.case.document;
        let joint = &document.joints()[0];
        let [one, other] = joint.meeting.parts().map(|part| {
            let name = &document.part(part).unwrap().name;
            format!("{part} {name:?}")
        });
        let line = format!(
            "\nwarning: {} ({}) between {one} and {other} does not fit: {}\n",
            joint.id,
            kind.key(),
            refusal.says
        );
        assert!(printed.contains(&line), "{printed}");
        assert!(
            text(&output.stderr).contains("and --strict allows none"),
            "{}",
            text(&output.stderr)
        );
    }
}

/// A picture is never written over a project: not when the picture's file
/// is forgotten and the one path given is the project, not when the project
/// is named twice, and not when a project under another name is given as
/// its own picture. Each is refused before anything is drawn, and the
/// project is as it was.
#[test]
fn a_picture_is_never_written_over_a_project() {
    let scratch = Scratch::new("picture-over-project");
    let mut document = empty_project();
    stand(&mut document, "Leg", [0, 0, 0]);
    let bench = saved(&scratch, "bench.kerf", &document);
    let before = fs::read(&bench).unwrap();
    let plain = scratch.file("bench.txt");
    fs::write(&plain, &before).unwrap();
    let the_same = scratch.0.join(".").join("bench.txt");

    let by_its_name = "its name says it is a Kerf project";
    let cases: [(&str, Vec<OsString>, &str); 3] = [
        (
            "the picture's file forgotten",
            vec![word("shot"), word(&bench)],
            by_its_name,
        ),
        (
            "the project named twice",
            vec![word("shot"), word(&bench), word(&bench)],
            by_its_name,
        ),
        (
            "a project under another name as its own picture",
            vec![word("shot"), word(&plain), word(&the_same)],
            "it is the project that was to be drawn",
        ),
    ];
    for (case, arguments, says) in &cases {
        failed_with(case, &kerf_cli(arguments), 1, says);
        assert_eq!(fs::read(&bench).unwrap(), before, "{case}");
        assert_eq!(fs::read(&plain).unwrap(), before, "{case}");
        assert_eq!(scratch.holds(), ["bench.kerf", "bench.txt"], "{case}");
    }
}

/// What `validate` says of the sample workbench, set down by hand from the
/// design in `tests/workbench.rs`: four legs of 4x4, and four aprons, four
/// stretchers and two cross rails of 2x4, which is 4 + 10 = 14 parts in the
/// layer "Base", and one top of 3/4 plywood in the layer "Top": 15 parts.
/// Nothing about it needs a warning.
///
/// One thing was not checked, and the report says so in a note: the
/// catalogue lists no stocked lengths for a 4x4, because no source that was
/// read gives any, so the four legs' length was held against nothing. The
/// 2x4 and the plywood list theirs. A note is not a warning: the last line
/// is still "no warnings".
#[test]
fn validate_says_what_the_workbench_holds() {
    let bench = workbench();
    let printed = done("workbench", &kerf_cli(&[word("validate"), word(&bench)]));
    assert_eq!(
        printed,
        format!(
            "{}: 15 parts in 2 layers\n\
             units: fractional inches\n\
             saw: a 1/8\" kerf, allowed for in cutting layouts\n\
             layer \"Base\": 14 parts\n\
             layer \"Top\": 1 part\n\
             stock \"4x4\": 4 parts\n\
             stock \"2x4\": 10 parts\n\
             stock \"3/4 plywood\" (plywood-3/4): 1 part\n\
             note: no stocked lengths are listed for stock \"4x4\": the lengths of the 4 parts \
             cut from it were not checked against what is sold\n\
             no warnings\n",
            bench.display()
        )
    );
}

/// A file with an overlap planted in it: the second plank stands 10 mm
/// along X from the first and 100 mm up, so it stands inside it.
///
/// By hand: the first fills X from -45 to 45 and Z from 0 to 600, the
/// second X from -35 to 55 and Z from 100 to 700, and both Y from -15 to 15.
/// They share X from -35 to 45, which is 80 mm, all 30 mm of Y, and Z from
/// 100 to 600, which is 500 mm. The third plank fills X from -135 to -45:
/// its face lies against the first one's, which is no overlap, and it is
/// 10 mm clear of the second.
///
/// The file opens, so the status is 0 and the warning is in the report.
/// `--strict` gives the same report and then fails. With the second plank
/// moved clear, to X from 155 to 245, there is nothing to warn about and
/// `--strict` passes.
///
/// The made-up plank lists no stocked lengths, so each report also has the
/// note that the three planks' lengths were held against nothing. The note
/// comes before the warnings, is not counted, and does not fail `--strict`:
/// the last report has the note and passes.
#[test]
fn validate_warns_about_parts_that_pass_through_each_other_and_strict_fails_them() {
    let scratch = Scratch::new("validate-overlap");
    let mut document = empty_project();
    stand(&mut document, "Leg", [0, 0, 0]);
    let rail = stand(&mut document, "Rail", [10, 0, 100]);
    stand(&mut document, "Leg", [-90, 0, 0]);
    let file = saved(&scratch, "overlap.kerf", &document);
    let holds = format!(
        "{}: 3 parts in 1 layer\n\
         units: millimetres\n\
         saw: a 3.175 mm kerf, allowed for in cutting layouts\n\
         layer \"Frame\": 3 parts\n\
         stock \"plank\": 3 parts\n\
         note: no stocked lengths are listed for stock \"plank\": the lengths of the 3 parts \
         cut from it were not checked against what is sold\n",
        file.display()
    );
    // The pair once, by number and name, then what the clash check found:
    // since milestone 2 the line no longer gives the size of the box the two
    // share (`src/validate.rs`).
    let report = format!(
        "{holds}warning: part 1 \"Leg\" and part 2 \"Rail\" run into each other. A joint is \
         still missing there, or one of them is misplaced.\n\
         1 warning\n"
    );

    let printed = done(
        "with a warning",
        &kerf_cli(&[word("validate"), word(&file)]),
    );
    assert_eq!(printed, report);

    for arguments in [
        [word("validate"), word("--strict"), word(&file)],
        [word("validate"), word(&file), word("--strict")],
    ] {
        let output = kerf_cli(&arguments);
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(text(&output.stdout), report);
        assert_eq!(
            text(&output.stderr),
            format!(
                "kerf-cli: {} has 1 warning, and --strict allows none\n",
                file.display()
            )
        );
    }

    document
        .apply(kerf_core::Command::SetPlacement {
            part: rail,
            placement: Placement::at(Point3::new(mm(200), mm(0), mm(0))),
        })
        .unwrap();
    kerf_io::save(&file, &document).unwrap();
    let printed = done(
        "moved clear",
        &kerf_cli(&[word("validate"), word("--strict"), word(&file)]),
    );
    assert_eq!(printed, format!("{holds}no warnings\n"));
    assert_eq!(scratch.holds(), ["overlap.kerf"]);
}

/// A part ripped narrower than its stock: the rail is 70 mm wide where its
/// plank comes 90 mm wide. That is a real step in the shop, so the user is
/// told, in the words the app uses. It is not a fault in the file: the
/// status is 0 unless `--strict` asks for no warnings at all.
#[test]
fn validate_warns_about_a_part_ripped_narrower_than_its_stock() {
    let scratch = Scratch::new("validate-ripped");
    let mut document = empty_project();
    let rail = stand(&mut document, "Rail", [0, 0, 0]);
    document
        .apply(kerf_core::Command::SetSizing {
            part: rail,
            side: Side::Width,
            sizing: Sizing::Own(mm(70)),
        })
        .unwrap();
    let file = saved(&scratch, "ripped.kerf", &document);

    let printed = done("ripped", &kerf_cli(&[word("validate"), word(&file)]));
    assert!(
        printed.ends_with(
            "\nstock \"plank\": 1 part\n\
             note: no stocked lengths are listed for stock \"plank\": the length of the 1 part \
             cut from it was not checked against what is sold\n\
             warning: part 1 \"Rail\" is ripped from 90 mm to 70 mm wide\n\
             1 warning\n"
        ),
        "{printed}"
    );

    let output = kerf_cli(&[word("validate"), word("--strict"), word(&file)]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(text(&output.stdout), printed);
    assert!(
        text(&output.stderr).ends_with(" has 1 warning, and --strict allows none\n"),
        "{}",
        text(&output.stderr)
    );
}

/// A part at a free angle has no exact box, so it cannot be tested for
/// passing through another. The report says so in a note and names the
/// part. That is not a warning: `--strict` passes the project, where it
/// could never pass one with such a part while the line was counted.
///
/// The brace stands 1,000 mm from the leg along Y and is turned 30 degrees
/// about Z. The made-up plank lists no stocked lengths, so that note is
/// there too, first. Two notes, no warnings, and status 0 with `--strict`
/// and without.
#[test]
fn validate_notes_a_part_at_a_free_angle_and_strict_still_passes() {
    let scratch = Scratch::new("validate-free-angle");
    let mut document = empty_project();
    stand(&mut document, "Leg", [0, 0, 0]);
    let brace = stand(&mut document, "Brace", [0, 1000, 0]);
    let mut placement = document.part(brace).unwrap().placement.clone();
    placement.orientation = placement
        .orientation
        .turned(Axis::Z, Angle::from_degrees(30));
    document
        .apply(kerf_core::Command::SetPlacement {
            part: brace,
            placement,
        })
        .unwrap();
    let file = saved(&scratch, "brace.kerf", &document);
    let report = format!(
        "{}: 2 parts in 1 layer\n\
         units: millimetres\n\
         saw: a 3.175 mm kerf, allowed for in cutting layouts\n\
         layer \"Frame\": 2 parts\n\
         stock \"plank\": 2 parts\n\
         note: no stocked lengths are listed for stock \"plank\": the lengths of the 2 parts \
         cut from it were not checked against what is sold\n\
         note: 1 part stands at a free angle, and this check cannot say whether it passes \
         through anything: part 2 \"Brace\"\n\
         no warnings\n",
        file.display()
    );

    for arguments in [
        vec![word("validate"), word(&file)],
        vec![word("validate"), word("--strict"), word(&file)],
    ] {
        let output = kerf_cli(&arguments);
        assert_eq!(text(&output.stderr), "");
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(text(&output.stdout), report);
    }
}

/// A file that does not open is a failure with or without `--strict`, and
/// the one line is the reader's own: it names the file, and the line the
/// fault is on.
///
/// - A word Kerf does not know for the units, which every project file has
///   on its second line.
/// - A marker that a merge left where the first `[[layer]]` was, pushing
///   that line down by one. The reader names the marker's line; how far
///   along the line it read before giving up is its own business, so the
///   column is not held to a number.
/// - Bytes that are not text.
/// - No file at all.
#[test]
fn validate_refuses_a_file_that_does_not_open_and_names_the_line() {
    let scratch = Scratch::new("validate-broken");
    let mut document = empty_project();
    stand(&mut document, "Leg", [0, 0, 0]);
    let sound = kerf_io::to_text(&document);
    assert_eq!(sound.lines().nth(1), Some("units = \"millimetres\""));
    // Counted from 1, as the reader counts lines.
    let layer_line = 1 + sound.lines().position(|line| line == "[[layer]]").unwrap();

    let unknown_units = scratch.file("unknown-units.kerf");
    fs::write(
        &unknown_units,
        sound.replace("\"millimetres\"", "\"furlongs\""),
    )
    .unwrap();
    let merged = scratch.file("merged.kerf");
    fs::write(
        &merged,
        sound.replacen("[[layer]]", "<<<<<<< HEAD\n[[layer]]", 1),
    )
    .unwrap();
    let not_text = scratch.file("picture.kerf");
    fs::write(&not_text, [0x89, b'P', b'N', b'G', 0xFF, 0x00]).unwrap();
    let missing = scratch.file("missing.kerf");

    let cases = [
        (
            &unknown_units,
            "line 2: `units` is \"furlongs\", which Kerf does not know".to_owned(),
        ),
        (&merged, format!("line {layer_line}, column ")),
        (
            &not_text,
            "it is not text, so it is not a Kerf project".to_owned(),
        ),
        (&missing, String::new()),
    ];
    for (file, says) in &cases {
        for strict in [false, true] {
            let mut arguments = vec![word("validate"), word(*file)];
            if strict {
                arguments.push(word("--strict"));
            }
            let case = format!("{} (strict: {strict})", file.display());
            let said = failed_with(&case, &kerf_cli(&arguments), 1, says);
            let starts_with = format!("kerf-cli: cannot open {}: {says}", file.display());
            assert!(said.starts_with(&starts_with), "{case}: {said}");
        }
    }
    assert_eq!(
        scratch.holds(),
        ["merged.kerf", "picture.kerf", "unknown-units.kerf"]
    );
}

/// Built without STEP export, the export commands say so and write nothing.
#[cfg(not(feature = "step"))]
#[test]
fn without_step_built_in_an_export_says_so() {
    let scratch = Scratch::new("no-step");
    for command in ["demo-step", "demo-legs"] {
        let output = kerf_cli(&[word(command), word(scratch.file("out.step"))]);
        failed_with(command, &output, 1, step_says(""));
        assert_eq!(scratch.holds(), Vec::<OsString>::new());
    }
}

#[cfg(feature = "step")]
mod with_step {
    use super::*;

    /// [`EPOCH`] as a STEP header writes it.
    const EPOCH_AS_WRITTEN: &str = "2026-12-25T00:00:00";

    /// How often `needle` is in `text`.
    fn count(text: &str, needle: &str) -> usize {
        text.matches(needle).count()
    }

    /// The six numbers of a part's box in the expectations file, held
    /// against numbers worked by hand, to a millionth of a millimetre.
    fn assert_box(solid: &serde_json::Value, by_hand: [f64; 6]) {
        let found: Vec<_> = solid["bbox_mm"]
            .as_array()
            .unwrap()
            .iter()
            .map(|number| number.as_f64().unwrap())
            .collect();
        assert_eq!(found.len(), 6, "{found:?}");
        for (found, by_hand) in found.iter().zip(by_hand) {
            assert!(
                (found - by_hand).abs() <= 1e-6,
                "the box is {found:?} where {by_hand} was worked out"
            );
        }
    }

    /// If the second file cannot be saved, the first is not put in place:
    /// the export before this one is still there, and nothing is beside it.
    #[test]
    fn a_second_file_that_cannot_be_written_leaves_the_first_as_it_was() {
        let scratch = Scratch::new("second-file-fails");
        let step = scratch.file("out.step");
        fs::write(&step, "the export before this one").unwrap();
        // No system this program is built for allows a file name of 300
        // letters.
        let name_too_long = scratch.file(&format!("{}.json", "a".repeat(300)));

        let output = kerf_cli(&[
            word("demo-legs"),
            word(&step),
            word("--expect"),
            word(&name_too_long),
        ]);
        failed_with("name too long", &output, 1, "cannot write");
        assert_eq!(
            fs::read_to_string(&step).unwrap(),
            "the export before this one"
        );
        assert_eq!(scratch.holds(), ["out.step"]);
    }

    /// The plan's piece: 125.75 cubic inches = 2,060,673.298 mm3 and 15 flat
    /// faces (the arithmetic is in `src/demo.rs`). The volume and the face
    /// count in the line it prints are OpenCASCADE's, from the solid that
    /// went into the file.
    #[test]
    fn demo_step_writes_the_plans_piece() {
        let scratch = Scratch::new("demo-step");
        let (step, expect) = (scratch.file("piece.step"), scratch.file("piece.json"));

        let output = kerf_cli(&[
            word("demo-step"),
            word(&step),
            word("--expect"),
            word(&expect),
        ]);
        let (printed, complained) = (text(&output.stdout), text(&output.stderr));
        assert_eq!(output.status.code(), Some(0), "{complained}");
        assert_eq!(complained, "");
        assert_eq!(printed.trim_end().lines().count(), 1, "{printed}");
        assert!(
            printed.contains("\"Demo part\" 2060673.298 mm3, 15 faces"),
            "{printed}"
        );

        let file = fs::read_to_string(&step).unwrap();
        assert!(file.starts_with("ISO-10303-21;"), "{}", &file[..40]);
        assert!(file.trim_end().ends_with("END-ISO-10303-21;"));
        assert!(file.is_ascii());
        assert_eq!(count(&file, "PRODUCT('Demo part'"), 1);
        assert_eq!(count(&file, "MANIFOLD_SOLID_BREP("), 1);
        assert_eq!(count(&file, "ADVANCED_FACE("), 15);
        assert!(file.contains(EPOCH_AS_WRITTEN), "the header's time");

        let expected: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&expect).unwrap()).unwrap();
        assert_eq!(expected["solids"][0]["name"], "Demo part");
        assert_eq!(expected["solids"][0]["faces"], 15);
        // The part stands where it was drawn: 88.9 / 2 = 44.45 either side on
        // X, 38.1 / 2 = 19.05 either side on Y, and 24 in + 1 in of tenon =
        // 635 mm up (the arithmetic is in `src/demo.rs`).
        assert_box(
            &expected["solids"][0],
            [-44.45, -19.05, 0.0, 44.45, 19.05, 635.0],
        );
        assert_eq!(scratch.holds().len(), 2);
    }

    /// The same input gives the same bytes, so a build can be checked by
    /// building it twice.
    #[test]
    fn the_same_input_gives_the_same_file() {
        let scratch = Scratch::new("same-bytes");
        let (first, second) = (scratch.file("first.step"), scratch.file("second.step"));
        for file in [&first, &second] {
            let output = kerf_cli(&[word("demo-legs"), word(file)]);
            assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
        }
        assert_eq!(fs::read(&first).unwrap(), fs::read(&second).unwrap());
    }

    /// Without `SOURCE_DATE_EPOCH` the time comes from the clock: the header
    /// holds some time in the form the file format asks for.
    #[test]
    fn without_a_fixed_time_the_clock_is_used() {
        let scratch = Scratch::new("clock");
        let step = scratch.file("piece.step");
        let output = Command::new(env!("CARGO_BIN_EXE_kerf-cli"))
            .arg("demo-step")
            .arg(&step)
            .env_remove("SOURCE_DATE_EPOCH")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));

        let file = fs::read_to_string(&step).unwrap();
        // 'YYYY-MM-DDTHH:MM:SS' is 19 characters between quotation marks.
        let stamped = file.split('\'').any(|field| {
            let bytes = field.as_bytes();
            bytes.len() == 19
                && bytes.iter().enumerate().all(|(at, byte)| match at {
                    4 | 7 => *byte == b'-',
                    10 => *byte == b'T',
                    13 | 16 => *byte == b':',
                    _ => byte.is_ascii_digit(),
                })
        });
        assert!(stamped, "no time stamp in the header");
        assert!(!file.contains(EPOCH_AS_WRITTEN));
    }

    /// Two parts of one name: both are in the file under that name, each a
    /// solid of its own. A box of the stock's section 24 in long holds 126
    /// cubic inches = 2,064,770.064 mm3 and has 6 faces.
    #[test]
    fn demo_legs_writes_two_parts_of_one_name() {
        let scratch = Scratch::new("demo-legs");
        let (step, expect) = (scratch.file("legs.step"), scratch.file("legs.json"));

        let output = kerf_cli(&[
            word("demo-legs"),
            word(&step),
            word("--expect"),
            word(&expect),
        ]);
        let (printed, complained) = (text(&output.stdout), text(&output.stderr));
        assert_eq!(output.status.code(), Some(0), "{complained}");
        assert_eq!(complained, "");
        assert_eq!(
            count(&printed, "\"Leg\" 2064770.064 mm3, 6 faces"),
            2,
            "{printed}"
        );

        let file = fs::read_to_string(&step).unwrap();
        assert_eq!(count(&file, "PRODUCT('Leg'"), 2);
        assert_eq!(count(&file, "MANIFOLD_SOLID_BREP("), 2);
        assert_eq!(count(&file, "ADVANCED_FACE("), 12);

        let expected: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&expect).unwrap()).unwrap();
        let names: Vec<_> = expected["solids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|solid| solid["name"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["Leg", "Leg001"]);
        // Where each leg stands, from the arithmetic in `src/demo.rs`: the
        // first where it was drawn, 24 in = 609.6 mm tall; the second a
        // quarter turn about Z and 12 in = 304.8 mm along X, so 304.8 - 19.05
        // = 285.75 to 304.8 + 19.05 = 323.85 on X and 44.45 either side on Y.
        // A box has six faces.
        assert_box(
            &expected["solids"][0],
            [-44.45, -19.05, 0.0, 44.45, 19.05, 609.6],
        );
        assert_box(
            &expected["solids"][1],
            [285.75, -44.45, 0.0, 323.85, 44.45, 609.6],
        );
        assert_eq!(expected["solids"][0]["faces"], 6);
        assert_eq!(expected["solids"][1]["faces"], 6);
    }
}

/// `--turn`, `--pitch` and `--close` change only where the picture looks
/// from and at: the same parts are drawn, the file is not changed, and each
/// gives a picture other than the home view's. A part name the project
/// does not have, a pitch past 89 degrees, or any of them with no project
/// is refused.
#[test]
fn shot_looks_from_another_side_and_closely_only_in_the_picture() {
    let scratch = Scratch::new("shot-view");
    let mut document = empty_project();
    stand(&mut document, "Leg", [0, 0, 0]);
    stand(&mut document, "Rail", [600, 0, 0]);
    let bench = saved(&scratch, "bench.kerf", &document);
    let before = fs::read(&bench).unwrap();
    let out = scratch.file("bench.png");
    let shot = |extra: &[&str]| {
        let mut arguments = vec![word("shot"), word(&bench), word(&out)];
        arguments.extend(extra.iter().map(word));
        let printed = done(&extra.join(" "), &kerf_cli(&arguments));
        assert!(printed.contains("2 parts of"), "{printed}");
        picture(&out)
    };
    let home = shot(&[]);
    for extra in [
        &["--turn", "180"][..],
        &["--turn", "-90"],
        &["--pitch", "60"],
        &["--close", "Leg"],
    ] {
        assert!(shot(extra) != home, "{extra:?} drew the home view");
    }
    assert_eq!(
        shot(&["--turn", "360"]),
        home,
        "a whole turn is the home view"
    );
    assert_eq!(fs::read(&bench).unwrap(), before, "the project was changed");

    failed_with(
        "no such part",
        &kerf_cli(&[
            word("shot"),
            word(&bench),
            word(&out),
            word("--close"),
            word("Apron"),
        ]),
        1,
        "has no part named \"Apron\"",
    );
    failed_with(
        "too steep",
        &kerf_cli(&[
            word("shot"),
            word(&bench),
            word(&out),
            word("--pitch"),
            word("90"),
        ]),
        2,
        "90 degrees is not between -89 and 89",
    );
    failed_with(
        "no project",
        &kerf_cli(&[word("shot"), word(&out), word("--turn"), word("90")]),
        1,
        "--turn, --pitch and --close need a project to draw",
    );
}
