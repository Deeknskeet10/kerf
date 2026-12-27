# 0002. Shoulder-to-shoulder and overall length

Status: accepted on 2026-12-23. The rule is the SPEC's own decision (section 2, "Length needs care"). The open questions below were closed by ADR 0013 on 2026-12-27.

## Context

A tenon makes a part longer than the length the user sees between its shoulders. A cut list that prints the visible length gives a board that is too short, and the mistake is found at the saw.

## Decision

- A part stores its **shoulder-to-shoulder length**. This is the length the user drags and types.
- Adding a joint never changes the stored length. A joint that needs wood past an end **extends that end** by a stated amount, zero or more.
- **Overall length = shoulder-to-shoulder length + the extension at the bottom end + the extension at the top end**, in whole nanometres. The cut list uses the overall length. The properties panel shows both.
- All three are `Length` values. No length is stored or added as a float.

Example, used as milestone 0's STEP test piece: a 2x4 that is 24 in between shoulders with a 1 in tenon on its top end is 25 in overall.

## Consequences

- Changing a joint parameter can change the board the user must buy, so the cut list must be derived again after any joint change.
- Removing a joint returns the part to its stored length with nothing to undo by hand.

## Open questions for milestone 2 (from the risk list)

- **C1.** The rule covers ends only. A cross half lap ends no part, and a groove or rabbet changes a width, not a length.
- **C2.** Two joints on one end: "stock minus the union of its joint cuts" makes each joint remove the other's tenon. The blank must be built from what each joint keeps past the end before anything is removed.
- **B5.** How a length is typed and shown (hyphens, feet, rounding to a fraction) is milestone 1 work and gets its own record.
