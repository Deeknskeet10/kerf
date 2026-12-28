// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Commands: the only way a document changes.
//!
//! Every change to a [`Document`] is a [`Command`], whether it comes from a
//! tool in the app, from the command-line tool or from a test
//! (`AGENTS.md`). [`Document::apply`] checks a command against the
//! document's rules, changes nothing when it refuses, and when it accepts
//! hands back the command that puts things back as they were. Undo is that
//! command, applied.
//!
//! A command says what the document is to hold afterwards, not what the
//! user's hand did. A drag that moves a part is one [`Command::SetPlacement`]
//! with the place the part ends at.
//!
//! A part in a locked layer cannot be changed, added, removed or moved to
//! another layer, and no part can be moved into a locked layer. Unlock the
//! layer first. Commands on the layer itself are not held back by its lock.
//! A part's size is partly its stock's, so [`Command::ReplaceStock`] is
//! refused too where it would change the size of a part in a locked layer.
//! A joint cuts its parts, so adding, removing or replacing one is refused
//! when either of its parts is in a locked layer.
//!
//! A part that a joint names cannot be removed. [`Command::remove_parts`]
//! removes parts together with their joints, as one step.

use crate::document::{
    already_joined, check_layer, check_saw, check_size, check_sizing, check_species, check_stock,
    check_text, same_parts,
};
use crate::{
    Document, GroupId, Joint, JointId, Layer, LayerId, Length, ModelError, Part, PartId, Placement,
    Saw, Side, Sizing, Species, SpeciesId, Stock, StockId, Units, Visibility,
};

/// One change to a document.
///
/// `at` in the commands that add something is the place in the list where
/// it goes, counted from 0, and may be at most the length of the list. The
/// helpers [`Command::add_part`] and [`Command::add_layer`] add at the end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Add a part. Its number must be free, and its stock, species and
    /// layer must be in the document.
    AddPart {
        /// The part.
        part: Part,
        /// Its place in the list of parts.
        at: usize,
    },
    /// Remove a part. No joint may name it: see [`Command::remove_parts`].
    RemovePart(PartId),
    /// Give a part another name.
    SetPartName {
        /// The part.
        part: PartId,
        /// The new name.
        name: String,
    },
    /// Set a part's length from shoulder to shoulder.
    SetLength {
        /// The part.
        part: PartId,
        /// The new length.
        length: Length,
    },
    /// Set where one side of a part's section comes from.
    SetSizing {
        /// The part.
        part: PartId,
        /// Which side.
        side: Side,
        /// The stock's size, or the part's own.
        sizing: Sizing,
    },
    /// Put a part somewhere else, or turn it.
    SetPlacement {
        /// The part.
        part: PartId,
        /// Where it is to stand.
        placement: Placement,
    },
    /// Make a part of another species.
    SetSpecies {
        /// The part.
        part: PartId,
        /// The species, which must be in the document.
        species: SpeciesId,
    },
    /// Move a part to another layer.
    SetLayer {
        /// The part.
        part: PartId,
        /// The layer, which must be in the document.
        layer: LayerId,
    },
    /// Put a part in a group, or take it out of the one it is in
    /// (`docs/adr/0018-groups-and-what-the-view-leaves-out.md`). Any number
    /// will do: a group is only the parts that carry its number.
    SetGroup {
        /// The part.
        part: PartId,
        /// The group it is to be in, or `None` for none.
        group: Option<GroupId>,
    },
    /// Add a layer. Its number must be free.
    AddLayer {
        /// The layer.
        layer: Layer,
        /// Its place in the list of layers.
        at: usize,
    },
    /// Remove a layer that holds no parts. The last layer stays.
    RemoveLayer(LayerId),
    /// Give a layer another name.
    SetLayerName {
        /// The layer.
        layer: LayerId,
        /// The new name.
        name: String,
    },
    /// Set how a layer's parts are drawn.
    SetVisibility {
        /// The layer.
        layer: LayerId,
        /// Shown, ghosted or hidden.
        visibility: Visibility,
    },
    /// Lock or unlock a layer.
    SetLocked {
        /// The layer.
        layer: LayerId,
        /// Whether its parts are kept from being changed.
        locked: bool,
    },
    /// Move a layer to another place in the user's order.
    MoveLayer {
        /// The layer.
        layer: LayerId,
        /// The place it is to have, counted from 0.
        to: usize,
    },
    /// Add a kind of stock. Its key must be free.
    AddStock {
        /// The stock.
        stock: Stock,
        /// Its place in the list of stock.
        at: usize,
    },
    /// Remove a kind of stock that no part is cut from.
    RemoveStock(StockId),
    /// Replace the stock that has this stock's key, for instance to hold a
    /// thickness the user measured. Every part cut from it must still be in
    /// order afterwards, and no part in a locked layer may change size by
    /// it: a part that takes a side as the stock comes follows the stock.
    ReplaceStock(Stock),
    /// Add a species. Its key must be free.
    AddSpecies {
        /// The species.
        species: Species,
        /// Its place in the list of species.
        at: usize,
    },
    /// Remove a species that no part is made of and that is not the usual
    /// one.
    RemoveSpecies(SpeciesId),
    /// Replace the species that has this species' key.
    ReplaceSpecies(Species),
    /// Show lengths in other units. Nothing else changes.
    SetUnits(Units),
    /// Set the species a new part gets. Parts that exist keep theirs.
    SetDefaultSpecies(SpeciesId),
    /// Set the saw: the width of its blade, and whether a cutting layout
    /// leaves room for it. No part changes size by it.
    SetSaw(Saw),
    /// Add a joint. Its number must be free, its two parts must be in the
    /// document, and no other joint may join the same two.
    AddJoint {
        /// The joint.
        joint: Joint,
        /// Its place in the list of joints.
        at: usize,
    },
    /// Remove a joint. Its parts go back to their stored sizes.
    RemoveJoint(JointId),
    /// Replace the joint that has this joint's number: to set or clear one
    /// of its values, to change which part does what, or to make it a joint
    /// of another kind.
    ReplaceJoint(Joint),
    /// Several commands as one: all of them, in order, or none.
    All(Vec<Command>),
}

