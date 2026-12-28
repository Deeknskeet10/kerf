// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The keyboard's shortcuts, taken from the table of offers.
//!
//! Every key is an offer's ([`Offer::keys`]), and [`take`] turns a key into
//! that offer's own [`Action`] as the table gives it now, so a shortcut and
//! its entry cannot do different things.
//!
//! No shortcut but Save and Save As acts on the project while a text field
//! has the keyboard: there Delete removes a letter, Ctrl+A selects the text
//! and Ctrl+Z undoes the typing. The app does not call [`take`] then.
//!
//! Save and Save As mean nothing else in a field, and a save that does not
//! happen is work that can be lost. So [`take_save`] is asked whenever no
//! dialog is open: in a field, and in the middle of a drag in the view.
//!
//! Frame all and the zooms are the 3D view's own keys: it takes them while
//! it has the keyboard.

use eframe::egui::Context;

use crate::action::{Action, Actions};
use crate::offers::{Now, Offer};

/// Save or Save As, if its shortcut was pressed in this frame. The key is
/// used up. Save As is tried first: egui matches Ctrl+S when Shift is held
/// as well.
#[must_use]
pub fn take_save(ctx: &Context) -> Option<Action> {
    [(Offer::SaveAs, Action::SaveAs), (Offer::Save, Action::Save)]
        .into_iter()
        .find_map(|(offer, action)| {
            offer
                .keys()
                .iter()
                .any(|key| ctx.input_mut(|input| input.consume_shortcut(key)))
                .then_some(action)
        })
}

/// Turns the other shortcuts pressed in this frame into what their offers
/// ask for. Each key is used up, so that no widget acts on it as well.
///
/// A key does what its entry in the menus does, and no more: an offer that
/// is greyed out now asks for nothing. Its reason, as the greyed entry
/// gives it, is returned for the status line, so that the key is not
/// silently ignored.
pub fn take(ctx: &Context, now: &Now<'_>, actions: &mut Actions) -> Option<String> {
    let mut refused = None;
    for offer in Offer::keyed() {
        if matches!(offer, Offer::Save | Offer::SaveAs) || offer.key_is_the_views() {
            continue;
        }
        let pressed = offer
            .keys()
            .iter()
            .any(|key| ctx.input_mut(|input| input.consume_shortcut(key)));
        if pressed {
            let entry = offer.entry(now);
            match entry.why_not {
                None => actions.push(entry.action),
                Some(why) => refused = refused.or(Some(why)),
            }
        }
    }
    refused
}
