// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Reading a length field, case by case. Every expected number is worked
//! out by hand in the comment beside it, from 1 in = 25,400,000 nm and
//! 1 mm = 1,000,000 nm.

use super::*;

/// The nanometres `text` reads as, which must be exact.
fn exact(text: &str, units: Units) -> i64 {
    let held = read(text, units).unwrap_or_else(|error| panic!("{text:?}: {error}"));
    assert!(held.exact, "{text:?} was rounded");
    held.length.nm()
}

/// The nanometres `text` reads as, which must have been rounded.
fn rounded(text: &str, units: Units) -> i64 {
    let held = read(text, units).unwrap_or_else(|error| panic!("{text:?}: {error}"));
    assert!(!held.exact, "{text:?} was not rounded");
    held.length.nm()
}

/// In a project that shows inches.
fn inches(text: &str) -> i64 {
    exact(text, Units::FractionalInches)
}

/// In a project that shows millimetres.
fn millimetres(text: &str) -> i64 {
    exact(text, Units::Millimetres)
}

/// Why `text` is refused, in a project that shows inches.
fn error(text: &str) -> EntryError {
    read(text, Units::FractionalInches).unwrap_err()
}

/// 28 in = 28 x 25,400,000 = 711,200,000 nm. 28 mm = 28,000,000 nm.
#[test]
fn a_number_with_no_unit_is_in_the_projects_units() {
    assert_eq!(exact("28", Units::FractionalInches), 711_200_000);
    assert_eq!(exact("28", Units::DecimalInches), 711_200_000);
    assert_eq!(exact("28", Units::Millimetres), 28_000_000);
    // An answer worked out from plain numbers is in them too:
    // 96/3 - 1/8 = 31.875, as inches or as millimetres.
    assert_eq!(inches("96/3 - 1/8"), 809_625_000);
    assert_eq!(millimetres("96/3 - 1/8"), 31_875_000);
}

/// 724 mm = 724,000,000 nm. 28.5 in = 711,200,000 + 12,700,000 =
/// 723,900,000 nm.
#[test]
fn a_typed_unit_wins_over_the_projects() {
    for units in Units::ALL {
        assert_eq!(exact("724mm", units), 724_000_000);
        assert_eq!(exact("724 mm", units), 724_000_000);
        assert_eq!(exact("28.5\"", units), 723_900_000);
        assert_eq!(exact("28.5 \"", units), 723_900_000);
    }
}

/// 2 in = 50,800,000 nm. 3 ft = 36 in = 914,400,000 nm.
/// 25 mm = 2.5 cm = 0.025 m = 25,000,000 nm. 1.2 m = 1,200,000,000 nm.
#[test]
fn every_unit_is_read_by_every_spelling_with_or_without_a_space() {
    for units in Units::ALL {
        for text in [
            "2 in", "2in", "2 inch", "2 inches", "2\"", "2 \"", "2 IN", "2 Inches",
        ] {
            assert_eq!(exact(text, units), 50_800_000, "{text}");
        }
        for text in ["3 ft", "3ft", "3 foot", "3 feet", "3'", "3 '", "3 FT"] {
            assert_eq!(exact(text, units), 914_400_000, "{text}");
        }
        for text in [
            "25 mm", "25mm", "2.5 cm", "2.5cm", "0.025 m", ".025m", "25 MM",
        ] {
            assert_eq!(exact(text, units), 25_000_000, "{text}");
        }
        assert_eq!(exact("1.2 m", units), 1_200_000_000);
    }
}

/// In inches: 28 = 711,200,000 nm. 28.5 and 28 1/2 = 723,900,000.
/// .5 and 1/2 = 12,700,000. 5/4 = 25,400,000 + 6,350,000 = 31,750,000.
/// 5 = 127,000,000. 7 = 177,800,000.
#[test]
fn numbers_are_whole_decimal_a_fraction_or_a_whole_number_and_a_fraction() {
    assert_eq!(inches("28"), 711_200_000);
    assert_eq!(inches("28.5"), 723_900_000);
    assert_eq!(inches("28.50"), 723_900_000);
    assert_eq!(inches(".5"), 12_700_000);
    assert_eq!(inches("1/2"), 12_700_000);
    assert_eq!(inches("28 1/2"), 723_900_000);
    assert_eq!(inches("28   1/2"), 723_900_000);
    assert_eq!(inches("5/4"), 31_750_000);
    assert_eq!(inches("5."), 127_000_000);
    assert_eq!(inches("007"), 177_800_000);
    assert_eq!(inches("0"), 0);
    assert_eq!(inches("64/64"), 25_400_000);
    assert_eq!(inches("  28 1/2  "), 723_900_000);

    assert_eq!(millimetres("28.5"), 28_500_000);
    assert_eq!(millimetres("28 1/2"), 28_500_000);
    assert_eq!(millimetres(".5"), 500_000);
}

