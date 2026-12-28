// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The three lists as one PDF to print
//! (`docs/adr/0016-files-for-other-programs.md`, "PDF").
//!
//! The cut list, the shopping list and the cutting layout, each from a new
//! page, on Letter paper in the two inch settings and A4 in millimetres,
//! upright. Every page has the project's title, which list it is and
//! `page N of M`. The cells are [`crate::shop::table`]'s, so the page says
//! what the command line says.
//!
//! A table's heading row is drawn again at the top of every page it runs
//! onto, and a row is never split between pages unless it is taller than
//! a whole page, which only a name or a note thousands of characters long
//! can make. Long cells are broken between words inside their column; a
//! size never is.
//!
//! The layout draws each board as a bar, every bar in the file to one
//! scale along its length: each part marked off and named with its length
//! inside it; where it is too short for that, its length alone inside it
//! (the line above the bar names the parts in order); where it is too
//! short even for that, its name and length under the bar; what
//! is left over shaded and labelled; the board's length beside it.
//!
//! The pages are first set out as a list of things to draw, and only then
//! drawn with `krilla`, because the count of pages is known only at the
//! end. The text is set character by character in the window's fonts
//! ([`fonts`]). The file has no time, no author and no random identifier:
//! `krilla` makes its identifier from the bytes of the file itself.

use kerf_core::{Document, Length, Units};
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect};
use krilla::metadata::Metadata;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule, Stroke};
use krilla::surface::Surface;

use self::fonts::Fonts;
use super::ExportError;
use crate::shop::table::{self, Align, Item, Layout, Table};
use crate::shop::{Board, CutList, Plan, ShoppingList, words};

mod fonts;

/// A distance on the printed page.
pub(super) type Pt = f32; // not a length: a distance on the printed page, in points of 1/72 in

/// A sheet of paper, upright.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Paper {
    width: Pt,
    height: Pt,
}

/// US Letter, 8 1/2 by 11 inches.
const LETTER: Paper = Paper {
    width: 612.0,
    height: 792.0,
};

/// A4, 210 by 297 mm: 210 / 25.4 x 72 = 595.2756 and 297 / 25.4 x 72 =
/// 841.8898 points.
const A4: Paper = Paper {
    width: 595.2756,
    height: 841.8898,
};

/// The paper a project's lists are printed on: Letter in inches, A4 in
/// millimetres.
const fn paper(units: Units) -> Paper {
    match units {
        Units::FractionalInches | Units::DecimalInches => LETTER,
        Units::Millimetres => A4,
    }
}

/// The margin on every side: 3/4 in.
const MARGIN: Pt = 54.0;
/// The size of the text of a table, a layout and the notes.
const TEXT: Pt = 8.0;
/// The size of a species' heading and of the page's own heading.
const HEADING: Pt = 10.0;
/// The size of a label on a bar.
const LABEL: Pt = 7.0;
/// The height of one line of text.
const LEADING: Pt = 10.0;
/// The room above and below the text in a cell.
const PAD: Pt = 2.5;
/// The room between two columns.
const GAP: Pt = 6.0;
/// The height of a board's bar.
const BAR: Pt = 18.0;

/// What a shape is filled with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shade {
    /// The heading row of a table.
    Heading,
    /// A part on a board.
    Part,
    /// What is left over.
    Waste,
}

impl Shade {
    fn colour(self) -> rgb::Color {
        match self {
            Self::Heading => rgb::Color::new(228, 228, 228),
            Self::Part => rgb::Color::new(244, 232, 208),
            Self::Waste => rgb::Color::new(176, 176, 176),
        }
    }
}

/// One thing to draw. `y` is down the page from its top edge.
#[derive(Debug, Clone, PartialEq)]
enum Op {
    /// Text with its baseline at `y`.
    Text {
        x: Pt,
        y: Pt,
        size: Pt,
        text: String,
    },
    /// A box, filled, outlined, or both.
    Box {
        x: Pt,
        y: Pt,
        width: Pt,
        height: Pt,
        fill: Option<Shade>,
        outline: bool,
    },
    /// A thin line across, from `x` for `width`.
    Rule { x: Pt, y: Pt, width: Pt },
}

