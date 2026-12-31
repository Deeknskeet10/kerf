# Milestone 4: result

Written 2026-12-30. Branch `milestone-4`, on top of `milestone-3a` at `10f62d9`: 165 commits and 23 merges. **Not pushed:** the user has not yet said it may be, so CI has not run on it. The plan is `docs/milestone-4-plan.md`; the decisions are ADR 0020 (what a joint brings with it), ADR 0021 (one kind, several names; a joint keeps two parts) and ADR 0022 (round cuts), with additions to ADR 0013 (growths and corners) and ADR 0014 (the contract).

## What there is now

- **Twenty new kinds of joint and fifteen named entries.** The library offers 42 joints by the names a woodworker knows them by, each with a picture, from 27 kinds. The table below lists them.
- **What a joint brings with it.** Dowels, biscuits, pocket screws and bought loose tenons are counted under "Hardware" on the shopping list. Pegs, wedges, keys, tusks, splines and made loose tenons are listed under "Also make" on the cut list. A piece that is driven home and sawn off flush is listed as the blank to cut and marked "to trim". All of them are drawn in the view and in a joint's picture, and the joint's panel says what it brings.
- **Joining several parts at once.** With more than two parts selected, a kind is made at every meeting among them that it fits, in one undo step. A door's panel is grooved into its four members this way, and a bench's eight tenons are made in one go.
- **Two sample projects.** `samples/cabinet.kerf` is casework: 32 parts and 47 joints. `samples/woodshed.kerf` is a timber frame with a sawing trestle: 36 parts and 51 joints, every joint at its default settings but the six tenons that stand posts on the sills. Between them and the two older samples every joint in the library is used. Both are in the package.
- **Limits before any joint sees a value.** A set length beyond the grid's reach, a count over 4096 or a slope with a term over 4096 is refused before a kind works anything out, and a test walks every kind's every setting at extreme values and must never panic (ADR 0014).
- **`kerf-cli`:** `joint-library <folder>` draws every picture in the library; `shot` can look from another side (`--turn`, `--pitch`) and frame named parts (`--close`).

No project file changes: a joint is stored as its kind's key and its settings. The format stays 4.

### The joints

| Group | In the library | Built as |
| --- | --- | --- |
| 1. Case corners | Box joint; Through dovetail; Half-blind dovetail | Two kinds; the half-blind dovetail is an entry |
| 2. Fasteners and loose pieces | Dowels; Biscuits; Pocket screws; Loose tenon; Loose tenon (bought); Splined miter | Four kinds; the spline is an entry of the miter |
| 3. Boards, panels and frames | Tongue and groove; Sliding dovetail; Stopped dado; Stopped groove; Panel in a groove; Bridle; Tee bridle; Haunched tenon | Three kinds; the rest are entries of the dado, the groove, the bridle and the mortise and tenon |
| 4. Timber tenons | Pegged tenon; Wedged through tenon; Tusked tenon; Round tenon; Wedged half dovetail; Nuki | Three entries of the mortise and tenon; three kinds |
| 5. Housings and laps in timber | Housed joint; Cross-lap housing; Shouldered cross lap; Cogged joint; Drop-in dovetail | Two kinds; three entries of the half lap |
| 6. Splices | Scarf; Nibbed scarf; Stub tenon splice; Finger splice; Dovetail splice; Gooseneck splice; Keyed scarf (kanawa tsugi) | Six kinds; the nibbed scarf is an entry |

With milestone 2's butt, miter, rabbet, dado, groove, half lap and mortise and tenon, that is 42.

**One joint was struck from the list the user was shown:** the mitered and keyed lap (hako aikaki shachi-sen). Its key lies along the miter's diagonal and is turned about it, so its faces slant two ways, which Kerf's solids cannot hold (ADR 0022). The reason is in the plan under "Out".

## Done when (SPEC 6, milestone 4)

