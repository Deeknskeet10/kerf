# Kerf milestone 3: shop output

Written 2026-12-27, when the user gave the go-ahead ("go ahead and start on milestone 3"). The SPEC's section 6.3 is the requirement. This file says what is built, in what order, what is left out and why, and how it is checked. The decisions behind it are ADRs 0015 and 0016.

## What the user gets

A project that has been drawn and joined can be taken to the yard and to the saw. Kerf lists every piece to cut at its size to cut, tenons included, with identical parts on one line. It says what to buy: so many boards of each length, so many board feet of each hardwood, so many sheets. It draws which part comes out of which board. A setting holds the width of the saw's blade and whether the layout allows for it. The lists can be saved as CSV for a spreadsheet and as a PDF to print, and the model as STL and 3MF.

## Done when (SPEC 6.3)

1. A hand-calculated reference project matches exactly, including tenon lengths, the kerf with the allowance on and with it off, and a total for each species in a mixed-wood design. The project and the arithmetic are below.
2. No layout exceeds its board or mixes species. Held by a test over the reference and over many made-up projects.
3. CSV opens correctly in a spreadsheet in both unit systems. Checked in a real spreadsheet program (ADR 0016).
4. FreeCAD opens the STEP export with every part named, in place and the right volume. **This one waits for the user**: see "STEP" below.

## STEP

The user put STEP at "a much lower priority" on 2026-12-25, because it was using up their allowance and a usable Linux app comes first (ADR 0004). ADR 0004 lists what resuming it takes: an OpenCASCADE built by the flake with GCC 15, which is about an hour of building on every machine and CI run that has no cache of it, a check of every exported part against the default kernel, and fixes to names. So milestone 3 is built and handed over without it, and the hand-over asks whether to do it next or leave it parked. Nothing built here stands in its way: STL and 3MF take their triangles from the same finished solids.

## The reference project

`samples/reference-bench.kerf`: the sample workbench in mixed woods, with a shelf, hardwood edging round the top, and a vise. It has 22 parts and 20 mortise-and-tenon joints, each with its tenon length set in the file, so that no number below depends on a default worked out by code. `kerf-cli validate --strict` finds no warnings in it.

All sizes are in inches unless marked. The blade is 1/8 wide.

### The parts, and the size to cut

A tenon adds its length to the end it is on (ADR 0002). Nothing else in this project changes a size.

| Parts | Name | Stock | Species | Stored length | Tenons | Length to cut |
| --- | --- | --- | --- | --- | --- | --- |
| 1 to 4 | Leg | 4x4 | Douglas fir | 35 1/4 | none (mortised) | 35 1/4 |
| 5, 6 | Long apron | 2x4 | Douglas fir | 53 | 2 1/2 at each end | 53 + 2 1/2 + 2 1/2 = 58 |
| 9, 10 | Long stretcher | 2x4 | Douglas fir | 53 | 2 1/2 at each end | 58 |
| 7, 8 | Short apron | 2x4 | SPF | 17 | 2 1/2 at each end | 17 + 5 = 22 |
| 11, 12 | Short stretcher | 2x4 | SPF | 17 | 2 1/2 at each end | 22 |
| 13, 14 | Cross rail | 2x4 | SPF | 21 | 1 1/8 at each end | 21 + 2 1/4 = 23 1/4 |
| 22 | Vise block | 2x4 | SPF | 9 1/2 | none | 9 1/2 |
| 15 | Top | 3/4 plywood | Fir plywood | 60, and 24 wide | none | 60 |
| 16 | Shelf | 3/4 plywood | Fir plywood | 53, and 24 wide | none | 53 |
| 17, 18 | Long edging | 4/4 hardwood | Hard maple | 60, and 1 1/2 wide | none | 60 |
| 19, 20 | Short edging | 4/4 hardwood | Hard maple | 25 5/8, and 1 1/2 wide | none | 25 5/8 |
| 21 | Vise jaw | 8/4 hardwood | Walnut | 18, and 5 wide | none | 18 |

