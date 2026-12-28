# 0006. Where stock sizes come from

Status: accepted on 2026-12-23. Milestone 0 holds the two rows a 2x4 needs. Milestone 1 fills in the rest of the softwood table and adds the other stock groups, each under this record's rules.

## Context

A wrong stock size is the most expensive kind of bug Kerf can have: every part cut from that stock is wrong, the model still looks right, and the mistake is found at the lumber yard. Sizes typed from memory are how such bugs get in. The SPEC names the source for softwood: Table 3 of the American Softwood Lumber Standard, PS 20-25.

Reading that standard turned up five things the SPEC does not say:

- **The inch values are the units of record.** The millimetre values in the table are rounded to 0.1 mm for comparison only. 7 1/4 in is 184.15 mm and the table prints 184.2. A size taken from the metric column would be off the 1/64 in grid.
- **The sizes are minimums** for dressed lumber at the time of manufacture, not measurements of a board. "Dry" means at most 19 percent moisture content, and applies only below nominal 5 in thick.
- **Timbers are given as a rule**, not a list: so much off the nominal size. "Read the table; do not apply a formula" cannot be followed to the letter for them.
- **The standard lists no stocked lengths.** It says only that lengths come in multiples of one or two feet. Lengths need a second source.
- **It gives no radius for eased edges**, so Kerf draws square corners until a source is found.

## Decision

- **Every size is one row in a data file, copied from the printed table, with a citation**: which source, which table, which page, which row. The row holds the printed value in the unit of record, written in the data files' length syntax (the table's `1-1/2` is stored as `1 1/2 in`). The length in nanometres is worked out from that text by the same parser the rest of Kerf uses. It is not typed a second time.
- **Where the table also prints the size in the other unit, that number is typed in as well**, and a test requires the two to agree within the table's own rounding (0.05 mm). The inch value and the millimetre value are typed separately, so a slip in either one is caught.
- **A stock entry holds no numbers.** A 2x4 names its thickness row and its width row by key.
- **Every source is recorded once** with its designation, title, publisher, edition, date, address, the day it was retrieved, the checksum of the file that was read, and its page count. A later edition is then noticed, not silently mixed in.
- **A schema test runs over every data file** and fails on: a size with no citation; a citation that names no source, or a page the source does not have; a source with a field missing; a stock entry whose row does not exist; a duplicate key; an inch size that is not on the 1/64 in grid; a bare number where a row key belongs.
- **Each row says what it measures** (for softwood: minimum dressed size, dry). Milestone 1 decides how the app words this for the user.
- **Timber sizes are derived by the standard's own rule**, and the rule is the row that is cited.
- **Sources are federal publications where one exists.** Measurements are stored in Kerf's own layout with a citation. No table, footnote or passage is pasted from a copyrighted document, and no source document is redistributed with Kerf.
- **The built-in data files are compiled into the program**, so the app and the CLI need no data folder at run time. Stock added by the user is milestone 1 work and lives in the user's config folder, as the SPEC says.

## Consequences

- Adding a stock size means reading the source and filling in a row. It cannot be done from memory, because the test asks for the page and the row.
- The catalogue file is longer than a plain list of sizes.
- The millimetre figures Kerf shows for softwood will differ from the standard's rounded ones in the last digit: 184.15, not 184.2. This is correct and needs a line in the user guide.
- Compiled-in data means a correction to a size needs a new release. That is acceptable for sizes that change once a decade.

## Open for milestone 1

