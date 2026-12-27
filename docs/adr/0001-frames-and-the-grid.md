# 0001. Frames, face names and the nanometre grid

Status: accepted on 2026-12-23. It was provisional until the first joint; ADR 0013 made it final on 2026-12-27, with the names and frames as written here.

## Context

Every joint, snap and cut list refers to the faces and ends of a part. Those references must survive save and load, a move, and a change of size, so they cannot be mesh indices (SPEC section 2). Lengths are whole nanometres (`AGENTS.md`), and booleans are done in floating-point millimetres, where faces that should coincide but differ by a rounding error are the usual cause of bad results.

Kumiki, the reference for the joint model, uses a frame that the SPEC asks Kerf to follow.

## Decision

- **World:** right-handed, Z up.
- **Part frame:** the origin is at the centre of the bottom end. +Z runs along the grain from the bottom end to the top end. +X runs across the width and +Y across the thickness.
- **Face names**, as in Kumiki: `Right` is +X, `Left` is -X, `Front` is +Y, `Back` is -Y, `Top` is the end at +Z, `Bottom` is the end at Z = 0.
- **Grid rule:** every face of an unjoined part lies on a whole nanometre. Across the width and the thickness the low face is at `-(size div 2)` and the high face at `low + size`. A size that is an odd number of nanometres is therefore off centre by half a nanometre, and both faces stay exact. This is the common case: 1/64 in is 396,875 nm, an odd number.
- **Solids** are a tree of simple shapes with whole-nanometre corners: an axis-aligned box, and a convex outline pushed along one axis. A 45 degree miter and a dovetail slope are exact in that form. A shape at a free angle is not, and is added when a joint first needs one.
- **Floats:** `kerf-geom` converts a tree to floating-point millimetres in one function. A part is evaluated in its own frame, where its faces are exact, and placed in the world afterwards.

## Consequences

- Two parts of the same stock have bit-identical faces in their own frames, whatever their length.
- The centre of a part with an odd size is not on the grid. Code that needs "the centre" must say which side it rounds to, or work with the two faces.
- How a mirrored copy is stored is not decided here (risk list B9). It is decided when mirror is scheduled.
- A joint between parts at a free angle to each other needs the free-angle shape, which does not exist yet.

## Open question, before any face is labelled on screen (milestone 1)

In a right-handed frame with Z up, someone looking at a part's `Front` face has its `Right` face on their left. The names are the part's own left and right, as with a person facing you. Milestone 0's first lit picture showed this: in the home view, which looks from the front-right-above, `Right` is drawn on the left of `Front`. Kumiki uses the names this way and the SPEC asks Kerf to follow it, so nothing changes now. A woodworker reading a label may expect the other meaning, so the user decides before labels are shown: keep Kumiki's names, or swap which side is called `Front`.
