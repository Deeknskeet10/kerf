// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The panel of the current joint, built from its kind's declaration.
//!
//! It shows the joint's kind, its two parts by name and how they meet,
//! whether it fits and why not, what its kind has to say about it, and one
//! control for each parameter its kind declares (`kerf_joints::Param`), in
//! the kind's order, under the kind's headings. Nothing here knows a kind:
//! a kind added to the registry gets its whole panel from its declaration
//! (`AGENTS.md`: a new joint must not need UI changes).
//!
//! - A length is typed as any length in the app; a count and a slope are
//!   typed too; a yes or no is a box to tick; a choice is a list.
//! - A value that is worked out says so. One the user set can be put back
//!   to worked out. One that is typed and not yet made says that, until
//!   Enter makes it or Escape drops it.
//! - A value that means nothing as the others stand is greyed out and says
//!   so; how far a value may go is a hint beside it; what the kind says
//!   about a value is written under it.
//! - **Shown before it is made.** While a typed value reads as a value, the
//!   view shows the parts as it would cut them and the panel shows what the
//!   engine would say. Enter makes it, as one step; Escape drops it.

use eframe::egui;
use kerf_core::units::{read, show};
use kerf_core::{Command, Document, JointId, Units, Value};
use kerf_joints::{
    Accessory, Derived, Finding, JointKind, JointState, Level, Limits, Param, ParamKind, Resolved,
    Size, Source, Worked,
};

use crate::action::{Action, Actions};
use crate::chooser::meeting_words;
use crate::fields::{FieldKey, Fields, Named, problem_text, show_problem};
use crate::offers::{self, Now, Offer};
use crate::panels::{name_column, row_wrapped};
use crate::session::Session;

/// What is written beside a value that is worked out.
pub const WORKED_OUT: &str = "worked out";
/// What is written beside a value the user set.
pub const SET_BY_YOU: &str = "set by you";
/// What is written beside a value that is typed and not yet made.
pub const TYPED: &str = "typed, not made yet";
/// What is written beside a value that means nothing as the others stand.
pub const DOES_NOT_APPLY: &str = "does not apply";
/// The button that reads how the parts meet the other way round.
pub const SWAP: &str = "Swap the parts";
/// The button that fits the joint again to how its parts now meet.
pub const FIT_AGAIN: &str = "Fit again";
/// What the panel says while a typed value is on show and not made.
pub const SHOWN_FIRST: &str =
    "Shown before it is made: press Enter to make the change, or Esc to put it back.";

/// How wide a field is, in points.
const FIELD: f32 = 96.0;
/// How wide a choice is at most, in points: a longer one wraps onto more
/// lines. Not taken from the room the panel has, since the panel is as
/// wide as what it holds: a choice as wide as the room would widen it.
const CHOICE: f32 = 2.0 * FIELD;
/// How wide the column of setting names is at most, in points; a longer
/// name pushes its own field on.
const NAMES_AT_MOST: f32 = 130.0;

/// The name of the button that puts a value back to worked out.
#[must_use]
pub fn work_out_button(label: &str) -> String {
    format!(
        "Work out {} again",
        crate::session::joints::lower_first(label)
    )
}

/// The heading of the panel.
#[must_use]
pub fn heading(kind: &str) -> String {
    format!("Joint: {kind}")
}