/// A fraction that stands alone may be one or more: lumber is named 5/4.
/// 11/2 is 5 1/2, 127,000,000 + 12,700,000 = 139,700,000 nm, which may not
/// be what was meant, so a field shows the value back (ADR 0011).
///
/// With the sign written, such a fraction adds like any number: 1 + 3/2 is
/// 2 1/2 in = 50,800,000 + 12,700,000 = 63,500,000 nm. And 3 divided by 3/2
/// is 2 in = 50,800,000 nm.
#[test]
fn a_fraction_of_one_or_more_alone_is_read_as_it_stands() {
    assert_eq!(inches("11/2"), 139_700_000);
    assert_eq!(inches("4/4"), 25_400_000);
    assert_eq!(inches("5/4"), 31_750_000);
    assert_eq!(inches("1 + 3/2"), 63_500_000);
    assert_eq!(inches("1 + 11/2"), 165_100_000);
    assert_eq!(inches("3 / 3/2"), 50_800_000);
    assert_eq!(inches("3/2 + 1"), 63_500_000);
}

/// Straight after a whole number, a fraction of one or more is refused.
/// Until the code review of milestone 1, `1 3/2` was read as 1 and 3/2,
/// which is 2 1/2 in, and `1 11/2` as 6 1/2 in. Nobody writes a size that
/// way on purpose: it is almost always a slip for `1 1/2`, `1 3/4` or the
/// like, and a part cut 2 1/2 in for 1 1/2 in is wood lost. A whole number
/// and a fraction are one number only where the fraction is less than one.
///
/// The message says what to type for the amount the old reading gave, in
/// the two ways there are: as it is usually written, and as a sum.
///
/// - 1 and 3/2: 3/2 is 1 and 1/2, so 2 1/2.
/// - 1 and 11/2: 11/2 is 5 and 1/2, so 6 1/2.
/// - 10 and 3/3: 3/3 is 1, so 11. 2 and 8/4: 8/4 is 2, so 4.
/// - 1 and 6/4: 6/4 is 1 and 2/4, and 2/4 is 1/2 in lowest terms: 2 1/2.
/// - 0 and 3/2: 1 1/2. 007 and 9/8: 9/8 is 1 and 1/8, so 8 1/8.
#[test]
fn a_fraction_of_one_or_more_after_a_whole_number_is_refused_with_what_to_type() {
    let slip = |text: &str, whole: &str, fraction: &str, usual: &str, sum: &str| {
        EntryError::FractionOfOneOrMore {
            text: text.to_owned(),
            whole: whole.to_owned(),
            fraction: fraction.to_owned(),
            usual: usual.to_owned(),
            sum: sum.to_owned(),
        }
    };
    assert_eq!(
        error("1 3/2"),
        slip("1 3/2", "1", "3/2", "2 1/2", "1 + 3/2")
    );
    assert_eq!(
        error("1 11/2"),
        slip("1 11/2", "1", "11/2", "6 1/2", "1 + 11/2")
    );
    assert_eq!(
        error("10 3/3"),
        slip("10 3/3", "10", "3/3", "11", "10 + 3/3")
    );
    assert_eq!(error("2 8/4"), slip("2 8/4", "2", "8/4", "4", "2 + 8/4"));
    assert_eq!(
        error("1 6/4"),
        slip("1 6/4", "1", "6/4", "2 1/2", "1 + 6/4")
    );
    assert_eq!(
        error("0 3/2"),
        slip("0 3/2", "0", "3/2", "1 1/2", "0 + 3/2")
    );
    assert_eq!(
        error("007 9/8"),
        slip("007 9/8", "007", "9/8", "8 1/8", "007 + 9/8")
    );
    // However many spaces stand between the two.
    assert_eq!(
        error("1   3/2"),
        slip("1   3/2", "1", "3/2", "2 1/2", "1 + 3/2")
    );

    // Inside a longer sum, in brackets and after a minus sign, it is the
    // same slip, and the message is about the two numbers themselves.
    for text in ["5 + 1 3/2", "(1 3/2) * 2", "-1 3/2", "2 * 1 3/2 - 1"] {
        assert_eq!(
            error(text),
            slip(text, "1", "3/2", "2 1/2", "1 + 3/2"),
            "{text}"
        );
    }

    // A unit that follows belongs to the whole of it, so what to type
    // carries the unit, as it was typed, on every number. A bare `1 + 3/2
    // in` would be 1 of the project's units and 3/2 in.
    assert_eq!(
        error("1 3/2\""),
        slip("1 3/2\"", "1", "3/2", "2 1/2\"", "1\" + 3/2\"")
    );
    assert_eq!(
        error("1 3/2 in"),
        slip("1 3/2 in", "1", "3/2", "2 1/2 in", "1 in + 3/2 in")
    );
    assert_eq!(
        error("1 3/2mm + 4"),
        slip("1 3/2mm + 4", "1", "3/2", "2 1/2mm", "1mm + 3/2mm")
    );
    // The inches after feet are inches, with the mark or without it.
    assert_eq!(
        error("2' 1 3/2\""),
        slip("2' 1 3/2\"", "1", "3/2", "2 1/2\"", "1\" + 3/2\"")
    );
    assert_eq!(
        error("2' 1 3/2"),
        slip("2' 1 3/2", "1", "3/2", "2 1/2\"", "1\" + 3/2\"")
    );

    // Whatever the project's units.
    for units in Units::ALL {
        assert_eq!(
            read("1 3/2", units),
            Err(slip("1 3/2", "1", "3/2", "2 1/2", "1 + 3/2"))
        );
    }

    assert_eq!(
        error("1 3/2").to_string(),
        "\u{201c}1 3/2\u{201d} has a fraction of one or more after a whole number, which is \
         usually a slip: for 1 and 3/2 write \u{201c}2 1/2\u{201d}, or \u{201c}1 + 3/2\u{201d}"
    );
    assert_eq!(
        error("2' 1 3/2").to_string(),
        "\u{201c}2' 1 3/2\u{201d} has a fraction of one or more after a whole number, which is \
         usually a slip: for 1 and 3/2 write \u{201c}2 1/2\"\u{201d}, or \u{201c}1\" + \
         3/2\"\u{201d}"
    );

    // What the message says to type reads, each way as the same amount:
    // 2 1/2 in = 63,500,000 nm, in an inch project and in a millimetre one.
    assert_eq!(inches("2 1/2"), 63_500_000);
    assert_eq!(inches("1 + 3/2"), 63_500_000);
    for typed in ["2 1/2\"", "1\" + 3/2\"", "2 1/2 in", "1 in + 3/2 in"] {
        assert_eq!(millimetres(typed), 63_500_000, "{typed}");
    }
    // 2 ft is 609,600,000 nm, and with 2 1/2 in, 673,100,000.
    for typed in ["2' 2 1/2\"", "2' 1\" + 3/2\""] {
        assert_eq!(millimetres(typed), 673_100_000, "{typed}");
    }

    // A fraction less than one after a whole number is the usual way to
    // write a size and reads as before. 1 15/16 in = 31 sixteenths =
    // 31 x 1,587,500 = 49,212,500 nm.
    assert_eq!(inches("1 15/16"), 49_212_500);
    assert_eq!(inches("1 0/2"), 25_400_000);
    // A fraction over nothing is still refused for that.
    assert_eq!(
        error("1 3/0"),
        EntryError::DivisionByZero("1 3/0".to_owned())
    );
}

