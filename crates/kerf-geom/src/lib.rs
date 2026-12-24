// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Solids, the boolean kernel trait and its adapters.
//!
//! This is the only crate that names a boolean library, and one of the two
//! (with `kerf-render`) that converts a length to floating-point millimetres.

#[cfg(test)]
mod tests {
    /// The `manifold3d` crate calls Manifold through hand-written declarations
    /// and cannot check the version of the library it is linked to. A library
    /// of another major version would link and then misbehave, so this test is
    /// the guard.
    #[test]
    fn links_manifold_4_0_0() {
        assert_eq!(manifold3d::manifold_version(), [4, 0, 0]);
    }
}