/// Draws the panel of the current joint, if there is one. Returns the
/// change a typed value would make, which the view shows before it is
/// made.
pub fn show_panel(
    ui: &mut egui::Ui,
    now: &Now<'_>,
    fields: &mut Fields,
    actions: &mut Actions,
) -> Option<Command> {
    let session = now.session;
    let id = session.current_joint()?;
    let document = session.document();
    let joint = document.joint(id)?;
    let kind = session.registry().kind(&joint.kind);
    let units = document.units();
    // The joint's two parts, whose names a kind's words may hold
    // (`kerf_joints::naming`).
    let parts = joint.meeting.parts();

    // A value that is typed and reads is shown before it is made: the
    // field with the keyboard first.
    let preview = kind.and_then(|kind| typed_change(ui, session, fields, id, kind, units));
    let worked: Option<&Worked> = match &preview {
        Some((_, derived)) => derived.joints.get(&id),
        None => session.worked(id),
    };

    ui.strong(heading(&session.kind_name(&joint.kind)));
    ui.label(session.pair_names(joint.meeting.parts()));
    // How the parts meet as they stand now, once the joint is worked out;
    // the stored meeting where they no longer meet as it says.
    let meeting = worked
        .and_then(|worked| worked.stands.as_ref())
        .unwrap_or(&joint.meeting);
    ui.add(egui::Label::new(egui::RichText::new(meeting_words(document, meeting)).weak()).wrap());
    if preview.is_some() {
        ui.add(egui::Label::new(egui::RichText::new(SHOWN_FIRST).italics()).wrap());
    }
    if let Some(worked) = worked {
        state_lines(ui, document, worked, kind);
    }

    ui.horizontal_wrapped(|ui| {
        if session.swap_of(id).is_some() {
            offers::button(ui, &Offer::SwapJoint(id).entry(now), actions);
        }
        // Fit again acts on the project as it stands, not on a value still
        // being typed: the button and the menu read the one entry.
        let fit_again = Offer::FitAgain(id).entry(now);
        if fit_again.why_not.is_none() {
            offers::button(ui, &fit_again, actions);
        }
        // One name for the one action, here and in the Edit menu.
        offers::button(ui, &Offer::RemoveJoint(Some(id)).entry(now), actions);
    });

    let kind = kind?;
    match worked.and_then(|worked| worked.values.as_ref().map(|values| (worked, values))) {
        Some((worked, values)) => {
            // A parameter declared to be shown only where it applies is not
            // drawn where it does not; anything the kind says of it still
            // is, below its heading.
            // One column of names for all of the kind's settings, shown or
            // not, so that the fields stand under one another and do not
            // move as a setting comes and goes.
            let labels: Vec<String> = kind
                .params()
                .iter()
                .map(|param| session.named(parts, param.label))
                .collect();
            let column = name_column(ui, labels.iter().map(String::as_str)).min(NAMES_AT_MOST);
            let hidden = |param: &Param| {
                param.only_where_it_applies
                    && values
                        .get(param.key)
                        .is_some_and(|resolved| !resolved.applies)
            };
            for group in groups(kind.params()) {
                let in_group = || {
                    kind.params()
                        .iter()
                        .filter(move |param| param.group == group)
                };
                if in_group().all(hidden)
                    && in_group().all(|param| {
                        !worked
                            .findings
                            .iter()
                            .any(|finding| finding.about == param.key)
                    })
                {
                    continue;
                }
                if !group.is_empty() {
                    ui.add_space(4.0);
                    ui.strong(group);
                }
                for param in in_group() {
                    if hidden(param) {
                        for finding in worked
                            .findings
                            .iter()
                            .filter(|finding| finding.about == param.key)
                        {
                            finding_line(ui, session.document(), finding);
                        }
                    } else if let Some(resolved) = values.get(param.key) {
                        param_row(
                            ui, session, fields, actions, id, param, resolved, worked, column,
                        );
                    }
                }
            }
        }
        None if !kind.params().is_empty() => {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(
                        "Its sizes are shown again once the parts meet the way it says.",
                    )
                    .weak(),
                )
                .wrap(),
            );
        }
        None => {}
    }
    // What the joint brings with it, under its values: nothing for a joint
    // that brings nothing, or that does not fit.
    let accessories = worked
        .and_then(|worked| worked.result.as_ref())
        .map(|result| result.accessories.as_slice())
        .unwrap_or_default();
    let brought = brought_lines(accessories, units);
    if !brought.is_empty() {
        ui.add_space(4.0);
        ui.strong(BRINGS);
        for line in brought {
            ui.add(egui::Label::new(line).wrap());
        }
        // A flat size has no columns to say which size is which: say it
        // as the lists do.
        if accessories
            .iter()
            .any(|accessory| matches!(accessory.size, Size::Flat { .. }))
        {
            ui.add(
                egui::Label::new(egui::RichText::new(kerf_io::shop::words::FLAT_SIZE).weak())
                    .wrap(),
            );
        }
    }
    preview.map(|(command, _)| command)
}

/// The heading over what a joint brings with it.
pub const BRINGS: &str = "Brings with it";

