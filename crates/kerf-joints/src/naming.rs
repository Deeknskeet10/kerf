// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Words that name a joint's parts.
//!
//! A parameter's label, its help and its choices' labels are fixed text of
//! the kind, and cannot say which board is which: "the first board
//! joined" is a name a hobbyist cannot see. So in those texts `{first}`
//! and `{second}` stand for the names of the joint's two parts, in the
//! order of its meeting (`kerf_core::Meeting::parts`), and [`naming`]
//! fills them in. It is the one way Kerf fills them; the contract suite
//! holds that no such text has a brace anywhere else.

use std::borrow::Cow;

use kerf_core::PartId;

use crate::Bit;

/// The word that stands for the first part of a joint's meeting.
pub const FIRST_PART: &str = "{first}";

/// The word that stands for the second.
pub const SECOND_PART: &str = "{second}";

/// `text` with [`FIRST_PART`] and [`SECOND_PART`] put as `names[0]` and `names[1]`.
/// A text with neither comes back as it is, borrowed.
///
/// ```
/// use kerf_joints::naming;
/// assert_eq!(naming("On {first}", ["Left board", "Right board"]), "On Left board");
/// assert_eq!(naming("Tongue on", ["Left board", "Right board"]), "Tongue on");
/// ```
#[must_use]
pub fn naming<'a>(text: &'a str, names: [&str; 2]) -> Cow<'a, str> {
    if !text.contains(FIRST_PART) && !text.contains(SECOND_PART) {
        return Cow::Borrowed(text);
    }
    // One pass, so that a name that holds one of the words is not filled
    // in again.
    let mut made = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        made.push_str(&rest[..at]);
        let tail = &rest[at..];
        if let Some(after) = tail.strip_prefix(FIRST_PART) {
            made.push_str(names[0]);
            rest = after;
        } else if let Some(after) = tail.strip_prefix(SECOND_PART) {
            made.push_str(names[1]);
            rest = after;
        } else {
            made.push('{');
            rest = &tail[1..];
        }
    }
    made.push_str(rest);
    Cow::Owned(made)
}

/// `text` as the pieces of a message, with [`FIRST_PART`] and
/// [`SECOND_PART`] as the parts `parts`, each said by the name it has when
/// the message is shown. It is [`naming`] that fills the two words in: each
/// is filled with a mark, and the text is split at the marks. The marks are
/// characters of Unicode's private use area, which no text a kind declares
/// holds: the contract suite refuses a private use character in any text a
/// kind declares, its name and about, its variants', and its parameters'
/// labels, helps and choices.
pub(crate) fn naming_parts(text: &str, parts: [PartId; 2]) -> Vec<Bit> {
    const MARKS: [char; 2] = ['\u{E000}', '\u{E001}'];
    let (one, other) = (MARKS[0].to_string(), MARKS[1].to_string());
    let filled = naming(text, [&one, &other]);
    let mut bits = Vec::new();
    let mut rest: &str = &filled;
    while let Some(at) = rest.find(MARKS) {
        if at > 0 {
            bits.push(Bit::Words(rest[..at].to_owned()));
        }
        let which = usize::from(rest[at..].starts_with(MARKS[1]));
        bits.push(Bit::Part(parts[which]));
        rest = &rest[at + MARKS[which].len_utf8()..];
    }
    if !rest.is_empty() || bits.is_empty() {
        bits.push(Bit::Words(rest.to_owned()));
    }
    bits
}

/// Whether `text` holds a brace anywhere but in [`FIRST_PART`] and [`SECOND_PART`],
/// spelled so: what the contract suite refuses.
#[must_use]
pub fn stray_brace(text: &str) -> bool {
    text.replace(FIRST_PART, "")
        .replace(SECOND_PART, "")
        .contains(['{', '}'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_names_are_put_in_their_places() {
        assert_eq!(
            naming(
                "{second} into {first}, and {first} again",
                ["Rail", "Stile"]
            ),
            "Stile into Rail, and Rail again"
        );
    }

    /// A name that itself holds the other word is not filled in twice.
    #[test]
    fn a_name_holding_a_word_is_left_as_it_is() {
        assert_eq!(
            naming("{first} and {second}", ["{second}", "B"]),
            "{second} and B"
        );
    }

    /// The words come back as words and the two parts as parts, in order.
    #[test]
    fn the_parts_are_put_in_as_parts() {
        let (rail, post) = (PartId::new(1), PartId::new(2));
        assert_eq!(
            naming_parts("Width of the notch in {second}", [rail, post]),
            vec![
                Bit::Words("Width of the notch in ".to_owned()),
                Bit::Part(post)
            ]
        );
        assert_eq!(
            naming_parts("{first} into {second}, then {first}", [rail, post]),
            vec![
                Bit::Part(rail),
                Bit::Words(" into ".to_owned()),
                Bit::Part(post),
                Bit::Words(", then ".to_owned()),
                Bit::Part(rail),
            ]
        );
        assert_eq!(
            naming_parts("Through", [rail, post]),
            vec![Bit::Words("Through".to_owned())]
        );
    }

    #[test]
    fn a_brace_is_stray_unless_it_spells_one_of_the_two() {
        assert!(!stray_brace("On {first}, not {second}"));
        assert!(stray_brace("On {First}"));
        assert!(stray_brace("On {first"));
        assert!(stray_brace("a } here"));
        assert!(!stray_brace("no braces"));
    }
}
