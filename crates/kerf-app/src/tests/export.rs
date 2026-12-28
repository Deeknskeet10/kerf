// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! File > Export: the lists as PDF and the model as 3MF and STL, worked out
//! and written on the worker, of the project as it stood when they were
//! asked for, and the shared wording of the lists on their pages.
//!
//! The bytes a file should hold are what `kerf_io::export` gives for the
//! same document, worked out afresh in the test, never read from a stored
//! file. What a person can count, such as the 22 parts, is written by hand.

use std::time::{Duration, Instant};

use eframe::egui;
use kerf_core::{Document, Length, PartId};
use kerf_io::export::{self, Body, ModelPart, words::ModelFile};
use kerf_io::shop::{self as io_shop, Scope};
use kerf_joints::{Registry, derive};

use super::shop::reference_bench;
use super::{Bench, keep};
use crate::app::Dialog;
use crate::files::in_app::NAME_FIELD;
use crate::panels::lists::SAVE_PDF;
use crate::panels::menu;
use crate::shop::{Cover, Page, Saved};

impl Bench {
    /// Chooses an entry of File > Export.
    fn export(&mut self, saved: Saved) {
        self.click("File");
        self.click(menu::EXPORT);
        self.entry(&menu::export_entry(saved)).click();
        self.harness.remove_cursor();
        self.harness.run();
    }

    /// Runs frames until the export under way is written, or a few
    /// seconds have passed.
    fn wait_for_export(&mut self) {
        let start = Instant::now();
        while self.app().exporting().is_some() {
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "the export is written within a minute"
            );
            std::thread::sleep(Duration::from_millis(5));
            self.harness.step();
        }
        self.harness.run();
    }
}

/// What `kerf_io::export` writes for the model of `document`, every part
/// worked out afresh, and how many parts have a joint that does not fit.
fn what_kerf_io_writes(document: &Document, file: ModelFile) -> (Vec<u8>, usize) {
    let derived = derive(document, &Registry::builtin());
    let parts = export::model_parts(document, &derived, &Scope::Project, |_| None)
        .expect("every part of the bench has a shape");
    let bodies: Vec<Body<'_>> = parts.iter().map(ModelPart::body).collect();
    let bytes = match file {
        ModelFile::Stl => export::stl(&bodies),
        ModelFile::ThreeMf => export::three_mf(&bodies),
    }
    .expect("the bench is written");
    (bytes, parts.iter().filter(|part| part.unsure).count())
}

/// The lists of `scope` as a PDF titled `title`.
fn lists_bytes(document: &Document, scope: &Scope, title: &str) -> Vec<u8> {
    let derived = derive(document, &Registry::builtin());
    let cut = io_shop::cut_list(document, &derived, scope);
    let plan = io_shop::plan(document, &derived, scope);
    let shopping = io_shop::shopping_list(document, &plan);
    export::lists_pdf(document, title, &cut, &plan, &shopping).expect("the lists are written")
}

/// 1. The lists as PDF, of the whole project and of the layer Top.
#[test]
fn the_lists_are_written_as_pdf_for_the_scope_on_show() {
    let mut bench = reference_bench("export-pdf");
    bench.export(Saved::Lists);
    assert_eq!(*bench.dialog(), Dialog::SaveList { list: Saved::Lists });
    assert!(bench.reads(Saved::Lists.heading()));
    assert_eq!(bench.shown_in(NAME_FIELD), "reference-bench-lists.pdf");
    bench.press(egui::Key::Enter);
    bench.wait_for_export();
    let file = bench.folder.path().join("reference-bench-lists.pdf");
    let document = bench.session().document().clone();
    let expected = lists_bytes(&document, &Scope::Project, "reference-bench");
    assert!(
        std::fs::read(&file).expect("the PDF is written") == expected,
        "the PDF is the one kerf_io gives"
    );
    // The bench has 22 parts.
    assert_eq!(
        bench.status(),
        format!(
            "Wrote reference-bench-lists.pdf: {}.",
            export::words::lists_written(22)
        )
    );

    // The layer Top alone, by the button on a list's page.
    bench.show_page(Page::CutList);
    bench.radio(Cover::Layers.name());
    bench.checkbox("Base");
    bench.click(SAVE_PDF);
    assert_eq!(*bench.dialog(), Dialog::SaveList { list: Saved::Lists });
    bench.type_into(NAME_FIELD, "top");
    bench.press(egui::Key::Enter);
    bench.wait_for_export();
    let top = document
        .layers()
        .iter()
        .find(|layer| layer.name == "Top")
        .expect("the bench has a layer Top")
        .id;
    let scope = Scope::Layers(vec![top]);
    let title = export::words::lists_title(&document, "reference-bench", &scope);
    assert_eq!(title, "reference-bench, layer Top only");
    let written = std::fs::read(bench.folder.path().join("top.pdf")).expect("the PDF");
    assert!(written == lists_bytes(&document, &scope, &title));
    assert!(
        written != expected,
        "the layer's lists are not the project's"
    );
    // The Top layer holds the top, two long and two short edgings and the
    // vise jaw: 1 + 2 + 2 + 1 = 6 parts.
    assert_eq!(
        bench.status(),
        format!("Wrote top.pdf: {}.", export::words::lists_written(6))
    );
}

