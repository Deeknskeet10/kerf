// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The one place where the kinds of joint are named.
//!
//! [`Registry::builtin`] lists every kind Kerf has, one line each. The
//! app's chooser, the reading of a file, `kerf-cli` and the contract suite
//! all go through a registry, so a kind added to that list is everywhere
//! at once, and nothing else has to change.

use std::fmt;

use crate::JointKind;

/// The kinds of joint that can be made and worked out.
pub struct Registry {
    kinds: Vec<Box<dyn JointKind>>,
}

impl Registry {
    /// Every kind Kerf has, in the order the chooser offers them.
    #[must_use]
    pub fn builtin() -> Self {
        Self::of(vec![
            Box::new(crate::Butt),
            Box::new(crate::Miter),
            Box::new(crate::Rabbet),
            Box::new(crate::Dado),
            Box::new(crate::Groove),
            Box::new(crate::HalfLap),
            Box::new(crate::MortiseAndTenon),
            Box::new(crate::BoxJoint),
            Box::new(crate::Dovetail),
            Box::new(crate::Dowel),
            Box::new(crate::Biscuit),
            Box::new(crate::PocketScrew),
            Box::new(crate::LooseTenon),
            Box::new(crate::TongueAndGroove),
            Box::new(crate::SlidingDovetail),
            Box::new(crate::Bridle),
            Box::new(crate::RoundTenon),
            Box::new(crate::WedgedHalfDovetail),
            Box::new(crate::Nuki),
            Box::new(crate::Housed),
            Box::new(crate::DropInDovetail),
            Box::new(crate::Scarf),
            Box::new(crate::StubTenonSplice),
            Box::new(crate::FingerSplice),
            Box::new(crate::DovetailSplice),
            Box::new(crate::GooseneckSplice),
            Box::new(crate::Kanawa),
        ])
    }

    /// A registry of these kinds, in this order. Tests use it to try a
    /// kind that is not built in.
    #[must_use]
    pub fn of(kinds: Vec<Box<dyn JointKind>>) -> Self {
        Self { kinds }
    }

    /// The kinds, in order.
    pub fn kinds(&self) -> impl Iterator<Item = &dyn JointKind> {
        self.kinds.iter().map(Box::as_ref)
    }

    /// The kind a file names by `key`, if this registry has it.
    #[must_use]
    pub fn kind(&self, key: &str) -> Option<&dyn JointKind> {
        self.kinds().find(|kind| kind.key() == key)
    }
}

impl fmt::Debug for Registry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_list()
            .entries(self.kinds().map(JointKind::key))
            .finish()
    }
}
