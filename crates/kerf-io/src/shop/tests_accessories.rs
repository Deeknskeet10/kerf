// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! "Also make" on the cut list and "Hardware" on the shopping list
//! (`docs/adr/0020-what-a-joint-brings-with-it.md`), held to lines written
//! out by hand.
//!
//! The project is [`super::fixings::project`]: three rails each against a
//! post. Joints 1 (parts 1 and 2) and 2 (parts 3 and 4) are made-up
//! fixings, each bringing two dowels 3/8 x 2 and a loose tenon 1/4 x
//! 1 1/2 x 2 in its rail, and a #20 biscuit, a screw 1 1/4 long and a peg
//! 1/4 x 1 3/4 in its post. Joint 3 (parts 5 and 6) never fits, and would
//! have brought a dowel 1/2 x 3. Part 3 is in the layer "Back", every
//! other part in "Parts".
//!
//! So, by hand, for the whole project, by label and then size:
//!
//! - made: loose tenon, 1 from each of joints 1 and 2, in parts 1 and 3:
//!   2. Peg, likewise in parts 2 and 4: 2.
//! - bought: biscuit 2 (parts 2, 4); dowel 2 + 2 = 4 (parts 1, 3); screw
//!   2 (parts 2, 4). Joint 3 does not fit, so no dowel 1/2 x 3 at all.
//!
//! For the layer "Parts" alone (parts 1, 2, 4, 5, 6): joint 2's dowels and
//! loose tenon sit in part 3, which is left out, and its biscuit, screw
//! and peg sit in part 4, which is in. So: loose tenon 1 (part 1), peg 2,
//! biscuit 2, dowel 2 (part 1), screw 2.

use kerf_core::{Command, Document, LayerId, PartId, Units};
use kerf_joints::derive;

use super::fixings::{inch, project, registry};
use super::{
    Accessories, CutList, Plan, Scope, ShoppingList, Size, Source, csv, cut_list, plan,
    shopping_list, table, words,
};

fn lists(document: &Document, scope: &Scope) -> (CutList, Plan, ShoppingList) {
    let derived = derive(document, &registry());
    let list = cut_list(document, &derived, scope);
    let made = plan(document, &derived, scope);
    let shopping = shopping_list(document, &made);
    (list, made, shopping)
}

fn in_units(units: Units) -> Document {
    let mut document = project();
    document.apply(Command::SetUnits(units)).unwrap();
    document
}

fn counted(
    label: &'static str,
    source: Source,
    size: Size,
    count: usize,
    parts: &[u64],
) -> Accessories {
    Accessories {
        label,
        source,
        size,
        count,
        parts: parts.iter().map(|id| PartId::new(*id)).collect(),
    }
}

fn tenon() -> Size {
    Size::Flat {
        width: inch(1, 32),
        thickness: inch(0, 16),
        length: inch(2, 0),
    }
}

fn peg() -> Size {
    Size::Round {
        diameter: inch(0, 16),
        length: inch(1, 48),
    }
}

fn dowel() -> Size {
    Size::Round {
        diameter: inch(0, 24),
        length: inch(2, 0),
    }
}

fn screw() -> Size {
    Size::Long {
        length: inch(1, 16),
    }
}

#[test]
fn the_whole_project_counts_what_its_fitting_joints_bring() {
    let document = project();
    let (list, made, shopping) = lists(&document, &Scope::Project);
    assert_eq!(
        list.also_make,
        [
            counted("loose tenon", Source::Made, tenon(), 2, &[1, 3]),
            counted("peg", Source::Made, peg(), 2, &[2, 4]),
        ]
    );
    let hardware = [
        counted("biscuit", Source::Bought, Size::Named("#20"), 2, &[2, 4]),
        counted("dowel", Source::Bought, dowel(), 4, &[1, 3]),
        counted("screw", Source::Bought, screw(), 2, &[2, 4]),
    ];
    assert_eq!(made.hardware, hardware);
    assert_eq!(shopping.hardware, hardware);
    // They are not parts: the cut list still holds the six parts, and the
    // plan lays out the six and nothing else.
    assert_eq!(list.quantity(), 6);
    let laid: usize = made.unlisted.iter().map(|each| each.pieces.len()).sum();
    assert_eq!(laid, 6);
}

