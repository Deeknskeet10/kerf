# 0010. The project file, saving and recovery

Status: accepted on 2026-12-26, at the start of milestone 1.

## Context

The SPEC asks for a project file that is versioned, human-readable text with migrations, so that it works with git and old files keep opening. It also asks for autosave with crash recovery. Milestone 1's check is that a document saved and reopened is identical, and that switching units back and forth leaves the file unchanged apart from the setting. Milestone 0 deferred the format on purpose: a format, once files exist, can only change with a migration.

## Decision

- **A project is one TOML file with the extension `.kerf`.** TOML is already used for the catalogue, reads well in a diff, and has one obvious spelling for a list of tables.
- **The first key is `kerf`, the format's number, starting at 1.** A reader refuses a number higher than it knows with a message that says a newer Kerf wrote the file. A lower number is brought up to date by one function per step before anything else reads it. A change to what the file holds raises the number and adds a step, with a test that opens a file of the old number.
- **`kerf-io` owns the layout.** It has its own tables for the file and turns them into `kerf-core` values through `Document::new`, so a file that breaks a rule of the model is refused with that rule's message. `kerf-core` has no serialisation code.
- **A length is written as text that is exact and does not depend on the project's units** (`Length`'s `Display`): inches with a fraction when the length is on the 1/64 in grid, millimetres otherwise. So `28 1/2 in` and `724 mm` can sit in one file, and changing the units setting changes one line.
- **An angle is written in degrees as a decimal with at most six places**, which is exact for millionths of a degree.
- **The same document always gives the same bytes.** Lists are written in the document's order, keys in a fixed order, and a value is left out only where the model has nothing to say (a part with no size of its own, a part with no free turn).
- **Unknown keys are refused**, not skipped: a file with a misspelt key should not open as if the key were absent.
- **Saving writes beside the target and moves the result into place**, the method `kerf-cli` uses since milestone 0. A crash during a save leaves the old file whole. `kerf-io` owns that code from now on.
- **Autosave goes to the user's state folder, not beside the project**, so a synced or shared project folder is not filled with churn. While a document has changes that are not saved, a copy is written there at most once a minute, with a small note of where the project lives. Saving, or closing without changes, removes the copy. A copy found at start-up means the last run ended badly, and the app offers to open it or discard it.
- **The file's MIME type is `application/x-kerf`**, installed with the desktop entry so a file manager opens a project in Kerf.

## Consequences

- A project file can be read, diffed and merged by hand. Two people changing different parts make changes to different lines.
- Every part's sizes are in the file as the user's intent (a length, a stock's key), never as a mesh.
- The format's number is a promise. From the first released file, any change needs a migration and a kept sample of the old form.
- Recovery depends on the state folder. Where the system gives none, the app runs without autosave and says so once.

## A side that comes within a range (2026-12-26)

A woodworking review of milestone 1 found that a sheet measured at 3/4 in was called "thicker than its stock", because the catalogue gave a plywood sheet the least thickness its standard allows as if it were its one thickness. The model gained a third kind of side (ADR 0008), and a stock in a project file writes it as a small table with both ends, the least first, in the style of the table a free side already has:

    thickness = { least = "18.65 mm", most = "19.45 mm" }

A table is one kind or the other, told apart by the key only one of them has (`suggested` or `least`). A table with both keys, or with neither, is refused and not read as the nearer kind. A range with no `most` is refused for that key. A range whose least is above its most reads and is then refused by the model's own rule, like any other stock that is not in order.

**The format's number stays 1.** No file has been released, so the promise above has not started to run. The change only adds a form: every file of format 1 written before it still opens, and the kept sample of format 1 in `kerf-io`'s tests is unchanged and still read byte for byte. A Kerf built before this change refuses a file that holds a range, with a message that names the line. From the first release on, a change of this kind raises the number.

## What a save keeps and makes sure of (2026-12-26)

Two things were found in review of "writes beside the target and moves the result into place", and both are done on systems of the Unix kind only.

- **The new file has the permissions of the file it replaces.** A save used to give the file what the system gives any new file, so a project kept readable by its owner alone became readable by everyone. The file written beside the target now has the target's permissions from its first moment. The set-user, set-group and sticky bits are not carried over. Where the target is a link, the link is replaced as before, and the new file gets what any new file gets.
- **After the move, the folder is written through to the disk**, so that a save that was reported outlasts a power cut. **If the folder cannot be written through, the save is still reported as done.** By then the file is in place, and the only error a save has says "cannot write", which would be false and would leave the app holding a document as not saved. What is not known in that case is whether the move would outlast a power cut, and the worst that follows is the old file, whole, which is what every save risked before.

## Format 3: the saw and a rough thickness (2026-12-27)

Milestone 3 lays parts out on boards with room for the blade, and counts hardwood on the thickness it is sold by. Both are in the document now (ADR 0008's `Contents::saw` and `Stock::rough_thickness`), and the file holds them. This is the first change made after the promise above began to run, so the number went up.

- **The settings gain two keys, written always, straight after `default_species`**: `saw_kerf = "1/8 in"`, a length written as every length is, and `allow_saw_kerf = true`. A file of format 3 that lacks either is refused for the missing key, not read as the saw a new project starts with.
- **A `[[stock]]` gains `rough_thickness`, straight after `thickness`, and only where the stock has one.**
- **A kerf is read sign and all, and the document's own rule judges it**: from nothing to 1 in. A kerf outside that is refused in the document's words, with the line of `saw_kerf`. A rough thickness thinner than the stock is refused by the document's rule for stock, as other stock rules are.
- **The step from format 2 gives the file the saw a new project starts with**, 1/8 in and allowed for, and changes nothing else. A stock in a file of format 2 has no rough thickness and keeps none: the file holds the project's own copy of its stock, and the catalogue of today is not read into it.
- **A file of format 1 or 2 that holds a key of format 3 is refused for that key**, with its line and the format it came with. No Kerf wrote such a file. This is what the step from format 1 already does for a joint, and it keeps the rule that a key the file's format does not know is refused.
- **`samples/workbench.kerf` as it stood in format 2 is kept as `crates/kerf-io/tests/files/workbench-format-2.kerf`**, with a test that opens it as today's sample. The two files of format 1 are unchanged and still open.

## Format 4: a part's group (2026-12-28)

Milestone 3A lets parts be grouped, and a group is stored on the part (ADR 0018). The file holds it, so the number went up.

- **A `[[part]]` gains `group`, straight after `layer`, and only where the part is in one.** It is a whole number, and any whole number the document can hold, 0 included, as every other number in the file is.
- **A group that is not a whole number of that size is refused in Kerf's own words**, with its line.
- **The step from format 3 changes nothing.** A file of format 3 has no groups.
- **A file of format 1, 2 or 3 that holds a `group` is refused for that key**, with its line and the format it came with, as a key of format 3 is in an older file.
- **The two samples as they stood in format 3 are kept** as `crates/kerf-io/tests/files/workbench-format-3.kerf` and `reference-bench-format-3.kerf`, each with a test that opens it as today's sample. The samples were written again by Kerf's own writer, and only their first line changed.
