// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The project file, as the app and the command-line tool meet it.
//!
//! - A document is written as one exact text, set down here by hand.
//! - A document that is saved and opened again is the same document
//!   (`docs/SPEC.md`, section 6.1), for documents built by commands and for
//!   a few hundred made by chance.
//! - Changing the units changes one line, and changing them back gives the
//!   same bytes.
//! - A file of format 1 that is kept in `tests/files/` still opens.
//! - A file with a fault in it is refused, with a message that says where
//!   and what (`refused.rs`).
//! - Joints, which came with format 2, are written, read back and refused
//!   in the same way (`joints.rs` and `refused_joints.rs`), and so are the
//!   saw and a rough thickness, which came with format 3 (`format_3.rs`),
//!   and a part's group, which came with format 4 (`format_4.rs`).
//!
//! The stock here is made up for the tests, as in `kerf-core`'s own tests:
//! round metric sizes that no catalogue lists. Real sizes live in
//! `kerf-catalog`'s data files, each with its source.

// The helpers below are not `#[test]` functions, so clippy.toml's exemption
// for tests does not reach them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod format_3;
mod format_4;
mod joints;
mod refused;
mod refused_joints;

use std::fs;
use std::path::{Path, PathBuf};

use kerf_core::{
    Angle, Arrangement, Axis, Category, Colour, Command, Contents, Dimension, Direction, Document,
    Editor, Face, Grain, GroupId, Joint, JointId, Layer, LayerId, Length, MAX_REACH, MAX_SIZE,
    Meeting, Member, Orientation, Part, PartId, Placement, Point3, Saw, Setting, Side, Sizing,
    Species, SpeciesId, SpeciesKind, Square, Stock, StockId, Turn, Units, Value, Visibility,
};
use kerf_io::{EXTENSION, FORMAT, MIME_TYPE, from_text, load, save, to_text};

// ---------------------------------------------------------------------------
// Made-up stock and species
// ---------------------------------------------------------------------------

fn mm(millimetres: i64) -> Length {
    Length::from_nm(millimetres * Length::NM_PER_MM)
}

fn species(key: &str, name: &str, kind: SpeciesKind, colour: Colour) -> Species {
    Species {
        id: SpeciesId::new(key),
        name: name.to_owned(),
        kind,
        colour,
    }
}

fn pine() -> Species {
    species(
        "pine",
        "Pine",
        SpeciesKind::Softwood,
        Colour::new(200, 170, 120),
    )
}

fn oak() -> Species {
    species(
        "oak",
        "Oak",
        SpeciesKind::Hardwood,
        Colour::new(176, 136, 88),
    )
}

fn birch_ply() -> Species {
    species(
        "birch-ply",
        "Birch plywood",
        SpeciesKind::Panel,
        Colour::new(226, 201, 160),
    )
}

/// A made-up plank that comes 90 mm wide and 30 mm thick.
fn plank(sold_in: &[&str]) -> Stock {
    Stock {
        id: StockId::new("plank"),
        name: "Plank".to_owned(),
        category: Category::Dimension,
        width: Dimension::Fixed(mm(90)),
        thickness: Dimension::Fixed(mm(30)),
        suggested_length: mm(600),
        lengths: vec![mm(2400), mm(3000)],
        grain: Grain::AlongLength,
        species: sold_in.iter().copied().map(SpeciesId::new).collect(),
        source: "made up for the tests".to_owned(),
        rough_thickness: None,
    }
}

/// A made-up sheet, 18 mm thick, 1200 mm wide and 2400 mm long. A part cut
/// from it has a width of its own, and starts 600 mm wide.
fn sheet() -> Stock {
    Stock {
        id: StockId::new("sheet"),
        name: "Sheet".to_owned(),
        category: Category::Sheet,
        width: Dimension::Free {
            suggested: mm(600),
            most: Some(mm(1200)),
        },
        thickness: Dimension::Fixed(mm(18)),
        suggested_length: mm(600),
        lengths: vec![mm(2400)],
        grain: Grain::AlongLength,
        species: vec![SpeciesId::new("birch-ply")],
        source: "made up for the tests".to_owned(),
        rough_thickness: None,
    }
}

/// A made-up block with no size settled on either side, no grain, no
/// lengths, no species and no source: every list empty.
fn block() -> Stock {
    Stock {
        id: StockId::new("block"),
        name: "Block of \"anything\"".to_owned(),
        category: Category::Other,
        width: Dimension::Free {
            suggested: mm(50),
            most: None,
        },
        thickness: Dimension::Free {
            suggested: mm(50),
            most: None,
        },
        suggested_length: mm(100),
        lengths: Vec::new(),
        grain: Grain::None,
        species: Vec::new(),
        source: String::new(),
        rough_thickness: None,
    }
}

/// A made-up panel that is sold by a name and comes anywhere from 17 mm to
/// 19 mm thick, as a sheet of plywood comes between the two limits of its
/// standard. Its width is the part's own, up to 1200 mm.
fn panel() -> Stock {
    Stock {
        id: StockId::new("panel"),
        name: "Panel".to_owned(),
        thickness: Dimension::Range {
            least: mm(17),
            most: mm(19),
        },
        ..sheet()
    }
}

/// A made-up strip that comes 30 mm thick and anywhere from 125 mm to 5 in
/// wide, with every list empty. 5 in is 127 mm: the two ends of a range are
/// two lengths, and each is written in its own exact form.
fn strip() -> Stock {
    Stock {
        id: StockId::new("strip"),
        name: "Strip".to_owned(),
        category: Category::Other,
        width: Dimension::Range {
            least: mm(125),
            most: Length::from_nm(5 * Length::NM_PER_INCH),
        },
        thickness: Dimension::Fixed(mm(30)),
        suggested_length: mm(600),
        lengths: Vec::new(),
        grain: Grain::AlongLength,
        species: Vec::new(),
        source: String::new(),
        rough_thickness: None,
    }
}

fn degrees(millionths: i64) -> Angle {
    Angle::from_microdegrees(millionths)
}

// ---------------------------------------------------------------------------
// The golden text
// ---------------------------------------------------------------------------

