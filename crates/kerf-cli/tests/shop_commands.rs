// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `cut-list`, `shopping-list`, `layout` and `export` on the reference
//! project, as a user runs them.
//!
//! Every number below is the hand arithmetic of `docs/milestone-3-plan.md`
//! ("The reference project"): the sizes to cut with the tenons added (53 +
//! 2 1/2 + 2 1/2 = 58), the parts of each species (8, 2, 4, 7 and 1, 22 in
//! all), the boards (two of 120 for the Douglas fir 2x4, one of 168 for the
//! SPF with the blade allowed for and one of 144 without), what is left
//! over (120 - 116 1/8 - 1/8 = 3 3/4, and 120 - 116 = 4; 168 - 144 3/4 -
//! 1/8 = 23 1/8), the sheets (two with the blade, one without) and the
//! board feet (256 7/8 / 144 = 1.78; 180 / 144 = 1.25). The board totals
//! are the boards added: 120 + 120 = 240 in = 20 ft. The words are
//! `kerf_io::shop::words`'s, and the columns are set by the widest cell of
//! each.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

fn sample() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .join("samples")
        .join("reference-bench.kerf")
}

/// A folder of one test's own, removed when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("kerf-cli-shop-{}-{test}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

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

fn kerf_cli(arguments: &[OsString]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kerf-cli"))
        .args(arguments)
        .output()
        .unwrap()
}

fn words(arguments: &[&str]) -> Vec<OsString> {
    arguments.iter().map(OsString::from).collect()
}