/// 2 ft 4 1/2 in = 24 + 4 1/2 = 28 1/2 in = 723,900,000 nm.
/// 2 ft 4 in = 28 in = 711,200,000 nm. 2 ft = 24 in = 609,600,000 nm.
#[test]
fn feet_and_then_inches_are_one_length() {
    for units in Units::ALL {
        assert_eq!(exact("2' 4 1/2\"", units), 723_900_000);
        assert_eq!(exact("2'4\"", units), 711_200_000);
        assert_eq!(exact("2 ft 4 1/2 in", units), 723_900_000);
        assert_eq!(exact("2'-4 1/2\"", units), 723_900_000);
        assert_eq!(exact("2'", units), 609_600_000);
        // The inch mark may be left off: after feet come inches, also in a
        // project that shows millimetres.
        assert_eq!(exact("2' 4", units), 711_200_000);
        assert_eq!(exact("2'4 1/2", units), 723_900_000);
    }
    assert_eq!(inches("2 ft 4.5 in"), 723_900_000);
    assert_eq!(inches("2 feet 4 inches"), 711_200_000);
    assert_eq!(inches("2'-4\""), 711_200_000);
    assert_eq!(inches("2' 0\""), 609_600_000);
    // 12 1/2 in = 304,800,000 + 12,700,000.
    assert_eq!(inches("1' 1/2\""), 317_500_000);
    assert_eq!(inches("1'-1/2\""), 317_500_000);
    // Inches past twelve are added as they stand: 24 + 14 = 38 in =
    // 38 x 25,400,000.
    assert_eq!(inches("2' 14\""), 965_200_000);
    // 2.5 ft = 30 in = 762,000,000 nm.
    assert_eq!(inches("2.5'"), 762_000_000);
    // The whole of it is below zero.
    assert_eq!(inches("-2' 4 1/2\""), -723_900_000);
}

/// Feet and inches take part in arithmetic as one length.
#[test]
fn feet_and_inches_can_be_added_to_and_multiplied() {
    // 28 in + 1/2 in.
    assert_eq!(inches("2' 4\" + 1/2"), 723_900_000);
    // 28 in twice: 56 x 25,400,000.
    assert_eq!(inches("2' 4 * 2"), 1_422_400_000);
    // With a space on both sides the hyphen is a minus: 24 - 4 = 20 in =
    // 508,000,000 nm.
    assert_eq!(inches("2' - 4\""), 508_000_000);
    // 96 - 28 = 68 in = 68 x 25,400,000.
    assert_eq!(inches("8' - 2' 4\""), 1_727_200_000);
}

