# Kerf milestone 0: plan for approval

Written 2026-12-23, before anything was built, and approved by the user the same day. Every pass or fail number below was fixed before any spike ran.

## 0. Decided by the user on 2026-12-23

- **Name and folder.** Kerf is the project name. The repository root is the folder for everything, and the Kumiki clone sits beside it at `../kumiki-ref`, as `PROMPT.md` asks.
- **Sizing (milestone 1).** Stock dimensions are fixed or free. The user's words: "if we know the value lets set it, otherwise allow the user to set and allow the user to override if necessary". My reading, to confirm in the milestone 1 plan: a known size is filled in from the stock; an open size is set by the user; a known size can be overridden on a part. Making a part smaller than its stock is recorded as a rip or plane so the cut list shows it; a size larger than the stock is allowed with a warning; a measured size that applies to every piece is changed on the project's copy of the stock.
- **Joints and moving (milestone 2, low priority).** A joint does not hold parts together in the model. What moves is decided by what is clicked: clicking a joint selects all the parts it joins, clicking one part selects only that part. Left and right click may be used to tell the two apart.
- **Environment.** The repository ships a `flake.nix`. direnv and devenv are allowed in the Kerf folder. The system may be moved to NixOS 26.11 if that helps.
- **C++ is welcome.** The user's words: "I'm fine with adding C++ to the project, it is a great language and more mature which may meet our needs better."
- **STEP route:** a C++ shim of our own over nixpkgs' OpenCASCADE. `cadrum` is dropped: no prebuilt kernel is downloaded and it is not built. The decision record says it was evaluated on paper (no part names, no validity check, a patched static kernel from one maintainer) and rejected.
- **Boolean kernel:** "the C++ implementation". My reading: Manifold, through the `manifold3d` crate, is the default kernel if it passes the rule in section 6. `boolmesh` stays as the second kernel for the comparison that milestone 0 requires. `manifold-rust` is dropped.
- **Approved 2026-12-23:** "yes go ahead and start on milestone 0, you can create the remote repo as well". The repository is on GitHub, and the `milestone-0` branch is pushed there as often as CI needs. It was created private and made public the same day on the user's instruction: "you can make the repo public".
- **Platforms (2026-12-23):** "Linux is the primary goal and MacOS/Windows are just a bonus for later on. I just wanted to ensure we built kerf to be able to be extended to the other OS so others can use it one day". My reading, confirmed by the user ("that reading is right"): the Windows and macOS CI jobs stay, because they are the cheapest proof that Kerf can be extended to those systems, and they are free on a public repository. What changes is the consequence of a failure there. Where this plan says a Windows-only or macOS-only failure stops the milestone (spike A's "cannot be built on Windows or macOS", and a CI job still red after three rounds of fixes), it is instead reported with its cause, the job is left red and not disabled, and Linux work continues. Linux must still pass everything.

Milestone 0 exists to test the riskiest assumptions. So every pass or fail number below is fixed now, before anything runs, and a result that is not a clean pass stops the work and comes to you.

## 1. What I need from you before the build

| # | Decision | If you say nothing |
| --- | --- | --- |
| 1 | Where the repository is hosted, whether it is public or private, and whether I may push the milestone 0 branch as often as needed until CI is green | I build everything else and report "CI on three systems" as open. Milestone 0 cannot be called done without it. |
| 2 | The departures in section 2 | Accepted as listed. |

The STEP route and the kernel were decided on 2026-12-23 (section 0). The remote now matters on the first day, not the last: with a C++ kernel, whether Windows and macOS can build the app at all is the newest open risk, and only CI can test it.

What approving the build lets me do on this machine: run the build scripts of about 420 Rust crates; compile C++ (Manifold 4.0.0 and our own OpenCASCADE shim); download about 316 MiB for the toolchain, OpenCASCADE 7.9.3 from the nixpkgs cache (about 250 MiB), and FreeCAD from the pinned nixpkgs (7.1 GiB, download only) for the STEP check; create a git repository in the project folder and commit to it. Nothing is pushed without decision 1.

## 2. Departures from the letter of SPEC.md and AGENTS.md

1. **`just shot <out.png>` in milestone 0, with no project file.** AGENTS.md lists `just shot <project-file> <out.png>`, but the project format is milestone 1 work. A throwaway format now would collide with the rule that every format change needs a migration. Milestone 0 renders one built-in demo part; from milestone 1 the recipe takes a project file.
2. **The MIME type arrives with the project format in milestone 1.** The desktop entry and icon are installed in milestone 0.
3. **The flake has outputs for x86_64-linux only.** Windows and macOS are built and tested by CI through rustup, not Nix.
4. **The STEP feature is built and tested on Linux only** in milestone 0. OpenCASCADE has no standard install on Windows or macOS, and the SPEC lets STEP be switched off at build time. The kernel is built on all three.
9. **By the user's decision, three SPEC lines no longer hold as written:** line 92 and line 95 (`boolmesh` as the default, `manifold3d` as the oracle) and line 104 ("evaluate `cadrum` first"). I update those lines of `docs/SPEC.md` in the same commit as the decision records, so that a subagent reading the SPEC is not misled.
5. **An exact volume reference is added beside the two kernels.** `boolmesh` follows Manifold's algorithm, so the two agreeing is weak evidence on its own. For axis-aligned cuts on the 1/64 in grid the true volume can be computed in integers.
6. **nixpkgs is pinned to nixos-26.11, one release ahead of this machine (26.05).** 26.05 reaches end of life on 2026-12-31, and a program built on 26.11 loads this system's graphics drivers while the reverse fails for LLVM-based drivers.
7. **One line added to AGENTS.md's float rule:** `kerf-step` receives solids already converted to millimetres by `kerf-geom`, because OpenCASCADE takes floats and the rule names only `kerf-geom` and `kerf-render`.
8. **No cylinder in the solid tree yet.** The first round joints are in milestone 4. The kernel spike tests round cuts as 32-sided prisms.

## 3. Pins

- The first commit is the starter kit unchanged (`AGENTS.md`, `CLAUDE.md`, `PROMPT.md`, `docs/SPEC.md`, `.claude/agents/`), so the reviewers' diff is everything after it. `git init` comes before the first `nix` command, so Nix copies only tracked files. The loose `SPEC.md` and `kerf-starter.zip` at the top are copies and stay untracked. This plan and the risk list are committed under `docs/` in the second commit; the raw notes stay untracked.
- An `.envrc` with `use flake`, so direnv loads the flake's dev shell on entering the folder. The flake stays the one definition of the environment, for the package, the checks, CI and anyone who clones the repository. No devenv, because it would be a second definition of the same shell.
- nixpkgs `nixos-26.11`; crane at tag `v0.24.0`. Rust is the compiler nixpkgs 26.11 ships (1.99.1 when checked). `rust-toolchain.toml` names the same version for rustup on Windows and macOS, and a flake check fails if the two differ. Workspace `edition = "2024"`, `rust-version` set to that compiler, `Cargo.lock` committed, `--locked` everywhere.
- `eframe`, `egui`, `egui-wgpu` and `egui_kittest` 0.38.1, which bring `wgpu` 30.0.2 and `winit` 0.30.13. Only `kerf-render` and `kerf-app` name `wgpu`. `cargo deny check bans` fails the build if a second `wgpu`, `egui` or `winit` version appears.
- Kernel: `manifold3d = "=0.5.1"` with `manifold3d-sys = "=4.0.1"`, an ordinary dependency of `kerf-geom` on all three systems, without its `parallel` feature for now (that feature downloads a threading library during the build). On Linux the flake builds Manifold 4.0.0 and hands it to the crate (nixpkgs ships 3.5.x, which is not compatible). On Windows and macOS the crate downloads and builds Manifold itself with CMake; nobody has run that yet. `boolmesh = "=0.2.3"` is a test-only dependency.
- STEP: a bridge written with `cxx` inside `kerf-step`, behind its `step` feature, linked dynamically to nixpkgs' `opencascade-occt` 7.9.3. Every bridge function returns a result, so a C++ exception becomes a Rust error and cannot end the process.
- A crash inside C++ (not an exception) cannot be caught. So: inputs are checked before they reach C++, STEP export runs in the separate `kerf-cli` program, and the spike counts every crash.
- No build profile sets `panic = "abort"`. The `boolmesh` adapter catches a panic and returns a typed error.
- Build output stays out of the source folder, which is synchronised between machines: the dev shell sets `CARGO_TARGET_DIR` under `~/.cache/kerf`, Nix recipes use `--no-link`, and `.gitignore` lists `target/`, `result` and `result-*`.
- Nix builds run one at a time with a job cap and a time limit (8 cores, 15 GB of memory).
- After `flake.lock` is written, the resolved versions of rustc, gcc, glibc, Mesa, FreeCAD, OpenCASCADE, just and cargo-deny are listed by evaluation and recorded. The research ran on 26.05 (GCC 15.3.0, glibc 2.42); 26.11 has GCC 16.2.0 and glibc 2.44. The day-one probes are the first test of the native builds on that toolchain.

## 4. Order of work

Risk first. The four probes are each the first test of the crate they belong to, so nothing is thrown away.

1. **Skeleton.** Repository, MPL-2.0 licence, nine crates with no content, every third-party dependency declared and the lock file committed, `just check`, the layering test, the CI workflow. Pushed at once if decision 1 allows, so Windows and macOS compile the real dependency graph from the first day.
2. **Four probes, one at a time.**
   - a. The flake builds Manifold 4.0.0 and the crate reports version 4.0.0. With a remote: the same crate builds on the Windows and macOS runners.
   - b. A ten-line bridge to nixpkgs' OpenCASCADE builds in the Nix sandbox and writes a box with a box cut out; FreeCAD reads it as one valid solid.
   - c. `wgpu` 30 draws a box with a depth buffer and 4x anti-aliasing on the flake's software Vulkan driver inside the sandbox, and reads the image back.
   - d. Manifold and `boolmesh` on hand-built pairs of boxes with flush faces, offset by 0 and by 1 to 4 of the smallest float steps each way, including the intersection of two boxes that only touch, and the same pairs after a 37.123 degree turn.
   A failed probe stops its spike and comes to you before the larger work is spent.
3. **Shared types**, written and committed by me (section 5).
4. **The full spikes** (section 6): offscreen render, then the app window; the kernel corpus; the STEP test piece.
5. **The rest of the foundation**, alongside step 4 in other crates: the catalogue file and its schema test, the length parser, the first decision records, the desktop entry and icon.
6. **CI green, both reviewers, fixes, every check run again on the final commit, evidence to you.** Then I wait.

## 5. Shared types

All provisional until the first joint is written in milestone 2. The kernel decision record decides the kernel only; it does not freeze the tree.

- `Length`: `i64` nanometres. A parser for exactly the forms the data files store: a whole number, `a/b`, `w a/b`, or a decimal, each with `in` or `mm`. It works in exact fractions, and a value that is not a whole number of nanometres is an error. No formatter, no arithmetic, no feet: those are milestone 1 and get their own decision record (see the hyphen item in the risk list).
- **Frames.** World is right-handed with Z up. A part's own origin is at the centre of its bottom end, +Z along the grain, +X across the width, +Y across the thickness, with Kumiki's face names. Faces sit on the nanometre grid: low = -(size div 2), high = low + size. A size that is an odd number of nanometres is then off centre by half a nanometre and every face stays exact. One 1/64 in is an odd number of nanometres, so this case is common, and one test covers it.
- **Solid tree.** Leaves: box and convex prism. Nodes: union, difference, intersection. Sizes, prism corners and positions are `Length`. A leaf's orientation is one of the 24 square orientations, stored exactly. A free rotation is added when a joint first needs one; a 45 degree miter and a dovetail slope are exact as prisms with whole-number corners.
- One function in `kerf-geom` converts a tree to millimetres as floats, for the kernel adapters and for `kerf-step`.
- **Kernel trait.** A tree goes in; a mesh (positions and triangles) or a typed error comes out. An empty result is a value, not an error.
- **Mesh check**, shared by every test: closed and consistently oriented, finite coordinates; it reports volume, number of separate bodies and number of zero-area triangles as three separate numbers.
- **Render.** `kerf-render` offers one call that draws a scene into a texture on a given device, and one that draws offscreen and returns pixels. `kerf-cli` writes the PNG and names no GPU crate.
- **Demo part.** One part, stock `2x4` at 24 in, defined once as data. The app and the CLI each look up the catalogue and call one `kerf-geom` function that builds the stock box. Milestone 1 replaces it with the document.

## 6. The spikes and their rules

### A. Boolean kernels

Definitions:

- **Corpus 1.** Sequence *i* (0 to 999) comes from a seed constant in the repository and *i*, through a small generator written in the harness, so a library upgrade cannot change it. A hash of the corpus is printed on every run. Each sequence is one box on the 1/64 in grid and 8 box cuts (the SPEC's count), drawn from: through slot, blind pocket, end notch, corner notch, flush with a face of the stock, flush with an earlier cut, sharing only an edge or a corner, a repeat of an earlier cut, a miss, remove everything, split the stock.
- **Corpus 2.** 200 sequences that also use angled prism cuts with whole-number corners. There is no exact reference for these, so they are judged kernel against kernel.
- **Two forms.** Every cut that is flush with an open face of the stock runs twice: exactly flush, and with the cutter reaching 1 mm past that face. The finished solid is the same.
- **Valid:** closed, consistently oriented, finite. The number of bodies must equal the reference's. Zero-area triangles are counted and reported, not a failure.
- **Agree:** after every cut both kernels give the same class (solid or empty) with no panic, error or hang; both meshes are valid with equal body counts; and each volume is within 1e-9 of the stock volume of the other and, in corpus 1, of the exact reference.
- **Hang:** no result from one operation in 10 seconds. A watchdog prints the seed, sequence and cut, and ends the run.
- **Near-coincident sweep.** Fixed pairs (a box minus a flush box; two boxes face to face under union, difference and intersection; a finger comb; a mating lap pair; a mortise and tenon as assembled) with the touching faces offset by 0, by 1 to 4 float steps, and by 1e-13 to 1e-3 mm each way; repeated 10 m from the origin, after exact quarter turns, and after a 37.123 degree turn. Bound: the volume differs from the zero-offset volume by at most 2 x contact area x offset, plus 1e-9 of the stock volume, and the mesh is valid.
- Also recorded: evaluating in the part's own frame against world coordinates; cutting one at a time against cutting the union; shuffled order; whether two runs give the same bits; time per operation in a release build against the SPEC's "under 5 ms"; whether each kernel can say which input face a triangle came from.

Outcomes:

The rule is applied to Manifold, the kernel the user chose. `boolmesh` runs the same tests as the second kernel, and its numbers are shown beside Manifold's.

- **Pass.** Manifold matches the exact reference on all 1,000 sequences in both forms, the two kernels agree, corpus 2 agrees, and the sweep stays inside its bound. Manifold is recorded as the default.
- **Conditional. I stop and show you the table.** Manifold passes every exact case in the overshot form and wherever a flush face cannot be avoided (two cuts meeting, mating faces), but something else fails: an exactly flush cut, a near-coincident offset, a rotated pair, corpus 2, two runs that differ, or the two kernels disagreeing where there is no exact reference. You choose whether a written rule is enough (cutters reach past open faces; parts are evaluated in their own frame). Kumiki uses Manifold and still needed this kind of care, so this outcome is a real possibility.
- **Fail. I stop.** Manifold crashes, hangs, or gives an invalid result or a wrong volume on an exact case in the overshot form or where a flush face cannot be avoided; or it cannot be built on Windows or macOS. The table shows whether `boolmesh` passed the same cases.
- A `boolmesh` failure alone does not stop the milestone. It is reported, and it means the second opinion is weaker than hoped.

**Amended on 2026-12-24, after the first run, with the user's go-ahead** ("Let's stick with your recommendation, keep Manifold and fix the test."). The first run, and why its rule could not be kept, are in `docs/adr/0003-boolean-kernel.md`. The text above stays as it was written. The rerun is judged by it with the changes below, which were fixed before the rerun and before any kernel was run on corpus 3.

1. **Bodies.** A shell is a group of triangles joined through shared edges. Where wood, air, wood and air meet in turn round one edge of the solid, a sound mesh may join the four faces round the wood or round the air, and the solid does not say which. At each such edge the reference now takes the pairing the mesh itself shows there, and counts its shells with it. The mesh's count must equal that count, as before. A mesh that shows neither pairing at such an edge fails. On a state with no such edge nothing changes.
2. **Where the wood is** (new). The centre of every cell of the reference must be inside the mesh if the cell is wood and outside it if the cell is air. The first rule passed a result that was the right solid mirrored or moved.
3. **Surface area** (new). The mesh's area must be within 1e-9, relative, of the exact area of the wood's surface. The first rule passed a doubled sheet of no thickness.
4. **Agree.** In corpus 1 and corpus 3, "equal body counts" becomes: each kernel's count equals the reference's under that mesh's own pairing. In corpus 2, which has no exact reference, the counts must be equal as before, and each mesh is also tested at points whose side is known by exact arithmetic on the boxes and prisms it was asked for. A result that could not be handed back to its library counts as a disagreement.
5. **Corpus 3** (new). 200 sequences of one box and 8 box cuts, built to leave closed hollows, and pieces or hollows that touch something along an edge only or at a corner only. Corpus 1 held one closed hollow and no contact at a corner only. It has an exact reference and is judged like corpus 1, in both forms. Its generator is settled on the reference's own census, and its hash pinned, before a kernel is run on it.
6. **Sweep.** The rows 10 m from the origin gain 1 to 4 float steps of the coordinate as it is after the move. In the first run the step was taken before the move and was rounded away.
7. **Pass** now reads: Manifold matches the exact reference on every sequence of corpus 1 and of corpus 3 in both forms, the two kernels agree, corpus 2 agrees, and the sweep stays inside its bound. The other outcomes are unchanged.

Where it runs: `just spike-kernels` runs everything in a release build and writes the table. A Linux flake check runs the 1,000 sequences on both kernels. `just check` on all three systems runs the first 50 sequences of both kernels against the exact reference.

### B. A jointed 2x4 written to STEP from a Nix build

The test piece, with its arithmetic:

- Section from the catalogue's 2x4: 1 1/2 x 3 1/2 in. Shoulder to shoulder 24 in.
- A tenon 1/2 x 2 1/2 in, 1 in long, centred on the top end. By the SPEC's rule the tenon extends the part, so the overall length is 25 in.
- A mortise 1/2 in wide and 2 in along the grain, centred on the width, through the 1 1/2 in thickness, starting 6 in from the bottom end.
- Volume: 1.5 x 3.5 x 24 = 126; plus 0.5 x 2.5 x 1 = 1.25; minus 0.5 x 2 x 1.5 = 1.5; total 125.75 cubic inches = 2,060,673.298 mm3.
- Bounding box 38.1 x 88.9 x 635.0 mm. 15 flat faces.
- The three feature volumes differ, so no missing feature gives the right total. The nearest wrong answer (no tenon and no mortise) is 0.25 cubic inches away, about two thousand times the tolerance.

The piece is built in `kerf-cli`, which may read the catalogue, and handed to `kerf-step` as a tree. The export runs inside a Nix build and the file is that build's output.

The check is a FreeCAD script with no window, a clean environment and a temporary home folder, which must print a marker line so that a crash is not read as a pass. It requires: exactly one object, whose shape is one solid; valid; shell closed; 15 faces, all flat; volume within 1e-6 of the hand value, relative; bounding box within 0.001 mm.

A second export must also pass, because names are the reason for writing our own shim: two placed solids that are both named "Leg". FreeCAD must show two solids, each at its stated position and volume, labelled "Leg" and "Leg001" (FreeCAD renames the second of two equal labels). Research found one trap to cover: OpenCASCADE stores a placed solid as a copy of a prototype, and both must be given the name.

Bad input (a zero or negative size, a cut that removes everything, a cut that splits the part) must come back as a typed error with a non-zero exit status. If the process aborts on input that Kerf's own checks accept, that is a failure.

Outcomes:

- **Pass.** One valid solid of the right volume, and the two named solids arrive named and in place.
- **Fail. I stop.** The build needs the network inside the sandbox; the bridge does not compile or link against nixpkgs' OpenCASCADE on the pinned toolchain; the program aborts on accepted input; or FreeCAD reports anything else.

The FreeCAD check is run by `just spike-step` on this machine and at the end of every later milestone. It is not part of `nix flake check`, so a 7.1 GiB download cannot fail the Linux CI job for a reason that has nothing to do with the code.

**Result, 2026-12-25.** Fail, on "the program aborts on accepted input": the pinned OpenCASCADE build crashes on some accepted parts. The plan's own two files pass. The result, the user's decisions and the work that is deferred are in `docs/adr/0004-step-route.md`.

### C. Offscreen rendering with a software Vulkan driver

- 1280 x 720, 4x anti-aliasing, a depth buffer, core `wgpu` features and default limits only. The adapter's name, backend and type are printed.
- **No display:** `env -u DISPLAY -u WAYLAND_DISPLAY just shot out.png` exits 0 and writes a PNG of that size.
- **In the sandbox:** a flake check runs the packaged `shot` on the flake's software driver, with the library path empty and only the driver manifest set, and fails unless the backend is Vulkan on a CPU device. One step renders and keeps the PNG. A second compares it with the committed reference: at most 0.1% of pixels may differ by more than 2/255.
- **It is a 2x4:** a test asserts the scene's bounding box is 38.1 x 88.9 mm by the part length, with the section read from the catalogue.
- **It is lit:** the brightness at the centre of each of the three visible faces follows the order of the light's angle to that face, each pair differs by at least 8/255, and all three lie between 16/255 and 250/255.
- **Fails, and stops for you, if:** no adapter or device on the flake's driver in the sandbox; the render or the read-back errors; two sandbox runs on this machine differ in bytes; a render takes over 10 seconds.

### D. A wgpu scene inside an egui panel, and the packaged app starts

- The app shows the render target as a texture in the central panel. Dragging orbits the camera. It repaints only on change.
- **Starts:** the packaged binary with `--exit-after-frames 30` presents 30 frames and exits 0 within 60 seconds, and its error output has no "panicked", "Found no drivers" or "cannot open shared object". Required three ways: a flake check under an X11 server with the Wayland variable unset; a flake check under a headless Wayland compositor with the X11 variable unset; and by hand in this machine's own Wayland session. The two flake checks run with the library path empty, so a missing run-time library in the package cannot hide.
- **What I look at:** the app saves an image of its own window, before and after a drag. I do not capture your desktop. If this eframe version cannot save its own window, I ask you before capturing anything.
- **Orbitable:** a unit test on the camera (a drag of so many pixels turns it by the stated angle; target and distance unchanged), and a UI test in which the view after a drag differs from before by a mean of at least 2/255 and dragging back restores it within 1/255.
- **The same view as `just shot`:** a test reads back the texture the app displays and compares it with the offscreen render on the same device in the same process: mean difference at most 1/255, and at most 1% of pixels above 4/255.
- **Image rule.** A comparison against a committed image happens only in Linux flake checks on the flake's software driver. Every image test inside `just check` compares two renders made in one process on one device, so it holds on Windows and macOS too.
- **Fails, and stops for you, if:** the pinned versions do not build on the pinned compiler; the packaged binary fails the start-up test under X11 or under Wayland (either one is a failure); the UI test shows a blank view or does not settle; a drag leaves the image unchanged; the `nix build` output shows no window or a wrong image in the real session.

### CI

- One workflow. Linux runs `nix flake check -L`. Windows and macOS install Rust from `rust-toolchain.toml` and run `just check` and `just shot`, and upload the image. There, `just shot` passes when it exits 0, writes a PNG of the right size, and the "lit" test passes on that machine's adapter.
- Every job has a time limit. No job is allowed to fail softly. The only tests left out on Windows and macOS are those of the STEP feature.
- **Passes** means one run on the hand-over commit with all three jobs successful, and its address in the evidence.
- **Stops for you if** one job is still red after three rounds of fixes.

## 7. Acceptance table

| "Done when" clause | Shown by |
| --- | --- |
| `nix build` output starts on NixOS | The three start-up runs of spike D |
| and shows a lit, orbitable 2x4 | The "2x4", "lit" and "orbitable" tests; the two window images, which I look at |
| `just shot` produces the same view with no display | The no-display run, the sandbox check, the same-view test |
| At least 1,000 seeded random cut sequences agree between kernels, or the failures are reported | Spike A's table, with its outcome named |
| FreeCAD opens the STEP file as a valid solid with the right volume | Spike B's FreeCAD report |
| CI passes on all three systems | One green run on the final commit |

Foundation checks, each a named command:

- `just check` runs the format check, clippy with warnings denied, and all tests, with default features, on all three systems. Each of the three parts is shown failing once on a planted fault.
- The layering test reads the crate table from AGENTS.md and `cargo metadata`, and fails on a dependency the table does not allow, on a boolean library named outside `kerf-geom`, and on OpenCASCADE named outside `kerf-step`. It has a planted case that must fail.
- Stock data: the catalogue file holds the PS 20-25 source (address, edition, date retrieved, checksum, page) and the two Table 3 rows the 2x4 needs. The schema test requires a source for every size and checks that the 2x4 is 38,100,000 by 88,900,000 nm. No lumber size appears in code.
- User input: the CLI is run with eight bad inputs (missing output folder, unwritable path, unknown subcommand, and the STEP cases above among them). Each gives a documented non-zero exit and one line of error, and none prints "panicked".
- Packaging: the run-time search path of each binary lists the libraries it loads at run time; the desktop entry passes `desktop-file-validate`, and its program and icon exist.
- Licence: `LICENSE` is Mozilla's MPL-2.0 text and every crate declares it. Milestone 0 ports no code from Kumiki, and no subagent reads the Kumiki clone.

The evidence is one table for one commit, made after the last review fix: each check with its command, exit status and an excerpt of the output; the images, each with a sentence on what I saw; both reviewers' reports with "fixed" or "declined, because" against every finding; and a list of the licences in the dependency tree for you to read. I add no licence gate in milestone 0, because which licences may ship is your decision.

## 8. Changes I never make without your go-ahead

Changing the default kernel or the STEP route. Dropping anti-aliasing or the depth buffer. Replacing an automatic check with one done by hand. Removing a start-up backend. Disabling a CI job or letting it fail softly. Leaving a test out on one system, beyond the STEP feature. Changing any number in this plan. Replacing a reference image after the first one.

"Stop" with more than one writer at work means: the failing spike halts at once, the others finish the step they are on and commit, and I report.

## 9. Who writes what

- **Me:** `kerf-core`, `kerf-cli`, the root manifest and lock file, the layering test, the shared types, the decision records, and integration.
- **geometry-engineer:** `kerf-geom` and spike A.
- **viewport-engineer:** `kerf-render` and `kerf-app`; spike C, then D.
- **shop-data-engineer:** `kerf-catalog`, then `kerf-step` and spike B.
- **packaging-engineer:** the flake, the justfile, the CI workflow, the desktop entry.
- `kerf-joints` and `kerf-io` stay empty.

At most two writers at a time, each in a different crate, after the shared types are committed. Before milestone 0 is called done, `code-reviewer` reads the whole diff and `joinery-reviewer` reads the stock data and the tenon and mortise test piece.

Decision records written in milestone 0: frames and the grid rule; the length model (the SPEC's decision, plus overall length = shoulder-to-shoulder length + the change at each end, in whole nanometres, with the milestone 2 questions listed as open); pins and tool versions; where stock data comes from. After the spikes: the kernel, the STEP route, the viewport and its image rule.

## 10. Not in milestone 0

Joints, arrangement detection, a project format, the library panel, snapping, the units switch, undo, a length formatter, cylinders, picking, a licence gate.

