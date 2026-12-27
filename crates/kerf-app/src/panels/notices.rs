// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the project as a whole has to tell the user: finished parts that
//! run into each other.
//!
//! The check needs the kernel and runs on the shapes worker
//! ([`crate::shaper`]). Each clash is said in the engine's own sentence
//! (`kerf_joints::Clash::says`), with the parts by their present names.
//! Nothing is shown until there is something to say, and while the check
//! for the present state is under way the last answer is not shown: it may
//! be out of date.

use eframe::egui;

use crate::fields::problem_text;
use crate::session::Session;
use crate::shaper::Shaper;

/// The heading over the notices.
pub const HEADING: &str = "Parts that run into each other";
/// What stands before each clash. The words say it; the colour only draws
/// the eye.
pub const CLASH: &str = "Clash:";

/// The notices, as sentences, for the project's present state: each clash,
/// and what could not be looked at.
#[must_use]
pub fn sentences(session: &Session, shaper: &Shaper) -> Vec<String> {
    // A part whose finished shape the kernel could not work out is drawn
    // as its box, with the trouble mark: say why.
    let mut said: Vec<String> = session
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
                "{name} is drawn as its plain box, because its joints could not be drawn: {why}"
            ))
        })
        .collect();
    let Some(found) = shaper.clashes() else {
        return said;
    };
    said.extend(
        found
            .found
            .iter()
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
    for (parts, why) in &found.unmeasured {
        said.push(format!(
            "Whether {} run into each other could not be measured: {why}",
            session.pair_names(*parts)
        ));
    }
    said
}

/// Draws the notices, if there are any.
pub fn show(ui: &mut egui::Ui, session: &Session, shaper: &Shaper) {
    let said = sentences(session, shaper);
    if said.is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.strong(HEADING);
    for sentence in said {
        ui.add(egui::Label::new(problem_text(ui, &sentence)).wrap());
    }
    ui.separator();
}
