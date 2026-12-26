// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The first step of reading a length field: cutting the text into numbers,
//! units and signs.
//!
//! Each piece remembers whether a space stood before it. Spaces carry
//! meaning in a length: `28 1/2` is twenty-eight and a half, `3 - 1/2` is a
//! subtraction and `3-1/2` is refused (ADR 0011). The reader in `read.rs`
//! decides those cases; this step only keeps what it needs to decide them.

use super::error::{EntryError, MAX_DIGITS};
use crate::Length;

/// A unit that can be typed after a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unit {
    /// `in`, `inch`, `inches` or `"`.
    Inch,
    /// `ft`, `foot`, `feet` or `'`.
    Foot,
    /// `mm`.
    Millimetre,
    /// `cm`.
    Centimetre,
    /// `m`.
    Metre,
}

impl Unit {
    /// Nanometres in one of this unit. A foot is 12 inches, a centimetre
    /// 10 mm and a metre 1,000 mm.
    pub(super) fn nanometres(self) -> i128 {
        let inch = i128::from(Length::NM_PER_INCH);
        let millimetre = i128::from(Length::NM_PER_MM);
        match self {
            Self::Inch => inch,
            Self::Foot => 12 * inch,
            Self::Millimetre => millimetre,
            Self::Centimetre => 10 * millimetre,
            Self::Metre => 1_000 * millimetre,
        }
    }

    /// The unit a word names, in capitals or small letters. These are the
    /// words ADR 0011 lists and no others.
    fn named(word: &str) -> Option<Self> {
        match word.to_ascii_lowercase().as_str() {
            "in" | "inch" | "inches" => Some(Self::Inch),
            "ft" | "foot" | "feet" => Some(Self::Foot),
            "mm" => Some(Self::Millimetre),
            "cm" => Some(Self::Centimetre),
            "m" => Some(Self::Metre),
            _ => None,
        }
    }
}

/// One piece of a length field's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Token<'a> {
    /// Digits alone: `28`.
    Whole(&'a str),
    /// Digits with a point: `28.5`, `.5` or `5.`. Either side of the point
    /// may be empty, but not both.
    Decimal {
        /// The digits before the point.
        whole: &'a str,
        /// The digits after it.
        places: &'a str,
    },
    /// A unit, as a word or as a mark.
    Unit(Unit),
    /// `+`
    Plus,
    /// `-`: a minus, a negative sign, or the hyphen in `2'-4"`.
    Hyphen,
    /// `*`
    Times,
    /// `/`: a division, or the stroke of a fraction.
    Stroke,
    /// `(`
    Open,
    /// `)`
    Close,
}

/// A token and where it stood.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Lexeme<'a> {
    /// What it is.
    pub(super) token: Token<'a>,
    /// The text it was read from.
    pub(super) source: &'a str,
    /// How many bytes of the text come before it.
    pub(super) start: usize,
    /// Whether a space came straight before it.
    pub(super) spaced: bool,
}

/// Cuts `body` into its pieces. `entered` is the whole of what was typed,
/// for a message.
pub(super) fn lexemes<'a>(body: &'a str, entered: &str) -> Result<Vec<Lexeme<'a>>, EntryError> {
    let mut found = Vec::new();
    let mut rest = body;
    loop {
        let after_spaces = rest.trim_start();
        let spaced = after_spaces.len() != rest.len();
        rest = after_spaces;
        let Some(first) = rest.chars().next() else {
            return Ok(found);
        };
        let (token, length) = match first {
            '+' => (Token::Plus, 1),
            '-' => (Token::Hyphen, 1),
            '*' => (Token::Times, 1),
            '/' => (Token::Stroke, 1),
            '(' => (Token::Open, 1),
            ')' => (Token::Close, 1),
            '"' => (Token::Unit(Unit::Inch), 1),
            '\'' => (Token::Unit(Unit::Foot), 1),
            '0'..='9' | '.' => number(rest, entered)?,
            _ if first.is_alphabetic() => {
                let length = rest
                    .find(|character: char| !character.is_alphabetic())
                    .unwrap_or(rest.len());
                let (word, _) = rest.split_at(length);
                let unit = Unit::named(word).ok_or_else(|| EntryError::UnknownUnit {
                    text: entered.to_owned(),
                    unit: word.to_owned(),
                })?;
                (Token::Unit(unit), length)
            }
            _ => {
                return Err(EntryError::UnknownCharacter {
                    text: entered.to_owned(),
                    found: first,
                });
            }
        };
        // `length` counts whole characters from the start of `rest`: one
        // ASCII sign, a run of ASCII digits and a point, or a run of
        // letters up to where `find` saw the next character begin.
        let (source, after) = rest.split_at(length);
        found.push(Lexeme {
            token,
            source,
            start: body.len() - rest.len(),
            spaced,
        });
        rest = after;
    }
}

