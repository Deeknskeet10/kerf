# 0020. What a joint brings with it: dowels, screws, pegs and the rest

Status: accepted on 2026-12-28, at the start of milestone 4. It settles item C8 of `docs/spec-risks.md` and the line "accessories" of `docs/milestone-2-plan.md`. It adds to ADR 0014.

## Context

The milestone 4 joints need things that are neither of their two parts: a dowel, a biscuit, a screw, a peg, a wedge, a spline, a loose tenon, a tusk. The SPEC lists them inside the result for one part, but a peg passes through both. No list names them, so a project could ask for forty dowels and the shopping list would be silent. And the contract's second check counts every space between the parts as a gap unless the joint meant it: a dowel hole without its dowel is a gap.

`kerf-joints` may not depend on `kerf-catalog`, so a kind cannot look a size up in the stock data.

## Decision

- **An accessory belongs to its joint.** A joint's result lists them (`JointResult::accessories`). Each says what it is in a fixed word ("dowel"), whether it is bought or made, its size, which of the two parts it sits in, the space it fills in that part's frame, the way it is drawn out of that part and how far, and whether it locks the joint.
- **It is not a part.** It has no number, no name, no layer, no species and no place of its own, and nothing about it is saved: it is worked out with the joint each time. It is shown with the part it sits in and hidden with it. A joint that does not fit has none.
- **Bought or made.** A dowel, a biscuit and a screw are bought, and the shopping list counts them under "Hardware". A loose tenon, a spline, a peg, a wedge, a tusk and a key are made in the shop, and the cut list names them under "Also make", with their sizes and how many. They are not laid out on boards and add nothing to the board feet: they come from offcuts. (Changed on 2026-12-28 after the woodworking review of the first group: which of the two it is belongs to the joint's settings where the trade has both. A loose tenon is made by default and can be set to bought, in the trade sizes tenons are sold in, and is then counted under "Hardware".)
- **Its size is typed, not text.** Round and so long; so wide, so thick and so long; so long; or a trade name alone ("#20"). The lists show the lengths in the project's units like any other. A flat piece's length is the way its grain runs, because the lists say so in their note: a spline's length is its size across the joint, not along the slot.
- **Its size is the size it is cut to.** (Added on 2026-12-29 after the woodworking review of the fourth group. Until then every size was the solid's, and the cut list told a maker to cut a peg exactly as long as the post is thick and a wedge the size of the room it fills: neither can be driven.) A piece that is cut larger than the room it fills and trimmed once it is driven home, a peg or a wedge, says so (`Accessory::trimmed`). Its size is then the blank to cut, of the same sort as its solid and no smaller than it in any direction, and its solid is what is left in the joint. The joint says in a note what to do with the extra. A piece that is not trimmed is listed at its solid's size, as before. How much longer is a rule of the kind, with its source: the kinds of milestone 4 all add 1 in, which is Kerf's own figure between what their sources say.
- **Its word says which box to buy.** (Added on 2026-12-28 after the same review.) What a length does not say goes in the fixed word: a screw's is its gauge, thread and head as its maker's chart names them, so two threads are two lines on the list. A kind chooses among its fixed words by what it is told of the wood, which is the species' sort, hardwood, softwood or panel, and not the group its stock is sold under.
- **Standard sizes are rules of the joint.** A biscuit's size, the dowels that are sold, the screw for a thickness of stock: each is written in its kind's module with its source, as a tenon's third is, and the woodworking review checks each against that source. The stock catalogue holds what parts are cut from.
- **How it comes apart.** An accessory that locks (a peg through a tenon, a tusk, a screw) comes out first, in the order the result lists them. Then the parts move by the joint's steps, and every accessory still in rides with the part it sits in. So a dowel stays in one board when the other is pulled off.
- **A thing with no shape of its own.** A screw is listed and counted, and Kerf does not model its thread: it has no solid, and the room cut for it is one of the joint's voids.

### The contract (added to ADR 0014)

- Checks 1 and 4 take every accessory's solid as they take a finished part: none shares space with a part or with another, and each is a sound solid.
- Check 2 counts the accessories as wood: the envelope, less the finished parts and the accessories, is the intended voids.
- Check 5 draws the locking accessories first, each the way and as far as it says, sharing nothing with either part on the way; then runs the steps with the others riding; then draws each of those out of its part. And a lock must be a lock: with a locking accessory left in, the first step runs into it.
- Checks 6, 7 and 8 hold the accessories as they hold the parts: the same solid in the part's frame however the pair is turned, after a save and a load, and the mirror image in a mirrored copy.
- An accessory's size is its solid's: the sizes the lists print are the extents of the solid along its own axes. (Changed on 2026-12-29: this holds for one that is not trimmed. For a trimmed one the size is of the sort the solid's shape gives: a round solid, one prism of 32 corners (ADR 0022), is listed round, any other solid flat. It is no smaller than the solid in any direction, larger in at least one, and no more than 2 in larger in any, which is a guard against a slip and not a rule of joinery. A round is held along its axis and across it; a flat piece's three sizes are held against the solid's three extents each in order of size, smallest to smallest.) (Added on 2026-12-30, with the keyed scarf.) A flat piece that lies on a slant, a key turned to a scarf's slope, is held along its axis and against its own two sides, trimmed or not, and not against its extents square to the part's axes: a stick turned on a slope is still that stick. Its outline must be a rectangle to within the grid's bound, because a leaning outline with sides a and b does not fit in a blank a by b.

## Consequences

- The cut list's lengths to cut do not change: an accessory never grows a part.
- `kerf-render` is handed an accessory's mesh as it is a part's. It is drawn as the part it sits in is, in a colour set off from that part's (darker in a pale part, paler in a dark one), so that it reads as a separate piece where it shows in a face. `kerf-app` and `kerf-cli` ask `Derived::accessories` for them.
- Files for other programs (STL, 3MF, STEP) carry the parts and not the accessories, for now.
- An accessory cannot be given a species or be picked from the stock library. A woodworker who wants walnut pegs in an oak frame makes them so; Kerf does not say.
