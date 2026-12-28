# Kerf milestone 3A: interface rework

Written 2026-12-28, when the user gave the go-ahead ("let's proceed to milestone 3A"). The SPEC's section 6, "3A. Interface rework", is the requirement, with section 1's "always available" list. This file says what is built, in what order, what is left out and why, and how it is checked. The decisions behind it are ADRs 0017, 0018 and 0019.

## What the user gets

The things done most are one click away. A toolbar under the menu bar holds undo and redo, join, measure, duplicate, mirror, array, delete, the three quarter turns, group and ungroup, hide and isolate, the X-ray view and the joints' marks. A right click on a part, on a joint's mark, on a layer or on the empty view opens a menu of what can be done there. Everything can be done with the pointer and no key.

Five things that section 1 promises and Kerf did not have are added: a mirrored copy, a row of copies, groups, hiding and isolating parts, an X-ray view that shows the joints inside the wood, and a tape measure.

Opening and saving use the desktop's own file chooser where there is one.

## Done when (SPEC 6, 3A)

1. **Every action that works on the selection can be reached from a button or the right-click menu as well as from the menu bar.** Held by a test of the lists themselves (ADR 0019), and by a test that works every toolbar button and every right-click entry with the pointer.
2. **An automated UI test builds the section 1 workbench by pointer alone:** four legs, aprons, stretchers and a plywood top, with a joint at every meeting. The test sends no key at all, so no size is typed: every length comes from pulling an end to a step of the drag or to a face. It ends with the sizes written beside it by hand, no warning from `validate --strict`, and a cut list.
3. **Each item on the user's own list is fixed or given a milestone.** The user has not yet given a list. The hand-over asks for it; until then this is held for the lists Kerf's own result documents kept, below.

## In, and where it lives

