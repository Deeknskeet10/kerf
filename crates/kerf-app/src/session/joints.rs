// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Joints: making one, changing it, taking it away, and picking it.
//!
//! Nothing here knows a kind of joint. What can join two parts, what a
//! joint's parameters are and what they are called all come from the
//! session's [`Registry`] and the kinds' own declarations, so a kind added
//! to the registry is joined, changed and shown with no change here
//! (`AGENTS.md`: a new joint must not need UI changes).
//!
//! Each change is one command, run as one undo step with a label that says
//! what it did, and the document refuses it when a part is in a locked
//! layer.

use std::collections::BTreeSet;

use kerf_core::{Command, Joint, JointId, Meeting, Member, PartId, Value};
use kerf_joints::{JointKind, Offer, Offers, Param, Says, detect, new_joint_as, offers, swapped};

use super::{Change, Revision, Session, SessionError};

/// What Delete removed: the current joint, or the selected parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deleted {
    /// The current joint. Its parts are left as they were.
    Joint,
    /// This many parts, and every joint that named one of them.
    Parts(usize),
}

impl Session {
    /// The two selected parts, the lower number first.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotTwoParts`] unless exactly two are selected.
    pub fn selected_pair(&self) -> Result<[PartId; 2], SessionError> {
        let mut selected = self.selection.iter().copied();
        match (selected.next(), selected.next(), selected.next()) {
            (Some(one), Some(other), None) => Ok([one, other]),
            _ => Err(SessionError::NotTwoParts),
        }
    }

    /// Joins the two selected parts with the kind whose key is `kind`, as
    /// one step, and makes the new joint the current one. The parts meet
    /// as detection proposes; nothing is set, so every value is worked out.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotTwoParts`], [`SessionError::UnknownKind`],
    /// [`SessionError::AlreadyJoined`], [`SessionError::DoNotMeet`] and
    /// [`SessionError::DoesNotFit`] with the engine's reason, and the
    /// document's refusal, as for a part in a locked layer.
    #[cfg(test)]
    pub fn join(&mut self, kind: &str) -> Result<JointId, SessionError> {
        self.join_as(kind, None)
    }

    /// Joins the two selected parts as [`Session::join`] does, with the
    /// settings of the kind's named entry at `entry` set
    /// (`docs/adr/0021-the-library-and-joining-several.md`). With `None`
    /// nothing is set. The joint does not remember the entry.
    ///
    /// # Errors
    ///
    /// As for [`Session::join`], and [`SessionError::DoesNotFit`] where the
    /// entry's settings make the joint wrong for these parts.
    pub fn join_as(&mut self, kind: &str, entry: Option<usize>) -> Result<JointId, SessionError> {
        let [one, other] = self.selected_pair()?;
        let document = self.document();
        if let Some(joint) = document.joint_between(one, other) {
            return Err(SessionError::AlreadyJoined {
                parts: self.pair_names([one, other]),
                kind: lower_first(&self.kind_name(&joint.kind)),
            });
        }
        let registry = self.registry();
        let found = registry
            .kind(kind)
            .ok_or_else(|| SessionError::UnknownKind(kind.to_owned()))?;
        let found_offers = offers(document, registry, one, other);
        let meeting = found_offers
            .meeting
            .map_err(|why| SessionError::DoNotMeet(why.show(document)))?;
        let name = entry_name(found, entry);
        if let Some(Err(why)) = found_offers
            .kinds
            .iter()
            .find(|offer| offer.key == kind)
            .map(|offer| fits_as(offer, entry))
        {
            return Err(SessionError::DoesNotFit {
                kind: lower_first(name),
                why: why.show(document),
            });
        }
        let joint = new_joint_as(document, found, entry, meeting);
        let id = joint.id;
        let label = format!(
            "Join {}: {}",
            self.pair_names(meeting.parts()),
            lower_first(name)
        );
        let command = Command::add_joint(document, joint);
        self.run(label, command)?;
        self.current_joint = Some(id);
        Ok(id)
    }

