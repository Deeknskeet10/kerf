// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The properties of what is selected.
//!
//! With one part selected: its name, stock, wood and layer, its three
//! sizes, and where it is. Every size and place is a field that is typed
//! into. With several parts selected: how many, and the wood, the layer
//! and Delete for all of them at once, each as one step to undo.
//!
//! Either way there is a Turn section: quarter turns about each of the
//! world's axes and back, a turn by an angle that is typed, and Square up,
//! which drops the turns by an angle again. Each quarter turn has a key,
//! named in `shortcuts`.
//!
//! While a selected part is in a locked layer everything that would change
//! it is shown disabled, under a line that says why and what to do.
//!
//! The panel reads what the model says and repeats it. Which woods a stock
//! is sold in, whether a side is the stock's or the part's own, and what a
//! size that differs from the stock means are all asked of the model.
//!
//! Under a side that its stock comes at within a range, as a sheet of
//! plywood does in thickness, the panel says whether the size shown is the
//! least the catalogue gives or one that was typed, what such stock
//! measures, and to measure the piece before a cut depends on it.

use eframe::egui;
use kerf_core::units::{read_angle, show};
use kerf_core::{
    Axis, Command, Dimension, Document, LayerId, Part, PartId, Side, Sizing, Species, SpeciesId,
    Stock, Units, size_notes,
};
use kerf_joints::JointState;

use crate::action::{Action, Actions};
use crate::fields::{FieldKey, Fields, NOT_CHANGED, Named, problem_text, select_all, show_problem};
use crate::panels::{joint, library, row};
use crate::session::{Anchor, Session, SideSource, axis_name, side_source};
use crate::shortcuts;

/// The name of the field that holds a part's name.
pub const NAME: &str = "Name";
/// The name of the choice of wood.
pub const WOOD: &str = "Wood";
/// The name of the choice of layer.
pub const LAYER: &str = "Layer";
/// The name of the field that holds a part's length.
pub const LENGTH: &str = "Length";
/// The name of the field that holds a part's width.
pub const WIDTH: &str = "Width";
/// The name of the field that holds a part's thickness.
pub const THICKNESS: &str = "Thickness";
/// What stands beside a length that a joint adds to: it is the length
/// between the shoulders, which is the one that is typed.
pub const BETWEEN_SHOULDERS: &str = "between shoulders";
/// What that says when the pointer rests on it.
const BETWEEN_SHOULDERS_HINT: &str = "The length you give, from shoulder to shoulder. Its joints \
                                      add wood past its ends, so the piece to cut is longer.";
/// The row that shows how long a part is to be cut, with what its joints
/// add.
pub const LENGTH_TO_CUT: &str = "Length to cut";
/// What a length to cut says when the pointer rests on it.
const TO_CUT_HINT: &str = "The piece of wood to cut the part from, with what its joints add. \
                           The cut list uses this.";
/// What the length to cut says while a joint of the part does not fit.
pub const NOT_KNOWN: &str = "Not known while a joint of this part does not fit.";
/// The heading over a part's joints.
pub const JOINTS: &str = "Joints";
/// The names of the three fields that hold where a part is.
pub const POSITION: [(Axis, &str); 3] = [
    (Axis::X, "Position X"),
    (Axis::Y, "Position Y"),
    (Axis::Z, "Position Z"),
];
/// What the panel says when no part is selected.
pub const NOTHING_SELECTED: &str =
    "Nothing is selected. Click a part in the view, or add one from the library.";
/// What is shown in a choice when the selected parts differ.
pub const MIXED: &str = "Not all the same";

/// The name of the field that holds the angle to turn by.
pub const ANGLE: &str = "Angle to turn by, in degrees";
/// The name of the button that turns the selected parts by that angle.
pub const TURN_BY_ANGLE: &str = "Turn by the angle";
/// The button that drops the turns by an angle.
pub const SQUARE_UP: &str = "Square up";
/// What the panel says while a selected part is in a locked layer.
pub const LOCKED_ONE: &str = "This part\u{2019}s layer is locked, so the part cannot be changed. \
                              Unlock the layer in the list below to change it.";
/// The same for several selected parts.
pub const LOCKED_SOME: &str = "A selected part is in a locked layer, so these parts cannot be \
                               changed together. Unlock the layer in the list below.";

