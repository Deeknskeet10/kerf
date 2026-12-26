# Milestone 0: result

Written at hand-over, 2026-12-25. The plan is `docs/milestone-0-plan.md`. This file says what each spike showed, what the reviews found, what was fixed, and what waits for a later milestone. Read the list for your milestone before you start it.

## The spikes

| Spike | Result | Where the detail is |
| --- | --- | --- |
| A. Boolean kernels | **Pass**, after the rule was amended with the user's agreement. Manifold is right on every state of three corpora and on two independent recounts. The test is weaker than its table suggests. | `docs/adr/0003-boolean-kernel.md` |
| B. STEP export | **Fail** on one condition: the OpenCASCADE build in `nixos-26.11` crashes on some accepted parts. A second fault, on every build, writes a rare union of slanted prisms wrong with no error. The plan's two files pass FreeCAD. The user decided the two fixes and deferred the work. | `docs/adr/0004-step-route.md` |
| C. Picture with no display | **Pass.** `just shot` draws the part on the software driver in the Nix sandbox, and the picture is held against a reference. | `docs/adr/0007-viewport-and-image-rule.md` |
| D. The app's window | **Pass.** The packaged app starts under X11 and under Wayland with no screen, shows the part, turns it on a drag, and saves pictures of its own window. | `docs/adr/0007-viewport-and-image-rule.md` |

**STEP export must not be offered to users until the list at the end of ADR 0004 is done.** The `step` feature stays off by default and the app does not use it.

## Acceptance

Every command in `AGENTS.md`'s list was run on the hand-over commit, and CI ran on it on all three systems. The exit statuses, the output and the pictures are in the hand-over message to the user, and the files are kept beside the repository in `kerf-research/m0-evidence/`, which is not committed.

Each part of `just check` was shown failing once on a planted fault: a badly formatted line (exit 1), an `unwrap` on input (exit 101), and a changed number (exit 101). So were the crate-boundary test, on an edge from `kerf-catalog` to `kerf-geom`, and the stock data test, on a 2x4 made 1 5/8 in thick.

## What the reviews found

Three reviews ran before hand-over: one of each crate and of the woodworking decisions, with a second reader for each; one of the command-line tool, the architecture and the packaging; and one of the app. Two more attacked the spikes themselves (the kernel test and STEP export). No review found a must-fix in the code. The one must-fix was a record: ADR 0003 still said "decision pending".

### Fixed before hand-over

- **Records.** ADR 0003 and ADR 0004 now hold their tests' results and the user's decisions. The index is up to date. ADR 0007 says what a lost device does during a read-back and that averaging samples as light is observed, not promised.
- **`kerf-geom`.** The deepest-tree test no longer trips its watchdog under load. New tests for the depth check through every kind of nesting, a centre of mass far from the origin, the rotation slack, a coordinate that is not a number, and the reach of every coordinate. Comments corrected.
- **`kerf-render`.** Drawing tests for the depth range, the ambient floor, padded rows, back-face culling and the largest picture. A target texture of the wrong kind and a mesh too large for one buffer are refused in our words. Two claims corrected. The unused dependency on `kerf-core` is gone.
- **`kerf-cli`.** Files are written beside their target and moved into place, and an export saves both files before placing either. One path for both files is refused. Unwritable output no longer panics. The end-to-end tests hold where the parts stand.
- **Workspace rules.** Two new tests: no float type is named in the crates that hold lengths, and every crate takes the workspace's lint settings.
- **`kerf-app`.** A frame is counted once however many passes the UI library runs. The ending is one tested function. A window closed early is an error. A device error from the last frame is kept. One file for both pictures is refused. A test holds which way round the part is shown.
- **Packaging.** Each checkout has its own cargo output folder. `just deny` keeps the lock file. The package installs the licence text. The `step-export` check looks inside its files. The `desktop-entry` check requires the app itself.

### Declined for milestone 0, with the reason

