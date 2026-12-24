// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Names as a STEP file holds them, written here and not by OpenCASCADE.
//!
//! Until the 2016 edition of its standard, ISO 10303-21, a STEP file was
//! plain ASCII, and a reader need not take anything else. A text in such a
//! file has three ways to hold what ASCII cannot, or what would end it:
//!
//! - an apostrophe, which ends a text, is written twice;
//! - a backslash, which starts a directive, is written twice;
//! - a character beyond ASCII is written as its number in hexadecimal inside
//!   a directive: `\X2\` opens a run of four-digit numbers, `\X4\` a run of
//!   eight-digit ones for characters beyond the first 65,536, and `\X0\`
//!   closes either.
//!
//! The standard is sold and was not at hand. These rules are taken from the
//! Library of Congress's description of the format (its format description
//! fdd000448: the characters allowed, the 2016 change and the directives)
//! and from the reader and writer in OpenCASCADE's source (the doubling).
//! FreeCAD reads names written this way back letter for letter, which is
//! what `tests/verify_step.py` checks.
//!
//! OpenCASCADE 7.9.3 cannot be trusted with a name, for four reasons, each
//! seen in a file it wrote or read in its source:
//!
//! - It writes a character beyond ASCII as raw UTF-8 bytes, which only a
//!   reader of the 2016 edition has to take.
//! - It does not always double a backslash. Where the backslash and what
//!   follows look like a directive, such as `\S\` or `\X2\`, it copies them
//!   through as one (`cleanTextForSend` in `StepData_StepWriter.cxx`), and
//!   a reader then finds a character the name never had.
//! - It breaks a text that is longer than a line of 72 characters, in the
//!   middle. Handed a long name with its directives ready made, it broke
//!   the line inside a directive, and FreeCAD showed that name as "?".
//! - It strips spaces from both ends of a name.
//!
//! So OpenCASCADE is never handed a name. Each part goes to it under a
//! stand-in ([`stand_in`]): a short word of plain letters, digits and
//! hyphens that none of the above can touch. When the file comes back,
//! [`put_names`] writes the real name, by the standard's rules
//! ([`literal`]), in each place its stand-in is.
//!
//! A line with a long name on it is then longer than the 72 characters
//! OpenCASCADE keeps its own lines to. FreeCAD reads such lines. Whether
//! the standard sets a limit on a line's length is not known here: the
//! description named above gives none.

use std::fmt::Write as _;

/// How often a part's name stands in the file: as the product's
/// identifier, as the product's name, and as the name of its use in the
/// assembly.
///
/// [`put_names`] counts, and anything else is an error. That is also what
/// catches a name that OpenCASCADE was not given: a product or a use that
/// was left unnamed would be written under a name of OpenCASCADE's own, and
/// the stand-in would be found too seldom.
const PLACES: usize = 3;

/// What comes before the number in a stand-in, with the apostrophe that
/// opens a text in a STEP file.
const OPENING: &str = "'kerf-step-name-";

/// What stands in for the name of the part numbered `index`, counted from
/// zero, while OpenCASCADE writes the file.
pub fn stand_in(index: usize) -> String {
    // Without the apostrophe: OpenCASCADE adds that.
    format!("{}{index}", &OPENING[1..])
}

/// How one character is written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    /// As it is, or doubled.
    Plain,
    /// As four hexadecimal digits, inside `\X2\` and `\X0\`.
    FourDigits,
    /// As eight hexadecimal digits, inside `\X4\` and `\X0\`.
    EightDigits,
}

/// `name` as a text in a STEP file, with the apostrophes around it.
///
/// Printable ASCII stays as it is, but for the apostrophe and the backslash,
/// which are doubled. Everything else becomes a directive, and neighbours of
/// one kind share one.
pub fn literal(name: &str) -> String {
    let mut written = String::with_capacity(name.len() + 2);
    written.push('\'');
    let mut open = Form::Plain;
    for character in name.chars() {
        let code = u32::from(character);
        let form = if (0x20..=0x7e).contains(&code) {
            Form::Plain
        } else if code <= 0xffff {
            Form::FourDigits
        } else {
            Form::EightDigits
        };
        if form != open {
            if open != Form::Plain {
                written.push_str("\\X0\\");
            }
            match form {
                Form::Plain => {}
                Form::FourDigits => written.push_str("\\X2\\"),
                Form::EightDigits => written.push_str("\\X4\\"),
            }
            open = form;
        }
        // Writing to a String cannot fail.
        let _ = match form {
            Form::Plain => {
                written.push(character);
                if character == '\'' || character == '\\' {
                    written.push(character);
                }
                Ok(())
            }
            Form::FourDigits => write!(written, "{code:04X}"),
            Form::EightDigits => write!(written, "{code:08X}"),
        };
    }
    if open != Form::Plain {
        written.push_str("\\X0\\");
    }
    written.push('\'');
    written
}