/// 2. The model as 3MF and as STL, every part whatever the scope, and the
///    words the command line says.
#[test]
fn the_model_is_written_as_3mf_and_stl() {
    let mut bench = reference_bench("export-model");
    // The lists cover one layer: the model is still every part.
    bench.show_page(Page::CutList);
    bench.radio(Cover::Layers.name());
    bench.checkbox("Base");
    let document = bench.session().document().clone();
    assert_eq!(document.parts().len(), 22);

    bench.export(Saved::ThreeMf);
    assert!(bench.reads(Saved::ThreeMf.heading()));
    assert_eq!(bench.shown_in(NAME_FIELD), "reference-bench.3mf");
    bench.press(egui::Key::Enter);
    bench.wait_for_export();
    let (expected, unsure) = what_kerf_io_writes(&document, ModelFile::ThreeMf);
    assert!(
        std::fs::read(bench.folder.path().join("reference-bench.3mf")).expect("the 3MF")
            == expected
    );
    assert_eq!(
        bench.status(),
        format!(
            "Wrote reference-bench.3mf: {}.",
            export::words::model_written(ModelFile::ThreeMf, 22, unsure)
        )
    );

    bench.export(Saved::Stl);
    assert_eq!(bench.shown_in(NAME_FIELD), "reference-bench.stl");
    bench.press(egui::Key::Enter);
    bench.wait_for_export();
    let (expected, unsure) = what_kerf_io_writes(&document, ModelFile::Stl);
    assert!(
        std::fs::read(bench.folder.path().join("reference-bench.stl")).expect("the STL")
            == expected
    );
    let said = format!(
        "Wrote reference-bench.stl: {}. {}",
        export::words::model_written(ModelFile::Stl, 22, unsure),
        export::words::TOUCHING_PARTS
    );
    assert_eq!(bench.status(), said);
}

/// 3 and 4. An export asked for while the worker is held back, with the
///    meshes not yet worked out: the window answers meanwhile, says what it
///    is writing, refuses a second export in words, and the file is of the
///    project as it stood when it was asked for, though the project changes
///    before it is written.
#[test]
fn an_export_waits_for_the_worker_and_is_of_the_project_as_asked() {
    let mut bench = reference_bench("export-held");
    // The worker is held, and a joined part changed, so that its new
    // finished solid is asked for and not worked out: a long apron, 58
    // long, is made 57.
    let release = bench.app().shaper().hold();
    bench
        .harness
        .state_mut()
        .session_mut()
        .set_length(PartId::new(5), Length::from_nm(57 * Length::NM_PER_INCH))
        .expect("the apron is shortened");
    bench.harness.run();
    let apron = bench
        .session()
        .shaped(PartId::new(5))
        .expect("the apron is derived")
        .solid
        .clone();
    assert!(
        !bench.app().shaper().has(&apron),
        "the apron's mesh is not worked out"
    );

    bench.export(Saved::ThreeMf);
    bench.press(egui::Key::Enter);
    assert_eq!(*bench.dialog(), Dialog::None);
    assert!(bench.app().exporting().is_some());
    assert!(bench.reads("Writing reference-bench.3mf\u{2026}"));
    let asked = bench.session().document().clone();

    // The window answers: a tab is chosen, a line selected.
    bench.show_page(Page::CutList);
    bench.row_starting("3/4 plywood, 1, Top, ").click();
    bench.harness.run();
    assert_eq!(bench.selected(), [15]);
    // A second export is refused in words, and no dialog opens for it.
    bench.export(Saved::Lists);
    assert_eq!(*bench.dialog(), Dialog::None);
    assert_eq!(
        bench.status(),
        "Not done: Kerf is still writing reference-bench.3mf; ask again once it is written"
    );
    assert!(
        bench.reads("Writing reference-bench.3mf\u{2026}"),
        "still said"
    );
    if let Some(path) = keep("export-writing", &bench.window()) {
        println!("kerf-app picture: {}", path.display());
    }

    // The project changes before the file is written: leg 1 is made 30
    // long.
    bench
        .harness
        .state_mut()
        .session_mut()
        .set_length(PartId::new(1), Length::from_nm(30 * Length::NM_PER_INCH))
        .expect("the leg is shortened");
    bench.harness.run();
    assert_ne!(*bench.session().document(), asked);

    release.send(()).expect("the worker is held");
    bench.wait_for_export();
    let (expected, unsure) = what_kerf_io_writes(&asked, ModelFile::ThreeMf);
    let (now, _) = what_kerf_io_writes(bench.session().document(), ModelFile::ThreeMf);
    let written = std::fs::read(bench.folder.path().join("reference-bench.3mf")).expect("the 3MF");
    assert!(written == expected, "the file is of the project as asked");
    assert!(written != now, "and not of the project as it is now");
    assert_eq!(
        bench.status(),
        format!(
            "Wrote reference-bench.3mf: {}.",
            export::words::model_written(ModelFile::ThreeMf, 22, unsure)
        )
    );
    assert!(!bench.reads_in("Writing reference-bench"));
}

