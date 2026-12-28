// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What every kind of joint must be able to do.
//!
//! A kind of joint is one module that implements [`JointKind`] and is
//! named once, in the registry. Nothing else in Kerf knows it: the app
//! builds its panel from [`JointKind::params`], the file holds its key,
//! and the contract suite finds it through the registry
//! (`docs/adr/0014-the-joint-contract.md`). Adding a joint changes its
//! module, its tests and the registry, and nothing else.
//!
//! The five things the SPEC asks of a kind, in the order they are called
//! for one joint:
//!
//! 1. [`JointKind::accepts`]: whether it fits how the parts meet.
//! 2. [`JointKind::params`]: what can be set.
//! 3. [`JointKind::resolve`]: every value, set or worked out.
//! 4. [`JointKind::check`]: what is wrong or worth a warning.
//! 5. [`JointKind::cut`]: what is done to each part.

use kerf_core::{Document, Joint, Setting};

use crate::{JointResult, Param, Says, Site, Values};

/// How much a finding matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Level {
    /// The joint cannot be cut as it is set. It cuts nothing until this is
    /// put right.
    Wrong,
    /// The joint is cut, and something about it as it is set may go wrong
    /// in the wood: a value the user can change, or a part they can move,
    /// would put it right.
    Warning,
    /// The joint is cut, and nothing about it is wrong. This is what a
    /// woodworker would tell someone about to make it: a miter wants a
    /// spline, a wide panel wants room. A joint with only notes is marked
    /// as one that fits, and a project with only notes has no warnings.
    Note,
}

/// Something a kind has to say about one joint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// How much it matters.
    pub level: Level,
    /// What it is, in the words of the shop.
    pub says: Says,
    /// The key of the parameter it is about, or nothing if it is about the
    /// joint as a whole. The panel shows it beside that parameter.
    pub about: &'static str,
}

/// One made-up joint of a kind: two parts and the joint between them.
///
/// A kind gives a list of these. The contract suite runs every one, the
/// first is the picture the app shows for the kind, and
/// `kerf-io` saves and loads each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    /// What the case is, for a test's report: "2x stock rail into a
    /// square post, defaults".
    pub name: String,
    /// A document that holds exactly the two parts and the one joint. Its
    /// stock is made up and says so.
    pub document: Document,
}

/// A named entry of a kind in the library: a way of setting the kind that
/// woodworkers know as a joint by a name of its own, such as a half-blind
/// dovetail or a pegged tenon
/// (`docs/adr/0021-the-library-and-joining-several.md`).
///
/// The chooser lists a kind and then its entries, each with its own name
/// and picture. A joint made from an entry is a joint of the kind with
/// the entry's settings set; it does not remember the entry, and nothing
/// of the entry is in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    /// What it is called: "Half-blind dovetail". No other entry and no
    /// kind in a registry has the same name.
    pub name: &'static str,
    /// A sentence or two that say what it is and what it is good for, as
    /// [`JointKind::about`] does for the kind.
    pub about: &'static str,
    /// The settings that make it. A joint made from the entry starts with
    /// these set, and every other parameter worked out.
    pub settings: Vec<Setting>,
    /// Which of [`JointKind::cases`] is its picture, counted from nothing.
    /// That case's joint has these settings.
    pub case: usize,
}

/// A kind of joint.
pub trait JointKind: Send + Sync {
    /// The key a file names the kind by, such as `mortise-and-tenon`. It
    /// never changes once a released Kerf has written it.
    fn key(&self) -> &'static str;

    /// The number of the kind's rules. A joint made now carries it. A kind
    /// that changes how it works a value out raises it, and keeps the old
    /// rule for joints that carry the old number.
    fn rules(&self) -> u32;

    /// What the kind is called: "Mortise and tenon".
    fn name(&self) -> &'static str;

    /// A sentence or two that say what it is and what it is good for.
    fn about(&self) -> &'static str;

    /// The parameters, in the order the panel lists them.
    fn params(&self) -> &'static [Param];

    /// Whether the kind fits the way these parts meet.
    ///
    /// # Errors
    ///
    /// Why not, in the words of the shop and with the sizes that are off:
    /// "Rail stops 1/4" short of Leg 1."
    fn accepts(&self, site: &Site) -> Result<(), Says>;

    /// Every parameter of `joint` as it stands: the value the user set, or
    /// the one worked out from the parts. Asked only where
    /// [`JointKind::accepts`] said yes.
    ///
    /// A worked-out value depends on the parts and on the other values of
    /// this joint, never on another joint, and never on the project's
    /// units.
    fn resolve(&self, site: &Site, joint: &Joint) -> Values;

    /// What is wrong with these values, and what is worth a warning. Empty
    /// for a joint that is in order.
    fn check(&self, site: &Site, values: &Values) -> Vec<Finding>;

    /// What the joint does to each part. Asked only where
    /// [`JointKind::check`] found nothing wrong.
    ///
    /// # Errors
    ///
    /// Why the joint could not be worked out after all. A kind's
    /// [`JointKind::check`] is meant to leave nothing for this.
    fn cut(&self, site: &Site, values: &Values) -> Result<JointResult, Says>;

    /// Made-up joints of this kind: at least one for each way of meeting
    /// it accepts, over stock from thin boards to heavy timbers, with its
    /// values worked out and with values set at the ends of their ranges.
    /// The first is the kind's picture.
    fn cases(&self) -> Vec<Case>;

    /// Made-up joints of this kind that must not fit, each with the words
    /// it must give. The contract suite runs every one
    /// (`docs/adr/0014-the-joint-contract.md`).
    fn refusals(&self) -> Vec<Refusal>;

    /// The kind's named entries in the library, in the order the chooser
    /// lists them after the kind itself. None for most kinds.
    fn variants(&self) -> Vec<Variant> {
        Vec::new()
    }

    /// The settings of the joint between the mirrored copies of `joint`'s
    /// two parts (`docs/adr/0017-a-mirrored-copy.md`), in the order they
    /// are to be kept.
    ///
    /// The copy's own Z is turned over and its X and Y are the images of
    /// the original's; its top and bottom change names, and the joint's
    /// meeting is carried through `Meeting::mirrored` before this is
    /// asked. So a value measured from a face the meeting names, across a
    /// part's section (its X and Y, from a side or from the middle), or
    /// along its length from an end the meeting names, is the same value on
    /// the copies, and the default keeps every setting as it is.
    ///
    /// A kind overrides this for a setting measured along a part's own Z
    /// from an end the meeting does not name, for one that names a top or
    /// bottom end itself, and for one with a handedness. A tie the kind
    /// breaks by a name, the top first, is the same: where the parts stand
    /// the same both ways round only the name says which way, and a mirror
    /// swaps it, so the choice has to be a setting the copy turns over
    /// (the mortise and tenon's other edge for a rail midway). The contract
    /// suite holds every kind to it: the mirrored copies, worked out, are
    /// the mirror image of the originals.
    fn mirrored(&self, joint: &Joint) -> Vec<Setting> {
        joint.settings.clone()
    }
}

/// A made-up joint that must not fit, and what it must say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The joint, as for a [`Case`].
    pub case: Case,
    /// The reason it does not fit, as `Says::show` writes it for the
    /// case's document.
    pub says: String,
}
