# 0015. The cut list, the shopping list and the cutting layout

Status: accepted on 2026-12-27, at the start of milestone 3.

## Context

The SPEC's milestone 3 asks for a cut list, a shopping list and a one-dimensional cutting layout, and its test is a reference project whose lists match a hand calculation exactly. ADR 0013 already gives every part its blank, the piece of wood to cut it from. What was open: which parts share a line, how each kind of stock is counted, what the saw's kerf does, how boards are chosen, and how sheets can be counted before the sheet layout of milestone 5 exists.

A rule that cannot be followed by hand cannot be checked by hand. So every rule below is one a woodworker could carry out with a pencil.

## Decision

### Where the lists come from

- **`kerf-io` owns the lists** (`AGENTS.md`). They are worked out from the document and from what `kerf_joints::derive` gives, in whole nanometres, with no kernel and no float, and they are never saved.
- **A list covers the whole project, chosen layers, or chosen parts.** Nothing else about a layer matters: a part in a hidden layer is still wood to buy.
- **The lists hold lengths, not text.** Text is made at the edge, through `kerf_core::units`, so the app, the command line and the files say a length the same way.

### The cut list

- **A part's line gives the size to cut: its blank.** The length includes its tenons. Where a size to cut differs from the stored size, the line gives both, so the shoulder-to-shoulder length is there to mark out from.
- **Parts that are the same piece of wood share a line.** Two parts are the same when their species, their stock, their three sizes to cut, their three stored sizes, their size notes and their flag (below) are equal. Names and layers are not part of it: the line lists each name with its count, and the layers.
- **A part whose joint does not fit is flagged.** Its size to cut is missing whatever that joint would add (ADR 0013). The flag keeps it off the line of a sound part of the same size, and every list that counts it says so: the cut list on its line, the shopping list on the line of its species and stock, the layout by name.
- **Order:** by the species' name, then by the stock's name with numbers compared by value (2x4 before 2x10), then longest first, then widest, then thickest, then by the lowest part number on the line.
- **Each species has a total:** the number of parts.

### How each kind of stock is bought

- **Boards, dimension lumber, timbers and other stock: by the piece.** The pieces come from the cutting layout: so many of each length. A stock that lists no lengths cannot be laid out, so the list gives the total length of its parts and the longest of them, and says that no lengths are listed.
- **Hardwood: by volume.** Hardwood comes in random widths and lengths, so there is no board to lay parts out on. The volume is counted on the stock's rough thickness, the width to cut and the length to cut. A board foot is 144 cubic inches: "the volume of a board 1 ft long, 1 ft wide, and 1 in thick or its equivalent (144 in3 of wood)" (NIST Handbook 130, 2026 edition, part IV.B, section 2.12.1.1, page 123; the handbook chapter the catalogue cites does not define it). In a millimetre project the volume is shown in cubic metres. It is net: nothing is added for waste, for defects or for boards wider than the parts. The list says so, because a yard sells more than that. A stock with no rough thickness is counted on the thickness to cut, and the list says that too.
- **Sheets: by the sheet,** counted by the strip rule below.
- **Each species has its totals,** one for each way it is bought.

### The saw's kerf

- **The project has a saw: the width of its blade, 1/8 in in a new project, and a switch** (`kerf_core::Saw`, added by the user on 2026-12-24). On, a layout leaves one blade width for every cut. Off, it leaves none, for a woodworker who cuts on the waste side of the line and allows for the blade at the saw.
- **The setting never changes a part's size.** It changes how many parts fit on a board or a sheet, and so what the shopping list says to buy.
- **A board of length L holds n parts when their lengths and n - 1 blade widths come to L or less.** One cut separates two neighbours. The last part may end at the end of the board.
- **What is left over** is L less the parts and the cuts between them, less one more blade width for the cut that frees the last part, and never less than nothing.
- **The ends of a board are taken as square and sound.** A woodworker who trims the ends first buys with that in mind. The layout says this where it is shown.

### Choosing boards

For one species and one stock, with the lengths the stock lists:

1. A part longer than the longest listed length cannot be laid out. It is listed apart, and the rest go on.
2. For each listed length, in turn, shortest first: take the parts longest first, the lower part number first among equals. Put each on the first board, in the order the boards were started, that still holds it. If none does, start a new board of that length, or, for a part longer than that length, of the shortest listed length that holds the part.
3. Then cut each board down to the shortest listed length that still holds what is on it.
4. Keep the plan that buys the least length in all. Among equals keep the one with fewer boards, and then the one that started from the shorter length.

This is first-fit-decreasing, tried once for each length. It is not always the least wood that could be bought, and it can be done and checked by hand. It never buys more than a board for each part would: the try from the shortest length gives every part a board no longer than the shortest that holds it, or room on a board already bought. (Step 2 first tried only the lengths that hold the longest part. Building it showed that rule buying 40 for parts of 20, 9 and 1 1/2 from lengths of 2, 10 and 20, where a board for each part is 32.) A layout never holds two species or two kinds of stock, because each is laid out on its own.

