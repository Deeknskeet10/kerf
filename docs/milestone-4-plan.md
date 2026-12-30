# Kerf milestone 4: joint breadth

Written 2026-12-28, when the user gave the go-ahead ("Please go ahead and begin on Milestone 4"). The SPEC's section 6, "4. Joint breadth", is the requirement, with the table under "Joint coverage" in section 3. This file says which joints are built, in what order, what is left out and why, and how it is checked. The decisions behind it are ADRs 0020, 0021 and 0022.

## What the user gets

The joints of furniture and casework, and the ones a timber frame is built with. Two boards at a corner can be dovetailed or box jointed. A shelf can sit in a stopped dado or slide in on a dovetail. A frame can be bridled, a miter splined, a tenon pegged, wedged or tusked. Boards can be dowelled, biscuited or pocket screwed, and Kerf says how many dowels, biscuits and screws to buy, and which loose tenons, splines, pegs and wedges to make.

Each is offered by the name a woodworker knows it by, with a picture, wherever the two parts meet a way it fits.

## Done when (SPEC 6, milestone 4)

"Every joint passes the contract suite, has a library picture, and appears in a sample project."

1. **Every joint passes the contract suite.** The suite runs over the registry, so a kind that is built is in it (ADR 0014). It is widened first, for the dowels and pegs a joint now brings with it (ADR 0020).
2. **Has a library picture.** Every kind, and every named entry of a kind (ADR 0021), has a picture in the chooser. A test draws every one, and the main session looks at every one.
3. **Appears in a sample project.** Two new projects under `samples/`, one of casework and one of timber, use every kind and every named entry between them and the two samples there are. A test goes through the registry and fails for a joint that no sample uses. Each sample passes `kerf-cli validate --strict` with no warnings.

And, as for every milestone: all earlier checks still pass, each group is reviewed by `joinery-reviewer`, and the whole diff by `code-reviewer`.

## The closed list

`docs/spec-risks.md`, item D3, promised that milestone 4 would start with a closed list for the user to approve, because the SPEC's "then the remaining entries in Kumiki's `joints/INDEX.md`" is 55 rows of very different kinds. This is the list. The furniture joints are built first and none of them is in question, so the work has started; the user can strike or add a line at any time before its group is reached.

### In

A joint is in if the SPEC names it, or if all three of these hold: it joins exactly two parts, Kumiki has it out of practice (its authors call an interface still in practice "a work in progress"), and it can be cut on parts that stand square.