/// What follows feet has to be inches, and only the foot mark takes a
/// hyphen after it.
#[test]
fn feet_followed_by_anything_but_inches_are_not_joined() {
    for (text, rest) in [
        ("2' 4mm", "4mm"),
        ("2' 4'", "4'"),
        ("2' 4\" 1/2", "1/2"),
        ("2 ft 4 ft", "4 ft"),
    ] {
        assert_eq!(
            error(text),
            EntryError::LeftOver {
                text: text.to_owned(),
                rest: rest.to_owned(),
            },
            "{text}"
        );
    }
    for text in ["2 ft-4 in", "2' -4\"", "2'- 4\"", "2'-4mm", "2'-4'"] {
        assert_eq!(
            error(text),
            EntryError::MinusNeedsSpaces(text.to_owned()),
            "{text}"
        );
    }
}

/// The SPEC's example: 96/3 - 1/8 = 32 - 1/8 = 31 7/8 in. 31 in =
/// 787,400,000 nm and 7/8 in = 22,225,000 nm: 809,625,000 nm.
#[test]
fn arithmetic_is_plus_minus_times_and_divide() {
    assert_eq!(inches("96/3 - 1/8"), 809_625_000);
    assert_eq!(inches("96 / 3 - 1 / 8"), 809_625_000);
    // 3 in = 76,200,000 nm. Only the minus needs its spaces.
    assert_eq!(inches("1 + 2"), 76_200_000);
    assert_eq!(inches("1+2"), 76_200_000);
    // 6 in = 152,400,000 nm.
    assert_eq!(inches("2 * 3"), 152_400_000);
    assert_eq!(inches("2*3"), 152_400_000);
    // 3 1/2 in = 88,900,000 nm.
    assert_eq!(inches("7 / 2"), 88_900_000);
    // 32 in = 812,800,000 nm.
    assert_eq!(inches("96/3"), 812_800_000);
    // 1/2 + 1/4 + 1/8 = 7/8 in.
    assert_eq!(inches("1/2 + 1/4 + 1/8"), 22_225_000);
}

#[test]
fn times_and_divide_come_first_and_equals_go_left_to_right() {
    // 1 + 6 = 7 in = 177,800,000 nm.
    assert_eq!(inches("1 + 2 * 3"), 177_800_000);
    // 10 - 6 = 4 in = 101,600,000 nm.
    assert_eq!(inches("10 - 2 * 3"), 101_600_000);
    // (10 - 2) - 3 = 5 in = 127,000,000 nm, not 10 - (2 - 3) = 11.
    assert_eq!(inches("10 - 2 - 3"), 127_000_000);
    // (24 / 2) / 3 = 4 in, not 24 / (2 / 3) = 36.
    assert_eq!(inches("24 / 2 / 3"), 101_600_000);
    // (8 / 2) * 3 = 12 in = 304,800,000 nm.
    assert_eq!(inches("8 / 2 * 3"), 304_800_000);
}

#[test]
fn brackets_are_worked_out_first() {
    // 3 x 3 = 9 in = 228,600,000 nm.
    assert_eq!(inches("(1 + 2) * 3"), 228_600_000);
    // 2 x (3 + 3) = 12 in = 304,800,000 nm.
    assert_eq!(inches("2 * (3 + (4 - 1))"), 304_800_000);
    assert_eq!(inches("(28 1/2)"), 723_900_000);
    assert_eq!(inches("((2))"), 50_800_000);
    assert_eq!(inches("( 2 )"), 50_800_000);
}

/// A fraction with no spaces is one number, as it must be for `28 1/2` to
/// be twenty-eight and a half.
#[test]
fn a_fraction_written_tight_is_one_number() {
    // Three divided by a half is 6 in = 152,400,000 nm; read as
    // (3 / 1) / 2 it would be 1 1/2.
    assert_eq!(inches("3 / 1/2"), 152_400_000);
    // Twice 28 1/2 is 57 in = 57 x 25,400,000.
    assert_eq!(inches("2 * 28 1/2"), 1_447_800_000);
    // (1/2) / 4 = 1/8 in = 3,175,000 nm.
    assert_eq!(inches("1/2/4"), 3_175_000);
    // With a point below the stroke it is a division: 1 / 2.5 = 0.4 in =
    // 10,160,000 nm.
    assert_eq!(inches("1/2.5"), 10_160_000);
}

/// 5 in = 127,000,000 nm. 1 1/2 in = 38,100,000 nm.
#[test]
fn a_minus_before_a_number_or_a_bracket_makes_it_negative() {
    assert_eq!(inches("-5"), -127_000_000);
    assert_eq!(inches("(-5)"), -127_000_000);
    assert_eq!(inches("- 5"), -127_000_000);
    assert_eq!(inches("-1 1/2"), -38_100_000);
    assert_eq!(inches("-1/2"), -12_700_000);
    assert_eq!(inches("-(1 + 2)"), -76_200_000);
    assert_eq!(inches("-0"), 0);
    assert_eq!(millimetres("-5"), -5_000_000);
    assert_eq!(inches("-724mm"), -724_000_000);
    // After a sign: 3 x -2 = -6 in, 5 - -3 = 8 in = 203,200,000 nm,
    // -5 + 8 = 3 in.
    assert_eq!(inches("3 * -2"), -152_400_000);
    assert_eq!(inches("5 - -3"), 203_200_000);
    assert_eq!(inches("-5 + 8"), 76_200_000);
}

