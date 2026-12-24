# Kerf SPEC.md: what I think is wrong or risky, with alternatives

Written 2026-12-23. Line numbers refer to `docs/SPEC.md`. Each item was raised by a reviewer and then attacked by a second one; only what survived is here, with the corrections the second one made. Items are grouped by when they first cost something. Items marked **(you)** need your answer; for the rest I will use the alternative unless you object, and I will bring the milestone 1 and 2 items back in those milestones' plans.

## A. Facts that have moved, or that the SPEC does not have (milestone 0)

**A1. The fallback kernel is harder to ship than line 95 suggests.** The `manifold3d` crate (0.5.1) needs Manifold 4.0.0, released on 2026-12-09. No nixpkgs branch has it (26.05 has 3.5.0, 26.11 has 3.5.5) and the two are not compatible, so the flake must build it from source. "Make `manifold3d` the default" would put a C++ build into the shipped app on three systems.
*Alternative:* if `boolmesh` fails, stop and decide from the spike's table. A pure-Rust port, `manifold-rust` 0.19.10, exists (young, one publisher); with your agreement the failure report measures it too.
*Decided 2026-12-23:* the user prefers the mature C++ library. Manifold (through `manifold3d`) is the default kernel if it passes the milestone 0 rule; `boolmesh` is the second kernel for the comparison; `manifold-rust` is dropped.

**A2. "Agree between kernels" (line 119) has no definition, and the two kernels share a lineage.** `boolmesh` follows Manifold's algorithm, so agreement alone is weak evidence.
*Alternative:* the plan defines "agree", adds an exact integer volume reference, and fixes three outcomes before the run.

**A3. `boolmesh` 0.2.3 is thinner than "pure Rust, so no C++ build" suggests.** It has three public functions (build, boolean, manifold check): no volume, no typed errors. An empty result comes back as an error string. Its assertions fire in release builds, one loop in its clean-up code may not end (read from source, not triggered), it treats faces as coincident only when exactly equal, and it has one maintainer and 27 tests.
*Alternative:* the adapter catches panics, a watchdog catches hangs, and Kerf owns its volume and validity checks. Flush faces were Kumiki's main source of mesh failures (with Manifold itself), so cutters should reach past open faces at the tree level; the spike measures whether that rule is needed.

**A4. `cadrum` cannot do what line 104 asks of it as written. (you)** It is MIT, but it links its own patched, static OpenCASCADE 8.0.2 and cannot use nixpkgs' OpenCASCADE 7.9.3. "From a Nix input" can therefore only mean a prebuilt archive from the maintainer's release page, or a 10 to 30 minute source build. It has no call that names a part (milestone 3 needs every part named) and none that checks validity; some of its functions abort the process on a C++ error; it has had 45 releases in about nine months. OpenCASCADE is LGPL-2.1 with an exception, and here it would be statically linked.
*Alternative:* evaluate it first, as the SPEC says. Keep ready a small C++ shim of our own over nixpkgs' OpenCASCADE, which can name parts, check validity, link dynamically and go into nixpkgs. A third route for later: all Kerf solids so far have flat faces, and hand-written STEP files of flat-faced solids opened in FreeCAD as valid, named solids during research.
*Decided 2026-12-23:* our own C++ shim over nixpkgs' OpenCASCADE. `cadrum` is not built.

**A5. The SPEC names no nixpkgs pin, and this machine's release is about to end.** NixOS 26.05 reaches end of life on 2026-12-31.
*Alternative:* pin nixos-26.11. A program built there loads this system's drivers; the reverse fails for LLVM-based drivers.

**A6. Version traps (lines 99 to 100): confirmed, plus three more.** egui 0.38.1 uses wgpu 30.0.2 and the newest wgpu is 31.0.1; a `wgpu = "31"` anywhere would quietly build a second GPU stack. `transform-gizmo-egui` is unusable, as the SPEC says. In addition: the usual file-dialog crate needs D-Bus and calls `zenity` for message boxes, which this machine does not have; `egui_kittest` panics when the UI does not settle within four steps and when an input has no accessible name; and eframe ignores the usual variable for choosing a graphics adapter.
*Alternative:* a build rule against a second wgpu; file picking behind a small interface in `kerf-app`; repaint only on change; name every input.

