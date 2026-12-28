// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The pages the shop is given: the cut list, the shopping list and the
//! cutting layout, with the tabs that switch between them and the model,
//! the choice of which parts they cover, and the saw.
//!
//! What the lists hold is `kerf_io::shop`'s and every word of them comes
//! from its `words`, in the project's units. This module only lays them
//! out. What the user does here is said as an [`Action`]: a click on a line
//! selects its parts, and a change to the saw or to a stock's lengths is
//! one command through the session, undone like any other.

use eframe::egui;
use kerf_core::{Document, Length, PartId, Saw, SpeciesId, StockId};
use kerf_io::shop::{Boards, Buy, CutLine, Hardwood, Plan, Sheets, Unlisted, words};

use crate::action::{Action, Actions};
use crate::fields::{FieldKey, Fields, Named, problem_text, show_problem};
use crate::session::Session;
use crate::shop::{Cover, Lists, Page, Saved, Shop};

/// The tick box that says whether layouts leave room for the blade.
pub const ALLOW_BLADE: &str = "Allow for the blade in layouts";
/// The name of the field that holds the width of the saw's blade.
pub const BLADE: &str = "Blade width";
/// The button that saves the list on show for a spreadsheet.
pub const SAVE_CSV: &str = "Save as CSV\u{2026}";
/// What stands before the choice of which parts the lists cover.
pub const LISTED: &str = "Parts listed:";
/// The heading over the lengths each stock is sold in.
pub const LENGTHS_SOLD: &str = "Lengths sold";
/// What a stock that lists no lengths invites.
pub const NO_LENGTHS_HINT: &str = "None are listed. Type the lengths your yard sells, separated \
                                   by commas, and press Enter.";
/// What the help on the lengths says.
const LENGTHS_HELP: &str = "The lengths the boards are laid out on. Type them as any length, \
                            separated by commas, and press Enter. Leave it empty if your yard \
                            lists none.";

/// The headings of the cut list's columns.
pub const CUT_COLUMNS: [&str; 8] = [
    "Quantity",
    "Names",
    "Layers",
    "Thickness",
    "Width",
    "Length to cut",
    "Between shoulders",
    "Notes",
];
/// The headings of the shopping list's columns.
pub const SHOPPING_COLUMNS: [&str; 3] = ["Stock", "What to buy", "Notes"];

/// The mark in front of a line whose size is not sure. Its words are in
/// the line's notes.
const UNSURE_MARK: &str = "\u{26a0}";

/// How wide the field of the blade's width is, in points.
const BLADE_FIELD: f32 = 80.0;
/// How wide the field of a stock's lengths is, in points.
const LENGTHS_FIELD: f32 = 300.0;
/// The room between the longest stock name and the fields of lengths.
const STOCK_NAME_GAP: f32 = 16.0;
/// The room in front of a line for the mark that it is selected.
const GUTTER: f32 = 14.0;
/// The least a column that wraps its words may be.
const LEAST_WRAPPED: f32 = 80.0;
/// How tall a board's bar is.
const BAR_HEIGHT: f32 = 30.0;

/// The colours of the pieces on a board, one after the other, so that two
/// neighbours can be told apart. Their edges are drawn too: the colour is
/// not all there is to tell them by.
const WOOD: [egui::Color32; 2] = [
    egui::Color32::from_rgb(224, 190, 140),
    egui::Color32::from_rgb(200, 160, 105),
];
/// The ink on a piece.
const ON_WOOD: egui::Color32 = egui::Color32::from_rgb(30, 20, 10);
/// What is left over: grey, and hatched, so that it is told by its lines
/// as well as its colour.
const LEFT_OVER: egui::Color32 = egui::Color32::from_rgb(80, 80, 80);
/// The hatching over what is left over.
const HATCH: egui::Color32 = egui::Color32::from_rgb(130, 130, 130);

/// The name of the field that holds the lengths a stock is sold in.
#[must_use]
pub fn lengths_field(stock: &str) -> String {
    format!("Lengths {stock} is sold in")
}