/// The command on the reference project with `more` after it.
fn on_sample(command: &str, more: &[&str]) -> Output {
    let mut arguments = vec![OsString::from(command), sample().into_os_string()];
    arguments.extend(more.iter().map(OsString::from));
    kerf_cli(&arguments)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn done(output: &Output) -> String {
    let (printed, complained) = (text(&output.stdout), text(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "{complained}");
    assert_eq!(complained, "");
    printed
}

/// A failure: status 1, nothing on standard output, one line on standard
/// error that holds `says`.
fn failed(output: &Output, says: &str) -> String {
    let (printed, complained) = (text(&output.stdout), text(&output.stderr));
    assert_eq!(output.status.code(), Some(1), "{complained}");
    assert_eq!(printed, "");
    assert_eq!(complained.trim_end().lines().count(), 1, "{complained}");
    assert!(!complained.contains("panicked"), "{complained}");
    assert!(complained.contains(says), "{complained}");
    complained
}

/// The plywood comes at 18.65 mm, 46.99... sixty-fourths of an inch, shown
/// `~47/64"`, so the cut list ends by saying what the mark means, after
/// saying that sheets vary and to measure them. The
/// shopping list and the layout show only whole eighths of an inch, and
/// say nothing of it.
const CUT_LIST: &str = r#"Cut list

  Stock         Quantity  Names                                 Thickness   Width  Length to cut  Between shoulders  Layers  Notes

Douglas fir
  2x4                  4  Long apron (2), Long stretcher (2)       1 1/2"  3 1/2"            58"                53"  Base
  4x4                  4  Leg                                      3 1/2"  3 1/2"        35 1/4"                     Base
  Douglas fir: 8 parts

Fir plywood
  3/4 plywood          1  Top                                     ~47/64"     24"            60"                     Top
  3/4 plywood          1  Shelf                                   ~47/64"     24"            53"                     Base
  Fir plywood: 2 parts

Hard maple
  4/4 hardwood         2  Long edging                              13/16"  1 1/2"            60"                     Top
  4/4 hardwood         2  Short edging                             13/16"  1 1/2"        25 5/8"                     Top
  Hard maple: 4 parts

Spruce-pine-fir (SPF)
  2x4                  2  Cross rail                               1 1/2"  3 1/2"        23 1/4"                21"  Base
  2x4                  4  Short apron (2), Short stretcher (2)     1 1/2"  3 1/2"            22"                17"  Base
  2x4                  1  Vise block                               1 1/2"  3 1/2"         9 1/2"                     Base
  Spruce-pine-fir (SPF): 7 parts

Walnut
  8/4 hardwood         1  Vise jaw                                 1 3/4"      5"            18"                     Top
  Walnut: 1 part

In all: 22 parts

Sizes are finished sizes. From rough lumber, cut each part long and wide first, then bring it to these sizes.
Sheets vary in thickness: a sheet part you have not measured is listed at the thinnest its sheet may come. Measure your sheet and cut dados, grooves and rabbets to fit it.
A size marked ~ is rounded to the nearest 1/64".
"#;

const SHOPPING_LIST: &str = r#"Shopping list

  Stock         Buy                                                            Notes

Douglas fir
  2x4           2 of 120" (10 ft)
  4x4           4 pieces, 141" in all (141 3/8" with the 3 cuts between them)  the longest part is 35 1/4"; no lengths are listed for this stock, so it is not laid out
  Douglas fir in all: 2 boards; 141" of 4x4

Fir plywood
  3/4 plywood   2 sheets of 48" x 96"
  Fir plywood in all: 2 sheets

Hard maple
  4/4 hardwood  1.78 board feet in the parts                                   the parts alone, at a rough thickness of 1": boards are sold whole, so buy more, allowing for ripping, jointing, end trim and defects. The longest part is 60", the widest 1 1/2".
  Hard maple in all: 1.78 board feet in the parts

Spruce-pine-fir (SPF)
  2x4           1 of 168" (14 ft)
  Spruce-pine-fir (SPF) in all: 1 board

Walnut
  8/4 hardwood  1.25 board feet in the parts                                   the parts alone, at a rough thickness of 2": boards are sold whole, so buy more, allowing for ripping, jointing, end trim and defects. The longest part is 18", the widest 5".
  Walnut in all: 1.25 board feet in the parts

Laid out for the saw: blade 1/8" wide, allowed for.
Sheets are counted by ripping each sheet lengthwise into strips, each as wide as its widest part, and crosscutting the parts from each strip. No part is turned. A better layout may need fewer sheets.
"#;

const LAYOUT: &str = r#"Cutting layout

Douglas fir, 2x4
  Board 1, 120" (10 ft): Long apron 58", Long apron 58"; 3 3/4" left over
  Board 2, 120" (10 ft): Long stretcher 58", Long stretcher 58"; 3 3/4" left over

Douglas fir, 4x4
  4 pieces, 141" in all (141 3/8" with the 3 cuts between them)
  the longest part is 35 1/4"; no lengths are listed for this stock, so it is not laid out

Fir plywood, 3/4 plywood
  Sheet 1: a strip 24" wide for Top 60"
  Sheet 2: a strip 24" wide for Shelf 53"

Hard maple, 4/4 hardwood
  1.78 board feet in the parts
  the parts alone, at a rough thickness of 1": boards are sold whole, so buy more, allowing for ripping, jointing, end trim and defects. The longest part is 60", the widest 1 1/2".

Spruce-pine-fir (SPF), 2x4
  Board 1, 168" (14 ft): Cross rail 23 1/4", Cross rail 23 1/4", Short apron 22", Short apron 22", Short stretcher 22", Short stretcher 22", Vise block 9 1/2"; 23 1/8" left over

Walnut, 8/4 hardwood
  1.25 board feet in the parts
  the parts alone, at a rough thickness of 2": boards are sold whole, so buy more, allowing for ripping, jointing, end trim and defects. The longest part is 18", the widest 5".

Laid out for the saw: blade 1/8" wide, allowed for.
No end trim is allowed for. If a board's end is split or out of square, cut it off first and check that the board still holds its parts, or buy the next length up.
Sheets are counted by ripping each sheet lengthwise into strips, each as wide as its widest part, and crosscutting the parts from each strip. No part is turned. A better layout may need fewer sheets.
"#;

