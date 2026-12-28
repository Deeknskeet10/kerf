# 0017. A mirrored copy

Status: accepted on 2026-12-28, at the start of milestone 3A, and amended the same day while it was built: the copy's own Z is turned over, not its own X as first written (see the last section). It settles item B9 of `docs/spec-risks.md`, which ADR 0001 and ADR 0009 left open until mirror was scheduled.

## Context

The SPEC lists mirror among what is always available. A woodworker builds one end of a bench, a leg with its rails and their joints, and wants the other end as its mirror image.

A placement is an origin and a turn (ADR 0009): one of 24 facings, then turns about world axes. A mirror image is not a turn. There were two ways to store one. A reflected placement keeps every face name true to the wood, but every consumer must then accept a transform that is not a turn: the kernel, the renderer, the snapping, the STEP shim, which refuses one today. A turned copy needs no new kind of placement, and the names of two faces change.

Every part is a box cut from stock. A box is its own mirror image. So the mirror image of a part is the same box, turned.

## Decision

- **A mirrored copy is a part with an ordinary placement.** No placement is ever a mirror image, as before.
- **The mirror is a plane square to a world axis**, at a whole number of nanometres along it.
- **The copy's own Z is turned over.** Its facing is the reflection of the original's three axes with the Z axis negated, which is again one of the 24 facings. Its own X and Y are the reflections of the original's.
- **The copy's origin is the image of the centre of the original's top end**, so the bottom end of the copy is the image of the top end of the original. For a part that stands square this is exact. For a part at a free angle the top end is not on the nanometre grid, so `kerf-geom` works it out and rounds it to the nanometre, as it does for a free turn about a point (ADR 0009).
- **Free turns reflect exactly.** A turn about the axis the mirror is square to keeps its angle. A turn about either other axis has its angle negated. Both are whole millionths of a degree about a world axis, as ADR 0009 stores them.
- **Top and bottom change names; the four sides keep theirs.** `Face::mirrored` says so in one place, and a joint's stored meeting is carried over through it.
- **Each kind of joint says how its settings reflect.** `JointKind` gains one method with a default that keeps every setting as it is. A kind with a setting measured along a part's own Z other than from an end the meeting names, or one with a handedness, overrides it. So a new joint still changes only its module, its tests and the registry.
- **The contract suite gains a clause** (ADR 0014): for every case of every kind, the mirrored copy of the two parts and their joint, worked out, gives each part the mirror image of the shape the original gives it. The suite compares the solids, not the settings.
- **Mirror makes copies.** The joints among the copied parts are copied with them, as Duplicate copies them. A joint to a part that is not copied is not copied. There is no "mirror in place".
- **Widths and thicknesses are untouched.** A part's sizes, wood, layer and name are the original's.

## Consequences

- The kernel, the renderer, the snapping and the STEP shim are unchanged: they never see a mirror image.
- A copy's top end is the image of the original's bottom end. On screen a face is described by what it does (ADR 0012), so the user does not meet the change of name.
- The user would have met it another way: the mirrored copy of an upright leg stands on its top end, so a length typed for it would have grown it down through the floor while its original grew up. So **a length typed in the Properties panel keeps the part's lowest corner where it is**, the corner the panel shows, for every part that stands square: a part whose own Z points along a negative world axis is moved back by the difference, in the same undo step. This is the window's rule, in `kerf-app`'s session; `Command::SetLength` still keeps the origin, and each end handle still moves the end that is pulled. A part at a free angle keeps its origin, as before. The same rule mends a part the user has turned over by hand. (Added 2026-12-28; the woodworking review found the fault.)
- A choice a joint makes by the name of an end, where nothing else decides, can land at the other end on a copy made new: the end a corner is taken at when both ends are level, and the end tried first when a joint is detected. The joints a mirror copies are carried over exactly (see Ties); a joint made afresh on a mirrored part in one of those symmetric stands is a sound joint at either end.
- A shop operation that names one edge or one side, a rip or a groove, needs no rule to reflect: the copy's sides are the images of the original's sides of the same name. One that names an end follows `Face::mirrored`.
- A kind whose settings reflect wrongly fails the contract suite, not the user's project.
- The mirrored copy of a part at a free angle can stand up to a nanometre from the true image. Joints are worked out between parts that stand square, so no joint sees it.

