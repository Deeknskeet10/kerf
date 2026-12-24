// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The C++ side of kerf-step's bridge to OpenCASCADE.
//
// This header names no OpenCASCADE type, so the code that cxx generates from
// src/occt.rs needs none of OpenCASCADE's headers. Everything that does is in
// shim.cc.

#pragma once

#include <string>

#include "rust/cxx.h"

namespace kerf_step {

// Defined by the bridge in src/occt.rs.
struct BoxMm;

// Builds `stock`, cuts `cut` out of it, and writes what is left to `path` as
// a STEP file in millimetres. Returns the volume of what is left, in cubic
// millimetres, as OpenCASCADE measures it.
//
// Throws if a box cannot be built, if the cut does not leave exactly one
// valid solid, or if the file cannot be written. The bridge declares this
// function as returning a Result, so whatever is thrown reaches Rust as an
// error.
double write_box_cut_step(const BoxMm &stock, const BoxMm &cut, rust::Str path);

// A sentence for the exception being handled. Call it only inside a catch
// block.
std::string describe_current_exception() noexcept;

} // namespace kerf_step

namespace rust {
namespace behavior {

// How an exception from a bridge function becomes a Rust error. cxx uses this
// template in place of its own because it is declared in a header the bridge
// includes.
//
// cxx's own version catches std::exception only. OpenCASCADE 7.9 throws
// Standard_Failure, which is not a std::exception, so with cxx's version an
// OpenCASCADE error would leave a function that must not throw and end the
// process. This one catches everything.
template <typename Try, typename Fail>
static void trycatch(Try &&func, Fail &&fail) noexcept try {
  func();
} catch (...) {
  fail(kerf_step::describe_current_exception());
}

} // namespace behavior
} // namespace rust
