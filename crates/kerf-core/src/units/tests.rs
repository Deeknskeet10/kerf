// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What reading and showing promise together: the SPEC's own examples, that
//! what is shown reads back, and that no text makes the reader panic.

use super::{EntryError, Read, Shown, Units, read, read_angle, show};
use crate::Length;

/// One 1/64 in, one 1/10,000 in and one 1/1,000 mm in nanometres: the steps
/// the three settings show in.
const STEPS: [(Units, i64); 3] = [
    (Units::FractionalInches, 396_875),
    (Units::DecimalInches, 2_540),
    (Units::Millimetres, 1_000),
];

fn exactly(nm: i64) -> Result<Read, EntryError> {
    Ok(Read {
        length: Length::from_nm(nm),
        exact: true,
    })
}

/// SPEC section 3: "Length fields accept `28 1/2`, `28.5"`, `2' 4 1/2"`,
/// `724mm`, and simple arithmetic such as `96/3 - 1/8`."
///
/// 1 in = 25,400,000 nm.
/// - 28 1/2 in = 28 x 25,400,000 + 12,700,000 = 711,200,000 + 12,700,000 =
///   723,900,000 nm.
/// - 28.5 in is the same.
/// - 2 ft 4 1/2 in = 24 in + 4 1/2 in = 28 1/2 in, the same again.
/// - 724 mm = 724 x 1,000,000 = 724,000,000 nm.
/// - 96/3 - 1/8 = 32 - 1/8 = 31 7/8 in = 31 x 25,400,000 + 7 x 3,175,000 =
///   787,400,000 + 22,225,000 = 809,625,000 nm.
#[test]
fn the_specs_examples_are_read_in_an_inch_project() {
    for units in [Units::FractionalInches, Units::DecimalInches] {
        assert_eq!(read("28 1/2", units), exactly(723_900_000));
        assert_eq!(read("28.5\"", units), exactly(723_900_000));
        assert_eq!(read("2' 4 1/2\"", units), exactly(723_900_000));
        assert_eq!(read("724mm", units), exactly(724_000_000));
        assert_eq!(read("96/3 - 1/8", units), exactly(809_625_000));
    }
}

/// The value is stored, not the text (ADR 0011): each example comes back as
/// the length it is.
#[test]
fn the_specs_examples_show_back_as_their_values() {
    let shown = |text: &str, units: Units| {
        let held = read(text, Units::FractionalInches).unwrap();
        show(held.length, units).to_string()
    };
    assert_eq!(shown("28 1/2", Units::FractionalInches), "28 1/2\"");
    assert_eq!(shown("28.5\"", Units::FractionalInches), "28 1/2\"");
    assert_eq!(shown("2' 4 1/2\"", Units::FractionalInches), "28 1/2\"");
    assert_eq!(shown("96/3 - 1/8", Units::FractionalInches), "31 7/8\"");
    assert_eq!(shown("28 1/2", Units::DecimalInches), "28.5\"");
    // 31 7/8 = 31.875.
    assert_eq!(shown("96/3 - 1/8", Units::DecimalInches), "31.875\"");
    assert_eq!(shown("724mm", Units::Millimetres), "724 mm");
    // 28 1/2 in = 723.9 mm.
    assert_eq!(shown("28 1/2", Units::Millimetres), "723.9 mm");
    // 724 mm is 100,000 nm past 28 1/2 in, which is the nearest 1/64.
    assert_eq!(shown("724mm", Units::FractionalInches), "~28 1/2\"");
}

/// Milestone 0's review: `11/2` is exact and may surprise, so a field shows
/// the value it read. 11/2 = 5 1/2 in = 127,000,000 + 12,700,000 =
/// 139,700,000 nm.
#[test]
fn eleven_halves_reads_as_five_and_a_half_and_shows_back_so() {
    let held = read("11/2", Units::FractionalInches);
    assert_eq!(held, exactly(139_700_000));
    let shown = show(Length::from_nm(139_700_000), Units::FractionalInches);
    assert_eq!(
        shown,
        Shown {
            text: "5 1/2\"".to_owned(),
            exact: true,
        }
    );
    assert_eq!(shown.to_string(), "5 1/2\"");
}

