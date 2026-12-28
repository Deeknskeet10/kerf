# Kerf specification

Version facts here were checked on 2026-12-23. Recheck them before pinning.

## 1. What the user can do

The test of version 1: a woodworker who has never used CAD builds a simple workbench (four legs, aprons, stretchers, a plywood top) in under 30 minutes, with real joints, and leaves with a correct cut list and shopping list.

**Place stock.** A searchable library panel lists real stock by its common name: 2x4, 1x6, 4x4, 3/4 plywood. The user drags an item into the 3D view, a ghost follows the pointer and snaps, and dropping it creates a part.

**Size it.** Dragging an end handle or typing a value changes the length. The cross-section stays locked to the stock. Ripping, planing or cutting a panel to size is a separate, explicit action, because it is a real shop operation that the cut list must show. Length fields accept `28 1/2`, `28.5"`, `2' 4 1/2"`, `724mm`, and simple arithmetic such as `96/3 - 1/8`.

**Position it.** Parts snap end to face, face to face, flush edge to edge, and to centres. The active snap is always shown. Typing during a drag sets an exact distance. Rotation snaps to 90 degrees by default, with free angles available.

**Join it.** The user selects two parts and opens the joint tool. The app works out how the parts meet and offers only the joints that fit, with a picture and a sensible default size for each. The joint previews live as its parameters change, stays editable after it is applied, and recomputes when either part moves or changes size. If a joint no longer fits, it stays in the document, is marked with a plain-language reason, and cuts nothing.

**Choose the wood.** Every part has a wood species, separate from its size, so a project can mix a walnut top with maple legs. The user sets a project default, then changes it per part, selection or layer. The 3D view shows the species, and every list totals each one separately.

**Work in inches or metric.** A project setting switches all display and input between fractional inches, decimal inches and millimetres at any time. Switching changes how sizes are shown, never the model. A typed unit always wins, so `724mm` works in an inch project.

**Take it apart on screen.** Parts are organised into named layers, such as Carcass, Face frame, Doors and Drawers, or Base, Shelf and Top. Each layer can be shown, ghosted, hidden or locked. The user can reorder layers, step through them one at a time to see how the piece is built, and pull them apart with an explode slider.

**Take it to the shop.** Cut list, shopping list, cutting layout, dimensioned part drawings, and an exploded view. Lists can cover the whole project, chosen layers or the current selection.

**Take it elsewhere.** Export the cut list as CSV or PDF, and the model as STEP so another CAD program can open it as real solids.

**Always available.** Unlimited undo and redo, autosave with crash recovery, duplicate, mirror, linear array, groups, hide, isolate, X-ray view, and measuring.

## 2. Domain model

- **Stock**: a catalogue entry with nominal name, actual cross-section, available lengths or sheet size, category, grain direction, and source.
- **Species**: a wood type such as red oak, walnut or SPF, with an appearance and a source for any physical data. Stock says which species it is sold in, but the user can override this.
- **Layer**: a named, ordered set of parts with a display state. Each part is in exactly one layer. Layers affect display and list filtering only, never geometry or joints. A joint may connect parts in different layers.
- **Part**: a piece cut from stock. It has a stable ID, name, stock reference, species, layer, length, placement, and shop operations such as a rip. The local Z axis runs along the grain from bottom to top. Named faces and ends follow from this, as in Kumiki.
- **Arrangement**: how two or more parts meet: butt, corner, cross, splice, edge to edge, or panel in frame. It is detected from geometry, and the user can correct it.
- **Joint**: a joint type, the parts and faces it connects, and its parameters. References use stable IDs and named faces, never mesh indices.
- **Joint result**: derived for each part. It holds the volume to remove, any change to the part's end, accessories (pegs, dowels, splines, wedges, screws), the direction it assembles in, and diagnostics.
- **Finished part**: stock minus the union of its joint cuts. Derived and cached, never saved.