## Why Z and not X (amended 2026-12-28)

As first written, the copy's own X was turned over and its origin was the plain reflection of the original's. That was wrong for half of all sizes.

A part's section is centred on its origin, and its origin is on the nanometre grid. A width that is an odd number of nanometres cannot be centred on a grid point: `kerf-geom` gives the odd half nanometre to the high side. Any size with an odd number of 64ths of an inch is odd in nanometres. Turn the copy's own X over and that half nanometre lands on the other side, so the copy's box is one nanometre from the mirror image, and a joint that fitted the original did not fit the copy. Shifting the origin by a nanometre mends the box and not the joints: a tenon centred across an odd thickness has the same half nanometre.

A part's length is not centred on anything. It runs from the origin, a whole number of nanometres. Turning Z over and standing the copy on the image of the original's top end is exact for every size, and everything a joint centres across a part's section is carried across unchanged.

The first form was built and tested in `kerf-core` (round K1) before the contract's new clause ran it over odd sizes and failed. Nothing outside `kerf-core` had used it.

## Ties (added 2026-12-28)

Two stands are symmetric, and in each a joint has to pick a side by name. The mirror swaps the names top and bottom, so a choice made by name on the copy lands on the wrong side. The copy has to be told which way the original went.

- **A butt that stands at a corner with both ends of the other part level.** The corner is taken at the top. The copy stores a corner at the image of that end, where the original stores a butt. A stored corner's end is used only while that end is level (ADR 0012), so wherever the parts are moved afterwards the two are worked out alike. This is why `kerf_joints::mirrored` takes the document: it has to see how the original stands.
- **A mortise and tenon whose rail is exactly midway along the post, with a set-back the user has set.** The set-back is measured from the edge of the rail nearer an end of the post, and midway neither is. The kind has a yes/no setting, "Set back from the other edge", which applies only in that stand and is shown only there. Off is the rule there has always been. The mirror turns it over on the copy, whether or not it applies at the time, so the copy stays the image if the parts are moved midway or a set-back is set later.
- **With the set-back worked out, a midway tenon is centred by the rail's own sides**, as it is across the rail's thickness, and the switch neither applies nor shows. The odd half nanometre goes to the rail's own high side, which is its image on the copy, so this stand crosses a mirror with no setting. (As first built on 2026-12-28 the switch showed whenever the rail was midway. With a centred tenon it moved nothing a woodworker could see, and a switch that does nothing reads as broken. The woodworking review found it.)
- **The copy of a midway joint therefore stores a value the user did not set**, which ADR 0012 otherwise never does. It is on the panel where it applies, its help says that a mirrored copy has it the opposite way to its original, and "Work out" there takes it off again.
- **A parameter can say that it is shown only where it applies** (`Param::only_where_it_applies`). Every other parameter is shown always and greyed where it does not apply, as before.
- **Left as it is:** the words a miter gives when it refuses a rail as wide as the other part is long can name the other end on the copy. A joint that is refused cuts nothing.

A rail centred on a leg is an ordinary design, and the first form of the clause had no such case. The suite's cases now hold both stands, with a tie across the post's grain as well, and the clause runs over 348 mirrored cases.

Two rules that are older than the mirror changed with it, for parts that were never mirrored:

- A joint that stores a corner at the bottom end, between parts that stand level with both ends, is worked out at the bottom, the end it was made at. Before, it was worked out at the top. Kerf could write such a file: join a rail at the foot of a leg, then shorten the leg to the rail's width.
- A mortise and tenon whose rail is exactly midway, with the set-back worked out and a rail an odd number of nanometres wider than its tenon, has its tenon one nanometre from where it was, when the rail's own high side is towards the post's top. No size the panel or a list shows changes, so the kind's rules number stays 1.
