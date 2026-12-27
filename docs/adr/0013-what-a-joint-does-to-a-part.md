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

**Finished part = (the stored box, with everything any joint keeps) minus (everything any joint removes).**

A joint keeps only past a face it grows and removes only inside the stored box, so the order of the joints does not matter, and two joints on one end do not cut off each other's tenons. A joint works from the stored boxes of its parts and from nothing another joint did.

### Who works it out

- **`kerf-joints` owns the step from a document to its parts** (`derive`): each joint's state, each part's blank, growth, finished solid and labels. It is exact, uses no kernel and no float, and is quick enough to run on every change.
- **A joint sees its parts only in relation to each other**, never where they stand in the world. So moving or turning the whole assembly cannot change a result.
- **A mesh is worked out from a finished solid by `kerf-geom`'s kernel and kept under that solid.** Equal solids share one mesh, a part that only moved keeps its mesh, and a mesh that arrives after its solid has gone out of use is simply never asked for. `kerf-app` owns the thread this runs on; `kerf-cli` does it in line.
- **`kerf-render` is handed the meshes.** It does not depend on `kerf-joints`. A part it is given no mesh for is drawn as its stored box. A part whose solid the kernel could not work out is drawn as its blank with a mark, and the reason is shown.

### Parts that run into each other

One check over the whole project finds finished parts that share space: two tenons that meet inside a leg, or two parts standing in the same place with no joint between them. It uses the kernel, so it runs with the meshes. It replaces the box test `validate` used in milestone 1. A joint's own sizes never depend on it.

### A joint that does not fit

It stays in the document, cuts nothing, grows nothing, and gives its reason in shop words with the sizes that are off. A part with such a joint is flagged wherever its length to cut is shown, because that length has just lost a tenon. `kerf-cli validate` counts it as a warning.

### Fit clearance

The model, the lists and the contract tests stay at zero clearance. Clearance is applied when a model is exported for a machine (STL and 3MF, milestone 3).

## Consequences

- Removing a joint returns its parts to their stored sizes with nothing to undo by hand.
- A user who wants a housed panel sizes it to the opening and lets the joint add the rest. One who sized it to the full width is told how much to take off.
- Whether a part is in one piece is not read from a mesh (ADR 0003). A joint that would cut a part in two has to say so from its own arithmetic.
- Faces of parts at a free angle are not on the grid, so such parts cannot be joined until solids at a free angle exist.
- ADR 0001's names and frames are used as written, and its status is now accepted.
