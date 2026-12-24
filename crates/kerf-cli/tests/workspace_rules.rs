// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Rules about the workspace as a whole.
//!
//! `AGENTS.md` holds a table of which crate may depend on which, and three
//! rules about who may name a boolean library, OpenCASCADE and the GPU. This
//! test reads that table and `cargo metadata`, so the table stays the one
//! place where the layering is written down. It lives in `kerf-cli` because
//! the workspace has no root package, and this crate sits near the top.

// The helpers below are not `#[test]` functions, so clippy.toml's exemption
// for tests does not reach them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// One row of the crate table: a crate and the workspace crates it may use.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    name: String,
    may_depend_on: BTreeSet<String>,
}

/// What `cargo metadata` says about one workspace crate.
#[derive(Debug, Clone)]
struct Package {
    name: String,
    license: Option<String>,
    /// Every declared dependency by package name: normal, dev, build and
    /// optional alike. A test-only edge is still an edge.
    dependencies: BTreeSet<String>,
    has_build_script: bool,
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The text between backticks in a table cell.
fn backticked(cell: &str) -> Vec<String> {
    cell.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// Reads the crate table from `AGENTS.md`.
///
/// The "May depend on" cell has three forms: "everything below" (with an
/// optional "except" list), "no workspace crate", or a list of crate names.
/// Any other wording panics, so that an edit this parser cannot read fails
/// the test instead of silently allowing everything.
fn parse_crate_table(agents_md: &str) -> Vec<Row> {
    let raw: Vec<(String, String)> = agents_md
        .lines()
        .filter(|line| line.starts_with("| `kerf-"))
        .map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            assert_eq!(cells.len(), 5, "expected three cells in: {line}");
            let name = backticked(cells[1]);
            assert_eq!(name.len(), 1, "expected one crate name in: {line}");
            (name[0].clone(), cells[3].to_owned())
        })
        .collect();
    let names: Vec<&String> = raw.iter().map(|(name, _)| name).collect();

    raw.iter()
        .enumerate()
        .map(|(index, (name, rule))| {
            let may_depend_on: BTreeSet<String> = if rule.starts_with("everything below") {
                let except = backticked(rule);
                names[index + 1..]
                    .iter()
                    .filter(|below| !except.contains(**below))
                    .map(|below| (*below).clone())
                    .collect()
            } else if rule == "no workspace crate" {
                BTreeSet::new()
            } else {
                let listed = backticked(rule);
                assert!(
                    !listed.is_empty(),
                    "cannot read the rule for {name}: {rule}"
                );
                listed.into_iter().collect()
            };
            for allowed in &may_depend_on {
                assert!(
                    names.contains(&allowed),
                    "{name} may depend on {allowed}, which has no row"
                );
            }
            Row {
                name: name.clone(),
                may_depend_on,
            }
        })
        .collect()
}

/// Asks cargo for the workspace crates and what each one declares.
fn workspace_packages() -> Vec<Package> {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .arg("--manifest-path")
        .arg(workspace_root().join("Cargo.toml"))
        .output()
        .expect("cargo metadata runs");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("cargo metadata prints JSON");

    metadata["packages"]
        .as_array()
        .expect("packages is an array")
        .iter()
        .map(|package| Package {
            name: package["name"].as_str().expect("name").to_owned(),
            license: package["license"].as_str().map(str::to_owned),
            dependencies: package["dependencies"]
                .as_array()
                .expect("dependencies is an array")
                .iter()
                .map(|dependency| dependency["name"].as_str().expect("name").to_owned())
                .collect(),
            has_build_script: package["targets"]
                .as_array()
                .expect("targets is an array")
                .iter()
                .any(|target| {
                    target["kind"]
                        .as_array()
                        .expect("kind is an array")
                        .iter()
                        .any(|kind| kind == "custom-build")
                }),
        })
        .collect()
}

