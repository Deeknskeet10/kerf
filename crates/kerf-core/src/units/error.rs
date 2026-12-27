// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Why a field's text could not be read, in words for the person who typed
//! it.

use std::fmt::{self, Write as _};

/// The most characters a field's text may have. No length or angle needs
/// more, and the limit keeps a message that shows the text back short.
pub(super) const MAX_CHARS: usize = 200;

/// The most digits one number may have. Any length Kerf can hold, written
/// in millimetres down to the nanometre, has 19; a few more leave room for
/// zeros at either end. The limit also means one number times the
/// nanometres in its unit always fits the arithmetic.
pub(super) const MAX_DIGITS: usize = 24;

/// How deep brackets may sit inside brackets. Reading goes one level
/// deeper for each, so without a limit a long row of `(` could use up the
/// stack.
pub(super) const MAX_DEPTH: usize = 16;

/// Why what was typed into a length or angle field could not be read.
///
/// Each message shows the text back between quotation marks, with any
/// character that cannot be seen written as an escape (ADR 0011), and says
/// what to write instead where there is one clear answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EntryError {
    /// Nothing was typed, or only spaces.
    #[error("nothing is typed: write a number")]
    Empty,

    /// More text than a length or an angle can need.
    #[error(
        "that is too long to read: Kerf takes at most {} characters",
        MAX_CHARS
    )]
    TooLong,

    /// A word where a unit goes that is not one of Kerf's.
    #[error(
        "{} has a unit Kerf does not know, {}: use in or \", ft or ', mm, cm or m",
        Quoted(.text),
        Quoted(.unit)
    )]
    UnknownUnit {
        /// What was typed.
        text: String,
        /// The word that is not a unit.
        unit: String,
    },

    /// A character that is no part of a length.
    #[error(
        "{} has a character Kerf cannot read, {}: \
         a length is numbers, units, + - * / and round brackets",
        Quoted(.text),
        quoted_character(.found)
    )]
    UnknownCharacter {
        /// What was typed.
        text: String,
        /// The first character that could not be read.
        found: char,
    },

    /// One number has more digits than any real size.
    #[error("{} has a number with more than {} digits", Quoted(.0), MAX_DIGITS)]
    TooManyDigits(String),

    /// A division by nothing: `5/0`, or `5 / (1 - 1)`.
    #[error("{} divides by zero", Quoted(.0))]
    DivisionByZero(String),

    /// The answer does not fit in 64 bits of nanometres.
    #[error(
        "{} is too large: the longest length Kerf holds is about 9 million kilometres",
        Quoted(.0)
    )]
    TooLarge(String),

    /// A step on the way to the answer does not fit the arithmetic, though
    /// the answer itself might.
    #[error(
        "{} needs numbers too large or fractions too fine for Kerf to work out",
        Quoted(.0)
    )]
    ArithmeticOverflow(String),

    /// An opening bracket is never closed.
    #[error(
        "{} has a \u{201c}(\u{201d} with no \u{201c})\u{201d} after it",
        Quoted(.0)
    )]
    UnclosedBracket(String),

    /// A closing bracket has no opening one.
    #[error(
        "{} has a \u{201c})\u{201d} with no \u{201c}(\u{201d} before it",
        Quoted(.0)
    )]
    UnopenedBracket(String),

    /// Brackets sit inside brackets further than Kerf follows.
    #[error("{} has brackets more than {} deep", Quoted(.0), MAX_DEPTH)]
    TooDeep(String),

    /// A whole length was read and more text follows that is not joined to
    /// it: `28 1/2 5`.
    #[error(
        "{} has {} left over after a length: put +, -, * or / between two numbers",
        Quoted(.text),
        Quoted(.rest)
    )]
    LeftOver {
        /// What was typed.
        text: String,
        /// The part that was not read.
        rest: String,
    },

    /// Something else stands where a number has to: `5 + * 3`, or a unit
    /// with no number before it.
    #[error("{} has {} where Kerf expected a number", Quoted(.text), Quoted(.found))]
    ExpectedNumber {
        /// What was typed.
        text: String,
        /// What stands in the number's place.
        found: String,
    },

    /// The text ends where a number has to follow: `5 +`.
    #[error("{} stops where Kerf expected a number", Quoted(.0))]
    EndsEarly(String),

    /// A hyphen between a whole number and a fraction with no spaces:
    /// `3-1/2`. Lumber is written that way to mean three and a half, and
    /// read as arithmetic it is two and a half, so Kerf asks.
    #[error("{}", two_readings(.text, .whole, .fraction))]
    AmbiguousHyphen {
        /// What was typed.
        text: String,
        /// The whole number before the hyphen, as typed.
        whole: String,
        /// The fraction after it, as typed.
        fraction: String,
    },

    /// A fraction of one or more straight after a whole number: `1 3/2`.
    /// Read as it stands that is 2 1/2, which nobody writes that way on
    /// purpose, so it is taken for a slip at the keyboard and the message
    /// says how to write that amount if it was meant. A fraction of one or
    /// more that stands alone, as `11/2` or `5/4`, is read.
    #[error("{}", slip_after_whole(.text, .whole, .fraction, .usual, .sum))]
    FractionOfOneOrMore {
        /// What was typed.
        text: String,
        /// The whole number, as typed.
        whole: String,
        /// The fraction after it, as typed.
        fraction: String,
        /// The two together as such an amount is usually written, with the
        /// unit that was typed after them if there was one: `2 1/2`.
        usual: String,
        /// The two together as a sum, with the unit on each: `1 + 3/2`.
        sum: String,
    },

    /// A hyphen after a number without a space on both sides, where it is
    /// not plainly a minus: `5-3`.
    #[error(
        "{} has a hyphen Kerf will not guess at: \
         to subtract, put a space on each side of it, as in \u{201c}3 - 1\u{201d}",
        Quoted(.0)
    )]
    MinusNeedsSpaces(String),

    /// Two lengths multiplied, which is an area.
    #[error(
        "{} multiplies two lengths: only one side of * may be a length",
        Quoted(.0)
    )]
    LengthTimesLength(String),

    /// Something divided by a length, which is not a length.
    #[error(
        "{} divides by a length: divide by a plain number, with no unit",
        Quoted(.0)
    )]
    DividedByLength(String),

    /// The text is not degrees written with a decimal point.
    #[error(
        "{} is not an angle Kerf can read: \
         write degrees with a decimal point, such as 22.5 or -30",
        Quoted(.0)
    )]
    NotAnAngle(String),
}