#[test]
fn a_list_of_one_layer_takes_what_sits_in_its_parts() {
    let document = project();
    let (list, made, _) = lists(&document, &Scope::Layers(vec![LayerId::new(1)]));
    assert_eq!(
        list.also_make,
        [
            counted("loose tenon", Source::Made, tenon(), 1, &[1]),
            counted("peg", Source::Made, peg(), 2, &[2, 4]),
        ]
    );
    assert_eq!(
        made.hardware,
        [
            counted("biscuit", Source::Bought, Size::Named("#20"), 2, &[2, 4]),
            counted("dowel", Source::Bought, dowel(), 2, &[1]),
            counted("screw", Source::Bought, screw(), 2, &[2, 4]),
        ]
    );
    // The selection of part 3 alone: its dowels and its loose tenon.
    let (list, made, _) = lists(&document, &Scope::Parts(vec![PartId::new(3)]));
    assert_eq!(
        list.also_make,
        [counted("loose tenon", Source::Made, tenon(), 1, &[3])]
    );
    assert_eq!(
        made.hardware,
        [counted("dowel", Source::Bought, dowel(), 2, &[3])]
    );
    // The misfit's parts alone: nothing, though it would bring a dowel.
    let (list, made, _) = lists(
        &document,
        &Scope::Parts(vec![PartId::new(5), PartId::new(6)]),
    );
    assert!(list.also_make.is_empty());
    assert!(made.hardware.is_empty());
}

/// The cut list's text from "Also make" to its end. Columns: Quantity is
/// 8 wide (its heading), What 11 ("Loose tenon"), Size 26 (`1/4"
/// diameter, 1 3/4" long`: 4 + 10 + 7 + 5), each followed by two spaces;
/// Sits in is last and not padded.
#[test]
fn the_cut_list_says_what_to_make_in_words() {
    let document = project();
    let (list, _, _) = lists(&document, &Scope::Project);
    let text = table::plain_text(&table::cut_list(&document, &list));
    let (_, also) = text.split_once("\n\nAlso make\n").unwrap();
    assert_eq!(
        also,
        concat!(
            "\n",
            "  Quantity  What         Size                        Sits in\n",
            "         2  Loose tenon  1/4\" x 1 1/2\" x 2\"          Rail (part 1), Rail (part 3)\n",
            "         2  Peg          1/4\" diameter, 1 3/4\" long  Post (part 2), Post (part 4)\n",
            "  Make these from offcuts. They are not on the cutting layout, and the wood to buy \
             does not count them.\n",
            "  A flat piece's size is its thickness x width x length, the grain along its length.",
            "\n\nA joint that does not fit brings nothing to these lists: any dowels, screws, \
             pegs or other pieces it needs are left out until it fits."
        )
    );
    // Before it, the parts and their total: six parts, two of them flagged
    // by the joint that does not fit. After it, the list's notes: that
    // such a joint brings nothing, so what it needs is missing above.
    assert!(text.contains("In all: 6 parts\n\nAlso make\n"), "{text}");
    assert!(
        text.ends_with(
            "the grain along its length.\n\nA joint that does not fit brings nothing to these \
             lists: any dowels, screws, pegs or other pieces it needs are left out until it fits."
        ),
        "{text}"
    );
}

/// The shopping list's "Hardware". Columns: Quantity 8, What 7
/// ("Biscuit"), Size 22 (`3/8" diameter, 2" long`: 4 + 10 + 3 + 5).
#[test]
fn the_shopping_list_says_what_hardware_to_buy_in_words() {
    let document = project();
    let (_, made, shopping) = lists(&document, &Scope::Project);
    let text = table::plain_text(&table::shopping_list(&document, &made, &shopping));
    assert!(
        text.contains(concat!(
            "\n\nHardware\n\n",
            "  Quantity  What     Size                    Sits in\n",
            "         2  Biscuit  #20                     Post (part 2), Post (part 4)\n",
            "         4  Dowel    3/8\" diameter, 2\" long  Rail (part 1), Rail (part 3)\n",
            "         2  Screw    1 1/4\" long             Post (part 2), Post (part 4)\n",
            "\n",
        )),
        "{text}"
    );
    // And at the foot, that the joint that does not fit brings nothing.
    assert!(
        text.contains(
            "\nA joint that does not fit brings nothing to these lists: any dowels, screws, pegs \
             or other pieces it needs are left out until it fits."
        ),
        "{text}"
    );
}