/// Text as it is drawn where it may wrap: a length such as `35 1/4"` and a
/// count such as `10 ft` are kept on one line, with a space that does not
/// break. What a screen reader is given keeps the plain space.
#[must_use]
pub fn whole(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut drawn = String::with_capacity(text.len());
    for (place, each) in chars.iter().enumerate() {
        let before = place.checked_sub(1).and_then(|was| chars.get(was));
        let after = chars.get(place + 1..).unwrap_or_default();
        let digits = after.iter().take_while(|c| c.is_ascii_digit()).count();
        let fraction = digits > 0
            && after.get(digits) == Some(&'/')
            && after.get(digits + 1).is_some_and(char::is_ascii_digit);
        let feet = after.starts_with(&['f', 't']);
        let keeps = *each == ' ' && before.is_some_and(char::is_ascii_digit) && (fraction || feet);
        drawn.push(if keeps { '\u{a0}' } else { *each });
    }
    drawn
}

/// How a paragraph is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ink {
    /// As text is.
    Plain,
    /// Quieter: what explains rather than lists.
    Weak,
    /// In the colour of a warning, which only draws the eye: the words
    /// say what is wrong.
    Problem,
}

/// A paragraph that wraps, with its lengths kept whole.
fn paragraph(ui: &mut egui::Ui, text: &str, ink: Ink) {
    let drawn = whole(text);
    let text = match ink {
        Ink::Plain => egui::RichText::new(drawn),
        Ink::Weak => egui::RichText::new(drawn).weak(),
        Ink::Problem => problem_text(ui, &drawn),
    };
    ui.add(egui::Label::new(text).wrap());
}

/// What a screen reader calls a line of a table: its cells that are not
/// empty, one after the other.
#[must_use]
pub fn row_name(cells: &[String]) -> String {
    cells
        .iter()
        .filter(|cell| !cell.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(", ")
}

/// The cells of a line of the cut list, in the order of
/// [`CUT_COLUMNS`], as the words module writes them.
#[must_use]
pub fn cut_cells(document: &Document, line: &CutLine) -> Vec<String> {
    let units = document.units();
    let [thickness, width, length] = words::size(units, line.to_cut);
    let quantity = if line.unsure {
        format!("{UNSURE_MARK} {}", line.quantity())
    } else {
        line.quantity().to_string()
    };
    vec![
        quantity,
        words::names(line),
        words::layers(document, line),
        thickness,
        width,
        length,
        words::between_shoulders(units, line).unwrap_or_default(),
        words::notes(units, line).join("; "),
    ]
}

/// The heading over the lines of one species: its name and how many parts
/// it has.
#[must_use]
pub fn species_heading(document: &Document, species: &SpeciesId, parts: usize) -> String {
    let count = if parts == 1 {
        "1 part".to_owned()
    } else {
        format!("{parts} parts")
    };
    format!("{} \u{2014} {count}", words::species(document, species))
}

/// The heading over the layout of one species and stock.
#[must_use]
pub fn stock_heading(document: &Document, species: &SpeciesId, stock: &StockId) -> String {
    format!(
        "{} \u{2014} {}",
        words::species(document, species),
        words::stock(document, stock)
    )
}

/// What a piece on a board is called when the pointer rests on it, and by
/// a screen reader: the part by name and number, and its length.
#[must_use]
pub fn piece_name(document: &Document, part: PartId, length: Length) -> String {
    format!(
        "{}, {}",
        words::part(document, part),
        words::length(document.units(), length)
    )
}

/// What a list says in place of a table when it covers no part.
#[must_use]
pub fn nothing_to_list(session: &Session, cover: Cover) -> &'static str {
    if session.document().parts().is_empty() {
        return "The project has no parts yet, so there is nothing to list. Add parts from the \
                library on the left.";
    }
    match cover {
        Cover::Project => "The project has no parts to list.",
        Cover::Layers => "No parts are in the layers ticked above.",
        Cover::Selection => "Nothing is selected. Select parts in the model to list only those.",
    }
}

/// The row of tabs that switches what the middle of the window shows. The
/// page on show is marked by a line under its name as well as by colour.
pub fn show_tabs(ui: &mut egui::Ui, page: Page, actions: &mut Actions) {
    // In the narrowest window the last tab goes on a second line rather
    // than under the panel beside it.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.spacing_mut().button_padding.x = 4.0;
        for each in Page::ALL {
            let chosen = each == page;
            let tab = ui.selectable_label(chosen, each.name());
            if chosen {
                let under = tab.rect.shrink2(egui::vec2(4.0, 0.0));
                ui.painter().line_segment(
                    [under.left_bottom(), under.right_bottom()],
                    egui::Stroke::new(2.0, ui.visuals().strong_text_color()),
                );
            }
            if tab.clicked() && !chosen {
                actions.push(Action::ShowPage(each));
            }
        }
    });
}