| The spec asks | How it stands |
| --- | --- |
| Every joint passes the contract suite | Met. The suite runs over the registry, so every kind and entry is in it: 367 cases, 5505 turned cases and 1359 mirrored cases. It was widened first for what a joint brings (ADR 0020), and during the milestone for moves that come in legs, for places just inside each end of a move, for pieces to trim, and for pieces that lie on a slant. |
| Has a library picture | Met. `every_real_kind_and_entry_has_a_picture` in `crates/kerf-app/src/tests/library.rs` holds each kind and entry to a picture, and `kerf-cli joint-library` draws all 42. The main session looked at every one of the final 42. |
| Appears in a sample project | Met. `crates/kerf-cli/tests/every_joint.rs` walks the registry and every shipped file in `samples/`, and fails by name for a kind or a named entry that no sample holds. A joint that does not fit counts for nothing, and a joint counts only as the entry that says most about it. With the woodshed's two round tenons taken out it said "held by no sample in samples/ that is shipped: kind round-tenon". |

## Acceptance

Run on `f3da57e`, the last commit that changes code.

| Check | Result |
| --- | --- |
| `just check` | Passes: 1932 passed, 0 failed, 1 ignored. It was 1591 at the end of milestone 3A. |
| `just check-step` | Passes: 1971 passed, 0 failed, 1 ignored. |
| `just deny` | `bans ok`. |
| `just flake-check` | "all checks passed!" The packaged test check ran 1971 tests with none failing. The sample checks say "every file in samples/ is listed: shipped workbench cabinet woodshed; kept out reference-bench", find each packaged sample the same as its file byte for byte, validate all four with no warnings and draw the three shipped ones. The software render still matches `nix/reference/shot.png`, which was not replaced. |
| The joint contract | Held over 367 cases, 5505 turned cases and 1359 mirrored cases. It was 88, 1320 and 348 at the end of milestone 3A. |
| `kerf-cli validate --strict` | "no warnings", exit 0, on each of `samples/workbench.kerf`, `samples/cabinet.kerf`, `samples/woodshed.kerf` and `samples/reference-bench.kerf`. |
| `just check-lists` | "every check passes": both lists as CSV in three unit settings, read back cell by cell, and the PDF's pages drawn. The shopping page was looked at in inches and in millimetres: a sheet's size stays whole on its line. |
| `just check-model-files` | "both files pass": FreeCAD opens the STL and the 3MF with 22 parts. |
| `just spike-step` | "both files pass". |
| CI on the three systems | Not run on this branch: it is not pushed. The last run on `milestone-3a`, after the correction its result document promised, passed on Linux, Windows and macOS (macOS on a second try, once GitHub gave it a runner). **Windows and macOS have not compiled this milestone's code.** |

Pictures looked at by the main session, in `kerf-research/m4-evidence/`: all 42 library pictures (`joints/library/`, and four sheets of them, `joints/lib-final-sheet-1.jpg` to `-4.jpg`); each group's joints together and pulled apart as they were built and again after each fix round; the cabinet whole and its drawer and web frame; the woodshed from the front and the back, in six nearer views, and again after its last change with its fascia and its post foot close to; the cabinet's shopping page in inches and in millimetres; the chooser folded, joining a panel to four members, and waiting for its places.

## The samples

- **The cabinet** holds the 16 kinds and 8 named entries of milestone 2 and groups 1 to 3: a small floor cabinet on a base, with a face frame, a drawer over a door, a shelf, a web frame under the drawer, a back and a top of two boards.
- **The woodshed** is 144 in by 60 in. Sleepers and sills are 6x6, with cogged joints between them. The back sill is spliced with a nibbed scarf and the front sill with the keyed scarf. Floor joists drop into the sills on drop-in dovetails. Posts are 4x4, on pegged tenons below and plain tenons above; one stands on a foot with a stub tenon splice. The plates are 4x6 on edge, one with a dovetail splice and one with a gooseneck splice. Roof joists sit in cross-lap housings. A cedar fascia has a finger splice. A nuki runs through the three back posts. One end wall has a girt on tusked tenons and a rail on wedged half dovetails; the other has a girt on wedged through tenons and a stud with a housed joint at its foot and a shouldered cross lap over the girt. A trestle beside it stands on round tenons.

