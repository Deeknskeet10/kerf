// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How each kind of value is spelt in a project file, both ways.
//!
//! The writer and the reader both come here, so that what one writes the
//! other reads. A length is not here: `kerf_core::Length` writes and reads
//! its own exact form.

use kerf_core::{
    Angle, Arrangement, Axis, Category, Colour, Direction, Face, Grain, SpeciesKind, Units,
    Visibility,
};

/// The words a file uses for the values of one type.
///
/// Each line is written once and gives both directions. The writer's
/// `match` has no catch-all arm, so a value added to `kerf-core` does not
/// compile until it has a word here, and the reader learns the word from
/// the same line.
macro_rules! words {
    (
        $(#[$about:meta])*
        $name:ident for $kind:ty {
            $($value:path => $word:literal,)+
        }
    ) => {
        $(#[$about])*
        pub(crate) mod $name {
            use super::*;

            /// Every word, in the order a message lists them.
            pub(crate) const WORDS: &[&str] = &[$($word),+];

            /// The word a file holds for `value`.
            pub(crate) const fn word(value: $kind) -> &'static str {
                match value {
                    $($value => $word,)+
                }
            }

            /// The value `word` stands for, if it is one of the words.
            pub(crate) fn read(word: &str) -> Option<$kind> {
                match word {
                    $($word => Some($value),)+
                    _ => None,
                }
            }
        }
    };
}

words! {
    /// The units lengths are shown in.
    units for Units {
        Units::FractionalInches => "fractional-inches",
        Units::DecimalInches => "decimal-inches",
        Units::Millimetres => "millimetres",
    }
}

words! {
    /// The broad kind of a species.
    species_kind for SpeciesKind {
        SpeciesKind::Softwood => "softwood",
        SpeciesKind::Hardwood => "hardwood",
        SpeciesKind::Panel => "panel",
    }
}

words! {
    /// The group a kind of stock is listed under.
    category for Category {
        Category::Board => "board",
        Category::Dimension => "dimension",
        Category::Timber => "timber",
        Category::Hardwood => "hardwood",
        Category::Sheet => "sheet",
        Category::Other => "other",
    }
}

words! {
    /// Which way the grain of a kind of stock runs.
    grain for Grain {
        Grain::AlongLength => "along-length",
        Grain::None => "none",
    }
}

words! {
    /// How a layer's parts are drawn.
    visibility for Visibility {
        Visibility::Shown => "shown",
        Visibility::Ghosted => "ghosted",
        Visibility::Hidden => "hidden",
    }
}

words! {
    /// An axis of the world, for a turn.
    axis for Axis {
        Axis::X => "x",
        Axis::Y => "y",
        Axis::Z => "z",
    }
}

/// The six directions along the world's axes, in the order a message lists
/// them.
pub(crate) const DIRECTIONS: &[&str] = &["+x", "-x", "+y", "-y", "+z", "-z"];

/// The word a file holds for a direction: a sign and an axis.
pub(crate) const fn direction_word(direction: Direction) -> &'static str {
    match (direction.axis, direction.positive) {
        (Axis::X, true) => "+x",
        (Axis::X, false) => "-x",
        (Axis::Y, true) => "+y",
        (Axis::Y, false) => "-y",
        (Axis::Z, true) => "+z",
        (Axis::Z, false) => "-z",
    }
}

/// The direction `word` stands for, if it is one of [`DIRECTIONS`].
pub(crate) fn read_direction(word: &str) -> Option<Direction> {
    let (positive, axis) = match word.split_at_checked(1)? {
        ("+", axis) => (true, axis),
        ("-", axis) => (false, axis),
        _ => return None,
    };
    Some(Direction {
        axis: axis::read(axis)?,
        positive,
    })
}

/// The words for the six faces of a part, in the order a message lists
/// them. The words are `kerf-core`'s own: [`Face::word`] writes one and
/// [`Face::from_word`] reads it back, so that a face has one name in a
/// file, in a message and in code.
pub(crate) const FACES: &[&str] = &{
    let mut words = [""; Face::ALL.len()];
    let mut at = 0;
    while at < words.len() {
        words[at] = Face::ALL[at].word();
        at += 1;
    }
    words
};

