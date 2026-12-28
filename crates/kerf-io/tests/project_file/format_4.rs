// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What format 4 added: a part's group
//! (`docs/adr/0018-groups-and-what-the-view-leaves-out.md`).
//!
//! - A `[[part]]` in a group holds `group = 1` straight after its `layer`,
//!   a whole number as its `layer` is. A part in no group has no `group`.
//! - A file of format 3 has no group. It opens with no part in one, and is
//!   written back as format 4 with nothing else changed. A file of format
//!   3, 2 or 1 that holds a `group` was not written by any Kerf, and is
//!   refused for it.
//! - A group's number that is not a whole number from 0 to what 64 bits
//!   hold is refused with its line, in Kerf's words.
//! - The two samples as they stood in format 3 are kept under
//!   `tests/files/`, and each opens as today's sample.

use std::fs;
use std::path::Path;

use kerf_core::{
    Command, Document, GroupId, LayerId, Length, Part, PartId, Placement, Point3, SpeciesId, Units,
};
use kerf_io::{Fault, from_text, load, to_text};

use super::refused::{fault, in_a, message};
use super::{DEFAULT_SAW, GOLDEN, golden_document, in_format, kept, mm, pine, plank};

/// A small project in which two parts are in group 1, one in group 2 and
/// one in none, written out by hand as its file must be.
///
/// - The settings, the species, the stock and the layer are [`GOLDEN`]'s,
///   lines 1 to 30.
/// - Each `[[part]]` takes ten lines and a blank one, or nine where it has
///   no `group`: the legs start on lines 31 and 42, the drawer front on 53
///   and the shelf on 64. Each `group` is the sixth line of its part: 37,
///   48 and 59.
/// - 28 1/2 in is 723,900,000 nm, on the 1/64 in grid, so it is written in
///   inches. 500 mm, 400 mm, 200 mm, 100 mm and 50 mm are not multiples of
///   127 mm (5 in), so none is on that grid, and each is written in
///   millimetres.
const GROUPED: &str = r##"kerf = 4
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
name = "Left leg"
stock = "plank"
species = "pine"
layer = 1
group = 1
length = "28 1/2 in"
at = ["0 in", "0 in", "0 in"]
facing = ["+x", "+y"]

[[part]]
id = 2
name = "Right leg"
stock = "plank"
species = "pine"
layer = 1
group = 1
length = "28 1/2 in"
at = ["500 mm", "0 in", "0 in"]
facing = ["+x", "+y"]

[[part]]
id = 3
name = "Drawer front"
stock = "plank"
species = "pine"
layer = 1
group = 2
length = "400 mm"
at = ["50 mm", "0 in", "200 mm"]
facing = ["+x", "+y"]

[[part]]
id = 4
name = "Shelf"
stock = "plank"
species = "pine"
layer = 1
length = "500 mm"
at = ["0 in", "0 in", "100 mm"]
facing = ["+x", "+y"]
"##;

/// The document [`GROUPED`] holds, built by commands as the app builds
/// one: the four parts added, then the legs grouped in one step and the
/// drawer front in another, as the window's Group does.
fn grouped_document() -> Document {
    let mut document = Document::empty(Units::FractionalInches, pine(), "Frame").unwrap();
    let stock = plank(&["pine"]);
    document
        .apply(Command::AddStock {
            stock: stock.clone(),
            at: 0,
        })
        .unwrap();
    for (number, name, long, x, z) in [
        (
            1,
            "Left leg",
            Length::from_nm(723_900_000),
            Length::ZERO,
            Length::ZERO,
        ),
        (
            2,
            "Right leg",
            Length::from_nm(723_900_000),
            mm(500),
            Length::ZERO,
        ),
        (3, "Drawer front", mm(400), mm(50), mm(200)),
        (4, "Shelf", mm(500), Length::ZERO, mm(100)),
    ] {
        let mut part = Part::of_stock(
            PartId::new(number),
            name,
            &stock,
            SpeciesId::new("pine"),
            LayerId::new(1),
            Placement::at(Point3::new(x, Length::ZERO, z)),
        );
        part.length = long;
        let add = Command::add_part(&document, part);
        document.apply(add).unwrap();
    }
    let group = |parts: &[u64], number: u64| {
        Command::All(
            parts
                .iter()
                .map(|part| Command::SetGroup {
                    part: PartId::new(*part),
                    group: Some(GroupId::new(number)),
                })
                .collect(),
        )
    };
    document.apply(group(&[1, 2], 1)).unwrap();
    document.apply(group(&[3], 2)).unwrap();
    document
}

/// The parts' numbers in `group`, in the document's order.
fn members(document: &Document, group: u64) -> Vec<u64> {
    document
        .group_members(GroupId::new(group))
        .map(|part| part.id.get())
        .collect()
}

/// [`GROUPED`] with `from`, which it holds exactly once, replaced by `to`.
fn grouped_with(from: &str, to: &str) -> String {
    assert_eq!(GROUPED.matches(from).count(), 1, "{from:?}");
    GROUPED.replacen(from, to, 1)
}