impl Command {
    /// Adds `part` at the end of the list of parts.
    #[must_use]
    pub fn add_part(document: &Document, part: Part) -> Self {
        Self::AddPart {
            part,
            at: document.parts().len(),
        }
    }

    /// Adds `layer` at the end of the list of layers.
    #[must_use]
    pub fn add_layer(document: &Document, layer: Layer) -> Self {
        Self::AddLayer {
            layer,
            at: document.layers().len(),
        }
    }

    /// Adds `joint` at the end of the list of joints.
    #[must_use]
    pub fn add_joint(document: &Document, joint: Joint) -> Self {
        Self::AddJoint {
            joint,
            at: document.joints().len(),
        }
    }

    /// Removes `parts`, and first every joint that names one of them, as
    /// one step. Undoing it brings the parts back and then their joints.
    #[must_use]
    pub fn remove_parts(document: &Document, parts: &[PartId]) -> Self {
        let mut commands: Vec<Self> = document
            .joints()
            .iter()
            .filter(|joint| parts.iter().any(|part| joint.meeting.joins(*part)))
            .map(|joint| Self::RemoveJoint(joint.id))
            .collect();
        commands.extend(parts.iter().copied().map(Self::RemovePart));
        Self::All(commands)
    }

    /// Adds a part of a stock that a catalogue offers, bringing the stock
    /// and the species into the project first if they are not there yet. A
    /// stock or species the project already has under that key is left as
    /// it is.
    #[must_use]
    pub fn place(document: &Document, part: Part, stock: &Stock, species: &Species) -> Self {
        let mut commands = Vec::new();
        if document.stock(&stock.id).is_none() {
            commands.push(Self::AddStock {
                stock: stock.clone(),
                at: document.all_stock().len(),
            });
        }
        if document.species(&species.id).is_none() {
            commands.push(Self::AddSpecies {
                species: species.clone(),
                at: document.all_species().len(),
            });
        }
        commands.push(Self::add_part(document, part));
        Self::All(commands)
    }
}

