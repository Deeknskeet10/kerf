# Milestone 1: result

Written at hand-over, 2026-12-27. The plan is `docs/milestone-1-plan.md`, and the decisions behind it are ADRs 0008 to 0011. This file says what the milestone's conditions showed, what the reviews found, what was fixed, what was decided along the way, and what waits for a later milestone. Read the list for your milestone before you start it.

## Done when (SPEC 6.1)

| Condition | Result | What holds it |
| --- | --- | --- |
| An automated UI test drags out a 2x4, sets its length to 28 1/2 in, snaps a second to it, undoes and redoes all of it, saves, reopens, and gets an identical document. | **Pass.** The test uses pointer and key events only, and its sizes and places are worked out by hand in the test. | `two_2x4s_are_dragged_out_sized_snapped_undone_redone_saved_and_reopened` in `crates/kerf-app/src/tests/tools.rs` |
| Switching units back and forth leaves the saved file unchanged apart from the setting. | **Pass.** One line of the file changes, and switching back gives the first file's bytes. | `switching_units_changes_only_the_units_line_and_switching_back_changes_nothing` in `crates/kerf-app/src/session/tests.rs`, and from the menu in `crates/kerf-app/src/tests/shell.rs` |
| Hiding a layer hides exactly its parts. | **Pass.** | `hiding_a_layer_leaves_out_exactly_its_parts` in `crates/kerf-render/src/project.rs`, and through the window in `a_hidden_layer_leaves_the_scene_and_the_selection_and_a_ghost_cannot_be_picked` in `crates/kerf-app/src/tests/shell.rs` |
| The simple workbench can be built from unjoined parts. | **Pass, with one thing not done.** The bench is built through commands by a test, from the catalogue's own sizes, and every part's place is held against hand arithmetic. It is kept as `samples/workbench.kerf` (15 parts), which `validate --strict` passes, `shot` draws, and the packaged app opens under X11 and under Wayland. **Nobody has built the whole bench by pointer in the app.** Each operation it needs (place, size, snap, turn, move) has its own pointer test. | `crates/kerf-cli/tests/workbench.rs`; the flake checks `sample-validate`, `sample-render`, `start-x11` and `start-wayland` |

Every milestone 0 check still passes. The demo part drawn by `just shot` is still equal, byte for byte, to `nix/reference/shot.png`.

## Acceptance

Run on `ef0e7e8`, the last commit that changes code; the only commit after it adds this file. The logs and pictures are kept beside the repository in `kerf-research/m1-evidence/`, which is not committed.

| Command | Result |
| --- | --- |
| `just check` | Exit 0. 1036 tests passed, none failed, 1 ignored. |
| `just check-step` | Exit 0. 1075 passed, none failed, 1 ignored. |
| `just deny` | Exit 0, "bans ok". |
| `just flake-check` | Exit 0, "all checks passed!", 17 checks. The packaged app said `kerf: opened workbench.kerf, 15 parts` under X11 and under Wayland. |
| `just spike-step` | Exit 0. FreeCAD 1.1.4 opened `jointed.step` as one solid and `legs.step` as two. |
| `just shot` against the reference | On the software driver, `cmp` finds the picture equal to `nix/reference/shot.png`. |
| `kerf-app` and `kerf-render` tests on the software driver | Exit 0. 347 passed, none failed. |
| CI, all three systems | Run 52063352874 on `ef0e7e8`: Linux (`nix flake check`), Windows and macOS (`just check`) all passed. |

Each subagent's work was accepted only with planted faults: a fault put in on purpose, one at a time, and a named test seen failing on it. The last two rounds alone planted 28.

Pictures looked at by the main session: the window empty, with parts, with a ghosted and a hidden layer, the file dialog, a refused length, a part being placed with its snap marks, a length handle being pulled, the sample workbench, the plywood wording in inches and in millimetres, the wood choice, the search by wood, the Project menu, the sample as `shot` draws it, and the packaged app's own picture of the sample from the X11 start check.

## What the reviews found

Two reviews ran, once each: `code-reviewer` on the whole diff, and `joinery-reviewer` on the stock data, the sample and the size notes.

The code review found nothing serious: no path that loses saved work, panics on input, breaks undo or gives a wrong size. The woodworking review found every catalogue size equal to its printed source (PS 20-25 Table 3, PS 1-22 Table 10, Wood Handbook Table 6-4), and seven things to fix in wording and behaviour.

### Fixed before hand-over

- **A project opened by a relative name kept that name.** A copy of unsaved work recovered later from another folder could be saved into the wrong folder, over another file. Paths are made absolute when they enter the session.
- **Saving.** A saved file keeps the permissions of the file it replaces. The folder is written through to the disk after the move. Ctrl+S works while a field has the keyboard and in the middle of a drag. A save that fails keeps the project marked as changed and the window open.
- **Copies of unsaved work.** One is written at once when the app stops itself for a fault. One is removed when the user undoes back to what was saved.
- **Plywood thickness is a range, as the standard gives it.** A sheet's stock side now comes between a least and a most (`Dimension::Range`), for 3/4 plywood 18.65 to 19.45 mm. A sheet typed at its measured 3/4 in gets no note; one typed below the range is "thinner than the stock is made"; nothing is called "planed". The library and the properties panel say what such sheets measure, that Kerf draws the thinnest, and to measure the sheet before cutting a groove for it.
- **A typed width or thickness keeps the part's lowest corner where it is.** Before, the part grew about its middle, and the sample's top sank into the ten parts under it.
- **The sample's top was held only around its edge.** Two cross rails of 2x4 now divide the 57 in between the short aprons into three bays of 18 in.
- **The 6x6 was labelled "dry".** PS 20-25 defines dry only below nominal 5 in. It now says the size is the same green or dry and that timbers are often sold green, which is the standard's wording.
- **`validate`** says when it could not check lengths because a stock lists none, and when parts at a free angle were not tested for passing through each other. Both are notes outside the warning count, so `--strict` can pass.
- **Woods.** The library search finds stock by a wood it is sold in. A part can be given any wood, the stock's own first, as the SPEC asks. The project's wood for new parts is set in the Project menu, and a layer's parts can be selected together.
- **Smaller.** Replacing a stock is refused when it would resize a part in a locked layer. `1 3/2` in a length field is refused with what to type instead. A stock dropped over the side of a part lands under the pointer, not behind the part. A run that counts one part says "1 part".