/// ADR 0011: 3 less 1/2 is 2 1/2 in = 63,500,000 nm, and that reading
/// needs its spaces.
#[test]
fn subtraction_needs_a_space_on_both_sides() {
    assert_eq!(inches("3 - 1/2"), 63_500_000);
    assert_eq!(inches("3  -  1/2"), 63_500_000);
    for text in [
        "5-3",
        "5 -3",
        "5- 3",
        "5-",
        "3 -1/2",
        "3- 1/2",
        "3-1",
        "3-1.5",
        "3-1 /2",
        "3.5-1/2",
        "1/3-1/2",
        "1 1/2-1/4",
        "3\"-1/2",
        "3in-1/2",
        "(3)-1/2",
        "-5-3",
    ] {
        assert_eq!(
            error(text),
            EntryError::MinusNeedsSpaces(text.to_owned()),
            "{text}"
        );
    }
}

/// Lumber is written `3-1/2` for three and a half. Kerf does not pick.
#[test]
fn a_hyphen_between_a_whole_number_and_a_fraction_is_refused_with_both_readings() {
    let ambiguous = |text: &str, whole: &str, fraction: &str| EntryError::AmbiguousHyphen {
        text: text.to_owned(),
        whole: whole.to_owned(),
        fraction: fraction.to_owned(),
    };
    assert_eq!(error("3-1/2"), ambiguous("3-1/2", "3", "1/2"));
    assert_eq!(error("3-1/2\""), ambiguous("3-1/2\"", "3", "1/2"));
    assert_eq!(error("28-1/2 in"), ambiguous("28-1/2 in", "28", "1/2"));
    assert_eq!(error("10-3/4 + 1"), ambiguous("10-3/4 + 1", "10", "3/4"));
    assert_eq!(error("-3-1/2"), ambiguous("-3-1/2", "3", "1/2"));
    assert_eq!(error("(3-1/2)"), ambiguous("(3-1/2)", "3", "1/2"));
    assert_eq!(error("5 * 3-1/2"), ambiguous("5 * 3-1/2", "3", "1/2"));
    // The inches after feet are a whole number too.
    assert_eq!(error("2' 3-1/2\""), ambiguous("2' 3-1/2\"", "3", "1/2"));
    for units in Units::ALL {
        assert_eq!(read("3-1/2", units), Err(ambiguous("3-1/2", "3", "1/2")));
    }

    assert_eq!(
        error("3-1/2").to_string(),
        "\u{201c}3-1/2\u{201d} can be read two ways: write \u{201c}3 1/2\u{201d} for 3 and \
         1/2, or \u{201c}3 - 1/2\u{201d} to take 1/2 from 3"
    );
    // Each way of writing it that the message gives is read: 3 1/2 in =
    // 88,900,000 nm and 2 1/2 in = 63,500,000 nm.
    assert_eq!(inches("3 1/2"), 88_900_000);
    assert_eq!(inches("3 - 1/2"), 63_500_000);
}

/// 3 1/2 in twice is 7 in = 177,800,000 nm. Half of 724 mm is 362 mm.
#[test]
fn a_length_may_be_multiplied_or_divided_by_a_plain_number() {
    assert_eq!(inches("3 1/2\" * 2"), 177_800_000);
    assert_eq!(inches("2 * 3 1/2\""), 177_800_000);
    assert_eq!(inches("724mm / 2"), 362_000_000);
    // 1 ft / 8 = 1 1/2 in = 38,100,000 nm.
    assert_eq!(inches("1' / 8"), 38_100_000);
    // Plain numbers in brackets stay plain: 5 x 5 mm = 25 mm.
    assert_eq!(inches("(2 + 3) * 5mm"), 25_000_000);
    // Half an inch, written tight, and then its unit.
    assert_eq!(inches("1/2\""), 12_700_000);
    assert_eq!(millimetres("1/2\""), 12_700_000);
}

#[test]
fn two_lengths_cannot_be_multiplied_and_nothing_is_divided_by_a_length() {
    for text in [
        "2 in * 3 in",
        "2\" * 3mm",
        "(1 + 1mm) * (1 + 1mm)",
        "2mm * 3 * 4mm",
    ] {
        assert_eq!(
            error(text),
            EntryError::LengthTimesLength(text.to_owned()),
            "{text}"
        );
    }
    for text in [
        "6 in / 2 in",
        "6 / 2 in",
        // With spaces the stroke is a division, and the unit belongs to the
        // 2 alone.
        "1 / 2\"",
        "5 / 0mm",
        "6mm / (1 + 1mm)",
    ] {
        assert_eq!(
            error(text),
            EntryError::DividedByLength(text.to_owned()),
            "{text}"
        );
    }
}