**A7. "Offscreen rendering in CI with a software Vulkan driver" (line 117) holds on Linux only.** macOS has no software adapter.
*Alternative:* images are compared against a reference on Linux only. On Windows and macOS the render must succeed and pass a lighting test.

**A8. "CI passes on all three systems" (line 119) needs something only you can give. (you)** There is no remote, and AGENTS.md forbids pushing unasked.

## B. The model, before milestone 1 fixes the file format

**B1. Only a 2x4 fits "the cross-section stays locked to the stock" (line 11). (you)** Hardwood by the quarter is "random width" (line 79), so a hardwood part has no width to lock to. A plywood part gets its width only through a separate "cut to size" action. Surfaced 4/4 is 13/16 in, so every 3/4 in hardwood part needs a planing action.
*Alternative A (mine):* each stock entry marks each dimension fixed or free. Dimension lumber, square stock and dowels are fixed in section. Hardwood is free in width. Sheets are free in width and length up to the sheet. A part stores a size only where it is free, and gets a handle there. Rip and plane stay explicit operations for going below a fixed size.
*Alternative B:* keep line 11 as written. Every hardwood and sheet part then carries rip, plane or panel-cut operations, and the cut list shows them on every row.
*Decided 2026-12-23:* alternative A, and the user may also override a known size where needed. How an override is recorded is in section 0 of the plan and comes back in the milestone 1 plan.

**B2. A part's placement has no type (line 34), and "free angles" (line 13) has no storage.** If orientation is stored as floats, a quarter turn is not exact, and a tenon and its mortise are tilted against each other by a rounding error, which is where mesh booleans fail.
*Alternative:* a square orientation is stored as one of 24 exact cases. A free angle is stored in a whole-number unit, never as a matrix. Planes are given by whole-nanometre points and whole-number slopes (a 45 degree miter, a 1:6 dovetail).

**B3. The SPEC never says whether a joint holds parts together. (you, yes or no)** Section 7 excludes a plugin system but not constraints or stored formulas. Line 15 ("if a joint no longer fits ... cuts nothing") implies a joint does not move parts.
*Alternative:* say so in section 7. Moving or resizing a part never moves another part; neighbours are fixed with multi-select and snapping. A typed expression such as `96/3 - 1/8` is evaluated once and only the length is stored.
*Decided 2026-12-23:* no constraints in the model. What moves follows the selection: clicking a joint selects every part it joins, clicking one part selects only that part. Low priority; designed in milestone 2. It means a joint must be something the user can click in the 3D view.

**B4. Rip, plane, cut-to-size, duplicate, mirror, array, groups, isolate, X-ray, measuring, user-added stock and fit clearance are in no milestone** (lines 11, 27, 34, 62, 76 against lines 122 to 149). Milestone 1's own check needs a plywood top cut to size, and milestone 3's cut list "must show" rips that nothing builds.
*Alternative:* I propose a mapping in the milestone 1 plan. Minimum: cut-to-size and rip, duplicate, array, groups, hide and isolate, and measuring in milestone 1; mirror and copy of jointed parts, X-ray and clearance in milestone 2; user-added stock and measured sheet thickness in milestone 3.

**B5. A hyphen in a length field can mean two things (line 11).** Lumber is written `3-1/2` and `2'-4 1/2"`. Read as arithmetic those are 2 1/2 in and 19 1/2 in. PS 20-25 itself prints `1-1/2`.
*Alternative:* subtraction needs a space on both sides, as in the SPEC's own example. A hyphen straight after a foot mark is a separator. `3-1/2` with no spaces is an error that shows both readings. Arithmetic is done in exact fractions and rounded once; a length that the chosen fraction cannot show exactly is marked as rounded.

**B6. Three sources can give a part its species (lines 17, 32) and no order is stated.**
*Alternative:* species is stored on the part and resolved once, when the part is created. "Per selection" and "per layer" are bulk commands. Changing the project default affects new parts only.

**B7. A project embeds its stock (line 76) but not its species,** although users can add species (line 82).
*Alternative:* embed both. The Stock and Species types live in `kerf-core`; `kerf-catalog` only loads them.

