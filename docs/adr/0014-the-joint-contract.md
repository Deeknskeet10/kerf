# 0014. The joint contract

Status: accepted on 2026-12-27, at the start of milestone 2. It settles items C6 and C7 of `docs/spec-risks.md`.

## Context

The SPEC asks that every joint pass one shared suite of seven checks. As written, four of them cannot be computed: "unintended gaps" needs each joint to say which gaps it intends, "do not overlap" and "matches a formula" need a tolerance and a definition of what was removed, "separate without colliding" needs a distance, and the save-and-load check cannot run inside `kerf-joints`, which may not depend on `kerf-io`.

## Decision

The suite lives in `kerf-joints` and runs over every kind in the registry. Each kind supplies its own cases: for each way of meeting it accepts, a range of made-up stock sizes from thin boards to heavy timbers, with its defaults and with settings at the ends of their ranges. A kind added to the registry is in the suite without another line.

### Words

- **Stock box**: a part as stored. **Blank**: the stock box grown at each face (ADR 0013). **Finished part**: what `derive` gives.
- **Envelope** of a joint: the union of its parts' stock boxes and everything the joint keeps.
- **Intended void**: a space the joint leaves empty on purpose, such as the bottom of a mortise cut deeper than its tenon. A joint declares each one as a solid.
- Volumes are measured on meshes from the default kernel, in cubic millimetres, with the parts standing where the case puts them.
- **Nothing** means at most 1e-6 mm3, a cube a hundredth of a millimetre on a side. **Equal** means within one part in 1e9 of the larger volume, or within nothing.

### The seven checks

1. **No overlap.** The volume shared by the two finished parts is nothing.
2. **No gap that was not meant.** The envelope's volume, less the volume of the finished parts together, is equal to the volume of the intended voids, and no intended void shares volume with a finished part.
3. **Removed volume.** For each part, the blank's volume less the finished part's is equal to a figure worked by hand. Each kind has at least one case with the arithmetic written out in the test. Where every solid is a box, the figure is also checked exactly, in whole cubic nanometres. And nothing of the finished part lies outside its blank: without this, wood kept beyond the growth a joint asked for would pass as wood that was not removed. (Added when a planted fault, a tenon longer than its growth, got past the check as first written.)
4. **Sound solids.** Each finished part's mesh is closed, consistently oriented and of positive volume by `kerf-geom`'s `check_mesh`, and is in one piece as that function counts.
5. **Comes apart.** A joint gives an ordered list of steps; each says which part moves, in which direction, and how far before it is free. With the earlier steps done, the moving part shares nothing with the other at eight evenly spaced places along its travel and at 10 mm past it. Having travelled that far it is held by nothing: across each of the two other axes there is a direction in which it can move 1 mm and still share nothing. A joint with nothing holding it, such as a butt, has one step of no travel. (The sentence on being held by nothing was added during milestone 2: without it a dado could declare no travel at all and pass.) (Added on 2026-12-29, in milestone 4.) A move may come in legs: a step that a later step of the same part follows is a leg of one move, a lift and then a pull. A leg is looked at along its travel and not past it, the part stops where the leg ends, and only after the last leg must it be held by nothing. And the places looked at along a travel are these: eight even steps, 1/64 in inside each end where the travel is more than 1/16 in, and 10 mm past the end. The two near the ends were added after a wedged half dovetail whose first leg was 1/64 in short passed: its clash lasted for the last sixty-fourth of the next leg, between two of the eight. What is still not seen: a clash that begins and ends between two of the places looked at; and a leg that is not needed, since a leg is never asked to leave the part still held at its end. A check of the whole sweep would need the kernel to build a swept solid, which nothing else in Kerf asks of it.
6. **Moved and turned.** With both parts moved together by several whole-nanometre steps, and turned together through all 24 square ways of facing, every solid in every part's own frame is the same solid, exactly.
7. **Saved and loaded.** A document holding the case, written by `kerf-io`, read back and worked out again, gives results equal to the first. This check lives in `kerf-io`'s tests and runs over the same registry and the same cases.
8. **Mirrored.** (Added on 2026-12-28 by ADR 0017.) For every case, in a mirror square to each world axis that passes through neither part, the mirrored copies of the two parts with the joint `kerf_joints::mirrored` gives between them, worked out, are the mirror image of the originals: each finished part's solid and the image of the original's differ by nothing either way, the joint fits or not with the same findings, and each part is cut from the same blank grown past the images of the same faces. Every case that stands at a corner is run a second time stored as a butt, so that a stand with two ends level is covered.

A joint that does not fit is tested too: each kind has cases it must refuse, and for each the reason is compared with the words expected.

### Accessories, named entries and rounds

(Added on 2026-12-28 by ADRs 0020, 0021 and 0022, which have the reasons.)