/// Draws a list page: the controls over the lists, then the list.
pub fn show_page(
    ui: &mut egui::Ui,
    session: &Session,
    shop: &mut Shop,
    fields: &mut Fields,
    actions: &mut Actions,
) {
    // The controls have a name of their own, and so does the list under
    // them: a list whose lines come and go does not rename them.
    ui.scope_builder(
        egui::UiBuilder::new().scope_id(egui::Id::unique("kerf list controls")),
        |ui| controls(ui, session, shop, fields, actions),
    );
    ui.separator();
    let cover = shop.cover;
    let page = shop.page;
    let lists = shop.lists(session);
    ui.scope_builder(
        egui::UiBuilder::new().scope_id(egui::Id::unique("kerf list body")),
        |ui| {
            if lists.is_empty() {
                ui.add(egui::Label::new(nothing_to_list(session, cover)).wrap());
                return;
            }
            match page {
                Page::CutList => cut_list(ui, session, lists, actions),
                Page::ShoppingList => shopping_list(ui, session, lists),
                Page::Layout => layout(ui, session, lists, fields, actions),
                Page::Model => {}
            }
        },
    );
}

/// The choice of which parts the lists cover, the saw, and saving the
/// list for a spreadsheet.
fn controls(
    ui: &mut egui::Ui,
    session: &Session,
    shop: &Shop,
    fields: &mut Fields,
    actions: &mut Actions,
) {
    let document = session.document();
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(LISTED);
        for cover in Cover::ALL {
            if ui.radio(shop.cover == cover, cover.name()).clicked() && shop.cover != cover {
                actions.push(Action::CoverParts(cover));
            }
        }
        if shop.cover == Cover::Layers {
            ui.separator();
            for layer in document.layers() {
                let mut ticked = shop.is_ticked(layer.id);
                if ui.checkbox(&mut ticked, &layer.name).changed() {
                    actions.push(Action::TickLayer(layer.id, ticked));
                }
            }
        }
    });
    let saw = document.saw();
    // The row wraps in a narrow window rather than run under the panel
    // beside it.
    ui.horizontal_wrapped(|ui| {
        let label = ui.label(BLADE).on_hover_text(
            "The width of the cut your saw's blade makes. Type it as any length and press Enter.",
        );
        let key = FieldKey::Kerf;
        if let Some(kerf) = fields.length(
            ui,
            key,
            saw.kerf,
            document.units(),
            Named::By(label.id),
            BLADE_FIELD,
        ) {
            actions.push_from(key, Action::SetSaw(Saw { kerf, ..saw }));
        }
        let mut allow = saw.allow_kerf;
        if ui
            .checkbox(&mut allow, ALLOW_BLADE)
            .on_hover_text(
                "Ticked, a layout leaves one blade width for every cut. Not ticked, it leaves \
                 none, for cutting on the waste side of the line.",
            )
            .changed()
        {
            actions.push(Action::SetSaw(Saw {
                allow_kerf: allow,
                ..saw
            }));
        }
        let saved = match shop.page {
            Page::CutList => Some(Saved::CutList),
            Page::ShoppingList => Some(Saved::ShoppingList),
            Page::Model | Page::Layout => None,
        };
        if let Some(saved) = saved {
            ui.separator();
            if ui.button(SAVE_CSV).clicked() {
                actions.push(Action::SaveList(saved));
            }
        }
    });
    show_problem(ui, fields, FieldKey::Kerf);
    ui.add_space(2.0);
}

// ----- Tables -------------------------------------------------------------

/// How a column takes its width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fit {
    /// As wide as its widest cell, on one line.
    Whole,
    /// Its words wrap: as wide as the room allows, and at least as wide as
    /// its longest word.
    Wrap,
}

/// The body font's width of `text` on one line.
fn text_width(ui: &egui::Ui, text: &str) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE)
        .size()
        .x
}

/// The width of the longest word of `text`.
fn widest_word(ui: &egui::Ui, text: &str) -> f32 {
    whole(text)
        .split(' ')
        .map(|word| text_width(ui, word))
        .fold(0.0, f32::max)
}