/// `text` with each part's name written where its stand-in is.
///
/// `names` are the parts' names in order, so that the stand-in numbered `n`
/// gives way to `names[n]`.
///
/// # Errors
///
/// Returns what is wrong, in words, if a stand-in came back from
/// OpenCASCADE changed, if one names a part that does not exist, or if a
/// part's stand-in is not in the file exactly as often as a name belongs
/// there.
pub fn put_names(text: &str, names: &[&str]) -> Result<String, String> {
    let mut named = String::with_capacity(text.len());
    let mut found = vec![0_usize; names.len()];
    let mut rest = text;
    // One pass from the start. A name that has been written is never read
    // again, so nothing in a name can pass for a stand-in.
    while let Some(at) = rest.find(OPENING) {
        named.push_str(&rest[..at]);
        let after = &rest[at + OPENING.len()..];
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        let index = after[..digits].parse::<usize>().ok();
        let closed = after[digits..].starts_with('\'');
        let Some((index, name)) = index
            .filter(|_| closed)
            .and_then(|index| names.get(index).map(|name| (index, name)))
        else {
            let shown: String = rest[at..].chars().take(40).collect();
            return Err(format!(
                "a stand-in for a name came back from OpenCASCADE as it was not sent: {shown:?}"
            ));
        };
        named.push_str(&literal(name));
        found[index] += 1;
        rest = &after[digits + 1..];
    }
    named.push_str(rest);

    if let Some(index) = found.iter().position(|count| *count != PLACES) {
        return Err(format!(
            "the name of part {} stands in the file {} times, and belongs there {PLACES} times",
            index + 1,
            found[index]
        ));
    }
    Ok(named)
}

#[cfg(test)]
mod tests {
    use super::{literal, put_names, stand_in};

    /// The expected texts in these tests are written out by hand from the
    /// standard's rules and a table of character numbers.
    #[test]
    fn plain_ascii_is_left_as_it_is() {
        assert_eq!(literal("Leg"), "'Leg'");
        assert_eq!(
            literal("Rail (front), 3/4\" x 2"),
            "'Rail (front), 3/4\" x 2'"
        );
        // Spaces at the ends are kept.
        assert_eq!(literal(" Leg "), "' Leg '");
        assert_eq!(literal(""), "''");
    }

    #[test]
    fn an_apostrophe_and_a_backslash_are_doubled() {
        assert_eq!(literal("d'epaule"), "'d''epaule'");
        assert_eq!(literal("'"), "''''");
        assert_eq!(literal("a\\b"), "'a\\\\b'");
        // A name that spells out a directive is only letters and doubled
        // backslashes when it is written.
        assert_eq!(literal("\\S\\B"), "'\\\\S\\\\B'");
        assert_eq!(literal("\\X2\\0041\\X0\\"), "'\\\\X2\\\\0041\\\\X0\\\\'");
    }

    /// ê is character EA and é is E9, both in hexadecimal.
    #[test]
    fn a_letter_beyond_ascii_becomes_four_digits() {
        assert_eq!(
            literal("Tête d'épaule"),
            "'T\\X2\\00EA\\X0\\te d''\\X2\\00E9\\X0\\paule'"
        );
        // A no-break space is A0.
        assert_eq!(literal("Rail\u{a0}"), "'Rail\\X2\\00A0\\X0\\'");
    }

    /// Neighbours share one directive. 日 is 65E5 and 本 is 672C.
    #[test]
    fn neighbours_of_one_kind_share_a_directive() {
        assert_eq!(literal("日本"), "'\\X2\\65E5672C\\X0\\'");
        assert_eq!(literal("a日本b"), "'a\\X2\\65E5672C\\X0\\b'");
    }

    /// The musical sign 𝄞 is character 1D11E, beyond the first 65,536, so
    /// it takes eight digits and the other directive. Next to é, each kind
    /// is closed before the other opens.
    #[test]
    fn a_character_beyond_the_first_65536_becomes_eight_digits() {
        assert_eq!(literal("𝄞"), "'\\X4\\0001D11E\\X0\\'");
        assert_eq!(
            literal("é𝄞é"),
            "'\\X2\\00E9\\X0\\\\X4\\0001D11E\\X0\\\\X2\\00E9\\X0\\'"
        );
    }