/// One page as it is set out: which list it holds, and what to draw on
/// it besides its heading and its number.
#[derive(Debug, Clone, PartialEq)]
struct Page {
    list: &'static str,
    ops: Vec<Op>,
}

/// Sets out pages one after another.
struct Pager<'a> {
    fonts: &'a Fonts,
    paper: Paper,
    pages: Vec<Page>,
    /// How far down the current page the next thing goes.
    y: Pt,
}

impl Pager<'_> {
    /// Where the body of a page starts, below its heading.
    const fn top() -> Pt {
        MARGIN + 26.0
    }

    /// Where the body of a page ends, above its number.
    fn bottom(&self) -> Pt {
        self.paper.height - MARGIN - 14.0
    }

    /// How wide the body is.
    fn wide(&self) -> Pt {
        self.paper.width - 2.0 * MARGIN
    }

    /// The height of the body of an empty page.
    fn whole(&self) -> Pt {
        self.bottom() - Self::top()
    }

    /// How much of the current page is left.
    fn room(&self) -> Pt {
        self.bottom() - self.y
    }

    /// Starts a page of `list`.
    fn start(&mut self, list: &'static str) {
        self.pages.push(Page {
            list,
            ops: Vec::new(),
        });
        self.y = Self::top();
    }

    /// Starts another page of the list the current page holds.
    fn next(&mut self) {
        let list = self.pages.last().map_or(words::CUT_LIST, |page| page.list);
        self.start(list);
    }

    fn draw(&mut self, op: Op) {
        if let Some(page) = self.pages.last_mut() {
            page.ops.push(op);
        }
    }

    /// Text of `size` at `x`, with the top of its line at `top`.
    fn text(&mut self, x: Pt, top: Pt, size: Pt, text: &str) {
        if !text.is_empty() {
            self.draw(Op::Text {
                x,
                y: top + LEADING * 0.5 + size * 0.36,
                size,
                text: text.to_owned(),
            });
        }
    }

    /// `text` broken into lines no wider than `width` at `size`.
    fn wrap(&self, text: &str, width: Pt, size: Pt) -> Vec<String> {
        wrap(self.fonts, text, width, size)
    }

    /// Lines of text across the page from `indent`, kept together on one
    /// page where they fit on one.
    fn paragraph(&mut self, text: &str, size: Pt, indent: Pt) {
        let lines = self.wrap(text, self.wide() - indent, size);
        let height = LEADING * lines.len() as Pt;
        if height > self.room() && height <= self.whole() {
            self.next();
        }
        for line in lines {
            if LEADING > self.room() {
                self.next();
            }
            let y = self.y;
            self.text(MARGIN + indent, y, size, &line);
            self.y += LEADING;
        }
    }
}

/// The words `text` may be broken between: at its spaces, except that a
/// length is never broken from its unit nor a whole number of inches from
/// its fraction. A word `mm` stays with the number before it (`22.225 mm`),
/// and a fraction such as `7/16"` with a whole number before it (`2 7/16"`),
/// either marked `~` as rounded and either after an opening bracket.
fn words(text: &str) -> Vec<&str> {
    let number = |word: &str| {
        let bare = word.trim_start_matches('(').trim_start_matches('~');
        !bare.is_empty() && bare.chars().all(|c| c.is_ascii_digit() || c == '.')
    };
    let fraction = |word: &str| {
        word.trim_end_matches('"')
            .split_once('/')
            .is_some_and(|(top, bottom)| {
                !top.is_empty()
                    && !bottom.is_empty()
                    && top
                        .chars()
                        .chain(bottom.chars())
                        .all(|c| c.is_ascii_digit())
            })
    };
    // Each found word as where it starts and ends in `text`, and where its
    // own last space-free piece starts.
    let mut found: Vec<(usize, usize, usize)> = Vec::new();
    let mut start = 0;
    let ends = text.match_indices(' ').map(|(at, _)| at);
    for end in ends.chain(std::iter::once(text.len())) {
        let word = &text[start..end];
        match found.last_mut() {
            Some((_, until, last))
                if number(&text[*last..*until]) && (word == "mm" || fraction(word)) =>
            {
                *until = end;
                *last = start;
            }
            _ => found.push((start, end, start)),
        }
        start = end + 1;
    }
    found
        .into_iter()
        .map(|(from, until, _)| &text[from..until])
        .collect()
}