/// ADR 0011's consequences: a project in millimetres built from inch stock
/// shows 3 1/2 in (88,900,000 nm) exactly and 1/16 in (1,587,500 nm) not.
#[test]
fn inch_stock_in_a_millimetre_project() {
    let wide = show(Length::from_nm(88_900_000), Units::Millimetres);
    assert_eq!(wide.to_string(), "88.9 mm");
    let thin = show(Length::from_nm(1_587_500), Units::Millimetres);
    assert_eq!(thin.to_string(), "~1.588 mm");
    // What the field then holds is read as 1.588 mm, not as 1/16 in.
    assert_eq!(
        read(&thin.to_string(), Units::Millimetres),
        exactly(1_588_000)
    );
}

/// Lengths on each setting's grid and off it, below zero, nothing, and the
/// ends of the range.
fn sample_lengths() -> Vec<i64> {
    let mut samples = vec![0, 1, -1, i64::MAX, i64::MIN, i64::MIN + 1];
    for (_, step) in STEPS {
        // The last length on this grid before each end of the range.
        let last = i64::MAX - i64::MAX % step;
        samples.extend([last, -last, last - step, step - last]);
        for count in -130_i64..=130 {
            samples.push(count * step);
            samples.push(count * step + 1);
            samples.push(count * step - 1);
            // Far from zero, where the numbers are long.
            samples.push(count * step * 1_000_003);
        }
    }
    for count in -130_i64..=130 {
        // On none of the grids: 123,457 is prime.
        samples.push(count * 123_457);
    }
    samples
}

/// For every setting, what `show` writes reads back as the same length
/// whenever `show` said it was exact, whatever the project's units are when
/// it is read.
#[test]
fn what_is_shown_exactly_reads_back_as_the_same_length() {
    let samples = sample_lengths();
    for (units, step) in STEPS {
        let mut exact = 0;
        for &nm in &samples {
            let shown = show(Length::from_nm(nm), units);
            // `show` is exact on its grid and nowhere else.
            assert_eq!(shown.exact, nm % step == 0, "{nm} in {units:?}");
            if !shown.exact {
                continue;
            }
            exact += 1;
            for project in Units::ALL {
                assert_eq!(
                    read(&shown.text, project),
                    exactly(nm),
                    "{nm} shown as {shown} in {units:?}, read in {project:?}"
                );
            }
        }
        // 261 counts on this grid, as many again far from zero, and four
        // near the ends: the property was tried, not skipped.
        assert!(exact >= 500, "{exact} exact lengths in {units:?}");
    }
}

/// A length that is not exact shows as the nearest one that is, with `~`.
/// Reading that text gives the nearest one, which then shows as the same
/// text with no mark: a field settles after one round.
#[test]
fn what_is_shown_rounded_reads_back_as_the_length_it_shows() {
    let samples = sample_lengths();
    for (units, step) in STEPS {
        let mut rounded = 0;
        for &nm in &samples {
            let shown = show(Length::from_nm(nm), units);
            if shown.exact {
                continue;
            }
            let marked = shown.to_string();
            assert_eq!(marked, format!("~{}", shown.text));
            match read(&marked, units) {
                Ok(held) => {
                    rounded += 1;
                    assert!(held.exact, "{marked}");
                    assert_eq!(
                        show(held.length, units),
                        Shown {
                            text: shown.text.clone(),
                            exact: true,
                        },
                        "{nm} in {units:?}"
                    );
                    // Rounding moved it by half a step at most.
                    let moved = (i128::from(held.length.nm()) - i128::from(nm)).abs();
                    assert!(moved * 2 <= i128::from(step), "{nm} in {units:?}");
                }
                // Within a step of either end the nearest value on the grid
                // can be past the end, and then it is not a length.
                Err(error) => {
                    assert_eq!(error, EntryError::TooLarge(marked.clone()));
                    assert!(
                        nm > i64::MAX - step || nm < i64::MIN + step,
                        "{nm} in {units:?}"
                    );
                }
            }
        }
        assert!(rounded >= 500, "{rounded} rounded lengths in {units:?}");
    }
}