/// The width of each column. A heading may wrap at its spaces, so only its
/// longest word counts. Columns that wrap share the room the others leave,
/// each up to what it would take on one line.
fn widths(ui: &egui::Ui, columns: &[(&str, Fit)], rows: &[Vec<String>], room: f32) -> Vec<f32> {
    let spacing = ui.spacing().item_spacing.x;
    let mut least = Vec::with_capacity(columns.len());
    let mut most = Vec::with_capacity(columns.len());
    for (place, (heading, fit)) in columns.iter().enumerate() {
        let cells = rows.iter().filter_map(|row| row.get(place));
        let heading_least = widest_word(ui, heading);
        match fit {
            Fit::Whole => {
                let widest = cells
                    .map(|cell| text_width(ui, cell))
                    .fold(heading_least, f32::max);
                least.push(widest.ceil());
                most.push(widest.ceil());
            }
            Fit::Wrap => {
                let (word, line) =
                    cells.fold((heading_least, heading_least), |(word, line), cell| {
                        (
                            word.max(widest_word(ui, cell)),
                            line.max(text_width(ui, cell)),
                        )
                    });
                let low = word.max(line.min(LEAST_WRAPPED)).ceil();
                least.push(low);
                most.push(line.ceil().max(low));
            }
        }
    }
    let gaps = spacing * columns.len() as f32 + GUTTER;
    let mut spare = (room - gaps - least.iter().sum::<f32>()).max(0.0);
    let mut widths = least.clone();
    // Each column that wraps is given what it wants, in turn, while there
    // is room; what is still spare then goes to the last of them.
    let wrapped: Vec<usize> = (0..columns.len())
        .filter(|place| columns[*place].1 == Fit::Wrap)
        .collect();
    let wanted: f32 = wrapped
        .iter()
        .map(|place| most[*place] - least[*place])
        .sum();
    if wanted > 0.0 {
        let share = (spare / wanted).min(1.0);
        for place in &wrapped {
            let more = (most[*place] - least[*place]) * share;
            widths[*place] += more.floor();
            spare -= more.floor();
        }
    }
    if let Some(last) = wrapped.last() {
        widths[*last] += spare.max(0.0).floor();
    }
    widths
}

/// One line of a table: each cell in its column, wrapped to its width.
/// With an `id` the line can be clicked, and the keyboard can reach it;
/// a line that is `selected` is marked in front by a shape, and shown in
/// the colour of a selection.
fn table_row(
    ui: &mut egui::Ui,
    widths: &[f32],
    cells: Vec<egui::RichText>,
    clickable: Option<(egui::Id, String, bool)>,
    stripe: bool,
) -> Option<egui::Response> {
    let behind = ui.painter().add(egui::Shape::Noop);
    let chosen = clickable.as_ref().is_some_and(|(_, _, selected)| *selected);
    let drawn = ui.horizontal_top(|ui| {
        if chosen {
            // The words of a selected line stand out on its colour.
            ui.visuals_mut().override_text_color = Some(ui.visuals().selection.stroke.color);
        }
        ui.add_space(GUTTER);
        for (cell, width) in cells.into_iter().zip(widths) {
            ui.vertical(|ui| {
                ui.set_width(*width);
                ui.add(egui::Label::new(cell).wrap().selectable(false));
            });
        }
    });
    let rect = drawn
        .response
        .rect
        .expand2(egui::vec2(2.0, ui.spacing().item_spacing.y / 2.0));
    let visuals = ui.visuals().clone();
    let Some((id, name, selected)) = clickable else {
        if stripe {
            ui.painter().set(
                behind,
                egui::Shape::rect_filled(rect, 2.0, visuals.faint_bg_color),
            );
        }
        return None;
    };
    let response = ui.interact(rect, id, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Row, true, selected, &name));
    let fill = if selected {
        visuals.selection.bg_fill
    } else if response.hovered() || response.has_focus() {
        visuals.widgets.hovered.weak_bg_fill
    } else if stripe {
        visuals.faint_bg_color
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter()
        .set(behind, egui::Shape::rect_filled(rect, 2.0, fill));
    if selected {
        // A shape in front of the line, so that the colour is not all that
        // says it is selected.
        let middle = egui::pos2(rect.left() + GUTTER / 2.0, rect.top() + 11.0);
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                middle + egui::vec2(-4.0, -5.0),
                middle + egui::vec2(4.0, 0.0),
                middle + egui::vec2(-4.0, 5.0),
            ],
            visuals.strong_text_color(),
            egui::Stroke::NONE,
        ));
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            2.0,
            visuals.selection.stroke,
            egui::StrokeKind::Inside,
        );
    }
    Some(response)
}

