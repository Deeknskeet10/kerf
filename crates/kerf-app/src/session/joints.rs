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
use kerf_joints::{JointKind, Param, Says, detect, new_joint, offers, swapped};

use super::{Change, Session, SessionError};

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
    pub fn join(&mut self, kind: &str) -> Result<JointId, SessionError> {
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
        if let Some(Err(why)) = found_offers
            .kinds
            .iter()
            .find(|offer| offer.key == kind)
            .map(|offer| &offer.fits)
        {
            return Err(SessionError::DoesNotFit {
                kind: found.name().to_owned(),
                why: why.show(document),
            });
        }
        let joint = new_joint(document, found, meeting);
        let id = joint.id;
        let label = format!(
            "Join {}: {}",
            self.pair_names(meeting.parts()),
            lower_first(found.name())
        );
        let command = Command::add_joint(document, joint);
        self.run(label, command)?;
        self.current_joint = Some(id);
        Ok(id)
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
            "Remove the {} between {}",
            lower_first(&self.kind_name(&held.kind)),
            self.pair_names(held.meeting.parts())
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
        let label = match value {
            Some(_) => format!("Change {}", lower_first(param.label)),
            None => format!("Work out {} again", lower_first(param.label)),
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
                kind: kind.name().to_owned(),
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
