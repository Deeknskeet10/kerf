// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Shared by the shaders that follow it in the same module.

// Takes linear light, from 0 to 1, to the values a screen and a PNG file
// hold (sRGB, IEC 61966-2-1): a straight piece near black, then a power of
// 1 / 2.4. It is the exact opposite of what the adapter does when it reads a
// texture of an sRGB format.
fn shown_from_linear(light: vec3<f32>) -> vec3<f32> {
    let clamped = clamp(light, vec3<f32>(0.0), vec3<f32>(1.0));
    let near_black = clamped * 12.92;
    let curved = 1.055 * pow(clamped, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055);
    return select(curved, near_black, clamped <= vec3<f32>(0.0031308));
}
