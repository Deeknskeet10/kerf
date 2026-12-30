// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The lists in the window: the cut list, the shopping list and the
//! cutting layout of the reference bench, which parts they cover, the saw,
//! the lengths a stock is sold in, and saving the lists for a spreadsheet.
//!
//! Every expected figure is the hand arithmetic of
//! `docs/milestone-3-plan.md`, "The reference project", or is worked by
//! hand here in the test.

use eframe::egui;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use kerf_core::{Length, ModelError, PartId, Saw};
use kerf_io::Autosave;

use super::{Bench, Setup, keep};
use crate::app::Dialog;
use crate::fields::NOT_CHANGED;
use crate::files::in_app::NAME_FIELD;
use crate::panels::lists::{
    ALLOW_BLADE, BLADE, NO_LENGTHS_HINT, SAVE_CSV, lengths_field, nothing_to_list,
};
use crate::panels::{menu, properties};
use crate::shop::{Cover, Page, Saved};
use crate::test_folder::TestFolder;

const CTRL: egui::Modifiers = egui::Modifiers::COMMAND;

/// One inch, and fractions of it, for the hand arithmetic.
const INCH: i64 = Length::NM_PER_INCH;

/// The app on a copy of the repository's reference bench, in the test's own
/// folder, so that a file saved beside it is the test's own.
pub(super) fn reference_bench(test: &str) -> Bench {
    let folder = TestFolder::new(test);
    let sample =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/reference-bench.kerf");
    let file = folder.path().join("reference-bench.kerf");
    std::fs::copy(&sample, &file).expect("the reference bench is copied");
    let copies = Autosave::in_folder(folder.path().join("copies"));
    let (session, not_opened) = crate::open_session(Some(&file), Some(copies)).expect("a session");
    assert_eq!(not_opened, None);
    let mut bench = Bench::start(folder, session, Setup::default());
    bench.harness.run();
    bench
}

impl Bench {
    /// What each line of the list on show says, as a screen reader reads
    /// it, in order.
    pub(super) fn rows(&self) -> Vec<String> {
        self.harness
            .query_all_by_role(egui::Role::Row)
            .map(|row| row.accesskit_node().label().unwrap_or_default())
            .collect()
    }

    /// The line of the list that starts with these words.
    pub(super) fn row_starting(&self, words: &str) -> egui_kittest::Node<'_> {
        let mut found: Vec<_> = self
            .harness
            .query_all_by_role(egui::Role::Row)
            .filter(|row| {
                row.accesskit_node()
                    .label()
                    .is_some_and(|label| label.starts_with(words))
            })
            .collect();
        assert_eq!(found.len(), 1, "one line starts with {words:?}");
        found.remove(0)
    }

    /// Clicks the one line of a list that starts with `words`, found by
    /// what it says and not by where it is: it is first scrolled into
    /// sight, as a hand would scroll to it, since a line taller or lower
    /// than it was may stand below the list's edge, where a click would
    /// land on whatever is there instead.
    pub(super) fn click_row_starting(&mut self, words: &str) {
        self.row_starting(words).scroll_to_me();
        self.harness.run();
        let row = self.row_starting(words);
        let seen = self.harness.ctx.content_rect();
        assert!(
            seen.contains(row.rect().center()),
            "the line starting with {words:?} is in sight, at {:?}",
            row.rect()
        );
        row.click();
        self.harness.run();
    }

    /// Whether a label in the window has exactly these words. A length is
    /// drawn with a space that does not break, so that it stays on one
    /// line, and is read here as a plain space, as a screen reader reads
    /// it.
    pub(super) fn reads(&self, words: &str) -> bool {
        self.harness
            .query_all(egui_kittest::kittest::By::new().predicate(move |node| {
                read_label(node).is_some_and(|label| label.replace('\u{a0}', " ") == words)
            }))
            .next()
            .is_some()
    }

    /// Whether a label in the window has these words in it, read as
    /// [`Bench::reads`] reads them.
    pub(super) fn reads_in(&self, words: &str) -> bool {
        self.harness
            .query_all(egui_kittest::kittest::By::new().predicate(move |node| {
                read_label(node).is_some_and(|label| label.replace('\u{a0}', " ").contains(words))
            }))
            .next()
            .is_some()
    }

    pub(super) fn show_page(&mut self, page: Page) {
        self.click(page.name());
        assert_eq!(self.app().shop().page, page);
    }

    fn saw(&self) -> Saw {
        self.session().document().saw()
    }

    pub(super) fn checkbox(&mut self, name: &str) {
        self.harness
            .get_by_role_and_label(egui::Role::CheckBox, name)
            .click();
        self.harness.remove_cursor();
        self.harness.run();
    }

    pub(super) fn radio(&mut self, name: &str) {
        self.harness
            .get_by_role_and_label(egui::Role::RadioButton, name)
            .click();
        self.harness.remove_cursor();
        self.harness.run();
    }

    /// Takes everything out of a field and presses Enter.
    fn clear_and_enter(&mut self, field: &str) {
        self.field(field).focus();
        self.harness.run();
        self.press(egui::Key::Backspace);
        self.press(egui::Key::Enter);
    }
}

