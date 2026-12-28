// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The library: the stock a part can be cut from, in the order the
//! catalogue lists it, under a heading for each kind.
//!
//! A row shows a stock's name and its section in the project's units, and
//! says where its sizes come from when the pointer rests on it. For stock
//! that comes within a range, as a sheet does in thickness, it first says
//! what such stock measures and to measure the piece in the shop before a
//! cut depends on it ([`measure_first`]). Where the panel is too narrow for
//! a name and a section on one line, the section goes on a line of its
//! own: a size is never cut short.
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
use kerf_core::{Category, Dimension, Side, Species, Stock, StockId, Units};

use crate::action::{Action, Actions};
use crate::panels::plate;
use crate::session::{Offered, Session};

/// The name of the search field.
pub const SEARCH_FIELD: &str = "Search the library";
/// What the empty search field offers to look for. Each of the three finds
/// something in the library, and a test holds it to that.
pub const SEARCH_HINT: &str = "2x4, plywood, oak\u{2026}";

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

/// The word for the least a side can be: the thinnest, or the narrowest.
#[must_use]
pub const fn slightest(side: Side) -> &'static str {
    match side {
        Side::Thickness => "thinnest",
        Side::Width => "narrowest",
    }
}

/// What to know before cutting for a stock that comes within a range on
/// `side`, as a sheet of plywood does in thickness: what such stock
/// measures, from the least to the most in the project's units, that Kerf
/// draws the least of them, and what to do about that before a cut depends
/// on it. `None` for a side the stock settles at one size or leaves free.
///
/// The model says that the side comes within a range and gives its two
/// ends. This only puts that in the words of the shop.
#[must_use]
pub fn measure_first(stock: &Stock, side: Side, units: Units) -> Option<String> {
    let Dimension::Range { least, most } = stock.side(side) else {
        return None;
    };
    let (pieces, a_piece, look) = if stock.category == Category::Sheet {
        ("Sheets", "a sheet", "read its stamp, measure the sheet")
    } else {
        ("Pieces", "a piece", "measure the piece")
    };
    let (across, cut) = match side {
        Side::Thickness => ("thick", "cut a groove for"),
        Side::Width => ("wide", "cut anything to fit"),
    };
    Some(format!(
        "{pieces} sold as {name} measure from {least} to {most} {across}. Kerf draws the \
         {slightest} until a {side} is typed. Before you {cut} {a_piece}, {look}, and type its \
         {side} for the part.",
        name = stock.name,
        least = show(least, units),
        most = show(most, units),
        slightest = slightest(side),
    ))
}

/// What is said when the pointer rests on a stock: what to measure before
/// cutting, for stock that comes within a range, and then where the
/// catalogue's sizes come from.
#[must_use]
pub fn hover_text(stock: &Stock, units: Units) -> String {
    let mut text = String::new();
    for side in [Side::Thickness, Side::Width] {
        if let Some(advice) = measure_first(stock, side, units) {
            text.push_str(&advice);
            text.push_str("\n\n");
        }
    }
    text.push_str(&stock.source);
    text
}

/// Whether a stock is listed for what is typed in the search field: every
/// word typed is somewhere in its name, its key, its heading or the name of
/// a wood it is sold in, whatever the capitals. `sold_in` is those woods,
/// as the session gives them. So "oak" finds the boards that are sold in
/// red oak, though no row is called oak.
#[must_use]
pub fn matches(stock: &Stock, sold_in: &[&Species], search: &str) -> bool {
    let mut within = format!("{} {} {}", stock.name, stock.id, heading(stock.category));
    for wood in sold_in {
        within.push(' ');
        within.push_str(&wood.name);
    }
    let within = within.to_lowercase();
    search
        .split_whitespace()
        .all(|word| within.contains(&word.to_lowercase()))
}

/// The woods whose names hold a word that is typed in the search field,
/// in the order given and each once. They are named under the field, so
/// that a row listed for its wood is not a puzzle: the row itself does not
/// say what it is sold in.
#[must_use]
pub fn woods_searched_for<'a>(woods: &[&'a Species], search: &str) -> Vec<&'a str> {
    let words: Vec<String> = search.split_whitespace().map(str::to_lowercase).collect();
    woods
        .iter()
        .filter(|wood| {
            let name = wood.name.to_lowercase();
            words.iter().any(|word| name.contains(word))
        })
        .map(|wood| wood.name.as_str())
        .collect()
}