/// `expected` with each `(from, to)` line replaced, the lines found
/// exactly once.
fn with_lines(expected: &str, changes: &[(&str, &str)]) -> String {
    let mut changed = expected.to_owned();
    for (from, to) in changes {
        assert_eq!(changed.matches(from).count(), 1, "{from}");
        changed = changed.replace(from, to);
    }
    changed
}

#[test]
fn the_cut_list_of_the_reference_bench() {
    assert_eq!(done(&on_sample("cut-list", &[])), CUT_LIST);
}

#[test]
fn the_shopping_list_of_the_reference_bench() {
    assert_eq!(done(&on_sample("shopping-list", &[])), SHOPPING_LIST);
}

#[test]
fn the_cutting_layout_of_the_reference_bench() {
    assert_eq!(done(&on_sample("layout", &[])), LAYOUT);
}

/// With the blade left out: one sheet takes both strips (24 + 24 = 48),
/// the SPF fits one board of 144 exactly, and the Douglas fir boards keep
/// 120 - 116 = 4 each. The legs come to 141 with no cuts added, so the
/// widest Buy cell is the hardwood's, `1.78 board feet in the parts`, 28
/// characters, and the Notes column moves left to suit.
#[test]
fn with_the_blade_left_out() {
    let expected = with_lines(
        SHOPPING_LIST,
        &[
            (
                "Buy                                                            Notes",
                "Buy                           Notes",
            ),
            (
                "4x4           4 pieces, 141\" in all (141 3/8\" with the 3 cuts between them)  the",
                "4x4           4 pieces, 141\" in all         the",
            ),
            (
                "1.78 board feet in the parts                                   the",
                "1.78 board feet in the parts  the",
            ),
            (
                "1.25 board feet in the parts                                   the",
                "1.25 board feet in the parts  the",
            ),
            (
                "  3/4 plywood   2 sheets of 48\" x 96\"\n  Fir plywood in all: 2 sheets",
                "  3/4 plywood   1 sheet of 48\" x 96\"          1 sheet is tight: see the cutting layout\n  Fir plywood in all: 1 sheet",
            ),
            (
                "  2x4           1 of 168\" (14 ft)\n  Spruce-pine-fir (SPF) in all: 1 board",
                "  2x4           1 of 144\" (12 ft)             1 board is tight: see the cutting layout\n  Spruce-pine-fir (SPF) in all: 1 board",
            ),
            (
                "wide, allowed for.",
                "wide, not allowed for. Each cut between two parts still takes that much from its board.",
            ),
        ],
    );
    assert_eq!(
        done(&on_sample("shopping-list", &["--allow-blade", "off"])),
        expected
    );

    let expected = with_lines(
        LAYOUT,
        &[
            (
                "4 pieces, 141\" in all (141 3/8\" with the 3 cuts between them)",
                "4 pieces, 141\" in all",
            ),
            (
                "Long apron 58\"; 3 3/4\" left over",
                "Long apron 58\"; 4\" left over",
            ),
            (
                "Long stretcher 58\"; 3 3/4\" left over",
                "Long stretcher 58\"; 4\" left over",
            ),
            (
                "  Sheet 1: a strip 24\" wide for Top 60\"\n  Sheet 2: a strip 24\" wide for Shelf 53\"",
                "  Sheet 1: a strip 24\" wide for Top 60\"; a strip 24\" wide for Shelf 53\"\n  tight: the rip between these strips takes 1/8\" with a 1/8\" blade, and this sheet has nothing to spare\n  uses the sheet's full width: a sheet may be a little under its stated size, so measure yours",
            ),
            ("Board 1, 168\" (14 ft)", "Board 1, 144\" (12 ft)"),
            (
                "Vise block 9 1/2\"; 23 1/8\" left over",
                "Vise block 9 1/2\"; nothing left over\n  tight: the 6 cuts between these parts take 3/4\" with a 1/8\" blade, and this board has nothing to spare",
            ),
            (
                "wide, allowed for.",
                "wide, not allowed for. Each cut between two parts still takes that much from its board.",
            ),
        ],
    );
    assert_eq!(
        done(&on_sample("layout", &["--allow-blade", "off"])),
        expected
    );
}

