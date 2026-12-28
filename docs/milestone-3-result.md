# Milestone 3: result

Written 2026-12-28. Branch `milestone-3`, on top of `milestone-2` at `46ed4a1`. Not pushed, so CI has not run on it. The plan is `docs/milestone-3-plan.md`; the decisions are ADR 0015 (the lists and the layout) and ADR 0016 (files for other programs).

## What there is now

- **A cut list.** Identical parts share a line, grouped by species and stock, with quantity, the size to cut (tenons included), the length between shoulders, layers and names, and a total for each species.
- **A shopping list.** Dimension lumber by the board, sheets by the sheet, hardwood by volume (board feet, or cubic metres in a millimetre project), each species with its totals.
- **A cutting layout** for boards, with the lengths each stock is sold in editable in the window, and a count of sheets by ripping strips.
- **The saw's blade** as a project setting: its width, 1/8 in to start with, and a switch that allows for it in layouts or does not. It never changes a part's size.
- **Files:** both lists as CSV, all three lists as a PDF, the model as 3MF and STL. From the window (File > Export, and buttons on the lists) and from `kerf-cli` (`cut-list`, `shopping-list`, `layout`, `export`).
- **Project file format 3,** which keeps the saw and a hardwood stock's rough thickness. A format 2 file opens and gets the usual saw.
- **A reference project,** `samples/reference-bench.kerf`: 22 parts in five woods with 20 mortise-and-tenons, with every list worked by hand in the plan.

STEP export is not in this milestone. See "STEP export" at the end.

## Done when (SPEC 6.3)

| The spec asks | How it stands |
| --- | --- |
| A hand-calculated reference project matches exactly, including tenon lengths, kerf with the allowance on and off, and a total for each species in a mixed-wood design | Met. `crates/kerf-io/tests/reference_bench.rs`, 13 tests, each expected number from arithmetic written in the test or the plan. The woodworking review worked the numbers again by hand and found them right. |
| No layout exceeds its board or mixes species | Met. `crates/kerf-io/tests/shop_property.rs` holds it over 500 made-up projects, and the code review looked for a way round it and found none. |
| CSV opens correctly in a spreadsheet in both unit systems | Met. `just check-lists` opens both lists in Gnumeric in fractional inches, decimal inches and millimetres and reads every cell back as written. |
| FreeCAD opens the STEP export with every part named, in place and the right volume | **Not met: STEP export is parked** at the user's direction of 2026-12-25. In its place for now, FreeCAD opens the 3MF and STL exports (`just check-model-files`): 22 parts, each with the right box and volume, and in the 3MF each named. |

## Acceptance

Run on `d3322e1`, the last commit that changes code.