/// A small project, written out by hand as its file must be.
///
/// The lengths, worked out here and not by the program:
///
/// - 28 1/2 in is 57/2 x 25,400,000 = 723,900,000 nm, on the 1/64 in grid,
///   so it is written in inches.
/// - 724 mm, 70 mm, 90 mm and the other whole millimetres here are not on
///   that grid (a whole number of millimetres is on it only if it is a
///   multiple of 127 mm, which is 5 in), so they are written in
///   millimetres.
/// - -1 1/2 in is -38,100,000 nm. 100.5 mm is 100,500,000 nm.
/// - 22.5 degrees is 22,500,000 millionths of a degree.
/// - The colour 200, 170, 120 is c8, aa, 78: 12 x 16 + 8, 10 x 16 + 10,
///   7 x 16 + 8.
///
/// The Rail's own X points up the world's Z and its own Y along the world's
/// X, and it has a width of its own, so it has the two keys the Leg lacks.
const GOLDEN: &str = r##"kerf = 4
units = "fractional-inches"
default_species = "pine"
saw_kerf = "1/8 in"
allow_saw_kerf = true

[[species]]
key = "pine"
name = "Pine"
kind = "softwood"
colour = "#c8aa78"

[[stock]]
key = "plank"
name = "Plank"
category = "dimension"
width = "90 mm"
thickness = "30 mm"
suggested_length = "600 mm"
lengths = ["2400 mm", "3000 mm"]
grain = "along-length"
species = ["pine"]
source = "made up for the tests"

[[layer]]
id = 1
name = "Frame"
visibility = "shown"
locked = false

[[part]]
id = 1
name = "Leg"
stock = "plank"
species = "pine"
layer = 1
length = "28 1/2 in"
at = ["0 in", "0 in", "0 in"]
facing = ["+x", "+y"]

[[part]]
id = 2
name = "Rail"
stock = "plank"
species = "pine"
layer = 1
length = "724 mm"
width = "70 mm"
at = ["-1 1/2 in", "100.5 mm", "28 1/2 in"]
facing = ["+z", "+x"]
turns = [{ about = "z", degrees = "22.5" }]
"##;

/// The two saw lines of a file whose project has the saw a new project
/// starts with, 1/8 in and allowed for: lines 4 and 5, straight after
/// `default_species`. They came with format 3.
pub(crate) const DEFAULT_SAW: &str = "saw_kerf = \"1/8 in\"\nallow_saw_kerf = true\n";

/// A text of the newest format, with the saw a new project starts with and
/// no part in a group, as a Kerf of the older format `number` wrote it: its
/// own number, and before format 3 no saw lines. Format 3 differs from 4
/// by groups alone, and the formats before 3 differ from 3 by the saw
/// alone, so this holds for a text with no groups, no joints and no rough
/// thickness, and for format 2 and 3 with joints.
pub(crate) fn in_format(text: &str, number: u32) -> String {
    assert!(text.starts_with("kerf = 4\n"), "{text}");
    assert!(!text.contains("\ngroup = "), "{text}");
    assert_eq!(text.matches(DEFAULT_SAW).count(), 1, "{text}");
    let text = if number < 3 {
        text.replacen(DEFAULT_SAW, "", 1)
    } else {
        text.to_owned()
    };
    text.replacen("kerf = 4\n", &format!("kerf = {number}\n"), 1)
}

/// The document that [`GOLDEN`] holds, built by commands as the app builds
/// one.
fn golden_document() -> Document {
    let mut document = Document::empty(Units::FractionalInches, pine(), "Frame").unwrap();
    let stock = plank(&["pine"]);
    document
        .apply(Command::AddStock {
            stock: stock.clone(),
            at: 0,
        })
        .unwrap();

    let leg = Part::of_stock(
        PartId::new(1),
        "Leg",
        &stock,
        SpeciesId::new("pine"),
        LayerId::new(1),
        Placement::default(),
    );
    let add = Command::add_part(&document, leg);
    document.apply(add).unwrap();
    document
        .apply(Command::SetLength {
            part: PartId::new(1),
            length: Length::from_nm(723_900_000),
        })
        .unwrap();

    let rail = Part::of_stock(
        PartId::new(2),
        "Rail",
        &stock,
        SpeciesId::new("pine"),
        LayerId::new(1),
        Placement {
            origin: Point3::from_nm(-38_100_000, 100_500_000, 723_900_000),
            orientation: Orientation::new(
                Square::new(Direction::plus(Axis::Z), Direction::plus(Axis::X)).unwrap(),
                [Turn {
                    axis: Axis::Z,
                    angle: degrees(22_500_000),
                }],
            ),
        },
    );
    let add = Command::add_part(&document, rail);
    document.apply(add).unwrap();
    document
        .apply(Command::All(vec![
            Command::SetLength {
                part: PartId::new(2),
                length: mm(724),
            },
            Command::SetSizing {
                part: PartId::new(2),
                side: Side::Width,
                sizing: Sizing::Own(mm(70)),
            },
        ]))
        .unwrap();
    document
}

#[test]
fn a_document_is_written_as_this_exact_text() {
    assert_eq!(to_text(&golden_document()), GOLDEN);
}

#[test]
fn the_golden_text_reads_as_the_document_it_was_written_from() {
    assert_eq!(from_text(GOLDEN).unwrap(), golden_document());
}

#[test]
fn the_same_document_always_gives_the_same_bytes() {
    let document = golden_document();
    let once = to_text(&document);
    assert_eq!(to_text(&document), once);
    assert_eq!(to_text(&document.clone()), once);
    assert_eq!(to_text(&golden_document()), once);
}

/// A second small project, written out by hand as its file must be, for the
/// third kind of side: stock that comes at some size between a least and a
/// most (`docs/adr/0010-the-project-file.md`, 2026-12-26). Such a side is a
/// small table with its two ends, the least first, in the style of the
/// table a free side has.
///
/// - The panel comes from 17 mm to 19 mm thick, and its width is the
///   part's own. The Top takes the panel as it comes, so it has no
///   `thickness` key. The measured top was found to be 18.5 mm, which is
///   inside the range, and has the key.
/// - The strip comes from 125 mm to 5 in wide. 5 in is 127 mm, on the
///   1/64 in grid, so that end is written in inches and the other, which is
///   not on the grid, in millimetres. The Edging takes the strip as it
///   comes and has neither key.
/// - None of the other lengths is a multiple of 127 mm, so each is written
///   in millimetres, and nothing is written `0 in`.
/// - The colour 226, 201, 160 is e2, c9, a0: 14 x 16 + 2, 12 x 16 + 9,
///   10 x 16.
const GOLDEN_RANGE: &str = r##"kerf = 4
units = "millimetres"
default_species = "birch-ply"
saw_kerf = "1/8 in"
allow_saw_kerf = true

[[species]]
key = "birch-ply"
name = "Birch plywood"
kind = "panel"
colour = "#e2c9a0"

[[stock]]
key = "panel"
name = "Panel"
category = "sheet"
width = { suggested = "600 mm", most = "1200 mm" }
thickness = { least = "17 mm", most = "19 mm" }
suggested_length = "600 mm"
lengths = ["2400 mm"]
grain = "along-length"
species = ["birch-ply"]
source = "made up for the tests"