/// A blade given on the command line: 3 mm. Two Douglas fir parts take
/// 58 + 58 in and 3 mm, and the board of 120 keeps 120 in less 116 in less
/// two blades, 6 mm: 4 in is 101.6 mm, less 6 mm is 95.6 mm, which in
/// sixty-fourths is 3.7637... in, ~3 49/64" (3.765625 in is 95.64 mm).
#[test]
fn a_blade_for_this_run_only() {
    let before = fs::read(sample()).unwrap();
    let laid = done(&on_sample("layout", &["--blade", "3 mm"]));
    assert!(
        laid.contains("Long apron 58\", Long apron 58\"; ~3 49/64\" left over"),
        "{laid}"
    );
    assert!(laid.contains("blade ~1/8\" wide, allowed for."), "{laid}");
    assert_eq!(
        fs::read(sample()).unwrap(),
        before,
        "the project is unchanged"
    );
}

#[test]
fn in_millimetres() {
    let listed = done(&on_sample("cut-list", &["--units", "millimetres"]));
    // 58 in is 1473.2 mm; 53 in is 1346.2 mm; 1 1/2 in is 38.1 mm.
    assert!(
        listed.contains(
            "  2x4                  4  Long apron (2), Long stretcher (2)       38.1 mm   \
             88.9 mm      1473.2 mm          1346.2 mm  Base\n"
        ),
        "{listed}"
    );
    let bought = done(&on_sample("shopping-list", &["--units", "millimetres"]));
    // 120 in is 3048 mm; 168 in is 4267.2 mm; 256 7/8 cubic inches is
    // 0.0042 cubic metres.
    for line in [
        "  2x4           2 of 3048 mm",
        "  2x4           1 of 4267.2 mm",
        "  4/4 hardwood  0.0042 m³ in the parts",
        "Laid out for the saw: blade 3.175 mm wide, allowed for.",
    ] {
        assert!(bought.contains(line), "{line}\n{bought}");
    }
}

/// The Top layer holds the top, the edging and the vise jaw: six parts.
#[test]
fn one_layer() {
    let expected = r#"Cut list

  Stock         Quantity  Names         Thickness   Width  Length to cut  Between shoulders  Layers  Notes

Fir plywood
  3/4 plywood          1  Top             ~47/64"     24"            60"                     Top
  Fir plywood: 1 part

Hard maple
  4/4 hardwood         2  Long edging      13/16"  1 1/2"            60"                     Top
  4/4 hardwood         2  Short edging     13/16"  1 1/2"        25 5/8"                     Top
  Hard maple: 4 parts

Walnut
  8/4 hardwood         1  Vise jaw         1 3/4"      5"            18"                     Top
  Walnut: 1 part

In all: 6 parts

Sizes are finished sizes. From rough lumber, cut each part long and wide first, then bring it to these sizes.
Sheets vary in thickness: a sheet part you have not measured is listed at the thinnest its sheet may come. Measure your sheet and cut dados, grooves and rabbets to fit it.
A size marked ~ is rounded to the nearest 1/64".
"#;
    assert_eq!(done(&on_sample("cut-list", &["--layer", "Top"])), expected);
    // Both layers are every part.
    assert_eq!(
        done(&on_sample(
            "cut-list",
            &["--layer", "Top", "--layer", "Base"]
        )),
        CUT_LIST
    );
}

#[test]
fn a_layer_the_project_lacks() {
    for command in ["cut-list", "shopping-list", "layout"] {
        failed(
            &on_sample(command, &["--layer", "Legs"]),
            "has no layer named \"Legs\"; its layers are \"Base\", \"Top\"",
        );
    }
}

