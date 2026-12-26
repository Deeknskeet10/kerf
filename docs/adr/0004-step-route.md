# 0004. How STEP files are written

Status: the route is kept, with two changes the user decided on 2026-12-25 after milestone 0's test failed one of its conditions. The work is deferred at the user's request: STEP export is not to be offered to users until the list at the end of this record is done.

## Context

STEP export needs a boundary-representation kernel, in practice OpenCASCADE. The SPEC said to evaluate `cadrum` first. On paper, before the build:

- `cadrum` cannot name a part and has no validity check, and both are needed (SPEC milestone 3: "every part named, in place and the right volume").
- It downloads a prebuilt, patched, static OpenCASCADE from one maintainer, which a Nix sandbox blocks and which nobody else has reviewed.
- nixpkgs ships OpenCASCADE 7.9.3. Driven through its own scripting tool during research, it wrote named, valid solids that FreeCAD opened.

So `cadrum` was evaluated on paper and rejected. It was not built.

## Decision

- `kerf-step` holds **a C++ shim of our own**, bridged with the `cxx` crate and linked dynamically to the system's OpenCASCADE (nixpkgs' on Linux).
- The shim is behind `kerf-step`'s `step` feature, off by default. Without it, export returns an error that says STEP support was not built. In milestone 0 the feature is built and tested on Linux only.
- **Every bridge function returns a result, and the shim installs its own catch-all exception handler**, so a C++ exception becomes a Rust error. Both are needed. A bridge function that does not return a result lets an exception end the process. And `cxx` by default catches only `std::exception`, which OpenCASCADE's exceptions do not derive from: the first probe ran without the handler and the process aborted. Every bridge module must include the header that defines the handler.
- **Every number is checked in Rust before it reaches C++**: finite, within the reach of Kerf's solids, sizes above zero. An exception can be caught but a hang cannot, and the probe found one (a box whose size overflows a float kept OpenCASCADE busy for five minutes).
- `kerf-step` receives solids already converted to millimetres by `kerf-geom`, and rebuilds each part from its tree of simple shapes, so the file holds true flat faces and not triangles.
- A placed part is named on both its instance and its prototype. OpenCASCADE stores a placed solid as a copy of a prototype, and a reader may show either name.
- STEP export runs in the separate `kerf-cli` program, so a hard crash in C++ cannot take the app and the user's unsaved work with it.

## Consequences

- A few hundred lines of C++ to maintain, all inside `kerf-step`.
- Windows and macOS have no STEP export until someone packages OpenCASCADE for them (milestone 6 at the earliest).
- OpenCASCADE's shared libraries are a run-time dependency of `kerf-cli` (about 250 MiB in the Nix closure).

## Result of the milestone 0 test

Run between 2026-12-24 and 2026-12-25 (plan section 6B). **The test fails on one of the plan's conditions: the program aborts on input that Kerf's own checks accept.**

What passed:

- **The bridge builds and links** against nixpkgs' OpenCASCADE 7.9.3 inside the Nix sandbox with no network, and the export runs there (`step-export` flake check).
- **The plan's test piece:** FreeCAD 1.1.4 reads one valid, closed solid with 15 flat faces, a volume of 2,060,673.298 mm3 and a bounding box of 88.9 x 38.1 x 635.0 mm, labelled "Demo part".
- **Two parts with one name:** FreeCAD shows "Leg" at the origin and "Leg001" 304.8 mm along X, turned a quarter turn, each 2,064,770.064 mm3 with 6 faces.
- **Bad input** (a zero or negative size, a cut that removes everything, a cut that splits the part) comes back as a typed error and exit status 1, with no file written.
- **The same input gives the same bytes**, across processes and threads.

What failed, each reproduced by a second run with its own test:

- **A crash on accepted input.** A 40 mm cube with two box cuts on whole millimetres, where a closed hollow shares an edge with a notch, ends the process with a segmentation fault where one solid of 50,000 mm3 is right. The cause is the OpenCASCADE build nixpkgs' `nixos-26.11` ships, compiled with GCC 16.2.0: its point-in-solid test crashes when its ray meets an edge. OpenCASCADE's own `DRAWEXE` and a C++ program with no Kerf code crash the same way, on a plain box. The same source built from the same nixpkgs revision with GCC 15.3.0 gives the right answers, as do the two builds from `nixos-26.05`. `nixos-unstable`'s build crashes too. In random runs the crash came on about 4% of parts that a cut splits into pieces and on fewer than 1% of other trees; boards with eight box cuts never met it.
- **A wrong solid with no error, on every build.** For three convex prisms with corners on whole multiples of 10 mm, joined in one order, OpenCASCADE returns the first two and drops the third (231,125 mm3 where 291,303 is right); cutting the third with the first two joined removes nothing; and what they share comes back as nothing. It reports no error and no warning, and FreeCAD calls the files valid. The other order and Kerf's default kernel give the right volume each time. Seen once in 1,500 random unions of two to four prisms and never in 1,500 blocks with slanted cuts.
- **A name with an apostrophe before a comma or a closing bracket** (`Shelf 3', left`) is written by the standard's rule and misread by OpenCASCADE's own reader: FreeCAD crashes or loses the part's name and place.

Smaller findings from the review, kept with the milestone's evidence: a name longer than about 16,000 written bytes makes the file unreadable; a name of only spaces is accepted; the header says "Open CASCADE" and names neither Kerf nor a real author; a prism with two corners nearer than 1e-7 mm (off the nanometre grid, so not from a Kerf document) is built as a different solid; the shim ignores OpenCASCADE's warnings; the report's centre of mass can be wrong while the solid is right; and the FreeCAD script can say ok on a file whose reader printed errors.

## The user's decisions on 2026-12-25

Shown both faults, the user decided: "lets build OpenCASCADE with GCC 15 in the flake and we can go with your recommendation for the STEP export check", and in the same message: "lets drop this to a much lower priority ... my main goal is to have a working product on Linux ... exporting to another system is a nice to have and is really for other users in the future."

So the route stays, with two changes, and the work waits until export is the milestone at hand (the SPEC's shop output) or the user asks:

1. **The flake builds OpenCASCADE itself with GCC 15** (`opencascade-occt` with its build environment overridden), until a nixpkgs build passes the crash tests below. Tried on 2026-12-25: the build takes about an hour on four cores and cures the crash.
2. **The export checks every part against the default kernel.** Before a part is written, its volume, bounding box and centre of mass as OpenCASCADE measures them are compared with the same tree evaluated through `kerf-geom`. A part that differs is refused with a typed error. `kerf-step` may depend on `kerf-geom`, so no crate boundary changes.

## To do when this work resumes

- The two changes above. With them: give OpenCASCADE all the cutters of a difference in one operation where it now combines two at a time, which avoided the wrong solid in the case found.
- Tests that fail on a bad OpenCASCADE build: the three-box part with its hand volume of 50,000 mm3, a point-in-solid call for a point on a box's edge, and the three prisms above.
- Names: write an apostrophe as `\X2\0027\X0\`, which FreeCAD read back exactly in every case tried; refuse a name beyond a stated length and a name of only spaces; give the header Kerf's name.
- Refuse an outline whose corners or edges are nearer than a stated margin above OpenCASCADE's 1e-7 mm, and treat OpenCASCADE's warnings as a refusal.
- The FreeCAD script: fail on reader errors, on a missing expectations file and on an unknown key, and check that each part is inside the assembly.

Until then: the `step` feature stays off by default and the app does not use it; `just check-step`, the `step-export` flake check and `just spike-step` keep passing, because the plan's two files do not meet either fault.