A 2x4 is 1 1/2 by 3 1/2 and a 4x4 is 3 1/2 by 3 1/2 (the project's stock, from the catalogue). The plywood is drawn at 18.65 mm, the least its standard allows. 4/4 hardwood is 13/16 thick and 8/4 is 1 3/4.

### The cut list

Ten lines, in the order ADR 0015 gives: by species' name, then stock, then longest first.

| Species | Stock | Quantity | Names | Layer | Thickness | Width | Length to cut | Between shoulders |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Douglas fir | 2x4 | 4 | Long apron 2, Long stretcher 2 | Base | 1 1/2 | 3 1/2 | 58 | 53 |
| Douglas fir | 4x4 | 4 | Leg 4 | Base | 3 1/2 | 3 1/2 | 35 1/4 | |
| Fir plywood | 3/4 plywood | 1 | Top | Top | 18.65 mm | 24 | 60 | |
| Fir plywood | 3/4 plywood | 1 | Shelf | Base | 18.65 mm | 24 | 53 | |
| Hard maple | 4/4 hardwood | 2 | Long edging 2 | Top | 13/16 | 1 1/2 | 60 | |
| Hard maple | 4/4 hardwood | 2 | Short edging 2 | Top | 13/16 | 1 1/2 | 25 5/8 | |
| Spruce-pine-fir (SPF) | 2x4 | 2 | Cross rail 2 | Base | 1 1/2 | 3 1/2 | 23 1/4 | 21 |
| Spruce-pine-fir (SPF) | 2x4 | 4 | Short apron 2, Short stretcher 2 | Base | 1 1/2 | 3 1/2 | 22 | 17 |
| Spruce-pine-fir (SPF) | 2x4 | 1 | Vise block | Base | 1 1/2 | 3 1/2 | 9 1/2 | |
| Walnut | 8/4 hardwood | 1 | Vise jaw | Top | 1 3/4 | 5 | 18 | |

Parts for each species: Douglas fir 8, fir plywood 2, hard maple 4, SPF 7, walnut 1. In all 22.

### The cutting layout

A 2x4 is listed in 96, 120, 144, 168, 192 and 216. The rule is ADR 0015's: for each length, parts longest first onto the first board that holds them, then each board cut down to the shortest length that holds it, and the plan that buys the least length wins. Every part here is shorter than the shortest length, so no part needs a board longer than the length a try starts from.

**Douglas fir 2x4: four parts of 58.**

With the blade allowed for, two parts take 58 + 1/8 + 58 = 116 1/8 and three take 174 1/4.

| Started from | Parts on each board | Boards after cutting down | Length bought |
| --- | --- | --- | --- |
| 96 | 1, 1, 1, 1 | 96, 96, 96, 96 | 384 |
| 120 | 2, 2 | 120, 120 | 240 |
| 144 | 2, 2 (three need 174 1/4) | 120, 120 | 240 |
| 168 | 2, 2 (three need 174 1/4) | 120, 120 | 240 |
| 192 | 3, 1 | 192, 96 | 288 |
| 216 | 3, 1 (four need 232 3/8) | 192, 96 | 288 |

Least is 240, first reached from 120: **two boards of 120**, parts 5 and 6 on the first and 9 and 10 on the second. Left over on each: 120 - 116 1/8 - 1/8 = **3 3/4**.

With the blade left out the same table holds (two take 116, three take 174, which is still more than 168): two boards of 120, and left over on each 120 - 116 = **4**.

**SPF 2x4: 23 1/4, 23 1/4, 22, 22, 22, 22 and 9 1/2**, which come to exactly 144.

With the blade left out:

| Started from | Parts on each board | Boards after cutting down | Length bought |
| --- | --- | --- | --- |
| 96 | 23 1/4, 23 1/4, 22, 22 (90 1/2), then 22, 22, 9 1/2 (53 1/2) | 96, 96 | 192 |
| 120 | five parts (112 1/2), then 22, 9 1/2 (31 1/2) | 120, 96 | 216 |
| 144 | all seven (144) | 144 | 144 |
| 168, 192, 216 | all seven | 144 | 144 |

**One board of 144, with nothing left over.**

With the blade allowed for, seven parts need 144 + 6 x 1/8 = 144 3/4, which a board of 144 does not hold:

| Started from | Parts on each board | Boards after cutting down | Length bought |
| --- | --- | --- | --- |
| 96 | four parts (90 1/2 + 3/8 = 90 7/8), then 22, 22, 9 1/2 (53 1/2 + 1/4 = 53 3/4) | 96, 96 | 192 |
| 120 | five parts (112 1/2 + 1/2 = 113), then 22, 9 1/2 (31 5/8) | 120, 96 | 216 |
| 144 | six parts (134 1/2 + 5/8 = 135 1/8), then 9 1/2 | 144, 96 | 240 |
| 168 | all seven (144 3/4) | 168 | 168 |
| 192, 216 | all seven | 168 | 168 |

**One board of 168.** Left over: 168 - 144 3/4 - 1/8 = **23 1/8**.

**Douglas fir 4x4:** the catalogue lists no lengths for a 4x4, so there is no layout. Four legs of 35 1/4 come to **141 in all**, and the longest part is 35 1/4.

### Sheets

A sheet of 3/4 plywood is 48 by 96. The top is 24 by 60 and the shelf 24 by 53. By the strip rule: the top starts a strip 24 wide. The shelf is as wide, but 60 and 53 are more than 96, so it starts a second strip 24 wide. With the blade left out the two strips take 24 + 24 = 48, and both come from **one sheet**. With the blade allowed for they take 24 + 1/8 + 24 = 48 1/8, which is more than 48: **two sheets**.

### Hardwood

Hardwood is counted on its rough thickness: 1 for 4/4 and 2 for 8/4 (the catalogue's rows, read from FPL-GTR-282 chapter 6, Table 6-4, in this milestone). A board foot is 144 cubic inches (NIST Handbook 130, 2026, section 2.12.1.1).

- **Hard maple, 4/4:** 2 x (1 x 1 1/2 x 60) + 2 x (1 x 1 1/2 x 25 5/8) = 180 + 76 7/8 = 256 7/8 cubic inches. Divided by 144 that is 1.7838..., shown as **1.78 board feet**.
- **Walnut, 8/4:** 2 x 5 x 18 = 180 cubic inches, which is **1.25 board feet** exactly.

In a millimetre project the same volumes are shown in cubic metres. One cubic inch is 25.4 x 25.4 x 25.4 = 16,387.064 cubic millimetres, so the maple is 4,209,427.065 cubic millimetres, **0.0042 cubic metres**, and the walnut 2,949,671.52, **0.0029 cubic metres**.

### The shopping list

| Species | Stock | Blade allowed for | Blade left out |
| --- | --- | --- | --- |
| Douglas fir | 2x4 | 2 of 120 | 2 of 120 |
| Douglas fir | 4x4 | 141 in all, no lengths listed | the same |
| Fir plywood | 3/4 plywood | 2 sheets | 1 sheet |
| Hard maple | 4/4 hardwood | 1.78 board feet | the same |
| Spruce-pine-fir (SPF) | 2x4 | 1 of 168 | 1 of 144 |
| Walnut | 8/4 hardwood | 1.25 board feet | the same |

## In, and where it lives

| What | Crate |
| --- | --- |
| The saw setting and its command; a stock's rough thickness | `kerf-core` |
| The rough thickness of each hardwood size, from the source | `kerf-catalog` |
| Project file format 3 and the step from format 2 | `kerf-io` |
| Cut list, shopping list, cutting layout, strip count for sheets | `kerf-io` |
| CSV, PDF, STL and 3MF | `kerf-io` |
| `cut-list`, `shopping-list`, `layout` and `export` commands | `kerf-cli` |
| The lists in the window, their scope, the saw setting, the lengths a stock is sold in, and saving the files | `kerf-app` |

## Limits of milestone 3

- **The layout is in one dimension.** Sheets are counted by ripping strips (ADR 0015). The drawn sheet layout is milestone 5.
- **Hardwood is bought by volume, net.** No layout on boards of random width, and nothing added for waste.
- **No prices.**
- **Model files are at zero fit clearance** (ADR 0016).

## Moved out of milestone 3

- **STEP export**, to a question at the hand-over, as above.
- **Fit clearance on export**, with it.
- **Stock added by the user, measuring, linear array and isolate.** The last result listed them here for want of a place. None is shop output, and milestone 3A, the interface rework, now exists for them. What milestone 3 does need from that list is in: a stock's lengths can be set in the project.

## Order of work

One writer for each crate at a time, each a subagent on Opus, and the main session holds the plan, the interfaces and the merges.

1. The model's new fields, the catalogue's rough thickness, file format 3 and the samples.
2. The lists and the layout in `kerf-io`, test first against the reference above.
3. Then, side by side: CSV, PDF, STL and 3MF in `kerf-io` with the commands in `kerf-cli`; and the lists in the window in `kerf-app`.
4. Saving the files from the window, once both are in.
5. One review of the code and one of the woodworking, their fixes, and the checks below.

## Checks

- `just check`, `just check-step`, `just deny`, `just flake-check` and `just spike-step`, as at the end of every milestone, with the demo picture still byte for byte the reference.
- The reference project's lists against the tables above, with the allowance on and off, in a test whose expected numbers are these and not the code's.
- No layout exceeds its board or mixes species, over made-up projects.
- The CSV files in a spreadsheet program without a window, in fractional inches, decimal inches and millimetres: every cell's type and value read back.
- The PDF drawn to a picture and looked at, and its text read back.
- The STL and 3MF files opened in FreeCAD: bodies, volumes and bounding boxes.
- Pictures of the window showing each list, looked at.
- A format 2 project file still opens.

## After the reviews (2026-12-28)

The tables above stand: no number in them changed. The reviews added figures beside them, worked the same way, and changed some words (ADR 0015, last section).

- **Douglas fir 4x4:** four pieces, 141 in all. With the blade allowed for, the three cuts between them add 3 × 1/8, so **141 3/8** with the cuts. With it not allowed for, 141.
- **Tight boards, blade not allowed for:** the SPF board of 144 holds seven parts with nothing left. Six cuts between them take 6 × 1/8 = **3/4**, and the board has nothing to spare, so it is marked. Each Douglas fir board of 120 holds two parts with 4 left; one cut takes 1/8, so neither is marked.
- **The sheet, blade not allowed for:** two strips of 24 fill the 48 across. One rip takes **1/8** with nothing to spare, so the sheet is marked, and marked again for using its full width. With the blade allowed for, each of the two sheets holds one strip and neither is marked.
- **Hardwood:** the maple's longest part is 60 and its widest 1 1/2; the walnut's are 18 and 5. The volume reads "in the parts", and where this plan says "net" and "blade left out", the lists now say "in the parts" and "blade not allowed for".
