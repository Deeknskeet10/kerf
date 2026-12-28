// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the project as a whole has to tell the user: finished parts that
//! run into each other, parts drawn as their plain boxes, and faults in
//! Kerf's own working out.
//!
//! The check needs the kernel and runs on the shapes worker
//! ([`crate::shaper`]). Each clash is said in the engine's own sentence
//! (`kerf_joints::Clash::says`), with the parts by their present names.
//! Nothing is shown until there is something to say. While the check for
//! the present state is under way the last answer stays on show, so that a
//! change that keeps a clash, such as a new name, does not make its notice
//! flick away and back; a clash of a part that has since gone is not
//! shown. A fault in Kerf's own working out is said here too.

use eframe::egui;
use kerf_core::PartId;

use crate::fields::problem_text;
use crate::session::Session;
use crate::shaper::{Shaper, WORKER_STOPPED};

/// The heading over the notices. They are not all clashes: a part drawn
/// as its plain box, or a fault in Kerf itself, is said here too.
pub const HEADING: &str = "Notices";
/// What stands before each clash. The words say it; the colour only draws
/// the eye.
pub const CLASH: &str = "Clash:";

/// The notices, as sentences, for the project's present state: each clash,
/// and what could not be looked at.
#[must_use]
pub fn sentences(session: &Session, shaper: &Shaper) -> Vec<String> {
    // That the worker has stopped comes first: it is about everything the
    // view shows, and it is the one notice that asks the user to act, so
    // it is not left under a list of parts where it may not be in sight.
    let mut said: Vec<String> = Vec::new();
    if shaper.gone() {
        said.push(WORKER_STOPPED.to_owned());
    }
    // A part whose finished shape the kernel could not work out is drawn
    // as its box, with the trouble mark: say why.
    let no_shape = session
        .derived()
        .parts
        .iter()
        .filter(|(_, shaped)| !shaped.features.is_empty())
        .filter_map(|(part, shaped)| {
            let why = shaper.why_no_mesh(&shaped.solid)?;
            let name = session
                .document()
                .part(*part)
                .map_or_else(|| part.to_string(), |held| held.name.clone());
            Some(format!(
                "{name} is drawn as its plain box, because its shape with its joints could not \
                 be worked out: {why}"
            ))
        });
    said.extend(no_shape);
    // What a joint brings with it whose shape could not be worked out is
    // not drawn: say so, since it is still counted in the joint's panel.
    let derived = session.derived();
    let mut not_drawn: Vec<String> = Vec::new();
    for fitted in derived.accessories(session.document()) {
        let Some(why) = fitted
            .accessory
            .solid
            .as_ref()
            .and_then(|solid| shaper.why_no_mesh(solid))
        else {
            continue;
        };
        let sentence = format!(
            "A {} in {} is not drawn, because its shape could not be worked out: {why}",
            fitted.accessory.label,
            session.part_name(fitted.part)
        );
        if !not_drawn.contains(&sentence) {
            not_drawn.push(sentence);
        }
    }
    said.extend(not_drawn);
    if let Some(why) = shaper.clash_fault() {
        said.push(format!(
            "Parts could not be checked for running into each other: {why}."
        ));
    }
    let Some(found) = shaper.clashes() else {
        return said;
    };
    // While the check for the present state is under way, what the last
    // one found is shown, but not for a part that has since gone.
    let here = |parts: &[PartId; 2]| {
        parts
            .iter()
            .all(|part| session.document().part(*part).is_some())
    };
    said.extend(
        found
            .found
            .iter()
            .filter(|clash| here(&clash.parts))
            .map(|clash| format!("{CLASH} {}", session.show_says(&clash.says()))),
    );
    if found.left_out > 0 {
        said.push(format!(
            "{} turned to a free angle {} not checked for clashes.",
            match found.left_out {
                1 => "One part".to_owned(),
                many => format!("{many} parts"),
            },
            if found.left_out == 1 { "was" } else { "were" }
        ));
    }
    for (parts, why) in found.unmeasured.iter().filter(|(parts, _)| here(parts)) {
        said.push(format!(
            "Whether {} run into each other could not be measured: {why}",
            session.pair_names(*parts)
        ));
    }
    said
}

/// Draws the notices, if there are any.
pub fn show(ui: &mut egui::Ui, said: &[String]) {
    ui.add_space(4.0);
    ui.strong(HEADING);
    for sentence in said {
        ui.add(egui::Label::new(problem_text(ui, sentence)).wrap());
    }
    ui.add_space(4.0);
}