/// `text` broken into lines no wider than `width` at `size`: between
/// [`words`] where it can be, and a word wider than the line between its
/// characters. Every character is on a line, and there is always one.
fn wrap(fonts: &Fonts, text: &str, width: Pt, size: Pt) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in words(text) {
        let joined = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if fonts.width(&joined, size) <= width {
            line = joined;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        if fonts.width(word, size) <= width {
            line = word.to_owned();
            continue;
        }
        // A word wider than the line, cut between characters, at least
        // one on each line.
        for character in word.chars() {
            let longer = format!("{line}{character}");
            if line.is_empty() || fonts.width(&longer, size) <= width {
                line = longer;
            } else {
                lines.push(std::mem::replace(&mut line, character.to_string()));
            }
        }
    }
    lines.push(line);
    lines
}

/// How wide each column of `table` is drawn, given `wide` for all of
/// them and the gaps between.
///
/// A column is at least as wide as its widest word (for a size, its widest
/// cell), and grows towards its widest cell with what room is left, each
/// column in proportion to how much it wants. Where even the narrowest
/// will not fit, only the columns that wrap give way: a column of sizes or
/// numbers keeps its width, a column that wraps keeps room for its
/// heading's widest word and shares what is left, and a word too long for
/// it is cut between characters inside it. Only where the sizes and those
/// headings alone do not fit is every column narrowed in proportion.
fn widths(fonts: &Fonts, table: &Table, wide: Pt) -> Vec<Pt> {
    let room = (wide - GAP * table.columns.len().saturating_sub(1) as Pt).max(0.0);
    let cells = |index: usize| {
        table
            .groups
            .iter()
            .flat_map(|group| &group.rows)
            .filter_map(move |row| row.get(index))
    };
    let mut least = Vec::new();
    let mut floor = Vec::new();
    let mut unbroken = Vec::new();
    let mut most = Vec::new();
    for (index, column) in table.columns.iter().enumerate() {
        let widest_word = |text: &str| {
            words(text)
                .into_iter()
                .map(|word| fonts.width(word, TEXT))
                .fold(0.0, Pt::max)
        };
        let mut narrow = widest_word(column.heading);
        let mut full = fonts.width(column.heading, TEXT);
        let mut cells_full: Pt = 0.0;
        for cell in cells(index) {
            let whole = fonts.width(cell, TEXT);
            full = full.max(whole);
            cells_full = cells_full.max(whole);
            narrow = narrow.max(if column.wraps {
                widest_word(cell)
            } else {
                whole
            });
        }
        least.push(narrow + 2.0 * PAD);
        // The least a column may be given: a size's column all of its
        // least; a wrapping column its heading's widest word.
        floor.push(if column.wraps {
            widest_word(column.heading) + 2.0 * PAD
        } else {
            narrow + 2.0 * PAD
        });
        unbroken.push(cells_full.max(narrow) + 2.0 * PAD);
        most.push(full + 2.0 * PAD);
    }
    let needed: Pt = least.iter().sum();
    if needed >= room {
        let floors: Pt = floor.iter().sum();
        if floors >= room {
            let share = if floors > 0.0 { room / floors } else { 0.0 };
            return floor.iter().map(|each| each * share).collect();
        }
        // The wrapping columns share what the floors leave, each in
        // proportion to how much more than its floor it would take; a
        // column whose words are short, as a stock's name, has room for
        // them first, so that only a long word is broken.
        let short: Vec<Pt> = least.iter().map(|each| each.min(room / 4.0)).collect();
        let grown = grow(&floor, &short, room);
        return grow(&grown, &least, room);
    }
    // Then every cell on one line, its heading broken if need be; then,
    // with what room is left, the headings on one line too.
    // A column whose cells are short is given room for them first, so
    // that a long note does not break a stock's name.
    let short: Vec<Pt> = unbroken.iter().map(|each| each.min(room / 4.0)).collect();
    let grown = grow(&least, &short, room);
    let grown = grow(&grown, &unbroken, room);
    grow(&grown, &most, room)
}

