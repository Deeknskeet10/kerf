# Milestone 3A: result

Written 2026-12-28. Branch `milestone-3a`, on top of `milestone-3` at `144fe22`. Pushed on 2026-12-28 at the user's word; what CI then found is in the acceptance table. The plan is `docs/milestone-3a-plan.md`; the decisions are ADR 0017 (a mirrored copy), ADR 0018 (groups, and what the view leaves out) and ADR 0019 (what the window offers, and the desktop's file chooser).

## What there is now

- **A toolbar** of quick action buttons under the menu bar: undo and redo, Select several, Lift, Join, Duplicate, Mirror, Array, Group and Ungroup, Delete, the three quarter turns, Hide, Isolate and Show all, X-ray, Joint marks, the tape measure, and Frame all. Each is a picture Kerf draws itself, with its name, its shortcut and a sentence on hover. A greyed button says why.
- **Right-click menus** on a part, a joint's mark, a layer and the empty view. A right drag still slides the view.
- **One table behind all of it.** The menu bar, the toolbar, the right-click menus, the buttons in the panels and the shortcuts all read their words, their shortcut and their can-it-be-done rule from one place (ADR 0019).
- **Mirror:** a mirrored copy of the selected parts along X, Y or Z, with the joints among them, left selected to be dragged into place.
- **Array:** a row of copies, so many, so far apart, along an axis, shown faintly before they are made.
- **Groups:** a click on one part of a group selects them all; a second click reaches the one. Saved in the project file, which is now format 4.
- **Hide, Isolate, Show all, X-ray and Joint marks.** They are the window's state: not saved, not undo steps, and they never change a list.
- **A tape measure:** click two points and read how far apart they are, straight and along each axis, in the project's units. It catches the corners of the parts as they will be cut, tenons and all.
- **Lift and Select several as switches,** so nothing needs a key held down.
- **The desktop's own file chooser** on Linux, with Kerf's own dialog behind it and a switch in the File menu to choose between them.
- **On the lists:** what `~` means, and a sentence that sheets vary in thickness and should be measured before a dado is cut to fit one.

## Done when (SPEC 6, 3A)

| The spec asks | How it stands |
| --- | --- |
| Every action that works on the selection can be reached from a button or the right-click menu as well as from the menu bar | Met. `crates/kerf-app/src/tests/offers.rs` walks the table: every offer that acts on the selection is in the menu bar's Selection menu and in a part's right-click menu (a sub-menu counts and is opened by the test), every offer is shown somewhere, every toolbar button does what it says, every shortcut asks for its own entry's action, and a greyed entry's key does nothing. |
| An automated UI test builds the section 1 workbench by pointer alone | Met. `crates/kerf-app/src/tests/workbench.rs`, `the_workbench_is_built_by_pointer_alone`: four 4x4 legs, two long aprons, two long stretchers, two short aprons and a plywood top, 20 joints, two layers. The window counts every key and text event it hears and the test ends with that count at zero. No size is typed: each length comes from an end pulled to a step or to a face. It ends with every part's box against sizes worked by hand, every joint fitting, no warning of the kind `validate --strict` reports, the cut list's lines written by hand, and the project saved and opened again as the same document. |
| Each item on the user's own list is fixed or given a milestone | **Held open by the user.** On 2026-12-28 the user chose to give their list once they have used Kerf for a while; each item on it is then fixed or given a milestone. Kerf's own lists from the earlier result documents are dealt with under "The rough spots" below. |

## Acceptance

Run on `eb79798`, the last commit that changes code.

