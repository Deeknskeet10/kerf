# Milestone 2: result

Written at hand-over, 2026-12-27. The plan is `docs/milestone-2-plan.md`, and the decisions behind it are ADRs 0012 to 0014. This file says what the milestone's conditions showed, what the reviews found, what was fixed, what was decided along the way, and what waits for a later milestone. Read the list for your milestone before you start it.

## What there is now

Two parts are selected and joined with J or "Join…". Kerf offers the seven kinds of joint, those that fit first, each with a picture, and says in a sentence why each of the others does not fit. The joint is cut at sizes worked out from the two parts. Its panel is built from what the kind declares, and a typed value is shown in the view before it is made. A joint follows its parts when they move or change size, and says why when it no longer fits. A joined part shows its length between shoulders and its length to cut. Parts that run into each other are said. The sample workbench has 20 mortise and tenons.

The seven kinds are the butt, miter, rabbet, dado, groove, half lap (corner, tee, cross and splice) and mortise and tenon (blind and through).

## Done when (SPEC 6.2)

| Condition | Result | What holds it |
| --- | --- | --- |
| Every joint passes the contract suite. | **Pass.** Seven kinds over 79 cases, and each case 15 more ways with a part turned half round in place (1,185 more), all hold checks 1 to 6. Check 7 holds over the same cases, and every case a kind must refuse gives the words expected. | `every_kind_keeps_the_contract_on_every_case` and `every_kind_refuses_what_it_must_with_the_words_expected` in `crates/kerf-joints/tests/contract.rs` (checks 1 to 6 of ADR 0014); `crates/kerf-io/tests/joint_contract.rs` (check 7, saved and loaded) |
| Changing a leg's length updates its joints. | **Pass.** A joint is worked out again from its parts as they stand, on every change. A post made longer keeps the joint at its top and the mortise follows; a joint in its middle is left alone; a tenon follows the depth of its post. Through the window, a post is made 6 in longer by its Length field and its joint still fits, with a new shape drawn. | `lengthening_a_post_keeps_its_corner_joint_and_follows_it`, `lengthening_a_post_leaves_a_joint_in_its_middle_alone` and `a_tenon_follows_the_depth_of_its_post` in `crates/kerf-joints/tests/derive.rs`; `a_leg_is_made_longer_and_the_joined_project_is_saved_and_opened` in `crates/kerf-app/src/tests/joints.rs` |
| An impossible joint explains itself. | **Pass.** Every kind has cases it must refuse, and each reason is compared with the words expected, sizes included. In the window the joint is marked, its parts are striped, the panel gives the reason, and "Fit again" puts it right where it can. `validate` prints the same sentence. | `every_kind_refuses_what_it_must_with_the_words_expected`; `a_joint_that_does_not_fit_says_why_and_is_fitted_again` in `crates/kerf-app/src/tests/joints.rs`; `every_refusal_of_every_kind_is_a_warning` in `crates/kerf-cli/src/validate.rs` |
| Adding one more joint changes only its own module, its tests and the registry. | **Pass.** The commit that added the miter, the last of the seven, changed four files: its module, its tests, two lines in the list of kinds and one in the registry. The app has no code for any one kind: a kind made up for the tests gets its whole panel. | Commit `168e3a5` (`kinds/miter.rs`, `tests/miter.rs`, `kinds/mod.rs` +2, `registry.rs` +1); `a_kind_that_is_not_built_in_gets_its_whole_panel` in `crates/kerf-app/src/tests/joints.rs` |

Every milestone 0 and 1 check still passes. The demo part drawn by `just shot` is still equal, byte for byte, to `nix/reference/shot.png`.

## Acceptance

Run on `686f0c5`, the last commit that changes code; the only commit after it adds this file. The logs and pictures are kept beside the repository in `kerf-research/m2-evidence/`, which is not committed.