**Length needs care.** A tenon makes a part longer than its visible shoulder-to-shoulder length. The model must distinguish the two, the properties panel must show both, and the cut list must use the overall length. Decided: when a joint is added, the shoulder-to-shoulder length stays fixed and the joint extends the end of the part. Record this as an ADR.

## 3. Joint engine

Each joint is one self-contained module, registered in one place, that implements a trait with these responsibilities:

1. State which arrangements it accepts, and explain a rejection.
2. Declare typed parameters with units, ranges, help text and groups. The UI is generated from this.
3. Derive defaults from the stock sizes.
4. Validate, returning errors and warnings in shop language: "The mortise leaves 1/8 in of wood on the far side."
5. Compute the joint result.

**Every joint must pass one shared contract test suite**, run over a range of stock sizes and parameters:

- Finished parts do not overlap: their intersection volume is zero within tolerance.
- With zero clearance, there are no unintended gaps between mating surfaces.
- Removed volume matches a hand-derived formula for at least one configuration.
- Every result is a valid closed solid.
- The parts separate along the declared assembly direction without colliding.
- Moving and rotating the whole assembly does not change the result.
- Save, load and recompute gives the same result.

**Fit clearance** is a project setting that a joint can override. It defaults to zero in the model.

### Joint coverage

| Milestone | Joints |
| --- | --- |
| 2 | Butt, miter, rabbet, dado and groove, half lap (corner, cross, splice), mortise and tenon (blind and through) |
| 4, furniture and casework | Box (finger) joint, through and half-blind dovetail, sliding dovetail, tongue and groove, bridle, splined miter, dowel, pocket screw, biscuit, loose tenon, panel in groove |
| 4, timber and Japanese | Drop-in dovetail, housed joints, pegged, wedged and tusked tenons, scarf joints, gooseneck and dovetail splices, nuki, then the remaining entries in Kumiki's `joints/INDEX.md` |

Kumiki centres on timber framing. It has no pocket screw or biscuit joint, and its dado and rabbet functions carry a `practice` label, so design those from woodworking references instead of porting them. It calls the bridle joint "tongue and fork".

## 4. Stock catalogue

Use versioned data files (TOML or RON) with a schema test. Users can add their own stock from the app, saved in their config directory. A project embeds the stock it uses, so it opens the same on another machine.