| Check | Result |
| --- | --- |
| `just check` | Passes: 1591 passed, 0 failed, 1 ignored. It was 1459 at the end of milestone 3. |
| `just check-step` | Passes: 1630 passed, 0 failed, 1 ignored. |
| `just deny` | `bans ok`. The list now holds `zbus` to one version as well. |
| `just flake-check` | "all checks passed!" The test check ran the 16 file chooser tests against a private `dbus-daemon` inside the Nix build sandbox, and the software render still matches `nix/reference/shot.png`, which was not replaced. |
| The joint contract | Held over 88 cases, 1320 turned cases and 348 mirrored cases, with no tolerance added for the mirror. |
| `kerf-cli validate --strict` | "no warnings" on `samples/workbench.kerf` and `samples/reference-bench.kerf`. |
| A format 3 file opens and is written back as format 4 | `crates/kerf-io/tests/project_file/format_4.rs`, on the two format 3 files kept under `crates/kerf-io/tests/files/`. |
| `just check-lists` | "every check passes": both lists as CSV in three unit settings, read back cell by cell, and the PDF's pages drawn. |
| `just check-model-files` | "both files pass": FreeCAD opens the STL and the 3MF with 22 parts. |
| `just spike-step` | "both files pass". |
| CI on the three systems | First run, on `650a7a9` after the push of 2026-12-28: **Linux passed** (the flake check). **Windows failed in one test**, `each_command_has_help` in `crates/kerf-cli/tests/shop_commands.rs`, which looked for `Usage: kerf-cli` where the program there is `kerf-cli.exe`; every test run before it passed, the test programs after it were not run, and the test is put right in the commit that adds this note. **macOS did not run**: GitHub gave the job no runner ("The job was not acquired by Runner of type hosted even after multiple attempts"). The run after the correction is in the milestone 4 result. |

Pictures looked at by the main session, redrawn from `eb79798`, in `kerf-research/m3a-evidence/app/`: the toolbar at 1280 and at 960 points wide; the sheet of its 21 pictures with their names at 1x and 2x; the right-click menus of a part (with its Turn sub-menu), a joint's mark, a layer and the empty view; the reference bench in X-ray with a measurement of 53 in between two shoulders; one end of the bench mirrored with its joints; an array of slats shown before it is made; the tight board in the cutting layout; the workbench the pointer-only test builds, solid and in X-ray; the card that waits for the desktop's chooser, Kerf's own dialog after a failure, and the File menu's switch. The isolated leg was looked at in the first window round and nothing in it has changed since.

## The rough spots

From the "Smaller" lists of the earlier result documents, as the plan set out.

| Rough spot | Now |
| --- | --- |
| The joints' marks cannot be turned off | A switch, Joint marks (`K`). |
| With a joint current the Properties panel runs long | The two parts' own sections fold away under the joint's. |
| A kind of joint that does not fit is only dimmed | Already said in words under each kind since milestone 2; checked, nothing to change. |
| "Delete the joint" and "Remove joint" are two names | One entry, "Remove joint". |
| A layer's "Select parts" cannot add to the selection | "Add its parts to the selection" in the layer's right-click menu. |
| The Project menu lists all 24 woods in one run | "Used in this project" first, then "Other woods". |
| A sheet's Stock line is cut short | It wraps. |
| A part added from a search for "walnut" is not walnut | The Add button and a drag both carry the wood the search names. "oak" alone names two woods, so it gives the stock's usual wood. |
| A tight board is only said in words | Outlined in heavy red dashes as well. Sheets have no drawing in the window yet, so this is boards only. |
| A joint value's live preview reads a rounded draft | It reads what is typed. |
| What `~` means | Said once on each list that shows one. |

Not touched, and still open: in `kerf-io`, a stock's sizes written as nothing are refused without a line number, a long list of layers is cut short in a PDF's title, and a table's total can land alone on a page; in `kerf-app`, there is no turning mark while an export is written. None is in the way of daily use.

## What the reviews found

One pass each, as the user asked on 2026-12-25.

### The woodworking review

It read the mirror, the ties, the groups and the lists' new sentence, ran the joints' tests and the list commands, and looked at pictures of three mortise-and-tenon cases. It found the mirror's geometry a true mirror image for every kind of joint, and found no kind but the mortise and tenon that needs to say how its settings reflect.

- **A mirrored leg grew downward (must fix; fixed).** A mirrored copy stands on its top end, so a length typed for it grew it down through the floor while its original grew up. A typed length now keeps the part's lowest corner where it is, for every part that stands square. The same rule mends a part the user turned over by hand.
- **"Set back from the other edge" did nothing with a centred tenon (fixed).** It now shows only when the rail is exactly midway and a set-back has been set, so turning it on moves the tenon. A centred midway tenon is centred by the rail's own sides and crosses a mirror with no setting.
- **The `~` sentence is true but is not what matters at the saw (fixed).** A 3/4 sheet may be 0.8 mm thicker than the least the standard allows, four times what `~` rounds away. The cut list now says that sheets vary and to measure yours before cutting dados, grooves and rabbets.
- **A cited page is the PDF file's page, not the printed number (fixed, comments only).** Every cited page of the three sources was checked against the files.