/// Third-party crates that only some workspace crates may name, and why.
fn restricted(dependency: &str) -> Option<(&'static [&'static str], &'static str)> {
    let ui = [
        "eframe",
        "egui",
        "egui-wgpu",
        "egui-winit",
        "egui_kittest",
        "winit",
    ];
    if dependency == "boolmesh" || dependency == "csgrs" || dependency.starts_with("manifold") {
        Some((&["kerf-geom"], "only kerf-geom may name a boolean library"))
    } else if dependency == "cxx"
        || dependency == "cxx-build"
        || dependency == "cadrum"
        || dependency.contains("opencascade")
        || dependency.contains("occt")
    {
        Some((
            &["kerf-step"],
            "only kerf-step may name OpenCASCADE or a C++ bridge",
        ))
    } else if dependency == "wgpu" {
        Some((
            &["kerf-app", "kerf-render"],
            "only kerf-render and kerf-app may name wgpu",
        ))
    } else if ui.contains(&dependency) {
        Some((&["kerf-app"], "only kerf-app may name the UI toolkit"))
    } else {
        None
    }
}

/// Every way `packages` breaks the rules, one sentence each. Empty means the
/// workspace is sound.
fn violations(table: &[Row], packages: &[Package]) -> Vec<String> {
    let mut found = Vec::new();
    let workspace_names: BTreeSet<&str> = packages.iter().map(|p| p.name.as_str()).collect();

    for row in table {
        if !workspace_names.contains(row.name.as_str()) {
            found.push(format!(
                "AGENTS.md has a row for {}, but the workspace has no such crate",
                row.name
            ));
        }
    }

    for package in packages {
        let Some(row) = table.iter().find(|row| row.name == package.name) else {
            found.push(format!(
                "{} is a workspace crate with no row in AGENTS.md's table",
                package.name
            ));
            continue;
        };
        for dependency in &package.dependencies {
            if workspace_names.contains(dependency.as_str())
                && !row.may_depend_on.contains(dependency)
            {
                found.push(format!(
                    "{} depends on {}, which AGENTS.md's table does not allow",
                    package.name, dependency
                ));
            }
            if let Some((owners, reason)) = restricted(dependency)
                && !owners.contains(&package.name.as_str())
            {
                found.push(format!(
                    "{} depends on {}: {}",
                    package.name, dependency, reason
                ));
            }
        }
        // A build script is how a crate compiles or links native code, so
        // this keeps C++ in the one crate that is allowed to have it.
        if package.has_build_script && package.name != "kerf-step" {
            found.push(format!(
                "{} has a build script: only kerf-step may build native code",
                package.name
            ));
        }
        if package.license.as_deref() != Some("MPL-2.0") {
            found.push(format!(
                "{} declares licence {:?}, not MPL-2.0",
                package.name, package.license
            ));
        }
    }
    found
}

fn read_agents_table() -> Vec<Row> {
    let text =
        fs::read_to_string(workspace_root().join("AGENTS.md")).expect("AGENTS.md is readable");
    parse_crate_table(&text)
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn the_parser_reads_every_form_in_the_table() {
    let table = read_agents_table();
    let names: Vec<&str> = table.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "kerf-app",
            "kerf-cli",
            "kerf-step",
            "kerf-render",
            "kerf-io",
            "kerf-joints",
            "kerf-geom",
            "kerf-catalog",
            "kerf-core",
        ]
    );
    let allowed = |name: &str| {
        &table
            .iter()
            .find(|row| row.name == name)
            .unwrap()
            .may_depend_on
    };

    // "everything below"
    assert_eq!(allowed("kerf-app").len(), 8);
    assert!(!allowed("kerf-app").contains("kerf-app"));
    // "everything below except `kerf-app`": the seven rows under kerf-cli.
    assert_eq!(
        *allowed("kerf-cli"),
        set(&[
            "kerf-step",
            "kerf-render",
            "kerf-io",
            "kerf-joints",
            "kerf-geom",
            "kerf-catalog",
            "kerf-core",
        ])
    );
    // A list.
    assert_eq!(
        *allowed("kerf-step"),
        set(&["kerf-joints", "kerf-geom", "kerf-core"])
    );
    assert_eq!(*allowed("kerf-render"), set(&["kerf-geom", "kerf-core"]));
    assert_eq!(*allowed("kerf-catalog"), set(&["kerf-core"]));
    // "no workspace crate"
    assert!(allowed("kerf-core").is_empty());
}

