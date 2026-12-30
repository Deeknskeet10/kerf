# 0021. One kind under several names, and joining several parts at once

Status: accepted on 2026-12-28, at the start of milestone 4. It changes one line of ADR 0012: a panel in a frame is not a joint of five parts.

## Context

The SPEC's list for milestone 4 names the through dovetail and the half-blind dovetail, the pegged, the wedged and the tusked tenon, and the splined miter, and asks that every joint have a library picture. Each of these is a setting of a cut Kerf either has or is about to have: a half-blind dovetail is a dovetail whose sockets stop short, a pegged tenon is a tenon with a peg through it. Kumiki has one function for both dovetails and makes pegs and wedges options of its mortise and tenon. Making each a kind of its own would copy a module to change one value, and would make pegging a tenon that is already there a change of kind.

ADR 0012 expected the panel in a frame to be one joint of up to five parts, added in milestone 4. A joint of two parts is what the document, the file, `derive`, the contract suite, the chooser, the marks in the view and the properties panel all hold.

## Decision

### Named entries

- **A kind may give named entries** (`JointKind::variants`). An entry is a name a woodworker knows ("Half-blind dovetail"), a sentence about it, the settings that make it, and which of the kind's cases is its picture.
- **The chooser lists the kind and then its entries**, each with its own name and picture, and each said to fit or not as the parts stand. Choosing an entry makes a joint of the kind with those settings set.
- **The joint does not remember the entry.** It is a joint of its kind with some values set, like any other, and the user can change them. Nothing new is saved, so the project file's format does not change.
- **One kind where the cut is the same cut with a setting changed; a kind of its own where the layout differs.** A pegged tenon is an entry. A bridle is a kind.
- **The contract suite holds every entry**: its picture is one of the kind's cases and so passes every check, that case has exactly the entry's settings and no other (each one a parameter of the kind), and no two entries in the registry share a name.
- "Has a library picture" in the SPEC is read as: every kind and every entry has one.
- **A picture is laid out in one place.** (Added on 2026-12-28, after the code review found the rule written twice.) How a joint is laid out pulled apart for its picture, that is how far each part goes, where a piece that locks the joint stands, and the box the camera frames, is worked out by `kerf_joints::pulled_apart` and nowhere else. The window's chooser and `kerf-cli joint-library` mesh and draw what it lays out, so the picture in the library folder is the picture in the chooser, pixel for pixel. `kerf-render` cannot hold the rule, since it may not depend on `kerf-joints`; the drawing stays with each caller. `joint-shot` uses the same function with a distance of its own, and drawn together it keeps a wider frame on the joint's mark, because with nothing pulled the box where two thin boards meet is too small to frame a picture on. (Added on 2026-12-30.) A piece that locks the joint and stands wholly inside the other part's stored box, a wedge driven into a flared mortise beside the tenon it belongs to, is drawn with that other part, half its travel out: where it is driven in. Riding with its own part it was hidden behind the post. And "pixel for pixel" is held this far and no further: the shades and the size of a picture are constants in `kerf-render` that both callers name, and the loop that turns a laid-out joint into things to draw is written in each caller, each naming the other, because no crate both may depend on can hold it.
- **A setting's words may name the joint's two parts.** (Added on 2026-12-29, after three reviews found choices a hobbyist could not tell apart: "the first board joined", "the second".) In a parameter's label, its help and its choices' labels, `{first}` and `{second}` stand for the names of the joint's two parts, in the order of its meeting. `kerf_joints::naming` fills them in and nothing else does; the contract suite refuses any other brace. A kind uses them where a choice is between its two parts ("Tongue on: Left board, Right board") and nowhere else; the choice is the bare name, with no word before it that the label already says. The words stay fixed text in the kind's declaration, so a new joint still needs no change in the window.

### A joint keeps two parts

- **A panel in a frame is a groove joint with each member of the frame.** The groove of milestone 2 already houses a panel's edge and leaves it room to move.
- **Several parts can be joined at once.** With more than two parts selected, the chooser offers each kind and entry with the number of meetings among the selected parts that it fits and that have no joint yet. Choosing one makes all of those joints in one step that undoes as one. A panel and its four frame members take two choices: the groove for the panel's four edges, and a frame joint for the four corners. (Found on 2026-12-28 when joining several was built: in a door frame whose stiles run past its rails, the panel stops short of each stile's ends, so the groove along a stile is a stopped groove, which the groove of milestone 2 refuses. The four edges are grooved by one choice once the stopped groove of this milestone's group 3 is in; until then that choice fits the two rails only and says why.)

## Consequences

- A five-part meeting can still be added later; nothing here is in its way. What is given up until then is one panel of settings for a panel's four grooves: each groove is a joint and is set on its own.
- The bench's eight tenons are one choice instead of eight.
- A file written by this Kerf opens in the last one, unless it uses a kind the last one does not have; such a joint is kept, cuts nothing and says why (ADR 0012).
- An entry's name is not in the file, so it can be reworded freely. A kind's key and its settings' keys cannot (ADR 0012).
