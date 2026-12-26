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