- **The X11 start check takes the app's word that its window was shown.** A look from outside (`xwininfo`) would race an app that runs for under two seconds. A reviewer dumped the X server's screen and found the window on it. Wanted when the app has a UI test harness.
- **A frame that never reaches the window is still counted** (read from egui-wgpu's source, not reproduced). Needs the `on_surface_status` hook.
- **`kerf-render`:** the out-of-memory and internal error scopes have no test, because neither can be raised on a real adapter.
- **`kerf-geom`:** per-shell sums in `check_mesh`, a canonical first corner for a prism, and depth counting in `to_mm` were proposed and not taken: none changes a result today.
- **The kernel harness** keeps its known limits (ADR 0003). It is evidence for one decision and is not extended further.

## Waiting for a later milestone

### Before or during milestone 1 (place and size)

Decisions to put to the user with the milestone's plan:

- **The catalogue's schema** fits softwood lumber only. Sheet goods are sized in metric by their standard, some sizes are ranges, and timbers are printed as deductions. Decide what milestone 1's library panel needs.
- **Where the `Stock` types live.** They are in `kerf-catalog`; the document in `kerf-core` will need to name a stock.
- **`AGENTS.md`'s crate table lets `kerf-app` depend on `kerf-step`**, which ADR 0004 rules out so that a crash in C++ cannot take unsaved work. The fix is one word in the table and one number in its test. It changes the user's instruction file, so it needs the user's word.

Work:

- **`kerf-app`: every error closes the window.** Right with no document, wrong with one. Split the errors into fatal at start-up and shown in the app, and record what a lost device does to unsaved work.
- **`kerf-app`: geometry off the UI thread** needs three things the view lacks: a state with no mesh, a scene generation beside the camera so a new mesh is drawn, and a generation tag on results so stale ones are dropped. A tool that picks a part needs a gesture with a position.
- **`kerf-app`:** a test that a resize reuses the texture id.
- **The length parser (`kerf-core`):** twenty or more decimal places are refused as "too large"; text is echoed in messages without escaping; `11/2 in` reads as 5 1/2 in, which is exact and may surprise, so a field should show the value it read; a shared constant for 1/64 in and a checked add.
- **`kerf-catalog`:** no test fails if the loader takes its sizes from the millimetre column; names and keys keep surrounding spaces; the cited row texts are not pinned; a refusal from the TOML reader does not name the entry.
- **File writing** exists in `kerf-app` and in `kerf-cli`. `kerf-io` should own it when it saves project files, with the save-beside-and-move method `kerf-cli` now uses.
- **No exact type says where a part stands**: the tool writes a float rotation by hand. This comes with the document's placements.
- **CI:** Linux never runs the default build (without STEP) or `just check` in the dev shell.
- **Smaller:** the layering test trusts package names, accepts an edge that points upward if the table lists it, and does not see a path dependency outside the workspace; the default sizes of `demo-step` are written twice; the test of the clock passes if the clock is never read; ADR 0005 lists FreeCAD among pinned versions and the flake does not pin it.

### Before milestone 2 (joints)

- **ADR 0002's length rule** needs amending for corner joints.
- **ADR 0001 and 0002** do not say which plane is the top of a tenoned part, and the face names (face, edge, end) need settling. ADR 0001 also leaves open that "Right" is on the viewer's left.
- **Kerf must not count a part's pieces from a mesh's shells** (ADR 0003).

### Milestone 3 (shop output)

- **STEP export:** the list at the end of ADR 0004.
- **The saw-kerf setting:** the SPEC's wording of "off" promises more than a cut list can give. A reviewer's rewording keeps the switch and marks boards that would not fit.
- **ADR 0006** words "dry" loosely for timbers.

### Milestone 6 (release)

- Third-party licence notices in the package. The dependency tree holds 423 crates; none is GPL-only, and the font crate carries OFL and Ubuntu font licences.
- Windows and macOS clone the kernel's source by tag with no hash.
- Under Wayland the app starts `fc-match`, `dbus-send` and `gsettings` from `PATH` if they are there.
- Without `libxkbcommon` under X11 the app panics inside a dependency.
- Image tools: `compare-images.py` gives a traceback on an empty file, `png-size.sh` accepts a 24-byte stub, and the 0.1% rule lets a picture shift by one row.
- `just shot` and `just spike-kernels` take a relative output path from the recipe's folder; `just spike-step` uses the first FreeCAD on `PATH`.