/// A table: the headings of its columns, which stay in sight as its lines
/// scroll, then the lines `body` draws. A table wider than the room there
/// is scrolls sideways, headings and lines together.
fn table(
    ui: &mut egui::Ui,
    salt: &str,
    widths: &[f32],
    columns: &[(&str, Fit)],
    body: impl FnOnce(&mut egui::Ui),
) {
    let spacing = ui.spacing().item_spacing.x;
    let needed = widths.iter().sum::<f32>() + spacing * columns.len() as f32 + GUTTER + 4.0;
    let width = needed.max(ui.available_width());
    egui::ScrollArea::horizontal()
        .id_salt((salt, "across"))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(width);
            table_heading(ui, widths, columns);
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt(salt)
                .auto_shrink([false, false])
                .show(ui, body);
        });
}

/// The headings of a table's columns, which wrap at their spaces.
fn table_heading(ui: &mut egui::Ui, widths: &[f32], columns: &[(&str, Fit)]) {
    let cells = columns
        .iter()
        .map(|(heading, _)| egui::RichText::new(*heading).strong())
        .collect();
    table_row(ui, widths, cells, None, false);
}

// ----- The cut list ----------------------------------------------------------

fn cut_list(ui: &mut egui::Ui, session: &Session, lists: &Lists, actions: &mut Actions) {
    let document = session.document();
    let selection = session.selection();
    let columns: Vec<(&str, Fit)> = CUT_COLUMNS
        .iter()
        .map(|heading| {
            let fit = match *heading {
                "Names" | "Layers" | "Notes" => Fit::Wrap,
                _ => Fit::Whole,
            };
            (*heading, fit)
        })
        .collect();
    let rows: Vec<Vec<String>> = lists
        .cut
        .lines
        .iter()
        .map(|line| cut_cells(document, line))
        .collect();
    let widths = widths(ui, &columns, &rows, ui.available_width());
    let totals = lists.cut.species_totals();
    let warn = ui.visuals().warn_fg_color;
    table(ui, "kerf cut list", &widths, &columns, |ui| {
        let mut species: Option<&SpeciesId> = None;
        for (place, (line, cells)) in lists.cut.lines.iter().zip(rows).enumerate() {
            if species != Some(&line.species) {
                species = Some(&line.species);
                let parts = totals
                    .iter()
                    .find(|(each, _)| *each == line.species)
                    .map_or(0, |(_, count)| *count);
                ui.add_space(4.0);
                ui.strong(species_heading(document, &line.species, parts));
            }
            let name = row_name(&cells);
            let chosen =
                !selection.is_empty() && line.parts.iter().all(|part| selection.contains(part));
            let texts = cells
                .into_iter()
                .enumerate()
                .map(|(column, cell)| {
                    let text = egui::RichText::new(whole(&cell));
                    // The mark and the words say the size is not sure;
                    // the colour only draws the eye to them.
                    if line.unsure && (column == 0 || column == 7) {
                        text.color(warn)
                    } else {
                        text
                    }
                })
                .collect();
            let id = egui::Id::unique(("kerf cut list line", line.parts.first().copied()));
            let row = table_row(ui, &widths, texts, Some((id, name, chosen)), place % 2 == 1);
            if row.is_some_and(|row| row.clicked()) {
                actions.push(Action::SelectParts(line.parts.clone()));
            }
        }
    });
}

// ----- The shopping list -----------------------------------------------------

/// The notes of a shopping line that its words of what to buy do not
/// already say.
fn shopping_notes(document: &Document, line: &kerf_io::shop::ShoppingLine, buy: &str) -> String {
    words::shopping_notes(document, line)
        .into_iter()
        .filter(|note| !buy.contains(note.as_str()))
        .collect::<Vec<_>>()
        .join("; ")
}

fn shopping_list(ui: &mut egui::Ui, session: &Session, lists: &Lists) {
    let document = session.document();
    let columns = [
        (SHOPPING_COLUMNS[0], Fit::Whole),
        (SHOPPING_COLUMNS[1], Fit::Wrap),
        (SHOPPING_COLUMNS[2], Fit::Wrap),
    ];
    let rows: Vec<Vec<String>> = lists
        .shopping
        .lines
        .iter()
        .map(|line| {
            let buy = words::buy(document, line);
            let notes = shopping_notes(document, line, &buy);
            vec![words::stock(document, &line.stock), buy, notes]
        })
        .collect();
    let widths = widths(ui, &columns, &rows, ui.available_width());
    table(ui, "kerf shopping list", &widths, &columns, |ui| {
        let mut species: Option<&SpeciesId> = None;
        for (place, (line, cells)) in lists.shopping.lines.iter().zip(rows).enumerate() {
            if species != Some(&line.species) {
                species = Some(&line.species);
                ui.add_space(4.0);
                ui.strong(words::species(document, &line.species));
            }
            let texts = cells
                .iter()
                .map(|cell| egui::RichText::new(whole(cell)))
                .collect();
            table_row(ui, &widths, texts, None, place % 2 == 1);
        }
        ui.add_space(8.0);
        list_notes(ui, document, &lists.plan, lists);
    });
}