/// The wood a part from a row is to be, by what is typed in the search
/// field: of the woods the row's stock is sold in (`sold_in`), the one whose
/// name holds the most of the typed words, if one holds more than any
/// other. "walnut" names walnut; "red oak" names red oak and not white
/// oak; "oak" alone names no one oak, and the part is of the stock's usual
/// wood.
#[must_use]
pub fn searched_wood(sold_in: &[&Species], search: &str) -> Option<kerf_core::SpeciesId> {
    let words: Vec<String> = search.split_whitespace().map(str::to_lowercase).collect();
    let mut best: Option<(&Species, usize)> = None;
    let mut tied = false;
    for wood in sold_in {
        let name = wood.name.to_lowercase();
        let held = words
            .iter()
            .filter(|word| name.contains(word.as_str()))
            .count();
        if held == 0 {
            continue;
        }
        match best {
            Some((_, most)) if held < most => {}
            Some((_, most)) if held == most => tied = true,
            _ => {
                best = Some((wood, held));
                tied = false;
            }
        }
    }
    best.filter(|_| !tied).map(|(wood, _)| wood.id.clone())
}

/// What stands under the search field when a word typed there is in the
/// name of a wood.
#[must_use]
pub fn woods_note(names: &[&str]) -> Option<String> {
    let listed = match names {
        [] => return None,
        [one] => (*one).to_owned(),
        [first @ .., last] => format!("{} or {last}", first.join(", ")),
    };
    Some(format!("Includes stock sold in {listed}."))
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
            .hint_text(SEARCH_HINT)
            .desired_width(f32::INFINITY),
    )
    .labelled_by(label.id);

    // What is listed, and the woods among those it is sold in that were
    // searched for by name.
    let listed: Vec<(&Stock, Vec<&Species>)> = session
        .catalog()
        .all_stock()
        .iter()
        .map(|offered| (offered, session.woods_sold(offered)))
        .filter(|(offered, sold_in)| matches(offered, sold_in, &library.search))
        .collect();
    let sold_in: Vec<&Species> = session
        .all_woods()
        .into_iter()
        .filter(|wood| {
            listed
                .iter()
                .any(|(_, sold_in)| sold_in.iter().any(|sold| sold.id == wood.id))
        })
        .collect();
    // Said only where a row is there for its wood alone: a search for
    // plywood finds every sheet by its name, and needs no telling.
    let for_its_wood = listed
        .iter()
        .any(|(offered, _)| !matches(offered, &[], &library.search));
    if for_its_wood && let Some(note) = woods_note(&woods_searched_for(&sold_in, &library.search)) {
        ui.add(egui::Label::new(egui::RichText::new(note).weak()).wrap());
    }
    ui.add_space(4.0);

    let units = session.document().units();
    let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
    let mut hint = None;
    egui::ScrollArea::vertical()
        .id_salt("kerf library list")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut under: Option<Category> = None;
            for (offered, sold_in) in &listed {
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
                let asked_for = Offered {
                    stock: stock.id.clone(),
                    wood: searched_wood(sold_in, &library.search),
                };
                match stock_row(ui, stock, &asked_for, units, picked, enter) {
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
                        actions.push(Action::AddStock(asked_for));
                    }
                }
            }
            if listed.is_empty() {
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
    let Some(carried) = egui::DragAndDrop::payload::<Offered>(ctx) else {
        return;
    };
    let Some(at) = ctx.input(|input| input.pointer.latest_pos()) else {
        return;
    };
    let name = session
        .catalog()
        .stock(&carried.stock)
        .map_or_else(|| carried.stock.to_string(), |stock| stock.name.clone());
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

/// A row's words for the room it has, given how wide a line of text is:
///
/// - on one line if that fits;
/// - otherwise the name, and the section on a line of its own;
/// - and if the section alone is too wide, as a sheet's is in millimetres,
///   its thickness and its width on a line each, parted after the times
///   sign. Left to wrap where it will, the line breaks before the last
///   unit and leaves it on a line by itself.
fn row_lines(stock: &Stock, units: Units, room: f32, width_of: impl Fn(&str) -> f32) -> String {
    let one_line = row_text(stock, units);
    if width_of(&one_line) <= room {
        return one_line;
    }
    let section = section(stock, units);
    let section = if width_of(&section) <= room {
        section
    } else {
        section.replacen(" \u{d7} ", " \u{d7}\n", 1)
    };
    format!("{}\n{section}", stock.name)
}

/// One row: the Add button at the right, and the stock's name and section
/// in the room that is left.
fn stock_row(
    ui: &mut egui::Ui,
    stock: &Stock,
    asked_for: &Offered,
    units: Units,
    picked: bool,
    enter: bool,
) -> Asked {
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
                let one_line = row_text(stock, units);
                let font = egui::TextStyle::Button.resolve(ui.style());
                let room = ui.available_width() - 2.0 * ui.spacing().button_padding.x;
                let painter = ui.painter();
                let shown = row_lines(stock, units, room, |text| {
                    painter
                        .layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::PLACEHOLDER)
                        .size()
                        .x
                });
                let row = ui
                    .add(
                        egui::Button::selectable(picked, shown)
                            .wrap()
                            .sense(egui::Sense::click_and_drag()),
                    )
                    .accessible_name(one_line)
                    .on_hover_text(hover_text(stock, units));
                // A drag carries the stock to the view, which puts it down.
                row.dnd_set_drag_payload(asked_for.clone());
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

    /// A sheet's row says, when the pointer rests on it, what sheets sold
    /// under that name measure, that Kerf draws the thinnest, and to read
    /// the stamp and measure the sheet before cutting a groove for it. The
    /// two ends are the catalogue's, written as the project's units write
    /// them, and where the sizes come from follows.
    #[test]
    fn a_sheet_says_what_it_measures_and_to_measure_it_before_a_groove_is_cut() {
        let sheet = stock("plywood-3/4");
        let Dimension::Range { least, most } = sheet.thickness else {
            panic!("a sheet comes within a range of thickness");
        };
        for units in Units::ALL {
            let advice = measure_first(&sheet, Side::Thickness, units).expect("advice for a sheet");
            assert_eq!(
                advice,
                format!(
                    "Sheets sold as 3/4 plywood measure from {} to {} thick. Kerf draws the \
                     thinnest until a thickness is typed. Before you cut a groove for a sheet, \
                     read its stamp, measure the sheet, and type its thickness for the part.",
                    show(least, units),
                    show(most, units)
                )
            );
            // The words of the shop, and none of the data file's.
            let lower = advice.to_lowercase();
            let words: Vec<&str> = lower
                .split(|letter: char| !letter.is_alphabetic())
                .collect();
            for word in [
                "row",
                "least",
                "most",
                "range",
                "catalogue",
                "nominal",
                "minimum",
                "maximum",
            ] {
                assert!(
                    !words.contains(&word),
                    "\u{201c}{word}\u{201d} in: {advice}"
                );
            }
            assert_eq!(
                hover_text(&sheet, units),
                format!("{advice}\n\n{}", sheet.source)
            );
        }
        // In the project's units: millimetres and inches do not read alike.
        let advice = |units| measure_first(&sheet, Side::Thickness, units).expect("advice");
        let in_mm = advice(Units::Millimetres);
        assert!(in_mm.contains(" mm to ") && !in_mm.contains('"'), "{in_mm}");
        let in_inches = advice(Units::FractionalInches);
        assert!(
            in_inches.contains("\" to ") && !in_inches.contains(" mm"),
            "{in_inches}"
        );

        // A sheet's width is the user's to choose, and a 2x4 comes at one
        // size each way: nothing to measure first, and the row says where
        // its sizes come from, as before.
        assert_eq!(measure_first(&sheet, Side::Width, Units::Millimetres), None);
        let two_by_four = stock("2x4");
        for side in [Side::Width, Side::Thickness] {
            assert_eq!(measure_first(&two_by_four, side, Units::Millimetres), None);
        }
        assert_eq!(
            hover_text(&two_by_four, Units::Millimetres),
            two_by_four.source
        );
    }

    /// A row is one line where there is room, the section on a line of its
    /// own where there is not, and a section that is itself too wide is
    /// parted after the times sign.
    ///
    /// By hand, counting a letter as one wide: a row is its stock's name,
    /// three spaces and its section, so the section alone is narrower than
    /// the row by the name and three. Room for the whole row gives one
    /// line; one letter less gives two; room for the section alone still
    /// gives two; one letter less than that gives three.
    #[test]
    fn a_row_is_laid_out_for_the_room_it_has() {
        let two_by_four = stock("2x4");
        let units = Units::Millimetres;
        let letters = |text: &str| text.chars().count() as f32;
        let whole = row_text(&two_by_four, units);
        let section = section(&two_by_four, units);
        let (thickness, width) = section.split_once(" \u{d7} ").expect("two sides");
        assert_eq!(letters(&whole), 3.0 + 3.0 + letters(&section));

        let lines = |room: f32| row_lines(&two_by_four, units, room, letters);
        assert_eq!(lines(letters(&whole)), whole);
        assert_eq!(lines(letters(&whole) - 1.0), format!("2x4\n{section}"));
        assert_eq!(lines(letters(&section)), format!("2x4\n{section}"));
        assert_eq!(
            lines(letters(&section) - 1.0),
            format!("2x4\n{thickness} \u{d7}\n{width}")
        );
    }

    /// The same for any other stock and side the model gives a range for,
    /// in words that fit it. The range here is the test's own: a 2x4 said
    /// to come from an eighth of an inch under its width up to its width.
    #[test]
    fn stock_that_is_no_sheet_is_spoken_of_as_pieces() {
        let mut odd = stock("2x4");
        let width = odd.width.fixed().expect("a 2x4 has a width");
        let eighth = kerf_core::Length::NM_PER_INCH / 8;
        let least = kerf_core::Length::from_nm(width.nm() - eighth);
        odd.width = Dimension::Range { least, most: width };
        let units = Units::DecimalInches;
        assert_eq!(
            measure_first(&odd, Side::Width, units),
            Some(format!(
                "Pieces sold as 2x4 measure from {} to {} wide. Kerf draws the narrowest until \
                 a width is typed. Before you cut anything to fit a piece, measure the piece, \
                 and type its width for the part.",
                show(least, units),
                show(width, units)
            ))
        );
        assert_eq!(slightest(Side::Thickness), "thinnest");
        assert_eq!(slightest(Side::Width), "narrowest");
    }

    /// Every word typed must be found, in the name, the key or the
    /// heading, whatever the capitals. Nothing typed lists everything.
    #[test]
    fn the_search_wants_every_word() {
        let two_by_four = stock("2x4");
        assert!(matches(&two_by_four, &[], ""));
        assert!(matches(&two_by_four, &[], "   "));
        assert!(matches(&two_by_four, &[], "2x4"));
        assert!(matches(&two_by_four, &[], "2X4"));
        assert!(matches(&two_by_four, &[], "lumber 2x"));
        assert!(!matches(&two_by_four, &[], "2x6"));
        assert!(!matches(&two_by_four, &[], "2x4 plywood"));

        let sheet = stock("plywood-3/4");
        assert!(matches(&sheet, &[], "sheet"));
        assert!(matches(&sheet, &[], "PLY"));
        assert!(!matches(&sheet, &[], "lumber"));
    }

    /// The wood a part from a searched row is made of: the one wood whose
    /// name holds the most typed words. By hand, from the catalogue's list
    /// for 4/4 hardwood (red oak, white oak, ..., walnut): "walnut" names
    /// walnut alone; "red oak" holds two words of Red oak and one of White
    /// oak, so red oak; "oak" holds one word of each oak, a tie, so none;
    /// "4/4" names no wood.
    #[test]
    fn the_wood_searched_for_is_the_one_named_most_fully() {
        let catalog = Catalog::builtin().expect("the built-in catalogue loads");
        let board = stock("hardwood-4/4");
        let woods = sold_in(&catalog, &board);
        let named = |search: &str| {
            searched_wood(&woods, search).map(|id| {
                catalog
                    .species(&id)
                    .expect("the catalogue has the wood")
                    .name
                    .clone()
            })
        };
        assert_eq!(named("walnut").as_deref(), Some("Walnut"));
        assert_eq!(named("WALNUT 4/4").as_deref(), Some("Walnut"));
        assert_eq!(named("red oak").as_deref(), Some("Red oak"));
        assert_eq!(named("oak"), None);
        assert_eq!(named("4/4"), None);
        assert_eq!(named(""), None);
    }

    /// The woods a stock is sold in, as the catalogue lists them.
    fn sold_in<'a>(catalog: &'a Catalog, stock: &Stock) -> Vec<&'a Species> {
        stock
            .species
            .iter()
            .map(|id| catalog.species(id).expect("the catalogue has the wood"))
            .collect()
    }

    /// The search finds a stock by the name of a wood it is sold in, though
    /// no row is called by a wood.
    ///
    /// By hand, from the catalogue's own lists: a 4/4 hardwood board is
    /// sold in red oak and in walnut, and a 2x4 in western red cedar and in
    /// southern yellow pine and in neither of the first two. The test first
    /// checks that the catalogue still says so. So "oak" and "walnut" find
    /// the board and not the 2x4, and "cedar" and "pine" find the 2x4 and
    /// not the board. A wood and a size narrow it to the one row.
    #[test]
    fn a_wood_typed_in_the_search_finds_the_stock_sold_in_it() {
        let catalog = Catalog::builtin().expect("the built-in catalogue loads");
        let board = stock("hardwood-4/4");
        let stud = stock("2x4");
        let sells = |stock: &Stock, wood: &str| {
            sold_in(&catalog, stock)
                .iter()
                .any(|species| species.name == wood)
        };
        for wood in ["Red oak", "Walnut"] {
            assert!(sells(&board, wood) && !sells(&stud, wood), "{wood}");
        }
        for wood in ["Western red cedar", "Southern yellow pine"] {
            assert!(sells(&stud, wood) && !sells(&board, wood), "{wood}");
        }
        let finds = |stock: &Stock, search: &str| matches(stock, &sold_in(&catalog, stock), search);

        for search in ["oak", "walnut", "WALNUT", "red oak"] {
            assert!(finds(&board, search), "{search} finds the board");
            assert!(!finds(&stud, search), "{search} does not find the 2x4");
        }
        for search in ["cedar", "pine", "Yellow Pine"] {
            assert!(finds(&stud, search), "{search} finds the 2x4");
            assert!(!finds(&board, search), "{search} does not find the board");
        }
        assert!(finds(&board, "walnut 4/4"));
        assert!(!finds(&stock("hardwood-8/4"), "walnut 4/4"));
        assert!(!finds(&board, "walnut 2x4"));

        // Each of the four finds something in the library, and not all of
        // it: by the rule, a stock is found for a wood exactly when the
        // word is in the name of a wood it lists, or in its own.
        for search in ["oak", "pine", "walnut", "cedar"] {
            let found: Vec<&Stock> = catalog
                .all_stock()
                .iter()
                .filter(|stock| finds(stock, search))
                .collect();
            assert!(!found.is_empty(), "nothing is found for {search}");
            assert!(
                found.len() < catalog.all_stock().len(),
                "everything is found for {search}"
            );
            for stock in catalog.all_stock() {
                let by_wood = sold_in(&catalog, stock)
                    .iter()
                    .any(|species| species.name.to_lowercase().contains(search));
                assert_eq!(
                    finds(stock, search),
                    by_wood || matches(stock, &[], search),
                    "{search}: {}",
                    stock.name
                );
            }
        }
    }

    /// The empty search field offers three things to look for. Each of
    /// them finds something.
    #[test]
    fn every_word_the_search_hint_offers_finds_something() {
        let catalog = Catalog::builtin().expect("the built-in catalogue loads");
        let offered: Vec<&str> = SEARCH_HINT
            .trim_end_matches('\u{2026}')
            .split(", ")
            .collect();
        assert_eq!(offered, ["2x4", "plywood", "oak"]);
        for word in offered {
            assert!(
                catalog.all_stock().iter().any(|stock| matches(
                    stock,
                    &sold_in(&catalog, stock),
                    word
                )),
                "the hint offers {word}, which finds nothing"
            );
        }
    }

    /// The woods that were searched for are named, each once and in the
    /// order they were given, in a sentence as people write a short list.
    #[test]
    fn the_woods_that_were_searched_for_are_named_in_a_sentence() {
        let catalog = Catalog::builtin().expect("the built-in catalogue loads");
        let all: Vec<&Species> = catalog.all_species().iter().collect();
        let oaks = woods_searched_for(&all, "oak 4/4");
        assert!(oaks.contains(&"Red oak") && oaks.contains(&"White oak"));
        assert!(
            oaks.iter().all(|name| name.to_lowercase().contains("oak")),
            "{oaks:?}"
        );
        assert_eq!(woods_searched_for(&all, ""), Vec::<&str>::new());
        assert_eq!(woods_searched_for(&all, "2x4"), Vec::<&str>::new());

        assert_eq!(woods_note(&[]), None);
        assert_eq!(
            woods_note(&["Red oak"]).as_deref(),
            Some("Includes stock sold in Red oak.")
        );
        assert_eq!(
            woods_note(&["Red oak", "White oak"]).as_deref(),
            Some("Includes stock sold in Red oak or White oak.")
        );
        assert_eq!(
            woods_note(&["Red oak", "White oak", "Walnut"]).as_deref(),
            Some("Includes stock sold in Red oak, White oak or Walnut.")
        );
    }
}
