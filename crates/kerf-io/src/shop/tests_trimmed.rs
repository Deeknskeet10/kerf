// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Pieces cut long and trimmed once driven home, a peg, a wedge
//! (`kerf_joints::Accessory::trimmed`, ADR 0020), as the lists name them:
//! their size is the blank to cut, so a trimmed row says so after a comma
//! ("Pegs, to trim"), one line under "Also make" says what to do, and a
//! piece to trim is never counted with one of the same label and size cut
//! to it. Held to rows written out by hand.
//!
//! The project is [`super::fixings::trims_project`]: three rails each
//! against a post. Joint 1 (rail part 1, post part 2) is the made-up
//! fixings: two dowels 3/8 x 2, bought, and a loose tenon 1/4 x 1 1/2 x 2,
//! made, in the rail; a #20 biscuit and a screw 1 1/4 long, bought, and a
//! peg 1/4 across and 1 3/4 long, made and cut to size, in the post.
//! Joint 2 (rail part 3, post part 4) is the made-up trims: two wedges
//! 1/8 x 3/4 x 2 to trim in the rail, and a peg to trim in the post, of
//! the very label and size of joint 1's peg. Joint 3 (parts 5 and 6)
//! never fits. Part 3 is in the layer "Back", every other part in "Parts".
//!
//! So, by hand, for the whole project, made, by label, then size, then
//! cut to size before to trim:
//!
//! - loose tenon 1/4 x 1 1/2 x 2: 1, in part 1;
//! - peg 1/4 x 1 3/4, cut to size: 1, in part 2;
//! - peg 1/4 x 1 3/4, to trim: 1, in part 4 (not merged with the last);
//! - wedge 1/8 x 3/4 x 2, to trim: 2, in part 3.
//!
//! Bought: biscuit 1 and screw 1 (part 2), dowel 2 (part 1); joint 2
//! brings nothing bought.

use kerf_core::{Command, Document, LayerId, PartId, Units};
use kerf_joints::derive;

use super::fixings::{bought_trim_project, inch, registry, trims_project};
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
    let mut document = trims_project();
    document.apply(Command::SetUnits(units)).unwrap();
    document
}

/// The line under "Also make", written out here rather than taken from
/// [`words::TO_TRIM`], so that a change to its words is seen.
const TO_TRIM: &str = "A piece to trim is listed as the blank to cut, larger than the room it \
                       fills: drive it home, then saw it off flush.";

/// The cut list's sentence on joint 3, which does not fit.
const MADE: &str = "A joint that does not fit brings nothing to this list: anything it would \
                    need made is left out until it fits.";