    /// Every place where two of `parts` meet, for joining them all at once
    /// (`docs/adr/0021-the-library-and-joining-several.md`): each pair that
    /// meets and has no joint yet, with what fits it and, where one of its
    /// parts is on a locked layer, why it cannot be joined; and how many
    /// pairs meet and are joined already. Pairs come in the order of their
    /// part numbers.
    ///
    /// It is worked out once for a choice: the chooser shows it and joining
    /// uses it ([`Session::join_among`]). It holds the revision it was
    /// worked out for, so that one worked out for a project that has since
    /// changed is known as such and worked out again. The window works it
    /// out on a thread of its own ([`work_out_among`], `crate::places`),
    /// and never here: it can take far longer than a frame. This is for the
    /// tests of joining, which have no window.
    #[cfg(test)]
    #[must_use]
    pub fn meetings_among(&self, parts: &[PartId]) -> Among {
        // Nothing gives it up, so it is always worked out to its end.
        work_out_among(
            self.document(),
            self.registry(),
            self.revision(),
            parts,
            &|| true,
        )
        .unwrap_or_else(|| Among::nothing(self.revision(), parts))
    }

    /// Joins the selected parts, three or more, as [`Session::join_among`]
    /// does, with the places where they meet worked out now, on this
    /// thread: for the tests of joining, as [`Session::meetings_among`] is.
    ///
    /// # Errors
    ///
    /// [`SessionError::TooFewToJoin`], and as for [`Session::join_among`].
    #[cfg(test)]
    pub fn join_several(
        &mut self,
        kind: &str,
        entry: Option<usize>,
    ) -> Result<Joined, SessionError> {
        let parts: Vec<PartId> = self.selection.iter().copied().collect();
        if parts.len() < 3 {
            return Err(SessionError::TooFewToJoin);
        }
        let among = self.meetings_among(&parts);
        self.join_among(kind, entry, &among)
    }

    /// Joins the parts of `among`, three or more, with the kind `kind` and
    /// its named entry at `entry`, at every place where two of them meet
    /// with no joint yet and it fits, as one step that undoes as one. A
    /// place with a part on a locked layer is left, as one the kind does
    /// not fit is, and the chooser counts it so. The joints made and the
    /// places left without one are said. Where any is left, the parts at
    /// those places become the selection.
    ///
    /// `among` is what the chooser showed. If the project has changed since
    /// it was worked out, as by an undo, nothing is joined by what no
    /// longer holds: it is refused, and the window asks the places' worker
    /// again (`crate::places`). It is not worked out again here, since that
    /// can take far longer than a frame.
    ///
    /// # Errors
    ///
    /// [`SessionError::TooFewToJoin`], [`SessionError::UnknownKind`],
    /// [`SessionError::Stale`] where `among` is for a state that has passed,
    /// [`SessionError::FitsNoMeeting`] where it fits none of them that can
    /// be changed, and the document's refusal: then nothing is joined.
    pub fn join_among(
        &mut self,
        kind: &str,
        entry: Option<usize>,
        among: &Among,
    ) -> Result<Joined, SessionError> {
        if among.parts.len() < 3 {
            return Err(SessionError::TooFewToJoin);
        }
        let found = self
            .registry()
            .kind(kind)
            .ok_or_else(|| SessionError::UnknownKind(kind.to_owned()))?;
        let name = entry_name(found, entry);
        if among.revision != self.revision() {
            return Err(SessionError::Stale);
        }
        let mut fitting = Vec::new();
        let mut left = Vec::new();
        let mut locked = 0;
        for open in &among.open {
            let fits = open
                .offers
                .kinds
                .iter()
                .find(|offer| offer.key == kind)
                .is_some_and(|offer| fits_as(offer, entry).is_ok());
            match (open.offers.meeting.as_ref(), fits, &open.locked) {
                (Ok(meeting), true, None) => fitting.push(*meeting),
                (_, true, Some(_)) => {
                    locked += 1;
                    left.push(open.pair);
                }
                _ => left.push(open.pair),
            }
        }
        if fitting.is_empty() {
            return Err(SessionError::FitsNoMeeting {
                kind: lower_first(name),
            });
        }
        // Each joint is worked out on the project as the ones before it
        // leave it, so that each has a number of its own.
        let mut scratch = self.document().clone();
        let mut commands = Vec::with_capacity(fitting.len());
        for meeting in fitting {
            let joint = new_joint_as(&scratch, found, entry, meeting);
            let command = Command::add_joint(&scratch, joint);
            scratch.apply(command.clone())?;
            commands.push(command);
        }
        let joined = Joined {
            made: commands.len(),
            left,
            locked,
        };
        let label = format!(
            "Join {} parts: {} at {}",
            among.parts.len(),
            lower_first(name),
            count_of(joined.made, "meeting", "meetings")
        );
        self.run(label, Command::All(commands))?;
        self.current_joint = None;
        // What is still to do is left in hand: the parts at the places
        // left without a joint are selected, so that the next J offers
        // what fits there. With none left, the selection stays.
        if !joined.left.is_empty() {
            self.selection = joined.left.iter().flatten().copied().collect();
        }
        Ok(joined)
    }