/// While the worker writes an export, closing the window is refused in
/// words, by its close button and by Quit, and a list for a spreadsheet
/// is still saved at once. Once the file is written the window closes, and
/// no hidden file is left beside it.
#[test]
fn an_export_in_hand_holds_the_window_and_lets_a_csv_through() {
    let mut bench = reference_bench("export-close");
    let release = bench.app().shaper().hold();
    bench.export(Saved::Stl);
    bench.press(egui::Key::Enter);
    assert!(bench.app().exporting().is_some());

    let refused =
        "Not done: Kerf is still writing reference-bench.stl; close the window once it is written";
    bench.ask_to_close();
    assert!(bench.put_the_close_off(), "the window stays open");
    assert!(!bench.asked_to_close());
    assert_eq!(bench.status(), refused);
    bench.harness.run();
    bench.click("File");
    bench.click("Quit");
    assert!(!bench.asked_to_close());
    assert_eq!(bench.status(), refused);
    assert!(bench.app().exporting().is_some(), "the export is not lost");

    // A list for a spreadsheet goes through meanwhile.
    bench.export(Saved::CutList);
    assert_eq!(
        *bench.dialog(),
        Dialog::SaveList {
            list: Saved::CutList
        }
    );
    bench.press(egui::Key::Enter);
    assert_eq!(
        bench.status(),
        "Saved the cut list as reference-bench-cut-list.csv."
    );
    assert!(
        bench
            .folder
            .path()
            .join("reference-bench-cut-list.csv")
            .is_file()
    );
    assert!(bench.app().exporting().is_some());

    release.send(()).expect("the worker is held");
    bench.wait_for_export();
    let (expected, _) = what_kerf_io_writes(bench.session().document(), ModelFile::Stl);
    assert!(
        std::fs::read(bench.folder.path().join("reference-bench.stl")).expect("the STL")
            == expected
    );
    // Only the files asked for are there: no hidden file beside them.
    let mut names: Vec<String> = std::fs::read_dir(bench.folder.path())
        .expect("the folder")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name.starts_with('.') || name.starts_with("reference-bench"))
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "reference-bench-cut-list.csv",
            "reference-bench.kerf",
            "reference-bench.stl"
        ]
    );
    bench.ask_to_close();
    assert!(!bench.put_the_close_off(), "now the window closes");
}

