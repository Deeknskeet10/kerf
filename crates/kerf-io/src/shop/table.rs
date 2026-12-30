// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The lists as tables of words, for a page or a terminal: the same cells
//! in the PDF and on the command line, so that both say what [`words`]
//! says.
//!
//! A table has its columns, then its rows grouped by species, each group
//! headed by the species and ended by its total, then the notes that
//! belong at its foot. The layout is a list of sections, one for each
//! species and stock, holding its boards to be drawn and lines of words.
//!
//! [`plain_text`] and [`layout_text`] set them out in columns of plain
//! text, for `kerf-cli`. The PDF sets out the same tables on paper.

use kerf_core::{Dimension, Document, Length};

use super::words;
use super::{Accessories, Board, Buy, CutList, Plan, ShoppingLine, ShoppingList, Size, Source};

/// Which side of its column a cell keeps to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    /// Words.
    Left,
    /// Counts and sizes.
    Right,
}

/// One column of a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    /// Its heading.
    pub heading: &'static str,
    /// Which side its cells keep to.
    pub align: Align,
    /// Whether a long cell may be broken onto more lines between its
    /// words. A size is never broken: `35 1/4"` on two lines misleads.
    pub wraps: bool,
}

/// The rows of one species.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// The species' name.
    pub heading: String,
    /// The rows, each one cell for each column.
    pub rows: Vec<Vec<String>>,
    /// The species' total.
    pub total: String,
}

/// A list as a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// Which list it is: [`words::CUT_LIST`] or [`words::SHOPPING_LIST`].
    pub title: &'static str,
    /// The columns.
    pub columns: Vec<Column>,
    /// The rows by species, in the list's order.
    pub groups: Vec<Group>,
    /// The total of the whole list, where it has one.
    pub total: Option<String>,
    /// What to say at the foot of the list.
    pub notes: Vec<String>,
    /// What the joints bring with them, after the list's total and before
    /// its notes: on the cut list what to make ([`words::ALSO_MAKE`]), on the shopping list the
    /// hardware ([`words::HARDWARE`]). `None` where they bring nothing.
    pub extra: Option<Extra>,
}

/// What the joints bring with them, as a small table of its own under a
/// list: not parts, so not grouped by species
/// (`docs/adr/0020-what-a-joint-brings-with-it.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extra {
    /// Its heading: [`words::ALSO_MAKE`] or [`words::HARDWARE`].
    pub heading: &'static str,
    /// The columns: Quantity, What, Size and Sits in.
    pub columns: Vec<Column>,
    /// The rows, one for each label and size, each one cell for each
    /// column.
    pub rows: Vec<Vec<String>>,
    /// What to say under it.
    pub notes: Vec<String>,
}

/// One thing in a section of the layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// A board, to be drawn, and what [`words::board`] says of it.
    Board {
        /// The words.
        words: String,
        /// The board.
        board: Board,
    },
    /// A line of words: a sheet, a stock with no layout, hardwood, or the
    /// parts left out.
    Line(String),
}

/// The layout of one species cut from one stock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// The wood and the stock: [`words::wood`].
    pub heading: String,
    /// What it is cut into.
    pub items: Vec<Item>,
}

/// The cutting layout, set out for reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// One section for each species and stock, in the shopping list's
    /// order.
    pub sections: Vec<Section>,
    /// What the layout leaves between two parts on a board: the blade's
    /// width where it is allowed for, and nothing where it is not.
    pub cut: Length,
    /// What to say at its foot.
    pub notes: Vec<String>,
}

const fn column(heading: &'static str, align: Align, wraps: bool) -> Column {
    Column {
        heading,
        align,
        wraps,
    }
}

