// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Lines: the edges of parts, the outlines of marked parts and the grid on
// the ground. `view.wgsl` comes before this in the same module.
//
// A line is drawn as a thin rectangle that faces the eye, a fixed number of
// pixels wide however far away it is. Each corner of the rectangle knows
// both ends of its line; here both ends are taken to the picture, and the
// corner is moved out to its side of the line between them. `lines.rs` says
// which corner is which.

struct LineCorner {
    // The end of the line this corner belongs to, in the frame of the thing
    // the line is part of.
    @location(0) at: vec3<f32>,
    // The line's other end.
    @location(1) toward: vec3<f32>,
    // 1 for the left of the line seen from `at` towards `toward`, -1 for
    // the right.
    @location(2) side: f32,
    // For an edge of a solid, the way the faces on either side of it face,
    // in the frame of the thing. Zero for a line that is no such edge.
    // Locations 3 to 7 are `Placed`.
    @location(8) first_face: vec3<f32>,
    @location(9) second_face: vec3<f32>,
}

struct Drawn {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) colour: vec4<f32>,
}

@vertex
fn line_vertex(corner: LineCorner, placed: Placed) -> Drawn {
    var drawn: Drawn;
    drawn.colour = placed.colour;
    // Depth -1 is outside what is drawn. A line whose six corners are all
    // put there is not drawn.
    let dropped = vec4<f32>(0.0, 0.0, -1.0, 1.0);

    if placed.line.z > 0.5 {
        // A face is seen from the side it faces: from where the eye is that
        // is so when the way to the eye, from any point of the face, lies
        // on that side. The middle of the edge is a point of both its
        // faces, and it is the same number at both ends of the line, so all
        // six corners decide alike. An edge that is no edge between two
        // faces has zeros here and is always drawn.
        let middle = in_the_world(placed, (corner.at + corner.toward) * 0.5);
        let to_the_eye = view.eye.xyz - middle;
        let first = dot(turned(placed, corner.first_face), to_the_eye);
        let second = dot(turned(placed, corner.second_face), to_the_eye);
        if first < 0.0 && second < 0.0 {
            drawn.clip = dropped;
            return drawn;
        }
    }

    var here = view.clip_from_world * vec4<f32>(in_the_world(placed, corner.at), 1.0);
    var there = view.clip_from_world * vec4<f32>(in_the_world(placed, corner.toward), 1.0);

    // A point nearer than the nearest depth that is drawn has a clip depth
    // below zero, and one behind the eye cannot be taken to the picture at
    // all. So a line that crosses the nearest depth is cut there first. At
    // the cut the fourth coordinate is that nearest depth, which is more
    // than zero, so the divides below are safe.
    if here.z < 0.0 && there.z < 0.0 {
        // The whole line is too near to draw.
        drawn.clip = dropped;
        return drawn;
    }
    if here.z < 0.0 {
        here = mix(here, there, here.z / (here.z - there.z));
    } else if there.z < 0.0 {
        there = mix(there, here, there.z / (there.z - here.z));
    }

    // Both ends in pixels from the middle of the picture, Y up.
    let half_picture = view.screen.xy;
    // (`from` and `to` would be the plain names, but the shading language
    // keeps `from` for itself.)
    let this_end = here.xy / here.w * half_picture;
    let other_end = there.xy / there.w * half_picture;
    var along = other_end - this_end;
    let run = length(along);
    if run > 0.000001 {
        along = along / run;
    } else {
        // The line points straight at the eye and shows as a dot.
        along = vec2<f32>(1.0, 0.0);
    }
    let left = vec2<f32>(-along.y, along.x);

    // Out to this corner's side by half the width, and back past this end
    // by as much, so that the lines that meet at a corner of a part close
    // it without a notch.
    let half_width = 0.5 * placed.line.x * view.screen.z;
    let moved = (left * corner.side - along) * half_width;

    // A step in pixels becomes a step in clip space by undoing the divide.
    drawn.clip = vec4<f32>(
        here.xy + moved / half_picture * here.w,
        // Nearer the eye by the pixels asked for, and never nearer than the
        // nearest depth that is drawn.
        max(here.z - placed.line.y * view.screen.w, 0.0),
        here.w,
    );
    return drawn;
}

@fragment
fn line_fragment(drawn: Drawn) -> @location(0) vec4<f32> {
    return drawn.colour;
}

// For this crate's tests only, as `solid_fragment_shown` is.
@fragment
fn line_fragment_shown(drawn: Drawn) -> @location(0) vec4<f32> {
    return vec4<f32>(shown_from_linear(drawn.colour.rgb), drawn.colour.a);
}