/// The cut list's line of the long 2x4s, as the plan's table gives it: the
/// stock, 4 to cut, the names, 1 1/2 by 3 1/2, 58 to cut and 53 between
/// shoulders (53 + 2 1/2 + 2 1/2 = 58), the layer, and no notes.
const LONG_RAILS: &str =
    "2x4, 4, Long apron (2), Long stretcher (2), 1 1/2\", 3 1/2\", 58\", 53\", Base";
/// The cut list's line of the top, by what it starts with.
const TOP: &str = "3/4 plywood, 1, Top, ";

/// 1. The cut list by its tab: ten lines under five species, each species
///    with its count of parts.
#[test]
fn the_cut_list_of_the_reference_bench_is_the_plans() {
    let mut bench = reference_bench("lists-cut");
    bench.show_page(Page::CutList);

    let rows = bench.rows();
    assert_eq!(rows.len(), 10, "{rows:#?}");
    // Douglas fir 4 + 4 = 8; fir plywood 1 + 1 = 2; hard maple 2 + 2 = 4;
    // SPF 2 + 4 + 1 = 7; walnut 1. In all 22.
    for species in [
        "Douglas fir",
        "Fir plywood",
        "Hard maple",
        "Spruce-pine-fir (SPF)",
        "Walnut",
    ] {
        assert!(bench.reads(species), "{species}");
    }
    for total in [
        "Douglas fir: 8 parts",
        "Fir plywood: 2 parts",
        "Hard maple: 4 parts",
        "Spruce-pine-fir (SPF): 7 parts",
        "Walnut: 1 part",
        "In all: 22 parts",
    ] {
        assert!(bench.reads(total), "{total}");
    }
    assert_eq!(rows[0], LONG_RAILS);
    // The plan's lines in its order, by what each starts with: the
    // stock, the quantity and the names. Sizes the plan gives in inches are checked
    // where every cell is one.
    let starts = [
        "2x4, 4, Long apron (2), Long stretcher (2), ",
        "4x4, 4, Leg, 3 1/2\", 3 1/2\", 35 1/4\", Base",
        TOP,
        "3/4 plywood, 1, Shelf, ",
        "4/4 hardwood, 2, Long edging, 13/16\", 1 1/2\", 60\", Top",
        "4/4 hardwood, 2, Short edging, 13/16\", 1 1/2\", 25 5/8\", Top",
        "2x4, 2, Cross rail, 1 1/2\", 3 1/2\", 23 1/4\", 21\", Base",
        "2x4, 4, Short apron (2), Short stretcher (2), 1 1/2\", 3 1/2\", 22\", 17\", Base",
        "2x4, 1, Vise block, 1 1/2\", 3 1/2\", 9 1/2\", Base",
        "8/4 hardwood, 1, Vise jaw, 1 3/4\", 5\", 18\", Top",
    ];
    for (row, start) in rows.iter().zip(starts) {
        assert!(row.starts_with(start), "{row:?} starts with {start:?}");
    }
    // The headings of the columns are in sight.
    let table = kerf_io::shop::table::cut_list(
        bench.session().document(),
        &kerf_io::shop::cut_list(
            bench.session().document(),
            bench.session().derived(),
            &kerf_io::shop::Scope::Project,
        ),
    );
    for heading in table.columns.iter().map(|column| column.heading) {
        assert!(bench.reads(heading), "{heading}");
    }
}