/// How wide a field is, in points.
const FIELD: f32 = 96.0;
/// How wide a choice is, in points.
const CHOICE: f32 = 190.0;
/// How wide the angle's field is, in points.
const ANGLE_FIELD: f32 = 52.0;

/// The name of the button that turns the selected parts a quarter turn
/// about a world axis, or a quarter turn back.
#[must_use]
pub fn quarter_turn_button(about: Axis, back: bool) -> String {
    let back = if back { " back" } else { "" };
    format!("Quarter turn{back} about {}", axis_name(about))
}

/// The name of the choice of the axis a typed angle turns about.
#[must_use]
pub fn about_choice(about: Axis) -> String {
    format!("Turn by the angle about {}", axis_name(about))
}

/// What the Turn section remembers between frames: the angle that is
/// typed, and the axis it turns about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnEntry {
    /// What is typed in the angle's field.
    pub angle: String,
    /// The world axis the angle turns about.
    pub about: Axis,
    /// Why what is typed could not be read, until it is typed over.
    problem: Option<String>,
}

impl Default for TurnEntry {
    fn default() -> Self {
        Self {
            angle: "45".to_owned(),
            // Turning a part where it lies, as on a turntable, is the turn
            // most often wanted.
            about: Axis::Z,
            problem: None,
        }
    }
}

/// The name of the button that puts a side back to its stock's size.
#[must_use]
pub fn stock_size_button(side: Side) -> String {
    format!("Use the stock\u{2019}s {side}")
}

/// How many parts are selected, in words.
#[must_use]
pub fn count_heading(count: usize) -> String {
    format!("{count} parts selected")
}

/// The name of the button that removes the selected parts.
#[must_use]
pub fn delete_button(count: usize) -> String {
    if count == 1 {
        "Delete this part".to_owned()
    } else {
        format!("Delete these {count} parts")
    }
}

/// Draws the panel. Returns the change a value typed in the joint's panel
/// would make, which the view shows before it is made.
pub fn show_panel(
    ui: &mut egui::Ui,
    session: &Session,
    fields: &mut Fields,
    turn: &mut TurnEntry,
    actions: &mut Actions,
) -> Option<Command> {
    ui.add_space(4.0);
    ui.heading("Properties");
    ui.add_space(2.0);
    let selection = session.selection();
    let mut selected = selection.iter().copied();
    let first = selected.next();
    if first.is_none() {
        ui.add(egui::Label::new(egui::RichText::new(NOTHING_SELECTED).weak()).wrap());
        return None;
    }
    // A part in a locked layer cannot be changed, and the document refuses
    // a change to several parts if one of them cannot be. The fields are
    // shown, so that the sizes can be read, and take nothing.
    let mut joint_change = None;
    let locked = selection.iter().any(|part| session.is_locked(*part));
    if locked {
        let why = if selection.len() == 1 {
            LOCKED_ONE
        } else {
            LOCKED_SOME
        };
        ui.add(egui::Label::new(why).wrap());
        ui.add_space(2.0);
    }
    ui.add_enabled_ui(!locked, |ui| {
        if session.current_joint().is_some() {
            joint_change = joint::show_panel(ui, session, fields, actions);
            ui.separator();
        }
        match (first, selection.len()) {
            (None, _) => {}
            (Some(part), 1) => one_part(ui, session, part, fields, actions),
            (Some(_), count) => several_parts(ui, session, count, actions),
        }
        ui.separator();
        turn_section(ui, session, turn, actions);
        ui.separator();
        if ui.button(delete_button(selection.len())).clicked() {
            actions.push(Action::DeleteParts);
        }
    });
    joint_change
}