/// The exact spelling a file holds (ADR 0010) can be pasted into a field:
/// every length reads back from it, in any project.
#[test]
fn what_a_file_spells_is_read_as_the_same_length() {
    for nm in sample_lengths() {
        let spelled = Length::from_nm(nm).to_string();
        for project in Units::ALL {
            assert_eq!(read(&spelled, project), exactly(nm), "{spelled}");
        }
    }
}

/// A small generator of numbers that are spread about, so that a run of the
/// tests always feeds the same strings. The constants are Knuth's for a
/// 64-bit congruential generator; the high bits are the well-mixed ones.
struct Spread(u64);

impl Spread {
    /// A number below `limit`.
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % limit
    }
}

/// What a length is made of, some of what it is not, and characters that
/// take more than one byte or cannot be seen.
const PIECES: [&str; 48] = [
    "0",
    "1",
    "2",
    "3",
    "5",
    "8",
    "9",
    "12",
    "64",
    "999999999999",
    " ",
    " ",
    "  ",
    "\t",
    "\n",
    ".",
    "/",
    "/",
    "-",
    " - ",
    "+",
    " + ",
    "*",
    "(",
    ")",
    "'",
    "\"",
    "~",
    "in",
    "inch",
    "ft",
    "feet",
    "mm",
    "cm",
    "m",
    "x",
    "e",
    "deg",
    "°",
    "1/2",
    "28 1/2",
    "2'",
    "0.5",
    "\u{0}",
    "\u{1b}[2J",
    "\u{202e}",
    "é",
    "\u{bd}",
];

/// The reader must come back from any text at all (`AGENTS.md`: "User input
/// never panics"). Five thousand strings made of a length's own pieces are
/// each read as a length in every setting and as an angle. Nothing is asked
/// of the answer but that there is one and that a refusal's message is fit
/// to show.
#[test]
fn no_generated_text_makes_the_reader_panic() {
    let mut spread = Spread(2026);
    let (mut read_ok, mut refused) = (0, 0);
    for _ in 0..5_000 {
        let pieces = spread.below(13);
        let text: String = (0..pieces)
            .map(|_| PIECES[spread.below(PIECES.len())])
            .collect();
        let mut messages = Vec::new();
        for units in Units::ALL {
            match read(&text, units) {
                Ok(_) => read_ok += 1,
                Err(error) => {
                    refused += 1;
                    messages.push(error.to_string());
                }
            }
        }
        if let Err(error) = read_angle(&text) {
            messages.push(error.to_string());
        }
        for message in messages {
            assert!(!message.is_empty(), "{text:?}");
            assert!(
                !message.chars().any(char::is_control),
                "{text:?} gave {message:?}"
            );
        }
    }
    // The pieces make lengths often enough that both ways out were taken
    // many times over.
    assert!(read_ok >= 100, "only {read_ok} were read");
    assert!(refused >= 100, "only {refused} were refused");
}

/// Every text of up to four characters from the ones that carry meaning:
/// 12 + 144 + 1,728 + 20,736 texts and the empty one. Again only an answer
/// is asked for.
#[test]
fn no_short_text_makes_the_reader_panic() {
    const CHARACTERS: [char; 12] = ['1', '2', ' ', '/', '-', '\'', '"', '(', ')', '.', 'm', '*'];
    let mut texts = vec![String::new()];
    let mut tried = 0;
    for length in 0..=4 {
        for text in &texts {
            let _ = read(text, Units::FractionalInches);
            let _ = read(text, Units::Millimetres);
            tried += 1;
        }
        if length < 4 {
            texts = texts
                .iter()
                .flat_map(|text| CHARACTERS.map(|character| format!("{text}{character}")))
                .collect();
        }
    }
    assert_eq!(tried, 1 + 12 + 144 + 1_728 + 20_736);
}
