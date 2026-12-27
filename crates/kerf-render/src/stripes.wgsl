// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The trouble mark: slanting stripes across the faces of a part whose shape
// could not be worked out. `srgb.wgsl` and `view.wgsl` come before this, in
// a module of its own: the module that draws everything else does not hold
// a line of this, so a picture with no troubled part in it cannot change.
//
// The stripes are drawn over faces that are already in the picture, from
// the same triangles, one band of one colour at a time: a wide dark band,
// then a narrow bright one down its middle. `style.rs` has the numbers and
// `plan.rs` the draws.
//
// The stripes are laid out on the picture and not on the part. They are as
// wide, and as far apart, on a part that fills the window as on one that is
// twenty pixels across, and they do not turn with the part.

struct StripedCorner {
    // A corner of a face, in the frame of the thing it is a face of.
    // Location 1 is the way the face points, which nothing here asks, and
    // locations 3 to 7 are `Placed`.
    @location(0) position: vec3<f32>,
}

struct Striped {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) colour: vec4<f32>,
    // x: how wide a stripe is, measured across it, in pixels.
    // y: from one stripe to the next, counted along a row of the picture,
    //    in pixels.
    @location(1) @interpolate(flat) stripes: vec2<f32>,
}

// `placed.line` is read as: x, the width of a stripe in pixels, before
// `view.screen.z`; y, how many pixels nearer the eye than the face lies
// the stripes are drawn; w, from one stripe to the next along a row, in
// pixels, before `view.screen.z`.
@vertex
fn stripe_vertex(corner: StripedCorner, placed: Placed) -> Striped {
    var striped: Striped;
    let clip = view.clip_from_world * vec4<f32>(in_the_world(placed, corner.position), 1.0);
    // Nearer the eye than the face by the pixels asked for, so that the
    // face the stripes lie on cannot hide them by a rounding error. A
    // corner that this takes past the nearest depth that is drawn is cut
    // off there with its triangle, as the face itself would be.
    striped.clip = vec4<f32>(clip.xy, clip.z - placed.line.y * view.screen.w, clip.w);
    striped.colour = placed.colour;
    striped.stripes = vec2<f32>(placed.line.x, placed.line.w) * view.screen.z;
    return striped;
}

// How much of the pixel whose middle is `at` a stripe covers, from 0 to 1.
//
// The stripes slant up to the right at 45 degrees. Along one of them the
// pixel's column plus its row stays the same, rows being counted down the
// picture, and the middle of a stripe is where that sum is a whole multiple
// of the spacing. Across a stripe is root one half as far as along a row.
//
// The edge of a stripe is a ramp one pixel wide. The pixel's samples all
// get the one colour worked out at its middle, so without the ramp the
// edge would be a staircase.
fn stripe_cover(at: vec2<f32>, stripes: vec2<f32>) -> f32 {
    let along_a_row = at.x + at.y;
    let from_the_middle = abs(along_a_row - stripes.y * round(along_a_row / stripes.y));
    let across = from_the_middle * 0.70710678;
    return clamp(0.5 * stripes.x - across + 0.5, 0.0, 1.0);
}

@fragment
fn stripe_fragment(striped: Striped) -> @location(0) vec4<f32> {
    let cover = stripe_cover(striped.clip.xy, striped.stripes);
    // Between the stripes the face is left exactly as it was.
    if cover <= 0.0 {
        discard;
    }
    return vec4<f32>(striped.colour.rgb, striped.colour.a * cover);
}

// For this crate's tests only, as `solid_fragment_shown` is.
@fragment
fn stripe_fragment_shown(striped: Striped) -> @location(0) vec4<f32> {
    let cover = stripe_cover(striped.clip.xy, striped.stripes);
    if cover <= 0.0 {
        discard;
    }
    return vec4<f32>(shown_from_linear(striped.colour.rgb), striped.colour.a * cover);
}