/// The number at the start of `rest`, which begins with a digit or a point,
/// and how many bytes it takes.
fn number<'a>(rest: &'a str, entered: &str) -> Result<(Token<'a>, usize), EntryError> {
    let digits = |text: &str| {
        text.find(|character: char| !character.is_ascii_digit())
            .unwrap_or(text.len())
    };
    let (whole, after) = rest.split_at(digits(rest));
    let (token, count, length) = match after.strip_prefix('.') {
        Some(after_point) => {
            let (places, _) = after_point.split_at(digits(after_point));
            if whole.is_empty() && places.is_empty() {
                // A point with no digit on either side is not a number.
                return Err(EntryError::UnknownCharacter {
                    text: entered.to_owned(),
                    found: '.',
                });
            }
            (
                Token::Decimal { whole, places },
                whole.len() + places.len(),
                whole.len() + 1 + places.len(),
            )
        }
        None => (Token::Whole(whole), whole.len(), whole.len()),
    };
    if count > MAX_DIGITS {
        return Err(EntryError::TooManyDigits(entered.to_owned()));
    }
    Ok((token, length))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tokens of `text`, each with whether a space stood before it.
    fn tokens(text: &str) -> Vec<(Token<'_>, bool)> {
        lexemes(text, text)
            .unwrap()
            .into_iter()
            .map(|lexeme| (lexeme.token, lexeme.spaced))
            .collect()
    }

    fn error(text: &str) -> EntryError {
        lexemes(text, text).unwrap_err()
    }

    /// 1 in = 25,400,000 nm. 1 ft = 12 x 25,400,000 = 304,800,000 nm.
    /// 1 mm = 1,000,000 nm, so 1 cm = 10,000,000 and 1 m = 1,000,000,000.
    #[test]
    fn each_unit_is_a_whole_number_of_nanometres() {
        assert_eq!(Unit::Inch.nanometres(), 25_400_000);
        assert_eq!(Unit::Foot.nanometres(), 304_800_000);
        assert_eq!(Unit::Millimetre.nanometres(), 1_000_000);
        assert_eq!(Unit::Centimetre.nanometres(), 10_000_000);
        assert_eq!(Unit::Metre.nanometres(), 1_000_000_000);
    }

    #[test]
    fn the_units_of_the_decision_record_are_known_by_every_spelling() {
        for (word, unit) in [
            ("in", Unit::Inch),
            ("inch", Unit::Inch),
            ("inches", Unit::Inch),
            ("\"", Unit::Inch),
            ("ft", Unit::Foot),
            ("foot", Unit::Foot),
            ("feet", Unit::Foot),
            ("'", Unit::Foot),
            ("mm", Unit::Millimetre),
            ("cm", Unit::Centimetre),
            ("m", Unit::Metre),
            // Caps lock is not a different unit.
            ("IN", Unit::Inch),
            ("Ft", Unit::Foot),
            ("MM", Unit::Millimetre),
        ] {
            assert_eq!(tokens(word), [(Token::Unit(unit), false)], "{word}");
        }
    }

    #[test]
    fn a_word_that_is_no_unit_is_refused_by_name() {
        for word in [
            "yd", "x", "ins", "inchs", "fts", "meter", "km", "um", "e", "µm",
        ] {
            assert_eq!(
                error(&format!("28 {word}")),
                EntryError::UnknownUnit {
                    text: format!("28 {word}"),
                    unit: word.to_owned(),
                },
                "{word}"
            );
        }
        // The word ends where the letters do.
        assert_eq!(
            error("3yd+1"),
            EntryError::UnknownUnit {
                text: "3yd+1".to_owned(),
                unit: "yd".to_owned(),
            }
        );
    }

    #[test]
    fn numbers_are_digits_with_at_most_one_point() {
        assert_eq!(tokens("28"), [(Token::Whole("28"), false)]);
        assert_eq!(
            tokens("28.5"),
            [(
                Token::Decimal {
                    whole: "28",
                    places: "5"
                },
                false
            )]
        );
        assert_eq!(
            tokens(".5"),
            [(
                Token::Decimal {
                    whole: "",
                    places: "5"
                },
                false
            )]
        );
        assert_eq!(
            tokens("5."),
            [(
                Token::Decimal {
                    whole: "5",
                    places: ""
                },
                false
            )]
        );
        // A second point starts a second number.
        assert_eq!(
            tokens("1.5.2"),
            [
                (
                    Token::Decimal {
                        whole: "1",
                        places: "5"
                    },
                    false
                ),
                (
                    Token::Decimal {
                        whole: "",
                        places: "2"
                    },
                    false
                ),
            ]
        );
        assert_eq!(
            error("."),
            EntryError::UnknownCharacter {
                text: ".".to_owned(),
                found: '.',
            }
        );
        assert_eq!(
            error("5 + . 2"),
            EntryError::UnknownCharacter {
                text: "5 + . 2".to_owned(),
                found: '.',
            }
        );
    }

    #[test]
    fn each_piece_remembers_the_space_before_it() {
        assert_eq!(
            tokens("2'-4 1/2\""),
            [
                (Token::Whole("2"), false),
                (Token::Unit(Unit::Foot), false),
                (Token::Hyphen, false),
                (Token::Whole("4"), false),
                (Token::Whole("1"), true),
                (Token::Stroke, false),
                (Token::Whole("2"), false),
                (Token::Unit(Unit::Inch), false),
            ]
        );
        assert_eq!(
            tokens("(96 /3)\t*  724mm + 1"),
            [
                (Token::Open, false),
                (Token::Whole("96"), false),
                (Token::Stroke, true),
                (Token::Whole("3"), false),
                (Token::Close, false),
                (Token::Times, true),
                (Token::Whole("724"), true),
                (Token::Unit(Unit::Millimetre), false),
                (Token::Plus, true),
                (Token::Whole("1"), true),
            ]
        );
        assert!(tokens("").is_empty());
        assert!(tokens("  \t ").is_empty());
    }

    #[test]
    fn each_piece_knows_where_it_stood() {
        let found = lexemes("28 1/2 mm", "28 1/2 mm").unwrap();
        let places: Vec<(&str, usize)> = found
            .iter()
            .map(|lexeme| (lexeme.source, lexeme.start))
            .collect();
        assert_eq!(places, [("28", 0), ("1", 3), ("/", 4), ("2", 5), ("mm", 7)]);
    }

    #[test]
    fn a_character_that_is_no_part_of_a_length_is_refused() {
        for (text, found) in [
            ("28 # 4", '#'),
            ("28,5", ','),
            ("5 = 5", '='),
            ("90°", '°'),
            ("5\u{7}", '\u{7}'),
            ("1 \u{bd}", '\u{bd}'),
            ("~5", '~'),
            ("5 \u{2212} 3", '\u{2212}'),
        ] {
            assert_eq!(
                error(text),
                EntryError::UnknownCharacter {
                    text: text.to_owned(),
                    found,
                },
                "{text:?}"
            );
        }
    }

    /// Twenty-four digits are read and twenty-five are not, wherever the
    /// point stands.
    #[test]
    fn a_number_has_at_most_twenty_four_digits() {
        let most = "1".repeat(24);
        assert_eq!(tokens(&most), [(Token::Whole(most.as_str()), false)]);
        let with_point = format!("{}.{}", "1".repeat(12), "2".repeat(12));
        assert_eq!(tokens(&with_point).len(), 1);

        for text in [
            "1".repeat(25),
            format!("{}.{}", "1".repeat(12), "2".repeat(13)),
            format!(".{}", "0".repeat(25)),
            format!("{}.", "0".repeat(25)),
            format!("5 + {}", "9".repeat(40)),
        ] {
            assert_eq!(error(&text), EntryError::TooManyDigits(text.clone()));
        }
        // Each number is counted on its own.
        let two = format!("{most}/{most}");
        assert_eq!(tokens(&two).len(), 3);
    }
}