[[stock]]
key = "strip"
name = "Strip"
category = "other"
width = { least = "125 mm", most = "5 in" }
thickness = "30 mm"
suggested_length = "600 mm"
lengths = []
grain = "along-length"
species = []
source = ""

[[layer]]
id = 1
name = "Top"
visibility = "shown"
locked = false

[[part]]
id = 1
name = "Top"
stock = "panel"
species = "birch-ply"
layer = 1
length = "1500 mm"
width = "600 mm"
at = ["0 in", "0 in", "0 in"]
facing = ["+x", "+y"]

[[part]]
id = 2
name = "Measured top"
stock = "panel"
species = "birch-ply"
layer = 1
length = "1500 mm"
width = "600 mm"
thickness = "18.5 mm"
at = ["700 mm", "0 in", "0 in"]
facing = ["+x", "+y"]

[[part]]
id = 3
name = "Edging"
stock = "strip"
species = "birch-ply"
layer = 1
length = "1500 mm"
at = ["0 in", "700 mm", "0 in"]
facing = ["+x", "+y"]
"##;

/// The document that [`GOLDEN_RANGE`] holds, built by commands.
fn golden_range_document() -> Document {
    let mut document = Document::empty(Units::Millimetres, birch_ply(), "Top").unwrap();
    let (panel, strip) = (panel(), strip());
    for (at, stock) in [&panel, &strip].into_iter().enumerate() {
        document
            .apply(Command::AddStock {
                stock: stock.clone(),
                at,
            })
            .unwrap();
    }
    for (number, name, stock, at) in [
        (1, "Top", &panel, [0, 0, 0]),
        (2, "Measured top", &panel, [700, 0, 0]),
        (3, "Edging", &strip, [0, 700, 0]),
    ] {
        let part = Part::of_stock(
            PartId::new(number),
            name,
            stock,
            SpeciesId::new("birch-ply"),
            LayerId::new(1),
            Placement::at(Point3::new(mm(at[0]), mm(at[1]), mm(at[2]))),
        );
        let add = Command::add_part(&document, part);
        document.apply(add).unwrap();
        document
            .apply(Command::SetLength {
                part: PartId::new(number),
                length: mm(1500),
            })
            .unwrap();
    }
    // 18.5 mm is 18,500,000 nm.
    document
        .apply(Command::SetSizing {
            part: PartId::new(2),
            side: Side::Thickness,
            sizing: Sizing::Own(Length::from_nm(18_500_000)),
        })
        .unwrap();
    document
}

#[test]
fn a_side_that_comes_within_a_range_is_written_as_this_exact_text() {
    assert_eq!(to_text(&golden_range_document()), GOLDEN_RANGE);
}

/// The text reads as the document it was written from, with each kind of
/// side where it was: a range is not read as its least alone, and its two
/// ends are not changed about.
#[test]
fn the_text_of_a_range_reads_as_the_document_it_was_written_from() {
    let opened = from_text(GOLDEN_RANGE).unwrap();
    assert_eq!(opened, golden_range_document());
    assert_eq!(to_text(&opened), GOLDEN_RANGE);

    let panel = opened.stock(&StockId::new("panel")).unwrap();
    assert_eq!(
        panel.thickness,
        Dimension::Range {
            least: mm(17),
            most: mm(19),
        }
    );
    assert_eq!(
        panel.width,
        Dimension::Free {
            suggested: mm(600),
            most: Some(mm(1200)),
        }
    );
    let strip = opened.stock(&StockId::new("strip")).unwrap();
    assert_eq!(
        strip.width,
        Dimension::Range {
            least: mm(125),
            // 5 in = 5 x 25,400,000 nm = 127 mm.
            most: Length::from_nm(127_000_000),
        }
    );
    assert_eq!(strip.thickness, Dimension::Fixed(mm(30)));

    // A part that takes such stock as it comes is as large as the least,
    // and one with a size of its own keeps it.
    let thick = |number: u64| opened.size_of(PartId::new(number)).unwrap().thickness;
    assert_eq!(thick(1), mm(17));
    assert_eq!(thick(2), Length::from_nm(18_500_000));
    assert_eq!(opened.size_of(PartId::new(3)).unwrap().width, mm(125));
    assert_eq!(
        opened.part(PartId::new(1)).unwrap().thickness,
        Sizing::Stock
    );
}

#[test]
fn the_names_a_file_goes_by_are_fixed() {
    assert_eq!(EXTENSION, "kerf");
    assert_eq!(MIME_TYPE, "application/x-kerf");
    // Format 4 since a part's group came into the file
    // (`docs/adr/0018-groups-and-what-the-view-leaves-out.md`).
    assert_eq!(FORMAT, 4);
    // The format's number is the first thing in a file.
    assert!(GOLDEN.starts_with("kerf = 4\n"));
}

// ---------------------------------------------------------------------------
// Saved and opened again
// ---------------------------------------------------------------------------

fn run(editor: &mut Editor, command: Command) {
    assert!(
        editor.run("step", command).unwrap(),
        "the step changed nothing"
    );
}

fn add_part(editor: &mut Editor, part: Part) {
    let add = Command::add_part(editor.document(), part);
    run(editor, add);
}