    /// Makes `joint` the current one and selects both its parts, so that
    /// they move together. This is what a click on the joint's mark does.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoSuchJoint`], and [`SessionError::CannotPick`] if
    /// one of its parts is in a layer that is hidden or a ghost: such a
    /// part cannot be picked, and neither can the joint.
    pub fn select_joint(&mut self, joint: JointId) -> Result<(), SessionError> {
        let held = self.joint(joint)?;
        let parts = held.meeting.parts();
        if let Some(hidden) = parts.into_iter().find(|part| !self.can_select(*part)) {
            return Err(SessionError::CannotPick(self.part_name(hidden)));
        }
        self.selection = parts.into_iter().collect();
        self.current_joint = Some(joint);
        Ok(())
    }

    /// Grows the selection to every part that can be reached from it
    /// through joints, and to no other. Returns how many parts are then
    /// selected. A part that cannot be picked is passed through and not
    /// selected.
    pub fn select_joined(&mut self) -> usize {
        let document = self.editor.document();
        let mut reached: BTreeSet<PartId> = self.selection.clone();
        let mut waiting: Vec<PartId> = reached.iter().copied().collect();
        while let Some(part) = waiting.pop() {
            for joint in document.joints_of(part) {
                for next in joint.meeting.parts() {
                    if reached.insert(next) {
                        waiting.push(next);
                    }
                }
            }
        }
        reached.retain(|part| self.can_select(*part));
        self.selection = reached;
        self.current_joint = None;
        self.selection.len()
    }

    /// Removes `joint`, as one step. Its parts stay where they are, at
    /// their stored sizes, and stay selected.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoSuchJoint`], and the document's refusal if one of
    /// its parts is in a locked layer.
    pub fn remove_joint(&mut self, joint: JointId) -> Result<(), SessionError> {
        let held = self.joint(joint)?;
        let label = format!(
            "Remove the joint between {}: {}",
            self.pair_names(held.meeting.parts()),
            lower_first(&self.kind_name(&held.kind))
        );
        self.run(label, Command::RemoveJoint(joint))?;
        if self.current_joint == Some(joint) {
            self.current_joint = None;
        }
        Ok(())
    }

    /// Delete: removes the current joint if there is one, and otherwise the
    /// selected parts with their joints. Each is one step.
    ///
    /// # Errors
    ///
    /// As for [`Session::remove_joint`] and [`Session::delete_selected`].
    pub fn delete(&mut self) -> Result<Deleted, SessionError> {
        match self.current_joint {
            Some(joint) => {
                self.remove_joint(joint)?;
                Ok(Deleted::Joint)
            }
            None => self.delete_selected().map(Deleted::Parts),
        }
    }

    /// The change that sets the parameter `key` of `joint` to `value`, or
    /// leaves it to be worked out if `value` is `None`. It is not made: the
    /// panel shows what it would do before it is.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoSuchJoint`], [`SessionError::UnknownKind`] and
    /// [`SessionError::NoSuchParam`].
    pub fn joint_value_change(
        &self,
        joint: JointId,
        key: &str,
        value: Option<Value>,
    ) -> Result<Change, SessionError> {
        let held = self.joint(joint)?;
        let param = self.param(held, key)?;
        // Lowered before the names go in, so that a part's name keeps its
        // capital where the label starts with it.
        let label = self.named(held.meeting.parts(), &lower_first(param.label));
        let label = match value {
            Some(_) => format!("Change {label}"),
            None => format!("Work out {label} again"),
        };
        let changed = held.clone().with_setting(key, value);
        Ok(Change {
            label,
            command: Command::ReplaceJoint(changed),
            select: self.selection.clone(),
            revision: self.revision(),
            said: String::new(),
        })
    }