| Command | Result |
| --- | --- |
| `just check` | Exit 0. 1298 tests passed, none failed, 1 ignored. |
| `just check-step` | Exit 0. 1337 passed, none failed, 1 ignored. (Its first run had one failure, the test that led to the fix for the notices below.) |
| `just deny` | Exit 0, "bans ok". |
| `just flake-check` | Exit 0, "all checks passed!", 17 checks. The packaged app said `kerf: opened workbench.kerf, 15 parts` under X11 and under Wayland. |
| `just spike-step` | Exit 0. FreeCAD 1.1.4 opened `jointed.step` as one solid and `legs.step` as two. |
| `just shot` against the reference | On the software driver, `cmp` finds the picture equal to `nix/reference/shot.png`. |
| `kerf-cli validate --strict samples/workbench.kerf` | Exit 0, "no warnings". Its one note is that the 4x4 lists no stocked lengths. |
| CI, all three systems | Run 52159410118: Linux (`nix flake check`), Windows (`just check`) and macOS (`just check`) all pass. GitHub had no macOS runner for the first two attempts at that job, and it passed on the third. Two commits earlier the macOS job failed on a test: see the loosened limit under "Decided while building". |

Timings, reported and not gating (plan, "Checks"), from `kerf-cli timings` in a release build on this machine, for 200 parts and 300 joints: working the project out again took 0.7 ms; meshing every part took 29 ms, or 17 ms for its 75 distinct shapes; the check for parts that run into each other took 180 ms. The SPEC asks for under 50 ms from a changed value to the updated joint. Working the project out again is far inside that. The shapes are meshed on the worker thread, and only those of the parts that changed.

Each subagent's work was accepted with planted faults: a fault put in on purpose and a named test seen failing on it. Two are worth knowing. A wrong direction planted in the mortise and tenon passed every plain case of the contract and failed 120 of the cases with a part turned half round, which is why those are in the suite. A housing made to declare no travel failed all 15 dado and groove cases of the new last sentence of check 5.

Pictures looked at by the main session: each of the seven joints together and pulled apart, the groove in a stile's edge, the rabbet in an edge, the flat rail at a post's top, the chooser, a generated panel with all five sorts of value, a typed value shown before it is made, a joint that does not fit with its striped parts, a part's two lengths, a typed value marked as not made yet, a leg made longer with its joint still fitting, the new marks beside a length handle and on the whole bench, a mark behind a block, a clash notice under the properties, the notices that a shape could not be worked out and that the worker has stopped, and the sample with its top hidden and its long aprons ghosted so the tenons show.

## What the reviews found

Four reviews ran, once each, on Opus: three by `code-reviewer` (the joint engine; the app and the renderer; the project file and the command-line tool) and one by `joinery-reviewer` on the seven joints, their defaults, their words and the sample.

None found a path that loses saved work or panics on input. The project-file review found a file comes back exactly as written and that nothing it tried made the reader panic. The woodworking review found the mortise and tenon laid out the way a shop cuts it, worked the bench's three lengths to cut again by hand (58, 22 and 23 1/4 in), checked the catalogue's file against its checksum once more, and said of the bench: "Yes, I would build it, and nothing in it is wrong."

### Fixed before hand-over

**The joint engine**

- **A groove notched the root of a tenon on the same rail.** A removal is cut 1/64 in past a face it runs out through, and it was taken from the part after the kept wood was joined on. A finished part is now the stored box less its removals, with the kept wood joined on after (ADR 0013, amended).
- **A panel's edge in a stile's edge was read as two boards glued edge to edge**, so a frame and panel could not be grooved. Two edges are edge to edge only when they are the same width.
- **The contract could not catch a joint that claims to come apart sooner than it does.** Check 5 now also holds that a part that has travelled its declared distance is held by nothing (ADR 0014, amended). Every case is also run 15 more ways, with either part or both turned half round in place.
- **Growth past the stock refused every joint on that side.** Only the joint that asks the most at a face is refused.
- **A joint made under rules 0** is refused by the document and by the reader: a kind numbers its rules from 1.

**The joints, from the woodworking review**

- **A housing cut into an edge took its depth from the part's width.** A 1/4 in panel in the edge of a 1x3 got a groove 13/16 in deep. It is now half the thickness across the trench, 3/8 in in 3/4 in stock (Woodcraft's figure), with warnings for a trench deeper than that thickness and for a wall thinner than a third of it.
- **A solid panel had no room to move**, and its length to cut ran to the bottom of the groove. The housings have a "Room to move" value: 1/8 in where a solid part is housed along its long-grain edge (Paul Anthony, Woodcraft), nothing for an end or a sheet. The part grows by the depth less the room.
- **A rail laid flat at the top of a post had no check on the wood above its mortise.** One rule now holds whichever way the tenon lies: at least the tenon's thickness, and never under 3/8 in.
- **The mortise and tenon's warnings.** A wall beside the mortise thinner than the tenon warns. A blind tenon shorter than twice its thickness warns. The short-tenon warning names the length that fits, where it used to name one that could not be cut. The wide-tenon warning gives the sizes and the reason. A mortise across the grain warns only when it is longer than half the part's width and deeper than half its thickness, which the bench's cross rails are not.
- **A remark that is true of every such joint is now a note, not a warning** (ADR 0013). Every miter warned that glue alone holds it poorly, so every mitred project failed `validate --strict`. The miter's advice, the butt's about end grain, and a new one on a splice lap are notes: the joint is marked as one that fits, and `validate` prints them among its notes.
- **Two help texts were false** since the tenon came to follow its rail, and a refusal suggested a mortise and tenon for a sheet, which cannot take one.