/// The user's text for a message, with nothing in it that could hide or
/// act: a control character, a character that cannot be seen, and the
/// backslash are escaped as `{:?}` escapes them. The backslash is doubled
/// so that an escape Kerf wrote cannot be mistaken for one that was typed.
/// Inch and foot marks are written as they are, because lengths are full of
/// them: `2' 4 1/2"`.
struct Escaped<'a>(&'a str);

impl fmt::Display for Escaped<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for character in self.0.chars() {
            match character {
                '"' | '\'' => formatter.write_char(character)?,
                _ => write!(formatter, "{}", character.escape_debug())?,
            }
        }
        Ok(())
    }
}

/// [`Escaped`] text between quotation marks. The marks are curved ones,
/// which stand apart from the straight marks in the text itself.
struct Quoted<'a>(&'a str);

impl fmt::Display for Quoted<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "\u{201c}{}\u{201d}", Escaped(self.0))
    }
}

/// One character, written as [`Quoted`] writes text.
fn quoted_character(character: &char) -> String {
    Quoted(character.encode_utf8(&mut [0; 4])).to_string()
}

/// The message for a hyphen between a whole number and a fraction: both
/// readings, and how to write each (ADR 0011).
fn two_readings(text: &str, whole: &str, fraction: &str) -> String {
    let (whole, fraction) = (Escaped(whole), Escaped(fraction));
    format!(
        "{} can be read two ways: write \u{201c}{whole} {fraction}\u{201d} for {whole} and \
         {fraction}, or \u{201c}{whole} - {fraction}\u{201d} to take {fraction} from {whole}",
        Quoted(text),
    )
}