/// 10 in = 254,000,000 nm and 5 mm = 5,000,000 nm: 259,000,000 nm.
#[test]
fn a_plain_number_added_to_a_length_is_in_the_projects_units() {
    assert_eq!(inches("10 + 5mm"), 259_000_000);
    assert_eq!(inches("5mm + 10"), 259_000_000);
    assert_eq!(exact("10 + 5mm", Units::DecimalInches), 259_000_000);
    // 10 mm + 5 mm.
    assert_eq!(millimetres("10 + 5mm"), 15_000_000);
    // 254,000,000 - 5,000,000.
    assert_eq!(inches("10 - 5mm"), 249_000_000);
    // (10 in + 5 mm) x 2.
    assert_eq!(inches("(10 + 5mm) * 2"), 518_000_000);
    // 2 x 3 mm = 6 mm, and 1 in: 6,000,000 + 25,400,000.
    assert_eq!(inches("2 * 3mm + 1"), 31_400_000);
}

/// 1 ft = 304,800,000 nm, 1 in = 25,400,000, 1 cm = 10,000,000,
/// 1 mm = 1,000,000 and 1 m = 1,000,000,000: 1,341,200,000 nm in all.
#[test]
fn lengths_in_different_units_add() {
    for units in Units::ALL {
        assert_eq!(
            exact("1 ft + 1 in + 1 cm + 1 mm + 1 m", units),
            1_341_200_000
        );
        assert_eq!(exact("1\" + 1mm", units), 26_400_000);
        assert_eq!(exact("1 m - 1 mm", units), 999_000_000);
    }
}

/// What `show` writes before a rounded length. 1.588 mm = 1,588,000 nm.
#[test]
fn a_tilde_in_front_is_passed_over() {
    assert_eq!(inches("~28 1/2\""), 723_900_000);
    assert_eq!(inches("~ 1.588 mm"), 1_588_000);
    assert_eq!(inches("  ~3/4\"  "), 19_050_000);
    assert_eq!(inches("~-5"), -127_000_000);
    // Only in front, and only one.
    for text in ["~~5", "5~", "5 + ~3", "- ~5"] {
        assert_eq!(
            error(text),
            EntryError::UnknownCharacter {
                text: text.to_owned(),
                found: '~',
            },
            "{text}"
        );
    }
}

#[test]
fn an_answer_between_two_nanometres_is_rounded_once_and_said_to_be() {
    // 100/3 in = 2,540,000,000 / 3 nm = 846,666,666 and 2/3.
    assert_eq!(
        read("100/3", Units::FractionalInches),
        Ok(Read {
            length: Length::from_nm(846_666_667),
            exact: false,
        })
    );
    assert_eq!(rounded("100/3", Units::DecimalInches), 846_666_667);
    // 100/3 mm = 33,333,333 and 1/3 nm.
    assert_eq!(rounded("100/3", Units::Millimetres), 33_333_333);
    // 1/7 in = 25,400,000 / 7 = 3,628,571 and 3/7.
    assert_eq!(rounded("1/7", Units::FractionalInches), 3_628_571);
    assert_eq!(rounded("1/3 mm", Units::FractionalInches), 333_333);
    assert_eq!(rounded("2/3 mm", Units::FractionalInches), 666_667);
    assert_eq!(rounded("-2/3 mm", Units::FractionalInches), -666_667);
}

#[test]
fn half_a_nanometre_rounds_away_from_zero() {
    // 1/128 in = 25,400,000 / 128 = 198,437.5 nm.
    assert_eq!(rounded("1/128", Units::FractionalInches), 198_438);
    assert_eq!(rounded("-1/128", Units::FractionalInches), -198_438);
    // 0.0000005 mm is half a nanometre, and 0.0000015 mm one and a half.
    assert_eq!(rounded("0.0000005 mm", Units::Millimetres), 1);
    assert_eq!(rounded("-0.0000005 mm", Units::Millimetres), -1);
    assert_eq!(rounded("0.0000015 mm", Units::Millimetres), 2);
    assert_eq!(rounded("0.0000004 mm", Units::Millimetres), 0);
    assert_eq!(rounded("-0.0000004 mm", Units::Millimetres), 0);
}

/// The fractions are exact all the way, so thirds that add up to a whole
/// are a whole, with nothing rounded on the way.
#[test]
fn nothing_is_rounded_before_the_end() {
    // 1 in = 25,400,000 nm. 100 in = 2,540,000,000 nm.
    assert_eq!(inches("1/3 + 2/3"), 25_400_000);
    assert_eq!(inches("100/3 * 3"), 2_540_000_000);
    assert_eq!(
        inches("1/7 + 1/7 + 1/7 + 1/7 + 1/7 + 1/7 + 1/7"),
        25_400_000
    );
    // 1/64 in = 396,875 nm, on the grid.
    assert_eq!(inches("1/64"), 396_875);
    // A third of 3 mm.
    assert_eq!(inches("3mm / 3"), 1_000_000);
}