/// 2. The blade allowed for and left out, and undo.
#[test]
fn leaving_the_blade_out_buys_less_and_undo_brings_it_back() {
    let mut bench = reference_bench("lists-shopping");
    bench.show_page(Page::CutList);
    let cut = bench.rows();
    bench.show_page(Page::ShoppingList);

    // With the blade allowed for: the two plywood strips of 24 take
    // 24 + 1/8 + 24 = 48 1/8, more than a sheet's 48, so two sheets; the
    // seven SPF parts need 144 + 6 x 1/8 = 144 3/4, more than 144, so 168.
    assert!(bench.reads("2 sheets of 48\" x 96\""));
    assert!(bench.reads("1 of 168\" (14 ft)"));
    assert!(bench.reads("2 of 120\" (10 ft)"));

    bench.checkbox(ALLOW_BLADE);
    assert!(!bench.saw().allow_kerf);
    // Left out: 24 + 24 = 48, one sheet; the SPF comes to exactly 144.
    assert!(bench.reads("1 sheet of 48\" x 96\""));
    assert!(bench.reads("1 of 144\" (12 ft)"));
    assert!(!bench.reads("1 of 168\" (14 ft)"));
    assert!(
        bench.reads("2 of 120\" (10 ft)"),
        "the Douglas fir is the same"
    );
    bench.show_page(Page::CutList);
    assert_eq!(bench.rows(), cut, "the blade never changes a size to cut");

    bench.show_page(Page::ShoppingList);
    bench.press_with(CTRL, egui::Key::Z);
    assert!(bench.saw().allow_kerf);
    assert!(bench.reads("2 sheets of 48\" x 96\""));
    assert!(bench.reads("1 of 168\" (14 ft)"));
    bench.show_page(Page::CutList);
    assert_eq!(bench.rows(), cut);
}

/// 3. Which parts the lists cover: some layers, and the selection.
#[test]
fn the_lists_cover_the_layers_ticked_or_the_selection() {
    let mut bench = reference_bench("lists-scope");
    bench.show_page(Page::CutList);

    bench.radio(Cover::Layers.name());
    assert_eq!(bench.rows().len(), 10, "every layer starts ticked");
    bench.checkbox("Base");
    let rows = bench.rows();
    // The plan's lines in the Top layer: the top, the long and short
    // edging, and the vise jaw.
    assert_eq!(rows.len(), 4, "{rows:#?}");
    for (row, start) in rows.iter().zip([
        TOP,
        "4/4 hardwood, 2, Long edging, ",
        "4/4 hardwood, 2, Short edging, ",
        "8/4 hardwood, 1, Vise jaw, ",
    ]) {
        assert!(row.starts_with(start), "{row:?} starts with {start:?}");
    }
    bench.checkbox("Top");
    assert!(bench.rows().is_empty());
    assert!(bench.reads(nothing_to_list(bench.session(), Cover::Layers)));
    assert!(
        !bench.session().is_changed(),
        "the scope is not the project's"
    );

    bench.radio(Cover::Selection.name());
    assert!(bench.reads(nothing_to_list(bench.session(), Cover::Selection)));
    // Two parts selected in the model, by the keyboard: the first two,
    // which are legs.
    bench.show_page(Page::Model);
    bench.press(egui::Key::PageDown);
    bench.press_with(egui::Modifiers::SHIFT, egui::Key::PageDown);
    assert_eq!(bench.selected(), [1, 2]);
    bench.show_page(Page::CutList);
    let rows = bench.rows();
    assert_eq!(rows.len(), 1, "{rows:#?}");
    assert!(rows[0].starts_with("4x4, 2, Leg, "), "{rows:?}");
}

/// A layer added after the Layers cover was chosen starts ticked, so its
/// parts stay on the lists.
#[test]
fn a_layer_added_later_is_ticked() {
    let mut bench = reference_bench("lists-new-layer");
    bench.show_page(Page::CutList);
    bench.radio(Cover::Layers.name());
    assert_eq!(bench.rows().len(), 10);
    // A new layer, and the vise jaw (part 22, alone on its line) moved
    // into it.
    let session = bench.harness.state_mut().session_mut();
    let layer = session.add_layer().expect("a layer is added");
    let jaw = session
        .document()
        .parts()
        .iter()
        .find(|part| part.name == "Vise jaw")
        .expect("the bench has a vise jaw")
        .id;
    session.select_only(jaw);
    session
        .move_selected_to_layer(layer)
        .expect("the jaw is moved");
    bench.harness.run();
    let name = bench
        .session()
        .document()
        .layer(layer)
        .expect("the new layer")
        .name
        .clone();
    assert_eq!(
        bench
            .harness
            .get_by_role_and_label(egui::Role::CheckBox, &name)
            .accesskit_node()
            .toggled(),
        Some(egui::accesskit::Toggled::True),
        "the new layer is ticked"
    );
    let rows = bench.rows();
    assert_eq!(rows.len(), 10, "the jaw is still listed: {rows:#?}");
    assert!(rows.iter().any(|row| row.contains("Vise jaw")));
}