/// Every text a table shows: its cells, headings, totals and notes.
fn table_texts(table: &Table) -> impl Iterator<Item = &str> {
    table
        .groups
        .iter()
        .flat_map(|group| {
            std::iter::once(&group.heading)
                .chain(group.rows.iter().flatten())
                .chain(std::iter::once(&group.total))
        })
        .chain(&table.total)
        .chain(&table.notes)
        .chain(
            table
                .extra
                .iter()
                .flat_map(|extra| extra.rows.iter().flatten().chain(&extra.notes)),
        )
        .map(String::as_str)
}

/// Every text a layout shows: its headings, its lines and its notes.
fn layout_texts(layout: &Layout) -> impl Iterator<Item = &str> {
    layout
        .sections
        .iter()
        .flat_map(|section| {
            std::iter::once(section.heading.as_str()).chain(section.items.iter().map(|item| {
                match item {
                    Item::Board { words, .. } | Item::Line(words) => words.as_str(),
                }
            }))
        })
        .chain(layout.notes.iter().map(String::as_str))
}

/// Whether any of `texts` holds a `~`.
fn holds_a_mark<'a>(mut texts: impl Iterator<Item = &'a str>) -> bool {
    texts.any(|text| text.contains('~'))
}

/// Whether the name of a species, a stock, a layer or a part holds a `~`.
/// A name is the user's own text, and may hold one that is no size's.
fn names_hold_a_mark(document: &Document) -> bool {
    let held = document.contents();
    let marked = |name: &String| name.contains('~');
    held.species.iter().map(|one| &one.name).any(marked)
        || held.stock.iter().map(|one| &one.name).any(marked)
        || held.layers.iter().map(|one| &one.name).any(marked)
        || held.parts.iter().map(|one| &one.name).any(marked)
}

/// `document` with each `~` in a name made a `-`, or `None` where the
/// document so changed is refused, which no rule of names does today.
///
/// The names change nothing else in a list: the same document with other
/// names gives the same sizes. So a list built from this document holds a
/// `~` only where a size has one.
fn plain_names(document: &Document) -> Option<Document> {
    let mut contents = document.contents().clone();
    let plain = |name: &mut String| *name = name.replace('~', "-");
    contents
        .species
        .iter_mut()
        .for_each(|one| plain(&mut one.name));
    contents
        .stock
        .iter_mut()
        .for_each(|one| plain(&mut one.name));
    contents
        .layers
        .iter_mut()
        .for_each(|one| plain(&mut one.name));
    contents
        .parts
        .iter_mut()
        .for_each(|one| plain(&mut one.name));
    Document::new(contents).ok()
}

/// Whether a list shows a size with `~`, the mark of one the units could
/// not show exactly. `marked` is whether the list built from `document`
/// holds a `~` anywhere, and `rebuilt` builds it again from another
/// document and says the same of it.
///
/// A list with no `~` at all shows no such size. One with a `~` shows one
/// unless every `~` is in a name, so where a name holds one the list is
/// built again with plain names ([`plain_names`]). Where that cannot be
/// done, the list is said to show one: a sentence too many is better than
/// a mark left unexplained.
fn shows_a_rounded_size(
    document: &Document,
    marked: bool,
    rebuilt: impl Fn(&Document) -> bool,
) -> bool {
    if !marked {
        return false;
    }
    if !names_hold_a_mark(document) {
        return true;
    }
    plain_names(document).is_none_or(|plain| rebuilt(&plain))
}

/// The cut list as a table: Stock, Quantity, Names, Thickness, Width,
/// Length to cut, Between shoulders, Layers and Notes, grouped by species
/// with the number of parts of each, and the number in all. At its foot,
/// where it holds hardwood, that its sizes are finished sizes, and where it
/// shows a size with `~`, what the mark means ([`words::rounded_sizes`]).
#[must_use]
pub fn cut_list(document: &Document, list: &CutList) -> Table {
    let mut table = cut_list_alone(document, list);
    let marked = holds_a_mark(table_texts(&table));
    if shows_a_rounded_size(document, marked, |plain| {
        // A line holds its parts' names as the document gave them.
        let mut plain_list = list.clone();
        for line in &mut plain_list.lines {
            for (name, _) in &mut line.names {
                *name = name.replace('~', "-");
            }
        }
        holds_a_mark(table_texts(&cut_list_alone(plain, &plain_list)))
    }) {
        table.notes.push(words::rounded_sizes(document.units()));
    }
    table
}