Each sample is built by a test, which also holds the saved file byte for byte, that no two finished parts run into each other, and that the lists say what figures worked by hand say. For the woodshed: each whole post is 78 5/8 in (72 between shoulders, a 2 1/2 in tenon below and a 4 1/8 in tenon above); the 4x4 comes to 969 3/8 in in 18 pieces; the 6x6 to 512 in in 7.

Building the cabinet found four faults that no single joint's test had, all fixed: the dowel's own default count set off its own spacing warning; a drawer side's groove stopped at the tail a dovetail grows there, so the bottom ran into the side; the pocket screw asked on every joint whether the wood was basswood or poplar; and two choices read "Fork on: On Post".

## What the reviews found

One pass for each group of joints by the woodworking review and one for the code, as the user asked on 2026-12-25. The code was read in three sittings because of its size.

### The woodworking reviews

In every group the reviewer worked the tests' arithmetic again by hand and found it right. What it found wrong was in defaults, sources and words.

- **Group 1** (22 findings, all taken or given a reason): among them, what a part grows into is held to the other part's width, and an accessory's label says what it holds.
- **Group 2** (6 wrong, 8 should change): the pocket screw is refused outside the bit's range and warns of short screws in thin stock; the loose tenon offers the Domino's sizes and quotes its source whole; the spline says what it holds.
- **Group 3** (1 wrong, 8 should change): **a door's panel would not go into its frame**, because a stile's groove stopped where the rail's began. A groove now runs on past its panel by its own depth and the engine keeps the corner between two growths (ADR 0013).
- **Group 4** (5 wrong, 7 should change): **pegs and wedges were listed at the size of the room they fill**, which nobody can cut and drive. They are listed as blanks, 1 in longer, and marked "to trim" (ADR 0020). The wedge's room in the half dovetail slopes as the source's does. The tusk's sizes are said to be Kerf's own where no source gives them.
- **Group 5** (4 wrong, 8 should change): **the drop-in dovetail's defaults gave a softwood joist a 1/8 in neck with no warning**, and on some sizes were refused by the kind itself. The neck is now half the joist, the end is housed 1/2 in by default, and a walk over 900 ordinary pairs holds that no default warns or is refused. The crossing laps say which part Kerf notches.
- **Group 6** (9 wrong, 15 should change, over two sittings): **a glued scarf was given a bolted scarf's length, and plywood's was reckoned on its width.** The scarf now has a "Held by" setting, and its default follows the stock: a board or a sheet is glued across its thickness at 10 times (plywood 8), a timber is bolted across its width at 3 times in hardwood and 6 in softwood. The stub tenon splice's default became the blind tongue. The gooseneck's neck was too short and now follows a measured drawing. The keyed scarf cited the wrong joint's figures for its key, and its key's blank was too small to taper.
- **The last look**, at the woodshed and at what was done about group 6. Every fix to the splices was found right, with a few words left, now changed. In the woodshed every cut length and every row to make was right, and four things were wrong for a reader who copies it:
  - **The posts' mortises stopped 3/8 in above the notches cut under the sills for the sleepers.** A framer stands a post on a short tenon there. Set short, Kerf warned that the tenon was under five times its thickness, which is a cabinetmaker's rule for a glued tenon. A tenon with pegs is no longer given that warning, since its pegs hold it (see "Decided while building"), and the six sill tenons are 2 1/2 in.
  - **The lists sent the key and the pegs to fir offcuts,** against the keyed scarf's own note. The lists now say "Make these from offcuts, or from a harder wood where the joint's notes ask for one", and the pegged tenon's note asks for a hard wood even in a softwood frame.
  - **The bolted scarf's bolts are on no list.** Not put right in this milestone: see "Reads wrong or rough".
  - A comment said a post carries the plates' splices; they stand just past it. The comment is corrected, and the splices' note now allows that place and says it is the weaker of the two.

  The fascia's splice moved over a joist, and the post's spliced foot is named "Replacement post foot", since that splice is a repair. What could not be drawn or was not worth more parts is said in the sample's test under "Not a plan to build from": the joists drawn are only some, there are no braces, the plates are not pegged, the back sill's scarf stands in mid-span to show the joint, and sleepers on the ground want gravel or a durable wood.