/// What a joint brings with it, a line for each sort, counted, in the
/// order each sort is first listed: "2 dowels, 3/8" diameter, 2" long,
/// bought". Accessories of one sort have the same label, source and size,
/// and are alike cut to size or cut long to trim, as the lists count them
/// (`docs/adr/0020-what-a-joint-brings-with-it.md`). One that is to trim
/// says so at the end of its line, in the lists' word: "2 pegs, 1/4"
/// diameter, 1 3/4" long, made from offcuts, to trim".
#[must_use]
pub fn brought_lines(accessories: &[Accessory], units: Units) -> Vec<String> {
    let mut sorts: Vec<(&Accessory, usize)> = Vec::new();
    for accessory in accessories {
        let same = |seen: &&mut (&Accessory, usize)| {
            seen.0.label == accessory.label
                && seen.0.source == accessory.source
                && seen.0.size == accessory.size
                && seen.0.trimmed == accessory.trimmed
        };
        match sorts.iter_mut().find(same) {
            Some((_, count)) => *count += 1,
            None => sorts.push((accessory, 1)),
        }
    }
    sorts
        .into_iter()
        .map(|(accessory, count)| {
            // The count, the name and the size as the lists say them, so
            // that the panel and the lists never differ: the plural goes on
            // the name before the first comma, "2 pocket screws, #8 coarse
            // thread, Maxi-Loc head".
            let counted =
                kerf_io::shop::words::counted(units, accessory.label, count, accessory.size);
            let source = match accessory.source {
                Source::Bought => "bought",
                Source::Made => "made from offcuts",
            };
            if accessory.trimmed {
                format!("{counted}, {source}, {}", kerf_io::shop::words::TRIMMED)
            } else {
                format!("{counted}, {source}")
            }
        })
        .collect()
}

/// Whether the joint fits, and what its kind says of it as a whole.
fn state_lines(
    ui: &mut egui::Ui,
    document: &Document,
    worked: &Worked,
    kind: Option<&dyn JointKind>,
) {
    match &worked.state {
        JointState::Fits => {
            ui.label("Fits.");
        }
        JointState::DoesNotFit(why) => {
            ui.add(
                egui::Label::new(problem_text(
                    ui,
                    &format!("Does not fit: {}", why.show(document)),
                ))
                .wrap(),
            );
        }
    }
    let declared =
        |about: &str| kind.is_some_and(|kind| kind.params().iter().any(|param| param.key == about));
    for finding in worked
        .findings
        .iter()
        .filter(|finding| !declared(finding.about))
    {
        finding_line(ui, document, finding);
    }
}

/// One thing the kind has to say, with how much it matters in words.
fn finding_line(ui: &mut egui::Ui, document: &Document, finding: &Finding) {
    let words = finding.says.show(document);
    let text = match finding.level {
        Level::Wrong => problem_text(ui, &format!("Wrong: {words}")),
        Level::Warning => problem_text(ui, &format!("Warning: {words}")),
        // A note is not a fault, so it is not in the colour of one.
        Level::Note => egui::RichText::new(format!("Note: {words}")).weak(),
    };
    ui.add(egui::Label::new(text).wrap());
}

/// The headings of `params`, each once, in the order they first come.
fn groups(params: &[Param]) -> Vec<&'static str> {
    let mut found: Vec<&'static str> = Vec::new();
    for param in params {
        if !found.contains(&param.group) {
            found.push(param.group);
        }
    }
    found
}

/// One parameter: its control, whether it is worked out, its range, and
/// what the kind says about it.
#[expect(
    clippy::too_many_arguments,
    reason = "one row of the panel, all of it needed"
)]
fn param_row(
    ui: &mut egui::Ui,
    session: &Session,
    fields: &mut Fields,
    actions: &mut Actions,
    joint: JointId,
    param: &'static Param,
    resolved: &Resolved,
    worked: &Worked,
    column: f32,
) {
    let units = session.document().units();
    let key = FieldKey::JointValue(joint, param.key);
    // Whether the value is set or worked out is said of the project as it
    // is, not as a typed value would make it: until Enter, a typed value
    // is only typed.
    let stored = session
        .worked(joint)
        .and_then(|worked| worked.values.as_ref())
        .and_then(|values| values.get(param.key));
    let typed = fields.draft(key).is_some_and(|text| {
        stored.is_none_or(|stored| text.trim() != shown_value(&stored.value, units))
    });
    let set = stored.map_or(resolved.set, |stored| stored.set);
    // The kind's words with the joint's parts named in them.
    let parts = session
        .document()
        .joint(joint)
        .map(|held| held.meeting.parts());
    let named =
        |text: &str| parts.map_or_else(|| text.to_owned(), |parts| session.named(parts, text));
    let name = named(param.label);
    let help = named(param.help);
    let work_out = named(&work_out_button(param.label));
    ui.add_enabled_ui(resolved.applies, |ui| {
        row_wrapped(ui, &name, Some(&help), column, Some(column), |ui, label| {
            control(
                ui, fields, actions, joint, param, resolved, units, label, &named,
            );
            if !resolved.applies {
                ui.weak(DOES_NOT_APPLY);
            } else if typed {
                ui.weak(TYPED);
            } else if set {
                ui.weak(SET_BY_YOU);
                let back = ui
                    .small_button("Work out")
                    .accessible_name(&work_out)
                    .on_hover_text(&work_out);
                if back.clicked() {
                    actions.push(Action::SetJointValue(joint, param.key, None));
                }
            } else {
                ui.weak(WORKED_OUT);
            }
        });
        show_problem(ui, fields, key);
        // The range a value may take is said only of one that applies: a
        // greyed range would read as a limit on the joint as it is.
        if let Some(hint) = limits_hint(resolved.limits, units).filter(|_| resolved.applies) {
            ui.weak(hint);
        }
    });
    for finding in worked
        .findings
        .iter()
        .filter(|finding| finding.about == param.key)
    {
        finding_line(ui, session.document(), finding);
    }
}