/// What is said once for the whole list: how sheets were counted, and the
/// parts whose size is not sure.
fn list_notes(ui: &mut egui::Ui, document: &Document, plan: &Plan, lists: &Lists) {
    let sheets = lists
        .shopping
        .lines
        .iter()
        .any(|line| matches!(line.buy, Buy::Sheets { .. }));
    if sheets {
        paragraph(ui, words::SHEETS_COUNTED, Ink::Weak);
    }
    if let Some(unsure) = words::unsure(document, plan) {
        paragraph(ui, &format!("{UNSURE_MARK} {unsure}"), Ink::Problem);
    }
}

// ----- The cutting layout ----------------------------------------------------

/// One species and stock of a plan.
#[derive(Debug, Clone, Copy)]
enum Laid<'a> {
    Boards(&'a Boards),
    Unlisted(&'a Unlisted),
    Sheets(&'a Sheets),
    Hardwood(&'a Hardwood),
}

impl Laid<'_> {
    const fn wood(&self) -> (&SpeciesId, &StockId) {
        match self {
            Self::Boards(each) => (&each.species, &each.stock),
            Self::Unlisted(each) => (&each.species, &each.stock),
            Self::Sheets(each) => (&each.species, &each.stock),
            Self::Hardwood(each) => (&each.species, &each.stock),
        }
    }
}

/// Every species and stock of the plan, in the shopping list's order.
fn laid_out(lists: &Lists) -> Vec<Laid<'_>> {
    let plan = &lists.plan;
    let mut laid: Vec<Laid<'_>> = plan
        .boards
        .iter()
        .map(Laid::Boards)
        .chain(plan.unlisted.iter().map(Laid::Unlisted))
        .chain(plan.sheets.iter().map(Laid::Sheets))
        .chain(plan.hardwood.iter().map(Laid::Hardwood))
        .collect();
    laid.sort_by_key(|each| {
        let (species, stock) = each.wood();
        lists
            .shopping
            .lines
            .iter()
            .position(|line| line.species == *species && line.stock == *stock)
            .unwrap_or(usize::MAX)
    });
    laid
}

/// The shopping line of one species and stock.
fn shopping_line<'a>(
    lists: &'a Lists,
    species: &SpeciesId,
    stock: &StockId,
) -> Option<&'a kerf_io::shop::ShoppingLine> {
    lists
        .shopping
        .lines
        .iter()
        .find(|line| line.species == *species && line.stock == *stock)
}