/// The cut list as [`cut_list`] sets it out, without the sentence on `~`.
fn cut_list_alone(document: &Document, list: &CutList) -> Table {
    let units = document.units();
    let columns = vec![
        column("Stock", Align::Left, true),
        column("Quantity", Align::Right, false),
        column("Names", Align::Left, true),
        column("Thickness", Align::Right, false),
        column("Width", Align::Right, false),
        column("Length to cut", Align::Right, false),
        column("Between shoulders", Align::Right, false),
        column("Layers", Align::Left, true),
        column("Notes", Align::Left, true),
    ];
    // Each group with the key of its species: two species may share a name,
    // so a group is one species by its key, never by the name it shows.
    let mut groups: Vec<(&kerf_core::SpeciesId, Group)> = Vec::new();
    for line in &list.lines {
        let [thickness, width, long] = words::size(units, line.to_cut);
        let row = vec![
            words::stock(document, &line.stock),
            line.quantity().to_string(),
            words::names(line),
            thickness,
            width,
            if line.unsure {
                words::unsure_length(&long)
            } else {
                long
            },
            words::between_shoulders(units, line).unwrap_or_default(),
            words::layers(document, line),
            words::join_notes(&words::notes(units, line)),
        ];
        match groups.last_mut() {
            Some((species, group)) if **species == line.species => group.rows.push(row),
            _ => groups.push((
                &line.species,
                Group {
                    heading: words::species(document, &line.species),
                    rows: vec![row],
                    total: String::new(),
                },
            )),
        }
    }
    // Each total looked up by its species' key.
    let totals = list.species_totals();
    let groups: Vec<Group> = groups
        .into_iter()
        .map(|(species, mut group)| {
            let count = totals
                .iter()
                .find(|(each, _)| each == species)
                .map_or(0, |(_, count)| *count);
            group.total = words::species_parts(document, species, count);
            group
        })
        .collect();
    Table {
        title: words::CUT_LIST,
        columns,
        groups,
        total: Some(words::all_parts(list.quantity())),
        // Hardwood is milled from rough boards, so its sizes are finished.
        notes: list
            .lines
            .iter()
            .any(|line| {
                document
                    .stock(&line.stock)
                    .is_some_and(|stock| stock.category == kerf_core::Category::Hardwood)
            })
            .then(|| words::FINISHED_SIZES.to_owned())
            .into_iter()
            .chain(sheets_vary(document, list).map(str::to_owned))
            .chain((!list.misfits.is_empty()).then(|| words::BRINGS_NOTHING_MADE.to_owned()))
            .collect(),
        extra: extra(document, words::ALSO_MAKE, &list.also_make),
    }
}

/// What the cut list says of its sheets' thickness, or `None` where it
/// holds no part cut from sheet stock: [`words::SHEETS_AT_THE_LEAST`]
/// where a sheet part is listed at the least of its stock's range, which
/// is where a part that takes its sheet as it comes is drawn, and
/// [`words::SHEETS_VARY`] otherwise.
fn sheets_vary(document: &Document, list: &CutList) -> Option<&'static str> {
    let mut sheets = list.lines.iter().filter_map(|line| {
        document
            .stock(&line.stock)
            .filter(|stock| stock.category == kerf_core::Category::Sheet)
            .map(|stock| (line, stock))
    });
    let first = sheets.next()?;
    let at_the_least = std::iter::once(first).chain(sheets).any(|(line, stock)| {
        matches!(stock.thickness, Dimension::Range { least, .. } if line.stored.thickness == least)
    });
    Some(if at_the_least {
        words::SHEETS_AT_THE_LEAST
    } else {
        words::SHEETS_VARY
    })
}