/// The Turn section: quarter turns about each world axis and back, a turn
/// by a typed angle, and Square up.
fn turn_section(ui: &mut egui::Ui, session: &Session, turn: &mut TurnEntry, actions: &mut Actions) {
    ui.strong("Turn");
    for (back, name) in [(false, "Quarter turn"), (true, "Turn back")] {
        row(ui, name, |ui, _| {
            for about in Axis::ALL {
                let (key, key_back) = shortcuts::turn_keys(about);
                let key = ui
                    .ctx()
                    .format_shortcut(if back { &key_back } else { &key });
                let way = match (about, back) {
                    (Axis::Z, false) => "as on a turntable, counter-clockwise seen from above",
                    (Axis::Z, true) => "as on a turntable, clockwise seen from above",
                    (_, false) => "counter-clockwise seen from the end of the axis's arrow",
                    (_, true) => "clockwise seen from the end of the axis's arrow",
                };
                let pressed = ui
                    .button(format!("about {}", axis_name(about)))
                    .accessible_name(quarter_turn_button(about, back))
                    .on_hover_text(format!(
                        "{}: {way}. Key: {key}.",
                        quarter_turn_button(about, back)
                    ))
                    .clicked();
                if pressed {
                    actions.push(Action::QuarterTurn(about, if back { -1 } else { 1 }));
                }
            }
        });
    }

    let mut asked = false;
    row(ui, "By angle", |ui, _| {
        let field = ui
            .add(egui::TextEdit::singleline(&mut turn.angle).desired_width(ANGLE_FIELD))
            .accessible_name(ANGLE)
            .on_hover_text(
                "Degrees, counter-clockwise seen from the end of the axis's arrow. A minus \
                 sign turns the other way.",
            );
        if field.gained_focus() {
            // Typing replaces the angle, as it does in every other field.
            select_all(ui.ctx(), field.id, &turn.angle);
        }
        if field.changed() {
            turn.problem = None;
        }
        // Enter in the field turns, as the button does.
        asked |= field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        // Round buttons, of which the chosen one holds a dot: which axis is
        // chosen is told by a shape, and not by a colour alone.
        ui.spacing_mut().item_spacing.x = 6.0;
        for about in Axis::ALL {
            ui.radio_value(&mut turn.about, about, axis_name(about))
                .accessible_name(about_choice(about))
                .on_hover_text(about_choice(about));
        }
        asked |= ui
            .button("Turn")
            .accessible_name(TURN_BY_ANGLE)
            .on_hover_text(TURN_BY_ANGLE)
            .clicked();
    });
    if asked {
        match read_angle(&turn.angle) {
            Ok(angle) => {
                turn.problem = None;
                actions.push(Action::TurnBy(turn.about, angle));
            }
            Err(error) => turn.problem = Some(error.to_string()),
        }
    }
    if let Some(problem) = &turn.problem {
        let text = problem_text(ui, &format!("{NOT_CHANGED} {problem}"));
        ui.add(egui::Label::new(text).wrap());
    }

    let off_square = session.selection_is_off_square();
    ui.horizontal(|ui| {
        let square_up = ui
            .add_enabled(off_square, egui::Button::new(SQUARE_UP))
            .on_hover_text(
                "Takes the turns by an angle off again, so that the part stands square the \
                 way it faced before them.",
            )
            .on_disabled_hover_text("Every selected part stands square already.");
        if square_up.clicked() {
            actions.push(Action::SquareUp);
        }
        if off_square {
            ui.weak("turned off square");
        }
    });
}