fn layout(
    ui: &mut egui::Ui,
    session: &Session,
    lists: &Lists,
    fields: &mut Fields,
    actions: &mut Actions,
) {
    let document = session.document();
    let laid = laid_out(lists);
    egui::ScrollArea::vertical()
        .id_salt("kerf cutting layout")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            paragraph(
                ui,
                &format!(
                    "Laid out for a {}.",
                    words::saw(document.units(), lists.plan.saw)
                ),
                Ink::Plain,
            );
            if !lists.plan.boards.is_empty() {
                paragraph(ui, words::BOARD_ENDS, Ink::Weak);
            }
            if let Some(unsure) = words::unsure(document, &lists.plan) {
                paragraph(ui, &format!("{UNSURE_MARK} {unsure}"), Ink::Problem);
            }
            lengths_sold(ui, document, &laid, fields, actions);

            // Every board is drawn to one scale, so that a short board looks
            // short beside a long one.
            let longest = lists
                .plan
                .boards
                .iter()
                .flat_map(|each| each.boards.iter().map(|board| board.length))
                .max()
                .unwrap_or(Length::ZERO);
            let beside = lists
                .plan
                .boards
                .iter()
                .flat_map(|each| each.boards.iter())
                .map(|board| text_width(ui, &words::board_length(document.units(), board.length)))
                .fold(0.0, f32::max)
                + 12.0;
            let scale = Scale {
                longest,
                room: (ui.available_width() - beside).max(40.0),
            };
            let mut sheets = false;
            for each in laid {
                let (species, stock) = each.wood();
                ui.add_space(10.0);
                ui.strong(stock_heading(document, species, stock));
                let line = shopping_line(lists, species, stock);
                match each {
                    Laid::Boards(boards) => {
                        for (number, board) in boards.boards.iter().enumerate() {
                            paragraph(ui, &words::board(document, number + 1, board), Ink::Weak);
                            draw_board(ui, session, board, lists.plan.saw, scale, actions);
                        }
                    }
                    Laid::Unlisted(_) | Laid::Hardwood(_) => {
                        if let Some(line) = line {
                            paragraph(ui, &words::buy(document, line), Ink::Plain);
                            if let Some(counted) = words::counted_on(document, line) {
                                paragraph(ui, &counted, Ink::Weak);
                            }
                        }
                    }
                    Laid::Sheets(laid) => {
                        sheets = true;
                        for (number, sheet) in laid.sheets.iter().enumerate() {
                            paragraph(ui, &words::sheet(document, number + 1, sheet), Ink::Plain);
                        }
                    }
                }
                if let Some(left_out) = line.and_then(|line| words::left_out(document, line)) {
                    paragraph(ui, &left_out, Ink::Problem);
                }
            }
            if sheets {
                ui.add_space(8.0);
                paragraph(ui, words::SHEETS_COUNTED, Ink::Weak);
            }
        });
}