/// What the joints bring with them as a table under a list, headed
/// `heading`: Quantity, What, Size and Sits in, one row for each label and
/// size. Under the cut list's it says to make them from offcuts; under
/// either, where a row is to trim, that its size is a blank and what to do
/// with it ([`words::TO_TRIM`]), and where it gives a flat size, which
/// size is which. `None`
/// where there are none.
fn extra(document: &Document, heading: &'static str, counted: &[Accessories]) -> Option<Extra> {
    if counted.is_empty() {
        return None;
    }
    let units = document.units();
    let rows = counted
        .iter()
        .map(|each| {
            vec![
                each.count.to_string(),
                words::listed(each),
                words::accessory_size(units, each.size),
                words::sits_in(document, each),
            ]
        })
        .collect();
    let mut notes = Vec::new();
    if counted.iter().any(|each| each.source == Source::Made) {
        notes.push(words::FROM_OFFCUTS.to_owned());
    }
    if counted.iter().any(|each| each.trimmed) {
        notes.push(words::TO_TRIM.to_owned());
    }
    if counted
        .iter()
        .any(|each| matches!(each.size, Size::Flat { .. }))
    {
        notes.push(words::FLAT_SIZE.to_owned());
    }
    Some(Extra {
        heading,
        columns: vec![
            column("Quantity", Align::Right, false),
            column("What", Align::Left, true),
            column("Size", Align::Left, false),
            column("Sits in", Align::Left, true),
        ],
        rows,
        notes,
    })
}

/// What to say of a shopping line besides what to buy, in one cell, and
/// apart from it the parts not sure of their size, which start a sentence
/// and so take a row of their own.
fn shopping_notes(document: &Document, line: &ShoppingLine) -> (String, Option<String>) {
    let unsure = words::unsure_parts(document, &line.unsure);
    let notes: Vec<String> = words::shopping_notes(document, line)
        .into_iter()
        .filter(|note| Some(note) != unsure.as_ref())
        .collect();
    (words::join_notes(&notes), unsure)
}

/// The shopping list as a table: Stock, Buy and Notes, grouped by species
/// with each species' totals. At its foot, the saw the plan was laid out
/// for, how sheets were counted where any are bought, and what `~` means
/// where it shows a size with one.
#[must_use]
pub fn shopping_list(document: &Document, plan: &Plan, list: &ShoppingList) -> Table {
    let mut table = shopping_list_alone(document, plan, list);
    let marked = holds_a_mark(table_texts(&table));
    if shows_a_rounded_size(document, marked, |plain| {
        holds_a_mark(table_texts(&shopping_list_alone(plain, plan, list)))
    }) {
        table.notes.push(words::rounded_sizes(document.units()));
    }
    table
}

/// The shopping list as [`shopping_list`] sets it out, without the
/// sentence on `~`.
fn shopping_list_alone(document: &Document, plan: &Plan, list: &ShoppingList) -> Table {
    let columns = vec![
        column("Stock", Align::Left, true),
        column("Buy", Align::Left, true),
        column("Notes", Align::Left, true),
    ];
    // By the species' key, as in the cut list.
    let mut groups: Vec<(&kerf_core::SpeciesId, Group)> = Vec::new();
    for line in &list.lines {
        let (notes, unsure) = shopping_notes(document, line);
        let mut rows = vec![vec![
            words::stock(document, &line.stock),
            words::buy(document, line),
            notes,
        ]];
        rows.extend(unsure.map(|said| vec![String::new(), String::new(), said]));
        match groups.last_mut() {
            Some((species, group)) if **species == line.species => group.rows.extend(rows),
            _ => groups.push((
                &line.species,
                Group {
                    heading: words::species(document, &line.species),
                    rows,
                    total: words::species_buys(document, &line.species, list).unwrap_or_default(),
                },
            )),
        }
    }
    let groups: Vec<Group> = groups.into_iter().map(|(_, group)| group).collect();
    let mut notes = vec![words::laid_out_for(document.units(), plan.saw)];
    if list
        .lines
        .iter()
        .any(|line| matches!(line.buy, Buy::Sheets { .. }))
    {
        notes.push(words::SHEETS_COUNTED.to_owned());
    }
    if !list.misfits.is_empty() {
        notes.push(words::BRINGS_NOTHING_BOUGHT.to_owned());
    }
    Table {
        title: words::SHOPPING_LIST,
        columns,
        groups,
        total: None,
        notes,
        extra: extra(document, words::HARDWARE, &list.hardware),
    }
}

