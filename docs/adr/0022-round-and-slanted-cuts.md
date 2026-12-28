# 0022. Round cuts and slanted ones, on the grid

Status: accepted on 2026-12-28, at the start of milestone 4. It closes item 8 of `docs/milestone-0-plan.md`, section 2 ("No cylinder in the solid tree yet"). It adds to ADR 0014.

## Context

A dowel, a peg and a round tenon are round. A biscuit's slot is a slice of a disc. A pocket hole slants at about 15 degrees. Kerf's solids are boxes and prisms, a prism being a convex outline pushed along X, Y or Z, with every corner on the nanometre grid (ADR 0001). That is why two of the contract's checks are exact: a joint turned 24 ways or mirrored gives the same solids, to the nanometre, and a tenon's cheek and its mortise's wall are one plane, not two that nearly agree.

A true cylinder would be a third shape. A kernel meshes it into flat sides anyway, in its own frame, so a peg worked out in one part's frame and its hole in the other's would be two meshes that nearly agree. Milestone 0's kernel test cut its round holes as 32-sided prisms.

## Decision

- **A round is a prism with a regular outline of 32 corners**, each on the circle and then moved to the nearest whole nanometre. The moving is done so that the outline is the same when turned a quarter turn or mirrored in either axis through its centre. So a round turned or mirrored is the same round, and a peg and its hole are one outline.
- **One function in `kerf-geom` makes it**, and gives its area exactly, in whole square nanometres. A kind of joint never builds a round's outline itself. A slice of a round, for a biscuit and its slot, comes from the same place by the same rule.
- **Its size is the circle's.** A 3/8 in dowel is 3/8 in across corners and about 0.5% less across flats; its volume is about 0.64% under the true cylinder's. The lists print the circle's diameter.
- **A slanted hole is a slot with flat sides**: an outline on the plane it slants in, pushed across by the hole's width. Kerf draws where the pocket goes and how far in it reaches; it does not model the bit.
- **Nothing slants two ways.** A cut on a plane that is square to none of a part's three axes cannot be made, and a joint that needs one is not built (the plan's list says which).

### The contract (added to ADR 0014)

For a round, check 3's figure worked by hand is the outline's area times the length, with the area taken from `kerf-geom`. That function has its own test against the area of a regular 32-sided outline in a circle of radius r, 16 r² sin(π/16), to within the outline's length times one nanometre, which is the most that moving 32 corners by under a nanometre each can change it.

## Consequences

- No new shape reaches the kernels, the mirror, the measurements or the STEP crate.
- A STEP file holds a round as 32 flat sides. When STEP export is taken up again, a true cylinder can be added behind the same function, and no joint changes.
- At the sizes of joinery 32 sides read as round in the view. A round larger than a few inches would show its flats; nothing in milestone 4 is.