    /// Sets the parameter `key` of `joint` to `value`, or leaves it to be
    /// worked out if `value` is `None`, as one step. Returns whether the
    /// project changed.
    ///
    /// # Errors
    ///
    /// As for [`Session::joint_value_change`], and the document's refusal:
    /// a locked layer, a length beyond what a project holds.
    pub fn set_joint_value(
        &mut self,
        joint: JointId,
        key: &str,
        value: Option<Value>,
    ) -> Result<bool, SessionError> {
        let change = self.joint_value_change(joint, key, value)?;
        self.run(change.label, change.command)
    }

    /// The other reading of how the parts of `joint` meet, where there is
    /// one: which part takes the tenon, which face of a cross is cut.
    #[must_use]
    pub fn swap_of(&self, joint: JointId) -> Option<Meeting> {
        let held = self.document().joint(joint)?;
        swapped(self.document(), &held.meeting)
    }

    /// Replaces how the parts of `joint` meet by the other reading, as one
    /// step. Its kind and its settings are kept.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoSuchJoint`], [`SessionError::NoSwap`] where the
    /// parts can be read only the one way, and the document's refusal.
    pub fn swap_joint(&mut self, joint: JointId) -> Result<(), SessionError> {
        let held = self.joint(joint)?;
        let meeting = self.swap_of(joint).ok_or(SessionError::NoSwap)?;
        let label = format!(
            "Swap the parts of the joint between {}",
            self.pair_names(held.meeting.parts())
        );
        let swapped = Joint {
            meeting,
            ..held.clone()
        };
        self.run(label, Command::ReplaceJoint(swapped))?;
        Ok(())
    }

    /// Fits `joint` again to the parts as they now stand: how they meet is
    /// found anew and stored in place of the old meeting, as one step. Its
    /// kind and its settings are kept. For a joint whose parts were moved
    /// so that they no longer meet the way it says.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoSuchJoint`]; [`SessionError::DoNotMeet`] where the
    /// parts do not meet at all; [`SessionError::MeetsAsItSays`] where they
    /// meet the way the joint says already; [`SessionError::DoesNotFit`]
    /// where its kind does not take the new meeting; and the document's
    /// refusal.
    pub fn fit_again(&mut self, joint: JointId) -> Result<(), SessionError> {
        let held = self.joint(joint)?.clone();
        let document = self.document();
        let [one, other] = held.meeting.parts();
        let meeting = detect(document, one, other)
            .map_err(|why| SessionError::DoNotMeet(why.show(document)))?;
        if meeting == held.meeting {
            return Err(SessionError::MeetsAsItSays);
        }
        let kind = self
            .registry()
            .kind(&held.kind)
            .ok_or_else(|| SessionError::UnknownKind(held.kind.clone()))?;
        let site = kerf_joints::Site::of(document, &meeting)
            .map_err(|why| SessionError::DoNotMeet(why.show(document)))?;
        kind.accepts(&site)
            .map_err(|why| SessionError::DoesNotFit {
                kind: lower_first(kind.name()),
                why: why.show(document),
            })?;
        let label = format!(
            "Fit the joint between {} again",
            self.pair_names(held.meeting.parts())
        );
        self.run(label, Command::ReplaceJoint(Joint { meeting, ..held }))?;
        Ok(())
    }

    /// The name of the kind with this key, or the key itself in quotes for a
    /// kind this Kerf does not know.
    #[must_use]
    pub fn kind_name(&self, key: &str) -> String {
        self.registry().kind(key).map_or_else(
            || format!("\u{201c}{key}\u{201d}"),
            |kind| kind.name().to_owned(),
        )
    }

    /// Two parts by their names: "Rail and Leg 1".
    #[must_use]
    pub fn pair_names(&self, parts: [PartId; 2]) -> String {
        format!(
            "{} and {}",
            self.part_name(parts[0]),
            self.part_name(parts[1])
        )
    }

    /// A kind's text (a setting's label, its help, a choice's label) with
    /// `{first}` and `{second}` put as the names of `parts`, the joint's
    /// two parts in the order of its meeting: "{first}" is "Rail".
    /// Filled by `kerf_joints::naming`, the one way Kerf fills them.
    #[must_use]
    pub fn named(&self, parts: [PartId; 2], text: &str) -> String {
        let names = parts.map(|part| self.part_name(part));
        kerf_joints::naming(text, [names[0].as_str(), names[1].as_str()]).into_owned()
    }

    /// A message from the engine, as text for this project.
    #[must_use]
    pub fn show_says(&self, says: &Says) -> String {
        says.show(self.document())
    }

