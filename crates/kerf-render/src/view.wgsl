// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// What the scene pass's shaders share: the view, and where a thing stands.
// `solids.wgsl` and `lines.wgsl` follow this in the same module.
//
// Everything in the scene pass is in linear light, where twice the number is
// twice the light. The pass draws into a texture of an sRGB format, which the
// adapter turns into the values a screen holds once, when it stores them. The
// drivers Kerf's tests have run on also average a pixel's samples as light
// for such a texture. A driver may average the stored values instead, and
// the test `a_half_covered_pixel_holds_half_the_light` fails on one that
// does. `LIGHT_FORMAT` in `renderer.rs` says more.

struct View {
    // Takes a point in the world, in millimetres, to clip space. Depth runs
    // from 0 at the nearest point that is drawn to 1 at the farthest.
    clip_from_world: mat4x4<f32>,
    // xyz: the direction towards the light, in the world, of length one. It
    // turns with the camera, so the light stays over the viewer's shoulder.
    toward_light: vec4<f32>,
    // x: the share of its colour a face gives off whichever way it points.
    // y: the further share it gives off when the light meets it squarely.
    shares: vec4<f32>,
    // x, y: half the picture's width and height, in pixels.
    // z: how many pixels wide a line of width one is drawn.
    // w: what to take from a point's clip depth to draw it one pixel nearer
    //    the eye (`Sight::depth_per_pixel` in `camera.rs`).
    screen: vec4<f32>,
    // xyz: where the eye is, in millimetres in the world.
    eye: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: View;

// Where one drawn thing stands and how it is coloured. One of these goes
// with every draw: a part's faces, its edges and each line of a mark are
// separate draws of the same corners with different ones of these.
struct Placed {
    // The three rows of the move from the thing's own frame to the world:
    // xyz turns, w shifts, in millimetres.
    @location(3) row_x: vec4<f32>,
    @location(4) row_y: vec4<f32>,
    @location(5) row_z: vec4<f32>,
    // rgb: the colour in linear light. a: how much of what is behind it the
    // thing covers, from 0 to 1.
    @location(6) colour: vec4<f32>,
    // For lines only. x: the width in pixels, before `view.screen.z`.
    // y: how many pixels nearer the eye than it lies the line is drawn; less
    // than zero for farther.
    // z: 1 to leave out an edge whose two faces both turn away from the eye,
    // 0 to draw every line.
    @location(7) line: vec4<f32>,
}

// A point of the thing's own frame, in the world.
fn in_the_world(placed: Placed, local: vec3<f32>) -> vec3<f32> {
    let point = vec4<f32>(local, 1.0);
    return vec3<f32>(dot(placed.row_x, point), dot(placed.row_y, point), dot(placed.row_z, point));
}

// A direction of the thing's own frame, in the world.
fn turned(placed: Placed, direction: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        dot(placed.row_x.xyz, direction),
        dot(placed.row_y.xyz, direction),
        dot(placed.row_z.xyz, direction),
    );
}