/// Under the Selection cover a line is not a button: a click on it
/// changes nothing, and the list stays as it is.
#[test]
fn under_the_selection_cover_a_line_is_not_a_button() {
    let mut bench = reference_bench("lists-selection-lines");
    bench.show_page(Page::CutList);
    // The four legs and the top: two lines.
    bench
        .harness
        .state_mut()
        .session_mut()
        .select_parts(&[1, 2, 3, 4, 15].map(PartId::new));
    bench.radio(Cover::Selection.name());
    assert_eq!(bench.rows().len(), 2, "{:#?}", bench.rows());
    bench.click_row_starting(TOP);
    bench.harness.run();
    assert_eq!(bench.selected(), [1, 2, 3, 4, 15], "the selection stands");
    assert_eq!(bench.rows().len(), 2);
    assert_eq!(
        bench.row_starting(TOP).accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::False),
        "no line is marked: the list is the selection"
    );
}

/// 4. A click on a line selects its parts, and the model shows them
///    selected.
#[test]
fn a_line_clicked_selects_its_parts() {
    let mut bench = reference_bench("lists-select");
    bench.show_page(Page::CutList);

    bench.click_row_starting(TOP);
    bench.harness.run();
    assert_eq!(bench.selected(), [15]);
    assert_eq!(
        bench.row_starting(TOP).accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    assert_eq!(
        bench.row_starting(LONG_RAILS).accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::False)
    );
    bench.show_page(Page::Model);
    assert_eq!(bench.shown_in(properties::NAME), "Top");

    bench.show_page(Page::CutList);
    bench.click_row_starting(LONG_RAILS);
    bench.harness.run();
    assert_eq!(bench.selected(), [5, 6, 9, 10]);
    bench.show_page(Page::Model);
    assert!(bench.reads(&properties::count_heading(4)));
}

/// 5. The blade's width, typed, and a width the model refuses.
#[test]
fn the_blade_width_is_typed_and_a_wrong_one_refused() {
    let mut bench = reference_bench("lists-blade");
    bench.show_page(Page::Layout);
    assert!(bench.reads_in("3 3/4\" left over"), "the plan's 1/8 blade");

    bench.enter(BLADE, "3/32");
    assert_eq!(bench.saw().kerf, Length::from_nm(3 * INCH / 32));
    assert!(bench.saw().allow_kerf);
    // By hand, with the blade 3/32: the Douglas fir 2x4s are still two to
    // a board of 120 (three take 58 x 3 + 2 x 3/32 = 174 3/16, more than
    // 168), and each has 120 - (58 + 3/32 + 58) - 3/32 = 3 13/16 left.
    assert!(
        bench.reads_in("Long apron 58\", Long apron 58\"; 3 13/16\" left over"),
        "the left over follows the blade"
    );
    // The seven SPF parts need 144 + 6 x 3/32 = 144 9/16, so a board of
    // 168, and 168 - 144 9/16 - 3/32 = 23 11/32 is left.
    assert!(bench.reads_in("23 11/32\" left over"));
    assert!(!bench.reads_in("3 3/4\" left over"));
    assert_eq!(bench.session().undo_label(), Some("Set the blade's width"));

    bench.enter(BLADE, "2");
    let refused = ModelError::BadKerf(Length::from_nm(2 * INCH)).to_string();
    assert_eq!(bench.saw().kerf, Length::from_nm(3 * INCH / 32));
    assert!(bench.app().status().is_refusal());
    assert!(bench.status().ends_with(&refused), "{}", bench.status());
    assert!(bench.reads(&format!("{NOT_CHANGED} {refused}")));
    assert_eq!(
        bench.shown_in(BLADE),
        "2",
        "the entry stays to be put right"
    );
}

