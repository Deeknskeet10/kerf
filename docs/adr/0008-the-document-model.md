# 0008. The document model, commands and the sizing rule

Status: accepted on 2026-12-26, at the start of milestone 1. It settles items B1, B6 and B7 of `docs/spec-risks.md` and the open points of ADR 0006.

## Context

Milestone 1 fixes the project file, so what a project holds has to be decided first. Three things were open. The SPEC locks a part's section to its stock, which fits a 2x4 and nothing else: a plywood part has no width until it is cut. The user decided on 2026-12-23: "Lets allow fixed and free dimensions, if we know the value lets set it, otherwise allow the user to set and allow the user to override if necessary". The SPEC names three places a part's species can come from and no order. And a project must open the same on another machine, so it cannot lean on that machine's catalogue.

## Decision

- **The types live in `kerf-core`.** `Stock`, `Species`, `Part`, `Layer` and `Placement` are plain values there. `kerf-catalog` only fills in `Stock` and `Species` from its data files, and `kerf-io` only reads and writes them.
- **A document is always sound.** `Document::new` checks every rule (listed at `Contents`) and refuses contents that break one. After that a document changes only through `Document::apply` with a `Command`.
- **A command says what the document is to hold, and returns the command that undoes it.** A drag is one command with the place the part ends at. A refused command changes nothing. `Command::All` does several as one step, all or none.
- **An `Editor` holds the document and its history.** Every state has a number, and undo brings the number back with the state. A cache of derived geometry is keyed by that number, and "changed since saved" compares two numbers.
- **Each side of a stock's section is fixed or free.** A fixed side has a size and a part takes it. A free side is set on each part, starts at a suggested size, and may have a most (the width of a sheet). Length is always the part's own.
- **A part may carry its own size on a fixed side.** That is the override the user asked for. Nothing else is stored: a part narrower than its stock is ripped, one thinner is planed, and `size_notes` works that out, so the cut list can show the operation and it cannot disagree with the size. A part larger than its stock is allowed and noted.
- **A size measured for every piece is changed on the project's copy of the stock** (`Command::ReplaceStock`), and every part that takes the stock's size follows.
- **A project keeps a copy of each stock and species it uses.** Placing a part brings them in if they are missing. A copy stays until it is removed, so a measured size is not lost when the last part using it is deleted.
- **Species belongs to the part and is decided once, when the part is made:** the project's usual species if the stock is sold in it or names none, otherwise the first the stock names. Changing the usual species affects new parts only. "Per selection" and "per layer" are commands over several parts.
- **A locked layer is enforced by the commands**, not by the tools: a command that would change, add, remove or move a part of a locked layer is refused. Commands on the layer itself are not.
- **Layer visibility and the units setting are part of the document** and change through commands like anything else, so they are saved and can be undone.
- **A part's number is one more than the highest in use.** It is unique among the parts that exist and never changes. A number can come back after its part is deleted, but only for a new part: history is one line, so a deleted part can only return by undoing everything after it.

## Consequences

- No float and no mesh is stored, and `kerf-core` still depends on no other crate. It has no serialisation code either: the file layout is `kerf-io`'s.
- "Rip" and "plane" are not commands. The user sets a width, and the app says what that means in the shop.
- Undoing a visibility change is a step like any other. If that proves a nuisance, the fix is in the app (not recording such steps), not in the model.
- Milestone 2's joints add commands and a list to `Contents`. Removing a part will then also remove its joints in one `All`.

## Numbers at the top of the range (2026-12-26)

A part's or a layer's number may be anything 64 bits hold, and a file written by hand may use the largest. A new number is one more than the highest in use; when that does not exist, it is the lowest number from 1 that is free. A number above 9,223,372,036,854,775,807 is written into the project file as it is. Kerf reads it back, but a strict TOML tool may refuse the file. Kerf itself never makes such a number, so this is left as it is.

## A side that comes within a range (2026-12-26)

"Fixed or free" left out stock that is sold by one name and made anywhere between two sizes. A sheet of 3/4 plywood is the case: PS 1-22 lets a sanded panel measure from 18.65 mm to 19.45 mm, nobody chooses which, and nobody planes it. Held as fixed at the least, a sheet measured at 3/4 in was reported as thicker than its stock. So a side is now one of three kinds, and the third is a range with a least and a most (`Dimension::Range`).

- A part that takes such a side as it comes (`Sizing::Stock`) is drawn at the least, until the user measures the piece and gives the part that size.
- A size of the part's own from the least to the most, both included, is the stock as it comes and has no note. Above the most it is larger than the stock, said against the most. Below the least it is "thinner (or narrower) than the stock is made", and never "planed" or "ripped": the app cannot know that a thinner sheet was made thinner in the shop.
- A stock is in order when 0 < least <= most. The two may be equal.

The project file writes the kind as a small table (ADR 0010), and the catalogue gives it to every sheet from the two columns of its row (ADR 0006).
