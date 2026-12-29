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

    #[test]
    fn a_brace_is_stray_unless_it_spells_one_of_the_two() {
        assert!(!stray_brace("On {first}, not {second}"));
        assert!(stray_brace("On {First}"));
        assert!(stray_brace("On {first"));
        assert!(stray_brace("a } here"));
        assert!(!stray_brace("no braces"));
    }
}