/// A length the units round is kept exactly when its field is entered
/// with it as shown: a stock sold in 2440 mm, in inches, shows
/// `~96 1/16"` or `~96.063"` (2440 / 25.4 = 96.0630 in), and adding 120
/// to the list leaves 2440 mm to the nanometre. Undo gives the list back.
#[test]
fn a_rounded_length_sold_is_kept_when_another_is_added() {
    let millimetre = 1_000_000;
    let sold = Length::from_nm(2440 * millimetre);
    let legs = kerf_core::StockId::new("4x4");
    for units in [
        kerf_core::Units::FractionalInches,
        kerf_core::Units::DecimalInches,
    ] {
        let mut bench = reference_bench("lists-rounded-lengths");
        let session = bench.harness.state_mut().session_mut();
        session.set_units(units).expect("the units are set");
        session
            .set_stock_lengths(&legs, vec![sold])
            .expect("the lengths are set");
        bench.harness.run();
        bench.show_page(Page::Layout);
        let field = lengths_field("4x4");
        let shown = bench.shown_in(&field);
        assert!(shown.starts_with('~'), "{shown} is rounded");
        let added = match units {
            kerf_core::Units::DecimalInches => "120\"",
            _ => "120",
        };
        bench.enter(&field, &format!("{shown}, {added}"));
        let lengths = |bench: &Bench| {
            bench
                .session()
                .document()
                .stock(&legs)
                .expect("the 4x4")
                .lengths
                .clone()
        };
        assert_eq!(
            lengths(&bench),
            [sold, Length::from_nm(120 * INCH)],
            "{units:?}"
        );
        bench.press_with(CTRL, egui::Key::Z);
        assert_eq!(lengths(&bench), [sold], "{units:?}");
    }

    // The blade's width, 3 mm, shows rounded, `~1/8"` (3 / 25.4 = 0.118
    // in); entered as shown, it stays 3 mm and nothing is changed.
    let mut bench = reference_bench("lists-rounded-blade");
    let blade = Length::from_nm(3 * millimetre);
    let saw = bench.saw();
    bench
        .harness
        .state_mut()
        .session_mut()
        .set_saw(Saw { kerf: blade, ..saw })
        .expect("the blade is set");
    bench.harness.run();
    bench.show_page(Page::CutList);
    let shown = bench.shown_in(BLADE);
    assert!(shown.starts_with('~'), "{shown} is rounded");
    let undo = bench.session().undo_label().map(str::to_owned);
    bench.enter(BLADE, &shown);
    assert_eq!(bench.saw().kerf, blade);
    assert_eq!(bench.session().undo_label().map(str::to_owned), undo);
}

/// 6. The lengths a stock is sold in.
#[test]
fn the_lengths_a_stock_is_sold_in_are_typed_and_cleared() {
    let mut bench = reference_bench("lists-lengths");
    bench.show_page(Page::Layout);
    let field = lengths_field("4x4");
    // The catalogue lists none for a 4x4: four legs of 35 1/4 come to 141.
    assert_eq!(bench.shown_in(&field), "");
    assert!(bench.reads(NO_LENGTHS_HINT));
    let in_all = &legs_in_all(&bench);
    assert!(bench.reads(in_all));

    bench.enter(&field, "96");
    // By hand, with the blade 1/8: two legs take 35 1/4 + 1/8 + 35 1/4 =
    // 70 5/8, three take 106, more than 96. So two boards of 96, two legs
    // on each, and 96 - 70 5/8 - 1/8 = 25 1/4 left on each.
    for number in [1, 2] {
        assert!(
            bench.reads(&format!(
                "Board {number}, 96\" (8 ft): Leg 35 1/4\", Leg 35 1/4\"; 25 1/4\" left over"
            )),
            "board {number}"
        );
    }
    assert!(!bench.reads("Board 3, 96\" (8 ft): Leg 35 1/4\", Leg 35 1/4\"; 25 1/4\" left over"));
    // Each leg is drawn, and can be pointed at.
    for leg in 1..=4 {
        assert!(
            bench.reads(&format!("Leg (part {leg}), 35 1/4\"")),
            "leg {leg}"
        );
    }
    assert!(!bench.reads(in_all));
    assert_eq!(bench.shown_in(&field), "96\"");
    assert_eq!(
        bench.session().undo_label(),
        Some("Set the lengths 4x4 is sold in")
    );

    bench.clear_and_enter(&field);
    assert!(bench.reads(in_all), "the total line is back");
    assert!(
        bench
            .session()
            .document()
            .stock(&kerf_core::StockId::new("4x4"))
            .is_some_and(|stock| stock.lengths.is_empty())
    );

    // Each was one step.
    bench.press_with(CTRL, egui::Key::Z);
    assert!(bench.reads("Board 2, 96\" (8 ft): Leg 35 1/4\", Leg 35 1/4\"; 25 1/4\" left over"));
    bench.press_with(CTRL, egui::Key::Z);
    assert!(bench.reads(in_all));
    assert!(!bench.session().is_changed());

    // A bad entry is refused with the reader's words, and nothing changes.
    bench.enter(&field, "96, 12x");
    assert!(bench.reads(in_all));
    assert!(!bench.session().is_changed());
    assert!(
        bench.reads_in(NOT_CHANGED),
        "the reason is beside the field"
    );
    // A length of nothing is refused with the model's words.
    bench.enter(&field, "0, 96");
    assert!(!bench.session().is_changed());
    assert!(bench.app().status().is_refusal());
}

