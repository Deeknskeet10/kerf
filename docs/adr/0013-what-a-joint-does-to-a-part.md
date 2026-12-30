# 0013. What a joint does to a part

Status: accepted on 2026-12-27, at the start of milestone 2. It closes the open questions of ADR 0002, makes ADR 0001 final, and settles items C1, C2, C3, C9, C12 and C13 of `docs/spec-risks.md`.

## Context

ADR 0002 fixed the rule for a tenon: the stored length is from shoulder to shoulder and the joint extends the end. It left open what happens when no part ends in a joint, when a joint houses an edge, and when two joints share an end. No crate owned the step from a document to its finished parts, and the app's view still worked a part's mesh out from its three sizes on the UI thread.

## Decision

### A joint never moves a part and never changes a stored size

- **Where the parts touch**, the joint may add wood past a face of a part: a tenon, a lap, a housed end. The stored face stays where it is, and is the shoulder. The wood past it is the part's **growth** at that face.
- **Where the parts pass through each other**, the joint only says which part keeps which share of the shared space. Nothing grows. A cross lap is this case, so it needs parts that already cross; parts that only touch are told to be moved into each other.
- **A part's blank is its stored box grown at each face** by the most any joint asks there. The blank's three sizes are what the cut list uses: the **length to cut**, and for a housed edge the width to cut. The properties panel shows the stored size and the size to cut wherever they differ.
- **Growth past an end is always possible.** Growth past an edge needs stock that can give the width: a joint that would make a part wider than its stock is a joint that does not fit, and says by how much. Nothing grows across the thickness.
- **Size notes are judged on the blank.** A shelf typed 1/4 in narrower than its board, and housed 1/4 in deep, is not ripped.

### The finished part

A joint's result for one part is: its growth at a face with the solids it **keeps** there, and the solids it **removes**. Each solid carries a label, such as "tenon" or "mortise", and is in the part's own frame.

**Finished part = (the stored box minus everything any joint removes), with everything any joint keeps.**

A joint keeps only past a face it grows, and what it removes is taken from the stored box alone, so the order of the joints does not matter, and two joints on one part do not spoil each other's work. (Amended during milestone 2. As first written, the kept wood was joined on before the removals were taken. A removal is cut a hair past any face it runs out through, so that the kernel never meets two faces in one plane, and so a groove that ran out through the end of a rail took a notch 1/64 in deep out of the root of the tenon on that end.) A joint works from the stored boxes of its parts and from nothing another joint did.

