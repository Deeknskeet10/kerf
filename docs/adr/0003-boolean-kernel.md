# 0003. The boolean kernel

Status: accepted. The user chose Manifold on 2026-12-23 and kept it on 2026-12-24 after the first test run. The rerun under the amended rule and an independent attack on that rerun, both below, found no fault in Manifold. What the test cannot show is listed with them.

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

## The user's decision after the first run

On 2026-12-24 the user was shown the result above with three options and chose: "Let's stick with your recommendation, keep Manifold and fix the test." The rule was amended in seven points, written into `docs/milestone-0-plan.md` section 6A before the rerun: the body count is judged under the pairing the mesh itself shows at a four-way edge; where the wood is and the surface area are checked; a third corpus holds closed hollows and contacts along an edge or at a corner only; and the sweep takes its float steps after the move.

## Result of the rerun

Run on 2026-12-24 at commit `943f51d` with `just spike-kernels`. Three full runs, one by the author, one from a clean copy and one on mains power, gave the same table apart from its timing rows. All nine conditions print yes and the command exits 0.

- **Corpus 1**, 1,000 sequences, both forms: Manifold is clean on 8,000 of 8,000 states in each form, with 0 of 4,805,400 cell centres on the wrong side and the surface area inside the rule on every state.
- **Corpus 3**, 200 sequences built to leave hollows and edge and corner contacts, both forms: Manifold is clean on 1,600 of 1,600 states in each form. 800 states have a four-way edge, and on every one the shell count is the reference's under the mesh's own pairing.
- **Corpus 2**, slanted prisms, kernel against kernel: 3,200 of 3,200 states agree, and no tested point is on the wrong side.
- **Sweep:** Manifold inside the bound on 3,298 of 3,298 rows, 136 of them float steps taken 10 m from the origin.
- **Repeatability:** the same bits on 22,400 of 22,400 evaluations.
- **Time**, Manifold, a whole tree of eight cuts, 2,000 evaluations on mains power: median about 1.0 to 1.2 ms and 95th centile 2.3 to 2.7 ms, against the SPEC's 5 ms. The largest single evaluation was 5.9 ms all at once and 6.5 ms one cut at a time, and 3 of 2,000 took 5 ms or more either way.
- **`boolmesh`**, the second kernel: not clean on 8 states of corpus 1 and 28 of corpus 3, each time a doubled sheet of no thickness that the area check sees, and outside the sweep's bound on 86 rows. The plan says a `boolmesh` failure alone does not stop the milestone.

## What an independent attack on the rerun found

Six reports on 2026-12-25: three examiners and three challengers, each working from its own copy with its own code. Their reports are kept outside the repository with the milestone's evidence.

**Manifold's result stands.** Two recounts that share no code with the test (their own reference, shell splitter, winding number and a square-by-square cover test) agree with Manifold on every state of corpus 1 and corpus 3. Manifold is also clean on 2,000 further sequences of corpus 1 and on 1,000 to 1,800 further sequences of corpus 3 from the same generators, and on points 1e-6 mm inside every cell face and corner. Nothing was loosened between the two runs: the seed, the volume rule, the watchdog, the sweep's bound and the corpus sizes are what they were.

**The test is weaker than its table suggests, in ways that did not hide a fault this time:**

- **"The two kernels agree" depends on a reading.** The test counts a state as agreeing when class, soundness, shells and volume agree. It does not ask for the new area and position rules there. With area included, the 36 `boolmesh` states above disagree, two of the nine lines print NO and the command exits 1, through `boolmesh` alone. On later sequences of the same generators the kernels disagree even on the test's own reading, again through `boolmesh`. So the second opinion is weaker than hoped, and the two "agree" lines say less than they seem to.
- **The position check sees only large displacements.** It tests one point at the centre of each cell, and cells can be tens of millimetres long. A result moved bodily by 0.1 mm, and on some states by 25 mm, is called clean; so is a wrong solid made by moving one cut by 0.1 mm, on about one case in six. The recounts used points near every cell face and corner, which see a move of 0.001 mm on every state, and found Manifold right.
- **The test's own tests do not hold it.** 23 of 43 single-line weakenings of the judge pass the harness's tests, among them every step from a named fault to exit status 1. In the real command the planted faults were named and gave exit status 1.
- **Smaller points:** a right mesh with a zero-area triangle along a face diagonal can be failed (Manifold returns no such triangle on any state); the timing rows count the smaller of two runs, which the plan does not say; two totals in the table count each point once for each kernel.

**One thing about Manifold itself, reported by one challenger and not rerun by anyone else:** a union of several boxes that meet along a four-way edge can come back with a doubled sheet, with the volume right and the mesh closed (20 of 1,600 states of corpus 3 when each state is asked for as one union of its cells). No corpus builds a part that way, and Kerf's parts are a blank with cuts removed.

## Consequences of the test

- **Manifold is the default kernel** and `boolmesh` stays as a test-only second kernel. Its disagreements are reported, not treated as Manifold's.
- **Kerf must not count the pieces of a part from a mesh's shells**, and must not take a mesh's surface area as exact, where pieces or hollows could touch along an edge only.
- **The comparison harness is evidence for this decision, not a regression test to lean on.** `just check` runs its first 50 sequences, which fail if a kernel misbehaves and not if the judge is lenient. If the kernel or its version changes, strengthen the position check first (points near every cell face and corner, as corpus 2 already has) and add tests that carry a planted fault through to the exit status.