/// The document in `tests/files/format-1.kerf`, built by commands: three
/// species, three kinds of stock (one with a free side, one with both
/// free), three layers (one hidden and locked, one ghosted), and four
/// parts: square and at a free angle, with and without sizes of their own,
/// at places on both sides of the origin, with lengths on the inch grid and
/// off it.
fn sample() -> Editor {
    let mut editor = Editor::new(Document::empty(Units::Millimetres, pine(), "Frame").unwrap());
    let (frame, top, notes) = (LayerId::new(1), LayerId::new(2), LayerId::new(5));
    let (plank, sheet, block) = (plank(&["pine", "oak"]), sheet(), block());

    run(
        &mut editor,
        Command::All(vec![
            Command::AddSpecies {
                species: oak(),
                at: 1,
            },
            Command::AddSpecies {
                species: birch_ply(),
                at: 2,
            },
            Command::SetDefaultSpecies(SpeciesId::new("oak")),
        ]),
    );
    for (at, stock) in [&plank, &sheet, &block].into_iter().enumerate() {
        run(
            &mut editor,
            Command::AddStock {
                stock: stock.clone(),
                at,
            },
        );
    }
    let add = Command::add_layer(editor.document(), Layer::new(top, "Top"));
    run(&mut editor, add);
    let add = Command::add_layer(editor.document(), Layer::new(notes, "Notes"));
    run(&mut editor, add);

    // The Leg: 28 1/2 in is 723,900,000 nm.
    add_part(
        &mut editor,
        Part::of_stock(
            PartId::new(1),
            "Leg",
            &plank,
            SpeciesId::new("oak"),
            frame,
            Placement::default(),
        ),
    );
    run(
        &mut editor,
        Command::SetLength {
            part: PartId::new(1),
            length: Length::from_nm(723_900_000),
        },
    );

    // The Rail: a quarter turn about Z sends its own X along the world's
    // +Y and its own Y along -X. Ripped to 70 mm and planed to 3/4 in,
    // which is 19,050,000 nm.
    add_part(
        &mut editor,
        Part::of_stock(
            PartId::new(2),
            "Rail",
            &plank,
            SpeciesId::new("pine"),
            frame,
            Placement {
                origin: Point3::from_nm(-38_100_000, 100_500_000, 723_900_000),
                orientation: Orientation::from_square(Square::IDENTITY.turned(Axis::Z, 1)),
            },
        ),
    );
    run(
        &mut editor,
        Command::All(vec![
            Command::SetLength {
                part: PartId::new(2),
                length: mm(724),
            },
            Command::SetSizing {
                part: PartId::new(2),
                side: Side::Width,
                sizing: Sizing::Own(mm(70)),
            },
            Command::SetSizing {
                part: PartId::new(2),
                side: Side::Thickness,
                sizing: Sizing::Own(Length::from_nm(19_050_000)),
            },
        ]),
    );

    // The Top: cut from the sheet, so it has a width of its own, and it
    // stands at a free angle: 22.5 degrees about Z, then a millionth of a
    // degree back about X.
    add_part(
        &mut editor,
        Part::of_stock(
            PartId::new(3),
            "Top",
            &sheet,
            SpeciesId::new("birch-ply"),
            top,
            Placement {
                origin: Point3::new(Length::ZERO, Length::ZERO, mm(743)),
                orientation: Orientation::new(
                    Square::new(Direction::plus(Axis::Z), Direction::plus(Axis::X)).unwrap(),
                    [
                        Turn {
                            axis: Axis::Z,
                            angle: degrees(22_500_000),
                        },
                        Turn {
                            axis: Axis::X,
                            angle: degrees(-1),
                        },
                    ],
                ),
            },
        ),
    );
    run(
        &mut editor,
        Command::SetLength {
            part: PartId::new(3),
            length: mm(1500),
        },
    );

    // The glue block: both sides its own, one of them a single nanometre,
    // and a place a nanometre and a 1/64 in (396,875 nm) from the origin.
    add_part(
        &mut editor,
        Part::of_stock(
            PartId::new(7),
            "Glue block",
            &block,
            SpeciesId::new("oak"),
            notes,
            Placement {
                origin: Point3::from_nm(-1, 396_875, -724_000_000),
                orientation: Orientation::from_square(
                    Square::new(Direction::minus(Axis::Z), Direction::minus(Axis::Y)).unwrap(),
                ),
            },
        ),
    );
    run(
        &mut editor,
        Command::SetSizing {
            part: PartId::new(7),
            side: Side::Thickness,
            sizing: Sizing::Own(Length::from_nm(1)),
        },
    );

    // The layers' display states last: a locked layer takes no new part.
    run(
        &mut editor,
        Command::All(vec![
            Command::SetVisibility {
                layer: top,
                visibility: Visibility::Hidden,
            },
            Command::SetLocked {
                layer: top,
                locked: true,
            },
            Command::SetVisibility {
                layer: notes,
                visibility: Visibility::Ghosted,
            },
        ]),
    );
    editor
}

#[test]
fn a_document_saved_and_opened_again_is_the_same_document() {
    for document in [golden_document(), sample().document().clone()] {
        let text = to_text(&document);
        let opened = from_text(&text).unwrap();
        assert_eq!(opened, document);
        assert_eq!(to_text(&opened), text);
    }
}

/// Undoing every step and doing each again ends at the same document, and
/// so at the same bytes. Every state on the way is a document that can be
/// saved and opened again.
#[test]
fn every_state_on_the_way_back_and_forth_can_be_saved_and_opened() {
    let mut editor = sample();
    let finished = to_text(editor.document());
    let mut states = 0;
    while editor.undo().unwrap().is_some() {
        let text = to_text(editor.document());
        assert_eq!(from_text(&text).unwrap(), *editor.document());
        states += 1;
    }
    assert!(states > 10, "only {states} steps were undone");
    while editor.redo().unwrap().is_some() {
        let text = to_text(editor.document());
        assert_eq!(from_text(&text).unwrap(), *editor.document());
    }
    assert_eq!(to_text(editor.document()), finished);
}

/// The path of a file kept beside this test.
fn kept(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("files")
        .join(name)
}

/// The file of format 1 that is kept in the repository opens as the
/// document built above, through the step that brings a file of format 1
/// up to date. The file is as a Kerf of format 1 wrote it, and nothing that
/// format 1 holds has changed since: from the line after its `kerf` line
/// on, it is byte for byte what this Kerf writes for that document after
/// its own `kerf` line.
///
/// (Until format 2 this test held the whole file, `kerf` line and all,
/// against the writer. The writer now writes `kerf = 4`, so the two first
/// lines are each held to their own number and the rest is held as
/// before, but for the saw's two lines, which came with format 3 and which
/// the writer puts after `default_species`.)
#[test]
fn the_kept_file_of_format_1_opens() {
    let path = kept("format-1.kerf");
    let opened = load(&path).unwrap();
    assert_eq!(opened, *sample().document());
    assert!(opened.joints().is_empty(), "format 1 had no joints");
    assert_eq!(opened.saw(), Saw::default(), "format 1 had no saw");

    let whole = fs::read_to_string(&path).unwrap();
    let (notes, written) = whole.split_at(whole.find("\nkerf = ").unwrap() + 1);
    assert!(
        notes
            .lines()
            .all(|line| line.is_empty() || line.starts_with('#')),
        "only comment lines come before the `kerf` line"
    );
    let after_the_number = written
        .strip_prefix("kerf = 1\n")
        .expect("the kept file is of format 1");
    assert_eq!(
        to_text(&opened)
            .replacen(DEFAULT_SAW, "", 1)
            .strip_prefix("kerf = 4\n"),
        Some(after_the_number)
    );

    // A few values, read off the file by eye.
    assert_eq!(opened.units(), Units::Millimetres);
    assert_eq!(opened.default_species(), &SpeciesId::new("oak"));
    assert_eq!(opened.parts().len(), 4);
    let top = opened.part(PartId::new(3)).unwrap();
    assert_eq!(top.width, Sizing::Own(mm(600)));
    assert_eq!(top.thickness, Sizing::Stock);
    assert_eq!(top.placement.orientation.turns().len(), 2);
    let layer = opened.layer(LayerId::new(2)).unwrap();
    assert_eq!((layer.visibility, layer.locked), (Visibility::Hidden, true));
    assert_eq!(
        opened.stock(&StockId::new("sheet")).unwrap().width,
        Dimension::Free {
            suggested: mm(600),
            most: Some(mm(1200)),
        }
    );
}