### The code review

- **First half** (groups 0 to 2 and the window and lists built beside them): 12 findings, 11 fixed. Among them: joining several parts was worked out on the window's thread; a locked part stopped a whole step instead of one place; the rule for laying a joint out for its picture was written twice.
- **Second half, first sitting** (groups 3 and 4): three to fix, all fixed. A raw `{first}` could reach the user in one finding. A user's taper on a very wide tenon overflowed before it was refused; a length times a slope is now one checked helper. Two window tests still turned on timing.
- **Second half, second sitting** (groups 5 and 6): one to fix. **A million fingers typed into the finger splice froze the window.** A finger is now at least 1/16 in wide. To close the class and not the site, the limits and the walk described above were added, and **the walk found a fault older than this milestone: a box joint with fingers 1 nm wide asked for 4.8 GB.** It is refused now.
- **The follow-up**, on what came after. The limits and the walk were found sound: a length is bounded on load and on every command, and nothing reaches a kind except through the door. Two faults, both in the test that proves "appears in a sample project": **it credited an entry from another entry's joint** (a cogged joint counted as a cross-lap housing and as a shouldered cross lap, so either could vanish from the samples unseen), **and it counted joints that do not fit.** Both are fixed, each with a test seen to fail first, and the test no longer counts the one file in `samples/` that is not shipped. Also fixed: the panel could offer a count the door then refused; the walk did not hold that the door lets through what it should; ADR 0014 said two things the code does not bear out. Left: in the flake's check the tests are built as a release, where an overflowing sum wraps silently, so there the walk is a search for panics only (it has overflow checks under `just check`); the walk varies settings and not part sizes.

Checked and found sound across the sittings: no kind's key or name is written into the window, the lists or the command line outside tests; no crate boundary is broken; every default taken from the stock is resolved once; the corner rule does not turn on the order joints were made in.

### Tests that failed only when the machine was busy

A window test failed once inside the flake's check and passed alone. The cause was two real faults in the chooser, either of which a user could meet as a click that does nothing while pictures arrive: a button's id changed when its picture came, and the list grew a little each frame so every button moved. Both are fixed, each shown by taking the fix out and watching a new test fail. The window's tests now wait for the worker to be idle and never for a length of time.

### Not reviewed

- **The fixes that followed the last two reviews** were checked by their own tests and by the acceptance run, and not read by a reviewer again: the two last rounds in the joints, the change to the sample and its tests, and **the rule that a pegged tenon is not warned for being short**, which no woodworking review has read.
- **Windows and macOS have not compiled this milestone's code** (see the acceptance table).

## Decided while building

Each is the main session's and can be changed.