**B8. Snapping (milestone 1) and arrangement detection (milestone 2) both need to know which faces of two parts touch, and no crate owns that test.** Written twice, they will disagree.
*Alternative:* one contact test, in whole nanometres, owned by `kerf-geom` and built with snapping.

**B9. How a mirrored copy is stored is not decided.** A reflected placement keeps face names true to the geometry but every consumer must accept a mirrored transform. A turned copy needs face references remapped.
*Alternative:* decide in the frames record when mirror is scheduled, and add a mirrored case to the contract suite.

## C. The joint engine, before milestone 2

**C1. The length rule covers ends only (lines 37, 40).** It gives no rule when no part ends in the joint (a cross half lap), or when a joint houses an edge (groove, rabbet, tongue and groove, panel in groove), which changes width. Kumiki rejects parts that only touch.
*Alternative:* a joint never moves a part and never changes a stored size. End joints: the stored end must lie on the mating face, and the joint adds an extension of zero or more. Cross joints: the parts must already overlap, and depth is a parameter limited by the overlap. Edge joints: the same rule as ends, giving an overall width that the cut list uses; on stock with a fixed width the joint is marked as not fitting. A part that is short or long gets a reason that says by how much.

**C2. "Stock minus the union of its joint cuts" (line 38) does not combine when two joints share an end.** A joint that extends an end must remove everything past the shoulder except its tenon, so two such joints remove each other's tenons. Kumiki needs a special merge function for this.
*Alternative:* blank = the stored box plus, past each end, the union of what each joint keeps there. Finished part = blank minus the union of removals. Order then does not matter.

**C3. Nothing checks two joints that meet inside a third part,** and the workbench has that at every leg. With Kumiki's default tenon (2 5/8 in long into a 3 1/2 in leg), two aprons entering adjacent faces cross inside the leg by 1/2 x 1/2 x 2 5/8 in.
*Alternative:* one check on the whole document after joints are computed, reported in shop language ("the tenons of Front apron and Side apron meet inside Leg 1"). Each joint's defaults stay independent of other joints.

**C4. The detected arrangement is not said to be stored (lines 15, 35).** If it is detected again on every recompute, a small move can silently turn a corner into a butt. Line 15 has the user select "two parts" while line 35 allows more, and panel in frame has up to five.
*Alternative:* detection only proposes. The joint stores the resolved arrangement: kind, an ordered list of two or more members with roles and named faces. Recompute checks that record and gives a reason; it never detects again.

**C5. The parameter schema (line 47) can pass milestone 2 and still be too narrow for milestone 4,** which needs a count, a slope, yes or no, a face choice and a group that can be switched on. The SPEC also does not say whether a default is copied into the joint or stays tied to the parts, or how it is rounded.
*Alternative:* fix a closed set of kinds at milestone 2, taken from the milestone 4 list. Each value is Auto or Set. The file stores a joint as a type key, a type version and a parameter map, so a later change to a default rule cannot change an old project. A default is rounded on a stated grid and never depends on the display unit. Line 48 becomes "derive defaults from the arrangement and the stock".

**C6. Check 2 of the contract suite (line 55) cannot be computed as written.** "Unintended gaps" needs each joint to declare its intended ones (a mortise deeper than its tenon, a dowel hole, the expansion gap of a panel), and the joint result has no field for that. Checks 1, 3 and 5 need a tolerance, a blank and a travel distance defined. Check 7 (save and load) cannot run inside `kerf-joints`, which may not depend on `kerf-io`.
*Alternative:* one page of definitions as a decision record before the harness is built; "intended voids" in the joint result; check 7 as an integration test in `kerf-io` over the same registry.

**C7. One assembly direction per part (line 37) cannot describe several milestone 4 joints.** A nuki and the keyed scarfs take two moves, and a pegged, wedged or tusked tenon cannot move until the peg is out.
*Alternative:* per joint, an ordered list of steps, usually one: what moves, a direction, and the travel needed to come free.

**C8. Accessories exist only inside a per-part result (line 37),** although a peg passes through both parts, and no list is said to include them.
*Alternative:* accessories belong to the joint: kind, sizes, count. At milestone 3 I ask you whether small parts appear in the cut list and shopping list.