/// A folder of one test's own, removed when the test ends.
struct TestFolder(PathBuf);

impl TestFolder {
    fn new(test: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("kerf-io-project-{}-{test}", std::process::id()));
        // Left over from a run that was killed.
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_saved_file_is_whole_and_opens_as_the_document() {
    let folder = TestFolder::new("save");
    let path = folder.0.join("bench.kerf");
    let document = sample().document().clone();
    save(&path, &document).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), to_text(&document));
    assert_eq!(load(&path).unwrap(), document);
    assert_eq!(folder.names(), ["bench.kerf"], "nothing is left beside it");
}

#[test]
fn a_save_over_a_file_replaces_it_and_leaves_nothing_beside_it() {
    let folder = TestFolder::new("save-over");
    let path = folder.0.join("bench.kerf");
    save(&path, sample().document()).unwrap();
    save(&path, &golden_document()).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), GOLDEN);
    assert_eq!(folder.names(), ["bench.kerf"]);
}

/// A folder cannot be made into a file, so a save onto a folder that holds
/// something fails on every system. The save says which file, what was
/// there is as it was, and no half-written file is left beside it.
#[test]
fn a_save_that_fails_leaves_what_was_there_and_nothing_beside_it() {
    let folder = TestFolder::new("save-fails");
    let path = folder.0.join("bench.kerf");
    fs::create_dir(&path).unwrap();
    fs::write(path.join("inside.txt"), "kept").unwrap();
    let error = save(&path, &golden_document()).unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with(&format!("cannot write {}: ", path.display())),
        "{error}"
    );
    assert_eq!(folder.names(), ["bench.kerf"]);
    assert_eq!(fs::read_to_string(path.join("inside.txt")).unwrap(), "kept");
}

// ---------------------------------------------------------------------------
// Units
// ---------------------------------------------------------------------------

/// The lines of `one` and `other` that differ, as pairs. Both must have the
/// same number of lines.
fn lines_that_differ<'a>(one: &'a str, other: &'a str) -> Vec<(&'a str, &'a str)> {
    assert_eq!(one.lines().count(), other.lines().count());
    one.lines()
        .zip(other.lines())
        .filter(|(one, other)| one != other)
        .collect()
}

/// `docs/SPEC.md`, section 6.1: "Switching units back and forth leaves the
/// saved file unchanged apart from the setting."
#[test]
fn switching_units_changes_one_line_and_switching_back_changes_nothing() {
    let mut editor = sample();
    let before = to_text(editor.document());
    assert!(before.contains("\nunits = \"millimetres\"\n"));

    run(&mut editor, Command::SetUnits(Units::FractionalInches));
    let inches = to_text(editor.document());
    assert_eq!(
        lines_that_differ(&before, &inches),
        [("units = \"millimetres\"", "units = \"fractional-inches\"")]
    );

    run(&mut editor, Command::SetUnits(Units::DecimalInches));
    let decimal = to_text(editor.document());
    assert_eq!(
        lines_that_differ(&before, &decimal),
        [("units = \"millimetres\"", "units = \"decimal-inches\"")]
    );

    run(&mut editor, Command::SetUnits(Units::Millimetres));
    assert_eq!(to_text(editor.document()), before, "byte for byte");
}

#[test]
fn undoing_a_change_of_units_gives_the_same_bytes_too() {
    let mut editor = Editor::new(golden_document());
    run(&mut editor, Command::SetUnits(Units::Millimetres));
    assert_eq!(
        lines_that_differ(GOLDEN, &to_text(editor.document())),
        [("units = \"fractional-inches\"", "units = \"millimetres\"")]
    );
    editor.undo().unwrap();
    assert_eq!(to_text(editor.document()), GOLDEN);
}

// ---------------------------------------------------------------------------
// Documents made by chance
// ---------------------------------------------------------------------------

