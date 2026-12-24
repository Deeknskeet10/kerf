# 0003. The boolean kernel

Status: decided by the user on 2026-12-23. Milestone 0's kernel test (plan section 6, spike A) confirms it or brings it back to the user. The result is added below when the test has run.

## Context

A finished part is its stock with the joint cuts removed, which needs a mesh boolean library. The SPEC named `boolmesh` (pure Rust) as the default and `manifold3d` (a wrapper around the C++ library Manifold) as a test oracle. Research before the build found:

- `boolmesh` 0.2.3 follows Manifold's algorithm, has one maintainer and little use behind it.
- `manifold3d` 0.5.1 needs exactly Manifold 4.0.0. nixpkgs ships 3.5.x, so the flake builds 4.0.0 itself. On Windows and macOS the crate's build script clones Manifold and builds it with CMake.
- Cuts that end exactly on a face were Kumiki's main source of bad meshes, and Kumiki uses Manifold. Maturity does not remove that risk.

The user's words: "I'm fine with adding C++ to the project, it is a great language and more mature which may meet our needs better."

## Decision

- **Manifold, through the `manifold3d` crate, is the default kernel**, if it passes the rule fixed in the plan before the test ran.
- **`boolmesh` is the second kernel**, used only in tests, because the SPEC requires the comparison of two.
- Only `kerf-geom` names either library. Everything else uses the kernel trait.
- The crate's `parallel` feature stays off: it downloads a threading library during the build.

## Consequences

- Windows and macOS builds need CMake, git and a C++ compiler, and network access during the first build.
- A crash inside C++ cannot be caught. Inputs are checked before they reach the kernel.
- A release package must bundle or statically link Manifold. The flake links it statically.
- A nixpkgs package of Kerf needs Manifold 4 in nixpkgs, or a recipe of its own.

## Result of the milestone 0 test

Not run yet.