/// The cutting layout: for each line of the shopping list, its boards to
/// draw, its sheets as their strips, or what to buy of a stock with no
/// layout or of hardwood with its note; under a board or a sheet, where
/// it is tight or used to its full size; and the parts left out. At its
/// foot, the saw, the ends of a board, how sheets were counted, the parts
/// not sure of their size, and what `~` means where it shows a size with
/// one.
#[must_use]
pub fn layout(document: &Document, plan: &Plan, list: &ShoppingList) -> Layout {
    let mut laid = layout_alone(document, plan, list);
    let marked = holds_a_mark(layout_texts(&laid));
    if shows_a_rounded_size(document, marked, |plain| {
        holds_a_mark(layout_texts(&layout_alone(plain, plan, list)))
    }) {
        laid.notes.push(words::rounded_sizes(document.units()));
    }
    laid
}

/// The cutting layout as [`layout`] sets it out, without the sentence on
/// `~`.
fn layout_alone(document: &Document, plan: &Plan, list: &ShoppingList) -> Layout {
    let mut sections = Vec::new();
    for line in &list.lines {
        let mut items = Vec::new();
        let same = |species: &kerf_core::SpeciesId, stock: &kerf_core::StockId| {
            *species == line.species && *stock == line.stock
        };
        match &line.buy {
            Buy::Boards(_) => {
                if let Some(boards) = plan
                    .boards
                    .iter()
                    .find(|each| same(&each.species, &each.stock))
                {
                    for (index, board) in boards.boards.iter().enumerate() {
                        items.push(Item::Board {
                            words: words::board(document, index + 1, board),
                            board: board.clone(),
                        });
                        items.extend(
                            words::tight_board(document.units(), board, plan.saw).map(Item::Line),
                        );
                    }
                }
            }
            Buy::Sheets { .. } => {
                if let Some(sheets) = plan
                    .sheets
                    .iter()
                    .find(|each| same(&each.species, &each.stock))
                {
                    for (index, sheet) in sheets.sheets.iter().enumerate() {
                        items.push(Item::Line(words::sheet(document, index + 1, sheet)));
                        let marks = sheets.marks(sheet, plan.saw);
                        items.extend(
                            words::sheet_marks(document.units(), &marks, plan.saw)
                                .into_iter()
                                .map(Item::Line),
                        );
                    }
                }
            }
            Buy::InAll { longest, .. } => {
                items.push(Item::Line(words::buy(document, line)));
                items.push(Item::Line(words::longest_part(
                    document,
                    &line.stock,
                    *longest,
                )));
            }
            Buy::Hardwood { .. } => {
                items.push(Item::Line(words::buy(document, line)));
                items.extend(words::counted_on(document, line).map(Item::Line));
            }
        }
        items.extend(words::left_out(document, line).map(Item::Line));
        sections.push(Section {
            heading: words::wood(document, &line.species, &line.stock),
            items,
        });
    }
    let units = document.units();
    let mut notes = vec![words::laid_out_for(units, plan.saw)];
    if !plan.boards.is_empty() {
        notes.push(words::BOARD_ENDS.to_owned());
    }
    if !plan.sheets.is_empty() {
        notes.push(words::SHEETS_COUNTED.to_owned());
    }
    notes.extend(words::unsure(document, plan));
    let cut = if plan.saw.allow_kerf {
        plan.saw.kerf
    } else {
        Length::ZERO
    };
    Layout {
        sections,
        cut,
        notes,
    }
}

