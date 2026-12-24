// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The one interface to a boolean library.

use crate::{Mesh, SolidMm};

/// Something that can turn a tree of solids into a mesh.
///
/// Every other crate reaches a boolean library only through this trait, so
/// the library can be replaced without touching them.
pub trait Kernel {
    /// A short name for tables and error messages, such as `"manifold"`.
    fn name(&self) -> &'static str;

    /// Evaluates `solid`.
    ///
    /// A tree that leaves nothing, such as a part with everything cut away,
    /// gives an empty mesh. That is a value, not an error.
    ///
    /// # Errors
    ///
    /// Returns an error if the tree cannot be evaluated or the library fails.
    /// A kernel must not panic on any tree.
    fn evaluate(&self, solid: &SolidMm) -> Result<Mesh, KernelError>;
}

/// Why a kernel produced no mesh.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KernelError {
    /// The tree itself has no meaning, such as an intersection of nothing or
    /// a coordinate that is not a finite number.
    #[error("the solid cannot be evaluated: {0}")]
    InvalidTree(String),
    /// The library reported a failure.
    #[error("the {kernel} kernel failed: {message}")]
    Library {
        /// The kernel's [`Kernel::name`].
        kernel: &'static str,
        /// What the library said.
        message: String,
    },
    /// The library panicked and the adapter caught it.
    #[error("the {kernel} kernel panicked: {message}")]
    Panicked {
        /// The kernel's [`Kernel::name`].
        kernel: &'static str,
        /// The panic message.
        message: String,
    },
}