/// The properties of one part.
fn one_part(
    ui: &mut egui::Ui,
    session: &Session,
    id: PartId,
    fields: &mut Fields,
    actions: &mut Actions,
) {
    let document = session.document();
    let (Some(part), Some(size)) = (document.part(id), document.size_of(id)) else {
        return;
    };
    let Some(stock) = document.stock(&part.stock) else {
        return;
    };
    let units = document.units();

    let key = FieldKey::PartName(id);
    row(ui, NAME, |ui, label| {
        if let Some(name) = fields.text(ui, key, &part.name, Named::By(label), CHOICE) {
            actions.push_from(key, Action::RenamePart(id, name));
        }
    });
    show_problem(ui, fields, key);
    row(ui, "Stock", |ui, _| {
        ui.add(
            egui::Label::new(format!(
                "{}, {}",
                stock.name,
                library::section(stock, units)
            ))
            .truncate(),
        )
        .on_hover_text(library::hover_text(stock, units));
    });
    row(ui, WOOD, |ui, label| {
        wood_choice(ui, session, Some(&part.species), label, actions);
    });
    row(ui, LAYER, |ui, label| {
        layer_choice(ui, document, Some(part.layer), label, actions);
    });

    ui.separator();
    let shaped = session.shaped(id);
    let joined = document.joints_of(id).next().is_some();
    let unsure = shaped.is_some_and(|shaped| shaped.unsure);
    let blank = shaped.map_or(size, |shaped| shaped.blank);
    let key = FieldKey::Length(id);
    row(ui, LENGTH, |ui, label| {
        if let Some(length) = fields.length(ui, key, size.length, units, Named::By(label), FIELD) {
            actions.push_from(key, Action::SetLength(id, length));
        }
        if blank.length != size.length || (unsure && joined) {
            ui.weak(BETWEEN_SHOULDERS)
                .on_hover_text(BETWEEN_SHOULDERS_HINT);
        }
    });
    show_problem(ui, fields, key);
    if unsure {
        row(ui, LENGTH_TO_CUT, |ui, _| {
            ui.add(egui::Label::new(problem_text(ui, NOT_KNOWN)).wrap());
        });
    } else if blank.length != size.length {
        row(ui, LENGTH_TO_CUT, |ui, _| {
            ui.label(show(blank.length, units).to_string())
                .on_hover_text(TO_CUT_HINT);
        });
    }
    for (side, name, now, to_cut) in [
        (Side::Width, WIDTH, size.width, blank.width),
        (Side::Thickness, THICKNESS, size.thickness, blank.thickness),
    ] {
        let key = FieldKey::Side(id, side);
        row(ui, name, |ui, label| {
            if let Some(to) = fields.length(ui, key, now, units, Named::By(label), FIELD) {
                actions.push_from(key, Action::SetSide(id, side, to));
            }
            side_note(ui, part, stock, side, actions);
        });
        show_problem(ui, fields, key);
        if to_cut != now && !unsure {
            let name = to_cut_name(side);
            row(ui, &name, |ui, _| {
                ui.label(show(to_cut, units).to_string())
                    .on_hover_text(TO_CUT_HINT);
            });
        }
        if let Some(note) = range_note(part, stock, side, units) {
            ui.add(egui::Label::new(note).wrap());
        }
    }
    // Judged on the blank (ADR 0013): a shelf typed narrower than its
    // board and housed in its sides is not ripped.
    let notes = shaped.map_or_else(|| size_notes(part, stock), |shaped| shaped.notes.clone());
    for note in notes {
        ui.add(egui::Label::new(note.describe(units)).wrap());
    }
    part_joints(ui, session, id, actions);

    ui.separator();
    if let Some((position, anchor)) = session.position_of(id) {
        ui.label(match anchor {
            Anchor::LowestCorner => "Where its lowest corner is",
            Anchor::BottomEnd => "Where the middle of its bottom end is",
        });
        for (axis, name) in POSITION {
            let key = FieldKey::Position(id, axis);
            row(ui, name, |ui, label| {
                let now = position.along(axis);
                if let Some(to) = fields.length(ui, key, now, units, Named::By(label), FIELD) {
                    actions.push_from(key, Action::SetPosition(id, axis, to));
                }
            });
            show_problem(ui, fields, key);
        }
    }
}

/// What stands after a width or a thickness: where the size comes from,
/// and the way back to the stock's size if the part has its own.
///
/// A side its stock comes at within a range, as a sheet does in thickness,
/// is drawn at the least until a size is typed, and says so: that least is
/// not a size anyone measured.
fn side_note(ui: &mut egui::Ui, part: &Part, stock: &Stock, side: Side, actions: &mut Actions) {
    let within_a_range = matches!(stock.side(side), Dimension::Range { .. });
    match side_source(part, stock, side) {
        SideSource::FromStock => {
            ui.weak(stock_size_words(side, within_a_range));
        }
        SideSource::Free => {
            ui.weak("yours to choose");
        }
        SideSource::OwnInsteadOfStock => {
            let back = ui
                .button(way_back_words(side, within_a_range))
                .accessible_name(stock_size_button(side))
                .on_hover_text(if within_a_range {
                    format!(
                        "Draws the part at the {} its stock is made again, in place of the \
                         {side} that was typed.",
                        library::slightest(side)
                    )
                } else {
                    format!(
                        "Gives the part the {side} its stock comes at again, in place of the \
                         one that was typed."
                    )
                });
            if back.clicked() {
                actions.push(Action::UseStockSize(part.id, side));
            }
        }
    }
}

/// What stands after a size the part takes from its stock.
#[must_use]
pub fn stock_size_words(side: Side, within_a_range: bool) -> String {
    if within_a_range {
        format!("the {} made", library::slightest(side))
    } else {
        "as the stock comes".to_owned()
    }
}