/// A source of numbers that is the same on every run (`SplitMix64`), so a
/// failure can be found again from its seed.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// A number from 0 up to, and not including, `bound`.
    fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.roll() % u64::try_from(bound).unwrap()).unwrap()
    }

    /// A number from `low` to `high`, both included.
    fn between(&mut self, low: i64, high: i64) -> i64 {
        let span = u64::try_from(high - low + 1).unwrap();
        low + i64::try_from(self.roll() % span).unwrap()
    }

    fn pick<T: Clone>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())].clone()
    }

    fn flip(&mut self) -> bool {
        self.roll().is_multiple_of(2)
    }

    /// A size: more than nothing and at most the largest a document takes.
    /// One in three is on the 1/64 in grid, one in three a whole number of
    /// millimetres, and the rest any number of nanometres.
    fn size(&mut self) -> Length {
        let most = MAX_SIZE.nm();
        Length::from_nm(match self.below(3) {
            0 => self.between(1, most / 396_875) * 396_875,
            1 => self.between(1, most / 1_000_000) * 1_000_000,
            _ => self.between(1, most),
        })
    }

    /// A distance from the origin, on either side of it.
    fn distance(&mut self) -> Length {
        let reach = MAX_REACH.nm();
        Length::from_nm(match self.below(4) {
            0 => 0,
            1 => self.between(-reach / 396_875, reach / 396_875) * 396_875,
            2 => self.between(-reach / 1_000_000, reach / 1_000_000) * 1_000_000,
            _ => self.between(-reach, reach),
        })
    }

    /// A name: letters, signs that TOML gives a meaning to, and letters
    /// from other scripts. No space at either end, as a document asks.
    fn name(&mut self) -> String {
        const ENDS: &[char] = &[
            'a',
            'Z',
            '7',
            '"',
            '\\',
            '\'',
            '#',
            '=',
            '[',
            ']',
            '{',
            '}',
            ',',
            '.',
            '/',
            '-',
            '_',
            '\u{e9}',
            '\u{df}',
            '\u{6728}',
            '\u{1fa9a}',
            '\u{feff}',
            '\u{200b}',
            '\u{ad}',
            '\u{e000}',
            '\u{10ffff}',
        ];
        // Spaces of several kinds, which may only stand inside a name.
        const INSIDE: &[char] = &[' ', '\u{a0}', '\u{2028}', '\u{3000}'];
        let mut name = String::new();
        let length = 1 + self.below(12);
        for at in 0..length {
            let at_an_end = at == 0 || at + 1 == length;
            if !at_an_end && self.below(4) == 0 {
                name.push(self.pick(INSIDE));
            } else {
                name.push(self.pick(ENDS));
            }
        }
        name
    }

    /// A number for a part, a layer or a joint that `taken` does not hold yet: small,
    /// anything, or at the very top of what 64 bits hold.
    fn number(&mut self, taken: &mut Vec<u64>) -> u64 {
        loop {
            let number = match self.below(3) {
                0 => self.roll() % 10,
                1 => self.roll(),
                _ => u64::MAX - self.roll() % 3,
            };
            if !taken.contains(&number) {
                taken.push(number);
                return number;
            }
        }
    }

    fn dimension(&mut self) -> Dimension {
        match self.below(4) {
            0 => Dimension::Fixed(self.size()),
            1 => Dimension::Free {
                suggested: self.size(),
                most: None,
            },
            // A range: two sizes with the smaller as the least. The two may
            // be the same size, which a document allows.
            2 => {
                let (one, other) = (self.size(), self.size());
                Dimension::Range {
                    least: one.min(other),
                    most: one.max(other),
                }
            }
            _ => {
                let (one, other) = (self.size(), self.size());
                Dimension::Free {
                    suggested: one.min(other),
                    most: Some(one.max(other)),
                }
            }
        }
    }

    fn orientation(&mut self) -> Orientation {
        let square = self.pick(&Square::all());
        let turns: Vec<Turn> = (0..self.below(4))
            .map(|_| Turn {
                axis: self.pick(&Axis::ALL),
                // Any angle there is, a millionth of a degree apart.
                angle: degrees(self.between(-179_999_999, 180_000_000)),
            })
            .collect();
        Orientation::new(square, turns)
    }

    /// A count: small, anything, or at the very top of what 32 bits hold.
    fn count(&mut self) -> u32 {
        match self.below(3) {
            0 => u32::try_from(self.below(10)).unwrap(),
            1 => u32::try_from(self.roll() % (1 << 32)).unwrap(),
            _ => u32::MAX - u32::try_from(self.below(3)).unwrap(),
        }
    }

    /// What a joint sets a parameter to: one of the five kinds of value. A
    /// length is nothing, or a size on either side of nothing. A slope
    /// rises and runs by at least 1, as a document asks.
    fn value(&mut self) -> Value {
        match self.below(5) {
            0 => {
                let size = self.size().nm();
                Value::Length(Length::from_nm(match self.below(3) {
                    0 => 0,
                    1 => -size,
                    _ => size,
                }))
            }
            1 => Value::Count(self.count()),
            2 => Value::Toggle(self.flip()),
            3 => Value::Choice(self.name()),
            _ => Value::Slope {
                rise: self.count().max(1),
                run: self.count().max(1),
            },
        }
    }

    /// A way for `one` and `other` to meet, with faces of the sort it
    /// needs: a part is met on a side, a corner is at an end of the part
    /// that receives, a crossing and parts side by side are side to side,
    /// and a splice is end to end.
    fn meeting(&mut self, one: PartId, other: PartId) -> Meeting {
        let ends: Vec<Face> = Face::ALL.into_iter().filter(|face| face.is_end()).collect();
        let sides: Vec<Face> = Face::ALL
            .into_iter()
            .filter(|face| !face.is_end())
            .collect();
        match self.pick(&Arrangement::ALL) {
            Arrangement::Butt => Meeting::Butt {
                meets: Member::new(one, self.pick(&Face::ALL)),
                receives: Member::new(other, self.pick(&sides)),
            },
            Arrangement::Corner => Meeting::Corner {
                meets: Member::new(one, self.pick(&Face::ALL)),
                receives: Member::new(other, self.pick(&sides)),
                end: self.pick(&ends),
            },
            Arrangement::Cross => Meeting::Cross {
                one: Member::new(one, self.pick(&sides)),
                other: Member::new(other, self.pick(&sides)),
            },
            Arrangement::Splice => Meeting::Splice {
                one: Member::new(one, self.pick(&ends)),
                other: Member::new(other, self.pick(&ends)),
            },
            Arrangement::EdgeToEdge => Meeting::EdgeToEdge {
                one: Member::new(one, self.pick(&sides)),
                other: Member::new(other, self.pick(&sides)),
            },
        }
    }

    /// Up to three joints between `parts`, no two between the same two
    /// parts, as a document asks. A joint's kind and the keys of what it
    /// sets are names made by chance: no Kerf knows them, and the file
    /// keeps them all the same.
    fn joints(&mut self, parts: &[PartId]) -> Vec<Joint> {
        let mut joints: Vec<Joint> = Vec::new();
        let mut numbers = Vec::new();
        if parts.len() < 2 {
            return joints;
        }
        for _ in 0..self.below(4) {
            let first = self.below(parts.len());
            let second = (first + 1 + self.below(parts.len() - 1)) % parts.len();
            let (one, other) = (parts[first], parts[second]);
            let joined_already = joints.iter().any(|joint| {
                let pair = joint.meeting.parts();
                pair == [one, other] || pair == [other, one]
            });
            if joined_already {
                continue;
            }
            let mut settings: Vec<Setting> = Vec::new();
            for _ in 0..self.below(6) {
                let key = self.name();
                // A joint sets a parameter once.
                if settings.iter().all(|earlier| earlier.key != key) {
                    settings.push(Setting::new(key, self.value()));
                }
            }
            joints.push(Joint {
                id: JointId::new(self.number(&mut numbers)),
                kind: self.name(),
                // A kind's rules are numbered from 1.
                rules: self.count().max(1),
                meeting: self.meeting(one, other),
                settings,
            });
        }
        joints
    }

    /// A document with up to three of each thing, every value made by
    /// chance.
    fn document(&mut self) -> Document {
        let species: Vec<Species> = (0..1 + self.below(3))
            .map(|index| Species {
                id: SpeciesId::new(format!("{index}{}", self.name())),
                name: self.name(),
                kind: self.pick(&[
                    SpeciesKind::Softwood,
                    SpeciesKind::Hardwood,
                    SpeciesKind::Panel,
                ]),
                colour: Colour::new(
                    u8::try_from(self.below(256)).unwrap(),
                    u8::try_from(self.below(256)).unwrap(),
                    u8::try_from(self.below(256)).unwrap(),
                ),
            })
            .collect();
        let species_keys: Vec<SpeciesId> = species.iter().map(|one| one.id.clone()).collect();

        let stock: Vec<Stock> = (0..self.below(4))
            .map(|index| {
                let mut lengths: Vec<Length> = (0..self.below(4)).map(|_| self.size()).collect();
                lengths.sort_unstable();
                lengths.dedup();
                Stock {
                    id: StockId::new(format!("{index}{}", self.name())),
                    name: self.name(),
                    category: self.pick(&[
                        Category::Board,
                        Category::Dimension,
                        Category::Timber,
                        Category::Hardwood,
                        Category::Sheet,
                        Category::Other,
                    ]),
                    width: self.dimension(),
                    thickness: self.dimension(),
                    suggested_length: self.size(),
                    lengths,
                    grain: self.pick(&[Grain::AlongLength, Grain::None]),
                    species: (0..self.below(3))
                        .map(|_| self.pick(&species_keys))
                        .collect(),
                    // A source may be empty and may have spaces at its ends.
                    source: match self.below(3) {
                        0 => String::new(),
                        1 => format!(" {} ", self.name()),
                        _ => self.name(),
                    },
                    rough_thickness: None,
                }
            })
            .collect();

        let mut layer_numbers = Vec::new();
        let mut part_numbers = Vec::new();
        let layer_count = 1 + self.below(3);
        let layer_ids: Vec<LayerId> = (0..layer_count)
            .map(|_| LayerId::new(self.number(&mut layer_numbers)))
            .collect();
        let part_count = if stock.is_empty() { 0 } else { self.below(6) };
        let part_ids: Vec<PartId> = (0..part_count)
            .map(|_| PartId::new(self.number(&mut part_numbers)))
            .collect();

        let layers: Vec<Layer> = layer_ids
            .iter()
            .map(|id| Layer {
                id: *id,
                name: self.name(),
                visibility: self.pick(&[
                    Visibility::Shown,
                    Visibility::Ghosted,
                    Visibility::Hidden,
                ]),
                locked: self.flip(),
            })
            .collect();

        let mut parts: Vec<Part> = part_ids
            .iter()
            .map(|id| {
                let cut_from = self.pick(&stock);
                // A side the stock leaves free must be the part's own. A
                // side it settles, at one size or within a range, may be
                // either.
                let mut sizing = |dimension: Dimension| match dimension {
                    Dimension::Fixed(_) | Dimension::Range { .. } if self.flip() => Sizing::Stock,
                    _ => Sizing::Own(self.size()),
                };
                let (width, thickness) = (sizing(cut_from.width), sizing(cut_from.thickness));
                Part {
                    id: *id,
                    name: self.name(),
                    stock: cut_from.id,
                    species: self.pick(&species_keys),
                    layer: self.pick(&layer_ids),
                    length: self.size(),
                    width,
                    thickness,
                    placement: Placement {
                        origin: Point3::new(self.distance(), self.distance(), self.distance()),
                        orientation: self.orientation(),
                    },
                    group: None,
                }
            })
            .collect();

        let units = self.pick(&Units::ALL);
        let default_species = self.pick(&species_keys);
        // The joints are made last, so that everything else in the document
        // of a seed is what it was before a document held joints.
        let joints = self.joints(&part_ids);
        // The groups after the joints, for the same reason. Two numbers,
        // each small, anything, or at the very top of what 64 bits hold,
        // and each part in neither or in one of them, so that a group
        // often has several parts and a document often has two groups.
        let mut group_numbers = Vec::new();
        let groups = [
            GroupId::new(self.number(&mut group_numbers)),
            GroupId::new(self.number(&mut group_numbers)),
        ];
        for part in &mut parts {
            part.group = match self.below(3) {
                0 => None,
                1 => Some(groups[0]),
                _ => Some(groups[1]),
            };
        }

        Document::new(Contents {
            units,
            default_species,
            stock,
            species,
            layers,
            parts,
            joints,
            saw: kerf_core::Saw::default(),
        })
        .expect("the document made by chance is in order")
    }
}