#[test]
fn a_blade_wider_than_a_saw_cuts_is_refused() {
    let output = on_sample("layout", &["--blade", "5 in"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(text(&output.stdout), "");
}

#[test]
fn the_lists_as_csv() {
    let scratch = Scratch::new("csv");
    let out = scratch.file("cut.csv");
    let said = done(&on_sample("cut-list", &["--csv", out.to_str().unwrap()]));
    assert_eq!(
        said,
        format!(
            "{}\nwrote {}: the cut list as CSV\n",
            CUT_LIST,
            out.display()
        )
    );
    let csv = fs::read_to_string(&out).unwrap();
    assert!(csv.starts_with("\u{feff}Species,Stock,Quantity"), "{csv}");
    assert!(
        csv.contains(
            "Douglas fir,2x4,4,\"Long apron (2), Long stretcher (2)\",Base,\"1 1/2\"\"\","
        ),
        "{csv}"
    );
    let out = scratch.file("buy.csv");
    done(&on_sample(
        "shopping-list",
        &["--csv", out.to_str().unwrap()],
    ));
    let csv = fs::read_to_string(&out).unwrap();
    assert!(
        csv.contains("Douglas fir,2x4,2,boards,\"120\"\"\""),
        "{csv}"
    );
}

#[test]
fn each_ending_of_export() {
    let scratch = Scratch::new("export");
    let path = |name: &str| scratch.file(name).to_str().unwrap().to_owned();

    let said = done(&on_sample("export", &[&path("bench.pdf")]));
    assert_eq!(
        said,
        format!(
            "wrote {}: the cut list, the shopping list and the cutting layout of 22 parts\n",
            path("bench.pdf")
        )
    );
    assert!(
        fs::read(scratch.file("bench.pdf"))
            .unwrap()
            .starts_with(b"%PDF-")
    );

    let said = done(&on_sample("export", &[&path("bench.stl")]));
    assert_eq!(
        said,
        format!(
            "wrote {}: 22 parts in their assembled positions, in millimetres, with no fit \
             clearance: joined faces touch, so add clearance in your slicer or CAM program \
             before cutting or printing. Parts touch where they are joined, so some programs \
             will merge them into one solid. Use 3MF to keep the parts separate.\n",
            path("bench.stl")
        )
    );
    let stl = fs::read(scratch.file("bench.stl")).unwrap();
    assert!(!stl.starts_with(b"solid"));
    let count = u32::from_le_bytes(stl[80..84].try_into().unwrap()) as usize;
    assert!(count > 22 * 12 - 1, "{count}");
    assert_eq!(stl.len(), 84 + 50 * count);

    let said = done(&on_sample("export", &[&path("bench.3MF")]));
    assert_eq!(
        said,
        format!(
            "wrote {}: 22 parts in their assembled positions, in millimetres, with no fit \
             clearance: joined faces touch, so add clearance in your slicer or CAM program \
             before cutting or printing.\n",
            path("bench.3MF")
        )
    );
    assert!(
        fs::read(scratch.file("bench.3MF"))
            .unwrap()
            .starts_with(b"PK")
    );

    // The same project gives the same bytes.
    done(&on_sample("export", &[&path("again.3mf")]));
    assert_eq!(
        fs::read(scratch.file("bench.3MF")).unwrap(),
        fs::read(scratch.file("again.3mf")).unwrap()
    );

    for step in ["bench.step", "bench.stp"] {
        failed(
            &on_sample("export", &[&path(step)]),
            "STEP export is not offered yet; docs/adr/0004-step-route.md",
        );
    }
    failed(
        &on_sample("export", &[&path("bench.obj")]),
        "export writes files whose names end in .pdf, .stl, .3mf",
    );
    let before: Vec<OsString> = ["again.3mf", "bench.3MF", "bench.pdf", "bench.stl"]
        .iter()
        .map(OsString::from)
        .collect();
    assert_eq!(scratch.holds(), before, "a refusal writes nothing");
}

/// A group is a set of parts selected together and has no place in the
/// lists (`docs/adr/0018-groups-and-what-the-view-leaves-out.md`). The
/// reference bench with groups in it, saved by Kerf as format 4, gives the
/// same cut list, shopping list and cutting layout as the sample, in
/// every unit setting and for one layer, the same CSV and PDF bytes, and
/// the same report from `validate --strict`. The groups are the four
/// legs; the top with its edging and the vise jaw, all in the layer Top;
/// and the shelf in Base with the vise block, of another species and
/// stock, so that a group crosses a species, a stock and nothing else.
#[test]
fn groups_change_no_list_and_no_report() {
    let scratch = Scratch::new("groups");
    // The same file name as the sample's, so that what a command says of
    // the file by its name is the same.
    let grouped = scratch.file("reference-bench.kerf");
    let mut document = kerf_io::load(&sample()).unwrap();
    for (group, parts) in [
        (1, &[1, 2, 3, 4][..]),
        (2, &[15, 17, 18, 19, 20, 21][..]),
        (3, &[16, 22][..]),
    ] {
        for part in parts {
            document
                .apply(kerf_core::Command::SetGroup {
                    part: kerf_core::PartId::new(*part),
                    group: Some(kerf_core::GroupId::new(group)),
                })
                .unwrap();
        }
    }
    kerf_io::save(&grouped, &document).unwrap();
    let text = fs::read_to_string(&grouped).unwrap();
    assert!(text.starts_with("kerf = 4\n"), "{text}");
    assert_eq!(text.matches("\ngroup = ").count(), 12, "{text}");

    let on = |project: &PathBuf, command: &str, more: &[&str]| {
        let mut arguments = vec![OsString::from(command), project.clone().into_os_string()];
        arguments.extend(more.iter().map(OsString::from));
        kerf_cli(&arguments)
    };
    for command in ["cut-list", "shopping-list", "layout"] {
        for more in [
            &[][..],
            &["--units", "decimal-inches"][..],
            &["--units", "millimetres"][..],
            &["--layer", "Top"][..],
            &["--allow-blade", "off"][..],
        ] {
            // The cut list takes no blade.
            if command == "cut-list" && more.contains(&"--allow-blade") {
                continue;
            }
            assert_eq!(
                done(&on(&grouped, command, more)),
                done(&on(&sample(), command, more)),
                "{command} {more:?}"
            );
        }
    }

    for command in ["cut-list", "shopping-list"] {
        let (with, without) = (scratch.file("with.csv"), scratch.file("without.csv"));
        done(&on(&grouped, command, &["--csv", with.to_str().unwrap()]));
        done(&on(
            &sample(),
            command,
            &["--csv", without.to_str().unwrap()],
        ));
        assert_eq!(
            fs::read(&with).unwrap(),
            fs::read(&without).unwrap(),
            "{command}"
        );
    }
    let (with, without) = (scratch.file("with.pdf"), scratch.file("without.pdf"));
    done(&on(&grouped, "export", &[with.to_str().unwrap()]));
    done(&on(&sample(), "export", &[without.to_str().unwrap()]));
    assert_eq!(fs::read(&with).unwrap(), fs::read(&without).unwrap());

    // The report names the file as it was given, and says the same of it
    // line for line after that.
    let report = |project: &PathBuf| {
        let said = done(&on(project, "validate", &["--strict"]));
        let (first, rest) = said.split_once('\n').unwrap();
        let named = format!("{}: ", project.display());
        (
            first.strip_prefix(&named).unwrap().to_owned(),
            rest.to_owned(),
        )
    };
    let (with, without) = (report(&grouped), report(&sample()));
    assert_eq!(with, without);
    assert_eq!(with.0, "22 parts in 2 layers");
    assert!(with.1.ends_with("no warnings\n"), "{}", with.1);
}

#[test]
fn what_a_model_should_hold() {
    let scratch = Scratch::new("expect");
    let model = scratch.file("bench.3mf");
    let expect = scratch.file("bench.json");
    let said = done(&on_sample(
        "export",
        &[
            model.to_str().unwrap(),
            "--expect",
            expect.to_str().unwrap(),
        ],
    ));
    assert!(said.contains(" What it should hold is in "), "{said}");
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&expect).unwrap()).unwrap();
    let bodies = json["bodies"].as_array().unwrap();
    assert_eq!(bodies.len(), 22);
    assert_eq!(bodies[0]["name"], "Leg");
    // The top: 60 x 24 in, at 18.65 mm; 1524 x 609.6 x 18.65 mm.
    let top = bodies.iter().find(|body| body["name"] == "Top").unwrap();
    let volume = top["volume_mm3"].as_f64().unwrap();
    let by_hand = 1524.0 * 609.6 * 18.65;
    assert!(
        (volume - by_hand).abs() < 1e-6 * by_hand,
        "{volume} {by_hand}"
    );
    assert!(bodies.iter().all(|body| body["closed"] == true));

    failed(
        &on_sample(
            "export",
            &[
                scratch.file("bench.pdf").to_str().unwrap(),
                "--expect",
                expect.to_str().unwrap(),
            ],
        ),
        "--expect is for a model file",
    );
}

