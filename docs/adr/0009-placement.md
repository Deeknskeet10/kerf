# 0009. Where a part stands

Status: accepted on 2026-12-26, at the start of milestone 1. It settles item B2 of `docs/spec-risks.md` and the line in milestone 0's result that no exact type says where a part stands.

## Context

The SPEC gives a part a placement and no type for it, and asks for rotation that snaps to 90 degrees "with free angles available". If a facing is stored as floats, a quarter turn is not exact, and two parts that should be square to each other are tilted by a rounding error. That is where mesh booleans fail, and it would also make "snap, save, reopen, identical" a matter of luck.

## Decision

- **A placement is an origin and an orientation.** The origin is the world position of the part's own origin (the centre of its bottom end, ADR 0001), in whole nanometres.
- **A part square to the world has one of 24 facings**, stored as the world direction of each of its axes. Turning by a quarter turn is exact, and four of them give the same value back.
- **Any other angle is a list of turns about world axes**, applied after the square facing, each a whole number of millionths of a degree. No matrix and no float is stored.
- **One form.** Quarter turns are always folded into the square part, and two turns in a row about one axis are added. A quarter turn that follows a free turn is moved in front of it by carrying the free turn onto the axis the quarter turn sends it to.
- **`kerf-geom` turns an orientation into a matrix** when a mesh is placed. For a square facing the matrix holds only 0, 1 and -1.
- **Turning about a point is exact only for quarter turns** (`Placement::quarter_turned`). A free turn about a point needs a sine and a cosine, so `kerf-geom` works out the new origin and rounds it to the nanometre, and the command stores the result.
- **A part's world box is exact only while it stands square.** Snapping and the contact test work in whole nanometres on such boxes. In milestone 1 a part at a free angle can be placed, moved, turned and typed to an exact place, but it does not snap and nothing snaps to it.

## Consequences

- A project built with quarter turns holds no rounding at all, however many times parts are turned.
- Two orientations that turn a part the same way can be written differently (a list of turns about different axes is not unique). They are compared as written.
- Snapping to a part at a free angle waits for the free-angle shape that ADR 0001 defers to the first joint that needs one.
- A mirrored copy is still not decided (risk B9). A `Square` is always a turn, never a mirror image.

## Snapping, as built (2026-12-26)

- **A drag is always snapped from where the pointer puts the part, never from the last snapped place.** `snap_move` works on each axis by itself, so with several parts near, or one part and the ground, a snap on one axis can bring a second snap on another axis into reach. Snapping the answer again could then move the part a second time. The app never does that: every pointer move starts again from the unsnapped place, so the part follows the pointer and does not creep. Two tests in `crates/kerf-geom/src/snap.rs` pin the cases.
- **A dragged end face snaps to faces only**, not to a centre and not to the ground.