/// What the button that puts a side back to its stock's size says.
#[must_use]
pub fn way_back_words(side: Side, within_a_range: bool) -> String {
    if within_a_range {
        format!("Use the {}", library::slightest(side))
    } else {
        "Use stock size".to_owned()
    }
}

/// What the status line says once a side of a part is its stock's again.
#[must_use]
pub fn back_to_stock_said(document: &Document, part: PartId, side: Side) -> String {
    let within_a_range = document
        .part(part)
        .and_then(|held| document.stock(&held.stock))
        .is_some_and(|stock| matches!(stock.side(side), Dimension::Range { .. }));
    if within_a_range {
        format!("The {side} is the {} made again.", library::slightest(side))
    } else {
        format!("The {side} is the stock\u{2019}s again.")
    }
}

/// What the panel says under a side its stock comes at within a range:
/// whether the size shown is the least the catalogue gives or one that was
/// typed, and then what the library says of such stock
/// ([`library::measure_first`]). `None` for any other side.
#[must_use]
pub fn range_note(part: &Part, stock: &Stock, side: Side, units: Units) -> Option<String> {
    let advice = library::measure_first(stock, side, units)?;
    let which = match part.sizing(side) {
        Sizing::Stock => format!(
            "This {side} is the {} made, not one you typed.",
            library::slightest(side)
        ),
        Sizing::Own(_) => format!("This {side} is the one you typed."),
    };
    Some(format!("{which} {advice}"))
}

/// The joints of one part, each a button that makes it the current one.
fn part_joints(ui: &mut egui::Ui, session: &Session, id: PartId, actions: &mut Actions) {
    let document = session.document();
    let joints: Vec<_> = document.joints_of(id).collect();
    if joints.is_empty() {
        return;
    }
    ui.separator();
    ui.strong(JOINTS);
    for joint in joints {
        let [one, other] = joint.meeting.parts();
        let with = if one == id { other } else { one };
        let fits = session
            .worked(joint.id)
            .is_none_or(|worked| worked.state == JointState::Fits);
        let text = joint_entry(
            &session.kind_name(&joint.kind),
            &document
                .part(with)
                .map_or_else(|| with.to_string(), |part| part.name.clone()),
            fits,
        );
        let button = ui
            .button(&text)
            .on_hover_text("Shows the joint, and selects both its parts.");
        if button.clicked() {
            actions.push(Action::SelectJoint(joint.id));
        }
    }
}

/// The button for one of a part's joints: its kind and the part it joins,
/// and whether it does not fit, in words.
#[must_use]
pub fn joint_entry(kind: &str, with: &str, fits: bool) -> String {
    if fits {
        format!("{kind} with {with}")
    } else {
        format!("{kind} with {with} (does not fit)")
    }
}

/// The name of the row that shows how wide or thick a part is to be cut.
#[must_use]
pub fn to_cut_name(side: Side) -> String {
    format!("{} to cut", capitalise(&side.to_string()))
}