    /// Whatever the name, what is written is printable ASCII on one line.
    #[test]
    fn what_is_written_is_always_printable_ascii() {
        let long = "é".repeat(500);
        for name in [
            "Tête d'épaule",
            "日本",
            "𝄞",
            "a\\b",
            "\u{7f}",
            "line\nbreak",
            &long,
        ] {
            let written = literal(name);
            assert!(
                written.bytes().all(|byte| (0x20..=0x7e).contains(&byte)),
                "{written:?}"
            );
        }
    }

    #[test]
    fn a_stand_in_is_a_short_plain_word() {
        assert_eq!(stand_in(0), "kerf-step-name-0");
        assert_eq!(stand_in(12), "kerf-step-name-12");
    }

    /// A file in small: two parts, each named in three places, on lines
    /// laid out as OpenCASCADE lays them out. Part 0 is "Leg" and part 1 is
    /// "d'épaule".
    #[test]
    fn each_stand_in_gives_way_to_its_name() {
        let text = "#7 = PRODUCT('Assembly','Assembly','',(#8));\n\
                    #33 = PRODUCT('kerf-step-name-0','kerf-step-name-0','',(#34));\n\
                    #598 = NEXT_ASSEMBLY_USAGE_OCCURRENCE('1','kerf-step-name-0','',#5,#31,$\n  );\n\
                    #604 = PRODUCT('kerf-step-name-1',\n  'kerf-step-name-1','',(#605));\n\
                    #1169 = NEXT_ASSEMBLY_USAGE_OCCURRENCE('2','kerf-step-name-1','',#5,\n  #602,$);\n";

        assert_eq!(
            put_names(text, &["Leg", "d'épaule"]).unwrap(),
            "#7 = PRODUCT('Assembly','Assembly','',(#8));\n\
             #33 = PRODUCT('Leg','Leg','',(#34));\n\
             #598 = NEXT_ASSEMBLY_USAGE_OCCURRENCE('1','Leg','',#5,#31,$\n  );\n\
             #604 = PRODUCT('d''\\X2\\00E9\\X0\\paule',\n  'd''\\X2\\00E9\\X0\\paule','',(#605));\n\
             #1169 = NEXT_ASSEMBLY_USAGE_OCCURRENCE('2','d''\\X2\\00E9\\X0\\paule','',#5,\n  #602,$);\n"
        );
    }

    /// With ten parts or more, the stand-in of part 1 is the start of the
    /// stand-in of part 10 and must not be taken for it. And a name that is
    /// itself a stand-in, apostrophes and all, is written and not read
    /// again.
    #[test]
    fn one_stand_in_is_not_taken_for_another() {
        let mut text = String::new();
        for index in 0..11 {
            for _ in 0..3 {
                text.push_str(&format!("'{}',", stand_in(index)));
            }
        }
        let mut names = vec!["x"; 11];
        names[1] = "one";
        names[10] = "'kerf-step-name-1'";

        let named = put_names(&text, &names).unwrap();
        assert_eq!(named.matches("'one',").count(), 3);
        assert_eq!(named.matches("'''kerf-step-name-1''',").count(), 3);
        assert_eq!(named.matches("'x',").count(), 27);
    }

    #[test]
    fn a_name_in_too_few_or_too_many_places_is_an_error() {
        let twice = "'kerf-step-name-0','kerf-step-name-0'";
        assert_eq!(
            put_names(twice, &["Leg"]),
            Err(
                "the name of part 1 stands in the file 2 times, and belongs there 3 times"
                    .to_owned()
            )
        );
        let four = format!("{twice},{twice}");
        assert_eq!(
            put_names(&four, &["Leg"]),
            Err(
                "the name of part 1 stands in the file 4 times, and belongs there 3 times"
                    .to_owned()
            )
        );
        // Part 2 is missing altogether.
        let three = format!("{twice},'kerf-step-name-0'");
        assert_eq!(
            put_names(&three, &["Leg", "Rail"]),
            Err(
                "the name of part 2 stands in the file 0 times, and belongs there 3 times"
                    .to_owned()
            )
        );
    }

    #[test]
    fn a_stand_in_that_came_back_changed_is_an_error() {
        // Broken over two lines, cut short, and for a part that is not
        // there.
        for changed in [
            "'kerf-step-name-\n0'",
            "'kerf-step-name-0",
            "'kerf-step-name-0 '",
            "'kerf-step-name-'",
            "'kerf-step-name-7'",
        ] {
            let text = format!("#1 = PRODUCT({changed},'',(#2));");
            let error = put_names(&text, &["Leg"]).unwrap_err();
            assert!(
                error.starts_with(
                    "a stand-in for a name came back from OpenCASCADE as it was not sent: "
                ),
                "{error}"
            );
        }
    }
}