- **Accessories.** Checks 1 and 4 take every accessory's solid as they take a finished part. Check 2 counts the accessories as wood: the envelope takes their solids in, and the envelope less the finished parts and the accessories is the intended voids. Check 5 draws the accessories that lock first, in order, each the way and as far as it says and sharing nothing with either part or with another accessory on the way; then runs the steps with every other accessory riding with the part it sits in; then draws each of those out of its part. With a locking accessory left in, the first step must run into it. Checks 6, 7 and 8 hold the accessories as they hold the parts. The sizes an accessory gives the lists are the extents of its solid; one that is cut long and trimmed once driven home gives the blank to cut, held by the rule in ADR 0020 (changed on 2026-12-29). A flat piece that lies on a slant is held along its own sides and not its extents, and must be square, also by ADR 0020 (added on 2026-12-30).
- **Named entries.** Every entry of a kind names one of the kind's cases as its picture, that case's joint has the entry's settings, and no two entries or kinds in the registry share a name. (Noted on 2026-12-30: the check reads the first joint of the entry's case, which is the joint the picture is of; a case with a second joint is not held by it.)
- **Growth reach.** (Added on 2026-12-28 with the dovetail.) A growth at a face reaches exactly as far as the pieces it keeps: the furthest point of those pieces, measured out from the stored face, is the growth's length, to the nanometre. The blank is the stored box and its growths, and the cut list reads the blank, so a growth longer than its pieces lists a board too long. The other checks do not see this: a half-blind dovetail's front, grown by the side's whole thickness when its tails stop at the lap, passed all eight, because the wood between the two was cut away again and counted as removed. Every kind from milestone 2 met the rule as it stood.
- **Growth within.** (Added on 2026-12-28 with the corner between boards of unequal width.) Across the way a part grows, every piece it keeps lies inside the other part's stored box; along the way it grows a piece may stand past, as a through tenon left proud does. A box joint laid across the whole width of the taller of two boards, with fingers standing in the air past the lower one's edge, passed every other check: nothing overlapped, nothing was left as a gap inside the envelope, and it came apart. Every kind met the rule as it stood.
- **What the suite does not see.** A layout that is one-sided along a corner (all of what is left over in one edge finger) mirrors faithfully, because a mirrored part's own frame turns with it, so check 8 passes it. Which edge a layout starts from is held by each kind's own tests, which name the widths in order.
  The two growth rules look only at the pieces a part keeps past its stored box. They do not ask whether the other part's wood is still there to meet them (checks 1 and 2 do), and along the way a part grows they set no limit: a tenon may be left proud by any amount, so a wrong default for how far a piece stands proud passes the suite and is held only by the kind's own tests. The check on a named entry does not ask whether the picture shows what the entry's name says; that is looked at, in the library's pictures.
  (Added on 2026-12-30, with the splices.) Two faults planted on purpose passed every check. A cut that stops flush at an open face of a part and does not reach out past it: the kernel handles two faces in one plane, so nothing is left behind for check 1 or 2 to find. And a rounding rule that left the last of a row of fingers one to four nanometres short of the board's side: a gap that thin is far under what **nothing** means. So a kind's rule for sharing out a width in whole nanometres is held by a test of its own, with the places written out, and not by the suite.
- **Rounds.** For a round, check 3's figure worked by hand is the outline's area, from `kerf-geom`, times the length. `kerf-geom` tests that area against 16 r² sin(π/16), to within the outline's length times one nanometre.

### The suite must be able to fail

Each check is shown failing once on a fault planted on purpose before a kind is accepted: a tenon one nanometre too long for check 1, a mortise deeper than it declares for check 2, and so on. The planted faults are not kept in the tree; the report of the work says which were tried.

### A value no kind should see never reaches one

(Added on 2026-12-30, after a code review found a count with no real bound and two sums of set lengths with nothing checked.)

A kind's limits are a hint for the panel and nothing enforces them, so a kind must not lean on them for safety. Two doors stand before every kind instead. A document holds no set length beyond `MAX_SIZE` (2^36 nm, about 69 m) either way and no slope without a rise and a run: `kerf-core` refuses them on load and on every command. And before a kind resolves a joint, `kerf-joints` refuses a set count above 4096, and a set slope whose rise or run is above 4096, in one sentence that names the setting by its label and gives its value; the joint is then resolved without those settings, so that its other values still show, and neither `check` nor `cut` runs. Within these bounds a length times a count or a slope's term is at most 2^48 nm, so that product, and a sum of a few of them, stays inside an `i64`. A length times a length does not (2^72): a kind that needs one works it in `i128`, as the one helper for a length along a slope does.

That is held by a walk (`tests/extremes.rs`): every kind, every case's first joint, every length, count and slope setting in turn, set to nothing, to one nanometre, to each door's limit and just past it, and to the end of the type. Working the joint out must give a result or a refusal and never panic. Under `just check` the tests are built with overflow checks on, so the walk is also a search for an unchecked sum; the flake's test check builds them as a release, where a sum that overflows wraps and says nothing, and there the walk is a search for panics only. The doors bound arithmetic, not work: a kind whose work grows with a count, or with a length over a size, must still bound it itself, as the finger splice and the box joint do with a finger no narrower than 1/16 in. The walk found the box joint's (a finger 1 nm wide asked for 4.8 GB). It has a weakness of its own: a kind that takes memory without bound makes it run out of memory, which is an abort and not a failure it can report.

## Consequences

- A tolerance in this file is changed only by a later record. A check that fails is a fault to find, not a number to widen.
- Check 6 is exact because a joint never sees world coordinates (ADR 0013). A kind that rounds a half differently after a turn fails it.
- Check 4 leans on a count of pieces that ADR 0003 says cannot be trusted where pieces touch along an edge only. No milestone 2 joint leaves such an edge. A kind that could must be judged another way, and say so in its tests.
- Fit clearance is not in the contract: the model stays at zero (ADR 0013).