#[test]
fn nothing_is_written_over_a_project() {
    let scratch = Scratch::new("over");
    let project = scratch.file("bench.kerf");
    fs::copy(sample(), &project).unwrap();
    let before = fs::read(&project).unwrap();
    let project_path = project.to_str().unwrap();
    for arguments in [
        vec!["export", project_path, project_path],
        vec![
            "export",
            project_path,
            scratch.file("other.KERF").to_str().unwrap(),
        ],
        vec!["cut-list", project_path, "--csv", project_path],
        vec!["shopping-list", project_path, "--csv", project_path],
    ] {
        let output = kerf_cli(&words(&arguments));
        assert_eq!(output.status.code(), Some(1), "{arguments:?}");
        assert!(
            text(&output.stderr).contains("a list or a model is never written over one")
                || text(&output.stderr).contains("export writes files whose names end in"),
            "{arguments:?}: {}",
            text(&output.stderr)
        );
    }
    assert_eq!(fs::read(&project).unwrap(), before);
    assert_eq!(scratch.holds(), [OsString::from("bench.kerf")]);
}

/// A project kept under a name without the ending is still not written
/// over.
#[test]
fn the_project_itself_is_not_written_over() {
    let scratch = Scratch::new("itself");
    let project = scratch.file("bench.csv");
    fs::copy(sample(), &project).unwrap();
    let before = fs::read(&project).unwrap();
    let path = project.to_str().unwrap();
    failed(
        &kerf_cli(&words(&["cut-list", path, "--csv", path])),
        "it is the project the file is made from",
    );
    assert_eq!(fs::read(&project).unwrap(), before);
}

