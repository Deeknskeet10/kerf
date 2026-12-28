# 0016. Files Kerf writes for other programs: CSV, PDF, STL and 3MF

Status: accepted on 2026-12-27, at the start of milestone 3. STEP has its own record, ADR 0004, and stays parked.

## Context

The SPEC's milestone 3 asks for the cut list and the shopping list as CSV and as a printable PDF, and for the model as STEP, STL and 3MF. Its test for CSV is that it "opens correctly in a spreadsheet in both unit systems". Each of these files is read by a program Kerf does not control, and each has a way of going wrong without an error: a spreadsheet reads `3/4` as the fourth of March, a part's name that starts with `=` is run as a formula, a PDF's standard fonts have no glyph for a name typed in Greek, and an STL has no units at all.

## Decision

### All of them

- **`kerf-io` makes the bytes. The app and the command line only choose where they go.** A file is written beside its target and moved into place (ADR 0010), and is never written over a `.kerf` file.
- **The same project gives the same bytes.** No file holds the time it was written, the user's name or the machine's. Tests compare bytes.
- **The lists in a file are the lists on the screen** (ADR 0015): one piece of code works them out, and the CSV, the PDF, the app and the command line each show them.

### CSV

- **RFC 4180 with CRLF line ends, in UTF-8 with a byte order mark.** The mark is what makes Excel read the file as UTF-8; LibreOffice reads it either way.
- **A length is a bare number with a point, with its unit in the column's heading,** in millimetres and in decimal inches: `Length (mm)`, `1409.7`. A spreadsheet reads it as a number and can add a column up.
- **In fractional inches a length is written as Kerf shows it, with the inch mark: `55 1/2"`.** No spreadsheet reads that as a date or a number, so what the woodworker reads is what was written. `3/4` alone would be read as a date, and `55 1/2` as a number in one program and as text in another. Each such column is followed at the end of the row by the same size in decimal inches, for sums.
- **A length that the units cannot show exactly is written the way the app shows it,** with its `~` in the fractional column, and to the same number of places in the others.
- **A cell that starts with `=`, `+`, `-`, `@`, a tab or a carriage return gets an apostrophe in front,** so that no spreadsheet runs a part's name as a formula. A project file may come from someone else.
- **Quantities are whole numbers. A volume is a number with a point,** with its unit in the heading.
- **The check is a spreadsheet, not a parser.** At the end of the milestone the files are opened in a spreadsheet program without a window, saved in its own format, and each cell's type and value read back. The check is a script in the repository, run by hand like `just spike-step`.

### PDF

- **One file holds the cut list, the shopping list and the cutting layout, in that order,** each starting on a new page, with the project's name and the page number on every page. The layout is drawn: each board as a bar to scale along its length, its parts marked off, what is left over shaded.
- **The paper is Letter in an inch project and A4 in a millimetre one,** upright. It follows the units, as everything else shown does.
- **The text is set in the font the app's own window uses,** embedded in the file, so a name that shows on the screen prints. A character the font lacks prints as the font's own mark for a missing character. It never drops a line or stops the export.
- **The library is `krilla`,** which embeds and subsets fonts and can leave the time out. It is pure Rust, so it builds on all three systems and in the Nix sandbox. Only `kerf-io` names it.
- **The check is a picture.** The PDF is drawn to an image and looked at, and its text is read back out and compared with the list.

### STL and 3MF

- **The triangles are the finished parts as the view draws them:** `kerf-geom`'s mesh of each finished solid, placed where the part stands, in millimetres. `kerf-io` is handed the meshes. It names no kernel.
- **3MF holds each part as an object with the part's name.** STL cannot name a part or state a unit, so an STL file holds the whole model as one body of separate shells, and what writes it says that its numbers are millimetres.
- **STL is the binary form.** 3MF is a zip archive of the core specification's XML and nothing more, written with fixed times so that the bytes repeat.
- **Fit clearance is not applied.** ADR 0013 said it would be, on export for a machine. That waits with STEP: it needs each kind of joint to say which of its faces mate, and nobody cutting by hand needs it. The files hold the model as designed, at zero clearance, and what writes them says so.
- **Meshing every part is heavy geometry.** The command line does it in line. The app does it off the UI thread, or uses the meshes its view already holds.
- **The check is FreeCAD:** each file is opened without a window, and the count of bodies, each one's volume and its bounding box are compared with what `kerf-geom` measures.

## Consequences

- `kerf-io` now depends on `kerf-joints` and `kerf-geom`, which `AGENTS.md` already allows, and on a PDF library, a zip library and the font files the app uses.
- A CSV in fractional inches has three more columns than one in millimetres. That is the price of a file that reads the same in every spreadsheet.
- A reader in a country that writes a comma for the decimal point may still see numbers as text, as with any CSV. The user guide says to import with the point.
- An STL of a whole project is of little use to a printer, which wants one part at a time. One file for each part can be added when someone asks for it.

## Settled while building it (2026-12-28)

- **Parts that touch share faces in a model file, and an STL reader may join them.** At zero fit clearance a tenon's cheeks lie exactly on its mortise's walls. STL holds bare triangles, and a reader that joins corners by where they are, as FreeCAD's does, sees an edge shared by four facets there: it read the reference bench's 22 parts as 342 pieces. Each part's own shell in the file is closed and sound, which the check shows by cutting the file back into its parts. 3MF keeps each part's corners apart, and FreeCAD reads its 22 objects as 22 closed bodies. So 3MF is the file for another program, and what writes an STL says that touching parts may be read as one body.
- **PDF text is set glyph by glyph, with no shaping,** which is how the app's window sets it. The library's shaping call takes one font and cannot fall back to another, and falling back is the firmer rule. A script that needs shaping prints as it shows on the screen.
- **The PDF's fonts go one step past the window's.** After the window's own font come the emoji fonts of the same crate, in egui's order, so a name can print a character the window shows as missing. It is never the other way round.
- **A table row taller than a page is split,** the one exception to rows staying whole. Only a line with very many names can be that tall.
- **A number in a 3MF file is Rust's shortest form that reads back as the same number,** which never has an exponent. The core specification (1.4.0, `ST_Number`) allows that form.
- **The model check compares within stated limits:** one part in ten thousand on volume and 0.001 mm on a box. FreeCAD holds a mesh in single precision, and a thin part far from the middle of the project differed by up to 2.6 parts in a hundred thousand.
- **The spreadsheet is Gnumeric** (`nix/check-lists.sh`), an 18.9 MiB download against LibreOffice's several hundred. The check was shown to catch a planted formula, a planted `3/4` read as a date, and a length written with its unit in a number column.
- **`kerf-io` holds floats in two places, and neither is a length it worked out:** a page's coordinates in points, and the corners `kerf-geom` hands it for a model file, from which an STL triangle's normal is taken.
- **From the window a model file holds every part of the project,** whatever the lists' cover says: a model with parts missing is easy to mistake for the whole. The command's `--layer` narrows it, because there it is asked for by name. Both get their parts from one function in `kerf-io`, so they cannot differ in which parts, in what order, or in what is refused.