- **What a joint brings belongs to its joint** and goes on the lists (ADR 0020). `docs/spec-risks.md` item C8 said the user would be asked; this is the proposal, as built.
- **A size on "Also make" is the size to cut.** A peg or wedge to trim is 1 in longer than its room. That inch is Kerf's own figure; the sources say only "longer".
- **One kind, several names; a joint keeps two parts** (ADR 0021). A panel in a frame is a groove in each member.
- **Rounds have 32 sides; a pocket hole is a flat-sided slot; nothing slants two ways** (ADR 0022).
- **A housing that runs out through a part's end runs on through whatever another joint keeps past that end** (ADR 0013): a drawer side's groove passes through the tail a dovetail grows there, as the saw does.
- **A kind's words may name the joint's parts** with `{first}` and `{second}`, and a kind is told what sort of wood each part is.
- **The keyed scarf was built, not struck.** Its builder stopped, reading it as a joint that slides together along its slope. The main session read the outline again, and the kernel then showed the timbers coming apart along their length and then across once the key is out, which is also how the sources say it goes together. It is named "Keyed scarf" because the chooser has no search yet; kanawa tsugi is in its description.
- **The scarf's default follows the stock** by one rule of Kerf's own: a sheet, or solid wood thinner than a third of its width, is glued across its thickness; anything else is bolted across its width.
- **A tenon with pegs is not warned for being shorter than five times its thickness.** That figure is Schwarz's rule for cabinetwork, where glue on the cheeks holds the tenon; in a pegged joint the pegs carry the load (TFEC Technical Bulletin No. 01), and what the length must give is the wood past the pegs, which their own warnings hold. The rule changed because the woodshed showed it wrong: it warned against the only sound way to stand a post over a notched sill. The default length did not change, and a tenon without pegs is warned as before. No page on a post's tenon into a sill could be opened; the 2 to 3 in the review and the builder speak of is from search results.
- **In a picture pulled apart, a wedge driven into the other part is drawn where it is driven,** or the wedged through tenon would show none.
- **Debug builds carry line tables only** (`Cargo.toml`), which took the build folder from 44 GB to under 4.
- **`kerf-cli shot` gained `--turn`, `--pitch` and `--close`** so a sample could be drawn from other sides. They change the picture only.

## Test numbers that changed

- **`crates/kerf-joints/tests/derive.rs`:** two volumes were worked again by hand, 104.6875 to 104.375 cubic inches and 367.0625 to 365.4375, because the rule changed: a housing now runs on through what an end grows.
- **Three window tests on a door's groove** count four grooved members, since the panel goes into all four.
- **Contract check 5** became stricter: it looks 1/64 in inside each end of every move. A planted fault that passed before now fails.
- **The contract's new rule for a piece on a slant** allows its corners 3 nm over 10 mm of lean from square. The code review checked the bound and found it not loose.
- **Two tests that assumed the registry would not grow** were rewritten: the cabinet's test holds its own list of joints by name, and a window test finds a setting by more than its label.
- **Expected list texts** gained "to trim" and its sentence, and the offcuts sentence's new words.
- **`a_short_drawbored_tenon_is_warned_about`** (`crates/kerf-joints/tests/pegged.rs`) expected two warnings, the drawbore's and the five-times one, and now expects the drawbore's alone, by the rule above.

No tolerance was loosened and no test was skipped.

## For the user to try by hand

Nothing in this session may open a window on the user's desktop, so the window was looked at only in pictures drawn without a screen.

1. Open `samples/woodshed.kerf` and `samples/cabinet.kerf` (`just run`, or the packaged build). Click a joint's mark and read its panel: its settings, its notes, and "Brings with it".
2. Select two parts and press Join. The chooser lists the joints that fit by name with a picture each, and folds the ones that do not fit under one line that says why.
3. Select a panel and its four frame members, Join, and choose the groove: four joints in one undo step.
4. On the lists page, read "Also make" under the cut list and "Hardware" under the shopping list, and export both as CSV and PDF.

## Reads wrong or rough, as built

None was in the plan's limits. They are candidates for milestone 5 and for the user's own list.