- Sources for stocked lengths, hardwood thicknesses, sheet goods, dowels and species. Candidates were found and checked during planning but nothing has been transcribed.
- How the app says "minimum dressed size", and whether a part can carry a measured size that overrides the catalogue (the user's sizing decision in the milestone 0 plan, section 0).

## 2026-12-26: milestone 1, the catalogue filled in

Everything above stays in force. This section records what reading the next three sources turned up, and how the data files grew to hold it. The files are now schema 2, and `crates/kerf-catalog/data/softwood.toml` describes every field at its top.

### What the sources say that the first one did not

- **Not every source counts in inches.** PS 1-22, the plywood standard, says its SI values are the standard and its inch values are for information. Its thicknesses are printed in millimetres to two places with inches to three beside them.
- **A plywood thickness is a range, not a size.** A sheet is sold by a "performance category" such as 3/4, which is a name. Table 10 gives each category a least and a most, once for sanded panels and once for unsanded ones. No single figure is "the" thickness.
- **The plywood standard sets no sheet size.** It says only that its grade rules are written for a 1220 mm by 2440 mm (48 in by 96 in) panel and apply in proportion to others. Those millimetres are a rounded conversion: 48 in is 1219.2 mm, and section 1.4 says conversions are approximate where exactness is not at issue.
- **The hardwood trade's rule book is a paid document.** The Forest Products Laboratory's Wood Handbook (FPL-GTR-282, chapter 6) is free and has a table of standard thicknesses, rough and surfaced on two sides. It prints whole millimetres with inches in brackets, and says the hardwood grading rules are written in inches only.
- **The handbook also gives lengths**: the standard lengths of hardwood lumber, and the lengths retail yards often hold of dimension lumber that is nominal 2 thick and nominal 2, 4, 6, 8, 10 or 12 wide. It gives none for boards, thicker dimension lumber or timbers.
- **PS 20-25 gives redwood and the cedars green widths of their own** (section 6.2.5, Table 5). For nominal 6 that is 5 9/16 in, where the timber rule gives 5 1/2 in.

### Decisions

- **A row says which of its two printed values counts**: `record = "inch"` or `record = "mm"`. Kerf uses that one and the other only checks it. This replaces "the inch value counts", which was true of PS 20-25 alone.
- **The two printed values must agree to within half of the last place the checking value is printed to.** For PS 20-25 that is still 0.05 mm. For a millimetre value checked by inches printed to three places it is 0.0005 in. Where a source rounded further than its digits show, the row says so (`check_rounded_to = "10 mm"`), so that the allowance is written down and not guessed.
- **A row that prints a least and a most holds both**, and Kerf uses the least. For plywood that is the least thickness of a sanded panel. It lies inside the unsanded range of the same category as well, and it is the figure the standard's appendix D suggests a mill prints on a sanded panel. The wording a user sees says the row allows more, and how much.
- **A sheet is 48 in by 96 in**, the inch figures, although the plywood standard counts in millimetres. 1220 mm is 0.8 mm more than 48 in, and a sheet assumed wider than it is would let a part be laid out that cannot be cut from it. This is the one place a row goes against its source's rule about units, and the file says so.
- **A row that gives a rule holds the parts of the sum as printed**: the nominal size, what comes off in both units, and the first and last nominal size the printed row covers. The loader does the subtraction, refuses a nominal size the row does not cover, and a test does the sum again by hand. Only the 6x6 is worked out this way. From nominal 7 up the dry and green columns differ and timbers are often sold green, so none is listed until it is decided which to show. Because of Table 5 the 6x6 is not listed in cedar or redwood.
- **Lengths printed as a range and a step are one `[[lengths]]` entry** with its own citation. The feet are used and the metres check them, by the same agreement rule.
- **A stock entry still holds no numbers.** It names its rows, and now also its range of lengths. A width the stock does not settle is written `{ free = true }`, with the row of the most it can be where a sheet limits it.
- **Where a new part starts is not a stock size.** The length and the free width a new part is given are in a `[new_part]` table at the top of each file, with a comment that they come from no source. They are 24 in long, 24 in wide for a sheet and 6 in wide for hardwood.
- **Each data file records the sources it cites.** The built-in files are read as one catalogue. A source recorded in two files is one source if the two records are the same letter for letter, and a fault if they differ.
- **The stock and species types are `kerf-core`'s** (ADR 0008). The loader fills them in, keeps the cited rows beside each stock, and writes the stock's `source` line from those rows: the source, table and page, and what the size measures. `kerf-core`'s own rules are run on every catalogue as it is loaded.
- **Species have no source because they hold no measurement.** A species is a key, a name, a kind and the colour Kerf draws it in, which is a design choice. If a species ever carries density or movement, each figure needs a source as a stock size does.
- **The schema version went from 1 to 2**, and a file of any other version is refused for its version. There is no migration: the only schema 1 file was the built-in one, which was rewritten. User stock files, when they exist, will need one from then on.

### Sources read

| Cited as | Document | Fetched from | Day | SHA-256 | Pages |
| --- | --- | --- | --- | --- | --- |
| PS 20-25 | American Softwood Lumber Standard, NIST, January 2025 | `https://www.nist.gov/document/ps-20-25-final` | 2026-12-23 | `8868066272130bf7a6621b7fda6f9539bf2e26e57975f2c6c00489b6613f51ca` | 44 |
| PS 1-22 | Structural Plywood, NIST, October 2023 | `https://www.nist.gov/document/ps-1-22-final-clean-10-02-2023` | 2026-12-26 | `9081197f83a768203338c568b7a2a06745ba503dc996f0fab9a728131fbe1555` | 71 |
| FPL-GTR-282 chapter 6 | Wood Handbook, chapter 6, Forest Products Laboratory, March 2021 | `https://research.fs.usda.gov/download/treesearch/62245.pdf` | 2026-12-26 | `494758ab3004ed565a5b85f9ed5c443388ebbd4892b77e2af78b7703579a5ff0` | 28 |

The handbook chapter was fetched from the Forest Service's research portal. The Forest Products Laboratory's own site refused the automated request. PS 2-25, the standard for OSB and other structural panels, was read as well and is not cited: nothing is taken from it.

### Not shipped, and why

- **OSB.** PS 2-25 names no panel size and gives one range of thickness per category, with a label that may sit above the least. Which figure to show needs a decision.
- **Hardwood plywood, MDF, hardboard, dowels and metric stock.** No free source that names the sizes was read.
- **Timbers of nominal 7 and over**, for the reason above.
- **Rough hardwood, and the surfaced thicknesses under 13/16 in.** Nothing is built at the rough thickness. One thin row of the handbook's table prints 9 mm beside 7/16 in, which do not agree, so that row cannot be used.
- **Other softwood sizes in Table 3**: board thicknesses other than nominal 1, the nominal 5, 7, 9, 11, 14 and 16 widths, and nominal 3 thick dimension lumber. They are in the table and can be added row by row when wanted.
- **Lengths for boards, the 2x3, the 4x4, the 4x6 and the 6x6.** No source that was read gives them.
- **A radius for eased edges.** Still no source.

## 2026-12-26: a sheet's thickness is a range

This replaces the decision above that "a row that prints a least and a most holds both, and Kerf uses the least", and its last sentence about the wording.

- **A stock that names a row with a least and a most comes anywhere from the one to the other** (`Dimension::Range`, ADR 0008). For plywood both ends are the columns for sanded grades of PS 1-22 Table 10, as before. No size was added or changed in a data file: the same two printed figures are read, and the most is now part of the stock and not only of its wording. A part is drawn at the least until the sheet is measured, for the reasons the first decision gave for that figure.
- **What a stock says of itself is a citation in a woodworker's words, with no figure of the range in it.** The line is the same in every project, and the app shows the two ends in the project's units. A sheet's row reads "the thinnest and the thickest a sanded panel may be, so measure your sheet". "The row allows up to 19.45 mm" was a phrase about the data file.
- **A sheet's width and length are said as one size**, "a 4 ft by 8 ft sheet", where both rows were read at one place. The feet are worked out from the two rows (48 in and 96 in), and a side that is not a whole number of feet is said as its length writes itself. The data files' words for the kind of size ("panel size the grades are written for") stay as they are in the files.

## 2026-12-26: a timber is not called dry

The 6x6 was labelled "minimum dressed size, dry". The number was right and the word was wrong. PS 20-25 defines dry lumber only for less than nominal 5 in thick (section 2.7), and its note there says that lumber of nominal 5 in or greater thickness, timbers, "is often manufactured and sold without drying". Table 3 takes the same 1/2 in off nominal 5 and 6 in its dry and its green columns, which is why the 6x6 could be listed at all.

- **The two timber rows have a kind of size of their own**: "minimum dressed size, the same green or dry". Their citation now names both columns of the row.
- **A timber's line ends with "Timbers are often sold green."** "Often" is the standard's word. The review that found this asked for "usually", which the standard does not say.
- No size changed: the 6x6 is still nominal 6 in less 1/2 in each way.

## 2026-12-27: the rough thickness of hardwood

Milestone 3 counts hardwood in board feet, and a board foot of hardwood is counted on the thickness the board had as sawn, before it was surfaced: 4/4 is counted 1 in thick, though a part cut from it is 13/16 in. The model gained a rough thickness on a stock for this (`kerf-core`'s `Stock::rough_thickness`), and the catalogue now fills it in for hardwood from the same table its surfaced thickness comes from.

- **The source was read again.** The handbook chapter was fetched once more from the address recorded in `hardwood.toml`, and its SHA-256 was the one recorded (`494758ab…a5ff0`), so it is the same file and its record is unchanged. Table 6-4 on page 6 prints each rough thickness in whole millimetres with inches in brackets beside the surfaced one.
- **Seven rows were added, one for each quarter size Kerf already lists**: 4/4, 5/4, 6/4, 8/4, 10/4, 12/4 and 16/4, printed 25 (1), 32 (1-1/4), 38 (1-1/2), 51 (2), 63 (2-1/2), 76 (3) and 102 (4). They are cited by the same row names as the surfaced rows, without the word "surfaced". The inches count, as for the surfaced rows, and the millimetres check them within half a millimetre. The 10/4 row is the closest: 2 1/2 in is 63.5 mm, printed 63, exactly half a millimetre apart, which the rule allows.
- **A row of this kind measures "standard thickness, rough"**, a new word in the list a row's `measures` takes.
- **A stock names its rough row with `rough_thickness`**, a key like `thickness`. The row must exist, measure a thickness, say it is a rough thickness, and give one size rather than a least and a most. Only the hardwood stocks name one. A part is still drawn at `thickness`. `kerf-core`'s rule that a stock is not thinner rough than it is surfaced is run on the whole catalogue, as all its rules are.
- **The line a hardwood stock says of itself names the rough thickness too.** Both thicknesses are read at one table and page, so they are said in one sentence: "FPL-GTR-282 chapter 6, Table 6-4, page 6: standard thickness, surfaced two sides, and the rough thickness it is sold and counted by." A rough row read at another place would be a sentence of its own.
- **The schema went from 2 to 3.** This record's reason for reading the version first is that a file with a field an older Kerf does not know should be refused for its version, and `rough_thickness` is such a field. No migration is needed: the four built-in files were the only files of schema 2, and they were rewritten. A user stock file, when there is one, will need one.
- **The rows under 13/16 in surfaced, and the rough rows from 4 1/2 in up, are still not listed.** The first still have the row that does not agree with itself (9 mm beside 7/16 in surfaced). The second have no surfaced size in the table.

The chapter does not define the board foot. It names it only as an abbreviation (BD FT, page 23; FBM and MBM, page 24) and, among the points to consider when ordering (page 17), says that board measure depends on the thickness and width nomenclature used, nominal or actual. The rule Kerf counts by needs another source.
