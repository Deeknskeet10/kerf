// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Refuses input that OpenCASCADE must not be given, before it is given.
//!
//! A crash or a hang inside C++ cannot be caught, so everything is checked
//! on this side first. "Finite" alone is not a safe rule for a number: a box
//! from `f64::MIN` to `f64::MAX` has finite corners and a size that
//! overflows, and OpenCASCADE 7.9.3 was still working on one after five
//! minutes. It threw nothing, so there was nothing to catch.
//!
//! The rules for a tree of solids are `kerf-geom`'s, through
//! [`kerf_geom::check_tree`]: how deep it may be nested, how far a
//! coordinate may lie from the origin ([`kerf_geom::MAX_COORDINATE_MM`]),
//! what counts as a rotation. This crate adds none of its own to them. The
//! reach rules out that hang and that overflow, and nothing more: it does
//! not say how accurate OpenCASCADE is at that distance.

use kerf_geom::{KernelError, RigidMm, SolidMm, check_tree};

use crate::{StepError, StepHeader, StepPart};

/// Checks everything [`crate::export_step`] is given.
///
/// The parts are judged in order, and the first fault found is the one
/// reported.
pub fn input(parts: &[StepPart<'_>], header: &StepHeader<'_>) -> Result<(), StepError> {
    if parts.is_empty() {
        return Err(StepError::InvalidInput(
            "there are no parts to export".to_owned(),
        ));
    }
    time_stamp(header.time_stamp).map_err(StepError::InvalidInput)?;
    for (index, part) in parts.iter().enumerate() {
        // Counted from one, as a person would. Names alone cannot say which
        // part is meant, because two parts may share one.
        let number = index + 1;
        name(part.name)
            .map_err(|fault| StepError::InvalidInput(format!("part {number} {fault}")))?;
        check_tree(part.solid).map_err(|error| {
            StepError::InvalidInput(format!("part {number} (`{}`): {error}", part.name))
        })?;
        placement(&part.placement).map_err(|error| {
            StepError::InvalidInput(format!(
                "part {number} (`{}`): its placement cannot be used: {}",
                part.name,
                reason(&error)
            ))
        })?;
    }
    Ok(())
}

/// What a kernel error says is wrong, without the words about a solid that
/// go in front of it.
fn reason(error: &KernelError) -> String {
    match error {
        KernelError::InvalidTree(why) => why.clone(),
        other => other.to_string(),
    }
}

/// Refuses a name that says nothing, or that no reader could show.
///
/// A STEP file can hold any text as a name (`crate::text` writes it). Two
/// kinds are refused all the same. A part with no name cannot be told from
/// the others by whoever opens the file. And a control character, such as a
/// line break or the character that ends a text in C, is not something a
/// name is meant to hold: it is far more likely a fault in the caller than a
/// name.
fn name(text: &str) -> Result<(), String> {
    if text.is_empty() {
        return Err("has no name".to_owned());
    }
    if text.chars().any(char::is_control) {
        return Err(format!(
            "has the name {text:?}, which holds a control character"
        ));
    }
    Ok(())
}

/// Checks a placement by `kerf-geom`'s rule for a move.
///
/// That rule is applied to every move in a tree and is not offered on its
/// own. So the placement is checked as the move of a small tree made for
/// the purpose, which leaves the part's own tree as deep as it was.
fn placement(rigid: &RigidMm) -> Result<(), KernelError> {
    let unit = SolidMm::Cuboid {
        min: [0.0, 0.0, 0.0],
        max: [1.0, 1.0, 1.0],
    };
    check_tree(&SolidMm::Moved(Box::new(unit), *rigid))
}

/// Accepts a date and a time of day written `YYYY-MM-DDTHH:MM:SS`, and
/// nothing else.
///
/// The text goes into the file's header as it is. Checking it here means
/// the header always holds a real date in the one form STEP readers expect,
/// and that nothing but digits and three kinds of separator reaches C++.
fn time_stamp(text: &str) -> Result<(), String> {
    let refused = || {
        Err(format!(
            "the time stamp {text:?} is not a date and a time written as YYYY-MM-DDTHH:MM:SS"
        ))
    };
    let bytes = text.as_bytes();
    if bytes.len() != 19 {
        return refused();
    }
    let in_form = bytes.iter().enumerate().all(|(index, byte)| match index {
        4 | 7 => *byte == b'-',
        10 => *byte == b'T',
        13 | 16 => *byte == b':',
        _ => byte.is_ascii_digit(),
    });
    if !in_form {
        return refused();
    }
    // Every byte in these ranges is a digit, and none has more than four.
    let number = |digits: std::ops::Range<usize>| {
        bytes[digits]
            .iter()
            .fold(0_u32, |sum, digit| sum * 10 + u32::from(digit - b'0'))
    };
    let (year, month, day) = (number(0..4), number(5..7), number(8..10));
    let (hour, minute, second) = (number(11..13), number(14..16), number(17..19));

    let leap_year = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap_year => 29,
        2 => 28,
        _ => return refused(),
    };
    if day == 0 || day > days_in_month || hour > 23 || minute > 59 || second > 59 {
        return refused();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNIT: SolidMm = SolidMm::Cuboid {
        min: [0.0, 0.0, 0.0],
        max: [1.0, 1.0, 1.0],
    };
    const HEADER: StepHeader<'static> = StepHeader {
        time_stamp: "2026-12-24T00:00:00",
    };

    fn part<'a>(name: &'a str, solid: &'a SolidMm) -> StepPart<'a> {
        StepPart {
            name,
            solid,
            placement: RigidMm::IDENTITY,
        }
    }

    fn refused(parts: &[StepPart<'_>], header: &StepHeader<'_>) -> String {
        match input(parts, header) {
            Err(StepError::InvalidInput(reason)) => reason,
            other => panic!("expected the input to be refused, got {other:?}"),
        }
    }

    #[test]
    fn good_input_passes() {
        assert_eq!(input(&[part("Leg", &UNIT)], &HEADER), Ok(()));
        // Two parts with one name; a name with an apostrophe, letters beyond
        // ASCII and a space in the middle; names with a backslash, with
        // spaces at the ends, and of a single space.
        assert_eq!(
            input(
                &[
                    part("Leg", &UNIT),
                    part("Leg", &UNIT),
                    part("Tête d'épaule", &UNIT),
                    part("back\\slash", &UNIT),
                    part(" Rail ", &UNIT),
                    part(" ", &UNIT),
                ],
                &HEADER
            ),
            Ok(())
        );
    }

    #[test]
    fn no_parts_is_refused() {
        assert_eq!(refused(&[], &HEADER), "there are no parts to export");
    }

    #[test]
    fn no_name_and_a_name_with_a_control_character_are_refused() {
        assert_eq!(
            refused(&[part("Leg", &UNIT), part("", &UNIT)], &HEADER),
            "part 2 has no name"
        );
        // A line break, a tab, the character that ends a text in C, and a
        // control character from beyond ASCII.
        for controlled in ["Leg\nfront", "Leg\tfront", "Leg\0front", "Leg\u{85}"] {
            assert_eq!(
                refused(&[part(controlled, &UNIT)], &HEADER),
                format!("part 1 has the name {controlled:?}, which holds a control character")
            );
        }
    }

    /// The rules for a tree are kerf-geom's, and so is the wording. The part
    /// is named by its place in the list and by its name.
    #[test]
    fn a_solid_kerf_geom_refuses_is_refused_with_its_reason() {
        let flat = SolidMm::Cuboid {
            min: [0.0, 0.0, 0.0],
            max: [40.0, 60.0, 0.0],
        };
        assert_eq!(
            refused(&[part("Leg", &UNIT), part("Rail", &flat)], &HEADER),
            "part 2 (`Rail`): the solid cannot be evaluated: a box has no size along Z"
        );
    }

    #[test]
    fn a_placement_that_is_not_a_rotation_and_a_shift_is_refused() {
        let placed = |placement: RigidMm| {
            refused(
                &[StepPart {
                    name: "Leg",
                    solid: &UNIT,
                    placement,
                }],
                &HEADER,
            )
        };
        let not_a_rotation =
            "part 1 (`Leg`): its placement cannot be used: a move is not a rotation and a shift";

        // Twice the size.
        let doubled = RigidMm {
            rotation: [[2.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 2.0]],
            ..RigidMm::IDENTITY
        };
        assert_eq!(placed(doubled), not_a_rotation);
        // A mirror image: Z turned over.
        let mirrored = RigidMm {
            rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]],
            ..RigidMm::IDENTITY
        };
        assert_eq!(placed(mirrored), not_a_rotation);
        // A shift that is not a number, and one beyond the reach.
        let nowhere = RigidMm {
            translation: [0.0, f64::NAN, 0.0],
            ..RigidMm::IDENTITY
        };
        assert_eq!(
            placed(nowhere),
            "part 1 (`Leg`): its placement cannot be used: \
             a move has a number that is not a finite number"
        );
        let too_far = RigidMm {
            translation: [0.0, 0.0, kerf_geom::MAX_COORDINATE_MM.next_up()],
            ..RigidMm::IDENTITY
        };
        assert_eq!(
            placed(too_far),
            "part 1 (`Leg`): its placement cannot be used: \
             a move has a number more than 2^40 nm from the origin"
        );
    }

    #[test]
    fn a_time_stamp_must_be_a_real_date_and_time_in_one_form() {
        let stamped = |time_stamp| input(&[part("Leg", &UNIT)], &StepHeader { time_stamp });

        for good in [
            "2026-12-24T00:00:00",
            "2026-01-31T23:59:59",
            // 2024 and 2000 are leap years.
            "2024-02-29T12:00:00",
            "2000-02-29T12:00:00",
            "0000-01-01T00:00:00",
            "9999-12-31T23:59:59",
        ] {
            assert_eq!(stamped(good), Ok(()), "{good}");
        }

        for bad in [
            "",
            "yesterday",
            // A date with no time, a time zone, fractions of a second.
            "2026-12-24",
            "2026-12-24T00:00:00Z",
            "2026-12-24T00:00:00+01:00",
            "2026-12-24T00:00:00.5",
            // Other separators.
            "2026-12-24 00:00:00",
            "2026/12/24T00:00:00",
            "2026-12-24T00.00.00",
            // 2026 and 1900 are not leap years; April has 30 days.
            "2026-02-29T12:00:00",
            "1900-02-29T12:00:00",
            "2026-04-31T12:00:00",
            "2026-00-10T12:00:00",
            "2026-13-10T12:00:00",
            "2026-12-00T12:00:00",
            "2026-12-32T12:00:00",
            "2026-12-24T24:00:00",
            "2026-12-24T00:60:00",
            "2026-12-24T00:00:60",
            // Nineteen characters, and not digits where digits belong.
            "2026-12-24T00:00:0x",
            "+026-12-24T00:00:00",
            // Digits of another script: nineteen characters, more bytes.
            "２０２６-12-24T00:00:00",
            // An apostrophe, which ends a string in a STEP file.
            "2026-12-24T00:00:0'",
        ] {
            assert_eq!(
                stamped(bad),
                Err(StepError::InvalidInput(format!(
                    "the time stamp {bad:?} is not a date and a time written as \
                     YYYY-MM-DDTHH:MM:SS"
                ))),
                "{bad}"
            );
        }
    }

    /// The first fault found is the one reported: no parts before the time
    /// stamp, the time stamp before any part, and parts in order.
    #[test]
    fn the_first_fault_is_the_one_reported() {
        let not_a_time = StepHeader { time_stamp: "now" };
        assert_eq!(refused(&[], &not_a_time), "there are no parts to export");
        assert!(refused(&[part("", &UNIT)], &not_a_time).starts_with("the time stamp"));

        let flat = SolidMm::Cuboid {
            min: [0.0, 0.0, 0.0],
            max: [0.0, 1.0, 1.0],
        };
        assert_eq!(
            refused(&[part("Rail", &flat), part("", &UNIT)], &HEADER),
            "part 1 (`Rail`): the solid cannot be evaluated: a box has no size along X"
        );
    }
}
