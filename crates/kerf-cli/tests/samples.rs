// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sample projects in `samples/`, as files.
//!
//! - Each is canonical: it is the text `kerf_io::to_text` writes for the
//!   document `kerf_io::from_text` reads from it, byte for byte. A file
//!   edited by hand into a form Kerf would not write fails here.
//! - `reference-bench.kerf` is the project milestone 3's cut list is
//!   checked against. Its copy of each stock and species is what the
//!   built-in catalogue offers today, so that its sizes are the cited ones
//!   and not ones typed into the file. `validate --strict` finds no
//!   warning in it.
//!
//! What the workbench is built of and where its parts stand is tested in
//! `workbench.rs`, the cabinet in `cabinet.rs` and the woodshed in
//! `woodshed.rs`.

// The helpers below are not `#[test]` functions, so clippy.toml's exemption
// for tests does not reach them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::PathBuf;
use std::process::Command as Process;

use kerf_catalog::Catalog;
use kerf_core::{Category, Length, Saw, StockId};

/// The path of a sample: `samples/<name>` at the repository's root, two
/// folders above this crate's.
fn sample(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .join("samples")
        .join(name)
}

const SAMPLES: [&str; 4] = [
    "workbench.kerf",
    "reference-bench.kerf",
    "cabinet.kerf",
    "woodshed.kerf",
];

#[test]
fn each_sample_is_the_text_kerf_writes_for_it() {
    for name in SAMPLES {
        let text = fs::read_to_string(sample(name)).unwrap();
        let document = kerf_io::from_text(&text).unwrap();
        assert!(
            kerf_io::to_text(&document) == text,
            "{name} is not the text Kerf writes for it"
        );
        assert!(text.starts_with("kerf = 4\n"), "{name}");
        assert_eq!(document.saw(), Saw::default(), "{name}");
    }
}

/// Every stock the reference bench holds is the built-in catalogue's stock
/// of the same key, field for field, its rough thickness and its `source`
/// line too; and so is every species. The two hardwood stocks have the
/// rough thickness of their row of FPL-GTR-282 chapter 6, Table 6-4, page
/// 6: 4/4 is the row "Rough 1 in", printed 25 (1), so 1 in = 25,400,000 nm;
/// 8/4 is the row "Rough 2 in", printed 51 (2), so 2 in = 50,800,000 nm.
#[test]
fn the_reference_bench_holds_the_catalogues_stock_and_species_as_offered_today() {
    let catalog = Catalog::builtin().unwrap();
    let document = kerf_io::load(&sample("reference-bench.kerf")).unwrap();
    assert!(!document.all_stock().is_empty());
    for stock in document.all_stock() {
        assert_eq!(Some(stock), catalog.stock(&stock.id), "stock {}", stock.id);
    }
    for species in document.all_species() {
        assert_eq!(
            Some(species),
            catalog.species(&species.id),
            "species {}",
            species.id
        );
    }

    let rough = |key: &str| {
        document
            .stock(&StockId::new(key))
            .unwrap()
            .rough_thickness
            .map(Length::nm)
    };
    assert_eq!(rough("hardwood-4/4"), Some(25_400_000));
    assert_eq!(rough("hardwood-8/4"), Some(50_800_000));
    for stock in document.all_stock() {
        assert_eq!(
            stock.rough_thickness.is_some(),
            stock.category == Category::Hardwood,
            "{}",
            stock.id
        );
    }
}

#[test]
fn validate_finds_nothing_to_warn_about_in_the_reference_bench() {
    let output = Process::new(env!("CARGO_BIN_EXE_kerf-cli"))
        .args([
            "validate".as_ref(),
            "--strict".as_ref(),
            sample("reference-bench.kerf").as_os_str(),
        ])
        .output()
        .unwrap();
    let printed = String::from_utf8(output.stdout).unwrap();
    let complained = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(0), "{printed}{complained}");
    assert_eq!(complained, "");
    assert!(!printed.contains("warning: "), "{printed}");
    assert_eq!(printed.lines().last(), Some("no warnings"), "{printed}");
    assert!(
        printed
            .lines()
            .any(|line| line == "saw: a 1/8\" kerf, allowed for in cutting layouts"),
        "{printed}"
    );
}
