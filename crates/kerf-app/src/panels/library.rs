// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The library: the stock a part can be cut from, in the order the
//! catalogue lists it, under a heading for each kind.
//!
//! A row shows a stock's name and its section in the project's units, and
//! says where its sizes come from when the pointer rests on it. Where the
//! panel is too narrow for both on one line, the section goes on a line of
//! its own: a size is never cut short.
//!
//! There are two ways to get a part out of a row:
//!
//! - **Drag the row into the view.** The row sets the stock down as the
//!   payload of egui's drag-and-drop, the view shows a ghost of the part
//!   under the pointer, and letting go there puts it down
//!   (`tool::placing`). While the stock is carried its name follows the
//!   pointer.
//! - **Enter on the row, a double click, or its Add button** adds one part
//!   in the next free place. This is the keyboard's route.

use eframe::egui;
use kerf_core::units::show;
use kerf_core::{Category, Dimension, Side, Stock, StockId, Units};

use crate::action::{Action, Actions};
use crate::panels::plate;
use crate::session::Session;

/// The name of the search field.
pub const SEARCH_FIELD: &str = "Search the library";

/// What the library panel remembers between frames.
#[derive(Debug, Default)]
pub struct Library {
    /// What is typed in the search field.
    pub search: String,
    /// The row that was last clicked, which is shown marked.
    picked: Option<StockId>,
}

/// The name of a row's Add button, for a screen reader and for a test.
#[must_use]
pub fn add_button_name(stock: &Stock) -> String {
    format!("Add {}", stock.name)
}

/// The heading a kind of stock is listed under.
#[must_use]
pub const fn heading(category: Category) -> &'static str {
    match category {
        Category::Board => "Boards",
        Category::Dimension => "Dimension lumber",
        Category::Timber => "Timbers",
        Category::Hardwood => "Hardwood",
        Category::Sheet => "Sheet goods",
        Category::Other => "Other",
    }
}

/// A stock's section in words: thickness by width, each as the units write
/// it. A side the stock comes at within a range shows both ends, as a
/// sheet's thickness does. A side the stock leaves to the user says so,
/// with the most the stock can give if there is a most.
#[must_use]
pub fn section(stock: &Stock, units: Units) -> String {
    let side = |side: Side| match stock.side(side) {
        Dimension::Fixed(size) => show(size, units).to_string(),
        Dimension::Range { least, most } => {
            format!("{} to {}", show(least, units), show(most, units))
        }
        Dimension::Free {
            most: Some(most), ..
        } => format!("up to {}", show(most, units)),
        Dimension::Free { most: None, .. } => format!("any {side}"),
    };
    format!("{} \u{d7} {}", side(Side::Thickness), side(Side::Width))
}

/// What a stock's row says: its name and its section.
#[must_use]
pub fn row_text(stock: &Stock, units: Units) -> String {
    format!("{}   {}", stock.name, section(stock, units))
}

/// Whether a stock is listed for what is typed in the search field: every
/// word typed is somewhere in its name, its key or its heading, whatever
/// the capitals.
#[must_use]
pub fn matches(stock: &Stock, search: &str) -> bool {
    let within = format!("{} {} {}", stock.name, stock.id, heading(stock.category)).to_lowercase();
    search
        .split_whitespace()
        .all(|word| within.contains(&word.to_lowercase()))
}

