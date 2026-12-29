// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the joints bring, under the lists, at the window's smallest.

use eframe::egui;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use kerf_io::Autosave;
use kerf_io::shop::words;

use super::{Bench, Setup, keep};
use crate::shop::Page;
use crate::test_folder::TestFolder;

/// The reference bench with its tenons made loose tenons and pocket
/// screws, one after the other, and each of its parts' names made long:
/// "Long apron" is "Long apron of the base, glued and screwed". Loose
/// tenons are made from offcuts and pocket screws are bought, so both
/// small tables are drawn, and each part that holds a piece is named in
/// its "Sits in" column.
fn bench_with_long_names(test: &str) -> Bench {
    let folder = TestFolder::new(test);
    let sample =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/reference-bench.kerf");
    let text = std::fs::read_to_string(&sample).expect("the reference bench is read");
    let mut turn = 0;
    let mut in_a_part = false;
    let changed: Vec<String> = text
        .lines()
        .map(|line| {
            if line.starts_with('[') {
                in_a_part = line == "[[part]]";
            }
            if line == "kind = \"mortise-and-tenon\"" {
                turn += 1;
                let kind = if turn % 2 == 0 {
                    "loose-tenon"
                } else {
                    "pocket-screw"
                };
                format!("kind = \"{kind}\"")
            } else if let Some(name) = line
                .strip_prefix("name = \"")
                .and_then(|rest| rest.strip_suffix('"'))
                .filter(|_| in_a_part)
            {
                format!("name = \"{name} of the base, glued and screwed\"")
            } else {
                line.to_owned()
            }
        })
        .collect();
    assert!(turn >= 2, "the bench has tenons to change");
    let file = folder.path().join("long-names.kerf");
    std::fs::write(&file, changed.join("\n")).expect("the project is written");
    let copies = Autosave::in_folder(folder.path().join("copies"));
    let (session, not_opened) = crate::open_session(Some(&file), Some(copies)).expect("a session");
    assert_eq!(not_opened, None);
    let mut bench = Bench::start(folder, session, Setup::default());
    bench
        .harness
        .set_size(egui::Vec2::from(crate::SMALLEST_SIZE));
    bench.harness.run();
    bench
}

/// Every label in the window by what it says, its no-break spaces read as
/// spaces, with where it is drawn.
fn labels(bench: &Bench) -> Vec<(String, egui::Rect)> {
    bench
        .harness
        .query_all(
            egui_kittest::kittest::By::new().predicate(|node| node.role() == egui::Role::Label),
        )
        .filter_map(|node| {
            let words = {
                let node = node.accesskit_node();
                node.value().or_else(|| node.label())
            }?;
            Some((words.replace('\u{a0}', " "), node.rect()))
        })
        .collect()
}

/// At the window's smallest, 960 x 600, the lists have the 320 points
/// between the library's 300 and the properties' 340
/// (`gallery::the_window_at_its_smallest`), less the bar the list scrolls
/// by. With long part names, every cell of "Also make" under the cut list
/// and of "Hardware" under the shopping list, its "Sits in" column the
/// most of all, lies in what can be seen: from 300 to the scroll bar. The
/// names wrap as the other columns do, and are not cut at the bar.
#[test]
fn what_the_joints_bring_fits_the_smallest_window() {
    let mut bench = bench_with_long_names("narrow-brought");
    let bar = bench
        .harness
        .ctx
        .global_style()
        .spacing
        .scroll
        .allocated_width();
    let seen = 620.0 - bar;
    for (page, heading, what, name) in [
        (Page::CutList, words::ALSO_MAKE, "Loose tenon", "also-make"),
        (
            Page::ShoppingList,
            words::HARDWARE,
            "Pocket screw",
            "hardware",
        ),
    ] {
        bench.show_page(page);
        // Scrolled down to the small table.
        bench.harness.get_by_label(heading).scroll_to_me();
        bench.harness.run();
        if let Some(path) = keep(&format!("narrow-{name}-at-the-smallest"), &bench.window()) {
            println!("kerf-app picture: {}", path.display());
        }
        let all = labels(&bench);
        let top = all
            .iter()
            .find(|(words, _)| words == heading)
            .map(|(_, rect)| rect.top())
            .expect("the small table's heading");
        // The small table's cells: its headings, its lines and its notes,
        // all under its heading in the lists' panel.
        let table: Vec<&(String, egui::Rect)> = all
            .iter()
            .filter(|(_, rect)| rect.top() > top && rect.left() < 620.0 && rect.right() > 300.0)
            .collect();
        let sits_in: Vec<_> = table
            .iter()
            .filter(|(words, _)| words.contains("of the base, glued and screwed"))
            .collect();
        assert!(!sits_in.is_empty(), "{heading}: no part named: {table:?}");
        assert!(
            table.iter().any(|(words, _)| words.starts_with(what)),
            "{heading}: {what}: {table:?}"
        );
        for (words, rect) in table {
            assert!(
                rect.left() >= 300.0 && rect.right() <= seen,
                "{heading}: {words:?} lies at {rect:?}, past {seen}"
            );
        }
    }
}