/// The control for one value, by the sort of value it is.
#[expect(clippy::too_many_arguments, reason = "one control, all of it needed")]
fn control(
    ui: &mut egui::Ui,
    fields: &mut Fields,
    actions: &mut Actions,
    joint: JointId,
    param: &'static Param,
    resolved: &Resolved,
    units: Units,
    label: egui::Id,
    named: &dyn Fn(&str) -> String,
) {
    let key = FieldKey::JointValue(joint, param.key);
    match (param.kind, &resolved.value) {
        (ParamKind::Toggle, Value::Toggle(on)) => {
            let mut ticked = *on;
            if ui
                .checkbox(&mut ticked, if *on { "yes" } else { "no" })
                .labelled_by(label)
                .changed()
            {
                actions.push(Action::SetJointValue(
                    joint,
                    param.key,
                    Some(Value::Toggle(ticked)),
                ));
            }
        }
        (ParamKind::Choice(choices), Value::Choice(now)) => {
            // Each choice's words with the joint's parts named in them.
            let labels: Vec<String> = choices.iter().map(|choice| named(choice.label)).collect();
            let shown = choices
                .iter()
                .zip(&labels)
                .find(|(choice, _)| choice.key == now)
                .map_or(now.clone(), |(_, label)| label.clone());
            // As wide as its longest choice up to `CHOICE`, and no narrower
            // than a field: a long choice wraps onto a second line rather
            // than widen the panel and shrink the view.
            let font = egui::TextStyle::Button.resolve(ui.style());
            let longest = labels
                .iter()
                .map(|label| {
                    ui.painter()
                        .layout_no_wrap(label.clone(), font.clone(), egui::Color32::WHITE)
                        .size()
                        .x
                })
                .fold(0.0, f32::max);
            let room_for_text = ui.spacing().button_padding.x * 2.0 + ui.spacing().icon_width;
            let width =
                (longest + room_for_text + ui.spacing().item_spacing.x).clamp(FIELD, CHOICE);
            // The box's width is its least; its words wrap at the room it
            // is given, so it is given no more than `width`.
            ui.allocate_ui(egui::vec2(width, ui.spacing().interact_size.y), |ui| {
                egui::ComboBox::from_id_salt(("kerf joint choice", joint, param.key))
                    .width(width)
                    .wrap()
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        // A choice that names a long part wraps in the list
                        // as in the box, rather than run off the window.
                        ui.set_max_width(2.0 * CHOICE);
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                        for (choice, words) in choices.iter().zip(&labels) {
                            if ui.selectable_label(choice.key == now, words).clicked()
                                && choice.key != now
                            {
                                actions.push(Action::SetJointValue(
                                    joint,
                                    param.key,
                                    Some(Value::Choice(choice.key.to_owned())),
                                ));
                            }
                        }
                    })
                    .response
                    .labelled_by(label);
            });
        }
        (kind, value) => {
            let shown = shown_value(value, units);
            if let Some(entered) = fields.text(ui, key, &shown, Named::By(label), FIELD) {
                // What the field showed, given back, is the value it showed,
                // exactly: entered, it sets that value, and a rounded length
                // is not read back rounded.
                let read = if entered.trim() == shown {
                    Ok(value.clone())
                } else {
                    read_value(kind, &entered, units)
                };
                match read {
                    Ok(value) => {
                        actions.push_from(key, Action::SetJointValue(joint, param.key, Some(value)))
                    }
                    Err(why) => fields.refuse(ui.ctx(), key, why),
                }
            }
        }
    }
}