/// A list with no part flagged does not say it; the CSV, which has no
/// foot, says it on each flagged row.
#[test]
fn the_sentence_on_a_joint_that_does_not_fit_is_where_one_is() {
    let document = project();
    let (list, made, shopping) = lists(&document, &Scope::Parts(vec![PartId::new(1)]));
    assert!(
        !table::cut_list(&document, &list)
            .notes
            .contains(&words::BRINGS_NOTHING.to_owned())
    );
    assert!(
        !table::shopping_list(&document, &made, &shopping)
            .notes
            .contains(&words::BRINGS_NOTHING.to_owned())
    );
    let (list, _, shopping) = lists(&document, &Scope::Parts(vec![PartId::new(5)]));
    let cut = csv::cut_list_csv(&document, &list);
    assert!(
        cut.contains(
            "Do not cut this part until the joint fits. A joint that does not fit brings \
             nothing to these lists: any dowels, screws, pegs or other pieces it needs are left \
             out until it fits.\""
        ),
        "{cut}"
    );
    let bought = csv::shopping_list_csv(&document, &shopping);
    assert!(
        bought.contains(
            "Each is counted without anything that joint would add. A joint that does not fit \
             brings nothing to these lists: any dowels, screws, pegs or other pieces it needs are \
             left out until it fits.\""
        ),
        "{bought}"
    );
}

/// The phrase for so many of one size, as the window's joint panel uses
/// it: one alone is singular, more plural.
#[test]
fn a_count_of_one_size_reads_as_one_phrase() {
    let units = Units::FractionalInches;
    assert_eq!(
        words::counted(units, "dowel", 2, dowel()),
        "2 dowels, 3/8\" diameter, 2\" long"
    );
    assert_eq!(
        words::counted(units, "biscuit", 1, Size::Named("#20")),
        "1 biscuit, #20"
    );
    assert_eq!(
        words::counted(units, "loose tenon", 3, tenon()),
        "3 loose tenons, 1/4\" x 1 1/2\" x 2\""
    );
    assert_eq!(words::plural("box"), "boxes");
    assert_eq!(words::plural("wedge"), "wedges");
}

/// In millimetres: 1/4 in is 6.35 mm, 1 1/2 is 38.1, 2 is 50.8, 3/8 is
/// 9.525, 1 1/4 is 31.75 and 1 3/4 is 44.45, all exact.
#[test]
fn sizes_follow_the_units() {
    let units = Units::Millimetres;
    assert_eq!(
        words::accessory_size(units, tenon()),
        "6.35 mm x 38.1 mm x 50.8 mm"
    );
    assert_eq!(
        words::accessory_size(units, dowel()),
        "9.525 mm diameter, 50.8 mm long"
    );
    assert_eq!(words::accessory_size(units, screw()), "31.75 mm long");
    assert_eq!(words::accessory_size(units, Size::Named("#20")), "#20");
    let units = Units::DecimalInches;
    assert_eq!(
        words::accessory_size(units, tenon()),
        "0.25\" x 1.5\" x 2\""
    );
    assert_eq!(
        words::accessory_size(units, peg()),
        "0.25\" diameter, 1.75\" long"
    );
}