**The app**

- **A clash notice vanished while the clash was still there**, after any change that kept it. The last answer now stays until the next arrives.
- **If the worker thread failed, nothing said so.** Each job is guarded: a part whose shape could not be worked out is striped and named in the notices, and a worker that has stopped is said once.
- **A notice moved the controls under the pointer, and a click could be lost.** Found by a test that failed about half the time when run alone. The notices stood above the properties, and when one went every control moved up; egui also gave each button another name in that frame, so a click whose press and release fell either side of it went to nothing. The notices now have a strip of their own under the properties, and the properties a name nothing before them can change. The strip as first made stayed three lines high whatever it held, which the pictures showed and no test did; it now grows to what it says, up to 150 points, and says first that the worker has stopped.
- **A joint's mark took a click meant for a part in front of it**, and a mark that could not be picked still took the hover. A mark now counts only where its joint is in sight.
- **The mark of a joint that fits was a ring, like a length handle, and sat on it.** It is now a tick, and every mark stands off its joint on a short leader. Where both are under the pointer the handle wins.
- **Smaller.** A typed value says "typed, not made yet" until Enter. "Remove joint" has one name. The sentence on how the parts meet follows the parts as they stand, and says "a side" of a square post. The chooser's pictures no longer hold up the shapes of parts.

**The project file and the command-line tool**

- **A refusal now names the joint and its line** where it used to say only "part 99 is not in the project", and `[joint]` written for `[[joint]]`, or a number too long, is refused in Kerf's words with what to write.
- **`shot --hide`** hides every layer of that name, and a misspelt name is refused before any shape is worked out.
- **Two tests would have passed on broken code**: they printed a line about a picture and compared nothing. They now compare the pictures.
- **A clash's line named its pair twice.** `timings` named a kind by its key, against the rule that nothing but a kind's own module knows it.

### Declined for milestone 2, with the reason

- **A tenon's set-back follows the nearer end of the other part**, so a set-back that was set moves to the rail's other edge if the post grows until its other end is the nearer. That is what the value means, and its help now says so. Storing which end it was measured from is the alternative.
- **The half lap's depth where the two parts differ in thickness** stays half of the thinner. The reviewer would notch only the thicker part; there is no published rule, and the depth can be set.
- **A mortise is not cut deeper than its tenon by default.** Shops cut it 1/16 in deeper so the shoulders close. It is a value the user can set, and making it the default changes every blind mortise.
- **Timbers are not rounded to chisel sizes**, and pegs and drawbores wait for fasteners (milestone 4).
- **While a value is typed the preview is worked out again every frame**, and the worker can mesh one shape twice. Both are wasted work only.
- **`clashes` skips a part with no size or no shape without counting it.** A valid document has neither.

Two rules are kept that their own author doubts, and they are yours to tune:

- **The butt's note to fix a wide end "at the middle only"** is given past 3 in across the grain, which a 2x4's end (3 1/2 in) just passes. The 3 in is American Woodworker's figure for a tenon; its use for a butt is Kerf's reading.
- **The warning that a solid panel has no room** is also given on a groove only 1/16 in deep, where there is no room to leave.

### Not reviewed

The fix round itself was not reviewed a second time: about 20 commits across four crates, accepted on their tests, their planted faults and the pictures. The fix for the notices and the tests with it were written by the main session after the reviews, and no reviewer has read them. The engine reviewer only skimmed each kind's own cases and tests, and did not work the miter's numbers or the tests' hand arithmetic line by line. The app reviewer only skimmed the app's tests and the renderer's scene tests.

## Decided while building

These were the main session's calls. Each can be changed; say so if one is wrong for you.

