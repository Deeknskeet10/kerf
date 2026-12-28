// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What `~` in front of a size means, said once at the foot of a list that
//! shows one.
//!
//! A size is shown in the project's units to the nearest step they write
//! (`kerf_core::units::show`): 1/64 in in fractional inches, 0.0001 in in
//! decimal inches, 0.001 mm in millimetres. Where the size is not a whole
//! number of steps, it is shown as the nearest and marked with `~`. A list
//! that holds such a size says so in one sentence among its notes, the
//! notes that the PDF, the command line and the window all print; a list
//! that holds none does not.
//!
//! The sizes of the reference bench, by hand:
//!
//! - Its plywood comes at 18.65 mm, 0.73425... in: 46.99... sixty-fourths,
//!   so `~47/64"`, and `~0.7343"` to four places; in millimetres it is
//!   exact.
//! - Its 4/4 hardwood is 13/16 in, 20.6375 mm: exact in both inch
//!   settings, and `~20.638 mm` to three places.
//! - Every other size it shows is a whole number of eighths of an inch, and
//!   1/8 in is 3.175 mm, so each is exact in every setting.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kerf_core::{Command, Document, LayerId, Length, Saw, Units};
use kerf_io::from_text;
use kerf_io::shop::table::{self, Layout, Table};
use kerf_io::shop::{Scope, cut_list, plan, shopping_list, words};
use kerf_joints::{Registry, derive};

const SAMPLE: &str = include_str!("../../../samples/reference-bench.kerf");

const FRACTIONAL: Units = Units::FractionalInches;
const DECIMAL: Units = Units::DecimalInches;
const MM: Units = Units::Millimetres;

/// The layer Base of the reference bench: the frame and the shelf, and no
/// hardwood.
const BASE: LayerId = LayerId::new(1);

fn bench_from(text: &str, units: Units, saw: Saw) -> Document {
    let mut document = from_text(text).unwrap();
    document.apply(Command::SetUnits(units)).unwrap();
    document.apply(Command::SetSaw(saw)).unwrap();
    document
}

fn bench(units: Units) -> Document {
    bench_from(SAMPLE, units, Saw::default())
}

/// The cut list, the shopping list and the cutting layout of `scope`, as
/// tables.
fn tables(document: &Document, scope: &Scope) -> (Table, Table, Layout) {
    let derived = derive(document, &Registry::builtin());
    let list = cut_list(document, &derived, scope);
    let made = plan(document, &derived, scope);
    let buy = shopping_list(document, &made);
    (
        table::cut_list(document, &list),
        table::shopping_list(document, &made, &buy),
        table::layout(document, &made, &buy),
    )
}

/// What the sentence says, in each setting, written out by hand: the step
/// each setting rounds to, as that setting writes a length. 1/64 in is
/// 396,875 nm, 0.0001 in is 2,540 nm and 0.001 mm is 1,000 nm, and each is
/// shown exactly.
#[test]
fn what_the_mark_means_in_each_unit_setting() {
    assert_eq!(
        words::rounded_sizes(FRACTIONAL),
        "A size marked ~ is rounded to the nearest 1/64\"."
    );
    assert_eq!(
        words::rounded_sizes(DECIMAL),
        "A size marked ~ is rounded to the nearest 0.0001\"."
    );
    assert_eq!(
        words::rounded_sizes(MM),
        "A size marked ~ is rounded to the nearest 0.001 mm."
    );
}

/// The bench's cut list shows the plywood as `~47/64"` and `~0.7343"`, and
/// the hardwood as `~20.638 mm`, so in each setting it says what the mark
/// means, last, after what it says of hardwood. It is the last line of the
/// list as the command line prints it.
#[test]
fn the_cut_list_of_the_bench_says_what_the_mark_means() {
    for (units, shown) in [
        (FRACTIONAL, "~47/64\""),
        (DECIMAL, "~0.7343\""),
        (MM, "~20.638 mm"),
    ] {
        let (cut, _, _) = tables(&bench(units), &Scope::Project);
        let printed = table::plain_text(&cut);
        assert!(printed.contains(shown), "{printed}");
        assert_eq!(
            cut.notes,
            [
                words::FINISHED_SIZES.to_owned(),
                words::SHEETS_AT_THE_LEAST.to_owned(),
                words::rounded_sizes(units)
            ],
            "{units:?}"
        );
        assert!(
            printed.ends_with(&format!("\n{}", words::rounded_sizes(units))),
            "{printed}"
        );
    }
}