/// 5. A `.kerf` name is refused for each, and a folder that cannot be
///    written to is said, with nothing left behind.
#[test]
fn an_export_is_never_a_project_and_a_folder_refused_is_said() {
    let mut bench = reference_bench("export-refused");
    let project = bench.folder.path().join("reference-bench.kerf");
    let before = std::fs::read(&project).expect("the project");
    for saved in [Saved::Lists, Saved::ThreeMf, Saved::Stl] {
        bench.export(saved);
        bench.type_into(NAME_FIELD, "reference-bench.kerf");
        bench.press(egui::Key::Enter);
        assert_eq!(
            *bench.dialog(),
            Dialog::SaveList { list: saved },
            "the dialog stays open"
        );
        assert!(bench.reads_in("is for a project, and this is not one"));
        assert!(bench.reads_in(&format!("ends in .{}", saved.extension())));
        bench.press(egui::Key::Escape);
        assert_eq!(*bench.dialog(), Dialog::None);
        assert!(bench.app().exporting().is_none());
    }
    assert_eq!(std::fs::read(&project).expect("the project"), before);

    // The folder cannot be written to: it is taken away after the dialog
    // has gone into it. A read-only folder would do on Linux, but Windows
    // lets new files into a read-only folder; a folder that is not there
    // takes no file on any system.
    let listing = |bench: &Bench| {
        let mut names: Vec<String> = std::fs::read_dir(bench.folder.path())
            .expect("the folder")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    };
    let was = listing(&bench);
    let gone = bench.folder.path().join(GONE);
    for saved in [Saved::Lists, Saved::Stl] {
        std::fs::create_dir(&gone).expect("the folder to take away");
        bench.export(saved);
        // The first time the dialog opens in the project's folder; after
        // that, where it was last used.
        if egui_kittest::kittest::Queryable::query_by_label(&bench.harness, GONE).is_some() {
            bench.click(GONE);
        }
        std::fs::remove_dir(&gone).expect("the folder is taken away");
        bench.click("Save");
        bench.wait_for_export();
        let status = bench.status();
        assert!(status.starts_with("Not done: "), "{status}");
        assert!(!gone.exists(), "the folder is not made again");
        assert_eq!(listing(&bench), was, "nothing is left behind");
    }
}

/// The folder [`an_export_is_never_a_project_and_a_folder_refused_is_said`]
/// takes away under the dialog.
const GONE: &str = "Taken away";

/// 6. The lists say what the PDF and the command line say: each species'
///    total, the cut list's total, the shopping list's totals, and the
///    layout's groups by wood and stock.
#[test]
fn the_lists_say_what_the_pdf_says() {
    let mut bench = reference_bench("export-words");
    bench.show_page(Page::CutList);
    // Douglas fir 4 + 4; plywood 1 + 1; maple 2 + 2; SPF 2 + 4 + 1;
    // walnut 1; in all 8 + 2 + 4 + 7 + 1 = 22.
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

    bench.show_page(Page::ShoppingList);
    let document = bench.session().document().clone();
    let derived = derive(&document, &Registry::builtin());
    let plan = io_shop::plan(&document, &derived, &Scope::Project);
    let shopping = io_shop::shopping_list(&document, &plan);
    let mut species: Vec<_> = shopping
        .lines
        .iter()
        .map(|line| line.species.clone())
        .collect();
    species.dedup();
    assert_eq!(species.len(), 5);
    for each in &species {
        let buys = io_shop::words::species_buys(&document, each, &shopping)
            .expect("the species is on the list");
        assert!(bench.reads(&buys), "{buys}");
    }
    // Each line says what `words` says of it: what to buy, and its notes
    // in one cell. The 4x4 lists no lengths: its longest part is said
    // once, as a note, and not again in what to buy.
    let legs = shopping
        .lines
        .iter()
        .find(|line| line.stock.as_str() == "4x4")
        .expect("the legs are bought");
    for line in &shopping.lines {
        assert!(bench.reads(&io_shop::words::buy(&document, line)));
        let notes = io_shop::words::shopping_notes(&document, line).join("; ");
        if !notes.is_empty() {
            assert!(bench.reads(&notes), "{notes}");
        }
    }
    let buy_legs = io_shop::words::buy(&document, legs);
    // Four legs of 35 1/4 come to 141.
    assert!(buy_legs.contains("141\""), "{buy_legs}");
    assert!(!buy_legs.contains("35 1/4"), "{buy_legs}");

    bench.show_page(Page::Layout);
    for heading in [
        "Douglas fir, 2x4",
        "Douglas fir, 4x4",
        "Fir plywood, 3/4 plywood",
        "Hard maple, 4/4 hardwood",
        "Spruce-pine-fir (SPF), 2x4",
        "Walnut, 8/4 hardwood",
    ] {
        assert!(bench.reads(heading), "{heading}");
    }
    // The 4x4's group: what to buy, then its longest part as a note.
    assert!(bench.reads(&buy_legs));
    for note in io_shop::words::shopping_notes(&document, legs) {
        assert!(bench.reads(&note), "{note}");
    }
    assert!(bench.reads(&io_shop::words::laid_out_for(
        document.units(),
        document.saw()
    )));
}

/// 7. Pictures of File > Export open.
#[test]
fn a_picture_of_the_export_menu() {
    let mut bench = reference_bench("export-menu");
    bench.click("File");
    bench.click(menu::EXPORT);
    for saved in Saved::ALL {
        assert!(bench.entry_is_offered(&menu::export_entry(saved)) == Some(true));
    }
    if let Some(path) = keep("export-menu", &bench.window()) {
        println!("kerf-app picture: {}", path.display());
    }
}
