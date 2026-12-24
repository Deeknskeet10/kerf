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

Run on 2026-12-24 at commit `4d5f354` (`cargo run --release -p kerf-geom --example spike_kernels`). **By the plan's letter this is not a pass, and the decision is back with the user.** Nothing below changes the rule the test was run under.

What the run showed:

- **Corpus 1**, 1,000 seeded sequences of one box and eight box cuts, each in two forms (cutters stopping exactly in a face, and cutters reaching past it), 8,000 states per form. Manifold returned a closed, consistently oriented, finite mesh of the right volume on every state, with no crash, hang, error or zero-area triangle. The two kernels agree on every state.
- **The exception.** On 5 states, all in sequence 463 (cuts 2 to 6), both kernels return 2 shells where the reference counts 1. A closed hollow touches a pocket along one edge and nowhere else. The reference's rule joins the two through that edge; both kernels keep the hollow as a shell of its own. The plan says "the number of bodies must equal the reference's", so the two lines "Manifold matches the reference" are NO and the command exits 1.
- **Corpus 2**, 200 sequences with slanted prism cuts, kernel against kernel: agreement on 1,600 of 1,600 states in each form.
- **Near-coincident sweep**, 3,162 rows: Manifold inside the plan's bound on every row. `boolmesh` is outside on 78.
- **Repeatability:** two evaluations by Manifold give the same bits on 19,200 of 19,200 meshes, also across processes.
- **Time**, Manifold, eight cuts, quiet machine: median about 1 ms, largest 4.1 to 4.6 ms.

What an independent check of the test found (four examiners, each rerun and challenged by a second; every number above was reproduced):

- **The solid is right on the 5 states.** Three separate recounts, a test of 10.6 million points against its meshes, and the exact surface area all agree with Manifold's mesh there and on every other state.
- **The shell count at such an edge is not a property of the solid.** Where wood, air, wood, air meet round one edge, a sound mesh may pair the faces either way. Manifold's own count changes with the order of work: six cubes left round a closed middle cell come back as 6 shells when cut as one difference and as 2 when cut one at a time, both meshes closed, of the right volume and the right surface. No fixed rule can match every sound mesh, so the reference's rule cannot be held against a kernel at these edges, and neither can any replacement rule. In 78 of the 8,000 states the two pairings give different counts.
- **The test is blind in three places, none of which hid a fault in Manifold.** It does not check where the wood is (a mirrored result would pass); it cannot see a doubled sheet of no thickness (`boolmesh` returns one on 8 states counted clean; Manifold on none); and corpus 1 holds one closed hollow in all. The examiners ran the missing checks themselves: Manifold is right on all of them.
- **Sweep, 10 m from the origin:** the float-step rows mostly repeat the zero-offset row, because the step is taken before the part is moved. The missing rows were run separately: Manifold inside the bound on 136 of 136. Manifold answers an offset as flush below about 1e-12 of the largest coordinate, which is 1e-10 mm for a part at the origin and about 8e-9 mm at 10 m.

Limits fixed while building the test, in `kerf-geom`: a tree may be 128 levels deep, a coordinate may reach 2^40 nm (about 1.1 km), and a rotation matrix may be off by 1e-9.

Consequence already known, whatever is decided: **Kerf must not count the pieces of a part from a mesh's shells** where pieces could touch along an edge only. A feature that asks "is this part in two pieces" needs its own answer.

Decision pending.