/// The CSV rows after the parts, in each setting.
///
/// Cut list: no species, "Also make" for the stock, the count, what it is
/// for the names, no layers; thickness, width and length to cut (a peg's
/// diameter both ways, its blank being square); nothing between
/// shoulders; the notes; and in fractional inches the four again in
/// decimal inches.
#[test]
fn the_cut_list_csv_ends_with_what_to_make() {
    let document = in_units(Units::FractionalInches);
    let (list, _, _) = lists(&document, &Scope::Project);
    let text = csv::cut_list_csv(&document, &list);
    assert!(
        text.ends_with(concat!(
            ",Also make,2,Loose tenon,\"Parts, Back\",\"1/4\"\"\",\"1 1/2\"\"\",\"2\"\"\",,",
            "\"1/4\"\" x 1 1/2\"\" x 2\"\"; made from offcuts; sits in Rail (part 1), Rail (part 3)\",",
            "0.25,1.5,2,\r\n",
            ",Also make,2,Peg,Parts,\"1/4\"\"\",\"1/4\"\"\",\"1 3/4\"\"\",,",
            "\"1/4\"\" diameter, 1 3/4\"\" long; made from offcuts; sits in Post (part 2), Post (part 4)\",",
            "0.25,0.25,1.75,\r\n",
        )),
        "{text}"
    );
    let document = in_units(Units::Millimetres);
    let (list, _, _) = lists(&document, &Scope::Project);
    let text = csv::cut_list_csv(&document, &list);
    assert!(
        text.ends_with(concat!(
            ",Also make,2,Loose tenon,\"Parts, Back\",6.35,38.1,50.8,,",
            "\"6.35 mm x 38.1 mm x 50.8 mm; made from offcuts; sits in Rail (part 1), Rail (part 3)\"\r\n",
            ",Also make,2,Peg,Parts,6.35,6.35,44.45,,",
            "\"6.35 mm diameter, 44.45 mm long; made from offcuts; sits in Post (part 2), Post (part 4)\"\r\n",
        )),
        "{text}"
    );
}

/// Shopping list: no species, "Hardware" for the stock, the count, the
/// plural for the unit; the size in words in fractional inches and as
/// bare numbers joined by " x " in the others and in the last column; a
/// trade name has no numbers, so in millimetres it is in the notes.
#[test]
fn the_shopping_list_csv_ends_with_the_hardware() {
    let document = in_units(Units::FractionalInches);
    let (_, _, shopping) = lists(&document, &Scope::Project);
    let text = csv::shopping_list_csv(&document, &shopping);
    assert!(
        text.ends_with(concat!(
            ",Hardware,2,biscuits,#20,\"sits in Post (part 2), Post (part 4)\",\r\n",
            ",Hardware,4,dowels,\"3/8\"\" diameter, 2\"\" long\",\"sits in Rail (part 1), Rail (part 3)\",0.375 x 2\r\n",
            ",Hardware,2,screws,\"1 1/4\"\" long\",\"sits in Post (part 2), Post (part 4)\",1.25\r\n",
        )),
        "{text}"
    );
    let document = in_units(Units::Millimetres);
    let (_, _, shopping) = lists(&document, &Scope::Project);
    let text = csv::shopping_list_csv(&document, &shopping);
    assert!(
        text.ends_with(concat!(
            ",Hardware,2,biscuits,,\"#20; sits in Post (part 2), Post (part 4)\"\r\n",
            ",Hardware,4,dowels,9.525 x 50.8,\"9.525 mm diameter, 50.8 mm long; sits in Rail (part 1), Rail (part 3)\"\r\n",
            ",Hardware,2,screws,31.75,\"31.75 mm long; sits in Post (part 2), Post (part 4)\"\r\n",
        )),
        "{text}"
    );
    let document = in_units(Units::DecimalInches);
    let (_, _, shopping) = lists(&document, &Scope::Project);
    let text = csv::shopping_list_csv(&document, &shopping);
    assert!(
        text.ends_with(concat!(
            ",Hardware,4,dowels,0.375 x 2,\"0.375\"\" diameter, 2\"\" long; sits in Rail (part 1), Rail (part 3)\"\r\n",
            ",Hardware,2,screws,1.25,\"1.25\"\" long; sits in Post (part 2), Post (part 4)\"\r\n",
        )),
        "{text}"
    );
}

/// A project whose joints bring nothing has no section: the lists say
/// nothing of accessories.
#[test]
fn nothing_brought_says_nothing() {
    let document = project();
    let (list, made, shopping) = lists(&document, &Scope::Parts(vec![PartId::new(5)]));
    assert!(table::cut_list(&document, &list).extra.is_none());
    assert!(
        table::shopping_list(&document, &made, &shopping)
            .extra
            .is_none()
    );
    let text = table::plain_text(&table::cut_list(&document, &list));
    assert!(!text.contains("Also make"), "{text}");
}