    /// The joint with this number.
    fn joint(&self, joint: JointId) -> Result<&Joint, SessionError> {
        self.document()
            .joint(joint)
            .ok_or(SessionError::NoSuchJoint(joint))
    }

    /// The parameter `key` of the kind of `joint`.
    fn param(&self, joint: &Joint, key: &str) -> Result<&'static Param, SessionError> {
        let kind: &dyn JointKind = self
            .registry()
            .kind(&joint.kind)
            .ok_or_else(|| SessionError::UnknownKind(joint.kind.clone()))?;
        kind.params()
            .iter()
            .find(|param| param.key == key)
            .ok_or_else(|| SessionError::NoSuchParam(key.to_owned()))
    }
}

/// Every place where two of `parts` meet in `document`, as
/// [`Session::meetings_among`] says, for the state of the project
/// `revision`, with how each kind of `registry` and each of its entries
/// does at them. It needs nothing of the window, so that it can be worked
/// out on a thread of its own. `go_on` is asked between one pair and the
/// next whether it is still wanted; once it says no, it is given up and
/// `None` is returned.
pub fn work_out_among(
    document: &kerf_core::Document,
    registry: &kerf_joints::Registry,
    revision: Revision,
    parts: &[PartId],
    go_on: &dyn Fn() -> bool,
) -> Option<Among> {
    let mut among = Among::nothing(revision, parts);
    let sorted = among.parts.clone();
    for (place, one) in sorted.iter().enumerate() {
        for other in &sorted[place + 1..] {
            if !go_on() {
                return None;
            }
            if document.joint_between(*one, *other).is_some() {
                if detect(document, *one, *other).is_ok() {
                    among.joined += 1;
                }
                continue;
            }
            let found = offers(document, registry, *one, *other);
            if found.meeting.is_ok() {
                among.open.push(Open {
                    pair: [*one, *other],
                    offers: found,
                    locked: locked_words(document, *one).or_else(|| locked_words(document, *other)),
                });
            }
        }
    }
    // The places left out for a locked layer are said once, over the list:
    // with the words of the first of them where their parts are on one
    // locked layer, and naming each layer once where they are on more.
    among.locked = among
        .open
        .iter()
        .find_map(|open| open.locked.as_ref())
        .map(|first| {
            let layers = locked_layers(document, &among.open);
            LockedOut {
                places: among
                    .open
                    .iter()
                    .filter(|open| open.locked.is_some())
                    .count(),
                words: if layers.len() > 1 {
                    on_locked_layers(&layers).show(document)
                } else {
                    first.show(document)
                },
            }
        });
    // Counted once, here, and not in every frame the chooser is drawn.
    among.tallies = registry
        .kinds()
        .map(|kind| Tallied {
            key: kind.key(),
            kind: among.tally(document, kind.key(), None),
            entries: (0..kind.variants().len())
                .map(|place| among.tally(document, kind.key(), Some(place)))
                .collect(),
        })
        .collect();
    Some(among)
}

/// Each locked layer that a part of one of `open` is on, once, in the
/// order the places come, with the first such part on it and its name.
fn locked_layers(
    document: &kerf_core::Document,
    open: &[Open],
) -> Vec<(kerf_core::LayerId, PartId, String)> {
    let mut layers: Vec<(kerf_core::LayerId, PartId, String)> = Vec::new();
    for part in open.iter().flat_map(|open| open.pair) {
        if let Some(layer) = document.layer_of(part).filter(|layer| layer.locked)
            && !layers.iter().any(|(id, _, _)| *id == layer.id)
        {
            layers.push((layer.id, part, layer.name.clone()));
        }
    }
    layers
}

/// Why parts on several locked layers cannot be joined, each layer named
/// once with the first part on it: "Leg is on the layer Front legs and
/// Shelf on the layer Shelves, which are locked: unlock them to join
/// these parts." Three or more are listed with commas: "A is on the layer
/// X, B on the layer Y and C on the layer Z".
fn on_locked_layers(layers: &[(kerf_core::LayerId, PartId, String)]) -> Says {
    let mut bits = Vec::new();
    for (place, (_, part, name)) in layers.iter().enumerate() {
        let before = match place {
            0 => "",
            _ if place + 1 == layers.len() => " and ",
            _ => ", ",
        };
        if !before.is_empty() {
            bits.push(kerf_joints::Bit::from(before));
        }
        bits.push(kerf_joints::Bit::from(*part));
        let on = if place == 0 { " is on" } else { " on" };
        bits.push(kerf_joints::Bit::from(format!("{on} the layer {name}")));
    }
    bits.push(kerf_joints::Bit::from(
        ", which are locked: unlock them to join these parts.",
    ));
    Says::of(bits)
}