| Group | Joints, by the name in the library | How it is built |
| --- | --- | --- |
| 0. Ground work | (none) | What a joint brings besides its two parts; named entries; round cuts; the contract widened; the lists and the view shown them |
| 1. Case corners | Box joint; through dovetail; half-blind dovetail | Two new kinds; the two dovetails are entries of one |
| 2. Fasteners and loose pieces | Dowel; biscuit; pocket screw; loose tenon; splined miter | Four new kinds; the spline is an entry of the miter |
| 3. Boards, panels and frames | Tongue and groove; sliding dovetail; stopped dado and stopped groove; panel in groove; bridle (at a corner and as a tee); haunched tenon | Three new kinds; the stops are entries of the dado and the groove, the haunch of the mortise and tenon; the panel is joined to its whole frame in one go |
| 4. Timber tenons | Pegged (drawbored) tenon; wedged tenon; tusked tenon; round tenon; wedged half dovetail (the nuki's end, sage kama); nuki | Entries of the mortise and tenon where the tenon is the same tenon; new kinds where it is not |
| 5. Housings and laps in timber | Housed joint (oire); cross-lap housing; shouldered cross lap; cog (watari ago); drop-in dovetail (ari otoshi) | New kinds, and entries of the half lap where the cut is a lap's |
| 6. Splices | Scarf, plain and nibbed; kanawa tsugi (built as "Keyed scarf"); dovetail splice (koshikake ari tsugi); gooseneck splice (koshikake kama tsugi); stub tenon splice (mechigai tsugi); finger splice | New kinds |

Which of these is a kind of its own and which is a named entry of another is settled group by group, by the rule in ADR 0021: one kind where the cut is the same cut with a setting changed.

### Out, with the reason

| Rows of Kumiki's index | Why |
| --- | --- |
| Miyajima tsugi, okkake daisen tsugi, sumikiri isuka tsugi | Kumiki has no code for them: "Not in kumiki yet." |
| Arched cutout, profiled corner end, rafter tail scallop, rounded end, roundover, angled end cut | Decorations on one part, not joints, and five of the six are curved. Section 7 of the SPEC leaves curved modelling out of version 1. |
| Free dovetail | It is placed at a free angle. Only parts that stand square can be joined (ADR 0013). |
| Mitered and keyed lap (hako aikaki shachi-sen) | It was on the list for group 5 and came off when the group was built (2026-12-29). Kumiki's key lies along the miter's diagonal and is turned about that diagonal, so its faces slant two ways, which Kerf's solids cannot hold (ADR 0022); and a key that leaves along a diagonal has no place in a joint's steps, which move along a part's axes. A key with square faces would be a joint of Kerf's own and not this one. |
| Splined opposing double butt, rice dumpling (zongjiao sun) | Three parts to one joint. The loose tenon is the two-part form of the first. |
| Kakushi kanawa, hakosen, daimochi, diagonal keyed splice, isuka, shiho isuka, shiho ari, shiho kama, sumi niho kama, yose ari, kama hozo kumi, kiguchi ari, corner mortise and tenon | In practice in Kumiki, and not named by the SPEC. Four of them (isuka, shiho isuka, shiho ari, shiho kama, with sumi niho kama a fifth) are cut on planes or sweeps that slant two ways, which Kerf's solids cannot hold (ADR 0022). A mortise and tenon at a corner is already what Kerf's own gives there. |

Three more that are in neither the SPEC's table nor Kumiki's index, and that the woodworking review of the first group said a maker would look for (added on 2026-12-28):

| Joint | Why it is out |
| --- | --- |
| A brace at 45 degrees into a post and a beam | The commonest joint in a timber frame after the plain tenon, and it does not stand square. Only parts that stand square can be joined (ADR 0013). |
| Cope and stick, for a door's frame | Both parts are cut to a moulded profile. Section 7 of the SPEC leaves curved and profiled modelling out of version 1. The square form of the same frame is in: a groove, and a tenon with a haunch. |
| Breadboard end | A tongue with several tenons across a top's end, pegged through slots so the top can move. It needs a slotted peg hole and a rule for how far a top moves, and no kind here has either. A candidate for the milestone after this one. |

Already built in milestone 2, and so not on either list: butt (and the butt splice), miter, rabbet, dado, groove, the three half laps, and the mortise and tenon, blind and through.

## Decisions this milestone needs

Each is the main session's, taken so that work could start, and each can be changed. They are in the records named.

- **What a joint brings with it** (ADR 0020). A dowel, a biscuit, a screw, a peg, a wedge, a spline, a loose tenon or a tusk belongs to its joint. It is not a part. Bought ones are counted on the shopping list; made ones are listed on the cut list to be made from offcuts. `docs/spec-risks.md`, item C8, said the user would be asked whether small parts go on the lists; this is the proposal.
- **One kind, several names** (ADR 0021). A through and a half-blind dovetail are one kind with a setting; so are a plain and a pegged tenon. The library still offers each by its own name with its own picture.
- **A joint keeps two parts** (ADR 0021). ADR 0012 expected a panel in a frame to be one joint of up to five parts. Instead the panel is grooved into each member, which the groove of milestone 2 already does, and what is added is joining several parts at once: with more than two selected, a kind is made at every meeting among them it fits, in one undo step. That also makes the bench's eight tenons in one go.
- **Round cuts** (ADR 0022). A round hole, peg or tenon is a 32-sided prism on the nanometre grid, made by one function. A pocket hole, which slants, is drawn as a slot with flat sides. A true cylinder for STEP files waits for STEP, which is parked.

No project file changes: a joint is stored as its kind's key and its settings, as before. The format stays 4.

## In, and where it lives

| What | Where |
| --- | --- |
| The accessory in a joint's result; named entries of a kind; both in the chooser's offers | `kerf-joints` (the main session writes these types first) |
| The contract suite widened; `derive` and the mirror carrying accessories; the round | `kerf-joints`, `kerf-geom` |
| The new kinds and entries, group by group, each with its tests first | `kerf-joints` |
| "Also make" on the cut list and "Hardware" on the shopping list, in the window's lists, CSV and PDF | `kerf-io`, `kerf-cli` |
| Accessories drawn in the view and in a joint's picture; the chooser's named entries; joining several parts at once | `kerf-app`, `kerf-render` |
| The two sample projects, and the test that every joint is in one | `samples/`, `kerf-cli` |
| Both samples in the package and its checks | the flake |

## Order

Group 0 first. Its types are written by the main session and merged before anyone builds on them. Then `kerf-joints` goes group by group, one writer at a time. The lists and the window are other crates, so they are built beside group 1, against the merged types.

Each group ends the same way: its tests were written first, with the removed volume worked by hand in the test; the contract suite passes over its kinds and was shown to fail on a planted fault for each new sort of cut; the pictures are drawn and looked at; `joinery-reviewer` reviews it; what the review finds is fixed or given a reason; `just check` passes; its joints are in a sample.

## Left out, and why

- **STEP export** stays parked (the user, 2026-12-25). The STEP crate still builds and its tests still pass; a round is written there as the 32-sided prism it is.
- **Accessories in STL and 3MF files.** The files carry the parts. Whether a dowel is a body in a file for a printer is a question for whoever uses those files.
- **Fit clearance** stays at zero in the model (ADR 0013).
- **Editing one setting on several joints at once.** Joining several parts makes several joints; each is then set on its own. Noted for the user's list of rough spots.
- **Joints on parts at a free angle**, as before (ADR 0013).
- **Hardware sizes in the stock catalogue.** A biscuit's size or a dowel's is a rule of its joint, written in the kind's module with its source, as a tenon's third is. The catalogue holds what parts are cut from.

## Checks at the end

`just check`, `just check-step`, `just deny`, `just flake-check`, `just check-lists`, `just check-model-files`, `just spike-step`; `kerf-cli validate --strict` on all four samples; the contract suite's count of cases; every library picture looked at; one review by `code-reviewer` of the whole diff. CI on the three systems once the user says the branch may be pushed.
