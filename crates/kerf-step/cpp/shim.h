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

// Defined by the bridge in src/occt.rs, which also says what each field
// means.
struct Node;
struct Part;
struct Outcome;

// Builds every part from its tree of solids, checks that each is one valid
// solid, and writes them all into one STEP file in millimetres. The file
// comes back as text in the outcome: this function writes nothing to disk
// and prints nothing.
//
// `nodes` holds the trees of all the parts end to end, and each part says
// which stretch of it is its own. A tree is in postfix order: every node
// comes after the nodes it combines. `numbers` holds the coordinates the
// nodes refer to.
//
// A part that is not one valid solid is reported in the outcome, and the
// outcome then holds no text. Anything else that goes wrong is thrown. The
// bridge declares this function as returning a Result, so whatever is thrown
// reaches Rust as an error.
Outcome export_step(rust::Slice<const Part> parts,
                    rust::Slice<const Node> nodes,
                    rust::Slice<const double> numbers, rust::Str assembly_name,
                    rust::Str time_stamp);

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
