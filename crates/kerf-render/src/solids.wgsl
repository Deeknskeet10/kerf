// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The faces of solids: lit, one flat shade per face. `view.wgsl` comes
// before this in the same module.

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
    @location(1) @interpolate(flat) colour: vec4<f32>,
}

@vertex
fn solid_vertex(corner: Corner, placed: Placed) -> Shaded {
    var shaded: Shaded;
    shaded.clip = view.clip_from_world * vec4<f32>(in_the_world(placed, corner.position), 1.0);
    shaded.normal = turned(placed, corner.normal);
    shaded.colour = placed.colour;
    return shaded;
}

// The light a face gives off: its colour times the ambient share, plus the
// direct share times the cosine of the angle between the face's normal and
// the direction towards the light. A face turned away from the light gets
// the ambient share alone.
fn lit(normal: vec3<f32>, colour: vec3<f32>) -> vec3<f32> {
    let facing = max(dot(normal, view.toward_light.xyz), 0.0);
    return colour * (view.shares.x + view.shares.y * facing);
}

@fragment
fn solid_fragment(shaded: Shaded) -> @location(0) vec4<f32> {
    return vec4<f32>(lit(shaded.normal, shaded.colour.rgb), shaded.colour.a);
}

// For this crate's tests only: the same light, already turned into the
// values a screen holds. Drawn into a texture that is not of an sRGB format,
// this makes the adapter average a pixel's samples as bytes, which is the
// fault the linear-light test exists to catch.
@fragment
fn solid_fragment_shown(shaded: Shaded) -> @location(0) vec4<f32> {
    return vec4<f32>(shown_from_linear(lit(shaded.normal, shaded.colour.rgb)), shaded.colour.a);
}
