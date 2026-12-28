// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The document: everything a project holds.
//!
//! A [`Document`] is the parts, the layers they are in, a copy of the stock
//! and species they use, and the project's settings. It holds what the user
//! decided and nothing that can be worked out from it: no mesh, no cut list.
//!
//! A document is always sound. [`Document::new`] refuses contents that are
//! not, and after that the only way to change one is [`Document::apply`]
//! with a [`crate::Command`], which checks first and changes nothing when it
//! refuses. So every reader may rely on the rules written at [`Contents`].

use std::collections::HashSet;
use std::fmt;
use std::hash::Hash;

use crate::{
    Dimension, GroupId, Joint, JointId, Layer, LayerId, Length, Meeting, Part, PartId, PartSize,
    Saw, Side, Sizing, Species, SpeciesId, Stock, StockId, Units, Value,
};

/// The largest size a part or a stock may have on any side: 2^36 nm, a
/// little under 69 m. Far past any piece of wood, and small enough that
/// sums of sizes and places stay well inside what `kerf-geom` accepts.
pub const MAX_SIZE: Length = Length::from_nm(1 << 36);

/// The furthest from the world's origin that a part's own origin may be,
/// along each axis: 2^39 nm, about 550 m.
pub const MAX_REACH: Length = Length::from_nm(1 << 39);

/// The most characters a name or a key may have.
pub const MAX_NAME_CHARS: usize = 200;

/// Why a document, or a change to one, was refused.
///
/// The messages are for the user: the app shows them as they are.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ModelError {
    /// A project with no layer has nowhere to put a part.
    #[error("a project needs at least one layer")]
    NoLayers,
    /// The same, when the last layer is being removed.
    #[error("the last layer cannot be removed")]
    LastLayer,
    /// Two parts would share a number.
    #[error("{0} is already in the project")]
    DuplicatePart(PartId),
    /// Two layers would share a number.
    #[error("{0} is already in the project")]
    DuplicateLayer(LayerId),
    /// Two kinds of stock would share a key.
    #[error("the stock \"{0}\" is already in the project")]
    DuplicateStock(StockId),
    /// Two species would share a key.
    #[error("the species \"{0}\" is already in the project")]
    DuplicateSpecies(SpeciesId),
    /// A part is named that the project does not hold.
    #[error("{0} is not in the project")]
    NoSuchPart(PartId),
    /// A layer is named that the project does not hold.
    #[error("{0} is not in the project")]
    NoSuchLayer(LayerId),
    /// A stock is named that the project does not hold.
    #[error("the stock \"{0}\" is not in the project")]
    NoSuchStock(StockId),
    /// A species is named that the project does not hold.
    #[error("the species \"{0}\" is not in the project")]
    NoSuchSpecies(SpeciesId),
    /// A name or a key is empty, too long, or holds something a file or a
    /// list could not show.
    #[error("{what} {fault}")]
    BadText {
        /// Which text, such as "a part's name".
        what: &'static str,
        /// What is wrong with it.
        fault: TextFault,
    },
    /// A size is nothing, less than nothing, or beyond [`MAX_SIZE`].
    #[error("{what} must be more than nothing and at most {MAX_SIZE}, and {size} is not")]
    BadSize {
        /// Which size, such as "a part's length".
        what: &'static str,
        /// The size that was refused.
        size: Length,
    },
    /// A stock's suggested size is beyond the most it gives, the least of a
    /// side that comes within a range is beyond its most, or its lengths
    /// are not in order.
    #[error("the stock \"{stock}\" is not in order: {fault}")]
    BadStock {
        /// The stock.
        stock: StockId,
        /// What is wrong with it.
        fault: &'static str,
    },
    /// The saw's kerf is less than nothing or more than [`Saw::WIDEST`].
    #[error("a saw's kerf must be nothing or more and at most {}, and {} is not", Saw::WIDEST, .0)]
    BadKerf(Length),
    /// A part's origin is beyond [`MAX_REACH`].
    #[error("{0} would stand too far from the middle of the project")]
    OutOfReach(PartId),
    /// A part leans on a size that its stock leaves free.
    #[error("{part} needs a {side} of its own, because its stock does not settle one")]
    NeedsOwnSize {
        /// The part.
        part: PartId,
        /// The side with no size.
        side: Side,
    },
    /// A part in a locked layer would be changed. The message names the
    /// layer as the user knows it, by its name.
    #[error("the layer \"{name}\" is locked")]
    LayerLocked {
        /// The layer.
        layer: LayerId,
        /// Its name.
        name: String,
    },
    /// A layer that still holds parts would be removed.
    #[error("the layer \"{name}\" still holds parts")]
    LayerInUse {
        /// The layer.
        layer: LayerId,
        /// Its name.
        name: String,
    },
    /// A stock that parts are cut from would be removed.
    #[error("parts are still cut from the stock \"{0}\"")]
    StockInUse(StockId),
    /// A species that parts are made of, or that is the project's usual
    /// one, would be removed.
    #[error("the species \"{0}\" is still in use")]
    SpeciesInUse(SpeciesId),
    /// A place in a list is past its end.
    #[error("place {index} is past the end of a list of {len}")]
    BadIndex {
        /// The place asked for, counted from 0.
        index: usize,
        /// How many the list holds.
        len: usize,
    },
    /// Two joints would share a number.
    #[error("{0} is already in the project")]
    DuplicateJoint(JointId),
    /// A joint is named that the project does not hold.
    #[error("{0} is not in the project")]
    NoSuchJoint(JointId),
    /// A joint is not in order in itself.
    #[error("{joint} is not in order: {fault}")]
    BadJoint {
        /// The joint.
        joint: JointId,
        /// What is wrong with it.
        fault: JointFault,
    },
    /// Two joints would join the same two parts.
    #[error("{one} and {other} are already joined, by {by}")]
    AlreadyJoined {
        /// One of the two parts.
        one: PartId,
        /// The other.
        other: PartId,
        /// The joint that joins them.
        by: JointId,
    },
    /// A part that a joint names would be removed.
    #[error("{part} cannot be removed while {joint} joins it")]
    PartJoined {
        /// The part.
        part: PartId,
        /// A joint that names it.
        joint: JointId,
    },
}