#[test]
fn the_workspace_follows_the_table() {
    let found = violations(&read_agents_table(), &workspace_packages());
    assert!(
        found.is_empty(),
        "layering rules broken:\n{}",
        found.join("\n")
    );
}

/// The planted case: each rule must fire on a workspace that breaks it, and
/// for the stated reason. Without this, a check that never fails would look
/// the same as a check that passes.
#[test]
fn each_rule_catches_a_planted_fault() {
    let table = read_agents_table();
    let sound = workspace_packages();
    assert!(violations(&table, &sound).is_empty());

    let plant = |name: &str, change: &dyn Fn(&mut Package)| -> Vec<String> {
        let mut packages = sound.clone();
        let package = packages.iter_mut().find(|p| p.name == name).unwrap();
        change(package);
        violations(&table, &packages)
    };
    let add = |dependency: &'static str| {
        move |package: &mut Package| {
            package.dependencies.insert(dependency.to_owned());
        }
    };

    assert_eq!(
        plant("kerf-core", &add("kerf-geom")),
        ["kerf-core depends on kerf-geom, which AGENTS.md's table does not allow"]
    );
    assert_eq!(
        plant("kerf-geom", &add("kerf-catalog")),
        ["kerf-geom depends on kerf-catalog, which AGENTS.md's table does not allow"]
    );
    assert_eq!(
        plant("kerf-cli", &add("kerf-app")),
        ["kerf-cli depends on kerf-app, which AGENTS.md's table does not allow"]
    );
    assert_eq!(
        plant("kerf-render", &add("manifold3d")),
        ["kerf-render depends on manifold3d: only kerf-geom may name a boolean library"]
    );
    assert_eq!(
        plant("kerf-joints", &add("boolmesh")),
        ["kerf-joints depends on boolmesh: only kerf-geom may name a boolean library"]
    );
    assert_eq!(
        plant("kerf-app", &add("cxx")),
        ["kerf-app depends on cxx: only kerf-step may name OpenCASCADE or a C++ bridge"]
    );
    assert_eq!(
        plant("kerf-cli", &add("wgpu")),
        ["kerf-cli depends on wgpu: only kerf-render and kerf-app may name wgpu"]
    );
    assert_eq!(
        plant("kerf-render", &add("egui")),
        ["kerf-render depends on egui: only kerf-app may name the UI toolkit"]
    );
    assert_eq!(
        plant("kerf-io", &|package| package.has_build_script = true),
        ["kerf-io has a build script: only kerf-step may build native code"]
    );
    assert_eq!(
        plant("kerf-core", &|package| package.license =
            Some("MIT".to_owned())),
        ["kerf-core declares licence Some(\"MIT\"), not MPL-2.0"]
    );

    let mut with_extra = sound.clone();
    with_extra.push(Package {
        name: "kerf-extra".to_owned(),
        license: Some("MPL-2.0".to_owned()),
        dependencies: BTreeSet::new(),
        has_build_script: false,
    });
    assert_eq!(
        violations(&table, &with_extra),
        ["kerf-extra is a workspace crate with no row in AGENTS.md's table"]
    );

    let without_io: Vec<Package> = sound
        .iter()
        .filter(|package| package.name != "kerf-io")
        .cloned()
        .collect();
    assert_eq!(
        violations(&table, &without_io),
        ["AGENTS.md has a row for kerf-io, but the workspace has no such crate"]
    );
}

/// Source files under `crates/`: see [`is_source_file`].
fn source_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("folder is readable") {
        let path = entry.expect("entry is readable").path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "target") {
                source_files(&path, found);
            }
        } else if is_source_file(&path) {
            found.push(path);
        }
    }
}