| What | Where |
| --- | --- |
| The table of offers; the menu bar, the Properties buttons and the shortcuts rebuilt from it; a Selection menu in the menu bar | `kerf-app` |
| The toolbar and its pictures | `kerf-app` |
| Right-click menus: a part, a joint's mark, a layer, the empty view | `kerf-app` |
| Join by picking two parts; a switch that makes clicks add to the selection | `kerf-app` |
| Hide, isolate, show all; the X-ray view; the joints' marks on or off | `kerf-app`, and a see-through look in `kerf-render` |
| A mirrored placement, a mirrored face and meeting; a part's group and `SetGroup` | `kerf-core` |
| How each kind of joint's settings reflect; the contract's mirror clause | `kerf-joints` |
| Project file format 4 (a part's group), with the step from 3 and the kept format 3 files; what `~` means, once, on a printed list | `kerf-io`, `kerf-cli`, `samples/` |
| Mirror, array, group and ungroup in the window; the tape measure | `kerf-app`, with the nearest corner under the pointer from `kerf-render` |
| The desktop's file chooser on Linux, with Kerf's own as the fallback | `kerf-app`, the flake |
| The rough spots below | `kerf-app` |

### What each new thing is

- **Mirror** makes mirrored copies of the selected parts in a plane square to X, Y or Z, standing against the selection on that side, with the joints among them (ADR 0017). The copies are left selected to be dragged to their place.
- **Array** makes a row of copies: how many, how far from one to the next, and along which axis. One undo step. The joints among the selected parts are copied with each copy.
- **Group** and **Ungroup** (ADR 0018): a click on one part of a group selects them all; a second click selects the one.
- **Hide** takes the selected parts out of the view, **Isolate** takes out everything else, **Show all** brings everything back. None of them is saved or changes a list (ADR 0018).
- **X-ray** draws every part see-through with all its edges, so a tenon shows inside its mortise. Parts can still be clicked.
- **Measure** is a tool: click a point, click another, and read how far apart they are, straight and along each axis, in the project's units. It catches on the corners of the parts as they will be cut. It changes nothing and saves nothing.

### The rough spots, from the earlier result documents

Fixed here:

- The joints' marks can be turned off (milestone 2).
- With a joint current the Properties panel runs long: the two parts' own sections fold away under it (milestone 2).
- A kind of joint that does not fit says why in the chooser, where it was only dimmed (milestone 2).
- "Delete the joint" in the menu and "Remove joint" in the panel become one entry with one name (milestone 2).
- A layer's "Select parts" could not add to the selection: the layer's right-click menu can (milestone 1).
- The Project menu listed all 24 woods in one run: the woods a project already uses come first (milestone 1).
- A sheet's Stock line was cut short in the Properties panel (milestone 1).
- A part added from a search for "walnut" was not walnut (milestone 1).
- A tight board or sheet in the cutting layout is drawn differently, not only said in words (milestone 3).
- A joint value's live preview read a rounded draft (milestone 3).

Left, each with its reason, in the result document: whatever of the earlier "Smaller" lists is not above.

## Moved out of milestone 3A

The last result document put these under 3A for want of a place. They are not interface work, each needs data or a rule of its own, and none stands in the way of daily use. They go to milestone 5, which reworks the lists for sheet layout, unless the user wants one sooner:

- **Stock added by the user,** with hardwood under 1 in thick counted as the trade counts it. A part's width and thickness can already be set, and the project's copy of a stock can already hold a measured thickness and the lengths a yard sells.
- **Lengths for the stock that lists none** (4x4 and the like). They must come from a grading rule book, not from memory.
- **Near misses:** saying when a slightly smaller part would save a board or a sheet.
- **A waste allowance for hardwood** that the user sets.

**STEP export** stays parked, as the user decided again on 2026-12-28 by choosing this milestone first.

## Limits of milestone 3A

- A group has no name and cannot hold another group.
- Mirror makes copies; it does not turn a part into its mirror image in place.
- The mirror plane stands against the selection. A plane through a picked face or point is not offered.
- The tape measure reads between two points. It does not leave dimensions on the model: dimensioned drawings are milestone 5.
- The desktop's file chooser is Linux only. Windows and macOS keep Kerf's own.
- Width and thickness are still set in the Properties panel, not by a handle.
- The toolbar cannot be rearranged.

## Order of work

One writer for each crate at a time; work runs side by side only on different crates with the interface already in place.

1. **The shared types, in `kerf-core`:** the mirrored placement, face and meeting, and a part's group with its command. Small, and everything else builds on it.
2. Side by side with 1 and 3, in `kerf-app` and `kerf-render`: **the table of offers, the toolbar, the menus, the right-click menus and what the view leaves out.** It needs nothing from step 1.
3. Side by side, once 1 is in: **the joints' side of mirror** in `kerf-joints`, and **format 4** in `kerf-io` and `kerf-cli`.
4. **Mirror, array, groups and the tape measure in the window,** and the rough spots.
5. **The desktop's file chooser,** the pointer-only workbench test, and the pictures.
6. One review of the whole diff by `code-reviewer`, and one of the joints' change by `joinery-reviewer`. Fixes. Every acceptance check. The result document.

The desktop's file chooser is the one step that leans on something outside Kerf, a D-Bus service of the desktop. It is last so that everything before it stands without it.

## Checks

- `just check` and `just check-step`; `just deny`; `just flake-check`.
- The contract suite with its new clause, over every kind and every case.
- A format 3 file opens, and is written back as format 4.
- The two done-when tests above.
- Pictures looked at by the main session: the toolbar at the usual and the smallest window and at two screen scales, every picture on it, each right-click menu, the X-ray view of the reference bench, an isolated part, a mirrored end of a bench with its joints, an array, a measurement.
- `kerf-cli validate --strict` on both samples; the demo picture against `nix/reference/shot.png`; `just check-lists`, `just check-model-files`, `just spike-step`.
- CI on the three systems, if the user allows the branch to be pushed.

## Test numbers that will change

- `the_window_at_its_smallest` expects the 3D view to be at least 510 points tall. The toolbar takes a row, so that number goes down by the row's height. Nothing else about the smallest window may change.