/// What is wrong with a joint in itself, whatever its parts look like.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum JointFault {
    /// It joins a part to itself.
    OnePart,
    /// A face it names does not suit the way it says the parts meet: an
    /// end where a side is needed, or a side where an end is.
    WrongFace,
    /// It sets one parameter twice.
    SetTwice(String),
    /// A length it sets is beyond [`MAX_SIZE`] either way.
    LengthOutOfRange(String),
    /// A slope it sets has no rise or no run.
    NoSlope(String),
    /// Its rules are number 0. A kind numbers its rules from 1, so no
    /// joint was ever made under rules 0.
    NoRules,
}

impl fmt::Display for JointFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OnePart => formatter.write_str("a joint needs two different parts"),
            Self::WrongFace => {
                formatter.write_str("a face it names does not suit the way it says the parts meet")
            }
            Self::SetTwice(key) => write!(formatter, "it sets \"{key}\" twice"),
            Self::LengthOutOfRange(key) => write!(
                formatter,
                "its \"{key}\" is a length beyond what a project can hold"
            ),
            Self::NoSlope(key) => write!(
                formatter,
                "its \"{key}\" is a slope, which needs a rise and a run of more than nothing"
            ),
            Self::NoRules => formatter
                .write_str("its rules are number 0, and a kind's rules are numbered from 1"),
        }
    }
}

/// What is wrong with a name or a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextFault {
    /// It has no characters.
    Empty,
    /// It starts or ends with a space.
    SpaceAtAnEnd,
    /// It holds a line break, a tab or another control character.
    ControlCharacter,
    /// It has more than [`MAX_NAME_CHARS`] characters.
    TooLong,
}

