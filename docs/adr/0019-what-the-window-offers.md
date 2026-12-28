# 0019. What the window offers, and the desktop's file chooser

Status: accepted on 2026-12-28, at the start of milestone 3A. The crate that speaks to the desktop's chooser, and what the building changed, are under "As built".

## Context

Until milestone 3A an action could be reached from the menu bar, from its shortcut and, for some, from a button in the Properties panel. Each place wrote its own words and its own rule for when the entry was offered, and two had already drifted: the Edit menu said "Delete the joint" where the panel said "Remove joint". Turning a part, giving it a wood and moving it to a layer were in the panel and not in any menu.

Milestone 3A adds a toolbar and right-click menus. Its test is that every action that works on the selection can be reached from a button or the right-click menu as well as from the menu bar. With three more places to write each entry, that test could only be kept by hand.

The file dialog is Kerf's own, drawn in the window (milestone 1). It is behind an interface with one implementer. It knows nothing of the desktop's bookmarks, recent files or network folders.

## Decision

### One table

- **Everything the window offers to do is named once, as an `Offer`**: its words, a sentence that says what it does, its picture, its shortcut, whether it can be done now and if not why, whether it is a switch that is on, what it acts on, and the `Action` it asks for.
- **The menu bar, the toolbar, the right-click menus and the Properties panel's buttons are lists of offers.** None writes an entry's words, shortcut or rule itself. A shortcut is taken from the same table.
- **The milestone's test is a test of the lists**: every offer that acts on the selection is in the menu bar, and in the toolbar or the part's right-click menu. A second test works each toolbar button and each right-click entry with the pointer.
- **An offer that cannot be done is still shown**, greyed, and says why when the pointer rests on it.
- **Pictures are drawn by Kerf**, as lines in the window's own text colour, not taken from an icon font or a set of files. Half of them, a joint, a quarter turn about one axis, a mirror image, exist in no general set, and a mixed set looks mixed. They need no dependency and no licence notice.
- **A picture never stands alone.** Every button has its name, its shortcut and its sentence on hover and for a screen reader, and whether a switch is on is shown by its shape as well as its colour.

### The view's right button

- **A right click opens a menu; a right drag still slides the view.** On a part that is not selected, the click selects it first, so the menu always acts on what is seen to be selected.

### Reaching everything with the pointer

- **Join can be asked for before the parts are chosen.** With two parts selected it opens the chooser, as before. Otherwise it asks for the two parts in turn, in the status line, and opens the chooser when the second is clicked.
- **A switch on the toolbar makes every click add to the selection or take from it**, as holding Shift does.

### The desktop's file chooser

- **On Linux, Kerf asks the desktop for its chooser through the XDG desktop portal**, the one interface that GNOME, KDE and the wlroots desktops all answer.
- **Kerf's own dialog stays, as the fallback.** If the portal cannot be reached, or does not answer the request, the same request opens Kerf's dialog and the rest of the session uses it. Cancelling the desktop's chooser is not a failure and opens nothing.
- **The window stays live while the desktop's chooser is open**: the request runs off the UI thread, and the app treats it as it treats its own open dialog.
- **Windows and macOS keep Kerf's own dialog** until milestone 6 gives them a build that is tried by hand.
- **The tests use Kerf's own dialog**, and a test of the desktop's chooser speaks to a stand-in portal on a private bus, never to the user's desktop.

## As built (added 2026-12-28)

### The desktop's file chooser

- **The crate is `ashpd`, pinned to 0.13.13**, with its `async-io` and `file_chooser` features and no others, for Linux only, named by `kerf-app` only. It is pure Rust over the `zbus` 5 that egui's accessibility support already brings, so it adds one crate and nothing to the package's run path. `ashpd` 0.14 needs `zbus` 6 and would bring a second `zbus`: `deny.toml` holds `zbus` to one version, so the two move together when egui moves. `rfd` was turned down: its portal backend cannot tell a cancel from a failure, starts `zenity` by itself on a failure, and cannot be handed a bus for a test.
- **Three answers, not two.** A file; a close (the Cancel button, the portal's code 1, and its code 2, which the GTK and GNOME choosers also send when their window is closed); or a failure (no bus, no portal, no file chooser on it, a call that does not answer in time, the portal leaving the bus, an answer that is not a file on this computer). A close ends the request and nothing else. A failure opens Kerf's own dialog on the same request. A refusal by the desktop's own lockdown ends the request with the desktop's words and opens nothing.
- **"Use Kerf's own file dialog" is a switch in the File menu**, the window's state like X-ray: not saved. A failure turns it on and says so; the user can turn it off to try the desktop's chooser again without starting Kerf again, and on if a desktop's chooser misbehaves in a way Kerf cannot see. `--own-file-dialog` starts Kerf with its own dialog.
- **While the desktop's chooser is open** Kerf shows a card that says so, since the chooser can open behind the window. The card's button turns the switch on and opens Kerf's own dialog; Escape stops waiting for this request only.
- **Kerf adds the file's extension when the chosen name lacks it**, and then asks about replacing a file of the new name itself, because the desktop's chooser asked only about the name it saw. A name chosen with its extension is not asked about twice.
- **No parent window is passed**, so the desktop's chooser is not tied to Kerf's window. Passing one on Wayland needs unsafe code, which the workspace denies.
- **Only the stand-in has been spoken to.** No test may open a chooser on the user's desktop, so the first real portal Kerf meets is the user's. What the GNOME and KDE choosers do about extensions and replacing was read, not run; Kerf's own rule above does not depend on either.

### What the pointer-only test added

- **Lift is a switch**, beside "Select several". Lifting a part off the ground while dragging needed Shift held, so the workbench could not be built by pointer alone.
- **A greyed entry's key does nothing** and the status line gives the entry's reason, so a shortcut and its button can never disagree.
- **Mirror's three entries name their axis** ("Mirror along X"). Words such as "to the left" are false as soon as the view is turned.

## Consequences

- Adding an action is one entry in the table and one place in each list that should show it. Forgetting the menu bar fails a test.
- The toolbar takes a row of the window, so the 3D view is that much shorter at the smallest window.
- Kerf's own dialog must stay tested, since it is what a desktop without a portal, Windows and macOS all get.
- The portal brings a D-Bus client into the Linux build. It is named by `kerf-app` only.