### Declined for milestone 1, with the reason

- **One part whose shape cannot be built stops the whole scene from being redrawn.** No milestone 1 input can cause it: an unjoined part is a box. It must change with joints, and is listed under milestone 2.
- **The file dialog is behind an interface with one implementer.** It is three methods, and the desktop's own chooser is the likely second.
- **Four commands have no caller yet**: replacing and removing a stock or a species. They are the model's half of user-added stock, which the plan puts in milestone 3, and they are tested.

### Not reviewed

The code reviewer did not reach the renderer's internals and shaders, the camera, the layers, library and menu panels beyond their actions, or `kerf-step`. The panels were changed again after the review, in the last round of fixes, and that round was not reviewed a second time.

## Decided while building

These were the main session's calls. Each can be changed; say so if one is wrong for you.

- **The file dialog is Kerf's own**, drawn in the window, not the desktop's chooser. It needs no new dependency and is tested like any panel. It does not know the desktop's bookmarks or recent files.
- **A level drag never changes height.** A plain drag moves a part level and Shift-drag moves it up and down, and snaps are taken only along the directions the drag moves in. So a board dragged over another does not climb onto it. A stock dropped from the library onto a part's top face does land on it.
- **A new part takes the project's wood only if its stock is sold in it.** Choosing red oak for the project does not make a new 2x4 red oak. The menu says so. It is the model's rule (`Document::species_for` in `kerf-core`).
- **The project file's format number is still 1** though the range form was added: nothing has been released (ADR 0010).
- **`1 3/2` is refused** in a length field as a likely slip. `11/2` alone still reads as 5 1/2 (ADR 0011).
- **A folder that cannot be written through after a save is not reported**: the file is in place, and the only message available would say it was not.
- **The Wood Handbook chapter** was fetched from the Forest Service's research portal. Its checksum is recorded, and it is the same publication as the laboratory's own copy.
- **The catalogue lists no stocked lengths** for boards, the 2x3, the 4x4, the 4x6 and the 6x6, because no free source gives them. `validate` says so for each such stock a project uses.
- **One test's tolerance was loosened.** In `crates/kerf-app/src/tests/measure.rs` a corner of the picture may now differ from the background by 26 where it was 2, because a grid line can cross the corner. The reason is in the constant's comment.

## Waiting for a later milestone

### Milestone 2 (joints)

- **Geometry off the UI thread.** The scene is still built on the UI thread. The view is keyed by the editor's state number, so stale results can be dropped. What is missing is the thread, a way to draw a part whose cuts failed as its blank with a mark, and a mesh cache keyed by more than a part's size.
- **The woodworking reviewer's advice for joints** is in `kerf-research/m1-evidence/review/joinery-report.md`, which is not committed: the proportions of a tenon in a 2x4 rail, cut lengths of 58 in and 22 in for the sample's aprons once they are tenoned, tenons that just meet inside a leg, short grain at the tops of the legs, and a warning for wide solid boards.
- **From the SPEC's always-available list:** mirror, copying jointed parts, the X-ray view, fit clearance and groups.
- **Snapping at free angles** is still not done (ADR 0009).

### Milestone 3 (shop output)

- **The saw blade's width in cut lengths**, as an option to turn on or off (the user's requirement of 2026-12-24).
- **User-added stock**, measuring, linear array and isolate. The model's commands for stock and species are there.
- **Stocked lengths** for the stock that lists none, if a source is found.

### Smaller, for whoever is next in that code

- **`kerf-app`:**
  - The camera does not follow a part dragged out of view.
  - A part resting on the ground beside another reports the snap "flush with" its neighbour, not "on the ground".
  - "Select parts" replaces the selection and cannot add to it.
  - The Project menu lists all 24 woods in one run.
  - The Stock line of a sheet is cut short in the properties panel, and the whole text is only on hover.
  - A part added from a search for "walnut" is not walnut.
  - A copy of unsaved work that names its project by a relative path, written by an earlier build, opens with no file.
- **`kerf-catalog`:** the birch, maple and red oak plywood woods are listed by no sheet stock.
- **From the woodworking review, left as they are:** `2 x 4` and `1,5` typed as a length are refused without saying what to type; the sample's top has no overhang for clamps; nothing in the sample says it is a layout and not a plan.
- **`kerf-io`:** a replaced symlink gets default permissions, even when the file it pointed to was private.
- **Carried from milestone 0 and still open:** a test that a resize reuses the texture id; CI's Linux job never runs the default build without STEP; the layering test trusts package names; the default sizes of `demo-step` are written twice; ADR 0005 lists FreeCAD among pinned versions and the flake does not pin it.

### Milestone 6 (release)

Unchanged from `docs/milestone-0-result.md`. STEP export stays parked (ADR 0004).
