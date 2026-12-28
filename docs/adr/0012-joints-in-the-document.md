# 0012. Joints in the document

Status: accepted on 2026-12-27, at the start of milestone 2. It settles items C4 and C5 of `docs/spec-risks.md`, and the user's decision of 2026-12-23 on item B3.

## Context

The SPEC says a joint is "a joint type, the parts and faces it connects, and its parameters", with references by stable IDs and named faces. Three things were open. If how two parts meet is worked out again on every recompute, a small move can quietly turn a corner into a butt. The SPEC does not say whether a default size is copied into a joint or stays tied to its parts. And the user decided that a joint does not hold its parts together: "if they left click the joint, it selects all joined pieces to be moved, if they only left click a single part of the joint it only selects that part".

`kerf-core` holds the document and may depend on no other crate, so it cannot know what a mortise is. `kerf-joints` knows, and may not be depended on by `kerf-io`'s writer for the meaning of a file.

## Decision

- **A joint is a plain record in `kerf-core`**: its number, the key of its kind (`mortise-and-tenon`), the number of that kind's rules, how its parts meet, and the settings the user gave. `kerf-core` checks only what it can know: the parts exist and differ, no two joints join the same parts, keys are sound text, lengths are within the document's limits. Whether the kind exists, the settings mean anything and the parts really meet that way is `kerf-joints`' to say, each time the project is worked out.
- **Faces have names** (`Face`): right, left, front, back, top and bottom, as ADR 0001 gives them. They are written in the file. On screen a face is described by what it does ("the end that meets Leg 1", "the far side"), not by these names: which side a woodworker would call the front is still ADR 0001's open question.
- **How the parts meet is stored, not detected again** (`Meeting`). Detection proposes it when the joint is made. After that the joint is checked against it, and when the parts no longer stand that way the joint says so and cuts nothing. The app offers to fit the joint again, which replaces the stored meeting in one step that can be undone. There are five ways for two parts to meet:
  - **Butt**: an end or an edge of one part against a face of the other.
  - **Corner**: a butt where the receiving part ends at the joint too. Its end is named.
  - **Cross**: the parts pass through each other. For each, the face its share is cut from is named.
  - **Splice**: end to end.
  - **Edge to edge**: side by side along the grain.

  Panel in frame, the SPEC's sixth, joins up to five parts and is added with its joint in milestone 4. (Changed on 2026-12-28 by ADR 0021: a joint keeps two parts, a panel is grooved into each member of its frame, and several parts can be joined at once.)
- **Each setting is worked out or set.** A joint stores only the values the user set (`Setting`). Every other parameter is worked out from the parts each time, so a tenon follows its rail when the rail is made thinner. A value is one of five kinds, fixed now from the milestone 4 list so that a new joint needs no new interface: a length, a count, yes or no, one of a list of choices, and a slope.
- **A kind's rules have a number, stored in each joint.** A kind that later changes how it works a value out raises its number and keeps the old rule for joints that carry the old one. So a new Kerf cannot change an old project behind the user's back.
- **Defaults are rounded on a stated grid and never depend on the display units.** The grid is 1/16 in unless a kind says otherwise.
- **Three commands**: add a joint, remove a joint, replace a joint by another with the same number. Changing one setting is a replacement. A part that a joint names cannot be removed; removing a part with its joints is one `All`.
- **A locked layer holds its joints.** A command that adds, removes or replaces a joint is refused when one of its parts is in a locked layer. Moving a free part still changes the cut it makes in a locked one: that cut is worked out, not stored.
- **A joint constrains nothing.** Moving or resizing a part never moves another. What moves is what is selected. A joint is something the user can click in the view, and clicking it selects the parts it joins.
- **A corner is where the parts stand, not what the joint stores.** The end of one part against a named side of another is one stored relation: whether it is at a corner is worked out from where the parts stand each time, by the rule that finds a meeting in the first place, so lengthening a part keeps its joints. Which parts and which faces meet is still never guessed again. (Added during milestone 2: as first built, lengthening a leg made every joint at its top stop fitting until it was fitted again by hand.)
- **The project file is format 2.** It adds a `[[joint]]` table for each joint. A format 1 file has no joints, so the step from 1 to 2 changes nothing in it, and a format 1 file that does hold a joint is refused. It is written back as format 2. Format 1 files are kept under `kerf-io`'s tests, each with a test that opens it: a small one, and the sample workbench as it shipped with milestone 1.

## Consequences

- A file that names a kind this Kerf does not know still opens. The joint is kept, cuts nothing and says why.
- A file can hold a meeting that the parts do not have. That is a joint that does not fit, not a file that does not open.
- Kerf's own messages carry part numbers and lengths as values, not as text, so one message can be shown in either unit system and with the parts' present names.
- Swapping which part gets the tenon is a replacement of the meeting, and can change both lengths to cut.