/// The words for the two ends of a part: those of [`FACES`] that
/// `kerf-core` calls an end ([`Face::is_end`]). A corner is at one of
/// them, so these are the words a message gives for a corner's `end`. A
/// third end, or one fewer, does not compile here.
pub(crate) const ENDS: &[&str] = &{
    let mut words = [""; 2];
    let (mut at, mut found) = (0, 0);
    while at < Face::ALL.len() {
        if Face::ALL[at].is_end() {
            words[found] = Face::ALL[at].word();
            found += 1;
        }
        at += 1;
    }
    assert!(found == words.len(), "a part has two ends");
    words
};

/// The words for the five ways two parts can meet, in the order a message
/// lists them. They are `kerf-core`'s own too: [`Arrangement::word`] and
/// [`Arrangement::from_word`].
pub(crate) const MEETINGS: &[&str] = &{
    let mut words = [""; Arrangement::ALL.len()];
    let mut at = 0;
    while at < words.len() {
        words[at] = Arrangement::ALL[at].word();
        at += 1;
    }
    words
};

/// `key` as the key of a line. TOML lets a key stand bare when it is made
/// of the letters a to z and A to Z, digits, `-` and `_`, and wants any
/// other in quotes. Kerf's own keys are all of the first sort. A setting of
/// a joint has a key that the kind of joint chose, which may be any text a
/// document takes.
pub(crate) fn key(key: &str) -> String {
    let bare = !key.is_empty()
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
    if bare { key.to_owned() } else { quoted(key) }
}

/// A colour as `#` and six digits: red, green and blue, each from 00 to ff.
pub(crate) fn colour_text(colour: Colour) -> String {
    format!("#{:02x}{:02x}{:02x}", colour.red, colour.green, colour.blue)
}

/// The colour that `#` and six digits spell. Capital A to F are read too,
/// since a colour is often pasted from somewhere else.
pub(crate) fn read_colour(text: &str) -> Option<Colour> {
    let digits = text.strip_prefix('#')?;
    // Checked here because the number reader below would also take a sign.
    if digits.len() != 6 || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let amount = |from: usize| u8::from_str_radix(digits.get(from..from + 2)?, 16).ok();
    Some(Colour::new(amount(0)?, amount(2)?, amount(4)?))
}

/// The most digits an angle has after its point. A millionth of a degree is
/// the smallest step `kerf_core::Angle` holds, so six places are exact.
const ANGLE_PLACES: usize = 6;

/// The widest angle a file may give, either way: one whole turn, in
/// millionths of a degree. Anything past that is far more likely a slip
/// than a turn someone meant.
const WIDEST_ANGLE: i64 = 360 * Angle::PER_DEGREE;

/// An angle in degrees, as a decimal with no more places than it needs:
/// `22.5`, `-170`, `0.000001`.
pub(crate) fn degrees_text(angle: Angle) -> String {
    let millionths = i64::from(angle.microdegrees());
    let sign = if millionths < 0 { "-" } else { "" };
    let (whole, part) = (
        millionths.abs() / Angle::PER_DEGREE,
        millionths.abs() % Angle::PER_DEGREE,
    );
    if part == 0 {
        return format!("{sign}{whole}");
    }
    let places = format!("{part:0width$}", width = ANGLE_PLACES);
    format!("{sign}{whole}.{}", places.trim_end_matches('0'))
}

/// The angle that a decimal number of degrees spells, read exactly: the
/// digits before the point are whole degrees and the digits after it are
/// counted as millionths. No float is involved, so `22.5` is 22,500,000
/// millionths and nothing else.
///
/// `None` for anything but digits with at most one point and at most six
/// places after it, an optional `-` in front, and a size of at most one
/// whole turn.
pub(crate) fn read_degrees(text: &str) -> Option<Angle> {
    let (negative, unsigned) = match text.strip_prefix('-') {
        Some(unsigned) => (true, unsigned),
        None => (false, text),
    };
    let (whole, places) = match unsigned.split_once('.') {
        // "5." and ".5" are not numbers here: a point has digits both sides.
        Some((_, "")) => return None,
        Some((whole, places)) => (whole, places),
        None => (unsigned, ""),
    };
    let all_digits = |digits: &str| digits.bytes().all(|digit| digit.is_ascii_digit());
    // Three digits hold 360. More would only be zeros in front.
    if whole.is_empty() || whole.len() > 3 || !all_digits(whole) {
        return None;
    }
    if places.len() > ANGLE_PLACES || !all_digits(places) {
        return None;
    }
    let whole: i64 = whole.parse().ok()?;
    // "5" after the point is 500,000 millionths: the places are filled out
    // to six with zeros on the right.
    let part: i64 = format!("{places:0<width$}", width = ANGLE_PLACES)
        .parse()
        .ok()?;
    let millionths = whole * Angle::PER_DEGREE + part;
    if millionths > WIDEST_ANGLE {
        return None;
    }
    Some(Angle::from_microdegrees(if negative {
        -millionths
    } else {
        millionths
    }))
}