impl fmt::Display for TextFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("cannot be empty"),
            Self::SpaceAtAnEnd => formatter.write_str("cannot start or end with a space"),
            Self::ControlCharacter => formatter.write_str("cannot hold a line break or a tab"),
            Self::TooLong => write!(
                formatter,
                "cannot be longer than {MAX_NAME_CHARS} characters"
            ),
        }
    }
}

impl fmt::Display for Side {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Width => "width",
            Self::Thickness => "thickness",
        })
    }
}

/// Everything a document holds, as plain values.
///
/// A [`Document`] keeps these rules, and [`Document::new`] checks them:
///
/// - There is at least one layer, and no two layers share a number.
/// - No two parts share a number. Every part names a layer, a stock and a
///   species that are in the lists here.
/// - No two kinds of stock share a key, and no two species do. The usual
///   species is in the list.
/// - Every size is more than nothing and at most [`MAX_SIZE`]. A part has a
///   size of its own on each side its stock leaves free. Every part's
///   origin is within [`MAX_REACH`].
/// - Names and keys are not empty, have no space at either end, no control
///   character, and at most [`MAX_NAME_CHARS`] characters.
/// - No two joints share a number. A joint names two different parts that
///   are in the list, and no two joints join the same two parts. The faces
///   a joint names suit the way it says its parts meet: an end where the
///   meeting needs an end, a side where it needs a side. A joint sets each
///   parameter at most once, every length it sets is within [`MAX_SIZE`]
///   either way, and every slope has a rise and a run.
///
/// What a document cannot know, it does not check: whether the kind of a
/// joint exists, whether its settings mean anything, and whether its parts
/// stand the way it says. `kerf-joints` says so each time the project is
/// worked out (`docs/adr/0012-joints-in-the-document.md`).
///
/// The order of each list is kept and is the order a file is written in.
/// The order of the layers is also the order the user sees them in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contents {
    /// The units lengths are shown in.
    pub units: Units,
    /// The species a new part gets when its stock does not say otherwise.
    pub default_species: SpeciesId,
    /// The project's copy of each kind of stock it uses.
    pub stock: Vec<Stock>,
    /// The project's copy of each species it uses.
    pub species: Vec<Species>,
    /// The layers, in the user's order.
    pub layers: Vec<Layer>,
    /// The parts.
    pub parts: Vec<Part>,
    /// The joints.
    pub joints: Vec<Joint>,
    /// The saw the parts are cut with: the width of its blade, and whether
    /// a cutting layout leaves room for it.
    pub saw: Saw,
}

/// A project: its parts, layers, stock, species and settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub(crate) held: Contents,
}

impl Document {
    /// A document with these contents.
    ///
    /// # Errors
    ///
    /// The first rule at [`Contents`] that the contents break.
    pub fn new(contents: Contents) -> Result<Self, ModelError> {
        if contents.layers.is_empty() {
            return Err(ModelError::NoLayers);
        }
        if let Some(id) = first_repeat(contents.layers.iter().map(|layer| layer.id)) {
            return Err(ModelError::DuplicateLayer(id));
        }
        if let Some(id) = first_repeat(contents.stock.iter().map(|stock| &stock.id)) {
            return Err(ModelError::DuplicateStock(id.clone()));
        }
        if let Some(id) = first_repeat(contents.species.iter().map(|species| &species.id)) {
            return Err(ModelError::DuplicateSpecies(id.clone()));
        }
        if let Some(id) = first_repeat(contents.parts.iter().map(|part| part.id)) {
            return Err(ModelError::DuplicatePart(id));
        }
        if let Some(id) = first_repeat(contents.joints.iter().map(|joint| joint.id)) {
            return Err(ModelError::DuplicateJoint(id));
        }
        contents.layers.iter().try_for_each(check_layer)?;
        contents.stock.iter().try_for_each(check_stock)?;
        contents.species.iter().try_for_each(check_species)?;
        check_saw(contents.saw)?;
        let document = Self { held: contents };
        if document.species(&document.held.default_species).is_none() {
            return Err(ModelError::NoSuchSpecies(
                document.held.default_species.clone(),
            ));
        }
        document
            .held
            .parts
            .iter()
            .try_for_each(|part| document.check_part(part))?;
        for (place, joint) in document.held.joints.iter().enumerate() {
            document.check_joint(joint)?;
            // Each joint is held against the ones before it, so the later of
            // two that join the same parts is the one refused.
            if let Some(earlier) = document.held.joints[..place]
                .iter()
                .find(|earlier| same_parts(earlier, joint))
            {
                return Err(already_joined(joint, earlier));
            }
        }
        Ok(document)
    }