#[test]
fn empty_text_is_refused() {
    for text in ["", "   ", "\t\n", "~", " ~ "] {
        assert_eq!(error(text), EntryError::Empty, "{text:?}");
    }
}

#[test]
fn an_unknown_unit_is_refused_by_name() {
    assert_eq!(
        error("28 yd"),
        EntryError::UnknownUnit {
            text: "28 yd".to_owned(),
            unit: "yd".to_owned(),
        }
    );
    // The text is shown back without the spaces round it.
    assert_eq!(
        error("  5 x 3 "),
        EntryError::UnknownUnit {
            text: "5 x 3".to_owned(),
            unit: "x".to_owned(),
        }
    );
}

#[test]
fn division_by_zero_is_refused() {
    for text in [
        "5/0",
        "5 / 0",
        "5 / 0.0",
        "1 / (2 - 2)",
        "28 1/0",
        "5mm / 0",
        "2' 1/0\"",
        "0/0",
        "1 / (1/2 - 2/4)",
    ] {
        assert_eq!(
            error(text),
            EntryError::DivisionByZero(text.to_owned()),
            "{text}"
        );
    }
    // Nothing divided by something is nothing.
    assert_eq!(inches("0/5"), 0);
}

/// The highest length is 9,223,372,036,854,775,807 nm, which in millimetres
/// has its point six places in. The lowest is one further from zero.
#[test]
fn an_answer_too_large_for_64_bits_of_nanometres_is_refused() {
    assert_eq!(millimetres("9223372036854.775807 mm"), i64::MAX);
    assert_eq!(millimetres("-9223372036854.775808 mm"), i64::MIN);
    for text in [
        "9223372036854.775808 mm",
        "-9223372036854.775809 mm",
        // Half a nanometre past the end rounds away from zero and out.
        "9223372036854.7758075 mm",
        "-9223372036854.7758085 mm",
        // 4 x 10^11 in = 1.016 x 10^19 nm, past 9.22 x 10^18.
        "400000000000",
        // The largest number that can be typed, in the largest unit.
        "999999999999999999999999 m",
        "9223372036854775807 * 2 mm",
        "9223372036854.775807 mm + 0.000001 mm",
    ] {
        assert_eq!(error(text), EntryError::TooLarge(text.to_owned()), "{text}");
    }
    // 0.4 nm past the end rounds back inside it.
    assert_eq!(
        rounded("9223372036854.7758074 mm", Units::Millimetres),
        i64::MAX
    );
    assert_eq!(
        rounded("-9223372036854.7758084 mm", Units::Millimetres),
        i64::MIN
    );
    // The number that is too many inches is not too many millimetres:
    // 4 x 10^11 mm = 4 x 10^17 nm.
    assert_eq!(millimetres("400000000000"), 400_000_000_000_000_000);
}

/// 128 bits hold about 1.7 x 10^38. Two numbers of 24 digits multiply to
/// about 10^48, above the line or below it.
#[test]
fn a_step_too_large_or_too_fine_for_the_arithmetic_is_refused() {
    for text in [
        "999999999999999999999999 * 999999999999999999999999",
        // Two fractions that share no factor below the line: next-door
        // numbers never do.
        "1/999999999999999999999999 + 1/999999999999999999999998",
        "1/999999999999999999999999 / 999999999999999999999998",
    ] {
        assert_eq!(
            error(text),
            EntryError::ArithmeticOverflow(text.to_owned()),
            "{text}"
        );
    }
}

#[test]
fn unbalanced_brackets_are_refused() {
    for text in ["(3 + 4", "((3)", "2 * (3 + 4", "(2 * (3 + 4)"] {
        assert_eq!(
            error(text),
            EntryError::UnclosedBracket(text.to_owned()),
            "{text}"
        );
    }
    for text in ["3 + 4)", "(3))", "3 ) 4"] {
        assert_eq!(
            error(text),
            EntryError::UnopenedBracket(text.to_owned()),
            "{text}"
        );
    }
}

/// Sixteen brackets deep is read: 1 in = 25,400,000 nm. Seventeen is not,
/// whether or not they are ever closed.
#[test]
fn brackets_go_sixteen_deep_and_no_deeper() {
    let nested = |depth: usize| format!("{}1{}", "(".repeat(depth), ")".repeat(depth));
    assert_eq!(inches(&nested(16)), 25_400_000);
    assert_eq!(error(&nested(17)), EntryError::TooDeep(nested(17)));
    assert_eq!(error(&nested(90)), EntryError::TooDeep(nested(90)));
    let unclosed = "(".repeat(150);
    assert_eq!(error(&unclosed), EntryError::TooDeep(unclosed.clone()));
    // Depth is how many are open at once, not how many there are: thirty
    // side by side add up to 30 in = 762,000,000 nm.
    let side_by_side = ["(1)"; 30].join(" + ");
    assert_eq!(inches(&side_by_side), 762_000_000);
}