| Check | Result |
| --- | --- |
| `just check` | Exit 0: 1459 passed, 0 failed, 1 ignored (the kernel spike, as before). Milestone 2 ended at 1298. |
| `just check-step` | Exit 0: 1498 passed, 0 failed, 1 ignored. |
| `just deny` | Exit 0: "bans ok". |
| `just flake-check` | Exit 0: "all checks passed!" (the package, format, clippy, tests, `deny`, the toolchain, the kernel test, the STEP files, the software render against the reference, the shipped sample, the app's start under X11 and Wayland, run paths, the desktop entry). |
| `just spike-step` | Exit 0: "both files pass" in FreeCAD 1.1.4. These are milestone 0's two test solids, not a project's export. |
| `kerf-cli validate --strict` on both samples | "no warnings" on `samples/workbench.kerf` and on `samples/reference-bench.kerf`. Each has one note: the 4x4 lists no stocked lengths. |
| The demo picture against `nix/reference/shot.png` | The same bytes, drawn on the software driver as the reference was. On this machine's own graphics card the bytes differ, as in every milestone. |
| `just check-lists` | Exit 0, "every check passes": eight CSV files (both lists in three unit settings, and once with names that start with `=`, `+`, `-` and `@`) read back from Gnumeric cell for cell; the PDF written twice with the same bytes in inches and in millimetres, three pages each, every line of both lists found in its text; a PDF of one layer headed as such on every page. |
| `just check-model-files` | Exit 0, "both files pass". 3MF: FreeCAD reads 22 closed bodies, each matched to its part by box and volume, 22 named objects in the file. STL: 22 closed parts when cut back into parts by their triangle counts; read whole, FreeCAD joins touching parts into 342 pieces, which the check counts and the export warns of. |
| A format 2 file still opens | Yes: `the_kept_workbench_of_format_2_opens_as_the_sample_of_today` in `crates/kerf-io/tests/project_file/joints.rs` opens the milestone 2 sample kept in `tests/files/workbench-format-2.kerf` and gets the same document as today's sample, with the usual saw. |
| CI on Windows and macOS | Not run: the branch is not pushed. |

Pictures looked at by the main session, in `kerf-research/m3-evidence/` (not in the repository):

- `app/`: the three lists in the window with the blade allowed for and not, a selected line, the smallest window, an empty project, the Export menu, and an export in hand.
- `check-lists/`: the PDF's three pages on Letter in inches and on A4 in millimetres. The millimetre figures on the layout page were checked by hand against the inch ones.
- `reference-bench.png`: the reference project drawn.

## What the reviews found

One woodworking review and one code review, as the user asked on 2026-12-25 (one pass each, no second opinion).

### The woodworking review

It worked every number of the reference project by hand and found them right. What it would not take to a yard was in the rules and the words. Fixed, with the rule now in ADR 0015's last section:

- **With the blade not allowed for, a layout could show a board that cannot be cut.** Seven parts filling a 12 ft board to the inch leave nothing for six cuts. The switch still does what the user asked: nothing is added and nothing more is bought. The layout now marks such a board as tight and says what the cuts take, and the shopping list says the line holds one.
- **A sheet used to its last sixteenth.** A panel may be up to 1/16 in under its stated size (PS 1-22, section 5.10.1). A sheet used to its full width or length is marked: measure yours.
- **Hardwood's volume read like an order.** It is now "board feet in the parts", with the longest and widest part and a plain sentence that boards are sold whole and more must be bought. Kerf adds no waste allowance of its own.
- **Stock with no lengths listed** gave only a total. It now gives the pieces and the total with the cuts between them.
- **A part whose joint does not fit** now says what to do (do not cut it until the joint fits) and its length carries a mark.
- **Wording** a woodworker would misread: "left out" for the blade, "square and sound" for board ends, the sentence about sheets, and the export's sentences.
- **The window's cut list had no Stock column.**
- **A species' total added the lengths of different stocks together.** It is now a count of boards.

Declined or left for later, with the reason:

- **Count an unsure part at its length plus the joint's addition.** A joint that does not fit cannot always say what it would have added, or to which part. The flag stays on both parts, and the words are stronger.
- **Say when a slightly smaller part would save a board or a sheet.** Useful, and beyond the spec: the reference bench buys a second sheet over 1/8 in. Milestone 3A.
- **A longest board the user can carry.** The lengths a stock is sold in can already be edited in the window, which does this by hand.
- **Count hardwood under 1 in thick as 1 in,** as the trade does. No stock in the catalogue is that thin; it comes with user-added stock in milestone 3A.
- **A suggested volume with a waste allowance.** The sources the review read give a third to a half. A setting the user owns would be honest; a number Kerf picks would not. Milestone 3A, if wanted.
- **Millimetres to fewer places.** A project drawn in inches and shown in millimetres prints lengths like 650.875 mm. That is the units module's rule for the whole app (ADR 0002), not the lists'.
- **Plywood's thickness shown as ~47/64 in.** It is the thinnest the standard allows, and the part's panel says to measure the sheet. The printed lists do not say what the `~` means.
- **The reference bench's two tenons meet at a line inside each leg.** Sound as drawn; a real mortise cut a little deep would break one into the other. It is a test fixture, and its file carries no comment about it.

### The code review

It found the board rule, the strip rule, the saw's arithmetic, the volumes, which parts share a line, and the CSV guard sound, and could not get round any of them. Fixed:

- **Two species with one name got each other's totals** in the cut list and the shopping list tables, which grouped by the shown name.
- **Editing the lengths a stock is sold in rounded the lengths that were not touched.** A stock sold at 2440 mm, shown as `~96 1/16"`, came back as 2439.9875 mm. The same fault was in the blade width, the Properties sizes and a joint's values, and is fixed in all of them.
- **A long name with no space made the PDF break sizes one character to a line.**
- **Closing the window while an export ran lost it without a word.** The close is now refused until the file is written.
- **A CSV save was refused only after its dialog,** while a PDF or model export ran. It now goes through.
- **A length was scaled as a float in the window's bars.** Whole numbers now, as in the PDF.
- **The loop that gathers a model file's parts was written three times.** It is one function in `kerf-io` (`export::model_parts`).
- **Two refusals of a bad rough thickness did not name their line.**
- **3MF let two characters through that XML does not allow.**
- **An STL too large to hold aborted** instead of being refused.
- **The lists' cover:** a layer added later now starts ticked, and under the Selection cover a line is no longer a button that shrinks the list under the pointer.
- **Tests:** the property test now also checks that a part called too long or too big really is, that each piece has its part's length, and that no board could be a shorter listed length.

Left as it is:

- **The property test has no joints.** Deriving joints for 500 made-up projects belongs with `kerf-joints`; the reference project covers lengths grown by tenons.
- **A hardwood part thicker than its stock's rough thickness is counted at the rough thickness,** as ADR 0015 says. Such a part already carries the note that it is larger than its stock.
- **Two versions of one font-reading crate are linked,** because the PDF library pins an older one than egui's. They read the same font files.
- **A stock's other sizes written as nothing** (`thickness = "0 in"`) are still refused without a line number. Only the rough thickness was fixed.
- **A joint value's live preview** reads a rounded draft as typed. What is stored is exact.

### Not reviewed

- The reviews each ran once, before the fixes. The fixes were checked by their own tests and by `just check`, not by a second review.
- The wording in `words.rs` was read by the woodworking review, not by the code review.
- The 3MF file was read by FreeCAD and by a zip and XML reader, not by a 3MF validator.
- The PDF was drawn and its text read back; it was not opened in a desktop PDF reader or printed.
- The spreadsheet check uses Gnumeric only, not LibreOffice or Excel.
- Nobody has used the lists at a real yard.

## Decided while building

- **STEP export waits** (see the end), and fit clearance waits with it: model files hold joints at exactly the drawn size.
- **Sheets are counted by ripping full-length strips,** widest part first, no part turned. It is how a sheet is broken down with a circular saw, it can be checked with a pencil, and it may count more sheets than a tighter layout. A drawn sheet layout is milestone 5.
- **Boards are chosen by a rule a person can check:** longest parts first onto the first board that holds them, tried from every listed length, keeping the plan that buys the least length. An early version could buy more than one board per part would; the rule was amended and a property test holds the bound.
- **A board foot is 144 cubic inches,** cited to NIST Handbook 130 because the lumber handbook's chapter does not define it.
- **Touching parts share faces in an STL.** FreeCAD read the reference bench's 22 parts as 342 pieces from the STL and as 22 bodies from the 3MF. The export says so and points to 3MF.
- **PDF text is set without shaping** so that a character missing from one font falls back to the next, as in the window.
- **From the window a model file holds every part;** the command's `--layer` narrows it.
- **The window's lists are built from the same tables as the PDF and the commands,** so the three cannot say different things.
- **Measuring, linear array, isolate and user-added stock moved to milestone 3A.** Setting the lengths a stock is sold in stayed, because the layout needs it.

## Test numbers that changed

- **`crates/kerf-app/src/tests/gallery.rs`, `the_window_at_its_smallest`:** the view must now be at least 510 points tall, where it was 540. The row of tabs above the view takes 30 points. Nothing else about the smallest window changed.
- **The model check's limits are new, not loosened:** one part in ten thousand on volume and 0.001 mm on a box, because FreeCAD holds meshes in single precision (ADR 0016).
- No expected number in the reference project's test changed after it was first written from the hand arithmetic. Numbers were added: the 4x4's four pieces and 141 3/8 in with the cuts, the tight board and sheet, and hardwood's longest and widest part.
- Expected sentences changed where the reviews changed the words.

## Waiting for a later milestone

### STEP export (the user's call)

The spec lists STEP in this milestone. On 2026-12-25 the user set it to a much lower priority, behind a usable Linux app, so it was not built here. What exists: the `kerf-step` crate from milestone 0 writes the two test solids, and `just spike-step` still opens them in FreeCAD. What a real STEP export needs: every part as a named solid in place, fit clearance at the joints, an entry in the Export menu and the command, and the spec's FreeCAD check. It can be its own short milestone whenever it is wanted.

### Milestone 3A (interface)

Carried from milestone 2: quick action buttons, mirror, groups, the X-ray view, a way to hide the joints' marks, and the rest of that list in `docs/milestone-2-result.md`.

Added by this milestone:

- **User-added stock,** with hardwood under 1 in thick counted as the trade counts it.
- **Measuring, linear array and isolate.**
- **Lengths for the stock that lists none** in the catalogue (4x4 and the like), read from a grading rule book, not from memory.
- **Near misses:** say when a slightly smaller part would save a board or a sheet.
- **A waste allowance for hardwood** that the user sets, if wanted.
- **A tight board or sheet in its own colour** in the window. Today it is a line of words.
- **What `~` means,** said once on a printed list.

### Smaller, for whoever is next in that code

- **`kerf-io`:** a stock's sizes written as nothing are refused without a line number; a long list of layers is cut short in a PDF's title; a table's total can land alone on a page without its heading row.
- **`kerf-app`:** a joint value's live preview reads a rounded draft; there is no turning mark while an export is written, because egui's spinner never lets the test harness settle.
- **Packaging:** third-party licence notices in the package are still to do (milestone 6). The PDF embeds parts of the fonts egui ships, under the OFL and the Ubuntu Font Licence, both of which allow it. `samples/reference-bench.kerf` is in the repository but not in the package.
- Everything under "Smaller" in the earlier result documents that is not struck off above.