    /// A document with no parts: one layer, and one species as the usual
    /// one.
    ///
    /// # Errors
    ///
    /// A fault in the species or in the layer's name.
    pub fn empty(units: Units, species: Species, layer_name: &str) -> Result<Self, ModelError> {
        Self::new(Contents {
            units,
            default_species: species.id.clone(),
            stock: Vec::new(),
            species: vec![species],
            layers: vec![Layer::new(LayerId::new(1), layer_name)],
            parts: Vec::new(),
            joints: Vec::new(),
            saw: Saw::default(),
        })
    }

    /// Everything the document holds.
    #[must_use]
    pub const fn contents(&self) -> &Contents {
        &self.held
    }

    /// The units lengths are shown in.
    #[must_use]
    pub const fn units(&self) -> Units {
        self.held.units
    }

    /// The species a new part gets when its stock does not say otherwise.
    #[must_use]
    pub const fn default_species(&self) -> &SpeciesId {
        &self.held.default_species
    }

    /// The saw the parts are cut with.
    #[must_use]
    pub const fn saw(&self) -> Saw {
        self.held.saw
    }

    /// The parts, in the order a file holds them.
    #[must_use]
    pub fn parts(&self) -> &[Part] {
        &self.held.parts
    }

    /// The part with this number.
    #[must_use]
    pub fn part(&self, id: PartId) -> Option<&Part> {
        self.held.parts.iter().find(|part| part.id == id)
    }

    /// The layers, in the user's order.
    #[must_use]
    pub fn layers(&self) -> &[Layer] {
        &self.held.layers
    }