/// Five hundred documents made by chance, each written and read back. What
/// is read is the document that was written, and writing it again gives the
/// same bytes.
#[test]
fn documents_made_by_chance_are_saved_and_opened_as_themselves() {
    let (mut parts, mut turned, mut large_numbers) = (0, 0, 0);
    let (mut ranges, mut taken_as_it_comes) = (0, 0);
    for seed in 0..500 {
        let document = Dice(seed).document();
        let text = to_text(&document);
        let opened = match from_text(&text) {
            Ok(opened) => opened,
            Err(error) => panic!("seed {seed}: {error}\n{text}"),
        };
        assert_eq!(opened, document, "seed {seed}:\n{text}");
        assert_eq!(to_text(&opened), text, "seed {seed}");

        let ranged = |side: Dimension| matches!(side, Dimension::Range { .. });
        ranges += document
            .all_stock()
            .iter()
            .flat_map(|stock| [stock.width, stock.thickness])
            .filter(|side| ranged(*side))
            .count();
        taken_as_it_comes += document
            .parts()
            .iter()
            .filter(|part| {
                let stock = document.stock(&part.stock).unwrap();
                (ranged(stock.width) && part.width == Sizing::Stock)
                    || (ranged(stock.thickness) && part.thickness == Sizing::Stock)
            })
            .count();
        parts += document.parts().len();
        turned += document
            .parts()
            .iter()
            .filter(|part| !part.placement.orientation.turns().is_empty())
            .count();
        large_numbers += document
            .parts()
            .iter()
            .filter(|part| i64::try_from(part.id.get()).is_err())
            .count();
    }
    // The dice did reach the cases this test is for.
    assert!(parts > 500, "{parts} parts");
    assert!(turned > 100, "{turned} parts at a free angle");
    assert!(
        large_numbers > 50,
        "{large_numbers} parts with a number past 63 bits"
    );
    assert!(ranges > 100, "{ranges} sides that come within a range");
    assert!(
        taken_as_it_comes > 50,
        "{taken_as_it_comes} parts that take a range as it comes"
    );
}

