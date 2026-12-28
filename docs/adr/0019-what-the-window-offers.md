# 0019. What the window offers, and the desktop's file chooser

Status: accepted on 2026-12-28, at the start of milestone 3A. The crate that speaks to the desktop's chooser is recorded at the end once it is built.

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

## Consequences

- Adding an action is one entry in the table and one place in each list that should show it. Forgetting the menu bar fails a test.
- The toolbar takes a row of the window, so the 3D view is that much shorter at the smallest window.
- Kerf's own dialog must stay tested, since it is what a desktop without a portal, Windows and macOS all get.
- The portal brings a D-Bus client into the Linux build. It is named by `kerf-app` only.
