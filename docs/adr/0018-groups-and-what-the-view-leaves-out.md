# 0018. Groups, and what the view leaves out

Status: accepted on 2026-12-28, at the start of milestone 3A.

## Context

The SPEC lists groups, hide, isolate and the X-ray view among what is always available, and says nothing of what each is. Layers already name sets of parts for showing and for the lists, and a joint already lets the user select what it joins. A group has to earn its place beside them: it is for parts that are moved and copied together and are not all joined, such as a drawer, or one end of a bench before its rails exist.

Hide, isolate and X-ray are ways of looking. A layer's "hidden" is part of the project, because it is how a piece is taken apart on screen and it filters the lists. Whether a single part is out of the way for the moment is not.

## Decision

### Groups

- **A group is a set of parts that are selected together.** Nothing more: it has no name, no size, no joint, and no place in the lists.
- **It is stored on the part**: `Part::group` is `None` or a `GroupId`. A part is in at most one group, by construction. There is no record for a group itself, so there is no empty group to clean up.
- **One command, `SetGroup`**, sets or clears one part's group. Grouping the selection is one `All` that gives every selected part the same new number; ungrouping clears it. Both are one undo step.
- **Groups do not nest.** Grouping parts that are already in groups puts them all in one new group.
- **A click on a part of a group selects the whole group.** A click on a part of a group that is already wholly selected selects that part alone, so one part of a group can be reached with the pointer and no key. A member that cannot be picked, because its layer is hidden or the view leaves it out, is left out of the selection. A member in a locked layer is selected with the rest, as any locked part can be picked: the group then does not move or change until the layer is unlocked, and Kerf says which part holds it, while a second click still reaches one unlocked part alone. (As first written this line left locked members out "as everywhere", which was not how a locked part behaves anywhere else, and would have let a group be pulled apart by a drag. The code review found the difference; corrected 2026-12-28.)
- **Copies of grouped parts are grouped among themselves**, with a new number, never with their originals. Duplicate, mirror and array all follow this.
- **A layer and a group are independent.** A group may hold parts of several layers.
- **The project file is format 4.** A `[[part]]` gains an optional `group`. A format 3 file has none, so the step from 3 to 4 changes nothing in it, and a format 3 file that does hold one is refused. Format 3 files are kept under `kerf-io`'s tests, each with a test that opens it.

### What the view leaves out

- **Hide, isolate, the X-ray view and whether the joints' marks are drawn are the window's, not the project's.** They are not saved, they are not undo steps, and they never change a list, a file or a part.
- **A hidden part cannot be picked and leaves the selection.** While any part is hidden or the view is isolated, the status line says how many parts are out of sight and offers to show them all, so that no part is lost from view without a way back in sight.
- **Opening or starting a project shows everything again.**

## Consequences

- A group of one part can exist after its other parts are deleted. It behaves as a part with no group, and grouping or ungrouping tidies it.
- A group cannot be named or listed. If that is wanted later it is a `[[group]]` table and a format step, not a change to how parts are stored.
- Layers stay the only saved way to hide wood, and the only thing that filters the lists.