/// The message for a fraction of one or more after a whole number: that it
/// looks like a slip, and the two ways to write the amount it would have
/// been read as.
fn slip_after_whole(text: &str, whole: &str, fraction: &str, usual: &str, sum: &str) -> String {
    format!(
        "{} has a fraction of one or more after a whole number, which is usually a slip: for {} \
         and {} write {}, or {}",
        Quoted(text),
        Escaped(whole),
        Escaped(fraction),
        Quoted(usual),
        Quoted(sum),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quoted(text: &str) -> String {
        Quoted(text).to_string()
    }

    #[test]
    fn text_is_shown_between_curved_marks_with_inch_and_foot_marks_as_typed() {
        assert_eq!(quoted("2' 4 1/2\""), "\u{201c}2' 4 1/2\"\u{201d}");
        assert_eq!(quoted(""), "\u{201c}\u{201d}");
        assert_eq!(quoted("724mm"), "\u{201c}724mm\u{201d}");
    }

    #[test]
    fn what_cannot_be_seen_is_written_as_an_escape() {
        // A line break, a tab, a null, an escape (U+001B) and a delete
        // (U+007F): the control characters.
        assert_eq!(
            quoted("1\n2\t3\u{0}4\u{1b}5\u{7f}6"),
            "\u{201c}1\\n2\\t3\\04\\u{1b}5\\u{7f}6\u{201d}"
        );
        // A character that turns the text round on screen (U+202E) and one
        // with no width (U+200B) are not control characters, and still
        // cannot be seen.
        assert_eq!(
            quoted("1\u{202e}2\u{200b}3"),
            "\u{201c}1\\u{202e}2\\u{200b}3\u{201d}"
        );
        // A backslash is doubled, so the two characters `\n` as typed do
        // not look like a line break.
        assert_eq!(quoted("1\\n2"), "\u{201c}1\\\\n2\u{201d}");
        assert_eq!(quoted_character(&'\u{7}'), "\u{201c}\\u{7}\u{201d}");
        assert_eq!(quoted_character(&'#'), "\u{201c}#\u{201d}");
    }

    /// Every message, with text full of what must not get through.
    #[test]
    fn no_message_lets_a_control_character_through() {
        let text = || "a\u{0}b\nc\u{7f}d\u{1b}[2Je\tf\r".to_owned();
        let errors = [
            EntryError::Empty,
            EntryError::TooLong,
            EntryError::UnknownUnit {
                text: text(),
                unit: text(),
            },
            EntryError::UnknownCharacter {
                text: text(),
                found: '\u{1b}',
            },
            EntryError::TooManyDigits(text()),
            EntryError::DivisionByZero(text()),
            EntryError::TooLarge(text()),
            EntryError::ArithmeticOverflow(text()),
            EntryError::UnclosedBracket(text()),
            EntryError::UnopenedBracket(text()),
            EntryError::TooDeep(text()),
            EntryError::LeftOver {
                text: text(),
                rest: text(),
            },
            EntryError::ExpectedNumber {
                text: text(),
                found: text(),
            },
            EntryError::EndsEarly(text()),
            EntryError::AmbiguousHyphen {
                text: text(),
                whole: text(),
                fraction: text(),
            },
            EntryError::FractionOfOneOrMore {
                text: text(),
                whole: text(),
                fraction: text(),
                usual: text(),
                sum: text(),
            },
            EntryError::MinusNeedsSpaces(text()),
            EntryError::LengthTimesLength(text()),
            EntryError::DividedByLength(text()),
            EntryError::NotAnAngle(text()),
        ];
        for error in errors {
            let message = error.to_string();
            assert!(!message.chars().any(char::is_control), "{message:?}");
            if !matches!(error, EntryError::Empty | EntryError::TooLong) {
                assert!(
                    message.starts_with("\u{201c}a\\0b\\nc\\u{7f}d\\u{1b}[2Je\\tf\\r\u{201d} "),
                    "{message:?}"
                );
            }
        }
    }

    /// The messages a woodworker is most likely to meet, word for word.
    #[test]
    fn messages_say_what_is_wrong_and_what_to_write() {
        assert_eq!(
            EntryError::AmbiguousHyphen {
                text: "3-1/2".to_owned(),
                whole: "3".to_owned(),
                fraction: "1/2".to_owned(),
            }
            .to_string(),
            "\u{201c}3-1/2\u{201d} can be read two ways: write \u{201c}3 1/2\u{201d} for 3 and \
             1/2, or \u{201c}3 - 1/2\u{201d} to take 1/2 from 3"
        );
        assert_eq!(
            EntryError::UnknownUnit {
                text: "28 yd".to_owned(),
                unit: "yd".to_owned(),
            }
            .to_string(),
            "\u{201c}28 yd\u{201d} has a unit Kerf does not know, \u{201c}yd\u{201d}: use in or \
             \", ft or ', mm, cm or m"
        );
        assert_eq!(
            EntryError::LeftOver {
                text: "28 1/2\" 5".to_owned(),
                rest: "5".to_owned(),
            }
            .to_string(),
            "\u{201c}28 1/2\" 5\u{201d} has \u{201c}5\u{201d} left over after a length: put +, \
             -, * or / between two numbers"
        );
        assert_eq!(
            EntryError::MinusNeedsSpaces("5-3".to_owned()).to_string(),
            "\u{201c}5-3\u{201d} has a hyphen Kerf will not guess at: to subtract, put a space \
             on each side of it, as in \u{201c}3 - 1\u{201d}"
        );
        assert_eq!(
            EntryError::ExpectedNumber {
                text: "5 + * 3".to_owned(),
                found: "*".to_owned(),
            }
            .to_string(),
            "\u{201c}5 + * 3\u{201d} has \u{201c}*\u{201d} where Kerf expected a number"
        );
        assert_eq!(
            EntryError::UnknownCharacter {
                text: "28 # 4".to_owned(),
                found: '#',
            }
            .to_string(),
            "\u{201c}28 # 4\u{201d} has a character Kerf cannot read, \u{201c}#\u{201d}: a \
             length is numbers, units, + - * / and round brackets"
        );
    }

    /// The rest of the messages, word for word. Each shows `text` back
    /// first, between curved marks.
    #[test]
    fn every_other_message_is_in_plain_words() {
        let shown = |error: fn(String) -> EntryError, text: &str| {
            let message = error(text.to_owned()).to_string();
            let start = format!("\u{201c}{text}\u{201d} ");
            assert!(message.starts_with(&start), "{message}");
            message[start.len()..].to_owned()
        };
        assert_eq!(
            EntryError::Empty.to_string(),
            "nothing is typed: write a number"
        );
        assert_eq!(
            EntryError::TooLong.to_string(),
            "that is too long to read: Kerf takes at most 200 characters"
        );
        assert_eq!(
            shown(EntryError::TooManyDigits, &"1".repeat(25)),
            "has a number with more than 24 digits"
        );
        assert_eq!(shown(EntryError::DivisionByZero, "5/0"), "divides by zero");
        assert_eq!(
            shown(EntryError::TooLarge, "99999999999999 m"),
            "is too large: the longest length Kerf holds is about 9 million kilometres"
        );
        assert_eq!(
            shown(EntryError::ArithmeticOverflow, "1/3 + 1/7"),
            "needs numbers too large or fractions too fine for Kerf to work out"
        );
        assert_eq!(
            shown(EntryError::UnclosedBracket, "(3 + 4"),
            "has a \u{201c}(\u{201d} with no \u{201c})\u{201d} after it"
        );
        assert_eq!(
            shown(EntryError::UnopenedBracket, "3 + 4)"),
            "has a \u{201c})\u{201d} with no \u{201c}(\u{201d} before it"
        );
        assert_eq!(
            shown(EntryError::TooDeep, &"(".repeat(17)),
            "has brackets more than 16 deep"
        );
        assert_eq!(
            shown(EntryError::EndsEarly, "5 +"),
            "stops where Kerf expected a number"
        );
        assert_eq!(
            shown(EntryError::LengthTimesLength, "2 in * 3 in"),
            "multiplies two lengths: only one side of * may be a length"
        );
        assert_eq!(
            shown(EntryError::DividedByLength, "6 in / 2 in"),
            "divides by a length: divide by a plain number, with no unit"
        );
        assert_eq!(
            shown(EntryError::NotAnAngle, "north"),
            "is not an angle Kerf can read: write degrees with a decimal point, such as 22.5 \
             or -30"
        );
    }
}
