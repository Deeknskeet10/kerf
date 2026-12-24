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