impl Document {
    /// Makes one change.
    ///
    /// On success the document holds the change, and the command that is
    /// returned undoes exactly it: applying that one gives back a document
    /// equal to the one before.
    ///
    /// # Errors
    ///
    /// The rule the command would break. The document is then unchanged.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm for each command, each a few lines; splitting them apart would hide \
                  that every command is checked before it changes anything"
    )]
    pub fn apply(&mut self, command: Command) -> Result<Command, ModelError> {
        match command {
            Command::AddPart { part, at } => {
                check_place(at, self.held.parts.len())?;
                if self.part(part.id).is_some() {
                    return Err(ModelError::DuplicatePart(part.id));
                }
                self.check_part(&part)?;
                self.unlocked(part.layer)?;
                let id = part.id;
                self.held.parts.insert(at, part);
                Ok(Command::RemovePart(id))
            }
            Command::RemovePart(id) => {
                let at = self.changeable_part(id)?;
                if let Some(joint) = self.joints_of(id).next() {
                    return Err(ModelError::PartJoined {
                        part: id,
                        joint: joint.id,
                    });
                }
                let part = self.held.parts.remove(at);
                Ok(Command::AddPart { part, at })
            }
            Command::SetPartName { part, name } => {
                let at = self.changeable_part(part)?;
                check_text("a part's name", &name)?;
                let name = std::mem::replace(&mut self.held.parts[at].name, name);
                Ok(Command::SetPartName { part, name })
            }
            Command::SetLength { part, length } => {
                let at = self.changeable_part(part)?;
                check_size("a part's length", length)?;
                let length = std::mem::replace(&mut self.held.parts[at].length, length);
                Ok(Command::SetLength { part, length })
            }
            Command::SetSizing { part, side, sizing } => {
                let at = self.changeable_part(part)?;
                let mut changed = self.held.parts[at].clone();
                let before = std::mem::replace(
                    match side {
                        Side::Width => &mut changed.width,
                        Side::Thickness => &mut changed.thickness,
                    },
                    sizing,
                );
                let stock = self
                    .stock(&changed.stock)
                    .ok_or_else(|| ModelError::NoSuchStock(changed.stock.clone()))?;
                check_sizing(&changed, side, stock)?;
                self.held.parts[at] = changed;
                Ok(Command::SetSizing {
                    part,
                    side,
                    sizing: before,
                })
            }
            Command::SetPlacement { part, placement } => {
                let at = self.changeable_part(part)?;
                let mut changed = self.held.parts[at].clone();
                let placement = std::mem::replace(&mut changed.placement, placement);
                self.check_part(&changed)?;
                self.held.parts[at] = changed;
                Ok(Command::SetPlacement { part, placement })
            }
            Command::SetSpecies { part, species } => {
                let at = self.changeable_part(part)?;
                if self.species(&species).is_none() {
                    return Err(ModelError::NoSuchSpecies(species));
                }
                let species = std::mem::replace(&mut self.held.parts[at].species, species);
                Ok(Command::SetSpecies { part, species })
            }
            Command::SetLayer { part, layer } => {
                let at = self.changeable_part(part)?;
                self.layer_place(layer)?;
                self.unlocked(layer)?;
                let layer = std::mem::replace(&mut self.held.parts[at].layer, layer);
                Ok(Command::SetLayer { part, layer })
            }
            Command::SetGroup { part, group } => {
                let at = self.changeable_part(part)?;
                let group = std::mem::replace(&mut self.held.parts[at].group, group);
                Ok(Command::SetGroup { part, group })
            }
            Command::AddLayer { layer, at } => {
                check_place(at, self.held.layers.len())?;
                if self.layer(layer.id).is_some() {
                    return Err(ModelError::DuplicateLayer(layer.id));
                }
                check_layer(&layer)?;
                let id = layer.id;
                self.held.layers.insert(at, layer);
                Ok(Command::RemoveLayer(id))
            }
            Command::RemoveLayer(id) => {
                let at = self.layer_place(id)?;
                if self.parts_in(id).next().is_some() {
                    return Err(ModelError::LayerInUse {
                        layer: id,
                        name: self.held.layers[at].name.clone(),
                    });
                }
                if self.held.layers.len() == 1 {
                    return Err(ModelError::LastLayer);
                }
                let layer = self.held.layers.remove(at);
                Ok(Command::AddLayer { layer, at })
            }
            Command::SetLayerName { layer, name } => {
                let at = self.layer_place(layer)?;
                check_text("a layer's name", &name)?;
                let name = std::mem::replace(&mut self.held.layers[at].name, name);
                Ok(Command::SetLayerName { layer, name })
            }
            Command::SetVisibility { layer, visibility } => {
                let at = self.layer_place(layer)?;
                let visibility =
                    std::mem::replace(&mut self.held.layers[at].visibility, visibility);
                Ok(Command::SetVisibility { layer, visibility })
            }
            Command::SetLocked { layer, locked } => {
                let at = self.layer_place(layer)?;
                let locked = std::mem::replace(&mut self.held.layers[at].locked, locked);
                Ok(Command::SetLocked { layer, locked })
            }
            Command::MoveLayer { layer, to } => {
                let from = self.layer_place(layer)?;
                if to >= self.held.layers.len() {
                    return Err(ModelError::BadIndex {
                        index: to,
                        len: self.held.layers.len(),
                    });
                }
                let moved = self.held.layers.remove(from);
                self.held.layers.insert(to, moved);
                Ok(Command::MoveLayer { layer, to: from })
            }
            Command::AddStock { stock, at } => {
                check_place(at, self.held.stock.len())?;
                if self.stock(&stock.id).is_some() {
                    return Err(ModelError::DuplicateStock(stock.id));
                }
                check_stock(&stock)?;
                let id = stock.id.clone();
                self.held.stock.insert(at, stock);
                Ok(Command::RemoveStock(id))
            }
            Command::RemoveStock(id) => {
                let at = self.stock_place(&id)?;
                if self.held.parts.iter().any(|part| part.stock == id) {
                    return Err(ModelError::StockInUse(id));
                }
                let stock = self.held.stock.remove(at);
                Ok(Command::AddStock { stock, at })
            }
            Command::ReplaceStock(stock) => {
                let at = self.stock_place(&stock.id)?;
                check_stock(&stock)?;
                let held = &self.held.stock[at];
                for part in self.held.parts.iter().filter(|part| part.stock == stock.id) {
                    check_sizing(part, Side::Width, &stock)?;
                    check_sizing(part, Side::Thickness, &stock)?;
                    // A part that takes a side as its stock comes changes
                    // size with the stock, and a part in a locked layer is
                    // not changed. A part whose size stays as it is does
                    // not hold the stock back.
                    if part.size(held) != part.size(&stock) {
                        self.unlocked(part.layer)?;
                    }
                }
                let stock = std::mem::replace(&mut self.held.stock[at], stock);
                Ok(Command::ReplaceStock(stock))
            }
            Command::AddSpecies { species, at } => {
                check_place(at, self.held.species.len())?;
                if self.species(&species.id).is_some() {
                    return Err(ModelError::DuplicateSpecies(species.id));
                }
                check_species(&species)?;
                let id = species.id.clone();
                self.held.species.insert(at, species);
                Ok(Command::RemoveSpecies(id))
            }
            Command::RemoveSpecies(id) => {
                let at = self.species_place(&id)?;
                let in_use = self.held.default_species == id
                    || self.held.parts.iter().any(|part| part.species == id);
                if in_use {
                    return Err(ModelError::SpeciesInUse(id));
                }
                let species = self.held.species.remove(at);
                Ok(Command::AddSpecies { species, at })
            }
            Command::ReplaceSpecies(species) => {
                let at = self.species_place(&species.id)?;
                check_species(&species)?;
                let species = std::mem::replace(&mut self.held.species[at], species);
                Ok(Command::ReplaceSpecies(species))
            }
            Command::SetUnits(units) => {
                let units = std::mem::replace(&mut self.held.units, units);
                Ok(Command::SetUnits(units))
            }
            Command::SetDefaultSpecies(species) => {
                self.species_place(&species)?;
                let species = std::mem::replace(&mut self.held.default_species, species);
                Ok(Command::SetDefaultSpecies(species))
            }
            Command::SetSaw(saw) => {
                check_saw(saw)?;
                let saw = std::mem::replace(&mut self.held.saw, saw);
                Ok(Command::SetSaw(saw))
            }
            Command::AddJoint { joint, at } => {
                check_place(at, self.held.joints.len())?;
                if self.joint(joint.id).is_some() {
                    return Err(ModelError::DuplicateJoint(joint.id));
                }
                self.check_joint(&joint)?;
                if let Some(earlier) = self
                    .held
                    .joints
                    .iter()
                    .find(|earlier| same_parts(earlier, &joint))
                {
                    return Err(already_joined(&joint, earlier));
                }
                self.joint_unlocked(&joint)?;
                let id = joint.id;
                self.held.joints.insert(at, joint);
                Ok(Command::RemoveJoint(id))
            }
            Command::RemoveJoint(id) => {
                let at = self.joint_place(id)?;
                self.joint_unlocked(&self.held.joints[at])?;
                let joint = self.held.joints.remove(at);
                Ok(Command::AddJoint { joint, at })
            }
            Command::ReplaceJoint(joint) => {
                let at = self.joint_place(joint.id)?;
                self.check_joint(&joint)?;
                if let Some(earlier) = self
                    .held
                    .joints
                    .iter()
                    .find(|earlier| earlier.id != joint.id && same_parts(earlier, &joint))
                {
                    return Err(already_joined(&joint, earlier));
                }
                // The parts it had lose its cut and the parts it gets take
                // one, so none of them may be locked.
                self.joint_unlocked(&self.held.joints[at])?;
                self.joint_unlocked(&joint)?;
                let joint = std::mem::replace(&mut self.held.joints[at], joint);
                Ok(Command::ReplaceJoint(joint))
            }
            Command::All(commands) => {
                let before = self.clone();
                let mut undo = Vec::with_capacity(commands.len());
                for command in commands {
                    match self.apply(command) {
                        Ok(inverse) => undo.push(inverse),
                        Err(error) => {
                            *self = before;
                            return Err(error);
                        }
                    }
                }
                // Undoing goes back through the changes last first.
                undo.reverse();
                Ok(Command::All(undo))
            }
        }
    }

    /// The place of a part that may be changed: it exists, and its layer is
    /// not locked.
    fn changeable_part(&self, id: PartId) -> Result<usize, ModelError> {
        let at = self
            .held
            .parts
            .iter()
            .position(|part| part.id == id)
            .ok_or(ModelError::NoSuchPart(id))?;
        self.unlocked(self.held.parts[at].layer)?;
        Ok(at)
    }

    fn unlocked(&self, layer: LayerId) -> Result<(), ModelError> {
        match self.layer(layer) {
            Some(layer) if layer.locked => Err(ModelError::LayerLocked {
                layer: layer.id,
                name: layer.name.clone(),
            }),
            _ => Ok(()),
        }
    }

    /// Refuses if either part of `joint` is in a locked layer.
    fn joint_unlocked(&self, joint: &Joint) -> Result<(), ModelError> {
        for part in joint.meeting.parts() {
            if let Some(part) = self.part(part) {
                self.unlocked(part.layer)?;
            }
        }
        Ok(())
    }

    fn joint_place(&self, id: JointId) -> Result<usize, ModelError> {
        self.held
            .joints
            .iter()
            .position(|joint| joint.id == id)
            .ok_or(ModelError::NoSuchJoint(id))
    }

    fn layer_place(&self, id: LayerId) -> Result<usize, ModelError> {
        self.held
            .layers
            .iter()
            .position(|layer| layer.id == id)
            .ok_or(ModelError::NoSuchLayer(id))
    }

    fn stock_place(&self, id: &StockId) -> Result<usize, ModelError> {
        self.held
            .stock
            .iter()
            .position(|stock| stock.id == *id)
            .ok_or_else(|| ModelError::NoSuchStock(id.clone()))
    }

    fn species_place(&self, id: &SpeciesId) -> Result<usize, ModelError> {
        self.held
            .species
            .iter()
            .position(|species| species.id == *id)
            .ok_or_else(|| ModelError::NoSuchSpecies(id.clone()))
    }
}

/// A place to add at: at most the length of the list.
fn check_place(index: usize, len: usize) -> Result<(), ModelError> {
    if index <= len {
        Ok(())
    } else {
        Err(ModelError::BadIndex { index, len })
    }
}