**C9. No crate owns the step from document to finished parts.** If it is written in `kerf-app`, the command line cannot reach it and a second version appears.
*Alternative:* `kerf-joints` owns it in two steps: document to joint results and solid trees (exact, no kernel, enough for the cut list and STEP), then tree to mesh with the cache. `kerf-app` owns only the worker thread.

**C10. What Kumiki does and does not give (line 72).** Confirmed: butt, miter, the three laps and mortise and tenon have cutters that can be ported. Beyond the SPEC's note: rabbet and groove have nothing to port and the dado function is a stub; Kumiki never detects an arrangement, so detection is new design; it has no shared contract suite; and "practice" means the interface may still change. Its sample sizes contradict PS 20 (nominal 8 appears as both 7 1/2 and 7 1/4 in) and its species data comes from one commercial site with no stated terms.
*Alternative:* take the frame, the cutter shapes and the arrangement vocabulary from Kumiki. Take no sizes and no species data from it.

**C11. The arrangement list (line 35) leaves out two common meetings:** a face lying on an edge (a top on its aprons) and a tee lap.
*Alternative:* define butt as an end or an edge meeting a face, and let half lap accept the tee form. No new joint module.

**C12. Part drawings (milestone 5) need to know what each cut is,** but the joint result fixed at milestone 2 holds only an unnamed volume. Kumiki withdrew its own automatic dimensioning within a month.
*Alternative:* at milestone 2 each joint labels the solids it removes (mortise, cheek, shoulder). Milestone 5 drawings then show overall sizes and, for each labelled feature, its size and its distance from the bottom end and one reference face. No general dimension solver.

**C13. Fit clearance (line 62) is two sentences, in no milestone, and reads two ways.**
*Alternative:* decide at milestone 2. Smallest: the model, lists and contract suite stay at zero; clearance applies to STL and 3MF export only.

**C14. Whole nanometres need a companion rule for area and volume.** One cubic inch is about 1.6e22 cubic nanometres, which does not fit in 64 bits.
*Alternative:* areas and volumes in 128-bit integers or exact fractions, with a test.

## D. Milestones and acceptance

**D1. Milestone 0's STEP clause does not test what milestone 3 needs** (names, several placed parts).
*Alternative:* the plan adds a second export of two placed solids with one name, recorded but not gating.

**D2. Milestone 3 must print how many sheets to buy (line 132), but the sheet layout that decides it is in milestone 5 (line 142).** Three 30 x 60 in panels are two sheets by area and three in fact.
*Alternative:* move the sheet packing calculation (not its drawing) to milestone 3, or print "at least N sheets, by area". Also state the board layout's goal (least total length bought, then fewest pieces) and its kerf rule, without which "matches exactly" (line 134) cannot be tested.

**D3. Three "done when" clauses cannot be judged as written.** "CSV opens correctly in a spreadsheet" (line 134) names no spreadsheet, and a cell holding `1/2` is commonly read as a date. PDF, STL and 3MF have no check. "The remaining entries in Kumiki's `joints/INDEX.md`" (line 70) is 55 rows, of which 3 have no code, 6 are decorations on one part and 23 are practice-only.
*Alternative:* CSV with one decimal column per dimension and one text column for the size as displayed, checked by a headless spreadsheet import. The PDF's text contains every row. STL and 3MF read back to the right volume. Milestone 4 starts with a closed joint list for you to approve.

**D4. The version 1 test (line 7) is checked only at milestone 5, and needs a person.** A usability problem in snapping or the joint tool would be found after milestone 4 has built on it.
*Alternative:* a scripted UI test builds the workbench and checks the list numbers in CI from milestone 3. You do a timed run at the end of milestones 3 and 5.

**D5. The performance targets (line 106) are in no milestone's check,** and "mid-range desktop" and "open" are undefined.
*Alternative:* a permanent benchmark in `kerf-cli` once joints exist; report the time from a parameter change to the new mesh at milestone 2 and load time at milestone 3; define the machine as yours.