/// `from` grown towards `to`, each in proportion to how much it wants,
/// until together they take `room`.
fn grow(from: &[Pt], to: &[Pt], room: Pt) -> Vec<Pt> {
    let have: Pt = from.iter().sum();
    let wants: Pt = from
        .iter()
        .zip(to)
        .map(|(low, high)| (high - low).max(0.0))
        .sum();
    let spare = (room - have).max(0.0);
    if wants <= spare {
        return from
            .iter()
            .zip(to)
            .map(|(low, high)| low.max(*high))
            .collect();
    }
    from.iter()
        .zip(to)
        .map(|(low, high)| low + (high - low).max(0.0) * spare / wants)
        .collect()
}

/// One row of a table, its cells broken into lines.
struct Row {
    cells: Vec<Vec<String>>,
}

impl Row {
    fn lines(&self) -> usize {
        self.cells.iter().map(Vec::len).max().unwrap_or(1).max(1)
    }

    fn height(&self) -> Pt {
        self.lines() as Pt * LEADING + 2.0 * PAD
    }
}

/// Sets out `table` from a new page: its rows, its total, what the joints
/// bring with them, and its notes.
fn set_table(pager: &mut Pager<'_>, table: &Table) {
    pager.start(table.title);
    set_rows(pager, table, true);
    if let Some(total) = &table.total {
        pager.y += 4.0;
        pager.paragraph(total, HEADING, 0.0);
    }
    if let Some(extra) = &table.extra {
        set_extra(pager, table.title, extra);
    }
    if !table.notes.is_empty() {
        pager.y += 8.0;
        for note in &table.notes {
            pager.paragraph(note, TEXT, 0.0);
        }
    }
}

/// Sets out what the joints bring with them under a list: its heading,
/// then its rows in columns of their own, then its notes. The heading is
/// kept on a page with the columns' headings and the first row.
fn set_extra(pager: &mut Pager<'_>, title: &'static str, extra: &table::Extra) {
    let rows = Table {
        title,
        columns: extra.columns.clone(),
        groups: vec![table::Group {
            heading: String::new(),
            rows: extra.rows.clone(),
            total: String::new(),
        }],
        total: None,
        notes: Vec::new(),
        extra: None,
    };
    pager.y += 8.0;
    if 4.0 * LEADING + 6.0 * PAD > pager.room() {
        pager.next();
    }
    pager.paragraph(extra.heading, HEADING, 0.0);
    pager.y += PAD;
    set_rows(pager, &rows, false);
    for note in &extra.notes {
        pager.paragraph(note, TEXT, 0.0);
    }
}