/// The change the field with the keyboard would make, or failing that any
/// other field of the joint whose typed value reads, with what the project
/// would then come to.
fn typed_change(
    ui: &egui::Ui,
    session: &Session,
    fields: &Fields,
    joint: JointId,
    kind: &dyn JointKind,
    units: Units,
) -> Option<(Command, Derived)> {
    let focused = |param: &&Param| {
        ui.memory(|memory| memory.has_focus(FieldKey::JointValue(joint, param.key).id()))
    };
    let mut params: Vec<&Param> = kind.params().iter().collect();
    params.sort_by_key(|param| !focused(param));
    params.into_iter().find_map(|param| {
        let text = fields.draft(FieldKey::JointValue(joint, param.key))?;
        let stored = session
            .worked(joint)
            .and_then(|worked| worked.values.as_ref())
            .and_then(|values| values.get(param.key))
            .map(|stored| &stored.value);
        let value = typed_value(param.kind, text, stored, units)?;
        let change = session
            .joint_value_change(joint, param.key, Some(value))
            .ok()?;
        let (_, derived) = session.preview_derived(&change.command).ok()?;
        Some((change.command, derived))
    })
}

/// The value a draft in a joint's field would set, for the live preview:
/// what is typed, read in full. A draft that reads as the field shows the
/// value now (`~25/64"` for a stored 10 mm) is the stored value and no
/// change, as Enter takes it: read back, the rounded words would preview
/// a value that is not the one stored and not the one typed. `None` for
/// that, and for words that cannot be read.
#[must_use]
pub fn typed_value(
    kind: ParamKind,
    text: &str,
    stored: Option<&Value>,
    units: Units,
) -> Option<Value> {
    if stored.is_some_and(|stored| text.trim() == shown_value(stored, units)) {
        return None;
    }
    read_value(kind, text, units).ok()
}

/// A value as its field shows it.
#[must_use]
pub fn shown_value(value: &Value, units: Units) -> String {
    match value {
        Value::Length(length) => show(*length, units).to_string(),
        Value::Count(count) => count.to_string(),
        Value::Toggle(true) => "yes".to_owned(),
        Value::Toggle(false) => "no".to_owned(),
        Value::Choice(choice) => choice.clone(),
        Value::Slope { rise, run } => format!("{rise} in {run}"),
    }
}

/// What is typed for a value of `kind`, read.
///
/// # Errors
///
/// What is wrong with it, in words to show beside the field.
pub fn read_value(kind: ParamKind, text: &str, units: Units) -> Result<Value, String> {
    match kind {
        ParamKind::Length => read(text, units)
            .map(|read| Value::Length(read.length))
            .map_err(|error| error.to_string()),
        ParamKind::Count => text
            .trim()
            .parse::<u32>()
            .map(Value::Count)
            .map_err(|_| "type a whole number, such as 3".to_owned()),
        ParamKind::Slope => read_slope(text),
        ParamKind::Toggle => match text.trim().to_lowercase().as_str() {
            "yes" | "y" | "on" => Ok(Value::Toggle(true)),
            "no" | "n" | "off" => Ok(Value::Toggle(false)),
            _ => Err("type yes or no".to_owned()),
        },
        ParamKind::Choice(choices) => choices
            .iter()
            .find(|choice| {
                choice.key == text.trim() || choice.label.eq_ignore_ascii_case(text.trim())
            })
            .map(|choice| Value::Choice(choice.key.to_owned()))
            .ok_or_else(|| "choose one of the list".to_owned()),
    }
}

/// A slope as it is typed: "1 in 6", "1:6" or "1/6", a rise and a run of
/// more than nothing.
fn read_slope(text: &str) -> Result<Value, String> {
    const HOW: &str = "type a slope as a rise in a run, such as 1 in 6";
    let text = text.trim().to_lowercase();
    let (rise, run) = text
        .split_once(" in ")
        .or_else(|| text.split_once(':'))
        .or_else(|| text.split_once('/'))
        .ok_or_else(|| HOW.to_owned())?;
    let number = |part: &str| part.trim().parse::<u32>().ok().filter(|number| *number > 0);
    match (number(rise), number(run)) {
        (Some(rise), Some(run)) => Ok(Value::Slope { rise, run }),
        _ => Err(HOW.to_owned()),
    }
}