Left, with its reasons: a mirrored copy keeps its original's name, so a left and a right leg share one (they are one line on the cut list, rightly; marking handed pairs belongs with part drawings in milestone 5). A tenon with a set-back jumps to the other edge when its rail is dragged past the middle of a post; a choice of edge in every stand would stop it (older than this milestone). The miter's words when it refuses a rail as wide as the other part is long name no end.

### The code review

Two passes over two halves: everything up to the pointer-only test, then the file chooser round. No must-fix in the first; one in the second.

- **A closed chooser was treated as a failure (must fix; fixed).** The portal's code 2 was a failure, and the GTK and GNOME choosers send it when their window is closed. See ADR 0019, "As built".
- **Snapping saw parts that Hide or Isolate had taken out of sight (fixed).**
- **Three offers disagreed with their actions (fixed):** Delete was live on a locked part, Ungroup was greyed by a lock on a part it would not touch, and the keys for Hide and Isolate acted on a list page where their entries were greyed. A greyed entry's key now does nothing, for every entry.
- **The Array dialog worked its copies out three times a frame (fixed).** Once per change now: 85 ms for a keystroke at 200 copies of the 15-part sample bench in a debug build, 12 ms for a quiet frame.
- **A group number at the top of the range could hand a copy a number in use (fixed).**
- **The Layers panel's row wrote its own words and rules (fixed):** it is drawn from the layer's offers.
- **A test's two tolerances contradicted each other (fixed):** see "Test numbers that changed".
- **ADR 0018 and the code disagreed about a locked member of a group (the record was wrong; corrected).**
- **Tests added where the review found none:** a locked member of a group, the lock's refusal by its own error, undo and redo of Mirror, Array and Group compared as whole documents, a chosen save that already has its extension.

Checked and found sound: every document change goes through a command and is one undo step; the view's state is not a command and is not saved; the mirror's arithmetic and the tape measure's are whole nanometres with every step checked; format 4's reader, writer and the step from 3; no shortcut bound twice; no new dependency between crates; nothing that only Unix compiles.

Noted and left: `#[rustfmt::skip]` on one function in `crates/kerf-io/src/read.rs` keeps a rule's marker on the line it marks, and hides nothing; the workspace's rule against float lengths does not cover `kerf-app` (read by hand this time: no float length in the new code).

### Not reviewed

- **The fixes that followed each review** were checked by their own tests, most of them by planting the fault again and seeing the test fail, and by the acceptance run. They were not read by a reviewer a second time: the joints' and lists' fixes after the woodworking review, the eleven fixes in the window after the first code review, and the file chooser's fixes after the second.
- **macOS has not compiled this milestone's code, and Windows had one test fail.** See the acceptance table: Windows built everything and failed one test on the program's name, which stopped the run there, and macOS was given no runner. Before the push, the file chooser round was checked by swapping every `target_os = "linux"` for `"windows"` in a copy of the tree and running clippy on Linux, which proves the `cfg`s are whole and nothing more.
- **The path through a real desktop portal.** See "For the user to try by hand".

## Decided while building

- **A mirrored copy turns the part's own Z over, not its X** (ADR 0017, "Why Z and not X"). The first form was wrong by a nanometre for every size with an odd number of 64ths. The contract's new clause caught it before anything used it.
- **Ties** (ADR 0017): a butt standing at a corner with both ends level stores a corner on its copy; a mortise and tenon with a rail exactly midway and a set-back set gained a yes/no setting that the mirror turns over on the copy. That copy stores a value the user did not set, which ADR 0012 otherwise never does.
- **A parameter can be shown only where it applies** (`Param::only_where_it_applies`). The joint's panel is still built from the declaration, with no word about any one kind.
- **A typed length keeps the lowest corner** (ADR 0017, consequences).
- **A locked member of a group is selected with it**, and the group then does not move (ADR 0018).
- **Group number 0 is a group like any other** in the file (ADR 0010, "Format 4").
- **The file chooser's crate, its three answers and its switch** (ADR 0019, "As built").
- **Lift became a switch**, found by the pointer-only test.
- **Moved to milestone 5** (my proposal; the user agreed on 2026-12-28): stock added by the user, lengths for stock that lists none, near-miss hints, and a waste allowance for hardwood. They need data or rules of their own and are not interface work.