#[test]
fn each_command_has_help() {
    for (command, synopsis) in [
        ("cut-list", "Usage: kerf-cli cut-list [OPTIONS] <PROJECT>"),
        (
            "shopping-list",
            "Usage: kerf-cli shopping-list [OPTIONS] <PROJECT>",
        ),
        ("layout", "Usage: kerf-cli layout [OPTIONS] <PROJECT>"),
        ("export", "Usage: kerf-cli export [OPTIONS] <PROJECT> <OUT>"),
    ] {
        // On Windows the program's own name ends in `.exe`, and its usage
        // line says so. The first run of this test there, in CI for
        // milestone 3A, failed on that alone.
        let help =
            done(&kerf_cli(&words(&[command, "--help"]))).replace("kerf-cli.exe ", "kerf-cli ");
        assert!(help.contains(synopsis), "{help}");
        for option in ["--layer <NAME>", "--units <UNITS>"] {
            assert!(help.contains(option), "{command}: {option}\n{help}");
        }
        if command != "cut-list" {
            assert!(help.contains("--blade <LENGTH>"), "{help}");
            assert!(help.contains("--allow-blade <SWITCH>"), "{help}");
        }
    }
    let help = done(&kerf_cli(&words(&["export", "--help"])));
    let flowing = help.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flowing.contains("a part in a hidden layer is in the model all the same"),
        "{help}"
    );
}