/// 7. Saving a list as CSV.
#[test]
fn a_list_is_saved_as_csv_and_never_as_a_project() {
    let mut bench = reference_bench("lists-csv");
    bench.show_page(Page::CutList);
    bench.click(SAVE_CSV);
    assert_eq!(
        *bench.dialog(),
        Dialog::SaveList {
            list: Saved::CutList
        }
    );
    assert!(bench.reads(Saved::CutList.heading()));
    assert_eq!(bench.shown_in(NAME_FIELD), "reference-bench-cut-list.csv");
    bench.click("Save");
    assert_eq!(*bench.dialog(), Dialog::None);
    let file = bench.folder.path().join("reference-bench-cut-list.csv");
    let (document, derived) = (bench.session().document(), bench.session().derived());
    let scope = kerf_io::shop::Scope::Project;
    let expected = kerf_io::shop::csv::cut_list_csv(
        document,
        &kerf_io::shop::cut_list(document, derived, &scope),
    );
    assert_eq!(
        std::fs::read(&file).expect("the file is written"),
        expected.into_bytes()
    );
    assert_eq!(
        bench.status(),
        "Saved the cut list as reference-bench-cut-list.csv."
    );

    // The shopping list, from the File menu.
    bench.click("File");
    bench.click(menu::EXPORT);
    bench
        .entry(&menu::export_entry(Saved::ShoppingList))
        .click();
    bench.harness.remove_cursor();
    bench.harness.run();
    assert_eq!(
        *bench.dialog(),
        Dialog::SaveList {
            list: Saved::ShoppingList
        }
    );
    assert_eq!(
        bench.shown_in(NAME_FIELD),
        "reference-bench-shopping-list.csv"
    );
    bench.press(egui::Key::Enter);
    let file = bench
        .folder
        .path()
        .join("reference-bench-shopping-list.csv");
    let (document, derived) = (bench.session().document(), bench.session().derived());
    let plan = kerf_io::shop::plan(document, derived, &scope);
    let expected = kerf_io::shop::csv::shopping_list_csv(
        document,
        &kerf_io::shop::shopping_list(document, &plan),
    );
    assert_eq!(
        std::fs::read(&file).expect("the file"),
        expected.into_bytes()
    );

    // Never onto a project file, even the project's own.
    let project = bench.folder.path().join("reference-bench.kerf");
    let before = std::fs::read(&project).expect("the project");
    bench.click(SAVE_CSV);
    bench.type_into(NAME_FIELD, "reference-bench.kerf");
    bench.press(egui::Key::Enter);
    assert_eq!(
        *bench.dialog(),
        Dialog::SaveList {
            list: Saved::CutList
        },
        "the dialog stays open"
    );
    assert!(bench.reads_in("is for a project, and this is not one"));
    assert_eq!(std::fs::read(&project).expect("the project"), before);
    bench.press(egui::Key::Escape);
    assert_eq!(*bench.dialog(), Dialog::None);
}

/// 8. The model's camera is kept while a list is on show.
#[test]
fn the_camera_is_where_it_was_after_a_list() {
    let mut bench = reference_bench("lists-camera");
    bench.pointer_drag(80.0, 30.0);
    let camera = bench.camera();
    for page in [Page::CutList, Page::ShoppingList, Page::Layout, Page::Model] {
        bench.show_page(page);
    }
    assert_eq!(bench.camera(), camera);
    // The View menu switches as the tabs do.
    bench.choose("View", Page::Layout.name());
    assert_eq!(bench.app().shop().page, Page::Layout);
    bench.choose("View", Page::Model.name());
    assert_eq!(bench.app().shop().page, Page::Model);
    assert_eq!(bench.camera(), camera);
}

/// A drag in the model ends when a list is shown, as Escape ends it.
#[test]
fn a_drag_in_hand_ends_when_a_list_is_shown() {
    let mut bench = reference_bench("lists-drag");
    let leg = bench.place_of(PartId::new(1));
    let document = bench.session().document().clone();
    bench.hold_and_move(leg, &[leg + egui::vec2(40.0, 0.0)], egui::Modifiers::NONE);
    assert!(bench.app().view().is_changing(), "the leg is in hand");
    // The tab is chosen while the button is still down, as a screen
    // reader chooses it.
    bench
        .harness
        .get_by_label(Page::CutList.name())
        .click_accesskit();
    bench.harness.run();
    assert_eq!(bench.app().shop().page, Page::CutList);
    assert!(!bench.app().view().is_dragging());
    bench.let_go(leg + egui::vec2(40.0, 0.0));
    assert_eq!(*bench.session().document(), document, "nothing moved");
}

