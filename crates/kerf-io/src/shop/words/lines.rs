// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What stays on one line where the lists' words wrap: one rule for the
//! PDF and the window, so that a measure is never broken in one and kept
//! whole in the other.
//!
//! A line may break at a space, except:
//!
//! - between a number and its unit: `19 mm`, `10 ft`, `2.5 cm`, `2 m`,
//!   `0.0042 m³`, `1.78 board feet`;
//! - between a whole number of inches and its fraction: `2 1/64"`;
//! - before the `x` of a size across: `3/8" x 3/8" x 2 1/64"` breaks only
//!   after an `x`, so that each line ends with its `x` and the reader
//!   knows the size goes on;
//! - anywhere in a sheet's size, after `sheet of` or `sheets of`:
//!   `2 sheets of 48" x 96"` may break before `48"` and nowhere after it.
//!   A sheet's two sides are one measure, the size it is sold at, and
//!   `48" x` at a line's end with `96"` on the next reads as two sizes.
//!
//! A number may have `~` before it, as the units mark a rounded length,
//! a minus, and an opening bracket; a unit may have a closing bracket or a
//! stop after it: `(10 ft)`, `19 mm,`. A word after a number that is not a
//! unit, as in `4 meetings` or `2 boards`, does not stick to it.

/// The units that are written as a word of their own after a number. The
/// inch is written `"`, straight after its number, and needs no rule.
const UNITS: [&str; 5] = ["ft", "mm", "cm", "m", "m³"];

/// The pieces of `text` a line may be broken between, in order. Each is a
/// slice of `text`, and joined again with one space they give it back.
/// There is always at least one, which is empty for empty text.
#[must_use]
pub fn unbroken(text: &str) -> Vec<&str> {
    // Each word as where it starts and ends in `text`.
    let mut spans = Vec::new();
    let mut start = 0;
    let ends = text.match_indices(' ').map(|(at, _)| at);
    for end in ends.chain(std::iter::once(text.len())) {
        spans.push((start, end));
        start = end + 1;
    }
    let word = |index: usize| spans.get(index).map(|&(from, until)| &text[from..until]);
    // Each piece as where it starts and ends, its last word and its first.
    let mut pieces: Vec<(usize, usize, usize, usize)> = Vec::new();
    let mut index = 0;
    while let Some(&(from, until)) = spans.get(index) {
        let this = &text[from..until];
        let last = pieces.last().and_then(|&(_, _, last, _)| word(last));
        let after_number = last.is_some_and(number);
        // The side after the `x` of a sheet's size stays with the side
        // before it: the piece ends with an `x` and starts after `sheet
        // of` or `sheets of`.
        let in_a_sheet = last == Some("x")
            && pieces.last().is_some_and(|&(_, _, _, first)| {
                first >= 2
                    && word(first - 1) == Some("of")
                    && word(first - 2).is_some_and(|before| matches!(before, "sheet" | "sheets"))
            });
        // `board feet` is one unit of two words.
        let board_feet = after_number
            && this == "board"
            && word(index + 1).is_some_and(|next| bare(next) == "feet");
        let joins = (after_number && (unit(this) || fraction(this)))
            || board_feet
            || (this == "x" && last.is_some_and(ends_a_measure))
            || in_a_sheet;
        let taken = if board_feet { index + 1 } else { index };
        let end = spans[taken].1;
        match pieces.last_mut() {
            Some(piece) if joins => {
                piece.1 = end;
                piece.2 = taken;
            }
            _ => pieces.push((from, end, taken, index)),
        }
        index = taken + 1;
    }
    pieces
        .into_iter()
        .map(|(from, until, _, _)| &text[from..until])
        .collect()
}