**The lengths are the project's own.** A project keeps a copy of each stock it uses, lengths included. The user changes that copy to the lengths their yard sells (`Command::ReplaceStock`), and a stock that lists none gets some the same way. The catalogue's lengths are only where a project starts.

### Counting sheets by strips

The drawn sheet layout is milestone 5. Until then a sheet is broken down the way a woodworker with a circular saw does it, which needs only the board rule twice:

1. A part's length runs along the sheet's length, as its grain does. No part is turned. A part wider or longer than the sheet cannot be laid out and is listed apart. A sheet is as wide as the most its stock gives and as long as the longest length it lists; a sheet stock that gives no most width or lists no length cannot be counted in sheets and is treated as stock that lists no lengths.
2. **Rip strips.** Take the parts widest first, then longest first, then the lower part number. A strip is as wide as its first part and as long as the sheet. A part goes on the first strip that is at least as wide as it and still holds it along its length, by the board rule. If none does, it starts a new strip.
3. **Fill sheets.** Take the strips in the order they were started, which is widest first. A strip goes on the first sheet that still holds it across its width, by the board rule again: strip widths and the cuts between them come to the sheet's width or less.

The number of sheets is what the shopping list says to buy. Two parts 24 in wide take one sheet 48 in wide with the kerf left out, and two with it allowed for, which is the truth at the saw. The rule can ask for more sheets than a clever layout would, and the list says how it counted.

## Consequences

- Changing a joint's tenon length can change which boards the shopping list names, so the lists are worked out again after any change. They are quick enough: no kernel is involved.
- The reference project and its hand arithmetic are in `docs/milestone-3-plan.md` and in the test that holds the lists to them.
- Not done here, and not ruled out: prices, a share added for waste, trimming the ends of a board, using offcuts from an earlier project, turning a part on a sheet that has no grain, and laying hardwood parts out on boards of a measured width.

## Amended after the woodworking review (2026-12-28)

The review checked every number of the reference project by hand and found them right. It read the lists as someone who takes them to a yard and a saw, and these rules follow from it. No number above changes.

- **A layout with the blade not allowed for says which boards are tight.** The user's switch stays as it is: off, the layout leaves nothing for a cut. A cut between two parts still takes the blade's width from the board, whichever side of the line it is made on. So where the switch is off and the blade has a width, a board whose left-over wood is less than its cuts between parts (one fewer than its parts, each one blade wide) is marked: how much the cuts take, and how much the board has to spare. A sheet is marked the same way, across it for the rips between strips and along each strip for its crosscuts. The shopping list says on a line that it holds tight boards or sheets. Nothing is bought differently.
- **A sheet that is used to its full width or length is marked too,** whatever the switch says. A panel may be up to 1/16 in under its stated width and length, and 1/8 in where it is marked as sized for spacing (PS 1-22, section 5.10.1). The layout still works on the stated size, as the stock lists it; the mark says to measure the sheet.
- **Hardwood's volume is called what it is: the volume in the parts.** A yard tallies whole boards, so nobody can buy the figure as it stands, and "net" already means something else in the trade (a tally after drying). The line says the parts' volume, that boards are sold whole and more must be bought for ripping, jointing, end trim and defects, and the longest and the widest part, since hardwood is chosen board by board. Kerf adds no allowance of its own: the sources the review read give anything from a third to a half, which is a judgement for the woodworker. A volume too small to show says "under" the smallest figure shown, never nothing.
- **Stock with no lengths listed gives its pieces as well as its total:** how many, the total of their lengths, and, where the blade is allowed for, the total with the cuts between them. For the reference project's legs: 4 pieces, 141 in, and 141 + 3 × 1/8 = 141 3/8 in with the cuts.
- **A species' total by the piece is a count of boards,** as the spec asks. The boards' lengths are not added up across stocks, because a foot of 2x4 and a foot of 2x6 are not one total. Stock bought by total length is named with its length.
- **A part whose joint does not fit stays flagged on both of that joint's parts** (ADR 0013). A joint that does not fit cannot always say which of its parts it would have lengthened, so Kerf does not guess. The words now say what to do: the size leaves out anything that joint would add, and the part should not be cut until the joint fits. The length to cut carries a mark of its own wherever it is shown as text.
- **No end trim is allowed for,** and the layout says that in those words and what to do about a bad end, instead of calling every end square and sound.
- **The cut list says once that its sizes are finished sizes** where it holds hardwood, which is milled from rough boards cut long and wide first.

Left for later, with the review's reasons kept in `docs/milestone-3-result.md`: saying when a slightly smaller part would save a board or a sheet; a longest board the user can carry (the lengths a stock is sold in can already be edited, which does this by hand); counting hardwood thinner than 1 in as 1 in, which comes with user-added stock; a waste allowance the user sets; millimetres shown to fewer places.