    /// The layer with this number.
    #[must_use]
    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.held.layers.iter().find(|layer| layer.id == id)
    }

    /// The layer a part is in.
    #[must_use]
    pub fn layer_of(&self, part: PartId) -> Option<&Layer> {
        self.layer(self.part(part)?.layer)
    }

    /// The parts in one layer.
    pub fn parts_in(&self, layer: LayerId) -> impl Iterator<Item = &Part> {
        self.held
            .parts
            .iter()
            .filter(move |part| part.layer == layer)
    }

    /// The project's kinds of stock.
    #[must_use]
    pub fn all_stock(&self) -> &[Stock] {
        &self.held.stock
    }

    /// The project's copy of the stock with this key.
    #[must_use]
    pub fn stock(&self, id: &StockId) -> Option<&Stock> {
        self.held.stock.iter().find(|stock| stock.id == *id)
    }

    /// The project's own copy of `offered` if it has one, and `offered`
    /// itself if not. A project's copy may hold a size the user measured,
    /// so it comes first.
    #[must_use]
    pub fn stock_or<'a>(&'a self, offered: &'a Stock) -> &'a Stock {
        self.stock(&offered.id).unwrap_or(offered)
    }

    /// The project's species.
    #[must_use]
    pub fn all_species(&self) -> &[Species] {
        &self.held.species
    }

    /// The project's copy of the species with this key.
    #[must_use]
    pub fn species(&self, id: &SpeciesId) -> Option<&Species> {
        self.held.species.iter().find(|species| species.id == *id)
    }

    /// The species a new part of `stock` gets: the project's usual one if
    /// the stock is sold in it or names no species, and otherwise the first
    /// the stock names. The species is decided once, here, and then belongs
    /// to the part.
    #[must_use]
    pub fn species_for(&self, stock: &Stock) -> SpeciesId {
        match stock.species.first() {
            Some(first) if !stock.species.contains(&self.held.default_species) => first.clone(),
            _ => self.held.default_species.clone(),
        }
    }

    /// The three sizes of a part.
    #[must_use]
    pub fn size_of(&self, id: PartId) -> Option<PartSize> {
        let part = self.part(id)?;
        Some(part.size(self.stock(&part.stock)?))
    }

    /// A number no part has: one more than the highest in use. If the
    /// highest is the largest number there is, which only a file written by
    /// hand can hold, it is the lowest number from 1 that is free.
    #[must_use]
    pub fn next_part_id(&self) -> PartId {
        PartId::new(free_number(
            self.held.parts.iter().map(|part| part.id.get()),
        ))
    }

    /// A group number no part carries, found as [`Self::next_part_id`]
    /// finds one. There is no record of a group, so a number is free when
    /// no part carries it
    /// (`docs/adr/0018-groups-and-what-the-view-leaves-out.md`).
    #[must_use]
    pub fn next_group_id(&self) -> GroupId {
        GroupId::new(free_number(
            self.held
                .parts
                .iter()
                .filter_map(|part| part.group.map(GroupId::get)),
        ))
    }

    /// The parts that carry `group`, in the document's order.
    pub fn group_members(&self, group: GroupId) -> impl Iterator<Item = &Part> {
        self.held
            .parts
            .iter()
            .filter(move |part| part.group == Some(group))
    }

    /// The joints, in the order a file holds them.
    #[must_use]
    pub fn joints(&self) -> &[Joint] {
        &self.held.joints
    }

    /// The joint with this number.
    #[must_use]
    pub fn joint(&self, id: JointId) -> Option<&Joint> {
        self.held.joints.iter().find(|joint| joint.id == id)
    }

    /// The joints that name `part`.
    pub fn joints_of(&self, part: PartId) -> impl Iterator<Item = &Joint> {
        self.held
            .joints
            .iter()
            .filter(move |joint| joint.meeting.joins(part))
    }

    /// The joint between these two parts, if they are joined. The order of
    /// the two does not matter.
    #[must_use]
    pub fn joint_between(&self, one: PartId, other: PartId) -> Option<&Joint> {
        self.held
            .joints
            .iter()
            .find(|joint| one != other && joint.meeting.joins(one) && joint.meeting.joins(other))
    }

    /// A number no joint has, found as [`Self::next_part_id`] finds one.
    #[must_use]
    pub fn next_joint_id(&self) -> JointId {
        JointId::new(free_number(
            self.held.joints.iter().map(|joint| joint.id.get()),
        ))
    }

    /// Whether `joint` may be in this document, as far as a document can
    /// tell: its parts are here and differ, its faces suit its meeting, and
    /// its settings are in order. It does not ask whether its number is
    /// taken or whether its parts are joined already.
    pub(crate) fn check_joint(&self, joint: &Joint) -> Result<(), ModelError> {
        let bad = |fault| ModelError::BadJoint {
            joint: joint.id,
            fault,
        };
        check_text("a joint's kind", &joint.kind)?;
        let [one, other] = joint.meeting.parts();
        for part in [one, other] {
            if self.part(part).is_none() {
                return Err(ModelError::NoSuchPart(part));
            }
        }
        if one == other {
            return Err(bad(JointFault::OnePart));
        }
        if !faces_suit(&joint.meeting) {
            return Err(bad(JointFault::WrongFace));
        }
        if joint.rules == 0 {
            return Err(bad(JointFault::NoRules));
        }
        for (place, setting) in joint.settings.iter().enumerate() {
            check_text("a setting's key", &setting.key)?;
            if joint.settings[..place]
                .iter()
                .any(|earlier| earlier.key == setting.key)
            {
                return Err(bad(JointFault::SetTwice(setting.key.clone())));
            }
            match &setting.value {
                Value::Length(length) => {
                    if length.nm().unsigned_abs() > MAX_SIZE.nm().unsigned_abs() {
                        return Err(bad(JointFault::LengthOutOfRange(setting.key.clone())));
                    }
                }
                Value::Slope { rise, run } => {
                    if *rise == 0 || *run == 0 {
                        return Err(bad(JointFault::NoSlope(setting.key.clone())));
                    }
                }
                Value::Choice(choice) => check_text("a setting's choice", choice)?,
                Value::Count(_) | Value::Toggle(_) => {}
            }
        }
        Ok(())
    }

    /// A number no layer has, found as [`Self::next_part_id`] finds one.
    #[must_use]
    pub fn next_layer_id(&self) -> LayerId {
        LayerId::new(free_number(
            self.held.layers.iter().map(|layer| layer.id.get()),
        ))
    }

    /// Whether `part` may be in this document: its names exist here and its
    /// sizes are in range. It does not ask whether its number is taken.
    pub(crate) fn check_part(&self, part: &Part) -> Result<(), ModelError> {
        check_text("a part's name", &part.name)?;
        check_size("a part's length", part.length)?;
        let stock = self
            .stock(&part.stock)
            .ok_or_else(|| ModelError::NoSuchStock(part.stock.clone()))?;
        check_sizing(part, Side::Width, stock)?;
        check_sizing(part, Side::Thickness, stock)?;
        if self.species(&part.species).is_none() {
            return Err(ModelError::NoSuchSpecies(part.species.clone()));
        }
        if self.layer(part.layer).is_none() {
            return Err(ModelError::NoSuchLayer(part.layer));
        }
        let origin = part.placement.origin;
        let reach = MAX_REACH.nm();
        if [origin.x, origin.y, origin.z]
            .iter()
            .any(|distance| distance.nm() < -reach || distance.nm() > reach)
        {
            return Err(ModelError::OutOfReach(part.id));
        }
        Ok(())
    }
}