/// Why `part` cannot be joined, if it is on a locked layer: "Leg 2 is on
/// the layer Legs, which is locked: unlock it to join this part."
fn locked_words(document: &kerf_core::Document, part: PartId) -> Option<Says> {
    let layer = document.layer_of(part).filter(|layer| layer.locked)?;
    Some(kerf_joints::says![
        part,
        format!(
            " is on the layer {}, which is locked: unlock it to join this part.",
            layer.name
        )
    ])
}

/// The places where several parts meet with no joint yet, each with what
/// fits it, and how many places where they meet are joined already, as
/// they were for one state of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Among {
    /// The state of the project it was worked out for.
    pub revision: Revision,
    /// The parts, in the order of their numbers, each once.
    pub parts: Vec<PartId>,
    /// Each pair that meets and has no joint, the lower number first.
    pub open: Vec<Open>,
    /// How many pairs meet and have a joint already.
    pub joined: usize,
    /// How each kind does here, and each of its entries, in the registry's
    /// order.
    pub tallies: Vec<Tallied>,
    /// The places left out because a part at them is on a locked layer,
    /// if any are.
    pub locked: Option<LockedOut>,
}

/// The places where several parts meet that are left out because a part
/// at them is on a locked layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockedOut {
    /// How many.
    pub places: usize,
    /// Why, in the words of the first of them: "Leg is on the layer Front
    /// legs, which is locked: unlock it to join this part."
    pub words: String,
}

impl Among {
    /// How many places where the parts meet with no joint yet can be
    /// joined now: those with no part on a locked layer.
    #[must_use]
    pub fn open_to_join(&self) -> usize {
        self.open.len() - self.locked.as_ref().map_or(0, |locked| locked.places)
    }
}

/// How one kind and each of its named entries do at the places where
/// several parts meet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tallied {
    /// The kind's key.
    pub key: &'static str,
    /// How the kind does as it is.
    pub kind: Tally,
    /// How each of its entries does, in the order of its entries.
    pub entries: Vec<Tally>,
}

/// A place where two parts meet with no joint yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Open {
    /// The two parts, the lower number first.
    pub pair: [PartId; 2],
    /// What can join them.
    pub offers: Offers,
    /// Why they cannot be joined now, where one of them is on a locked
    /// layer. A kind that fits here is counted as not fitting, for this.
    pub locked: Option<Says>,
}

/// How one kind, or one of its named entries, does at the places where
/// several parts meet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tally {
    /// How many of the places it fits.
    pub fits: usize,
    /// How many it does not fit.
    pub fails: usize,
    /// The reason most of the others give that it does not fit, or `None`
    /// where it fits them all.
    pub why_not: Option<Reason>,
}

/// A reason with the parts it names left out, each part a `None`: two
/// reasons of one shape say the same of different parts.
type Shape<'a> = Vec<Option<&'a kerf_joints::Bit>>;

/// The reason most of the places a kind does not fit give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason {
    /// How many places give it. Reasons that differ only in the parts they
    /// name are one reason: "open at the end of Left stile" and "open at
    /// the end of Right stile".
    pub given: usize,
    /// The first place that gives it, its two parts by name.
    pub at: [PartId; 2],
    /// What that place says, in words.
    pub words: String,
}

impl Among {
    /// `parts`, sorted and each once, with nothing found among them yet.
    fn nothing(revision: Revision, parts: &[PartId]) -> Self {
        let mut sorted: Vec<PartId> = parts.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        Self {
            revision,
            parts: sorted,
            open: Vec::new(),
            joined: 0,
            tallies: Vec::new(),
            locked: None,
        }
    }

    /// How the kind `key`, or its named entry at `entry`, does here, as it
    /// was counted when this was worked out: `None` for a kind or an entry
    /// that was not in the registry then.
    #[must_use]
    pub fn tallied(&self, key: &str, entry: Option<usize>) -> Option<&Tally> {
        let kind = self.tallies.iter().find(|tallied| tallied.key == key)?;
        match entry {
            None => Some(&kind.kind),
            Some(place) => kind.entries.get(place),
        }
    }