/// [`GROUPED`] with the first `group = 1`, the left leg's on line 37,
/// replaced by `group = <written>`.
fn first_group(written: &str) -> String {
    GROUPED.replacen("group = 1\n", &format!("group = {written}\n"), 1)
}

/// The line numbers above, checked against the text.
#[test]
fn the_lines_of_the_grouped_text_are_where_the_tests_say() {
    let lines: Vec<&str> = GROUPED.lines().collect();
    let line = |number: usize| lines[number - 1];
    for start in [31, 42, 53, 64] {
        assert_eq!(line(start), "[[part]]", "{start}");
    }
    assert_eq!(line(37), "group = 1");
    assert_eq!(line(48), "group = 1");
    assert_eq!(line(59), "group = 2");
    assert_eq!(line(36), "layer = 1");
    assert_eq!(lines.len(), 72);
    assert!(GROUPED.starts_with(&GOLDEN[..GOLDEN.find("[[part]]").unwrap()]));
}

#[test]
fn a_part_in_a_group_is_written_with_its_group_straight_after_its_layer() {
    assert_eq!(to_text(&grouped_document()), GROUPED);
}

/// The text opens to the two legs in group 1, the drawer front alone in
/// group 2 and the shelf in none, and is written back as the same text.
#[test]
fn the_grouped_text_opens_to_its_groups_and_is_written_back_the_same() {
    let opened = from_text(GROUPED).unwrap();
    assert_eq!(opened, grouped_document());
    assert_eq!(members(&opened, 1), [1, 2]);
    assert_eq!(members(&opened, 2), [3]);
    assert_eq!(opened.part(PartId::new(4)).unwrap().group, None);
    // Two numbers are in use, and the next is one past the highest.
    assert_eq!(opened.next_group_id(), GroupId::new(3));
    assert_eq!(to_text(&opened), GROUPED);
}

/// A part in no group has no `group` line, and a project with no groups
/// has none at all.
#[test]
fn a_part_in_no_group_has_no_group_line() {
    assert!(!GOLDEN.contains("group"), "{GOLDEN}");
    assert_eq!(GROUPED.matches("\ngroup = ").count(), 3);
}

/// 0 and the largest number 64 bits hold, 18,446,744,073,709,551,615, are
/// each a group's number: `kerf-core` takes any number for a group, so the
/// file takes any that a document can hold, as it does for a part's own
/// number. Each opens and is written back as it is.
#[test]
fn a_group_of_0_and_the_largest_group_open_and_are_written_back() {
    for number in [0, u64::MAX] {
        let text = first_group(&number.to_string());
        let opened = from_text(&text).unwrap();
        assert_eq!(members(&opened, number), [1], "{number}");
        assert_eq!(members(&opened, 1), [2], "{number}");
        assert_eq!(to_text(&opened), text);
    }
    assert!(first_group(&u64::MAX.to_string()).contains("\ngroup = 18446744073709551615\n"));
}

// ---------------------------------------------------------------------------
// A file of an older format
// ---------------------------------------------------------------------------

/// A file of format 3 has no group, and opens with no part in one. Nothing
/// else it holds changed: written again, it is the same file under the
/// number 4. So is a file of format 2 or 1, with the saw a new project
/// starts with.
#[test]
fn a_file_of_format_3_2_or_1_opens_and_is_written_back_as_format_4() {
    for number in [3, 2, 1] {
        let old = in_format(GOLDEN, number);
        assert!(old.starts_with(&format!("kerf = {number}\n")), "{old}");
        let opened = from_text(&old).unwrap();
        assert_eq!(opened, golden_document(), "format {number}");
        assert!(
            opened.parts().iter().all(|part| part.group.is_none()),
            "format {number}"
        );
        assert_eq!(to_text(&opened), GOLDEN, "format {number}");
    }
}

/// No Kerf before format 4 wrote a group, so a file that says it is older
/// and holds one was put together by hand or by a merge. It is refused for
/// the first `group` in the text, which names the format it came with, and
/// is not opened as if its first line had said `kerf = 4`.
#[test]
fn a_file_of_an_older_format_that_holds_a_group_is_refused_with_its_line() {
    let old = grouped_with("kerf = 4\n", "kerf = 3\n");
    assert_eq!(
        fault(&old),
        Fault::CameLater {
            place: in_a("part", 37, "group"),
            format: 4,
        }
    );
    assert_eq!(
        message(&old),
        "cannot open the project: line 37: `group` of a [[part]] came with format 4, and the \
         file's `kerf` line says it is older: a file that holds it starts with `kerf = 4`"
    );

    // Formats 2 and 1 have no saw, so two lines fewer: the first group is
    // on line 35.
    for number in ["kerf = 2\n", "kerf = 1\n"] {
        let older = grouped_with(DEFAULT_SAW, "").replacen("kerf = 4\n", number, 1);
        assert_eq!(
            fault(&older),
            Fault::CameLater {
                place: in_a("part", 35, "group"),
                format: 4,
            },
            "{number}"
        );
    }

    // The first in the text is named: with the legs' two lines gone, the
    // drawer front's, two lines up from 59, on line 57.
    let later = old.replacen("group = 1\n", "", 2);
    assert_eq!(
        fault(&later),
        Fault::CameLater {
            place: in_a("part", 57, "group"),
            format: 4,
        }
    );
}

