# Kerf: instructions for coding agents

Kerf (working name) is a native desktop app for designing woodworking projects by drag and drop. Rust workspace, egui and wgpu, packaged with Nix. Linux ships first; Windows and macOS must always compile.

`docs/SPEC.md` holds the requirements and milestones. `docs/adr/` holds decisions already made. Read the ones that touch your task before changing code.

## Commands

Run inside `nix develop`. Milestone 0 creates these; keep this list correct.

- `just check`: format check, clippy with warnings denied, all tests. Must pass before any commit.
- `just check-step`: the same clippy and tests with STEP export built in. Linux only, because it needs OpenCASCADE.
- `just run`: start the app
- `just shot <project-file> <out.png>`: render a project without a window. With the picture's name alone, `just shot <out.png>`, it renders the built-in demo part, which is what the reference picture holds.
- `just deny`: fail if a second version of wgpu, egui, winit or zbus is in the dependency graph
- `just package` and `just flake-check`: `nix build` and `nix flake check`, the packaged build and its checks, leaving no `result` link in the tree. The checks cover the package, format, clippy, tests, `deny`, the toolchain version, the kernel test on its first corpus, the STEP files, the software render against `nix/reference/shot.png`, the sample projects (every file in `samples/` is either shipped or listed as kept out; `kerf-cli validate --strict` finds no warnings in any of them, and `kerf-cli shot` draws each shipped one on the software driver), the packaged app's start under an X11 server and under a Wayland compositor (both without a screen), the programs' run paths, and the desktop entry and the project file's MIME type in `packaging/linux/`.
- `just spike-kernels <table>`: milestone 0's kernel test in full (plan section 6A) in a release build. Writes its table to `<table>` and exits 0 only if every condition holds; about five minutes. With `--corpus-1-only` after the file it runs only what the `kernels` flake check runs.
- `just spike-step`: builds the two STEP files in Nix and opens each in FreeCAD. Linux only; needs `freecadcmd` on PATH. Not part of `just flake-check`: run it at the end of every milestone.
- `just check-lists`: writes the reference bench's cut list and shopping list as CSV in all three unit settings and its lists as a PDF, opens each CSV in a spreadsheet program without a window and reads every cell back, and draws the PDF's pages to pictures under `kerf-research/` to be looked at. Fetches Gnumeric and poppler with `nix shell`. Not part of `just flake-check`: run it at the end of every milestone.
- `just check-model-files`: writes the reference bench as STL and 3MF and opens both in FreeCAD, comparing each part's volume and box. Needs `freecadcmd` on PATH. Not part of `just flake-check`: run it at the end of every milestone.

## Crate boundaries

Dependencies point downward only. CI enforces this.

| Crate | Owns | May depend on |
| --- | --- | --- |
| `kerf-app` | Windows, panels, tools, input | everything below except `kerf-step` |
| `kerf-cli` | Headless validate, cut list, export, render | everything below except `kerf-app` |
| `kerf-step` | STEP export, optional at build time | `kerf-joints`, `kerf-geom`, `kerf-core` |
| `kerf-render` | wgpu viewport, picking, offscreen rendering | `kerf-geom`, `kerf-core` |
| `kerf-io` | Project files, exports, cut lists, stock packing | `kerf-joints`, `kerf-geom`, `kerf-catalog`, `kerf-core` |
| `kerf-joints` | Joint definitions and their registry | `kerf-geom`, `kerf-core` |
| `kerf-geom` | Solids, the boolean kernel trait and its adapters | `kerf-core` |
| `kerf-catalog` | Stock data files and their loader | `kerf-core` |
| `kerf-core` | Units, parts, document, commands, undo | no workspace crate |

## Rules

- **Lengths are `Length`, an `i64` count of nanometres.** One 1/64 inch is exactly 396,875 nm, so inch and metric sizes are both exact. Convert to `f64` millimetres only inside `kerf-geom` and `kerf-render`. `kerf-step` receives solids that `kerf-geom` has already converted, because OpenCASCADE takes floats. Never store a length as a float. Inches or metric is a display setting: format and parse through one shared module in `kerf-core`.
- **The document stores intent; geometry is derived.** Save parts, joints and parameters. Never save or edit a mesh as the source of truth.
- **Every document change goes through a `Command`** so that undo, redo and tests work the same way. UI code never mutates the document directly.
- **Layers are for display and filtering only.** They never change geometry, joints or part sizes.
- **A new joint must not need UI changes.** It declares its parameters, and the panel is built from that declaration.
- **Only `kerf-geom` may name a boolean library**, and only `kerf-step` may name OpenCASCADE. Everyone else uses the kernel trait.
- **Stock sizes live in data files, each with a source.** Never write a lumber dimension from memory into code or data.
- **User input never panics.** Return a typed error and show it in the app. `unwrap` and `expect` are for tests and for invariants explained in a comment.
- **Heavy geometry runs off the UI thread** and stale results are dropped.

## Working method

- For joints and cut lists, write the test first. The expected number comes from hand arithmetic shown in the test, not from running the code.
- For anything visible, render it and look at the image before saying it works.
- When a test fails, fix the cause. Do not loosen a tolerance, skip a test, or update a snapshot without saying so and why.
- Record a decision that is hard to reverse as a short ADR: context, decision, consequences.
- Check current crate documentation before using an API. egui and wgpu change between releases.
- Keep commits small, with a message that says why. Do not push or publish unless asked.

## Delegation

- One writer per crate at a time. The main session defines shared types and traits first, and subagents build against them.
- Run work in parallel only when the crates are different and the interface is already merged. Otherwise go one at a time.
- Give a subagent the milestone, the files it may change, the interface it must meet, and the check that proves it is done.
- A subagent that needs a change outside its crates stops and reports that need.

## Licensing

Kerf is MPL-2.0. Kumiki's library (`kumiki/`, `patterns/`, `docs/`) is also MPL-2.0, so code may be ported from it if the file keeps the MPL notice and credits the source. Kumiki's viewer (`kigumi/`) is under the Elastic License 2.0: do not copy or port anything from that folder.