/// Whether two joints join the same two parts, in either order.
pub(crate) fn same_parts(one: &Joint, other: &Joint) -> bool {
    let [first, second] = one.meeting.parts();
    other.meeting.joins(first) && other.meeting.joins(second)
}

/// The refusal of `joint` because `earlier` joins its two parts already.
pub(crate) fn already_joined(joint: &Joint, earlier: &Joint) -> ModelError {
    let [one, other] = joint.meeting.parts();
    ModelError::AlreadyJoined {
        one,
        other,
        by: earlier.id,
    }
}

/// Whether the faces a meeting names are of the sort it needs. A part
/// meets with an end or with a side and is met on a side: were it met on
/// an end, it would be the part that meets. A corner is at an end of the
/// part that receives. A share of a crossing is cut from a side, a splice
/// is between two ends, and parts side by side meet on their sides.
const fn faces_suit(meeting: &Meeting) -> bool {
    match *meeting {
        Meeting::Butt { receives, .. } => !receives.face.is_end(),
        Meeting::Corner { receives, end, .. } => !receives.face.is_end() && end.is_end(),
        Meeting::Cross { one, other } | Meeting::EdgeToEdge { one, other } => {
            !one.face.is_end() && !other.face.is_end()
        }
        Meeting::Splice { one, other } => one.face.is_end() && other.face.is_end(),
    }
}

/// The first value that comes up a second time.
fn first_repeat<T: Eq + Hash>(values: impl Iterator<Item = T>) -> Option<T> {
    let mut seen = HashSet::new();
    for value in values {
        if seen.contains(&value) {
            return Some(value);
        }
        seen.insert(value);
    }
    None
}

/// A name or a key that a file can hold and a list can show.
pub(crate) fn check_text(what: &'static str, text: &str) -> Result<(), ModelError> {
    let fault = if text.is_empty() {
        TextFault::Empty
    } else if text.trim() != text {
        TextFault::SpaceAtAnEnd
    } else if text.chars().any(char::is_control) {
        TextFault::ControlCharacter
    } else if text.chars().count() > MAX_NAME_CHARS {
        TextFault::TooLong
    } else {
        return Ok(());
    };
    Err(ModelError::BadText { what, fault })
}

pub(crate) fn check_size(what: &'static str, size: Length) -> Result<(), ModelError> {
    if size.is_positive() && size <= MAX_SIZE {
        Ok(())
    } else {
        Err(ModelError::BadSize { what, size })
    }
}

