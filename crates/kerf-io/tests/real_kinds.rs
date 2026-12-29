// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The lists of a project joined with the real kinds that bring something
//! (`docs/adr/0020-what-a-joint-brings-with-it.md`), against lines written
//! out by hand from each kind's own rules, as its module in `kerf-joints`
//! gives them.
//!
//! The project puts six of the kinds' own made-up cases side by side, 40
//! in apart along X, each pair of parts renumbered and renamed:
//!
//! | Joint | Kind, case | Parts |
//! | --- | --- | --- |
//! | 1 | dowel, "an apron into a leg, defaults" | 1 Dowelled apron, 2 Dowelled leg |
//! | 2 | biscuit, "two boards edge to edge, defaults" | 3 Biscuited board, 4 Biscuited board |
//! | 3 | pocket screw, "a face-frame rail into a stile, defaults" | 5 Face-frame rail, 6 Face-frame stile |
//! | 4 | loose tenon, "an apron into a leg, made, defaults" | 7 Tenoned apron, 8 Tenoned leg |
//! | 5 | loose tenon, "an apron into a leg, bought" | 9 Domino apron, 10 Domino leg |
//! | 6 | miter, "a splined box corner, defaults" | 11 Box front, 12 Box side |
//!
//! By hand, from each kind's rules:
//!
//! - **Dowel.** The apron is 3 in wide and 3/4 thick, the leg 1 3/4
//!   square. The largest sold diameter no more than a third of 3/4 is
//!   1/4 (Rockler sells 1/4, 5/16, 3/8, 7/16, 1/2). The only 1/4 sold is
//!   1 1/2 long; half of it, 3/4, and 1/16 of room is a hole 13/16 deep,
//!   under two thirds of the leg's 1 3/4 (1 1/6, down to 1 1/8). In from
//!   the ends by the thickness, 3/4, the first and last are 1 1/2 apart:
//!   no whole 6 in between, so one and one more, two. Each sits in the
//!   part that meets: 2 dowels, 1/4 x 1 1/2, in part 1.
//! - **Biscuit.** Boards 3/4 thick: Trend's #20 is for "3/4''+". The joint
//!   is 13 in long; the end ones 2 in in, 9 in apart, and no more than 8
//!   in apart takes two gaps: 3 biscuits #20, in part 3.
//! - **Pocket screw.** The pockets are in the 3/4 in rail: Kreg's chart
//!   gives a 1 1/4 in screw. The stile is the made-up hardwood, so fine
//!   thread, and the chart has a fine-thread Maxi-Loc head at 1 1/4. The
//!   joint is the rail's width, 2 1/2, up to 3 in: one. So 1 "pocket screw,
//!   #7 fine thread, Maxi-Loc head", 1 1/4 long, in part 5.
//! - **Loose tenon, made.** A third of 3/4 is 1/4 thick; half of 3 is 1 1/2
//!   wide; five times 1/4 is a mortise 1 1/4 deep, under three quarters
//!   of the leg's 1 3/4 (1 5/16); twice that less 1/16 is 2 7/16 long. One
//!   loose tenon 1/4 x 1 1/2 x 2 7/16 to make, in part 7. In millimetres
//!   2 7/16 in is 61.9125 mm, shown to the 0.001 mm as ~61.913.
//! - **Loose tenon, bought.** The thickest Domino no thicker than 1/4 in
//!   (6.35 mm) is 6 mm, sold 20 wide and 40 long only; half of 40, 20 mm,
//!   is under three quarters of either part. One "Domino 6 x 20 x 40 mm", in part
//!   9.
//! - **Splined miter.** Boards 4 in wide and 3/4 thick; a spline 1/8 thick
//!   (a full kerf), the slot 1/8 from the inside corner. The slot starts
//!   (1/8 + 1/16) / sqrt 2 = 0.13258 in and is half 1/16 / sqrt 2 =
//!   0.04419 wide on each axis; two thirds of 3/4 is 0.5, leaving 0.32322,
//!   times sqrt 2 is 0.45711 deep, down to 7/16. The spline's grain runs
//!   across the joint, its length twice the depth, 7/8; its width the
//!   joint's length, 4. One spline 1/8 x 4 x 7/8 to make, in part 11.
//!
//! In millimetres: 1/4 is 6.35, 1 1/2 is 38.1, 1 1/4 is 31.75, 1/8 is
//! 3.175, 4 is 101.6, 7/8 is 22.225, all exact.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;