/// The lengths each stock bought by the piece is sold in, one field for
/// each stock, which the user changes to what their yard sells.
fn lengths_sold(
    ui: &mut egui::Ui,
    document: &Document,
    laid: &[Laid<'_>],
    fields: &mut Fields,
    actions: &mut Actions,
) {
    let mut stocks: Vec<&StockId> = Vec::new();
    for each in laid {
        if let Laid::Boards(Boards { stock, .. }) | Laid::Unlisted(Unlisted { stock, .. }) = each
            && !stocks.contains(&stock)
        {
            stocks.push(stock);
        }
    }
    if stocks.is_empty() {
        return;
    }
    ui.add_space(8.0);
    ui.strong(LENGTHS_SOLD).on_hover_text(LENGTHS_HELP);
    let units = document.units();
    // The fields stand in a column, after the longest of the names.
    let column = stocks
        .iter()
        .filter_map(|id| document.stock(id))
        .map(|stock| text_width(ui, &stock.name))
        .fold(0.0, f32::max)
        + STOCK_NAME_GAP;
    for id in stocks {
        let Some(stock) = document.stock(id) else {
            continue;
        };
        let key = FieldKey::stock_lengths(id);
        let name = lengths_field(&stock.name);
        ui.horizontal(|ui| {
            let label = ui.label(&stock.name);
            if label.rect.width() < column {
                ui.add_space(column - label.rect.width());
            }
            let room = ui.available_width().min(LENGTHS_FIELD);
            if let Some(lengths) =
                fields.lengths(ui, key, &stock.lengths, units, Named::As(&name), room)
            {
                actions.push_from(key, Action::SetStockLengths(id.clone(), lengths));
            }
        });
        if stock.lengths.is_empty() {
            paragraph(ui, NO_LENGTHS_HINT, Ink::Weak);
        }
        show_problem(ui, fields, key);
    }
}

/// How boards are drawn: the longest across the room there is.
#[derive(Debug, Clone, Copy)]
struct Scale {
    longest: Length,
    room: f32,
}

impl Scale {
    /// How far along a bar a length comes, in points.
    fn of(self, length: Length) -> f32 {
        if !self.longest.is_positive() {
            return 0.0;
        }
        (length.nm() as f64 / self.longest.nm() as f64 * f64::from(self.room)) as f32
    }
}

/// One board as a bar: each part marked off with its name and length, the
/// cuts between them, what is left over hatched and labelled, and the
/// board's length beside it. A part can be pointed at and clicked.
fn draw_board(
    ui: &mut egui::Ui,
    session: &Session,
    board: &kerf_io::shop::Board,
    saw: Saw,
    scale: Scale,
    actions: &mut Actions,
) {
    let document = session.document();
    let units = document.units();
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), BAR_HEIGHT),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect.expand(2.0));
    let font = egui::TextStyle::Body.resolve(ui.style());
    let left = rect.left();
    let at = |length: Length| left + scale.of(length);
    let whole =
        egui::Rect::from_min_max(rect.left_top(), egui::pos2(at(board.length), rect.bottom()));
    // Under everything, the colour of a cut: what shows between two parts
    // is the wood the blade takes.
    painter.rect_filled(whole, 2.0, egui::Color32::from_rgb(40, 30, 20));
    let allowance = saw.allowance();
    let mut along = Length::ZERO;
    let last = board.pieces.len().saturating_sub(1);
    for (place, piece) in board.pieces.iter().enumerate() {
        let start = along;
        along = Length::from_nm(along.nm().saturating_add(piece.length.nm()));
        let piece_rect = egui::Rect::from_min_max(
            egui::pos2(at(start), rect.top()),
            egui::pos2(at(along), rect.bottom()),
        );
        if place < last {
            along = Length::from_nm(along.nm().saturating_add(allowance.nm()));
        }
        let name = piece_name(document, piece.part, piece.length);
        let id = egui::Id::unique(("kerf layout piece", piece.part));
        let response = ui
            .interact(piece_rect, id, egui::Sense::click())
            .on_hover_text(&name);
        let selected = session.selection().contains(&piece.part);
        response
            .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &name));
        painter.rect_filled(piece_rect, 0.0, WOOD[place % 2]);
        let edge = if selected || response.hovered() || response.has_focus() {
            egui::Stroke::new(3.0, ui.visuals().strong_text_color())
        } else {
            egui::Stroke::new(1.0, ON_WOOD)
        };
        painter.rect_stroke(piece_rect, 0.0, edge, egui::StrokeKind::Inside);
        let part_name = document
            .part(piece.part)
            .map_or_else(String::new, |part| part.name.clone());
        let length = words::length(units, piece.length);
        // The name and the length if they fit, then the length alone, then
        // the length in smaller type. A piece too short for any of them is
        // named when the pointer rests on it, and in the line above.
        let room = piece_rect.width() - 6.0;
        let small = egui::TextStyle::Small.resolve(ui.style());
        let full = format!("{part_name} {length}");
        let tries = [
            (full, font.clone()),
            (length.clone(), font.clone()),
            (length, small),
        ];
        let fits = tries.into_iter().find(|(text, size)| {
            painter
                .layout_no_wrap(text.clone(), size.clone(), ON_WOOD)
                .size()
                .x
                <= room
        });
        if let Some((text, size)) = fits {
            painter.text(
                piece_rect.center(),
                egui::Align2::CENTER_CENTER,
                text,
                size,
                ON_WOOD,
            );
        }
        if response.clicked() {
            actions.push(Action::SelectOnly(piece.part));
        }
    }
    if board.left_over.is_positive() {
        let start = Length::from_nm(board.length.nm().saturating_sub(board.left_over.nm()));
        let spare = egui::Rect::from_min_max(
            egui::pos2(at(start), rect.top()),
            egui::pos2(at(board.length), rect.bottom()),
        );
        painter.rect_filled(spare, 0.0, LEFT_OVER);
        let hatched = painter.with_clip_rect(spare);
        let mut x = spare.left() - BAR_HEIGHT;
        while x < spare.right() {
            hatched.line_segment(
                [
                    egui::pos2(x, spare.bottom()),
                    egui::pos2(x + BAR_HEIGHT, spare.top()),
                ],
                egui::Stroke::new(1.0, HATCH),
            );
            x += 8.0;
        }
        let length = words::length(units, board.left_over);
        if text_width(ui, &length) <= spare.width() - 8.0 {
            let plate = painter.layout_no_wrap(length, font.clone(), egui::Color32::WHITE);
            let plate_rect =
                egui::Rect::from_center_size(spare.center(), plate.size() + egui::vec2(6.0, 2.0));
            painter.rect_filled(plate_rect, 2.0, LEFT_OVER);
            painter.galley(
                plate_rect.min + egui::vec2(3.0, 1.0),
                plate,
                egui::Color32::WHITE,
            );
        }
    }
    painter.rect_stroke(
        whole,
        2.0,
        egui::Stroke::new(1.0, ui.visuals().strong_text_color()),
        egui::StrokeKind::Outside,
    );
    painter.text(
        egui::pos2(whole.right() + 8.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        words::board_length(units, board.length),
        font,
        ui.visuals().text_color(),
    );
}