/// `text` as a TOML string in double quotes.
///
/// A quote and a backslash are escaped, as TOML requires. So is every
/// control character: a document's names hold none, but the path of a
/// project may, and what is written must stay on one line.
pub(crate) fn quoted(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            control if control.is_control() => {
                // Every control character is below U+00A0, so four digits
                // hold it.
                quoted.push_str(&format!("\\u{:04X}", u32::from(control)));
            }
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

/// Values in square brackets with commas between them, as TOML writes a
/// list on one line.
pub(crate) fn list(values: impl IntoIterator<Item = String>) -> String {
    let values: Vec<String> = values.into_iter().collect();
    format!("[{}]", values.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every word reads back to the value it was written for, and no two
    /// values share a word.
    #[test]
    fn every_word_reads_back_to_its_value() {
        for value in Units::ALL {
            assert_eq!(units::read(units::word(value)), Some(value));
        }
        for value in [
            SpeciesKind::Softwood,
            SpeciesKind::Hardwood,
            SpeciesKind::Panel,
        ] {
            assert_eq!(species_kind::read(species_kind::word(value)), Some(value));
        }
        for value in [
            Category::Board,
            Category::Dimension,
            Category::Timber,
            Category::Hardwood,
            Category::Sheet,
            Category::Other,
        ] {
            assert_eq!(category::read(category::word(value)), Some(value));
        }
        for value in [Grain::AlongLength, Grain::None] {
            assert_eq!(grain::read(grain::word(value)), Some(value));
        }
        for value in [Visibility::Shown, Visibility::Ghosted, Visibility::Hidden] {
            assert_eq!(visibility::read(visibility::word(value)), Some(value));
        }
        for value in Axis::ALL {
            assert_eq!(axis::read(axis::word(value)), Some(value));
        }
        for words in [
            units::WORDS,
            species_kind::WORDS,
            category::WORDS,
            grain::WORDS,
            visibility::WORDS,
            axis::WORDS,
            DIRECTIONS,
        ] {
            let mut distinct = words.to_vec();
            distinct.sort_unstable();
            distinct.dedup();
            assert_eq!(distinct.len(), words.len(), "{words:?}");
        }
    }

    /// The words are part of the file format: changing one here would make
    /// every saved file unreadable, so they are written out again.
    #[test]
    fn the_words_are_the_ones_the_format_fixes() {
        assert_eq!(
            units::WORDS,
            ["fractional-inches", "decimal-inches", "millimetres"]
        );
        assert_eq!(species_kind::WORDS, ["softwood", "hardwood", "panel"]);
        assert_eq!(
            category::WORDS,
            ["board", "dimension", "timber", "hardwood", "sheet", "other"]
        );
        assert_eq!(grain::WORDS, ["along-length", "none"]);
        assert_eq!(visibility::WORDS, ["shown", "ghosted", "hidden"]);
        assert_eq!(axis::WORDS, ["x", "y", "z"]);
        assert_eq!(units::word(Units::Millimetres), "millimetres");
        assert_eq!(grain::word(Grain::None), "none");
    }

    /// The words for a face and for a way of meeting come from `kerf-core`,
    /// and a file is made of them all the same: a change to one there would
    /// make every saved joint unreadable. So they are written out again
    /// here, where the file's tests are.
    #[test]
    fn the_words_for_faces_and_meetings_are_the_ones_the_format_fixes() {
        assert_eq!(FACES, ["right", "left", "front", "back", "top", "bottom"]);
        assert_eq!(ENDS, ["top", "bottom"]);
        assert_eq!(
            MEETINGS,
            ["butt", "corner", "cross", "splice", "edge-to-edge"]
        );
        for (face, word) in Face::ALL.into_iter().zip(FACES) {
            assert_eq!(face.word(), *word);
            assert_eq!(Face::from_word(word), Some(face));
        }
        for (arrangement, word) in Arrangement::ALL.into_iter().zip(MEETINGS) {
            assert_eq!(arrangement.word(), *word);
            assert_eq!(Arrangement::from_word(word), Some(arrangement));
        }
        assert_eq!(Face::from_word("Top"), None);
        assert_eq!(Arrangement::from_word("edge to edge"), None);
    }

    /// A key of letters without accents, digits, `-` and `_` stands bare.
    /// Any other is in double quotes, escaped as any text is.
    #[test]
    fn a_key_is_bare_where_toml_lets_it_be_and_quoted_where_not() {
        for bare in [
            "length",
            "shoulder-offset",
            "tail_angle",
            "Tenon2",
            "5",
            "-",
        ] {
            assert_eq!(key(bare), bare);
        }
        assert_eq!(key("shoulder offset"), "\"shoulder offset\"");
        assert_eq!(key("pins.count"), "\"pins.count\"");
        assert_eq!(key("say \"when\""), "\"say \\\"when\\\"\"");
        assert_eq!(key("\u{e9}paulement"), "\"\u{e9}paulement\"");
        // A document takes no empty key. Written bare it would be no key
        // at all, so it is quoted like any other that cannot stand bare.
        assert_eq!(key(""), "\"\"");
    }

    #[test]
    fn a_word_that_is_not_listed_is_no_value() {
        assert_eq!(units::read("inches"), None);
        assert_eq!(units::read("Millimetres"), None);
        assert_eq!(units::read(""), None);
        assert_eq!(axis::read("X"), None);
    }

    #[test]
    fn a_direction_is_a_sign_and_an_axis() {
        for word in DIRECTIONS {
            let direction = read_direction(word).unwrap();
            assert_eq!(direction_word(direction), *word);
        }
        assert_eq!(read_direction("+x"), Some(Direction::plus(Axis::X)));
        assert_eq!(read_direction("-z"), Some(Direction::minus(Axis::Z)));
        for word in ["x", "+", "", "++x", "+X", "+w", "x+", " +x", "\u{b1}x"] {
            assert_eq!(read_direction(word), None, "{word:?}");
        }
    }

    /// 217 is 13 x 16 + 9, so d9. 185 is 11 x 16 + 9, so b9. 138 is
    /// 8 x 16 + 10, so 8a. And 5 is written 05, with its zero.
    #[test]
    fn a_colour_is_six_digits_after_a_hash() {
        assert_eq!(colour_text(Colour::new(217, 185, 138)), "#d9b98a");
        assert_eq!(colour_text(Colour::new(0, 5, 255)), "#0005ff");
        assert_eq!(read_colour("#d9b98a"), Some(Colour::new(217, 185, 138)));
        assert_eq!(read_colour("#D9B98A"), Some(Colour::new(217, 185, 138)));
        assert_eq!(read_colour("#0005ff"), Some(Colour::new(0, 5, 255)));
        for text in [
            "d9b98a",
            "#d9b98",
            "#d9b98a0",
            "#d9b98g",
            "#+9+9+9",
            "# d9b98",
            "red",
            "",
            "#",
            "#\u{e9}9b98",
        ] {
            assert_eq!(read_colour(text), None, "{text:?}");
        }
    }

    /// 22.5 degrees is 22 x 1,000,000 + 500,000 = 22,500,000 millionths.
    /// 170 the other way is -170,000,000. One millionth is 0.000001, and
    /// 100,001 millionths is 0.100001: the zeros inside stay, the zeros at
    /// the end go.
    #[test]
    fn an_angle_is_written_in_degrees_with_no_more_places_than_it_needs() {
        let text = |millionths: i64| degrees_text(Angle::from_microdegrees(millionths));
        assert_eq!(text(22_500_000), "22.5");
        assert_eq!(text(-170_000_000), "-170");
        assert_eq!(text(180_000_000), "180");
        assert_eq!(text(1), "0.000001");
        assert_eq!(text(-1), "-0.000001");
        assert_eq!(text(100_001), "0.100001");
        assert_eq!(text(45_000_000), "45");
        assert_eq!(text(-125_000), "-0.125");
        assert_eq!(text(30_050_000), "30.05");
    }

    /// "22.5" is 22 whole degrees and 5 in the first place after the point:
    /// 22,000,000 + 500,000. "0.125" is 125,000. "0.000001" is 1. "-30.05"
    /// is -(30,000,000 + 50,000).
    #[test]
    fn an_angle_is_read_exactly() {
        let millionths = |text: &str| read_degrees(text).map(Angle::microdegrees);
        assert_eq!(millionths("22.5"), Some(22_500_000));
        assert_eq!(millionths("0.125"), Some(125_000));
        assert_eq!(millionths("0.000001"), Some(1));
        assert_eq!(millionths("-30.05"), Some(-30_050_000));
        assert_eq!(millionths("45"), Some(45_000_000));
        assert_eq!(millionths("180"), Some(180_000_000));
        assert_eq!(millionths("0"), Some(0));
        assert_eq!(millionths("-0"), Some(0));
        assert_eq!(millionths("22.500000"), Some(22_500_000));
        assert_eq!(millionths("007"), Some(7_000_000));
    }

    /// An angle past half a turn is the same turn the short way round, as
    /// `kerf_core::Angle` keeps it: 270 is -90, -180 is 180, and a whole
    /// turn either way is no turn.
    #[test]
    fn an_angle_past_half_a_turn_is_taken_the_short_way() {
        let millionths = |text: &str| read_degrees(text).map(Angle::microdegrees);
        assert_eq!(millionths("270"), Some(-90_000_000));
        assert_eq!(millionths("-180"), Some(180_000_000));
        assert_eq!(millionths("360"), Some(0));
        assert_eq!(millionths("-360"), Some(0));
        assert_eq!(millionths("359.999999"), Some(-1));
    }

    #[test]
    fn what_is_not_a_plain_decimal_of_degrees_is_no_angle() {
        for text in [
            "",
            "-",
            ".",
            ".5",
            "5.",
            "+5",
            "--5",
            "1e2",
            "22,5",
            "22.5.1",
            " 22.5",
            "22.5 ",
            "22.5\u{b0}",
            "0x10",
            "1_0",
            "ten",
            // Seven places: finer than a millionth of a degree.
            "0.0000001",
            "0.5000000",
            // More than a whole turn.
            "360.000001",
            "-360.000001",
            "361",
            "720",
            "1000",
            // More digits than any number type holds.
            "99999999999999999999999999999999999999999",
            "0.99999999999999999999999999999999999999999",
        ] {
            assert_eq!(read_degrees(text), None, "{text:?}");
        }
    }

    /// Every angle there is on a coarse grid, and the ones around each
    /// quarter turn, read back to themselves.
    #[test]
    fn what_is_written_for_an_angle_reads_back() {
        let mut samples: Vec<i64> = (-180_000_000..=180_000_000).step_by(1_234_567).collect();
        for quarter in [-180_000_000_i64, -90_000_000, 0, 90_000_000, 180_000_000] {
            samples.extend([quarter - 1, quarter, quarter + 1]);
        }
        for millionths in samples {
            let angle = Angle::from_microdegrees(millionths);
            let text = degrees_text(angle);
            assert_eq!(read_degrees(&text), Some(angle), "{millionths} as {text}");
        }
    }

    #[test]
    fn text_is_quoted_with_its_quotes_and_backslashes_escaped() {
        assert_eq!(quoted("Leg"), "\"Leg\"");
        assert_eq!(quoted(""), "\"\"");
        assert_eq!(quoted("2\" dowel"), "\"2\\\" dowel\"");
        assert_eq!(quoted("C:\\wood"), "\"C:\\\\wood\"");
        assert_eq!(quoted("ch\u{ea}ne"), "\"ch\u{ea}ne\"");
        // A line break is U+000A, a tab U+0009, and delete U+007F.
        assert_eq!(quoted("a\nb\tc\u{7f}"), "\"a\\u000Ab\\u0009c\\u007F\"");
    }

    #[test]
    fn a_list_is_written_on_one_line() {
        assert_eq!(list([]), "[]");
        assert_eq!(list(["1".to_owned()]), "[1]");
        assert_eq!(list(["1".to_owned(), "2".to_owned()]), "[1, 2]");
    }
}
