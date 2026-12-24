# 0004. How STEP files are written

Status: decided by the user on 2026-12-23. Milestone 0's STEP test (plan section 6, spike B) confirms it or brings it back to the user. The result is added below when the test has run.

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

Not run yet.