- **Softwood boards, dimension lumber and timbers**: take actual sizes from Table 3 of the American Softwood Lumber Standard, PS 20-25 (https://www.nist.gov/document/ps-20-25-final), dry sizes. The nominal to actual rule is not uniform. For example, nominal 6 is 5 1/2 but nominal 8 is 7 1/4, and large timbers use their own deductions. Read the table; do not apply a formula.
- **Hardwood**: quarter sizes (4/4 to 16/4), rough and surfaced, random width and length.
- **Sheet goods**: plywood, MDF, hardboard and OSB. Actual plywood thickness varies by product, so store nominal and actual separately and let the user enter a measured thickness for a project.
- **Dowels, square stock, and metric sizes** in their own files.
- **Species** in their own file, covering common North American hardwoods, softwoods and sheet-good faces. Users can add their own.

## 5. Architecture

Crates and dependency rules are in `AGENTS.md`.

| Concern | Choice | Reason |
| --- | --- | --- |
| Language | Rust | One toolchain for Linux, Windows and macOS, and a good fit for Nix |
| UI | egui with eframe on wgpu | Native, no web view, shares a GPU device with the 3D view, testable with `egui_kittest` |
| Booleans | Manifold (the `manifold3d` crate) behind a trait, `boolmesh` as a second kernel in tests | See below and ADR 0003 |
| Project file | Versioned, human-readable text with migrations | Works with git, and old files keep opening |

**Boolean kernel.** Decided by the user on 2026-12-23 (ADR 0003): Manifold, through the `manifold3d` crate, is the default kernel if it passes milestone 0's test, and `boolmesh` is the second kernel for that comparison. Both libraries were tried on one 2x4 with 8 successive cuts, including flush faces and finger slots. Both gave the exact volume within rounding, in under 5 ms. `boolmesh` is pure Rust, so it needs no C++ build. `manifold3d` wraps the mature C++ library, and its build normally clones source from the network, which a Nix sandbox blocks. So the flake builds Manifold itself and sets `MANIFOLD3D_LIB_DIR`; the library's version must match the crate's exactly. One test does not prove robustness, so milestone 0 repeats it with many random cuts.

**Known version traps**

- egui 0.38 uses wgpu 30, while the newest wgpu is 31. Use the version egui re-exports.
- `transform-gizmo-egui` 0.11 targets egui 0.36. Woodworking needs only a few constrained handles, so plan to write them.

**Meshes are not exact surfaces.** Triangle booleans cover display, cut lists, STL and 3MF. STEP export needs a boundary-representation kernel such as OpenCASCADE. Keep the joint cuts as a tree of simple solids, not only as triangles, and have the STEP exporter rebuild each part from that tree.

**STEP export** is the route into other CAD programs. STL and 3MF carry only triangles, which are awkward to edit elsewhere. Put it in its own crate, `kerf-step`, so the heavy dependency stays out of the rest of the app and can be switched off at build time. Decided by the user on 2026-12-23 (ADR 0004): `kerf-step` holds a small C++ shim of our own over OpenCASCADE, which comes from a Nix input. `cadrum` (MIT, wraps OpenCASCADE) was evaluated on paper and rejected, because it cannot name a part or check that a solid is valid. Each part becomes a separate, named solid in its assembled position. The file carries shape, not Kerf's joints or parameters, and the export dialog says so.

**Performance targets**, on a mid-range desktop with a 200-part, 300-joint project: 60 frames per second while orbiting, under 50 ms from a parameter change to the updated joint, under 2 seconds to open. Recompute only what a change affects.

**Platforms.** Linux on Wayland and X11 is the supported target. CI also builds and tests on Windows and macOS from milestone 0, so portability never becomes a rewrite. Keep paths, file dialogs and shortcuts behind platform-neutral crates.

**Nix.** The flake provides `packages.default`, `apps.default`, `devShells.default` and `checks`. winit and wgpu load Wayland, X11, xkbcommon and Vulkan libraries at run time, so the package must wrap the binary with them. Test the built package itself, not only `cargo run`. Install a desktop entry, an icon and the project file's MIME type.

## 6. Milestones

Each milestone ends with a working app and all earlier checks still passing.

### 0. Foundation and risk spikes
Git repository, workspace, flake, `just` commands, CI on three systems, licence, and first ADRs. Spikes: random booleans compared between both kernels, a jointed 2x4 written to STEP from a Nix build, a wgpu scene inside an egui panel, and offscreen rendering in CI with a software Vulkan driver.

**Done when** `nix build` output starts on NixOS and shows a lit, orbitable 2x4; `just shot` produces the same view with no display; at least 1,000 seeded random cut sequences agree between kernels, or the failures are reported; FreeCAD opens the STEP file as a valid solid with the right volume; CI passes on all three systems.

### 1. Place and size
Library panel, drag and drop, snapping, length handles and fields, inch and metric display, species, layers with show, ghost, hide and lock, move and rotate, selection, undo and redo, save, load, autosave.

**Done when** an automated UI test drags out a 2x4, sets its length to 28 1/2 in, snaps a second to it, undoes and redoes all of it, saves, reopens, and gets an identical document. Switching units back and forth leaves the saved file unchanged apart from the setting. Hiding a layer hides exactly its parts. The simple workbench can be built from unjoined parts.

### 2. Joint engine
Arrangement detection, joint trait and registry, generated parameter panel, live preview, contract test suite, and the milestone 2 joints.

**Done when** every joint passes the contract suite; changing a leg's length updates its joints; an impossible joint explains itself; and adding one more joint changes only its own module, its tests and the registry.

### 3. Shop output
Cut list grouped by species, stock and identical parts, with quantity, finished size, layer and part names. Shopping list with totals for each species, in pieces for dimension lumber, board feet for hardwood, and sheets for panels. A one-dimensional cutting layout with configurable saw kerf and available lengths. The saw kerf is the width of the blade, a project setting with a default of 1/8 in and a switch: on, the layout allows one blade width for every cut; off, it allows none, for a woodworker who allows for the blade at the saw by cutting on the waste side of the line (added by the user on 2026-12-24). The setting never changes a part's finished size. Cut list and shopping list export to CSV and printable PDF. Model export to STEP, STL and 3MF.

**Done when** a hand-calculated reference project matches exactly, including tenon lengths, kerf (with the allowance on and with it off) and a total for each species in a mixed-wood design; no layout exceeds its board or mixes species; CSV opens correctly in a spreadsheet in both unit systems; and FreeCAD opens the STEP export with every part named, in place and the right volume.

### 3A. Interface rework
Added by the user on 2026-12-27: "lets ensure we have a milestone for UI/UX rework, adding quick action buttons for example". It is numbered 3A so that the later milestones keep the numbers other documents use. It comes after milestone 3 because by then placing, joining and shop output all exist, and one pass can cover them together. The user gave the go-ahead on 2026-12-28 without changing the first draft of this list; the plan (`docs/milestone-3a-plan.md`) then added the rest of section 1's "always available" list and moved four items of shop data to milestone 5. At its end, on 2026-12-28, the user kept those four items in milestone 5 and held their own list back until they have used Kerf for a while: each item on it is fixed or given a milestone when it comes.

- Quick-action buttons: a toolbar for the tools and commands used most (join, measure, duplicate, mirror, array, turn, delete, undo and redo, group, hide and isolate, the view), each with a picture, its name and its shortcut on hover.
- A right-click menu on a part, a joint, a layer and the empty view.
- The desktop's own file chooser where one is available, with Kerf's in-window dialog as the fallback.
- Mirror, linear array, groups, hide, isolate, the X-ray view and measuring, from section 1's "always available" list.
- The rough spots listed in each milestone's result document under "Smaller", and the user's own list from using the app.

**Done when** every action that works on the selection can be reached from a button or the right-click menu as well as from the menu bar; an automated UI test builds the section 1 workbench by pointer alone; and each item on the user's own list is fixed or given a milestone.

### 4. Joint breadth
The milestone 4 joints, in small groups, each reviewed by `joinery-reviewer`. The closed list of joints is in `docs/milestone-4-plan.md`, written on 2026-12-28 for the user to change: it says which of "the remaining entries in Kumiki's `joints/INDEX.md`" are built and why the others are not. A joint brings its dowels, screws and pegs with it, and the lists name them (ADR 0020). A joint a woodworker knows by its own name may be a named entry of a kind, and a panel is joined to its frame member by member (ADR 0021).

**Done when** every joint passes the contract suite, has a library picture, and appears in a sample project.

### 5. Panels and presentation
Sheet layout that respects grain and kerf, exploded view by layer and by assembly direction, stepping through layers in build order, dimensioned part drawings, material appearance.

Placed here by the milestone 3A plan on 2026-12-28, and kept here by the user the same day: stock added by the user, lengths for the stock that lists none, a note when a slightly smaller part would save a board or a sheet, and a waste allowance for hardwood that the user sets.

**Done when** the workbench test in section 1 passes from start to finish.

### 6. Release
Nixpkgs-ready package, Flatpak or AppImage, Windows and macOS artifacts marked experimental, user guide, contributor guide that walks through adding a joint and a stock size, and three sample projects.

**Done when** a new contributor can add a joint by following the guide alone.

## 7. Not in version 1

Structural or load analysis, CNC toolpaths, photorealistic rendering, freeform or curved modelling, cloud sync, collaboration, a plugin system, importing models from other CAD programs, and STEP files that keep editable joints. Do not add extension points for these beyond what this document already asks for.