fn made(
    label: &'static str,
    size: Size,
    trimmed: bool,
    count: usize,
    parts: &[u64],
) -> Accessories {
    Accessories {
        label,
        source: Source::Made,
        size,
        trimmed,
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

fn wedge() -> Size {
    Size::Flat {
        width: inch(0, 48),
        thickness: inch(0, 8),
        length: inch(2, 0),
    }
}

#[test]
fn a_piece_to_trim_is_not_counted_with_one_cut_to_size() {
    let document = trims_project();
    let (list, made_plan, _) = lists(&document, &Scope::Project);
    assert_eq!(
        list.also_make,
        [
            made("loose tenon", tenon(), false, 1, &[1]),
            made("peg", peg(), false, 1, &[2]),
            made("peg", peg(), true, 1, &[4]),
            made("wedge", wedge(), true, 2, &[3]),
        ]
    );
    // Nothing trimmed is bought here, and the hardware is joint 1's alone.
    assert!(made_plan.hardware.iter().all(|each| !each.trimmed));
    let bought: Vec<(&str, usize)> = made_plan
        .hardware
        .iter()
        .map(|each| (each.label, each.count))
        .collect();
    assert_eq!(bought, [("biscuit", 1), ("dowel", 2), ("screw", 1)]);
}

/// The name beside a count, as every list writes it: the plural on the
/// name before the first comma, "to trim" after a comma at the end.
#[test]
fn a_piece_to_trim_says_so_after_its_name() {
    let name = |label, count, trimmed| {
        words::listed(&Accessories {
            label,
            source: Source::Made,
            size: peg(),
            trimmed,
            count,
            parts: Vec::new(),
        })
    };
    assert_eq!(name("peg", 1, true), "Peg, to trim");
    assert_eq!(name("peg", 2, true), "Pegs, to trim");
    assert_eq!(name("wedge", 3, true), "Wedges, to trim");
    assert_eq!(name("peg", 2, false), "Pegs");
    assert_eq!(
        name("pocket screw, #8 coarse thread, Maxi-Loc head", 2, true),
        "Pocket screws, #8 coarse thread, Maxi-Loc head, to trim"
    );
}

/// The cut list's text from "Also make" to its end. Columns, each followed
/// by two spaces but the last: Quantity 8 (its heading); What 15
/// ("Wedges, to trim": 6 + 2 + 7); Size 26 (`1/4" diameter, 1 3/4" long`:
/// 4 + 11 + 6 + 5); Sits in last and not padded. So Size starts at
/// 2 + 8 + 2 + 15 + 2 = 29 characters in and Sits in at 29 + 26 + 2 = 57.
/// After "Loose tenon" (12 + 11 = 23) six spaces, after "Peg" fourteen,
/// after "Peg, to trim" five, after "Wedges, to trim" two; after the
/// tenon's size (18) ten, after a peg's (26) two, after the wedges' (16,
/// as 4 + 3 + 4 + 3 + 2) twelve.
///
/// Under it, once, the line on what to trim, after the one on offcuts and
/// before the one on flat sizes.
#[test]
fn the_cut_list_says_what_to_trim_in_words() {
    let document = trims_project();
    let (list, _, _) = lists(&document, &Scope::Project);
    let text = table::plain_text(&table::cut_list(&document, &list));
    let (_, also) = text.split_once("\n\nAlso make\n").unwrap();
    assert_eq!(
        also,
        concat!(
            "\n",
            "  Quantity  What             Size                        Sits in\n",
            "         1  Loose tenon      1/4\" x 1 1/2\" x 2\"          Rail (part 1)\n",
            "         1  Peg              1/4\" diameter, 1 3/4\" long  Post (part 2)\n",
            "         1  Peg, to trim     1/4\" diameter, 1 3/4\" long  Post (part 4)\n",
            "         2  Wedges, to trim  1/8\" x 3/4\" x 2\"            Rail (part 3)\n",
            "  Make these from offcuts, or from a harder wood where the joint's notes ask for \
             one. They are not on the cutting layout, and the wood to buy \
             does not count them.\n",
            "  A piece to trim is listed as the blank to cut, larger than the room it fills: \
             drive it home, then saw it off flush.\n",
            "  A flat piece's size is its thickness x width x length, the grain along its length.",
            "\n\nA joint that does not fit brings nothing to this list: anything it would need \
             made is left out until it fits."
        ),
        "{text}"
    );
    assert_eq!(text.matches("saw it off flush").count(), 1, "{text}");
}

/// The line is there only where a row is to trim. The layer "Parts" leaves
/// out part 3 and its wedges but keeps part 4's peg to trim, so it says
/// it; part 2 alone holds only the peg cut to size, so it does not, in the
/// table or the CSV; nor does the shopping list, whose hardware is none
/// of it trimmed.
#[test]
fn the_line_on_trimming_is_only_where_a_row_is_to_trim() {
    let document = trims_project();
    let says = |scope: &Scope| {
        let (list, _, _) = lists(&document, scope);
        let extra = table::cut_list(&document, &list).extra.unwrap();
        let csv = csv::cut_list_csv(&document, &list);
        assert_eq!(
            extra.notes.contains(&TO_TRIM.to_owned()),
            csv.contains("saw it off flush"),
            "{csv}"
        );
        extra.notes.contains(&TO_TRIM.to_owned())
    };
    assert!(says(&Scope::Project));
    assert!(says(&Scope::Layers(vec![LayerId::new(1)])));
    assert!(!says(&Scope::Parts(vec![PartId::new(2)])));
    let (_, made_plan, shopping) = lists(&document, &Scope::Project);
    let bought = table::plain_text(&table::shopping_list(&document, &made_plan, &shopping));
    assert!(!bought.contains("trim"), "{bought}");
    assert!(!csv::shopping_list_csv(&document, &shopping).contains("trim"));
}

/// The CSV rows after the parts (columns as in `tests_accessories`): the
/// name quoted where it holds a comma, "Peg, to trim" a row apart from
/// "Peg"; the wedges' blank thickness 1/8, width 3/4, length 2 (0.125,
/// 0.75, 2); then the line on trimming once, on a row with nothing but its
/// Notes cell, the tenth of fourteen in fractional inches (quoted, for its
/// commas); then the sentence on joint 3.
#[test]
fn the_cut_list_csv_says_what_to_trim() {
    let document = in_units(Units::FractionalInches);
    let (list, _, _) = lists(&document, &Scope::Project);
    let text = csv::cut_list_csv(&document, &list);
    assert!(
        text.ends_with(&format!(
            "{}{}{}",
            concat!(
                ",Also make,1,Loose tenon,Parts,\"1/4\"\"\",\"1 1/2\"\"\",\"2\"\"\",,",
                "\"1/4\"\" x 1 1/2\"\" x 2\"\"; made from offcuts; sits in Rail (part 1)\",",
                "0.25,1.5,2,\r\n",
                ",Also make,1,Peg,Parts,\"1/4\"\"\",\"1/4\"\"\",\"1 3/4\"\"\",,",
                "\"1/4\"\" diameter, 1 3/4\"\" long; made from offcuts; sits in Post (part 2)\",",
                "0.25,0.25,1.75,\r\n",
                ",Also make,1,\"Peg, to trim\",Parts,\"1/4\"\"\",\"1/4\"\"\",\"1 3/4\"\"\",,",
                "\"1/4\"\" diameter, 1 3/4\"\" long; made from offcuts; sits in Post (part 4)\",",
                "0.25,0.25,1.75,\r\n",
                ",Also make,2,\"Wedges, to trim\",Back,\"1/8\"\"\",\"3/4\"\"\",\"2\"\"\",,",
                "\"1/8\"\" x 3/4\"\" x 2\"\"; made from offcuts; sits in Rail (part 3)\",",
                "0.125,0.75,2,\r\n",
            ),
            format_args!(",,,,,,,,,\"{TO_TRIM}\",,,,\r\n"),
            format_args!(",,,,,,,,,{MADE},,,,\r\n"),
        )),
        "{text}"
    );
    assert_eq!(text.matches("saw it off flush").count(), 1, "{text}");
    // In millimetres, ten columns, Notes the last: 1/8 in is 3.175 mm and
    // 3/4 is 19.05, both exact. The wedges' notes hold no comma (one part,
    // a flat size), so that cell is not quoted.
    let document = in_units(Units::Millimetres);
    let (list, _, _) = lists(&document, &Scope::Project);
    let text = csv::cut_list_csv(&document, &list);
    assert!(
        text.ends_with(&format!(
            "{}{}{}",
            concat!(
                ",Also make,2,\"Wedges, to trim\",Back,3.175,19.05,50.8,,",
                "3.175 mm x 19.05 mm x 50.8 mm; made from offcuts; sits in Rail (part 3)\r\n",
            ),
            format_args!(",,,,,,,,,\"{TO_TRIM}\"\r\n"),
            format_args!(",,,,,,,,,{MADE}\r\n"),
        )),
        "{text}"
    );
}

/// The shopping list's sentence on joint 3, which does not fit.
const BOUGHT: &str = "A joint that does not fit brings nothing to this list: anything it would \
                      need bought is left out until it fits.";

/// A bought piece to trim is named and explained under "Hardware" by the
/// same rule as a made one under "Also make", in the table and the CSV
/// alike. The project is [`bought_trim_project`]: joint 1 as above, joint
/// 2 bringing one bought peg 1/4 across and 1 3/4 long, to trim, in post
/// part 4, and nothing to make. So, by hand, the hardware, by label: a
/// biscuit (part 2), two dowels (part 1), the peg to trim (part 4) and a
/// screw (part 2); the cut list's "Also make" is joint 1's loose tenon and
/// its peg cut to size, nothing to trim, so it says nothing of trimming.
///
/// The text: Quantity 8 wide; What 12 ("Peg, to trim"); Size 26 (the
/// peg's). After "Biscuit" (7) seven spaces, "Dowels" (6) eight, "Peg, to
/// trim" two, "Screw" (5) nine; after "#20" (3) twenty-five, the dowels'
/// size (22: 4 + 11 + 2 + 5) six, the peg's two, the screw's (11) seventeen.
/// Under it the line on trimming alone: nothing bought is flat, and the
/// line on offcuts is for what is made.
///
/// The CSV in fractional inches, seven columns, Notes the sixth: each row
/// as `tests_accessories` sets out the hardware, the name quoted for its
/// comma; then the line on trimming (quoted, for its commas) on a row of
/// its own, then the sentence on joint 3.
#[test]
fn a_bought_piece_to_trim_is_explained_as_a_made_one_is() {
    let document = bought_trim_project();
    let (list, made_plan, shopping) = lists(&document, &Scope::Project);
    let text = table::plain_text(&table::shopping_list(&document, &made_plan, &shopping));
    assert!(
        text.contains(concat!(
            "\n\nHardware\n\n",
            "  Quantity  What          Size                        Sits in\n",
            "         1  Biscuit       #20                         Post (part 2)\n",
            "         2  Dowels        3/8\" diameter, 2\" long      Rail (part 1)\n",
            "         1  Peg, to trim  1/4\" diameter, 1 3/4\" long  Post (part 4)\n",
            "         1  Screw         1 1/4\" long                 Post (part 2)\n",
            "  A piece to trim is listed as the blank to cut, larger than the room it fills: \
             drive it home, then saw it off flush.\n",
        )),
        "{text}"
    );
    let csv = csv::shopping_list_csv(&document, &shopping);
    assert!(
        csv.ends_with(&format!(
            "{}{}{}",
            concat!(
                ",Hardware,1,Biscuit,#20,sits in Post (part 2),\r\n",
                ",Hardware,2,Dowels,\"3/8\"\" diameter, 2\"\" long\",sits in Rail (part 1),0.375 x 2\r\n",
                ",Hardware,1,\"Peg, to trim\",\"1/4\"\" diameter, 1 3/4\"\" long\",sits in Post (part 4),0.25 x 1.75\r\n",
                ",Hardware,1,Screw,\"1 1/4\"\" long\",sits in Post (part 2),1.25\r\n",
            ),
            format_args!(",,,,,\"{TO_TRIM}\",\r\n"),
            format_args!(",,,,,{BOUGHT},\r\n"),
        )),
        "{csv}"
    );
    assert_eq!(csv.matches("saw it off flush").count(), 1, "{csv}");
    // The cut list holds nothing to trim, so neither of its forms says it.
    assert!(list.also_make.iter().all(|each| !each.trimmed));
    assert!(!table::plain_text(&table::cut_list(&document, &list)).contains("saw it off flush"));
    assert!(!csv::cut_list_csv(&document, &list).contains("saw it off flush"));
}
