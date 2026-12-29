# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Kerf's commands. Run them inside `nix develop` on Linux. `check`, `run`,
# `shot` and `spike-kernels` use only cargo, so they also work on Windows and
# macOS with plain rustup; CI calls `check` and `shot` there.

# On Windows, `just` looks for `sh` by default. PowerShell is always present.
set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-Command"]

# List the recipes.
default:
    @just --list

# Format check, clippy with warnings denied, all tests. Must pass before any commit.
check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- --deny warnings
    cargo test --workspace --locked

# The same clippy and tests with STEP export built in. Needs OpenCASCADE (Linux dev shell).
check-step:
    cargo clippy --workspace --all-targets --locked --features kerf-cli/step -- --deny warnings
    cargo test --workspace --locked --features kerf-cli/step

# Start the app.
run:
    cargo run --locked -p kerf-app

# Render to a PNG without a window: `just shot <project-file> <out.png>` draws
# a project, and `just shot <out.png>` draws the built-in demo part.
shot first second="":
    cargo run --locked --release -p kerf-cli -- shot "{{ first }}" {{ if second == "" { "" } else { '"' + second + '"' } }}

# Fail if a second version of wgpu, egui, winit or zbus is in the dependency graph.
deny:
    cargo deny --locked check bans

# Build the Nix package and print its store path. Leaves no `result` link.
package *args:
    nix build --no-link --print-out-paths {{ args }}

# Every flake check: package, format, clippy, tests, bans, toolchain, kernels, STEP files, the render and its reference, the sample projects (every one validated strictly, the shipped ones drawn), the app's start under X11 and Wayland, run paths, the desktop entry and the file type.
flake-check *args:
    nix flake check -L {{ args }}

# The whole kernel test (plan 6A) in a release build; writes its table to the file. `--corpus-1-only` after the file runs the flake check's part.
spike-kernels table *args:
    cargo run --release --locked -p kerf-geom --example spike_kernels -- "{{ table }}" {{ args }}

# Build the STEP files in Nix and open both in FreeCAD (plan 6B). Needs `freecadcmd` on PATH; not part of `just flake-check`.
spike-step:
    bash nix/spike-step.sh

# Write the reference bench's lists as CSV and PDF and read them back in a spreadsheet program and a PDF reader (ADR 0016). Fetches Gnumeric and poppler with `nix shell`; not part of `just flake-check`.
check-lists:
    bash nix/check-lists.sh

# Write the reference bench as STL and 3MF and open both in FreeCAD (ADR 0016). Needs `freecadcmd` on PATH; not part of `just flake-check`.
check-model-files:
    bash nix/check-model-files.sh
