# Kerf milestone 2: the joint engine

Written 2026-12-27, when the user gave the go-ahead ("Lets keep going with milestone two"). The SPEC's sections 3 and 6.2 are the requirement. This file says what is built, in what order, what is left out and why, and how it is checked. The decisions behind it are ADRs 0012 to 0014. The risk list's section C (`docs/spec-risks.md`) is answered here item by item.

## What the user gets

Two parts are selected, "Join" is chosen, and Kerf offers the joints that fit how they meet, each with a picture, and says why the others do not. The chosen joint is cut at sensible sizes, can be changed afterwards, follows its parts when they move or change size, and says in shop words when it no longer fits. A part shows the length between its shoulders and the length to cut. The sample workbench has real joints.

## Done when (SPEC 6.2)

1. Every joint passes the contract suite (ADR 0014).
2. Changing a leg's length updates its joints.
3. An impossible joint explains itself.
4. Adding one more joint changes only its own module, its tests and the registry. Shown by the commit that adds the last joint.

Every milestone 0 and 1 check still passes.

## The joints

Seven kinds cover the SPEC's list for this milestone.

| Kind | Covers | How the parts must stand |
| --- | --- | --- |
| Butt | End or edge against a face; edge to edge | Touching |
| Miter | A square corner, both ends cut at 45 degrees | End on a face, at that part's end |
| Rabbet | A housing open on one side | End or edge on a face, at that part's end or edge |
| Dado | A housing across the grain | End or edge on a face, away from its ends |
| Groove | A housing along the grain | End or edge on a face, away from its edges |
| Half lap | Corner, tee, cross and splice | End on a face or end to end; or crossing through each other |
| Mortise and tenon | Blind and through | End on a face |

A joint never moves a part and never changes a size the user set (ADR 0013). A tenon, a lap or a housed end is wood added past the stored end, so the part's length to cut is longer than its length between shoulders, and both are shown.

## In, and where it lives

| Crate | Milestone 2 work |
| --- | --- |
| `kerf-core` | Faces by name. Joints in the document: the record, its rules, three commands (ADR 0012). |
| `kerf-geom` | A solid moved exactly from one part's frame to another's. A solid's mesh by the default kernel. |
| `kerf-joints` | How two parts meet. The joint trait, the parameter declaration, the registry. From a document to every part's finished solid and length to cut. Parts that run into each other. The contract suite. The seven kinds. |
| `kerf-render` | A scene from parts whose shapes are given to it. A mark for a part that could not be cut. |
| `kerf-io` | Joints in the project file, as format 2, with the step from format 1 and a kept format 1 file. The contract's save-and-load check over the registry. |
| `kerf-app` | The join chooser with pictures and reasons. The parameter panel built from the declaration, with the change shown before it is made. A mark on each joint in the view, which can be clicked. Shapes worked out off the UI thread. Both lengths in the properties panel. Deleting and duplicating joined parts. |
| `kerf-cli` | `shot` and `validate` with joints. A picture of any joint, together and pulled apart. Timings. The sample workbench with real joints. |

## The risk list's section C, answered

| Item | Answer |
| --- | --- |
| C1, the length rule covers ends only | ADR 0013: a joint adds wood past an end or an edge and never moves a part. A cross lap needs parts that already pass through each other. Growth past an edge that the stock cannot give is a joint that does not fit. |
| C2, two joints on one end | ADR 0013: the finished part is the stored box, plus what each joint keeps past a face, minus what every joint removes. |
| C3, joints that meet inside a third part | One check over the whole project: finished parts that share space. `validate` and the app report it. A joint's sizes never depend on another joint. |
| C4, the arrangement is detected again | ADR 0012: detection only proposes. The joint stores how its parts meet and is checked against that. |
| C5, the parameter kinds | ADR 0012: five kinds, each value worked out or set, stored under the kind's key and a rules number. |
| C6, the contract's definitions | ADR 0014. |
| C7, one assembly direction | ADR 0014: an ordered list of steps, one for each of these seven. |
| C8, accessories | None of the seven has one. The joint result gets the field with the first joint that needs it, in milestone 4. |
| C9, who owns the step from document to parts | `kerf-joints`, without a kernel. Meshes come after, keyed by the solid. `kerf-app` owns only the thread. |
| C10, what Kumiki gives | Frames and cutter shapes are taken as reference. No sizes and no defaults. Any ported file keeps the MPL notice and credits Kumiki. |
| C11, face on edge and tee lap | Butt takes an edge on a face. Half lap takes the tee. |
| C12, what each cut is | Every solid a joint removes or keeps carries a label. |
| C13, fit clearance | The model, the lists and the contract stay at zero. Clearance belongs to STL and 3MF export in milestone 3. |
| C14, volumes | Exact volumes are 128-bit. Mesh volumes are floats and are compared by ADR 0014's rule. |

## Limits of milestone 2

- **Only parts that stand square to the grid can be joined**, and a square corner is the only miter. A part turned to a free angle keeps its joints in the document, and they say why they cut nothing. Solids at a free angle do not exist yet (ADR 0001).
- **Two parts to a joint.** Panel in frame, which takes up to five, comes with its joint in milestone 4.
- **No fasteners, pegs or wedges.** They are milestone 4 joints.
- **No stopped or haunched variants** beyond what a kind's parameters give.

## Moved out of milestone 2

The milestone 1 plan put mirror, groups and the X-ray view here. They move to milestone 3A, the interface rework the user asked for on 2026-12-27 (SPEC 6). Mirror needs every joint to say how its sizes reflect, which is better decided once the seven exist. Copying joined parts stays here: a duplicate of several parts copies the joints among them.

Still waiting, as before: snapping at free angles (ADR 0009), and STEP export (ADR 0004).

## Order of work

1. By the main session, committed first: the decision records, `kerf-core`'s joint model, and `kerf-joints`' interface.
2. In parallel, one writer per crate: `kerf-joints` with `kerf-geom` (how parts meet, the step from document to parts, the contract suite, butt and mortise and tenon first); `kerf-io`; `kerf-render`.
3. `kerf-app` and `kerf-cli`, once step 2 is merged. The other five joints in `kerf-joints` at the same time, the last one as a commit of its own.
4. The sample workbench with joints, packaging checks.
5. One review pass (`code-reviewer` on the diff, `joinery-reviewer` on the joints), fixes, then every acceptance command and the evidence.

## Checks

- `just check`, `just check-step`, `just deny`, `just flake-check`, `just spike-step`, and the demo picture against `nix/reference/shot.png`.
- The contract suite over every registered kind, as part of `just check`.
- UI tests with pointer and keys: join two parts, change a size, undo and redo, save and reopen; lengthen a leg; make a joint impossible and read its reason.
- Pictures looked at: each joint together and pulled apart, the chooser, the panel, a joint that does not fit, the sample.
- Timings for a project of 200 parts and 300 joints against the SPEC's targets, reported and not gating.

## Rules carried over

- `nix/reference/shot.png` is not replaced. The plain render of the demo part keeps its bytes.
- No CI job is disabled or allowed to fail softly. A failure only on Windows or macOS is reported and left red.
- No stock size is typed from memory. Joint tests use made-up sizes and say so; real stock comes from the catalogue.
- Nothing is merged to `main`, tagged or released. Work is on the branch `milestone-2`. It is pushed for CI only once the user says so, as was asked for `milestone-1`.