/// How many characters a cell takes in a terminal, taking each character
/// as one.
fn width(text: &str) -> usize {
    text.chars().count()
}

/// A function that sets out one row of cells under `columns` in plain
/// text, indented by two spaces, each column as wide as its heading and
/// the widest of its cells in `rows`, and with no spaces at its end.
fn aligned<'a>(
    columns: &'a [Column],
    rows: impl Iterator<Item = &'a Vec<String>>,
) -> impl Fn(&[&str]) -> String + 'a {
    let mut widths: Vec<usize> = columns.iter().map(|column| width(column.heading)).collect();
    for row in rows {
        for (each, cell) in widths.iter_mut().zip(row) {
            *each = (*each).max(width(cell));
        }
    }
    move |cells: &[&str]| {
        let mut text = String::from("  ");
        for ((cell, column), wide) in cells.iter().zip(columns).zip(&widths) {
            let pad = " ".repeat(wide.saturating_sub(width(cell)));
            match column.align {
                Align::Left => {
                    text.push_str(cell);
                    text.push_str(&pad);
                }
                Align::Right => {
                    text.push_str(&pad);
                    text.push_str(cell);
                }
            }
            text.push_str("  ");
        }
        text.trim_end().to_owned()
    }
}

/// `table` as plain text in aligned columns: its title, the headings, and
/// each species with its rows and its total, the rows indented under it;
/// then the total; then what the joints bring with them under its own
/// heading, in columns of its own, with its notes indented under it; and
/// last the notes. Every line ends with its last character, never with
/// spaces.
#[must_use]
pub fn plain_text(table: &Table) -> String {
    let line = aligned(
        &table.columns,
        table.groups.iter().flat_map(|group| &group.rows),
    );
    let mut lines = vec![table.title.to_owned(), String::new()];
    let headings: Vec<&str> = table.columns.iter().map(|column| column.heading).collect();
    lines.push(line(&headings));
    for group in &table.groups {
        lines.push(String::new());
        lines.push(group.heading.clone());
        for row in &group.rows {
            let cells: Vec<&str> = row.iter().map(String::as_str).collect();
            lines.push(line(&cells));
        }
        lines.push(format!("  {}", group.total));
    }
    if let Some(total) = &table.total {
        lines.push(String::new());
        lines.push(total.clone());
    }
    if let Some(extra) = &table.extra {
        let line = aligned(&extra.columns, extra.rows.iter());
        lines.push(String::new());
        lines.push(extra.heading.to_owned());
        lines.push(String::new());
        let headings: Vec<&str> = extra.columns.iter().map(|column| column.heading).collect();
        lines.push(line(&headings));
        for row in &extra.rows {
            let cells: Vec<&str> = row.iter().map(String::as_str).collect();
            lines.push(line(&cells));
        }
        lines.extend(extra.notes.iter().map(|note| format!("  {note}")));
    }
    if !table.notes.is_empty() {
        lines.push(String::new());
        lines.extend(table.notes.iter().cloned());
    }
    lines.join("\n")
}

/// `layout` as plain text: its title, then each section's heading with
/// its items indented under it, then the notes.
#[must_use]
pub fn layout_text(layout: &Layout) -> String {
    let mut lines = vec![words::CUTTING_LAYOUT.to_owned()];
    for section in &layout.sections {
        lines.push(String::new());
        lines.push(section.heading.clone());
        for item in &section.items {
            let said = match item {
                Item::Board { words, .. } => words,
                Item::Line(words) => words,
            };
            lines.push(format!("  {said}"));
        }
    }
    if !layout.notes.is_empty() {
        lines.push(String::new());
        lines.extend(layout.notes.iter().cloned());
    }
    lines.join("\n")
}