/// Draws the library. Returns a hint for the status line when a row is
/// clicked once, which adds nothing.
pub fn show_panel(
    ui: &mut egui::Ui,
    session: &Session,
    library: &mut Library,
    actions: &mut Actions,
) -> Option<String> {
    ui.add_space(4.0);
    ui.heading("Library");
    let label = ui.label(SEARCH_FIELD);
    ui.add(
        egui::TextEdit::singleline(&mut library.search)
            .id(egui::Id::unique("kerf library search"))
            .hint_text("2x4, plywood, oak\u{2026}")
            .desired_width(f32::INFINITY),
    )
    .labelled_by(label.id);
    ui.add_space(4.0);

    let units = session.document().units();
    let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
    let mut hint = None;
    egui::ScrollArea::vertical()
        .id_salt("kerf library list")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut under: Option<Category> = None;
            let mut listed = 0_usize;
            for offered in session.catalog().all_stock() {
                if !matches(offered, &library.search) {
                    continue;
                }
                listed += 1;
                if under != Some(offered.category) {
                    if under.is_some() {
                        ui.add_space(6.0);
                    }
                    ui.strong(heading(offered.category));
                    under = Some(offered.category);
                }
                // The project's own copy of a stock may hold a size the
                // user measured.
                let stock = session.stock_for(offered);
                let picked = library.picked.as_ref() == Some(&stock.id);
                match stock_row(ui, stock, units, picked, enter) {
                    Asked::Nothing => {}
                    Asked::Pick => {
                        library.picked = Some(stock.id.clone());
                        hint = Some(format!(
                            "{}: drag it into the view to put one down where you want it, or \
                             double-click it, press Enter or use its Add button to add one.",
                            stock.name
                        ));
                    }
                    Asked::Add => {
                        library.picked = Some(stock.id.clone());
                        actions.push(Action::AddStock(stock.id.clone()));
                    }
                }
            }
            if listed == 0 {
                ui.weak(format!(
                    "No stock matches \u{201c}{}\u{201d}.",
                    library.search.trim()
                ));
            }
        });
    show_carried(ui, session);
    hint
}

/// While a stock is being dragged out of the library, writes its name
/// beside the pointer, over whatever the pointer is on. In the view the
/// ghost of the part says the same; everywhere else this is what shows
/// that the hand is carrying something.
fn show_carried(ui: &egui::Ui, session: &Session) {
    let ctx = ui.ctx();
    let Some(carried) = egui::DragAndDrop::payload::<StockId>(ctx) else {
        return;
    };
    let Some(at) = ctx.input(|input| input.pointer.latest_pos()) else {
        return;
    };
    let name = session
        .catalog()
        .stock(&carried)
        .map_or_else(|| carried.to_string(), |stock| stock.name.clone());
    let over_everything = egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::unique("kerf stock in the hand"),
    );
    plate(
        ui,
        &ctx.layer_painter(over_everything),
        at + egui::vec2(14.0, 16.0),
        &name,
        ctx.content_rect(),
    );
}

/// What the user did to a row.
enum Asked {
    Nothing,
    /// Clicked it once.
    Pick,
    /// Asked for a part of it.
    Add,
}

/// One row: the Add button at the right, and the stock's name and section
/// in the room that is left.
fn stock_row(ui: &mut egui::Ui, stock: &Stock, units: Units, picked: bool, enter: bool) -> Asked {
    let mut asked = Asked::Nothing;
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let add = ui
                .small_button("Add")
                .accessible_name(add_button_name(stock));
            if add.clicked() {
                asked = Asked::Add;
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                // On one line if there is room for it, and otherwise the
                // section on a line of its own.
                let one_line = row_text(stock, units);
                let font = egui::TextStyle::Button.resolve(ui.style());
                let room = ui.available_width() - 2.0 * ui.spacing().button_padding.x;
                let wide = ui
                    .painter()
                    .layout_no_wrap(one_line.clone(), font, egui::Color32::PLACEHOLDER)
                    .size()
                    .x;
                let shown = if wide <= room {
                    one_line.clone()
                } else {
                    format!("{}\n{}", stock.name, section(stock, units))
                };
                let row = ui
                    .add(
                        egui::Button::selectable(picked, shown)
                            .wrap()
                            .sense(egui::Sense::click_and_drag()),
                    )
                    .accessible_name(one_line)
                    .on_hover_text(&stock.source);
                // A drag carries the stock to the view, which puts it down.
                row.dnd_set_drag_payload(stock.id.clone());
                if row.double_clicked() || (row.has_focus() && enter) {
                    asked = Asked::Add;
                } else if row.clicked() {
                    asked = Asked::Pick;
                }
            });
        });
    });
    asked
}

#[cfg(test)]
mod tests {
    use kerf_catalog::Catalog;

    use super::*;

    fn stock(key: &str) -> Stock {
        Catalog::builtin()
            .expect("the built-in catalogue loads")
            .stock(&StockId::new(key))
            .unwrap_or_else(|| panic!("the catalogue has {key}"))
            .clone()
    }