/// The saw's kerf against the widest a project may hold.
pub(crate) fn check_saw(saw: Saw) -> Result<(), ModelError> {
    if saw.is_in_order() {
        Ok(())
    } else {
        Err(ModelError::BadKerf(saw.kerf))
    }
}

/// One side of a part against its stock.
pub(crate) fn check_sizing(part: &Part, side: Side, stock: &Stock) -> Result<(), ModelError> {
    match (part.sizing(side), stock.side(side)) {
        (Sizing::Own(size), _) => check_size(
            match side {
                Side::Width => "a part's width",
                Side::Thickness => "a part's thickness",
            },
            size,
        ),
        (Sizing::Stock, Dimension::Fixed(_) | Dimension::Range { .. }) => Ok(()),
        (Sizing::Stock, Dimension::Free { .. }) => Err(ModelError::NeedsOwnSize {
            part: part.id,
            side,
        }),
    }
}

/// A number that is not among `in_use`: one more than the highest, or, when
/// the highest is the last number there is, the lowest from 1 that is free.
fn free_number(in_use: impl Iterator<Item = u64>) -> u64 {
    let mut numbers: Vec<u64> = in_use.collect();
    numbers.sort_unstable();
    let Some(&highest) = numbers.last() else {
        return 1;
    };
    if let Some(next) = highest.checked_add(1) {
        return next;
    }
    // Walk up from 1 past every number that is taken. The walk ends below
    // the highest, because that many numbers cannot all be in use.
    let mut free = 1_u64;
    for number in numbers {
        if number == free {
            free = free.saturating_add(1);
        } else if number > free {
            break;
        }
    }
    free
}

pub(crate) fn check_layer(layer: &Layer) -> Result<(), ModelError> {
    check_text("a layer's name", &layer.name)
}

pub(crate) fn check_species(species: &Species) -> Result<(), ModelError> {
    check_text("a species' key", species.id.as_str())?;
    check_text("a species' name", &species.name)
}

pub(crate) fn check_stock(stock: &Stock) -> Result<(), ModelError> {
    check_text("a stock's key", stock.id.as_str())?;
    check_text("a stock's name", &stock.name)?;
    if stock.source.chars().any(char::is_control) {
        return Err(ModelError::BadText {
            what: "a stock's source",
            fault: TextFault::ControlCharacter,
        });
    }
    let out_of_order = |fault| ModelError::BadStock {
        stock: stock.id.clone(),
        fault,
    };
    for (what, dimension) in [
        ("a stock's width", stock.width),
        ("a stock's thickness", stock.thickness),
    ] {
        match dimension {
            Dimension::Fixed(size) => check_size(what, size)?,
            Dimension::Range { least, most } => {
                check_size(what, least)?;
                check_size(what, most)?;
                if least > most {
                    return Err(out_of_order("the least it comes at is more than the most"));
                }
            }
            Dimension::Free { suggested, most } => {
                check_size(what, suggested)?;
                if let Some(most) = most {
                    check_size(what, most)?;
                    if suggested > most {
                        return Err(out_of_order(
                            "the size a part starts with is more than the stock gives",
                        ));
                    }
                }
            }
        }
    }
    if let Some(rough) = stock.rough_thickness {
        check_size("a stock's rough thickness", rough)?;
        // Surfacing takes wood off. A stock that is thicker after it than
        // before would have every board foot counted short.
        if stock.thickness.most().is_some_and(|most| rough < most) {
            return Err(out_of_order(
                "its rough thickness is less than the thickness it comes at",
            ));
        }
    }
    check_size("a stock's suggested length", stock.suggested_length)?;
    for length in &stock.lengths {
        check_size("a stock's length", *length)?;
    }
    if !stock
        .lengths
        .is_sorted_by(|shorter, longer| shorter < longer)
    {
        return Err(out_of_order(
            "its lengths must run from the shortest to the longest, each once",
        ));
    }
    for species in &stock.species {
        check_text("a species' key", species.as_str())?;
    }
    Ok(())
}
