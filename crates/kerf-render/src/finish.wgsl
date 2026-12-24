// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The finishing pass: copies the finished picture into the texture that was
// asked for, pixel for pixel.
//
// The picture was averaged in a texture of an sRGB format, so reading it
// here gives linear light. The texture that was asked for is not of an sRGB
// format, because egui wants its bytes exactly as a screen holds them. So
// this pass turns the light back into those values itself. Each pixel was
// stored as a whole byte and comes back as the same byte: the two
// conversions are exact opposites, and the rounding has half a byte to
// spare.

@group(0) @binding(0) var averaged: texture_2d<f32>;

// One triangle that covers the whole picture: its corners are at (-1, -1),
// (3, -1) and (-1, 3), and the picture is the square from -1 to 1.
@vertex
fn vertex_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let across = f32(index & 1u) * 4.0 - 1.0;
    let up = f32(index >> 1u) * 4.0 - 1.0;
    return vec4<f32>(across, up, 0.0, 1.0);
}

@fragment
fn fragment_main(@builtin(position) place: vec4<f32>) -> @location(0) vec4<f32> {
    // `place` is the middle of the pixel, counted from the top left corner
    // of the picture, so cutting off the fraction gives the pixel itself.
    let light = textureLoad(averaged, vec2<i32>(place.xy), 0);
    return vec4<f32>(shown_from_linear(light.rgb), light.a);
}