use kerf_core::{Command, Document, JointId, Length, Meeting, Member, PartId, Units};
use kerf_io::shop::{
    CutList, Plan, Scope, ShoppingList, csv, cut_list, plan, shopping_list, table,
};
use kerf_io::to_text;
use kerf_joints::{
    Biscuit, Dowel, JointKind, JointState, LooseTenon, Miter, PocketScrew, Registry, derive,
};

/// The case named `name` of `kind`.
fn case(kind: &dyn JointKind, name: &str) -> Document {
    kind.cases()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("no case {name:?}"))
        .document
}

/// The six cases side by side, as the module's notes say.
fn project(units: Units) -> Document {
    let cases: [(Document, [&str; 2]); 6] = [
        (
            case(&Dowel, "an apron into a leg, defaults"),
            ["Dowelled apron", "Dowelled leg"],
        ),
        (
            case(&Biscuit, "two boards edge to edge, defaults"),
            ["Biscuited board", "Biscuited board"],
        ),
        (
            case(&PocketScrew, "a face-frame rail into a stile, defaults"),
            ["Face-frame rail", "Face-frame stile"],
        ),
        (
            case(&LooseTenon, "an apron into a leg, made, defaults"),
            ["Tenoned apron", "Tenoned leg"],
        ),
        (
            case(&LooseTenon, "an apron into a leg, bought"),
            ["Domino apron", "Domino leg"],
        ),
        (
            case(&Miter, "a splined box corner, defaults"),
            ["Box front", "Box side"],
        ),
    ];
    let mut contents = cases[0].0.contents().clone();
    contents.parts.clear();
    contents.joints.clear();
    contents.stock.clear();
    for (place, (document, names)) in cases.iter().enumerate() {
        let from = document.contents();
        let place = u64::try_from(place).unwrap();
        for stock in &from.stock {
            match contents.stock.iter().find(|held| held.id == stock.id) {
                Some(held) => assert_eq!(held, stock, "two cases' stock {:?} differ", stock.id),
                None => contents.stock.push(stock.clone()),
            }
        }
        for species in &from.species {
            assert!(contents.species.iter().any(|held| held == species));
        }
        let mut ids = HashMap::new();
        for (within, part) in from.parts.iter().enumerate() {
            let mut part = part.clone();
            let id = PartId::new(place * 2 + u64::try_from(within).unwrap() + 1);
            ids.insert(part.id, id);
            part.id = id;
            part.name = names[within].to_owned();
            part.placement.origin.x = Length::from_nm(
                part.placement.origin.x.nm() + i64::try_from(place).unwrap() * 40 * 25_400_000,
            );
            contents.parts.push(part);
        }
        assert_eq!(from.joints.len(), 1);
        let mut joint = from.joints[0].clone();
        joint.id = JointId::new(place + 1);
        let swap = |member: Member| Member::new(ids[&member.part], member.face);
        joint.meeting = match joint.meeting {
            Meeting::Butt { meets, receives } => Meeting::Butt {
                meets: swap(meets),
                receives: swap(receives),
            },
            Meeting::Corner {
                meets,
                receives,
                end,
            } => Meeting::Corner {
                meets: swap(meets),
                receives: swap(receives),
                end,
            },
            Meeting::Cross { one, other } => Meeting::Cross {
                one: swap(one),
                other: swap(other),
            },
            Meeting::Splice { one, other } => Meeting::Splice {
                one: swap(one),
                other: swap(other),
            },
            Meeting::EdgeToEdge { one, other } => Meeting::EdgeToEdge {
                one: swap(one),
                other: swap(other),
            },
        };
        contents.joints.push(joint);
    }
    let mut document = Document::new(contents).expect("a sound project");
    document.apply(Command::SetUnits(units)).unwrap();
    document
}

fn lists(document: &Document) -> (CutList, Plan, ShoppingList) {
    let derived = derive(document, &Registry::builtin());
    for (id, worked) in &derived.joints {
        assert_eq!(worked.state, JointState::Fits, "joint {id:?}");
    }
    let list = cut_list(document, &derived, &Scope::Project);
    let made = plan(document, &derived, &Scope::Project);
    let shopping = shopping_list(document, &made);
    (list, made, shopping)
}

/// One row of a plain-text section: the quantity right under its
/// heading, which is 8 wide and indented 2, then each column left, as
/// wide as its widest cell, 2 apart, and the last as it is.
fn row(widths: [usize; 2], cells: [&str; 4]) -> String {
    format!(
        "  {:>8}  {:<what$}  {:<size$}  {}\n",
        cells[0],
        cells[1],
        cells[2],
        cells[3],
        what = widths[0],
        size = widths[1]
    )
}