/// Sets out the heading row and the rows of `table` from where the page
/// has got to: `grouped`, each group under its heading and over its
/// total; otherwise the rows alone.
fn set_rows(pager: &mut Pager<'_>, table: &Table, grouped: bool) {
    let wide = pager.wide();
    let widths = widths(pager.fonts, table, wide);
    let lefts: Vec<Pt> = widths
        .iter()
        .scan(MARGIN, |x, width| {
            let left = *x;
            *x += width + GAP;
            Some(left)
        })
        .collect();
    let broken = |cells: &[&str], pager: &Pager<'_>| Row {
        cells: cells
            .iter()
            .zip(&widths)
            .map(|(cell, width)| pager.wrap(cell, (width - 2.0 * PAD).max(1.0), TEXT))
            .collect(),
    };
    let headings: Vec<&str> = table.columns.iter().map(|column| column.heading).collect();
    let heading = broken(&headings, pager);

    // Draws the lines `from..to` of `row` at the current place.
    let draw = |pager: &mut Pager<'_>, row: &Row, from: usize, to: usize, shade: Option<Shade>| {
        let height = (to - from) as Pt * LEADING + 2.0 * PAD;
        let top = pager.y;
        if shade.is_some() {
            pager.draw(Op::Box {
                x: MARGIN,
                y: top,
                width: wide,
                height,
                fill: shade,
                outline: false,
            });
        }
        for (index, lines) in row.cells.iter().enumerate() {
            let column = &table.columns[index];
            for (place, line) in lines.iter().enumerate().take(to).skip(from) {
                let x = match column.align {
                    Align::Left => lefts[index] + PAD,
                    Align::Right => {
                        lefts[index] + widths[index] - PAD - pager.fonts.width(line, TEXT)
                    }
                };
                let line_top = top + PAD + (place - from) as Pt * LEADING;
                pager.text(x, line_top, TEXT, line);
            }
        }
        pager.y += height;
        pager.draw(Op::Rule {
            x: MARGIN,
            y: pager.y,
            width: wide,
        });
    };
    let heading_row = |pager: &mut Pager<'_>| {
        let lines = heading.lines();
        draw(pager, &heading, 0, lines, Some(Shade::Heading));
    };
    // A new page of the table, with its heading row again.
    let next_page = |pager: &mut Pager<'_>| {
        pager.next();
        heading_row(pager);
    };
    // Draws `row`, on the next page if it does not fit on this one, and
    // across pages only if it does not fit on any.
    let set_row = |pager: &mut Pager<'_>, row: &Row| {
        let room_on_a_page = pager.whole() - heading.height();
        if row.height() > pager.room() && row.height() <= room_on_a_page {
            next_page(pager);
        }
        let mut from = 0;
        let lines = row.lines();
        while from < lines {
            let fits = ((pager.room() - 2.0 * PAD) / LEADING).floor();
            let fits = if fits >= 1.0 { fits as usize } else { 0 };
            if fits == 0 {
                next_page(pager);
                continue;
            }
            let to = (from + fits).min(lines);
            draw(pager, row, from, to, None);
            from = to;
        }
    };

    heading_row(pager);
    for group in &table.groups {
        let rows: Vec<Row> = group
            .rows
            .iter()
            .map(|cells| {
                let cells: Vec<&str> = cells.iter().map(String::as_str).collect();
                broken(&cells, pager)
            })
            .collect();
        if !grouped {
            for row in &rows {
                set_row(pager, row);
            }
            pager.y += PAD;
            continue;
        }
        // The species' name is kept with its first row.
        let first = rows.first().map_or(0.0, Row::height);
        let wanted = LEADING + 2.0 * PAD + first.min(pager.whole() / 2.0);
        if wanted > pager.room() {
            next_page(pager);
        }
        let top = pager.y + PAD;
        pager.text(MARGIN, top, HEADING, &group.heading);
        pager.y += LEADING + 2.0 * PAD;
        for row in &rows {
            set_row(pager, row);
        }
        let total = pager.wrap(&group.total, wide - 2.0 * PAD, TEXT);
        if LEADING * total.len() as Pt + 2.0 * PAD > pager.room() {
            next_page(pager);
        }
        pager.y += PAD;
        for line in total {
            let top = pager.y;
            pager.text(MARGIN + PAD, top, TEXT, &line);
            pager.y += LEADING;
        }
        pager.y += PAD + 4.0;
    }
}

/// `length` along a bar `span` points long for the longest board, worked
/// in whole thousandths of a point so that no length becomes a float.
fn along(length: Length, longest: Length, span: Pt) -> Pt {
    let longest = i128::from(longest.nm()).max(1);
    let length = i128::from(length.nm()).clamp(0, longest);
    let span_thousandths = i128::from((span.max(0.0) * 1000.0) as i64);
    let thousandths = i64::try_from(length * span_thousandths / longest).unwrap_or(0);
    thousandths as Pt / 1000.0
}

