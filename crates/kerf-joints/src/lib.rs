// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Joints: how two parts meet, what each kind of joint cuts, and what a
//! whole project comes to.
//!
//! `kerf-core` holds a joint as a plain record. This crate knows what the
//! record means (`docs/adr/0012-joints-in-the-document.md`), works out what
//! every joint does to its parts (`docs/adr/0013-what-a-joint-does-to-a-part.md`),
//! and holds every kind to one contract
//! (`docs/adr/0014-the-joint-contract.md`).
//!
//! The pieces:
//!
//! - [`JointKind`] is what a kind of joint must do, and [`Param`] how it
//!   declares what can be set. A [`Registry`] names the kinds.
//! - A [`Site`] is two parts as a kind sees them: by their sizes and by
//!   where one stands in the other's frame, never by where they stand in
//!   the world.
//! - A [`JointResult`] is what one joint does to its two parts.
//! - [`Derived`] is the whole project worked out: each joint's state, and
//!   each part's blank and finished solid.
//! - [`Says`] is a reason or a warning, with its lengths and parts kept as
//!   values until it is shown.
//! - [`pulled_apart`] lays a joint out for a picture, its parts pulled
//!   apart as a [`Pull`] says.

mod apart;
mod boxes;
mod clash;
mod derived;
mod detect;
mod kind;
mod kinds;
pub mod made_up;
mod mirror;
mod naming;
mod param;
mod registry;
mod result;
mod says;
mod site;
mod work;

pub use apart::{Carried, Laid, NotLaid, Pull, pulled_apart};
pub use boxes::REACH;
pub use clash::{Clash, Clashes, clashes};
pub use derived::{Deed, Derived, Feature, Fitted, JointState, Shaped, Worked};
pub use detect::{Entry, Offer, Offers, detect, new_joint, new_joint_as, offers, swapped};
pub use kind::{Case, Finding, JointKind, Level, Refusal, Variant};
pub use kinds::named::*;
pub use mirror::mirrored;
pub use naming::{FIRST_PART, SECOND_PART, naming, stray_brace};
pub use param::{Choice, Limits, Param, ParamKind, Resolved, Values};
pub use registry::Registry;
pub use result::{Accessory, Growth, JointResult, PartCut, Piece, Size, Source, Step, Void};
pub use says::{Bit, Says};
pub use site::{Seen, Site};
pub use work::{MOST_COUNT, derive};