/// `text` with each space that may not break made one that cannot, U+00A0,
/// for a widget that breaks at every plain space. Only the spaces inside
/// an [`unbroken`] piece change.
#[must_use]
pub fn kept_whole(text: &str) -> String {
    unbroken(text)
        .into_iter()
        .map(|piece| piece.replace(' ', "\u{a0}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A word without the closing bracket or stop after it.
fn bare(word: &str) -> &str {
    word.trim_end_matches([')', ',', ';', ':', '.'])
}

/// Whether a word is a number: digits, with a point, a `~`, a minus or an
/// opening bracket allowed before it.
fn number(word: &str) -> bool {
    let figures = word.trim_start_matches(['(', '~', '-']);
    figures.chars().any(|c| c.is_ascii_digit())
        && figures.chars().all(|c| c.is_ascii_digit() || c == '.')
}

/// Whether a word is one of [`UNITS`], with a bracket or stop after it.
fn unit(word: &str) -> bool {
    UNITS.contains(&bare(word))
}

/// Whether a word is a fraction such as `1/64"` or `1/2`.
fn fraction(word: &str) -> bool {
    bare(word)
        .trim_end_matches('"')
        .split_once('/')
        .is_some_and(|(top, bottom)| {
            !top.is_empty()
                && !bottom.is_empty()
                && top
                    .chars()
                    .chain(bottom.chars())
                    .all(|c| c.is_ascii_digit())
        })
}

/// Whether a word can end a measure that an `x` follows: an inch length
/// (`3/8"`), a unit (`mm`), or a bare number (`4 x 8`).
fn ends_a_measure(word: &str) -> bool {
    bare(word).ends_with('"') || unit(word) || number(word) || bare(word) == "feet"
}

#[cfg(test)]
mod tests {
    use super::{kept_whole, unbroken};

    /// Each text with its pieces as a reader would break it by hand.
    #[test]
    fn what_stays_on_one_line() {
        let table: &[(&str, &[&str])] = &[
            // Every unit the units print: inches straight after the number,
            // millimetres as a word, and `~` where a length is rounded.
            ("35\"", &["35\""]),
            ("2.5\" long", &["2.5\"", "long"]),
            ("19 mm thick", &["19 mm", "thick"]),
            ("~1.588 mm", &["~1.588 mm"]),
            ("-3 mm", &["-3 mm"]),
            // A whole number and its fraction, rounded or not.
            ("35 1/4\"", &["35 1/4\""]),
            ("~2 7/16\" over", &["~2 7/16\"", "over"]),
            ("1/2\" more", &["1/2\"", "more"]),
            // Feet, as a board's length says them, in brackets.
            ("120\" (10 ft)", &["120\"", "(10 ft)"]),
            (
                "2 of 96\" (8 ft), 1 of",
                &["2", "of", "96\"", "(8 ft),", "1", "of"],
            ),
            // The metric units a length can be typed in.
            ("2.5 cm and 2 m.", &["2.5 cm", "and", "2 m."]),
            // Volumes.
            (
                "0.0042 m³ in the parts",
                &["0.0042 m³", "in", "the", "parts"],
            ),
            (
                "under 0.01 board feet in the parts",
                &["under", "0.01 board feet", "in", "the", "parts"],
            ),
            // A size across breaks only after an `x`.
            (
                "3/8\" x 3/8\" x 2 1/64\"",
                &["3/8\" x", "3/8\" x", "2 1/64\""],
            ),
            (
                "3.175 mm x 101.6 mm x ~22.225 mm",
                &["3.175 mm x", "101.6 mm x", "~22.225 mm"],
            ),
            // A sheet's size is one measure: it breaks before it and
            // nowhere inside it, in inches and in millimetres, with one
            // sheet or more. The same size not after `sheet of` is a size
            // across and breaks after its `x`.
            (
                "2 sheets of 48\" x 96\"",
                &["2", "sheets", "of", "48\" x 96\""],
            ),
            (
                "1 sheet of 1220 mm x 2440 mm",
                &["1", "sheet", "of", "1220 mm x 2440 mm"],
            ),
            (
                "3 sheets of 48 1/2\" x 96 1/2\", 1 more",
                &["3", "sheets", "of", "48 1/2\" x 96 1/2\",", "1", "more"],
            ),
            ("2 of 48\" x 96\"", &["2", "of", "48\" x", "96\""]),
            ("sheets of paper", &["sheets", "of", "paper"]),
            ("4 x 8", &["4 x", "8"]),
            // A word after a number that is not a unit breaks from it.
            ("4 meetings", &["4", "meetings"]),
            ("2 boards", &["2", "boards"]),
            ("3 mmm", &["3", "mmm"]),
            ("1 board", &["1", "board"]),
            ("Dowelled apron (1)", &["Dowelled", "apron", "(1)"]),
            ("a x b", &["a", "x", "b"]),
            (
                "3 pieces, 24\" in all (24 1/4\" with the 2 cuts between them)",
                &[
                    "3",
                    "pieces,",
                    "24\"",
                    "in",
                    "all",
                    "(24 1/4\"",
                    "with",
                    "the",
                    "2",
                    "cuts",
                    "between",
                    "them)",
                ],
            ),
            ("", &[""]),
        ];
        for (text, pieces) in table {
            assert_eq!(unbroken(text), *pieces, "{text:?}");
            assert_eq!(unbroken(text).join(" "), *text);
        }
    }

    /// What a widget that breaks at every space is given: the spaces inside
    /// a piece cannot break, the others are as they were.
    #[test]
    fn kept_whole_marks_the_spaces_that_cannot_break() {
        assert_eq!(kept_whole("120\" (10 ft)"), "120\" (10\u{a0}ft)");
        assert_eq!(
            kept_whole("3/8\" x 3/8\" x 2 1/64\""),
            "3/8\"\u{a0}x 3/8\"\u{a0}x 2\u{a0}1/64\""
        );
        assert_eq!(kept_whole("4 meetings"), "4 meetings");
        assert_eq!(
            kept_whole("2 sheets of 48\" x 96\""),
            "2 sheets of 48\"\u{a0}x\u{a0}96\""
        );
    }
}