/// "Also make", in fractional inches. What: "Loose tenon", 11. Size:
/// `1/4" x 1 1/2" x 2 7/16"`, 4 + 3 + 6 + 3 + 7 = 23.
#[test]
fn the_cut_list_says_what_to_make_in_fractional_inches() {
    let document = project(Units::FractionalInches);
    let (list, _, _) = lists(&document);
    let text = table::plain_text(&table::cut_list(&document, &list));
    let widths = [11, 23];
    let expected = [
        "\n\nAlso make\n\n".to_owned(),
        row(widths, ["Quantity", "What", "Size", "Sits in"]),
        row(
            widths,
            [
                "1",
                "Loose tenon",
                "1/4\" x 1 1/2\" x 2 7/16\"",
                "Tenoned apron (part 7)",
            ],
        ),
        row(
            widths,
            ["1", "Spline", "1/8\" x 4\" x 7/8\"", "Box front (part 11)"],
        ),
    ]
    .concat();
    assert!(text.contains(&expected), "{text}");
    assert!(!text.contains("brings nothing"), "{text}");
}

/// "Also make", in millimetres. Size: `3.175 mm x 101.6 mm x 22.225 mm`,
/// 8 + 3 + 8 + 3 + 9 = 31.
#[test]
fn the_cut_list_says_what_to_make_in_millimetres() {
    let document = project(Units::Millimetres);
    let (list, _, _) = lists(&document);
    let text = table::plain_text(&table::cut_list(&document, &list));
    let widths = [11, 31];
    let expected = [
        row(widths, ["Quantity", "What", "Size", "Sits in"]),
        row(
            widths,
            [
                "1",
                "Loose tenon",
                "6.35 mm x 38.1 mm x ~61.913 mm",
                "Tenoned apron (part 7)",
            ],
        ),
        row(
            widths,
            [
                "1",
                "Spline",
                "3.175 mm x 101.6 mm x 22.225 mm",
                "Box front (part 11)",
            ],
        ),
    ]
    .concat();
    assert!(text.contains(&expected), "{text}");
}

/// "Hardware", by label, each named beside its count, singular for one and
/// plural otherwise: 3 Biscuits, 2 Dowels, 1 Loose tenon, 1 Pocket screw.
/// What: the widest, "Pocket screw, #7 fine thread, Maxi-Loc head", 43.
/// Size in fractional inches: `1/4" diameter, 1 1/2" long`, 4 + 11 + 6 + 5 = 26; in
/// millimetres `6.35 mm diameter, 38.1 mm long`, 7 + 11 + 7 + 5 = 30.
#[test]
fn the_shopping_list_says_what_to_buy() {
    let screw = "Pocket screw, #7 fine thread, Maxi-Loc head";
    for (units, widths, dowel, long) in [
        (
            Units::FractionalInches,
            [43, 26],
            "1/4\" diameter, 1 1/2\" long",
            "1 1/4\" long",
        ),
        (
            Units::Millimetres,
            [43, 30],
            "6.35 mm diameter, 38.1 mm long",
            "31.75 mm long",
        ),
    ] {
        let document = project(units);
        let (_, made, shopping) = lists(&document);
        let text = table::plain_text(&table::shopping_list(&document, &made, &shopping));
        let expected = [
            "\n\nHardware\n\n".to_owned(),
            row(widths, ["Quantity", "What", "Size", "Sits in"]),
            row(widths, ["3", "Biscuits", "#20", "Biscuited board (part 3)"]),
            row(widths, ["2", "Dowels", dowel, "Dowelled apron (part 1)"]),
            row(
                widths,
                [
                    "1",
                    "Loose tenon",
                    "Domino 6 x 20 x 40 mm",
                    "Domino apron (part 9)",
                ],
            ),
            row(widths, ["1", screw, long, "Face-frame rail (part 5)"]),
        ]
        .concat();
        assert!(text.contains(&expected), "{units:?}\n{text}");
        assert!(!text.contains("brings nothing"), "{text}");
    }
}

