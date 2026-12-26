# Kerf milestone 1: place and size

Written 2026-12-26, when the user gave the go-ahead ("go ahead and begin on milestone 1"). The SPEC's section 6.1 is the requirement. This file says what is built, in what order, what is left out and why, and how it is checked. The decisions behind it are ADRs 0008 to 0011.

## What the user gets

An app in which a workbench can be laid out from unjoined parts and kept: a library of real stock, parts dragged into the view and snapped together, lengths set by a handle or by typing, species, layers, undo and redo without limit, and project files that survive a crash.

## Done when (SPEC 6.1)

1. An automated UI test drags out a 2x4, sets its length to 28 1/2 in, snaps a second to it, undoes and redoes all of it, saves, reopens, and gets an identical document.
2. Switching units back and forth leaves the saved file unchanged apart from the setting.
3. Hiding a layer hides exactly its parts.
4. The simple workbench (four legs, aprons, stretchers, a plywood top) can be built from unjoined parts. A sample project is kept in the repository, opened by a test and rendered by `just shot`.

Every milestone 0 check still passes.

## In, and where it lives

| Crate | Milestone 1 work |
| --- | --- |
| `kerf-core` | The document model, commands, undo (ADR 0008). Placement (ADR 0009). Reading and showing lengths (ADR 0011). |
| `kerf-catalog` | The rest of the softwood table, sheet goods, hardwood where a free source exists, and species, loaded into `kerf-core`'s types. Fixed and free sides. Stocked lengths. |
| `kerf-geom` | A placement as a matrix. A part's mesh. A part's exact world box. Snapping and the contact test, in whole nanometres. |
| `kerf-render` | A scene of many parts: colour by species, edge lines, ghosted parts, marks for hover and selection, a ground grid. Picking by ray. Pan, zoom and framing. |
| `kerf-io` | The project file (ADR 0010), saving in one step, autosave and recovery. |
| `kerf-app` | Library panel with search, drag and drop with a ghost, snapping with the active snap shown, length handle and field, typed distance during a drag, move and rotate, selection, layers panel, species, units switch, undo and redo, new, open, save, recovery. Errors shown in the app instead of closing it. |
| `kerf-cli` | `shot <project> <out.png>` and `validate <project>`. |
| Packaging | The MIME type and file association, a sample project, checks that the packaged app opens it. |

## Out of milestone 1, and where it goes

The SPEC's "always available" list is in no milestone (risk B4). This is the mapping:

- **In milestone 1 because they are nearly free once commands exist:** duplicate and delete.
- **Milestone 2, with joints:** mirror, copying jointed parts, X-ray view, fit clearance, groups.
- **Milestone 3, with shop output:** user-added stock, measuring, linear array, isolate.
- **Not shipped until a free, citable source or a named market exists (risk F3):** dowels, metric stock sizes, composite panels other than what PS 1 and PS 2 cover.

Also left out on purpose:

- **Snapping at free angles.** A part at a free angle can be placed, moved and typed into position, but does not snap (ADR 0009).
- **Geometry on a worker thread.** Unjoined parts are boxes, and building one takes microseconds. The app keys its derived scene by the editor's state number now, so that milestone 2 can move the work to a thread and drop stale results without changing the view.
- **STEP export.** Parked by the user on 2026-12-25 (ADR 0004). The app does not depend on `kerf-step`; `AGENTS.md`'s table now says so.

## Order of work

1. `kerf-core`'s model, by the main session, as the interface everything else builds on. Done first and committed.
2. In parallel, one writer per crate, each in its own worktree: length entry in `kerf-core`, `kerf-catalog`, `kerf-geom`, `kerf-render`, `kerf-io`.
3. `kerf-app`, then `kerf-cli` and packaging, one at a time.
4. One review pass (`code-reviewer`, and `joinery-reviewer` on the stock data), fixes, then every acceptance command and the evidence.

## Rules carried over from milestone 0

- `nix/reference/shot.png` is not replaced without the user's go-ahead. The plain render of the demo part must keep giving the same bytes; the new scene features are off in it.
- No CI job is disabled or allowed to fail softly. A failure only on Windows or macOS is reported and left red (the user's decision of 2026-12-23).
- Every stock size is copied from a cited source. None is typed from memory.
- Nothing is merged to `main`, tagged or released. The `milestone-1` branch is pushed for CI only once the user says so: the earlier go-ahead named the `milestone-0` branch.