Two rules older than this milestone changed for parts that were never mirrored; both are in ADR 0017 under "Ties". A joint that stores a corner at the bottom end between parts level at both ends is now worked out at the bottom. And one rare tenon moved by one nanometre.

## Test numbers that changed

- **`gallery::the_window_at_its_smallest`:** the 3D view's least height went from 510 to **478** points. The toolbar's row is 28 + 2 + 2 = 32 points, as the plan said it would be.
- **`tests/measure.rs`, `A_GRID_LINE_AT_MOST`:** raised from 26 to 47 in the first window round, to let a corner pixel sit where two grid lines cross, and **put back to 26** after the code review showed 47 contradicted another limit in the same file. The corners are now sampled away from crossings instead.
- **`the_toolbar_has_room_for_five_more_buttons`** became `the_toolbar_row_fits_the_smallest_window`: the five buttons now exist.
- **Expected list texts** gained the two new sentences: in `crates/kerf-cli/tests/shop_commands.rs` and `crates/kerf-io/tests/shop_marks.rs`.
- **The status line for an undo with nothing to undo** now reads "Not done: There is nothing to undo.", since a greyed entry's key now reports its reason like any other refusal.
- **`an_export_is_never_a_project_and_a_folder_refused_is_said`** no longer uses a read-only folder, which Windows does not honour. This was the one failure in CI on `milestone-3`.

No tolerance was loosened and no test was skipped.

## For the user to try by hand

Nothing in this session may open a window or a dialog on the user's desktop, so two things have only been checked against stand-ins.

**The desktop's file chooser.** Every test speaks to a stand-in portal on a private bus. In the app (`just run`, or the packaged build):

1. File > Open should bring up the desktop's own chooser, with Kerf's window still drawn behind a card that says it is waiting. Choosing a `.kerf` file opens it.
2. Close the chooser with its Cancel button, and again with its window's close button or Escape. Either way nothing else should open, and File > Open should bring the desktop's chooser back. This is the case the code review caught, and what GNOME's chooser answers here was read, not run.
3. With the chooser open, press Escape in Kerf's window: the card goes and nothing opens. Click the card's button instead: Kerf's own dialog opens and File > "Use Kerf's own file dialog" is ticked. Untick it and File > Open asks the desktop again.
4. Save As with a name typed without `.kerf`, over a project of that name: Kerf says it added `.kerf` and asks before replacing. Save As onto an existing `.kerf` chosen in the list: the desktop asks, and Kerf does not ask again.
5. If the desktop's chooser never shows at all, Kerf's own dialog should open by itself with the reason in the status line. `kerf --own-file-dialog` always uses Kerf's own.

**The window under a real pointer.** The pictures were drawn without a screen and the pointer was a test's. Worth a minute each: hover a toolbar button for its name and shortcut; right click a part; mirror one end of a bench and drag the copy to the other end; an array of slats; the tape measure between two shoulders in X-ray.

## Rough in use, as built

Noticed while building and looking at the pictures. None was in the plan's limits; each is small.

- Mirror makes its copy with no preview, against the selection. When the selection overhangs, a clash notice can show until the copy is dragged away.
- Joining by pointer alone is slow: Join, a click, a click, and a chooser to scroll, for each of a bench's 20 joints.
- A part at the back can only be clicked after the view is turned.
- The tape measure's reading can sit over the part being measured.
- With a joint current on a full bench, the fold for "The two parts" is below the panel's edge until it is scrolled.
- The hover text of File > "Use Kerf's own file dialog" drops over the entries below it while the pointer is on the switch.
- Neither Kerf's own file dialog nor the card that waits for the desktop's dims the window behind it.

## Waiting for a later milestone

- **STEP export** stays parked, as the user decided on 2026-12-25.
- **Milestone 5:** the four things under "Decided while building", marking handed pairs, a choice of edge for a tenon's set-back in every stand, and sheets drawn in the cutting layout.
- **Milestone 6:** the desktop's file chooser on Windows and macOS, and a parent window for the Linux one.