/// 9. A click lands once while the lines under it change.
#[test]
fn a_click_lands_once_while_the_lines_change() {
    let mut bench = reference_bench("lists-click");
    bench.show_page(Page::ShoppingList);
    let in_all = &legs_in_all(&bench);
    assert!(bench.reads(in_all));

    // The button goes down on the tick box. Before it comes up the
    // project changes from elsewhere, as a worker's answer changed the
    // notices in milestone 2: the 4x4 is given lengths, and its line and
    // its notes change under the pointer.
    let tick = bench
        .harness
        .get_by_role_and_label(egui::Role::CheckBox, ALLOW_BLADE)
        .rect()
        .center();
    bench.harness.hover_at(tick);
    bench.harness.event(egui::Event::PointerButton {
        pos: tick,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    bench.harness.step();
    let legs = kerf_core::StockId::new("4x4");
    bench
        .harness
        .state_mut()
        .session_mut()
        .set_stock_lengths(&legs, vec![Length::from_nm(96 * INCH)])
        .expect("the lengths are taken");
    bench.harness.step();
    bench.harness.step();
    assert!(bench.reads("2 of 96\" (8 ft)"), "the lines changed");
    assert!(!bench.reads(in_all));
    bench.harness.event(egui::Event::PointerButton {
        pos: tick,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    bench.harness.run();
    assert!(!bench.saw().allow_kerf, "the click landed");
    assert_eq!(
        bench.session().undo_label(),
        Some("Leave the blade out of layouts"),
        "once"
    );
    bench.press_with(CTRL, egui::Key::Z);
    assert!(bench.saw().allow_kerf);
    assert_eq!(
        bench.session().undo_label(),
        Some("Set the lengths 4x4 is sold in")
    );

    // Clicks one after the other, each changing the lines below: each
    // lands once.
    bench.checkbox(ALLOW_BLADE);
    assert!(!bench.saw().allow_kerf);
    bench.checkbox(ALLOW_BLADE);
    assert!(bench.saw().allow_kerf);
    assert_eq!(
        bench.session().undo_label(),
        Some("Allow for the blade in layouts")
    );
}

/// The lists are worked out when the project or the parts covered change,
/// and not on every frame.
#[test]
fn the_lists_are_worked_out_only_when_something_changes() {
    let mut bench = reference_bench("lists-workings");
    bench.show_page(Page::CutList);
    let worked = bench.app().shop().workings();
    for _ in 0..5 {
        bench
            .harness
            .hover_at(egui::pos2(700.0, 300.0 + rand_ish()));
        bench.harness.step();
    }
    assert_eq!(bench.app().shop().workings(), worked);
    bench.checkbox(ALLOW_BLADE);
    assert_eq!(bench.app().shop().workings(), worked + 1);
}

/// A small wobble for the pointer, so that each frame has something new.
fn rand_ish() -> f32 {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    (NEXT.fetch_add(7, Ordering::Relaxed) % 40) as f32
}

/// 10. Pictures of the lists, to look at.
#[test]
fn pictures_of_the_lists() {
    let mut bench = reference_bench("lists-pictures");
    for (page, name) in [
        (Page::CutList, "lists-cut-list"),
        (Page::ShoppingList, "lists-shopping-list"),
        (Page::Layout, "lists-layout"),
    ] {
        bench.show_page(page);
        if let Some(path) = keep(name, &bench.window()) {
            println!("kerf-app picture: {}", path.display());
        }
    }
    bench.checkbox(ALLOW_BLADE);
    if let Some(path) = keep("lists-layout-blade-left-out", &bench.window()) {
        println!("kerf-app picture: {}", path.display());
    }
    // The legs laid out on boards of 96, with one selected; and the line
    // of the long rails selected in the cut list.
    bench.enter(&lengths_field("4x4"), "96");
    bench.harness.get_by_label("Leg (part 2), 35 1/4\"").click();
    bench.harness.remove_cursor();
    bench.harness.run();
    assert_eq!(bench.selected(), [2]);
    if let Some(path) = keep("lists-layout-legs", &bench.window()) {
        println!("kerf-app picture: {}", path.display());
    }
    bench.show_page(Page::CutList);
    bench.click_row_starting(LONG_RAILS);
    bench.harness.remove_cursor();
    bench.harness.run();
    if let Some(path) = keep("lists-cut-list-selected", &bench.window()) {
        println!("kerf-app picture: {}", path.display());
    }
    // At the smallest the window may be, the middle is 320 points across.
    bench
        .harness
        .set_size(egui::Vec2::from(crate::SMALLEST_SIZE));
    bench.harness.run();
    for (page, name) in [
        (Page::CutList, "lists-smallest-cut-list"),
        (Page::Layout, "lists-smallest-layout"),
    ] {
        bench.show_page(page);
        if let Some(path) = keep(name, &bench.window()) {
            println!("kerf-app picture: {}", path.display());
        }
    }

    let mut empty = Bench::new("lists-pictures-empty");
    empty.show_page(Page::CutList);
    assert!(empty.reads(nothing_to_list(empty.session(), Cover::Project)));
    assert!(empty.rows().is_empty());
    if let Some(path) = keep("lists-empty-cut-list", &empty.window()) {
        println!("kerf-app picture: {}", path.display());
    }
}

/// What `kerf_io`'s words say to buy of the 4x4, which lists no lengths:
/// four legs of 35 1/4, 141 in all, by hand.
fn legs_in_all(bench: &Bench) -> String {
    let (document, derived) = (bench.session().document(), bench.session().derived());
    let plan = kerf_io::shop::plan(document, derived, &kerf_io::shop::Scope::Project);
    let shopping = kerf_io::shop::shopping_list(document, &plan);
    let legs = shopping
        .lines
        .iter()
        .find(|line| line.stock.as_str() == "4x4")
        .expect("the legs are bought");
    let said = kerf_io::shop::words::buy(document, legs);
    assert!(said.contains("141\""), "{said}");
    said
}

/// What a node says: a label's words are its value in AccessKit, and any
/// other node's are its label.
fn read_label(node: &egui_kittest::kittest::AccessKitNode<'_>) -> Option<String> {
    if node.role() == egui::Role::Label {
        node.value()
    } else {
        node.label()
    }
}

/// The lists at the smallest the window may be. What to buy of a sheet,
/// `2 sheets of 48" x 96"`, keeps the lists' one rule, the PDF's too: its
/// size, a measure, cannot break, so the cell is at most two lines, `2
/// sheets of` and `48" x 96"`. A project whose joints bring dowels and
/// pocket screws is drawn too, with its small tables of what to make and
/// what to buy, to be looked at.
#[test]
fn the_lists_at_the_smallest_window() {
    let mut bench = reference_bench("lists-smallest");
    bench
        .harness
        .set_size(egui::Vec2::from(crate::SMALLEST_SIZE));
    bench.harness.run();
    bench.show_page(Page::ShoppingList);
    // Only the size's two spaces cannot break.
    let sheets = "2 sheets of 48\"\u{a0}x\u{a0}96\"";
    assert_eq!(
        kerf_io::shop::words::kept_whole("2 sheets of 48\" x 96\""),
        sheets
    );
    let cell = bench.harness.get_by_label(sheets).rect();
    let heading = bench.harness.get_by_label("Buy").rect();
    assert!(
        cell.height() < heading.height() * 2.5,
        "the sheets' cell runs onto a third line: {cell:?} against {heading:?}"
    );
    if let Some(path) = keep("lists-smallest-shopping-list", &bench.window()) {
        println!("kerf-app picture: {}", path.display());
    }

    // The reference bench with its tenons made dowels and pocket screws,
    // one kind after the other.
    let folder = TestFolder::new("lists-smallest-accessories");
    let sample =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/reference-bench.kerf");
    let text = std::fs::read_to_string(&sample).expect("the reference bench is read");
    let mut turn = 0;
    let changed: Vec<String> = text
        .lines()
        .map(|line| {
            if line == "kind = \"mortise-and-tenon\"" {
                turn += 1;
                let kind = if turn % 2 == 0 {
                    "dowel"
                } else {
                    "pocket-screw"
                };
                format!("kind = \"{kind}\"")
            } else {
                line.to_owned()
            }
        })
        .collect();
    let file = folder.path().join("accessories.kerf");
    std::fs::write(&file, changed.join("\n")).expect("the project is written");
    let copies = Autosave::in_folder(folder.path().join("copies"));
    let (session, not_opened) = crate::open_session(Some(&file), Some(copies)).expect("a session");
    assert_eq!(not_opened, None);
    let mut bench = Bench::start(folder, session, Setup::default());
    bench
        .harness
        .set_size(egui::Vec2::from(crate::SMALLEST_SIZE));
    bench.harness.run();
    let kinds: std::collections::BTreeSet<String> = bench
        .session()
        .document()
        .joints()
        .iter()
        .map(|joint| joint.kind.clone())
        .collect();
    assert_eq!(
        kinds.into_iter().collect::<Vec<_>>(),
        ["dowel", "pocket-screw"]
    );
    for (page, foot, name) in [
        (
            Page::CutList,
            // The last line: dowels and pocket screws are bought, so
            // the cut list has nothing more to make.
            "Vise jaw",
            "lists-smallest-accessories-cut-list",
        ),
        (
            Page::ShoppingList,
            kerf_io::shop::words::HARDWARE,
            "lists-smallest-accessories-shopping-list",
        ),
    ] {
        bench.show_page(page);
        // Scrolled down to the foot of the list.
        bench.harness.get_by_label(foot).scroll_to_me();
        bench.harness.run();
        if let Some(path) = keep(name, &bench.window()) {
            println!("kerf-app picture: {}", path.display());
        }
    }
}
