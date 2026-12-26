# 0007. The viewport: one renderer, linear light, which adapter draws, and the image rule

Status: accepted on 2026-12-24, after milestone 0's render test (plan section 6C) and app test (section 6D). The packaged start-up checks ran on 2026-12-25 and their results are below.

## Context

The app's 3D view and the command line's `shot` must show the same picture, or a picture checked without a window says nothing about the app. Three facts shaped how:

- egui-wgpu 0.38.1 shows a texture made by the caller only if its format is `Rgba8Unorm`.
- Anti-aliasing averages the samples of a pixel. Averaging encoded bytes is wrong: a white edge that half covers a black pixel comes out at 128 of 255 where 187 is right. The first probe did this.
- Machines differ. A Nix sandbox has a software Vulkan driver and nothing else; a desktop may have Vulkan, OpenGL, both, or a software Vulkan driver beside a GPU that only has OpenGL.

## Decision

- **One drawing path.** `kerf_render::SceneRenderer` draws into a texture on a device the caller owns. The app uses it on the device it shares with egui; `render_offscreen` finds an adapter itself, uses the same renderer and returns pixels. `render_offscreen` names no GPU type, so `kerf-cli` needs none.
- **A camera is plain numbers** (target, distance, yaw, pitch, field of view across the picture's shorter side), and nearest and farthest depths are worked out by the renderer. The home view looks from the front-right-above: yaw 60, pitch 30, field of view 35 degrees.
- **One light, fixed to the camera**, plus an ambient share, worked in linear light: direction (1, 4, 8) / 9 in the camera's frame (right, up, towards the viewer), ambient 0.3, direct 0.7. Part colour sRGB (230, 205, 160) on a background of (32, 36, 40).
- **Colour is averaged in linear light and encoded once.** The scene is drawn at 4 samples into an sRGB attachment and resolved by the GPU; a second full-screen pass writes the encoded bytes into the caller's `Rgba8Unorm` target. Two cheaper routes were rejected: a view of the target in another format is not supported by wgpu's OpenGL backend, and a copy between an sRGB and a plain texture is not certain on OpenGL ES.
- **The graphics library chooses the adapter, the way eframe does**: Vulkan, Metal, Direct3D 12 and OpenGL are offered, `WGPU_BACKEND` and `WGPU_POWER_PREF` are honoured, and wgpu's own order decides. That order is hardware before software and, among equals, Vulkan before OpenGL. The app and the command line therefore agree without code of ours.
- **A check that must run on the software Vulkan driver sets two variables**: `VK_DRIVER_FILES` to the flake's driver manifest and `WGPU_BACKEND=vulkan`. With only the first, a machine with a GPU draws through the GPU's OpenGL driver, and the adapter test fails with a message that says so. The `render` flake check is the one exception: it sets the first alone, as the plan words it ("only the driver manifest set"). The sandbox has no OpenGL driver, so the software driver is the only adapter there, and the check fails on the backend it reads back if that ever stops being true.
- **Image rule.** A comparison against a committed image happens only in Linux flake checks on the flake's software driver, where two runs give the same bytes. Every image test inside `just check` compares two renders made in one process on one device, so it holds on Windows and macOS too. A committed reference image is replaced only with the user's go-ahead.

## Consequences

- One more full-size texture and one more pass per picture: about 5 ms at 1280 x 720 on the software driver.
- A machine whose GPU has only an OpenGL driver draws on its GPU, not on a software Vulkan driver. The price is the second variable in every software-Vulkan check.
- `draw` on a lost device may return without an error: wgpu 30 reports a lost device through the device's one callback and not through error scopes. Reading the pixels back does fail, so `render_offscreen` cannot return a picture from a lost device. The app owns its device and must set that callback itself, or its view goes stale without a word. One case is outside our reach: a device that is lost during the wait for the pixels makes wgpu 30 panic inside `Device::poll` before Kerf is told, so `render_offscreen` cannot turn that into an error. The headless picture is where Kerf itself waits in this way.
- With one light fixed to the camera, a face that is seen nearly edge-on can get the ambient share only: within 27 degrees of edge-on when it points down the picture, within 8 degrees when it points left. Two parts with parallel faces merge into one shade where they overlap. Outlines, in milestone 1, are the cure for both.
- OpenGL ES has not been run. Desktop OpenGL gives the same bytes as Vulkan on the same GPU.

## Result of the render test

On 2026-12-24, at commit `0f7f8af`, the renderer's 46 tests pass on an Intel GPU through Vulkan and through OpenGL, on Mesa's software Vulkan driver in the dev shell and in the Nix sandbox, on Direct3D 12's software adapter (Windows CI) and on Apple's Metal device (macOS CI).

- **Lit, by the plan's rule.** In the home view the three visible faces of a box come out at 187, 166 and 135 of 255 against 187.4, 165.8 and 134.5 by hand, in the order of the light's angle to each (34, 58 and 80 degrees). The pairs are 21 and 31 apart, where the rule asks for 8, and all lie between 16 and 250.
- **Linear light.** A half-covered white pixel reads 187 against 187.5 by hand. The planted fault, averaging bytes, reads 128 and fails the test. Averaging as light is what the drivers tested do (Mesa's Intel driver through Vulkan and OpenGL, and Mesa's software Vulkan driver), not something wgpu promises: a driver may average the stored bytes. That test draws through the real pipeline, so it fails on such a driver, and the fix would then be to average in a shader of our own.
- **The finishing pass changes no byte**: 0 of 921,600 pixels differ from the adapter's own encoding.
- **Depth and anti-aliasing**: each has a planted fault that its test catches.
- **Repeatable**: two sandbox builds give the same bytes.
- **Time**: about 0.1 s for a 1280 x 720 picture on the software driver, start-up included, against a limit of 10 s.

## Result of the app test

On 2026-12-24, at commit `1b28c12`, the app's 47 tests pass on an Intel GPU through Vulkan and through OpenGL, and on Mesa's software Vulkan driver in the dev shell and in the Nix sandbox. The packaged start-up checks under X11 and Wayland are in the last section.

What the app does:

- **The view is a texture in the central panel.** `SceneRenderer` draws into a texture on the device egui draws the window with, sized in physical pixels, and egui shows it. It is drawn again only when the view has turned or the panel has changed size.
- **A drag turns the camera half a degree a pixel**, in egui points: right and left change the yaw, up and down the pitch, which stops at 89 degrees either way. The target and the distance do not change. The arrow keys turn it 15 degrees a press, Home returns to the opening view, and Escape gives up a drag.
- **The app saves a picture of its own window** through egui's screenshot (`--picture-before`, `--drag`, `--picture-after`). Nothing looks at the desktop or at another window.
- **`--exit-after-frames N`** closes the window once N frames have been shown and every picture asked for is saved. The first version closed at frame N whatever was pending, and on a loaded machine the second picture arrived after frame 30.
- **A lost device and an unwaited-for device error stop the app** with one line and exit status 1. The app sets both of the device's callbacks, because wgpu's own answers are silence and a panic.

What the tests measured, the same on all three drivers unless said:

- **Orbitable, by the plan's rule.** A drag of (60, 20) pixels changes the window by a mean of 3.5 of 255, where the rule asks for at least 2. Dragging back restores it exactly, where the rule allows 1.
- **The same view as `shot`.** The texture the app shows and `render_offscreen` on the same adapter in the same process differ by a mean of 0 of 255, with no pixel more than 4 apart, at 1 and at 1.5 pixels a point, in the home view and after a drag. The rule allows a mean of 1 and 1% of pixels.
- **Repaints only on change.** At rest, five frames in a row ask for no further frame and the scene is not drawn again. A pointer move, an arrow key and a new window size each draw it once.
- **Planted faults**, each caught by its own test: a blank view, a drag that turns nothing, and a view that turns without being drawn again.
- **By hand, in this machine's Wayland session (niri) and through XWayland:** `--exit-after-frames 30` exits 0 in about a second with a window on show, and its error output holds none of "panicked", "Found no drivers" and "cannot open shared object". The two pictures of the window show the board in the home view and then turned with more of its top showing. I looked at both.

What to know:

- **A window the compositor does not show gets no frames.** eframe 0.38.1 draws nothing while the compositor withholds frame callbacks. With the session locked, niri allowed about one frame a second, and 30 frames took 29 s. The app has no time limit of its own, so a start-up check sets one from outside.
- **The three phrases the plan greps for do not appear when a library is missing.** Run from the dev shell with libraries taken off the search path, the app exits 1 with a line of its own ("The wayland library could not be loaded", "no graphics driver could make a surface"). Without the Vulkan loader alone it draws through OpenGL and says nothing. So a start-up check must read the exit status, and which adapter drew.
- **The demo board stands on end**, because a part's length runs along its own Z axis and the demo part has no placement. Placements come with the document in milestone 1.
- **Windows and macOS.** The CI run on commit `51e43e7` ran the app's tests and `just shot` on both, and both passed. The two pictures are the same file, byte for byte, and show the board as the Linux picture does. I looked at both.

## Result of the packaged start-up checks

On 2026-12-25 the flake gained two checks that start the packaged app in the Nix sandbox with nothing in its environment but a display and the software driver's manifest: `start-x11` under Xvfb, and `start-wayland` under cage on wlroots' headless backend. Each holds one run of `kerf --exit-after-frames 30` to the plan's rule and to what the app test found a check must also read.

- **Both pass.** Under X11 the app exits 0 after about 1.8 s and under Wayland after about 1.7 s, on a busy machine. Each prints `kerf: showed 31 frames, drawn by llvmpipe (LLVM 21.1.8, 256 bits), backend Vulkan, type Cpu, driver llvmpipe, Mesa 26.3.2 (LLVM 21.1.8)` and nothing on its error output.
- **What a run must show:** exit status 0 within 60 seconds; exactly one line on standard output, of the form above, with at least 30 frames and `backend Vulkan, type Cpu`; and none of "panicked", "Found no drivers" and "cannot open shared object" on the error output.
- **Each check keeps the app's two pictures of its window**, before and after a drag, as `before.png` and `after.png` in its output. They are compared with nothing committed; the check asks only that both are PNG files and that they differ. I looked at all four: the board in the home view, then turned with more of its top showing.
- **The pictures are 1280 x 800 under X11 and 1280 x 685 under the test compositor.** cage gives the window its one output of 1280 x 720, and the app draws its own title bar of 35 pixels in that.
- **`runpath-app` now watches the app run** under both servers and requires every library name the app itself asks the loader for to be in a folder of its run path. The hand-kept list of names stays, for two reasons. The loader records a name only when it has to look for it. And the test compositor has no keyboard and no pointer, so under Wayland the app never opens libxkbcommon there.

Faults planted in a scratch copy of the package, and what each gave:

- **No Vulkan loader in the run path:** the app exits 1 and the check fails. With Mesa's OpenGL made available as well, the app exits 0 and draws through OpenGL, and the check fails on the adapter line. This is the silent case the app test warned of.
- **No libX11 or libXcursor (X11), no libwayland (Wayland), no display server, no driver manifest:** the app exits 1 with a line of its own, and the check fails.
- **A display server that is stopped:** the 60 seconds end the run, and the check says so.
- **No libxkbcommon under X11: the app panics** inside the `xkbcommon-dl` crate, with exit status 101, where every other missing library gives exit status 1 and one line. The check catches it by the status and by "panicked". The panic is in a dependency's start-up code and is reached only by a package that lacks the library, so it is recorded here and not worked round.

The desktop entry and the icon are in `packaging/linux/`, and the `desktop-entry` check holds the installed entry to `desktop-file-validate` with no warnings, to a program and an icon that exist in the package, and to the app's own window id.

## Milestone 1: a scene of many parts (2026-12-26)

The first record describes one mesh in one colour. From milestone 1 the renderer draws a `Scene`: many items, each with its own placement, colour, look and mark, and a grid on the ground. The plain one-part picture is kept as it was, and still matches `nix/reference/shot.png` byte for byte. Four choices in the scene are hard to reverse:

- **A document becomes a scene in one place**, `kerf_render::SceneBuilder`. The app's view and `kerf-cli shot` both go through it, so a hidden layer, a ghosted layer and a species' colour mean the same in both. This is why `kerf-render` depends on `kerf-core`, which the crate table allows.
- **A mesh is known by its `Arc`.** The renderer sends each mesh to the adapter once and keeps it while scenes go on using it. The builder keeps one mesh for each part size, so moving a part sends nothing. A mesh built again with the same contents is sent again.
- **Lines are ribbons widened in the shader**, measured in pixels and nudged toward the eye by a count of pixels, not drawn as the adapter's own lines. Marks differ by line weight as well as colour: 1 pixel for a part's edges, 3 for the part under the pointer, 5 for a selected part.
- **A selected part is outlined faintly through whatever stands in front of it**, so that a selection behind another part can still be seen.

Picking is done on the processor, by following a ray through every triangle of every item that can be picked. That is enough for a few hundred box-like parts. Parts with cut joints will want a box test first, and that is left for the milestone that adds them.