/// Sets out the layout from a new page.
fn set_layout(pager: &mut Pager<'_>, document: &Document, layout: &Layout) {
    pager.start(words::CUTTING_LAYOUT);
    let units = document.units();
    let wide = pager.wide();
    let boards = || {
        layout
            .sections
            .iter()
            .flat_map(|section| &section.items)
            .filter_map(|item| match item {
                Item::Board { board, .. } => Some(board),
                Item::Line(_) => None,
            })
    };
    let longest = boards()
        .map(|board| board.length)
        .max()
        .unwrap_or(Length::ZERO);
    let beside = boards()
        .map(|board| {
            pager
                .fonts
                .width(&words::board_length(units, board.length), TEXT)
        })
        .fold(0.0, Pt::max);
    let span = (wide - beside - GAP).max(wide / 2.0);

    for section in &layout.sections {
        let first = section.items.first().map_or(LEADING, |item| {
            item_height(pager, document, layout, item, longest, span)
        });
        if LEADING + 4.0 + first.min(pager.whole() / 2.0) > pager.room() {
            pager.next();
        }
        pager.y += 4.0;
        let top = pager.y;
        pager.text(MARGIN, top, HEADING, &section.heading);
        pager.y += LEADING + 2.0;
        for item in &section.items {
            let height = item_height(pager, document, layout, item, longest, span);
            if height > pager.room() && height <= pager.whole() {
                pager.next();
            }
            match item {
                Item::Line(said) => pager.paragraph(said, TEXT, PAD),
                Item::Board { words: said, board } => {
                    pager.paragraph(said, TEXT, PAD);
                    draw_board(pager, document, layout, board, longest, span);
                }
            }
            pager.y += 4.0;
        }
        pager.y += 4.0;
    }
    if !layout.notes.is_empty() {
        pager.y += 8.0;
        for note in &layout.notes {
            pager.paragraph(note, TEXT, 0.0);
        }
    }
}

/// A label on a bar: its text, where it starts, and whether it is inside
/// the bar or under it on its own line.
struct Label {
    text: String,
    x: Pt,
    under: Option<usize>,
}

/// The labels of a board's parts and of what is left over, and how many
/// lines under the bar they need.
fn labels(
    pager: &Pager<'_>,
    document: &Document,
    layout: &Layout,
    board: &Board,
    longest: Length,
    span: Pt,
) -> (Vec<Label>, usize) {
    let units = document.units();
    let fonts = pager.fonts;
    // Each mark: its words, shorter words to try inside it where those do
    // not fit (a part's length alone, as the window's view shows it; the
    // board's line above the bar names its parts in order), where it
    // starts, and how wide it is.
    let mut marks: Vec<(String, Option<String>, Pt, Pt)> = Vec::new();
    let mut start: i128 = 0;
    for (index, piece) in board.pieces.iter().enumerate() {
        if index > 0 {
            start += i128::from(layout.cut.nm());
        }
        let at = Length::from_nm(i64::try_from(start).unwrap_or(i64::MAX));
        marks.push((
            words::piece(document, piece),
            Some(words::length(units, piece.length)),
            MARGIN + along(at, longest, span),
            along(piece.length, longest, span),
        ));
        start += i128::from(piece.length.nm());
    }
    if board.left_over.is_positive() {
        let from = Length::from_nm(board.length.nm() - board.left_over.nm());
        marks.push((
            words::left_over(units, board),
            None,
            MARGIN + along(from, longest, span),
            along(board.left_over, longest, span),
        ));
    }
    let mut ends: Vec<Pt> = Vec::new();
    let mut found = Vec::new();
    for (text, short, x, width) in marks {
        let inside = std::iter::once(&text)
            .chain(short.as_ref())
            .map(|each| (each, fonts.width(each, LABEL)))
            .find(|(_, needs)| needs + 4.0 <= width);
        if let Some((fits, needs)) = inside {
            found.push(Label {
                text: fits.clone(),
                x: x + (width - needs) / 2.0,
                under: None,
            });
            continue;
        }
        let needs = fonts.width(&text, LABEL);
        // Under the bar, centred under the part, on the first line with
        // room there, and never past either side of the page.
        let x = (x + (width - needs) / 2.0)
            .min(MARGIN + pager.wide() - needs)
            .max(MARGIN);
        let line = match ends.iter().position(|end| *end + 4.0 <= x) {
            Some(line) => line,
            None => {
                ends.push(MARGIN - 4.0);
                ends.len() - 1
            }
        };
        ends[line] = x + needs;
        found.push(Label {
            text,
            x,
            under: Some(line),
        });
    }
    (found, ends.len())
}

