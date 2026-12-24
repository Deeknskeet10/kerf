# 0007. The viewport: one renderer, linear light, which adapter draws, and the image rule

Status: accepted on 2026-12-24 for the renderer, after milestone 0's render test (plan section 6C). The app's half (section 6D) adds its results below when it has run.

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
- **A check that must run on the software Vulkan driver sets two variables**: `VK_DRIVER_FILES` to the flake's driver manifest and `WGPU_BACKEND=vulkan`. With only the first, a machine with a GPU draws through the GPU's OpenGL driver, and the adapter test fails with a message that says so.
- **Image rule.** A comparison against a committed image happens only in Linux flake checks on the flake's software driver, where two runs give the same bytes. Every image test inside `just check` compares two renders made in one process on one device, so it holds on Windows and macOS too. A committed reference image is replaced only with the user's go-ahead.

## Consequences

- One more full-size texture and one more pass per picture: about 5 ms at 1280 x 720 on the software driver.
- A machine whose GPU has only an OpenGL driver draws on its GPU, not on a software Vulkan driver. The price is the second variable in every software-Vulkan check.
- `draw` on a lost device may return without an error: wgpu 30 reports a lost device through the device's one callback and not through error scopes. Reading the pixels back does fail, so `render_offscreen` cannot return a picture from a lost device. The app owns its device and must set that callback itself, or its view goes stale without a word.
- With one light fixed to the camera, a face that is seen nearly edge-on can get the ambient share only: within 27 degrees of edge-on when it points down the picture, within 8 degrees when it points left. Two parts with parallel faces merge into one shade where they overlap. Outlines, in milestone 1, are the cure for both.
- OpenGL ES has not been run. Desktop OpenGL gives the same bytes as Vulkan on the same GPU.

## Result of the render test

On 2026-12-24, at commit `0f7f8af`, the renderer's 46 tests pass on an Intel GPU through Vulkan and through OpenGL, on Mesa's software Vulkan driver in the dev shell and in the Nix sandbox, on Direct3D 12's software adapter (Windows CI) and on Apple's Metal device (macOS CI).

- **Lit, by the plan's rule.** In the home view the three visible faces of a box come out at 187, 166 and 135 of 255 against 187.4, 165.8 and 134.5 by hand, in the order of the light's angle to each (34, 58 and 80 degrees). The pairs are 21 and 31 apart, where the rule asks for 8, and all lie between 16 and 250.
- **Linear light.** A half-covered white pixel reads 187 against 187.5 by hand. The planted fault, averaging bytes, reads 128 and fails the test.
- **The finishing pass changes no byte**: 0 of 921,600 pixels differ from the adapter's own encoding.
- **Depth and anti-aliasing**: each has a planted fault that its test catches.
- **Repeatable**: two sandbox builds give the same bytes.
- **Time**: about 0.1 s for a 1280 x 720 picture on the software driver, start-up included, against a limit of 10 s.

## Result of the app test

Not run yet.
