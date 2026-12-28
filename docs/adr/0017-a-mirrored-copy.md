# 0017. A mirrored copy

Status: accepted on 2026-12-28, at the start of milestone 3A. It settles item B9 of `docs/spec-risks.md`, which ADR 0001 and ADR 0009 left open until mirror was scheduled.

## Context

The SPEC lists mirror among what is always available. A woodworker builds one end of a bench, a leg with its rails and their joints, and wants the other end as its mirror image.

A placement is an origin and a turn (ADR 0009): one of 24 facings, then turns about world axes. A mirror image is not a turn. There were two ways to store one. A reflected placement keeps every face name true to the wood, but every consumer must then accept a transform that is not a turn: the kernel, the renderer, the snapping, the STEP shim, which refuses one today. A turned copy needs no new kind of placement, and the names of two faces change.

Every part is a box cut from stock, standing with its own origin at the centre of its bottom end. A box is its own mirror image. So the mirror image of a part is the same box, turned.

## Decision

- **A mirrored copy is a part with an ordinary placement.** No placement is ever a mirror image, as before.
- **The mirror is a plane square to a world axis**, at a whole number of nanometres along it. The copy's origin is the origin's reflection, which is exact.
- **The copy's own X is turned over.** Its facing is the reflection of the original's three axes with the X axis negated, which is again one of the 24 facings. Its Z, the grain, and its Y are the reflections of the original's, so the bottom end of the copy is the image of the bottom end of the original.
- **Free turns reflect exactly.** A turn about the axis the mirror is square to keeps its angle. A turn about either other axis has its angle negated. Both are whole millionths of a degree about a world axis, as ADR 0009 stores them.
- **Right and left change names; the other four faces keep theirs.** `Face::mirrored` says so in one place, and a joint's stored meeting is carried over through it.
- **Each kind of joint says how its settings reflect.** `JointKind` gains one method with a default that keeps every setting as it is. A kind with a setting measured along a part's own X, or one that names a side, overrides it. So a new joint still changes only its module, its tests and the registry.
- **The contract suite gains a clause** (ADR 0014): for every case of every kind, the mirrored copy of the two parts and their joint, worked out, gives each part the mirror image of the shape the original gives it. The suite compares the solids, not the settings.
- **Mirror makes copies.** The joints among the copied parts are copied with them, as Duplicate copies them. A joint to a part that is not copied is not copied. There is no "mirror in place".
- **Widths and thicknesses are untouched.** A part's sizes, wood, layer and name are the original's.

## Consequences

- The kernel, the renderer, the snapping and the STEP shim are unchanged: they never see a mirror image.
- A copy's right face is the image of the original's left face. On screen a face is described by what it does (ADR 0012), so the user does not meet the change of name.
- If a part ever gains a feature that is not symmetric across its own X, a shop operation that names one edge, it must say how it reflects, as a joint's settings do.
- A kind whose settings reflect wrongly fails the contract suite, not the user's project.