/// How tall an item of the layout is set.
fn item_height(
    pager: &Pager<'_>,
    document: &Document,
    layout: &Layout,
    item: &Item,
    longest: Length,
    span: Pt,
) -> Pt {
    let wide = pager.wide() - PAD;
    match item {
        Item::Line(said) => LEADING * pager.wrap(said, wide, TEXT).len() as Pt + 4.0,
        Item::Board { words: said, board } => {
            let (_, under) = labels(pager, document, layout, board, longest, span);
            LEADING * pager.wrap(said, wide, TEXT).len() as Pt
                + 2.0
                + BAR
                + under as Pt * LEADING
                + 8.0
        }
    }
}

/// Draws `board` as a bar at the current place.
fn draw_board(
    pager: &mut Pager<'_>,
    document: &Document,
    layout: &Layout,
    board: &Board,
    longest: Length,
    span: Pt,
) {
    let units = document.units();
    pager.y += 2.0;
    let top = pager.y;
    let mut start: i128 = 0;
    for (index, piece) in board.pieces.iter().enumerate() {
        if index > 0 {
            start += i128::from(layout.cut.nm());
        }
        let at = Length::from_nm(i64::try_from(start).unwrap_or(i64::MAX));
        pager.draw(Op::Box {
            x: MARGIN + along(at, longest, span),
            y: top,
            width: along(piece.length, longest, span),
            height: BAR,
            fill: Some(Shade::Part),
            outline: true,
        });
        start += i128::from(piece.length.nm());
    }
    if board.left_over.is_positive() {
        let from = Length::from_nm(board.length.nm() - board.left_over.nm());
        pager.draw(Op::Box {
            x: MARGIN + along(from, longest, span),
            y: top,
            width: along(board.left_over, longest, span),
            height: BAR,
            fill: Some(Shade::Waste),
            outline: false,
        });
    }
    let end = MARGIN + along(board.length, longest, span);
    pager.draw(Op::Box {
        x: MARGIN,
        y: top,
        width: end - MARGIN,
        height: BAR,
        fill: None,
        outline: true,
    });
    pager.text(
        end + GAP,
        top + (BAR - LEADING) / 2.0,
        TEXT,
        &words::board_length(units, board.length),
    );
    let (labels, under) = labels(pager, document, layout, board, longest, span);
    for label in labels {
        let line_top = match label.under {
            None => top + (BAR - LEADING) / 2.0,
            Some(line) => top + BAR + line as Pt * LEADING,
        };
        pager.text(label.x, line_top, LABEL, &label.text);
    }
    pager.y = top + BAR + under as Pt * LEADING + 4.0;
}

/// Every page of the file, set out, without its heading and number.
fn pages(
    fonts: &Fonts,
    document: &Document,
    list: &CutList,
    plan: &Plan,
    shopping: &ShoppingList,
) -> (Paper, Vec<Page>) {
    let paper = paper(document.units());
    let mut pager = Pager {
        fonts,
        paper,
        pages: Vec::new(),
        y: Pager::top(),
    };
    set_table(&mut pager, &table::cut_list(document, list));
    set_table(&mut pager, &table::shopping_list(document, plan, shopping));
    set_layout(
        &mut pager,
        document,
        &table::layout(document, plan, shopping),
    );
    (paper, pager.pages)
}