#[test]
fn text_left_over_after_a_length_is_refused() {
    for (text, rest) in [
        ("28 1/2 5", "5"),
        ("28 5", "5"),
        ("5 in in", "in"),
        ("(1 + 2) in", "in"),
        ("5 (3)", "(3)"),
        ("1.5.2", ".2"),
        ("2 3/4 1/2", "1/2"),
        ("28 1 / 2", "1 / 2"),
        ("(3 4)", "4)"),
        ("5 \" 5", "5"),
        ("~28 1/2 5", "5"),
    ] {
        assert_eq!(
            error(text),
            EntryError::LeftOver {
                text: text.to_owned(),
                rest: rest.to_owned(),
            },
            "{text}"
        );
    }
}

#[test]
fn a_number_with_too_many_digits_is_refused() {
    let digits = "1".repeat(25);
    assert_eq!(error(&digits), EntryError::TooManyDigits(digits.clone()));
    let sum = format!("5 + 0.{}", "0".repeat(24));
    assert_eq!(error(&sum), EntryError::TooManyDigits(sum.clone()));
    // Twenty-four are read: a 1 in the twenty-third place of a millimetre
    // is far below a nanometre and rounds to nothing.
    let fine = format!("0.{}1 mm", "0".repeat(22));
    assert_eq!(rounded(&fine, Units::Millimetres), 0);
}

#[test]
fn something_else_where_a_number_belongs_is_refused() {
    for (text, found) in [
        ("* 5", "*"),
        ("5 + * 3", "*"),
        ("()", ")"),
        (")", ")"),
        ("in", "in"),
        ("5 + mm", "mm"),
        ("--5", "-"),
        ("+5", "+"),
        ("\"", "\""),
        ("5 / / 2", "/"),
        ("(+ 5)", "+"),
        ("/2", "/"),
    ] {
        assert_eq!(
            error(text),
            EntryError::ExpectedNumber {
                text: text.to_owned(),
                found: found.to_owned(),
            },
            "{text}"
        );
    }
    for text in ["5 +", "5 *", "5 /", "5 -", "(", "-", "2 * (", "5 + -"] {
        assert_eq!(
            error(text),
            EntryError::EndsEarly(text.to_owned()),
            "{text}"
        );
    }
}

/// 200 characters are read and 201 are not. Spaces round the text do not
/// count.
#[test]
fn text_longer_than_any_length_is_refused() {
    let long = |spaces: usize| format!("1 +{}1", " ".repeat(spaces));
    assert_eq!(long(196).chars().count(), 200);
    // 1 + 1 = 2 in = 50,800,000 nm.
    assert_eq!(inches(&long(196)), 50_800_000);
    assert_eq!(error(&long(197)), EntryError::TooLong);
    assert_eq!(error(&"(".repeat(100_000)), EntryError::TooLong);
    // Characters, not bytes: 200 letters of two bytes each are still read,
    // and are no unit.
    assert!(matches!(
        error(&"é".repeat(200)),
        EntryError::UnknownUnit { .. }
    ));
    assert_eq!(error(&"é".repeat(201)), EntryError::TooLong);
    let padded = format!("{}1{}", " ".repeat(300), " ".repeat(300));
    assert_eq!(inches(&padded), 25_400_000);
}

#[test]
fn any_space_separates_and_a_line_break_is_a_space() {
    // 5 + 3 = 8 in = 203,200,000 nm.
    assert_eq!(inches("5\n+\t3"), 203_200_000);
    // A space that does not break (U+00A0), as a pasted size may hold.
    assert_eq!(inches("28\u{a0}1/2"), 723_900_000);
}

/// The messages show the text back with what cannot be seen escaped.
#[test]
fn a_message_shows_the_text_with_control_characters_escaped() {
    // A bell (U+0007) in the text.
    assert_eq!(
        error("5\u{7}"),
        EntryError::UnknownCharacter {
            text: "5\u{7}".to_owned(),
            found: '\u{7}',
        }
    );
    assert_eq!(
        error("5\u{7}").to_string(),
        "\u{201c}5\\u{7}\u{201d} has a character Kerf cannot read, \u{201c}\\u{7}\u{201d}: a \
         length is numbers, units, + - * / and round brackets"
    );
    // A line break is a space to the reader and an escape in the message.
    assert_eq!(
        error("5\n+ 2 yd").to_string(),
        "\u{201c}5\\n+ 2 yd\u{201d} has a unit Kerf does not know, \u{201c}yd\u{201d}: use in \
         or \", ft or ', mm, cm or m"
    );
    // Inch and foot marks are shown as they were typed.
    assert_eq!(
        error("2' 4 1/2\" 3").to_string(),
        "\u{201c}2' 4 1/2\" 3\u{201d} has \u{201c}3\u{201d} left over after a length: put +, \
         -, * or / between two numbers"
    );
}