/// Words with their first letter in upper case.
fn capitalise(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// What several selected parts have in common, and what can be done to
/// all of them.
fn several_parts(ui: &mut egui::Ui, session: &Session, count: usize, actions: &mut Actions) {
    let document = session.document();
    let parts = || {
        session
            .selection()
            .iter()
            .filter_map(|id| document.part(*id))
    };
    ui.strong(count_heading(count));
    ui.add_space(2.0);

    let wood = shared(parts().map(|part| &part.species));
    row(ui, WOOD, |ui, label| {
        wood_choice(ui, session, wood, label, actions);
    });
    let layer = shared(parts().map(|part| part.layer));
    row(ui, LAYER, |ui, label| {
        layer_choice(ui, document, layer, label, actions);
    });
    ui.add(
        egui::Label::new(
            egui::RichText::new("A change here is made to every selected part, as one step.")
                .weak(),
        )
        .wrap(),
    );
}

/// The one value every item has, or `None` if they differ or there are
/// none.
fn shared<T: PartialEq>(mut items: impl Iterator<Item = T>) -> Option<T> {
    let first = items.next()?;
    items.all(|item| item == first).then_some(first)
}

/// What the choice of wood says when no wood is usually sold for every
/// selected part.
pub const NO_WOOD_FOR_ALL: &str = "No wood is sold for all of these parts.";
/// The heading over the woods the selected parts' stock is not usually sold
/// in, which can be chosen all the same.
pub const OTHER_WOODS: &str = "Other woods";
/// What that heading says when the pointer rests on it.
const OTHER_WOODS_HINT: &str = "Woods this stock is not usually sold in. Choose one if that is \
                                what you will build with.";

/// How tall the list of woods may be before it scrolls, in points: room for
/// the woods a stock is sold in and for the heading over the others.
const WOODS_HEIGHT: f32 = 300.0;

/// The choice of wood for the selected parts. `now` is the wood they all
/// have, if they have one.
///
/// The woods the session says every selected part's stock is sold in come
/// first. Every other wood follows under a heading: what a stock is usually
/// sold in is a help, and the choice is the user's.
fn wood_choice(
    ui: &mut egui::Ui,
    session: &Session,
    now: Option<&SpeciesId>,
    label: egui::Id,
    actions: &mut Actions,
) {
    let shown = now
        .and_then(|id| session.wood(id))
        .map_or(MIXED, |species| species.name.as_str());
    egui::ComboBox::from_id_salt("kerf wood choice")
        .selected_text(shown)
        .width(CHOICE)
        .height(WOODS_HEIGHT)
        .show_ui(ui, |ui| {
            let mut offer = |ui: &mut egui::Ui, species: &Species| {
                let chosen = now == Some(&species.id);
                if ui.selectable_label(chosen, &species.name).clicked() {
                    actions.push(Action::SetSpecies(species.id.clone()));
                }
            };
            let usual = session.woods_for_selection();
            if usual.is_empty() {
                ui.weak(NO_WOOD_FOR_ALL);
            }
            for species in usual {
                offer(ui, species);
            }
            let others = session.other_woods_for_selection();
            if !others.is_empty() {
                ui.separator();
                ui.weak(OTHER_WOODS).on_hover_text(OTHER_WOODS_HINT);
                for species in others {
                    offer(ui, species);
                }
            }
        })
        .response
        .labelled_by(label);
}

/// The choice of layer for the selected parts. `now` is the layer they
/// are all in, if they are in one.
fn layer_choice(
    ui: &mut egui::Ui,
    document: &Document,
    now: Option<LayerId>,
    label: egui::Id,
    actions: &mut Actions,
) {
    let shown = now
        .and_then(|id| document.layer(id))
        .map_or(MIXED, |layer| layer.name.as_str());
    egui::ComboBox::from_id_salt("kerf layer choice")
        .selected_text(shown)
        .width(CHOICE)
        .show_ui(ui, |ui| {
            for layer in document.layers() {
                if ui
                    .selectable_label(now == Some(layer.id), &layer.name)
                    .clicked()
                {
                    actions.push(Action::MoveToLayer(layer.id));
                }
            }
        })
        .response
        .labelled_by(label);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_parts_share_is_what_every_one_of_them_has() {
        assert_eq!(shared([3, 3, 3].into_iter()), Some(3));
        assert_eq!(shared([3, 4, 3].into_iter()), None);
        assert_eq!(shared([7].into_iter()), Some(7));
        assert_eq!(shared(std::iter::empty::<u8>()), None);
    }

    /// What stands after a size, and what the way back is called: for a
    /// side its stock comes at within a range, both name the least such
    /// stock is made at, which is no measured size.
    #[test]
    fn a_size_within_a_range_is_called_the_thinnest_and_not_the_stocks() {
        assert_eq!(
            stock_size_words(Side::Thickness, false),
            "as the stock comes"
        );
        assert_eq!(stock_size_words(Side::Thickness, true), "the thinnest made");
        assert_eq!(stock_size_words(Side::Width, true), "the narrowest made");
        assert_eq!(way_back_words(Side::Thickness, false), "Use stock size");
        assert_eq!(way_back_words(Side::Thickness, true), "Use the thinnest");
        assert_eq!(way_back_words(Side::Width, true), "Use the narrowest");
    }

    #[test]
    fn the_delete_button_says_how_many() {
        assert_eq!(delete_button(1), "Delete this part");
        assert_eq!(delete_button(3), "Delete these 3 parts");
        assert_eq!(count_heading(2), "2 parts selected");
    }
}
