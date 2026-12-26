// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The scene pass: solids, lit, one flat shade per face.
//
// Everything here is in linear light, where twice the number is twice the
// light. The pass draws into a texture of an sRGB format, which the adapter
// turns into the values a screen holds once, when it stores them. The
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
    // rgb: the part's colour in linear light.
    part_colour: vec4<f32>,
    // x: the share of its colour a face gives off whichever way it points.
    // y: the further share it gives off when the light meets it squarely.
    shares: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: View;

struct Corner {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
}

struct Shaded {
    @builtin(position) clip: vec4<f32>,
    // The three corners of a triangle carry the same normal. `flat` takes it
    // from one corner and interpolates nothing, so every pixel of a face gets
    // exactly the same value.
    @location(0) @interpolate(flat) normal: vec3<f32>,
}

@vertex
fn vertex_main(corner: Corner) -> Shaded {
    var shaded: Shaded;
    shaded.clip = view.clip_from_world * vec4<f32>(corner.position, 1.0);
    shaded.normal = corner.normal;
    return shaded;
}

// The light a face gives off: its colour times the ambient share, plus the
// direct share times the cosine of the angle between the face's normal and
// the direction towards the light. A face turned away from the light gets
// the ambient share alone.
fn lit(normal: vec3<f32>) -> vec3<f32> {
    let facing = max(dot(normal, view.toward_light.xyz), 0.0);
    return view.part_colour.rgb * (view.shares.x + view.shares.y * facing);
}

@fragment
fn fragment_main(shaded: Shaded) -> @location(0) vec4<f32> {
    return vec4<f32>(lit(shaded.normal), 1.0);
}

// For this crate's tests only: the same light, already turned into the
// values a screen holds. Drawn into a texture that is not of an sRGB format,
// this makes the adapter average a pixel's samples as bytes, which is the
// fault the linear-light test exists to catch.
@fragment
fn fragment_shown(shaded: Shaded) -> @location(0) vec4<f32> {
    return vec4<f32>(shown_from_linear(lit(shaded.normal)), 1.0);
}