/// The cut list, the shopping list and the cutting layout of `document`
/// as one PDF, headed with `title`.
///
/// # Errors
///
/// [`ExportError::Pdf`] if the PDF library refuses to write the file,
/// which nothing in a project should make it do.
pub fn lists_pdf(
    document: &Document,
    title: &str,
    list: &CutList,
    plan: &Plan,
    shopping: &ShoppingList,
) -> Result<Vec<u8>, ExportError> {
    let fonts = Fonts::new()?;
    let (paper, pages) = pages(&fonts, document, list, plan, shopping);
    let count = pages.len();
    let settings = || {
        PageSettings::from_wh(paper.width, paper.height)
            .ok_or_else(|| ExportError::Pdf("the paper has no size".to_owned()))
    };
    let mut pdf = krilla::Document::new();
    pdf.set_metadata(
        Metadata::new()
            .title(title.to_owned())
            .creator("Kerf".to_owned())
            .language("en".to_owned()),
    );
    for (index, page) in pages.iter().enumerate() {
        let mut drawn = pdf.start_page_with(settings()?);
        let mut surface = drawn.surface();
        let mut ops = heading(&fonts, paper, title, page.list, index + 1, count);
        ops.extend(page.ops.iter().cloned());
        for op in &ops {
            draw(&mut surface, &fonts, op);
        }
        surface.finish();
        drawn.finish();
    }
    pdf.finish()
        .map_err(|error| ExportError::Pdf(format!("{error:?}")))
}

/// The heading and the number of a page: the title on the left, the list
/// on the right, a rule under them, and `page N of M` at the foot.
fn heading(
    fonts: &Fonts,
    paper: Paper,
    title: &str,
    list: &str,
    number: usize,
    count: usize,
) -> Vec<Op> {
    let wide = paper.width - 2.0 * MARGIN;
    let list_width = fonts.width(list, HEADING);
    let room = wide - list_width - 2.0 * GAP;
    // A title too long for its room is cut short and says so.
    let mut shown = title.to_owned();
    if fonts.width(&shown, HEADING) > room {
        while !shown.is_empty() && fonts.width(&format!("{shown}…"), HEADING) > room {
            shown.pop();
        }
        shown.push('…');
    }
    let baseline = MARGIN + 10.0;
    let page = words::page(number, count);
    vec![
        Op::Text {
            x: MARGIN,
            y: baseline,
            size: HEADING,
            text: shown,
        },
        Op::Text {
            x: MARGIN + wide - list_width,
            y: baseline,
            size: HEADING,
            text: list.to_owned(),
        },
        Op::Rule {
            x: MARGIN,
            y: baseline + 6.0,
            width: wide,
        },
        Op::Text {
            x: (paper.width - fonts.width(&page, TEXT)) / 2.0,
            y: paper.height - MARGIN,
            size: TEXT,
            text: page,
        },
    ]
}

/// Draws one thing on a page.
fn draw(surface: &mut Surface<'_>, fonts: &Fonts, op: &Op) {
    let black = rgb::Color::new(0, 0, 0);
    let fill = |colour: rgb::Color| Fill {
        paint: colour.into(),
        opacity: NormalizedF32::ONE,
        rule: FillRule::NonZero,
    };
    let rectangle = |x: Pt, y: Pt, width: Pt, height: Pt| {
        let rect = Rect::from_xywh(x, y, width.max(0.01), height.max(0.01))?;
        let mut path = PathBuilder::new();
        path.push_rect(rect);
        path.finish()
    };
    match op {
        Op::Text { x, y, size, text } => {
            surface.set_stroke(None);
            surface.set_fill(Some(fill(black)));
            let mut x = *x;
            for run in fonts.runs(text) {
                let (font, drawn) = fonts.pdf(&run, *size);
                surface.draw_glyphs(
                    Point::from_xy(x, *y),
                    &run.glyphs,
                    font,
                    &text[run.text.clone()],
                    drawn,
                    false,
                );
                x += fonts.run_width(&run, *size);
            }
        }
        Op::Box {
            x,
            y,
            width,
            height,
            fill: shade,
            outline,
        } => {
            surface.set_fill(shade.map(|shade| fill(shade.colour())));
            surface.set_stroke(outline.then(|| Stroke {
                paint: black.into(),
                width: 0.6,
                ..Stroke::default()
            }));
            if let Some(path) = rectangle(*x, *y, *width, *height) {
                surface.draw_path(&path);
            }
        }
        Op::Rule { x, y, width } => {
            surface.set_fill(Some(fill(rgb::Color::new(160, 160, 160))));
            surface.set_stroke(None);
            if let Some(path) = rectangle(*x, *y - 0.2, *width, 0.4) {
                surface.draw_path(&path);
            }
        }
    }
}

#[cfg(test)]
mod tests;