**D6. A joint that stops fitting "cuts nothing" (line 15), so it also extends nothing,** and the cut list quietly loses a tenon's length. A rail of 28 1/2 in with a 2 5/8 in tenon at each end lists at 31 1/8 in instead of 33 3/4 in after one leg is nudged.
*Alternative:* a part with a joint in that state is flagged in the properties panel, the lists, the CSV and the PDF; the list header counts unresolved joints; `kerf-cli validate` exits non-zero.

**D7. Four requirements exist only in the agent files:** a keyboard route for every pointer action; inch output rounded to the user's fraction with a mark; wood-movement and short-grain warnings; a pulled-apart render of each joint from milestone 2.
*Alternative:* move each into SPEC.md with a milestone, or reword it in the agent file as a review hint. Tell me which you meant.

**D8. Nothing says which licences may be linked into the shipped app** (bundled fonts, Unicode data, OpenCASCADE).
*Alternative:* I list the licences in the dependency tree at the end of milestone 0 for you to read. A third-party notices file becomes a milestone 6 deliverable.

## E. Shop output (milestone 3)

**E1. The shopping list has no board-foot formula (line 132).** The trade counts nominal thickness, at least 1 in, before surfacing (NHLA rules 2019, paragraph 16). A 3/4 x 24 x 60 in part from 4/4 is 10 board feet; using the actual thickness gives 7.5, which is 25% low.
*Alternative:* the unit of sale (piece of a stated length, board foot, sheet, each) is a field of each stock entry. The formula and its source go into the hand-calculated test, and the figure is labelled "net, before waste".

**E2. "Identical parts" (line 132) is not defined,** and mirrored parts are not mentioned.
*Alternative:* a cut-list row is keyed by the blank: species, stock, overall thickness, width and length, and operations. Finished shape only annotates the row ("4: 2 as drawn, 2 mirrored").

**E3. The species override (line 32) lets the shopping list print stock in a species it is not sold in.**
*Alternative:* keep the override; say so where the species is chosen and on the shopping-list line.

## F. Catalogue data (milestones 1 and 3)

**F1. PS 20-25 Table 3 (line 78): confirmed, with four qualifications.** The address resolves, the table is on page 15, a 2x4 is 1 1/2 x 3 1/2 in, and nominal 6 and 8 are as the SPEC says. But: the sizes are minimum dressed sizes at 19% moisture or less; inches are the unit of record (47 of the 90 printed millimetre values are rounded); timbers are printed only as a deduction, so "do not apply a formula" cannot hold for them; and timbers of nominal 5 in and thicker are often sold green.
*Alternative:* store inches; compute timbers from the cited deduction row with a test that recomputes it; give a green and a dry entry for nominal 7 in and thicker; store `1 1/2 in` with a space, not the standard's `1-1/2`.

**F2. PS 20-25 has no stocked lengths,** which line 31 asks for.
*Alternative:* a second cited source (USDA Wood Handbook, FPL-GTR-282, chapter 6), with the lengths editable by the user.

**F3. Some files cannot be filled under "every size has a source".** The hardwood rule book (NHLA 2023) and the composite panel standards are paid documents; I found no public standard for dowels; "metric sizes" (line 81) names no market. The plywood and OSB standards (PS 1-22, PS 2-25) are free.
*Alternative:* ship what has a free, citable source. Everything else enters as user-defined stock until you name a source or a market. No metric file until then; North American stock is shown in millimetres in a millimetre project.

**F4. PS 20-25 gives no radius for eased edges.**
*Alternative:* draw square corners.

## G. Small wording

- Line 153, "freeform or curved modelling": say that cylinders for holes, dowels and pegs are in scope.
- Line 102, "triangle booleans cover display, cut lists, STL and 3MF": cut-list sizes come from the model's exact lengths, never from a mesh.
- AGENTS.md line 13, `just shot <project-file> <out.png>`: no project format exists in milestone 0 (see the plan).
- AGENTS.md line 34, floats "only inside `kerf-geom` and `kerf-render`": `kerf-step` must hand floats to OpenCASCADE (see the plan).

## What the review found sound

Whole-nanometre lengths; storing intent and deriving geometry; one module per joint behind a shared contract suite; keeping cuts as a tree of solids so STEP can be rebuilt from it; STEP in its own optional crate; layers for display only; Kumiki's part frame and face names; and spending the first milestone on the riskiest assumptions.