- **Milestone 3A is in the SPEC**, the interface rework you asked for on 2026-12-27, with quick action buttons. Mirror, groups and the X-ray view moved there from this milestone (plan, "Moved out of milestone 2").
- **The project file is format 2.** A format 1 file opens and is written back as format 2. Two format 1 files are kept in the tests.
- **Only parts that stand square to the grid can be joined, and a joint has two parts.** A joint on a part turned to a free angle stays in the file and says why it cuts nothing.
- **A corner is taken from where the parts stand**, not stored (ADR 0012, added to). As first built, lengthening a leg made every joint at its top stop fitting.
- **A finished part is the stored box less its removals, with the kept wood joined on after** (ADR 0013, amended).
- **A joint's remark has three levels**: wrong, warning and note (ADR 0013, added to). A project with only notes passes `validate --strict`.
- **Room for wood to move is a value of the joint**, not the fit clearance that waits for export (ADR 0013, added to).
- **Contract checks 3 and 5 were made stricter** than first written (ADR 0014, amended twice).
- **`kerf-cli` gained** `shot --hide` and `--ghost`, `joint-shot` and `timings`. `validate` checks finished parts for running into each other with the kernel, in place of milestone 1's box test.
- **The tenon follows its rail.** Its cheeks are the rail's broad faces whichever way the other part's grain runs. The first sample needed a 3/16 in workaround on its cross rails before this; it now uses every default.
- **Marks in the view:** a tick for a joint that fits, a triangle for one that warns, a square for one that does not fit, each on a short leader. Parts whose joint does not fit, or whose shape could not be worked out, are striped.
- **The notices have a strip of their own** between the properties and the layers.
- **One limit in the tests was loosened.** The app's test bench lets a window take 40 frames to settle where it allowed 8 (`crates/kerf-app/src/tests.rs`). CI's macOS job failed once at 8, on a test that joins two parts and would have settled in 10: the shapes worker wakes the window once for each answer, and on a slow machine each answer can land in a frame of its own. A window that never settles still fails, and the tests that set their own limit of 1 or 4 frames keep it.
- **Reviewers and builders ran on Opus** from your instruction of 2026-12-27; the main session stayed on Fable 5.2. The first three builders of the milestone had already run on Fable.

## Waiting for a later milestone

### Milestone 3 (shop output)

- **The cut list takes each part's blank**, which `kerf_joints::derive` already gives (`Shaped::blank`), and flags a part whose joint does not fit, because its length has lost a tenon.
- **The saw blade's width in cut lengths**, as an option to turn on or off (the user's requirement of 2026-12-24).
- **Fit clearance** on export for a machine (ADR 0013).
- **User-added stock**, measuring, linear array and isolate; stocked lengths for the stock that lists none.

### Milestone 3A (interface)

- **Quick action buttons**, mirror, groups and the X-ray view.
- **A way to hide the joints' marks.** Twenty ticks on the bench are readable but busy.
- **The properties run long** with a joint current: the joint's panel, then the two parts' panel.
- **The chooser's pictures** are lit flat, and a kind that does not fit is only dimmed.
- **A ghosted joint's words** can no longer be read by hovering, since its mark lets the pointer through.
- **A tick on a striped part** when a joint fits but its part's shape could not be worked out: two signals that pull apart.

### Milestone 4 (more joints)

- **Panel in frame** as one joint of up to five parts. Until then a panel is grooved into each frame member in turn.
- **Stopped housings**, haunched tenons, bridles, splines and keys for miters, pegs, drawbores, wedges and fasteners.
- **A joint's accessories** (plan, C8).

### Smaller, for whoever is next in that code

- **`kerf-joints`:** `clashes` should name the parts it left out, so that `validate` does not find them a second way; the two rules above that their author doubts.
- **`kerf-app`:** `meeting_words` would sit better in `kerf-joints`; each part's fault sentence in the notices repeats one long reason; the Delete entry reads "Delete the joint" while the panel's button reads "Remove joint".
- **`kerf-io`:** a number too long where no number belongs (a name, say) is still refused in the TOML library's words.
- **Still open from milestone 1:** everything under "Smaller" in `docs/milestone-1-result.md`, and snapping at free angles (ADR 0009).

### Milestone 6 (release)

Unchanged from `docs/milestone-0-result.md`. STEP export stays parked (ADR 0004).