**Two growths at a corner keep the corner.** (Added on 2026-12-29, in milestone 4, after a door's panel came out with its four corners missing.) A panel drawn the size of a frame's opening is grown into a rail at its end by one joint and into a stile at its edge by another. Each joint keeps a strip past its own face, and the block where the two strips would cross is in neither. So: where two growths of one part, at two faces that share an edge, each keep a piece that covers the whole of its face (a box that spans the part's stored box across both of the face's own directions), the block between them is part of the part: as far out past the one face as the furthest such piece there reaches, as far past the other as the furthest such piece there reaches, and the part's whole stored size along the edge the two faces share. A growth that keeps less than its whole face, a tenon at an end or a tongue along an edge, gets no corner. The panel is then one block, as its blank is and as the cut list gives it. The order of the joints still does not matter. What the rule does not do: a tongue along the edge of a board that another joint makes longer does not run on along the added length; each joint still sees only the part as stored.

The corner has to have somewhere to go. The groove kind therefore runs a groove on past the housed part by its own depth where that part stops short of the grooved part's end (or out through the end, if the end is nearer), so that a stile's groove meets the rail's behind the rail's end, where a maker stops it. A dado still stops with its shelf.

**A removal that runs out through an end runs on.** (Added on 2026-12-29, in milestone 4, after a drawer's bottom was found running into the tail on the end of the drawer's side: the side's groove ran out through its stored end and stopped there, and the tail a half-blind dovetail grows past that end stood across it.) A housing that runs out through an end of a part runs on through whatever the part is grown by at that end, as the saw or the router does. A piece one joint removes that crosses the face of an end of the stored part, starting inside it and passing out through it, is carried on past that face to as far as the part grows there, and a hair more; and what it is carried on through is taken from every piece another joint keeps past that end. A removal that stops short of the end is left as it is, as is one that is neither a box nor a prism along the part's length; a joint's own pieces are never cut by its own removals.

This changes the sentence above. What a joint removes is taken from the stored box and, where it runs out through an end, from what other joints keep past that end. It holds for any removal, not only a groove: a mortise open at the end of a post runs on through a tenon grown on that end. The rule reads the stored box, every removal and every kept piece together, so the order of the joints still does not matter. It is for the two ends of a part's length and not for its edges. What it does not do: the other part of the second joint is not told. A rail's groove now notches the edge of the rail's tenon, and the mortise that takes that tenon is still cut for the whole of it, so a small space is left in the mortise where the groove passed, and nothing warns of it.

(Added on 2026-12-30, after the code review.) A corner block between two growths belongs to both of their joints and not to the one it happens to be filed under, so a removal carried on through an end cuts a corner whichever of the two joints made it; filed under one, the result turned on the order of the faces and of the joints. And one thing the corner rule still does not do: with growths that cover whole faces on all three axes, the block at the vertex where three strips would cross is left empty, because corners are made for pairs of faces only.

### Who works it out

- **`kerf-joints` owns the step from a document to its parts** (`derive`): each joint's state, each part's blank, growth, finished solid and labels. It is exact, uses no kernel and no float, and is quick enough to run on every change.
- **A joint sees its parts only in relation to each other**, never where they stand in the world. So moving or turning the whole assembly cannot change a result.
- **A mesh is worked out from a finished solid by `kerf-geom`'s kernel and kept under that solid.** Equal solids share one mesh, a part that only moved keeps its mesh, and a mesh that arrives after its solid has gone out of use is simply never asked for. `kerf-app` owns the thread this runs on; `kerf-cli` does it in line.
- **`kerf-render` is handed the meshes.** It does not depend on `kerf-joints`. A part it is given no mesh for is drawn as its stored box. A part whose solid the kernel could not work out is drawn as its blank with a mark, and the reason is shown.

### Parts that run into each other

One check over the whole project finds finished parts that share space: two tenons that meet inside a leg, or two parts standing in the same place with no joint between them. It uses the kernel, so it runs with the meshes. It replaces the box test `validate` used in milestone 1. A joint's own sizes never depend on it.

### A joint that does not fit

It stays in the document, cuts nothing, grows nothing, and gives its reason in shop words with the sizes that are off. A part with such a joint is flagged wherever its length to cut is shown, because that length has just lost a tenon. `kerf-cli validate` counts it as a warning.

### What a joint says about itself

A kind's remark on one joint has one of three levels. (The third was added during milestone 2, when the woodworking review found a miter and a solid panel each warning about something true of every such joint.)

- **Wrong.** The joint cannot be cut as it is set, and does not fit until that is put right.
- **Warning.** The joint is cut, and as it is set something may fail in the wood. A value the user can change, or a part they can move, puts it right. The joint is marked in the view, and `kerf-cli validate --strict` fails.
- **Note.** The joint is cut and nothing about it is wrong. It is what a woodworker would say to someone about to make it: a glued miter wants a spline. The joint is marked as one that fits, and `validate` prints it as a note.

A warning that is given on ordinary good work is a fault in the kind: it is a note, or it is nothing.

### Fit clearance

The model, the lists and the contract tests stay at zero clearance. Clearance is applied when a model is exported for a machine (STL and 3MF, milestone 3).

Room left for wood to move is not fit clearance. It is a size of the joint like any other: its kind declares it as a parameter and gives the empty space as a void, as it does for a mortise cut deeper than its tenon. A solid panel in a groove is the case.

## Consequences

- Removing a joint returns its parts to their stored sizes with nothing to undo by hand.
- A user who wants a housed panel sizes it to the opening and lets the joint add the rest. One who sized it to the full width is told how much to take off.
- Whether a part is in one piece is not read from a mesh (ADR 0003). A joint that would cut a part in two has to say so from its own arithmetic.
- Faces of parts at a free angle are not on the grid, so such parts cannot be joined until solids at a free angle exist.
- ADR 0001's names and frames are used as written, and its status is now accepted.
