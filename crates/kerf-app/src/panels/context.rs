// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The menus a right click opens: on a part, on a joint's mark, on the
//! empty view, and on a layer's row. Each is a list of offers
//! ([`crate::offers`]).
//!
//! A right click on a part that is not selected selects it alone first,
//! so the menu acts on what is seen to be selected. A part in a locked
//! layer gets a menu that says why it cannot be changed and offers only
//! what leaves it as it is.

use eframe::egui;
use kerf_core::{Axis, JointId, LayerId, PartId};

use crate::action::Actions;
use crate::offers::{self, Now, Offer, Slot};
use crate::panels::{menu, properties};

/// What a right click in the view landed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A part.
    Part(PartId),
    /// A joint's mark.
    Joint(JointId),
    /// Nothing: the floor or the background.
    Empty,
}

/// The menu of a part: every offer that acts on the selection, which the
/// right click has made the part, or the part with the rest of the
/// selection if it was selected already.
#[must_use]
pub fn part_list(now: &Now<'_>, part: PartId) -> Vec<Slot> {
    if now.session.is_locked(part) {
        return vec![
            Slot::Note(properties::LOCKED_ONE.to_owned()),
            Slot::Gap,
            Slot::Offer(Offer::SelectJoined),
            Slot::Offer(Offer::Hide),
            Slot::Offer(Offer::Isolate),
        ];
    }
    let mut slots = vec![
        Slot::Offer(Offer::Duplicate),
        Slot::Offer(Offer::DeleteParts),
        Slot::Gap,
        Slot::Offer(Offer::Join),
        Slot::Offer(Offer::SelectJoined),
        Slot::Gap,
    ];
    for about in Axis::ALL {
        slots.push(Slot::Offer(Offer::QuarterTurn(about)));
    }
    for about in Axis::ALL {
        slots.push(Slot::Offer(Offer::TurnBack(about)));
    }
    slots.extend([
        Slot::Offer(Offer::SquareUp),
        Slot::Gap,
        Slot::Sub(menu::WOOD, menu::wood_slots(now)),
        Slot::Sub(menu::MOVE_TO_LAYER, menu::layer_slots(now)),
        Slot::Gap,
        Slot::Offer(Offer::Hide),
        Slot::Offer(Offer::Isolate),
    ]);
    slots
}

/// The menu of a joint's mark: what the joint's panel offers.
#[must_use]
pub fn joint_list(joint: JointId) -> Vec<Slot> {
    vec![
        Slot::Offer(Offer::SwapJoint(joint)),
        Slot::Offer(Offer::FitAgain(joint)),
        Slot::Offer(Offer::RemoveJoint(Some(joint))),
    ]
}

/// The menu of the empty view.
#[must_use]
pub fn empty_list() -> Vec<Slot> {
    vec![
        Slot::Offer(Offer::SelectAll),
        Slot::Offer(Offer::ShowAll),
        Slot::Gap,
        Slot::Offer(Offer::XRay),
        Slot::Offer(Offer::JointMarks),
        Slot::Gap,
        Slot::Offer(Offer::FrameAll),
    ]
}

/// The menu of a layer's row: what the row's own widgets offer, and adding
/// its parts to the selection.
#[must_use]
pub fn layer_list(layer: LayerId) -> Vec<Slot> {
    let mut slots: Vec<Slot> = offers::layer_offers(layer)
        .into_iter()
        .map(Slot::Offer)
        .collect();
    // The ways of being seen, then the lock and the mark, then the rest.
    slots.insert(3, Slot::Gap);
    slots.insert(6, Slot::Gap);
    slots
}

/// The list for a right click in the view.
#[must_use]
pub fn list_for(now: &Now<'_>, target: Target) -> Vec<Slot> {
    match target {
        Target::Part(part) => part_list(now, part),
        Target::Joint(joint) => joint_list(joint),
        Target::Empty => empty_list(),
    }
}

/// Draws the menu for a right click in the view.
pub fn show(ui: &mut egui::Ui, target: Target, now: &Now<'_>, actions: &mut Actions) {
    offers::menu_list(ui, &list_for(now, target), now, actions);
}