/// The cut list's CSV ends with a row for each thing to make: no species,
/// "Also make", the count, what it is, the layer, thickness, width and
/// length, nothing between shoulders, the notes, and in fractional
/// inches the sizes again in decimal inches (2 7/16 is 2.4375). A notes cell
/// with no comma or quote in it is not quoted.
#[test]
fn the_cut_list_csv_ends_with_what_to_make() {
    let document = project(Units::FractionalInches);
    let (list, _, _) = lists(&document);
    let text = csv::cut_list_csv(&document, &list);
    assert!(
        text.ends_with(concat!(
            ",Also make,1,Loose tenon,Parts,\"1/4\"\"\",\"1 1/2\"\"\",\"2 7/16\"\"\",,",
            "\"1/4\"\" x 1 1/2\"\" x 2 7/16\"\"; made from offcuts; sits in Tenoned apron (part 7)\",",
            "0.25,1.5,2.4375,\r\n",
            ",Also make,1,Spline,Parts,\"1/8\"\"\",\"4\"\"\",\"7/8\"\"\",,",
            "\"1/8\"\" x 4\"\" x 7/8\"\"; made from offcuts; sits in Box front (part 11)\",",
            "0.125,4,0.875,\r\n",
        )),
        "{text}"
    );
    let document = project(Units::Millimetres);
    let (list, _, _) = lists(&document);
    let text = csv::cut_list_csv(&document, &list);
    assert!(
        text.ends_with(concat!(
            ",Also make,1,Loose tenon,Parts,6.35,38.1,61.913,,",
            "6.35 mm x 38.1 mm x ~61.913 mm; made from offcuts; sits in Tenoned apron (part 7); ",
            "rounded to the nearest 0.001 mm\r\n",
            ",Also make,1,Spline,Parts,3.175,101.6,22.225,,",
            "3.175 mm x 101.6 mm x 22.225 mm; made from offcuts; sits in Box front (part 11)\r\n",
        )),
        "{text}"
    );
    assert!(!text.contains("brings nothing"));
}

/// The shopping list's CSV ends with the hardware, each named beside its
/// count as the table names it ("words::named"): singular for one, plural
/// otherwise, the plural on the name before the first comma, with a
/// capital: 3 "Biscuits", 2 "Dowels", 1 "Loose tenon", 1 "Pocket screw, #7
/// fine thread, Maxi-Loc head". The size in words in fractional inches and
/// bare numbers in millimetres; a trade name has no numbers.
#[test]
fn the_shopping_list_csv_ends_with_the_hardware() {
    let document = project(Units::FractionalInches);
    let (_, _, shopping) = lists(&document);
    let text = csv::shopping_list_csv(&document, &shopping);
    assert!(
        text.ends_with(concat!(
            ",Hardware,3,Biscuits,#20,sits in Biscuited board (part 3),\r\n",
            ",Hardware,2,Dowels,\"1/4\"\" diameter, 1 1/2\"\" long\",sits in Dowelled apron (part 1),0.25 x 1.5\r\n",
            ",Hardware,1,Loose tenon,Domino 6 x 20 x 40 mm,sits in Domino apron (part 9),\r\n",
            ",Hardware,1,\"Pocket screw, #7 fine thread, Maxi-Loc head\",\"1 1/4\"\" long\",",
            "sits in Face-frame rail (part 5),1.25\r\n",
        )),
        "{text}"
    );
    let document = project(Units::Millimetres);
    let (_, _, shopping) = lists(&document);
    let text = csv::shopping_list_csv(&document, &shopping);
    assert!(
        text.ends_with(concat!(
            ",Hardware,3,Biscuits,,#20; sits in Biscuited board (part 3)\r\n",
            ",Hardware,2,Dowels,6.35 x 38.1,\"6.35 mm diameter, 38.1 mm long; sits in Dowelled apron (part 1)\"\r\n",
            ",Hardware,1,Loose tenon,,Domino 6 x 20 x 40 mm; sits in Domino apron (part 9)\r\n",
            ",Hardware,1,\"Pocket screw, #7 fine thread, Maxi-Loc head\",31.75,",
            "31.75 mm long; sits in Face-frame rail (part 5)\r\n",
        )),
        "{text}"
    );
}

/// Writes the project for a look at its lists as a PDF, when
/// `KERF_REAL_KINDS_PROJECT` names a file.
#[test]
fn the_project_can_be_saved_for_a_look() {
    let document = project(Units::FractionalInches);
    let text = to_text(&document);
    assert_eq!(kerf_io::from_text(&text).unwrap(), document);
    if let Some(path) = std::env::var_os("KERF_REAL_KINDS_PROJECT") {
        std::fs::write(path, text).unwrap();
    }
}