    /// How the kind `key`, or its named entry at `entry`, does here, at the
    /// places that can be joined now. A place with a part on a locked layer
    /// is not counted: the chooser says once, over its list, that those are
    /// left out ([`Among::locked`]).
    #[must_use]
    pub fn tally(&self, document: &kerf_core::Document, key: &str, entry: Option<usize>) -> Tally {
        let mut fits = 0;
        let mut fails = 0;
        // Each reason with the parts it names left out, how many give it,
        // and the first place that does.
        let mut reasons: Vec<(Shape<'_>, usize, [PartId; 2], &Says)> = Vec::new();
        for open in &self.open {
            let pair = &open.pair;
            let Some(offer) = open.offers.kinds.iter().find(|offer| offer.key == key) else {
                continue;
            };
            if open.locked.is_some() {
                continue;
            }
            match fits_as(offer, entry) {
                Ok(()) => fits += 1,
                Err(why) => {
                    fails += 1;
                    let shape: Shape<'_> = why
                        .bits()
                        .iter()
                        .map(|bit| (!matches!(bit, kerf_joints::Bit::Part(_))).then_some(bit))
                        .collect();
                    match reasons.iter_mut().find(|(seen, ..)| *seen == shape) {
                        Some((_, count, ..)) => *count += 1,
                        None => reasons.push((shape, 1, *pair, why)),
                    }
                }
            }
        }
        // The reason given most; of two given as often, the one met first.
        let why_not = reasons
            .into_iter()
            .rev()
            .max_by_key(|(_, count, ..)| *count)
            .map(|(_, given, at, why)| Reason {
                given,
                at,
                words: why.show(document),
            });
        Tally {
            fits,
            fails,
            why_not,
        }
    }
}

/// What joining several parts at once did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Joined {
    /// How many joints were made.
    pub made: usize,
    /// The places where two of the parts meet that are still without a
    /// joint, by their two parts, in the order they were found.
    pub left: Vec<[PartId; 2]>,
    /// How many of those the kind fits and were left because a part at
    /// them is on a locked layer.
    pub locked: usize,
}

/// Whether a kind's offer fits as it is, or as its named entry at `entry`.
/// An entry the kind does not have fits as the kind does.
#[must_use]
pub fn fits_as(offer: &Offer, entry: Option<usize>) -> &Result<(), Says> {
    entry
        .and_then(|place| offer.entries.get(place))
        .map_or(&offer.fits, |found| &found.fits)
}

/// The name of a kind, or of its named entry at `entry` if it has one.
#[must_use]
pub fn entry_name(kind: &dyn JointKind, entry: Option<usize>) -> &'static str {
    entry
        .and_then(|place| kind.variants().into_iter().nth(place))
        .map_or_else(|| kind.name(), |variant| variant.name)
}

/// "1 meeting" or "4 meetings".
#[must_use]
pub fn count_of(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

/// `meeting` with each part put in the place `copy` gives it, or `None` if
/// `copy` gives one of them none.
pub fn copied_meeting(
    meeting: &Meeting,
    copy: impl Fn(PartId) -> Option<PartId>,
) -> Option<Meeting> {
    let member = |member: Member| Some(Member::new(copy(member.part)?, member.face));
    Some(match *meeting {
        Meeting::Butt { meets, receives } => Meeting::Butt {
            meets: member(meets)?,
            receives: member(receives)?,
        },
        Meeting::Corner {
            meets,
            receives,
            end,
        } => Meeting::Corner {
            meets: member(meets)?,
            receives: member(receives)?,
            end,
        },
        Meeting::Cross { one, other } => Meeting::Cross {
            one: member(one)?,
            other: member(other)?,
        },
        Meeting::Splice { one, other } => Meeting::Splice {
            one: member(one)?,
            other: member(other)?,
        },
        Meeting::EdgeToEdge { one, other } => Meeting::EdgeToEdge {
            one: member(one)?,
            other: member(other)?,
        },
    })
}

/// Words with their first letter in lower case, for the middle of a
/// sentence: "Mortise and tenon" in "Join Rail and Leg 1: mortise and
/// tenon".
#[must_use]
pub fn lower_first(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(letters).collect()
    })
}