    /// A stock that settles both sides shows both, thickness first, each
    /// as `units::show` writes it. The sizes are whatever the catalogue
    /// holds: the test writes them the same way and adds only the sign.
    #[test]
    fn a_section_is_thickness_by_width_in_the_projects_units() {
        let two_by_four = stock("2x4");
        let (Dimension::Fixed(thickness), Dimension::Fixed(width)) =
            (two_by_four.thickness, two_by_four.width)
        else {
            panic!("a 2x4 settles both sides");
        };
        assert_ne!(thickness, width, "the test needs two sizes to tell apart");
        for units in Units::ALL {
            assert_eq!(
                section(&two_by_four, units),
                format!("{} \u{d7} {}", show(thickness, units), show(width, units))
            );
        }
    }

    /// A sheet comes within a range of thickness, and its row shows both
    /// ends in the project's units, each as `units::show` writes it, with
    /// the mark of a rounded length where it is one.
    ///
    /// 3/4 plywood comes from 18.65 mm to 19.45 mm (PS 1-22 Table 10, read
    /// by the catalogue), and a sheet is 48 in = 1219.2 mm wide.
    ///
    /// - Millimetres: both ends are exact.
    /// - Fractional inches, to the nearest 64th of 396,875 nm: 47 of them
    ///   are 18,653,125 nm, 3,125 over the least, and 49 are 19,446,875 nm,
    ///   3,125 under the most. Both are rounded.
    /// - Decimal inches, to four places of 2,540 nm: 7,343 of them are
    ///   18,651,220 nm, 1,220 over the least (7,342 are 1,320 under), and
    ///   7,657 are 19,448,780 nm, 1,220 under the most. Both are rounded.
    #[test]
    fn a_side_that_comes_within_a_range_shows_both_ends_in_the_projects_units() {
        let sheet = stock("plywood-3/4");
        assert_eq!(
            section(&sheet, Units::Millimetres),
            "18.65 mm to 19.45 mm \u{d7} up to 1219.2 mm"
        );
        assert_eq!(
            section(&sheet, Units::FractionalInches),
            "~47/64\" to ~49/64\" \u{d7} up to 48\""
        );
        assert_eq!(
            section(&sheet, Units::DecimalInches),
            "~0.7343\" to ~0.7657\" \u{d7} up to 48\""
        );
        assert_eq!(
            row_text(&sheet, Units::FractionalInches),
            format!("{}   ~47/64\" to ~49/64\" \u{d7} up to 48\"", sheet.name)
        );

        // Whatever the catalogue holds for a sheet, the row is its two ends
        // as `show` writes them, and never the least alone.
        let Dimension::Range { least, most } = sheet.thickness else {
            panic!("a sheet comes within a range of thickness");
        };
        for units in Units::ALL {
            let text = section(&sheet, units);
            assert!(
                text.starts_with(&format!(
                    "{} to {} \u{d7} ",
                    show(least, units),
                    show(most, units)
                )),
                "{text}"
            );
        }
    }

    /// A side the stock leaves free says so: a sheet gives up to its
    /// panel's width, and a hardwood board is any width.
    #[test]
    fn a_free_side_says_what_the_stock_can_give() {
        let sheet = stock("plywood-3/4");
        let Dimension::Free {
            most: Some(most), ..
        } = sheet.width
        else {
            panic!("a sheet's width is free, up to the panel's");
        };
        let text = section(&sheet, Units::FractionalInches);
        assert!(
            text.ends_with(&format!(
                "\u{d7} up to {}",
                show(most, Units::FractionalInches)
            )),
            "{text}"
        );

        let board = stock("hardwood-4/4");
        assert!(
            matches!(board.width, Dimension::Free { most: None, .. }),
            "a hardwood board has no widest"
        );
        let text = section(&board, Units::Millimetres);
        assert!(text.ends_with("\u{d7} any width"), "{text}");
    }

    /// Every word typed must be found, in the name, the key or the
    /// heading, whatever the capitals. Nothing typed lists everything.
    #[test]
    fn the_search_wants_every_word() {
        let two_by_four = stock("2x4");
        assert!(matches(&two_by_four, ""));
        assert!(matches(&two_by_four, "   "));
        assert!(matches(&two_by_four, "2x4"));
        assert!(matches(&two_by_four, "2X4"));
        assert!(matches(&two_by_four, "lumber 2x"));
        assert!(!matches(&two_by_four, "2x6"));
        assert!(!matches(&two_by_four, "2x4 plywood"));

        let sheet = stock("plywood-3/4");
        assert!(matches(&sheet, "sheet"));
        assert!(matches(&sheet, "PLY"));
        assert!(!matches(&sheet, "lumber"));
    }
}