/// The same five hundred documents, for their joints: each joint that is
/// written is read back, with its two members, and what it sets in the
/// order it was set.
///
/// How many joints the dice should make, by hand, so that the counts below
/// are not taken from a run. One document in four has no stock and so no
/// parts. The rest have 0 to 5 parts, and four of those six counts are two
/// or more: 500 x 3/4 x 4/6 = 250 documents can hold a joint. Each tries 0
/// to 3, so 1.5 on average, 375 tries in all, and some fall on two parts
/// that are joined already: of two parts there is one pair, of three there
/// are three. Rather more than 250 joints are left. A joint sets 0 to 5
/// values, 2.5 on average, so there are some 600 settings, a fifth of them
/// of each kind of value, and a fifth of the joints are of each way of
/// meeting. The counts asked for below are well under those.
#[test]
fn joints_made_by_chance_are_saved_and_opened_as_they_were() {
    let (mut joints, mut settings, mut large_numbers) = (0, 0, 0);
    let (mut below_zero, mut bare_keys, mut quoted_keys) = (0, 0, 0);
    let mut meetings = [0; 5];
    let mut values = [0; 5];
    for seed in 0..500 {
        let document = Dice(seed).document();
        let text = to_text(&document);
        let opened = match from_text(&text) {
            Ok(opened) => opened,
            Err(error) => panic!("seed {seed}: {error}\n{text}"),
        };
        assert_eq!(opened.joints(), document.joints(), "seed {seed}:\n{text}");
        // One `[[joint]]` line for each joint, and no joint lost or made.
        assert_eq!(
            text.lines().filter(|line| *line == "[[joint]]").count(),
            document.joints().len(),
            "seed {seed}:\n{text}"
        );

        for joint in document.joints() {
            joints += 1;
            large_numbers += usize::from(i64::try_from(joint.id.get()).is_err());
            let arrangement = joint.meeting.arrangement();
            meetings[Arrangement::ALL
                .iter()
                .position(|one| *one == arrangement)
                .unwrap()] += 1;
            for setting in &joint.settings {
                settings += 1;
                let bare = setting
                    .key
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
                if bare {
                    bare_keys += 1;
                } else {
                    quoted_keys += 1;
                }
                values[match setting.value {
                    Value::Length(length) => {
                        below_zero += usize::from(length.nm() < 0);
                        0
                    }
                    Value::Count(_) => 1,
                    Value::Toggle(_) => 2,
                    Value::Choice(_) => 3,
                    Value::Slope { .. } => 4,
                }] += 1;
            }
        }
    }
    // The dice did reach the cases this test is for.
    assert!(joints > 200, "{joints} joints");
    assert!(settings > 400, "{settings} settings");
    assert!(
        meetings.iter().all(|count| *count > 25),
        "joints by their way of meeting: {meetings:?}"
    );
    assert!(
        values.iter().all(|count| *count > 80),
        "settings by their kind of value: {values:?}"
    );
    assert!(below_zero > 15, "{below_zero} lengths below zero");
    assert!(
        large_numbers > 40,
        "{large_numbers} joints with a number past 63 bits"
    );
    assert!(bare_keys > 3, "{bare_keys} keys that stand bare");
    assert!(quoted_keys > 300, "{quoted_keys} keys in double quotes");
}

/// The same five hundred documents, for their groups: each part is read
/// back in the group it was in, or in none, and the file has one `group`
/// line for each part in a group and none for the others.
///
/// How many the dice should make, by hand. One document in four has no
/// stock and so no parts; the other 375 have 0 to 5, some 62.5 documents
/// of each count, 2.5 parts on average, so some 940 parts in all. Each
/// part is in no group, the first or the second, a third each, so some 625
/// parts are in a group. A group's number is past 63 bits one time in two
/// (the very top of 64 bits one time in three, and any number one time in
/// three, half of which is past 63 bits), so some 310 of those parts.
///
/// A document of n parts has no group of two or more only when each group
/// has at most one part. Counting the ways (none, one in the first, one
/// in the second, one in each) out of 3^n: for 2 parts 7 of 9, for 3 parts
/// 1 + 3 + 3 + 6 = 13 of 27, for 4 parts 1 + 4 + 4 + 12 = 21 of 81, for 5
/// parts 1 + 5 + 5 + 20 = 31 of 243. So a group of two or more is in
/// 62.5 x (2/9 + 14/27 + 60/81 + 212/243) = 62.5 x 2.35 = some 147
/// documents. Both groups are in use with the chance 1 - 2 x (2/3)^n +
/// (1/3)^n: 2/9, 12/27, 50/81 and 180/243 for 2 to 5 parts, in 62.5 x 2.02
/// = some 126 documents. The counts asked for below are well under those.
#[test]
fn groups_made_by_chance_are_saved_and_opened_as_they_were() {
    let (mut grouped, mut large_numbers, mut shared, mut two_groups) = (0, 0, 0, 0);
    for seed in 0..500 {
        let document = Dice(seed).document();
        let text = to_text(&document);
        let opened = match from_text(&text) {
            Ok(opened) => opened,
            Err(error) => panic!("seed {seed}: {error}\n{text}"),
        };
        let groups_of = |document: &Document| -> Vec<(PartId, Option<GroupId>)> {
            document
                .parts()
                .iter()
                .map(|part| (part.id, part.group))
                .collect()
        };
        assert_eq!(
            groups_of(&opened),
            groups_of(&document),
            "seed {seed}:\n{text}"
        );
        let in_a_group: Vec<GroupId> = document
            .parts()
            .iter()
            .filter_map(|part| part.group)
            .collect();
        assert_eq!(
            text.lines()
                .filter(|line| line.starts_with("group = "))
                .count(),
            in_a_group.len(),
            "seed {seed}:\n{text}"
        );

        grouped += in_a_group.len();
        large_numbers += in_a_group
            .iter()
            .filter(|group| i64::try_from(group.get()).is_err())
            .count();
        let mut numbers = in_a_group.clone();
        numbers.sort_unstable();
        numbers.dedup();
        two_groups += usize::from(numbers.len() == 2);
        shared += usize::from(
            numbers
                .iter()
                .any(|group| opened.group_members(*group).count() >= 2),
        );
    }
    // The dice did reach the cases this test is for.
    assert!(grouped > 400, "{grouped} parts in a group");
    assert!(
        large_numbers > 150,
        "{large_numbers} parts in a group whose number is past 63 bits"
    );
    assert!(
        shared > 100,
        "{shared} documents with a group of two or more"
    );
    assert!(two_groups > 75, "{two_groups} documents with two groups");
}

/// A part's number may be anything 64 bits hold. 18,446,744,073,709,551,615
/// is the largest, twice what a TOML number is promised to hold and one
/// more. It is written as it is and read back.
#[test]
fn the_largest_part_number_is_saved_and_opened() {
    let mut contents = golden_document().contents().clone();
    contents.parts[0].id = PartId::new(u64::MAX);
    contents.layers[0].id = LayerId::new(u64::MAX - 1);
    for part in &mut contents.parts {
        part.layer = LayerId::new(u64::MAX - 1);
    }
    let document = Document::new(contents).unwrap();
    let text = to_text(&document);
    assert!(text.contains("\nid = 18446744073709551615\n"), "{text}");
    assert!(text.contains("\nlayer = 18446744073709551614\n"), "{text}");
    assert_eq!(from_text(&text).unwrap(), document);
}
