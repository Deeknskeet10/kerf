// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The scene pass: solids, one flat colour per face.
//
// There is no light yet. A face is coloured by the direction it points in,
// so that neighbouring faces can be told apart: red grows with X, green with
// Y and blue with Z. The lighting rule replaces the body of `fragment_main`.

struct View {
    // Takes a point in the world, in millimetres, to clip space. Depth runs
    // from 0 at the nearest point that is drawn to 1 at the farthest.
    clip_from_world: mat4x4<f32>,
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

@fragment
fn fragment_main(shaded: Shaded) -> @location(0) vec4<f32> {
    return vec4<f32>(shaded.normal * 0.5 + vec3<f32>(0.5), 1.0);
}