- **Timbers are bought by total length, not laid out on boards.** The catalogue lists no lengths for 4x4, 4x6, 6x6 or 1x6, because no source read gives retail lengths for them. The woodshed's shopping list says "18 pieces, 969 3/8" in all" for its 4x4.
- A name that stands once in a row of several is followed by "(1)": "Roof joist 1 (1), Roof joist 2 (1)". The rule dates from milestone 2.
- The wood's total line mixes boards and lengths: "3 boards; 969 3/8" of 4x4; ...".
- **A bolted scarf's bolts are a note.** They are not drawn and not on the shopping list, so someone buying from the lists has nothing to hold that scarf with. Bolts as something a joint brings need sizes from a source.
- **Kerf does not see two joints' cuts coming close inside one part.** The woodshed's sill mortises over the sleepers' notches were found by the review, not by Kerf.
- The woodshed shows where each joint goes and is not a plan to build from: see "What the reviews found".
- In a CSV, each row under "Also make" still says "made from offcuts" in its own cell.
- The dovetail splice's and the gooseneck splice's pictures are still much alike at the chooser's size. They are told apart by the gooseneck's square shoulders.
- To notch a joist over a beam the two must first be moved to overlap; resting on each other they are offered only a butt.
- Two timbers 1/64 in apart in section are refused a splice.
- The chooser shows "Drawing…" for about a second the first time it opens in a session, and has no search field.
- While "Join all" waits for its places, the choice is named only in the status line.
- The Wood submenu is narrow and wraps two species' names. The status line cuts a long sentence in a narrow window. A locked part looks no different in the view.
- `kerf-cli validate` counts a rip or a planing as a warning, so a design that rips boards cannot pass `--strict`. The catalogue has only structural fir plywood.

## Not offered, and what a maker would miss most

Each is said in its kind's own description as not drawn yet, where a kind is near it.

- **The housed mortise and tenon,** a timber framer's first joint. The housed joint and the tenon are each offered alone.
- **The through, wedged round tenon,** the stick chair's joint.
- **A brace at 45 degrees,** cope and stick, and the breadboard end (the plan's "Out" table). Nothing slanted is a part, so the woodshed has no braces and would rack as drawn.
- A rail dropped into the top of a leg; a pegged corner half lap; a bridle between parts of different thickness; a stub tenon in a groove; shiplap; a second row of biscuits; a tapered key, two keys, and the hidden form of the keyed scarf; the mill's tapered finger joint.
- The gooseneck's taper through its depth and a scarf's bolts are not drawn. A pocket screw has no solid, so it is counted but not drawn.

Known gaps in the engine, each recorded in its ADR: a mortise that takes a groove-notched tenon is cut for the whole tenon and leaves a small hidden space; a vertex where growths on three axes meet is left empty; the contract cannot see a gap of a few nanometres or a cut that stops flush with an open face, so a rounding rule needs a test of its own; the extreme-values walk would run out of memory, not fail, on a future kind that takes memory without bound.

## The disk, and slips in the process

- On 2026-12-28 the disk filled, because hourly snapshots were holding every rebuild. The main session deleted two stale build caches (about 21 GB) before it had the user's word, and said so. With the user's word the build folder became a subvolume that is not snapshotted, and the user cleared the old snapshots. About 3 GB of the main session's own scratch files from milestone 0 are still there and can go.
- Group 3's last commit went in with three window tests failing, because its builder was told not to edit them and the window's change had not been arranged to land with it. It was put right three commits later, and every brief since says never to commit a failing tree.
- One builder checked its final tree once and split its commits afterwards, so six commits were not each checked alone; another put six items into one commit. In two rounds, tests were written before their code but not seen to fail first, because the build was busy.

## Waiting for a later milestone

- **STEP export** stays parked, as the user decided on 2026-12-25. The STEP crate still builds and its tests pass.
- **Milestone 5:** the four things moved there on 2026-12-28 (stock added by the user, lengths for stock that lists none, near-miss hints, a waste allowance for hardwood), of which the second is now what the woodshed's shopping list most needs; the list under "Reads wrong or rough"; part drawings and handed pairs; sheets drawn in the cutting layout.
- **Milestone 6:** the desktop's file chooser on Windows and macOS, and a parent window for the Linux one.
- **The user's own list of rough spots,** which they are holding until they have used Kerf for a while.