/// True if `path` names a file that must carry the notice: code, shaders,
/// scripts, and data files written by hand.
///
/// A data file is a source file too: the stock catalogue is as much Kerf's
/// own work as its code. A crate's manifest is left out, since its `license`
/// field says the same and the workspace test above reads that.
fn is_source_file(path: &Path) -> bool {
    let extension = path.extension().and_then(|extension| extension.to_str());
    match extension {
        Some("rs" | "cc" | "cpp" | "h" | "hpp" | "wgsl" | "py") => true,
        Some("toml") => path.file_name().is_some_and(|name| name != "Cargo.toml"),
        _ => false,
    }
}

/// True if the first lines of `text` hold the MPL-2.0 notice, whatever the
/// comment syntax and however the lines are wrapped.
fn starts_with_mpl_notice(text: &str) -> bool {
    let head: Vec<&str> = text
        .lines()
        .take(8)
        .map(|line| line.trim_start_matches(['/', '*', '#', '!', ' ']).trim())
        .collect();
    head.join(" ").contains(
        "This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.",
    )
}

/// The MPL is a file-level licence: its notice has to be in each file.
#[test]
fn every_source_file_carries_the_mpl_notice() {
    let mut files = Vec::new();
    source_files(&workspace_root().join("crates"), &mut files);
    assert!(files.len() >= 9, "found only {} source files", files.len());

    let missing: Vec<String> = files
        .iter()
        .filter(|path| !starts_with_mpl_notice(&fs::read_to_string(path).expect("file is text")))
        .map(|path| path.display().to_string())
        .collect();
    assert!(
        missing.is_empty(),
        "no MPL-2.0 notice in:\n{}",
        missing.join("\n")
    );
}

/// Code, shaders, scripts and hand-written data files must carry the notice.
/// A crate's manifest and files that cannot hold a comment need not.
#[test]
fn the_notice_is_asked_of_code_scripts_and_data_files() {
    for must in [
        "crates/kerf-core/src/lib.rs",
        "crates/kerf-step/cpp/shim.cc",
        "crates/kerf-step/cpp/shim.h",
        "crates/kerf-render/src/scene.wgsl",
        "crates/kerf-step/tests/verify_step.py",
        "crates/kerf-catalog/data/softwood.toml",
    ] {
        assert!(is_source_file(Path::new(must)), "{must}");
    }
    for need_not in [
        "crates/kerf-core/Cargo.toml",
        "crates/kerf-render/tests/reference/demo.png",
        "crates/kerf-geom/tests/data/corpus.json",
        "crates/kerf-core/README",
    ] {
        assert!(!is_source_file(Path::new(need_not)), "{need_not}");
    }
}

#[test]
fn the_notice_check_rejects_a_file_without_it() {
    assert!(starts_with_mpl_notice(
        "// This Source Code Form is subject to the terms of the Mozilla Public\n\
         // License, v. 2.0. If a copy of the MPL was not distributed with this\n\
         // file, You can obtain one at https://mozilla.org/MPL/2.0/.\n"
    ));
    assert!(starts_with_mpl_notice(
        "/* This Source Code Form is subject to the terms of the Mozilla Public\n \
         * License, v. 2.0. If a copy of the MPL was not distributed with this\n \
         * file, You can obtain one at https://mozilla.org/MPL/2.0/. */\n"
    ));
    assert!(starts_with_mpl_notice(
        "# This Source Code Form is subject to the terms of the Mozilla Public\n\
         # License, v. 2.0. If a copy of the MPL was not distributed with this\n\
         # file, You can obtain one at https://mozilla.org/MPL/2.0/.\n\n[sources]\n"
    ));
    assert!(!starts_with_mpl_notice(
        "//! A module with no notice.\n\nfn main() {}\n"
    ));
    assert!(!starts_with_mpl_notice("[sources]\nname = \"no notice\"\n"));
    assert!(!starts_with_mpl_notice(
        "// Licensed under the MIT license.\n"
    ));
}

#[test]
fn the_licence_file_is_the_mpl() {
    let text = fs::read_to_string(workspace_root().join("LICENSE")).expect("LICENSE is readable");
    assert!(text.starts_with("Mozilla Public License Version 2.0\n"));
    assert!(text.contains("Exhibit A - Source Code Form License Notice"));
    assert!(text.contains("Exhibit B - \"Incompatible With Secondary Licenses\" Notice"));
}