// ---------------------------------------------------------------------------
// A group's number that does not read
// ---------------------------------------------------------------------------

/// Below zero, and past what 64 bits hold (2^64 is
/// 18,446,744,073,709,551,616), each refused with the range a group's
/// number takes, in Kerf's words, with its line.
#[test]
fn a_group_below_zero_or_too_large_is_refused_with_its_line() {
    let fifty_nines = "9".repeat(50);
    for number in [
        "-1",
        "-9223372036854775808",
        "-99999999999999999999",
        "18446744073709551616",
        fifty_nines.as_str(),
    ] {
        assert_eq!(
            fault(&first_group(number)),
            Fault::BadNumber {
                place: in_a("part", 37, "group"),
                found: number.to_owned(),
            },
            "{number}"
        );
    }
    assert_eq!(
        message(&first_group("-1")),
        "cannot open the project: line 37: `group` of a [[part]] is -1, and a number here is a \
         whole number from 0 to 18446744073709551615"
    );
    assert_eq!(
        message(&first_group("18446744073709551616")),
        "cannot open the project: line 37: `group` of a [[part]] is 18446744073709551616, and a \
         number here is a whole number from 0 to 18446744073709551615"
    );
}

/// A value that is not a whole number at all is refused with what it is
/// and what belongs there, in Kerf's words and not the TOML reader's
/// ("invalid type: …").
#[test]
fn a_group_that_is_not_a_whole_number_is_refused_with_its_line() {
    let wanted = "a whole number from 0 to 18446744073709551615";
    for (written, found) in [
        ("\"1\"", "the text \"1\""),
        ("1.5", "the number 1.5"),
        ("1.0", "the number 1.0"),
        ("true", "true"),
        ("[1, 2]", "a list"),
        ("{ id = 1 }", "a table"),
        ("1979-05-27", "the date or time 1979-05-27"),
    ] {
        assert_eq!(
            fault(&first_group(written)),
            Fault::WrongKind {
                place: in_a("part", 37, "group"),
                found: found.to_owned(),
                wanted,
            },
            "{written}"
        );
    }
    assert_eq!(
        message(&first_group("\"one\"")),
        "cannot open the project: line 37: `group` of a [[part]] is the text \"one\", where a \
         whole number from 0 to 18446744073709551615 belongs"
    );
}

// ---------------------------------------------------------------------------
// The samples as they stood in format 3
// ---------------------------------------------------------------------------

/// `tests/files/<name>-format-3.kerf` opens as the document that
/// `samples/<name>.kerf` holds today, with no part in a group, and is
/// written as that sample. From the line after its `kerf` line on it is
/// the sample byte for byte: the step from format 3 changes the number
/// alone.
fn the_kept_sample_of_format_3_opens_as_the_sample_of_today(name: &str) {
    let old_file = kept(&format!("{name}-format-3.kerf"));
    let sample_file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .join("samples")
        .join(format!("{name}.kerf"));
    let old = load(&old_file).unwrap();
    let new = load(&sample_file).unwrap();
    assert_eq!(old, new, "{name}");
    assert!(!old.parts().is_empty(), "{name}");
    assert!(
        old.parts().iter().all(|part| part.group.is_none()),
        "{name}: format 3 had no groups"
    );

    let whole = fs::read_to_string(&old_file).unwrap();
    let (notes, written) = whole.split_at(whole.find("\nkerf = ").unwrap() + 1);
    assert!(
        notes
            .lines()
            .all(|line| line.is_empty() || line.starts_with('#')),
        "{name}: only comment lines come before the `kerf` line"
    );
    let after_the_number = written
        .strip_prefix("kerf = 3\n")
        .expect("the kept file is of format 3");
    let sample = fs::read_to_string(&sample_file).unwrap();
    assert_eq!(
        sample.strip_prefix("kerf = 4\n"),
        Some(after_the_number),
        "{name}"
    );
    assert_eq!(to_text(&old), sample, "{name}");
}

/// The workbench: fifteen parts and twenty joints, read off the kept file
/// by eye.
#[test]
fn the_kept_workbench_of_format_3_opens_as_the_sample_of_today() {
    the_kept_sample_of_format_3_opens_as_the_sample_of_today("workbench");
    let old = load(&kept("workbench-format-3.kerf")).unwrap();
    assert_eq!(old.parts().len(), 15);
    assert_eq!(old.joints().len(), 20);
}

/// The reference bench of milestone 3: 22 parts, read off the kept file
/// by eye, and its two hardwood stocks with their rough thickness.
#[test]
fn the_kept_reference_bench_of_format_3_opens_as_the_sample_of_today() {
    the_kept_sample_of_format_3_opens_as_the_sample_of_today("reference-bench");
    let old = load(&kept("reference-bench-format-3.kerf")).unwrap();
    assert_eq!(old.parts().len(), 22);
    assert_eq!(
        old.all_stock()
            .iter()
            .filter(|stock| stock.rough_thickness.is_some())
            .count(),
        2
    );
}