/// The bench's shopping list and layout show only sizes that are whole
/// eighths of an inch, exact in every setting, so neither says a word of
/// the mark. Nor does the cut list of the layer Base in millimetres: its
/// plywood is 18.65 mm exactly, and it has no hardwood. It holds the
/// Shelf, a sheet part, so it says that sheets vary (`shop_sheets.rs`).
#[test]
fn a_list_with_no_rounded_size_does_not_say_what_the_mark_means() {
    for units in [FRACTIONAL, DECIMAL, MM] {
        let (_, buy, laid) = tables(&bench(units), &Scope::Project);
        let sentence = words::rounded_sizes(units);
        assert!(!buy.notes.contains(&sentence), "{units:?}: {:?}", buy.notes);
        assert!(
            !laid.notes.contains(&sentence),
            "{units:?}: {:?}",
            laid.notes
        );
        assert!(!table::plain_text(&buy).contains('~'), "{units:?}");
        assert!(!table::layout_text(&laid).contains('~'), "{units:?}");
    }
    let (cut, _, _) = tables(&bench(MM), &Scope::Layers(vec![BASE]));
    let printed = table::plain_text(&cut);
    assert!(printed.contains("18.65 mm"), "{printed}");
    assert!(!printed.contains('~'), "{printed}");
    // The Shelf is a sheet part, so the list says that sheets vary, and
    // nothing else.
    assert_eq!(cut.notes, [words::SHEETS_AT_THE_LEAST], "{:?}", cut.notes);
}

/// A blade of 3 mm in fractional inches: 3 mm is 3,000,000 / 396,875 =
/// 7.56 sixty-fourths, shown `~1/8"`, and the board of 120 in that holds
/// the Douglas fir aprons keeps 120 - 58 - 58 in less two blades: 101.6 -
/// 6 = 95.6 mm, 240.88 sixty-fourths, shown `~3 49/64"`. The shopping list
/// names the blade at its foot, and the layout names both, so each says
/// what the mark means, last.
#[test]
fn a_metric_blade_in_inches_is_rounded_and_said_to_be() {
    let saw = Saw {
        kerf: Length::from_nm(3_000_000),
        allow_kerf: true,
    };
    let document = bench_from(SAMPLE, FRACTIONAL, saw);
    let (_, buy, laid) = tables(&document, &Scope::Project);
    let sentence = words::rounded_sizes(FRACTIONAL);
    let laid_text = table::layout_text(&laid);
    assert!(laid_text.contains("blade ~1/8\" wide"), "{laid_text}");
    assert!(laid_text.contains("; ~3 49/64\" left over"), "{laid_text}");
    assert_eq!(laid.notes.last(), Some(&sentence));
    assert_eq!(buy.notes.last(), Some(&sentence));
    assert_eq!(
        buy.notes.iter().filter(|note| **note == sentence).count(),
        1
    );
}

/// A `~` that the user typed into a name is not a size the units rounded,
/// and does not bring the sentence: the cut list of the layer Base in
/// millimetres, with the legs named `Leg ~2`, the Douglas fir `~Douglas
/// fir`, the 2x4 `~2x4` and the layer `Base ~`, still says nothing of the
/// mark, and shows each name as it was typed.
#[test]
fn a_mark_in_a_name_is_not_a_rounded_size() {
    let renamed = SAMPLE
        .replace("name = \"Leg\"", "name = \"Leg ~2\"")
        .replace("name = \"Douglas fir\"", "name = \"~Douglas fir\"")
        .replace("name = \"2x4\"", "name = \"~2x4\"")
        .replace("name = \"Base\"", "name = \"Base ~\"");
    let document = bench_from(&renamed, MM, Saw::default());
    let (cut, buy, laid) = tables(&document, &Scope::Layers(vec![BASE]));
    let printed = table::plain_text(&cut);
    for name in ["Leg ~2", "~Douglas fir", "~2x4", "Base ~"] {
        assert!(printed.contains(name), "{name}: {printed}");
    }
    // The Shelf is a sheet part, so the list says that sheets vary, and
    // nothing else.
    assert_eq!(cut.notes, [words::SHEETS_AT_THE_LEAST], "{:?}", cut.notes);
    let sentence = words::rounded_sizes(MM);
    assert!(!buy.notes.contains(&sentence), "{:?}", buy.notes);
    assert!(!laid.notes.contains(&sentence), "{:?}", laid.notes);

    // The same names with a rounded size among the sizes: the hardwood of
    // the whole project, ~20.638 mm. The sentence is there once.
    let (cut, _, _) = tables(&document, &Scope::Project);
    assert_eq!(
        cut.notes,
        [
            words::FINISHED_SIZES.to_owned(),
            words::SHEETS_AT_THE_LEAST.to_owned(),
            sentence
        ]
    );
}