/// How far a value may go, as a hint, or `None` where it has no range.
#[must_use]
pub fn limits_hint(limits: Limits, units: Units) -> Option<String> {
    match limits {
        Limits::None => None,
        Limits::Length { least, most } => Some(format!(
            "From {} to {}.",
            show(least, units),
            show(most, units)
        )),
        Limits::Count { least, most } => Some(format!("From {least} to {most}.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kerf_core::Length;

    /// A tenon 10 mm thick in a project shown in inch fractions is shown
    /// `~25/64"`. By hand: 25/64 in is 25 x 396 875 nm = 9 921 875 nm, not
    /// the 10 000 000 nm stored. A draft that reads as the field shows the
    /// value previews no change; one typed otherwise previews what is typed,
    /// in full: 10.5 mm is 10 500 000 nm, not a 64th rounded.
    #[test]
    fn the_live_preview_reads_the_value_as_typed_and_not_a_rounded_draft() {
        let units = Units::FractionalInches;
        let stored = Value::Length(Length::from_nm(10_000_000));
        let shown = shown_value(&stored, units);
        assert_eq!(shown, "~25/64\"");
        assert_eq!(
            typed_value(ParamKind::Length, &shown, Some(&stored), units),
            None
        );
        assert_eq!(
            typed_value(ParamKind::Length, " ~25/64\" ", Some(&stored), units),
            None
        );
        assert_eq!(
            typed_value(ParamKind::Length, "10.5mm", Some(&stored), units),
            Some(Value::Length(Length::from_nm(10_500_000)))
        );
        assert_eq!(
            typed_value(ParamKind::Length, "25/64", Some(&stored), units),
            Some(Value::Length(Length::from_nm(9_921_875)))
        );
    }

    /// A thing of `label`, `source` and `size`, sitting in the first part,
    /// with no shape.
    fn brought(label: &'static str, source: Source, size: Size) -> Accessory {
        Accessory {
            label,
            source,
            size,
            trimmed: false,
            within: 0,
            solid: None,
            out: kerf_core::Direction::plus(kerf_core::Axis::Z),
            travel: Length::ZERO,
            locks: false,
        }
    }

    /// Two dowels of one size and one of another, a spline, a screw and a
    /// biscuit: a line for each sort, counted, in the order first listed.
    ///
    /// By hand: 3/8 in is 24 x 396,875 = 9,525,000 nm; 2 in is
    /// 50,800,000 nm; 1/4 in is 6,350,000 nm; 1 1/4 in is 31,750,000 nm;
    /// 1 1/2 in is 38,100,000 nm. In millimetres 3/8 in is 9.525 mm and 2 in
    /// 50.8 mm.
    #[test]
    fn what_a_joint_brings_is_counted_by_sort_in_the_projects_units() {
        let inch = |sixty_fourths: i64| Length::from_nm(sixty_fourths * 396_875);
        let dowel = Size::Round {
            diameter: inch(24),
            length: inch(128),
        };
        let accessories = [
            brought("dowel", Source::Bought, dowel),
            brought(
                "spline",
                Source::Made,
                Size::Flat {
                    width: inch(96),
                    thickness: inch(16),
                    length: inch(128),
                },
            ),
            brought("dowel", Source::Bought, dowel),
            brought(
                "dowel",
                Source::Bought,
                Size::Round {
                    diameter: inch(16),
                    length: inch(128),
                },
            ),
            brought("screw", Source::Bought, Size::Long { length: inch(80) }),
            brought("biscuit", Source::Bought, Size::Named("#20")),
        ];
        assert_eq!(
            brought_lines(&accessories, Units::FractionalInches),
            [
                "2 dowels, 3/8\" diameter, 2\" long, bought",
                "1 spline, 1/4\" x 1 1/2\" x 2\", made from offcuts",
                "1 dowel, 1/4\" diameter, 2\" long, bought",
                "1 screw, 1 1/4\" long, bought",
                "1 biscuit, #20, bought",
            ]
        );
        assert_eq!(
            brought_lines(&accessories[..1], Units::Millimetres),
            ["1 dowel, 9.525 mm diameter, 50.8 mm long, bought"]
        );
        assert!(brought_lines(&[], Units::Millimetres).is_empty());
    }

    /// A label with a comma in it, as a screw's that says its thread and
    /// head: more than one is made plural on the name before the comma,
    /// as the shopping list says it, and not at the end of the whole
    /// label. The panel's words are the lists' own, `words::counted`, and
    /// the name in them is the one the shopping list's row gives.
    ///
    /// By hand: 1 1/4 in is 80 x 396,875 = 31,750,000 nm.
    #[test]
    fn a_label_with_a_comma_is_made_plural_on_its_name() {
        use kerf_io::shop::words;

        let label = "made-up screw, #8 coarse thread, round head";
        let long = Size::Long {
            length: Length::from_nm(31_750_000),
        };
        let accessories = [
            brought(label, Source::Bought, long),
            brought(label, Source::Bought, long),
        ];
        let lines = brought_lines(&accessories, Units::FractionalInches);
        assert_eq!(
            lines,
            ["2 made-up screws, #8 coarse thread, round head, 1 1/4\" long, bought"]
        );
        assert_eq!(
            lines[0],
            format!(
                "{}, bought",
                words::counted(Units::FractionalInches, label, 2, long)
            )
        );
        assert!(lines[0].starts_with(&format!("2 {}, ", words::plural(label))));
        assert_eq!(
            brought_lines(&accessories[..1], Units::FractionalInches),
            ["1 made-up screw, #8 coarse thread, round head, 1 1/4\" long, bought"]
        );
    }

    /// A piece that is cut long and trimmed says so, in the lists' own
    /// word, and is not counted with one of the same label, source and
    /// size that is cut to size: the cut list keeps the two apart too
    /// (`kerf_io::shop::words::listed`).
    ///
    /// By hand: 1/4 in is 16 x 396,875 = 6,350,000 nm; 1 3/4 in is
    /// 112 x 396,875 = 44,450,000 nm. Three pegs of one size, the first
    /// and the last to trim, the middle one not: two sorts, in the order
    /// each is first listed.
    #[test]
    fn a_piece_to_trim_says_so_and_is_counted_apart() {
        let peg = Size::Round {
            diameter: Length::from_nm(6_350_000),
            length: Length::from_nm(44_450_000),
        };
        let to_trim = Accessory {
            trimmed: true,
            ..brought("peg", Source::Made, peg)
        };
        let accessories = [to_trim.clone(), brought("peg", Source::Made, peg), to_trim];
        assert_eq!(
            brought_lines(&accessories, Units::FractionalInches),
            [
                "2 pegs, 1/4\" diameter, 1 3/4\" long, made from offcuts, to trim",
                "1 peg, 1/4\" diameter, 1 3/4\" long, made from offcuts",
            ]
        );
        assert!(
            brought_lines(&accessories, Units::FractionalInches)[0]
                .ends_with(kerf_io::shop::words::TRIMMED)
        );
    }

    #[test]
    fn a_slope_is_read_as_a_rise_in_a_run() {
        for typed in ["1 in 6", "1:6", " 1/6 ", "1 IN 6"] {
            assert_eq!(
                read_slope(typed),
                Ok(Value::Slope { rise: 1, run: 6 }),
                "{typed}"
            );
        }
        for wrong in ["", "6", "0 in 6", "1 in 0", "one in six", "-1:6"] {
            assert!(read_slope(wrong).is_err(), "{wrong}");
        }
        assert_eq!(
            shown_value(&Value::Slope { rise: 1, run: 8 }, Units::Millimetres),
            "1 in 8"
        );
    }

    #[test]
    fn a_count_is_a_whole_number() {
        assert_eq!(
            read_value(ParamKind::Count, " 4 ", Units::Millimetres),
            Ok(Value::Count(4))
        );
        assert!(read_value(ParamKind::Count, "4.5", Units::Millimetres).is_err());
        assert!(read_value(ParamKind::Count, "-1", Units::Millimetres).is_err());
    }

    #[test]
    fn headings_come_once_each_in_the_order_they_first_come() {
        let param = |group| Param {
            key: "k",
            label: "l",
            help: "h",
            group,
            kind: ParamKind::Count,
            only_where_it_applies: false,
        };
        assert_eq!(
            groups(&[param(""), param("A"), param("B"), param("A"), param("")]),
            ["", "A", "B"]
        );
    }
}
