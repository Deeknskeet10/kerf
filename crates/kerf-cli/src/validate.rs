// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `validate`: what a project holds, and what to look at before cutting.
//!
//! The report is lines of plain words, each whole by itself so that it can
//! be searched for: the project, its units, each layer, each kind of stock,
//! then one line for each note, one for each warning, and a last line that
//! counts the warnings.
//!
//! A warning is something the user should know before wood is cut. It is
//! not always a fault: a part ripped narrower than its stock is a real step
//! in the shop, and the user is told so that it is not a surprise there.
//! There are two kinds:
//!
//! - What `kerf_core::size_notes` says about a part: ripped, planed, larger
//!   than its stock gives, longer than the stock is sold. The words are
//!   `SizeNote::describe`'s, the same the app shows, in the project's units.
//! - Two parts that pass through each other. Until joints exist (milestone
//!   2) every part is a plain box, so two that share space mean a joint is
//!   still to be cut there or a part stands in the wrong place. The test is
//!   `kerf_geom::overlaps`, on whole nanometres: parts that only touch are
//!   not warned about, and parts one nanometre into each other are.
//!
//! A note is something this check did not look at, said so that a report
//! with no warnings is not read as more than it is. A note is not counted
//! as a warning and `--strict` does not fail for one: nothing is known to
//! be wrong, only not known to be right. There are two kinds:
//!
//! - Stock with no stocked lengths listed. A part is only called "longer
//!   than the longest length listed" where its stock lists lengths, and the
//!   catalogue lists none where no source gives them (a 4x4, a hardwood
//!   board). So for each such stock that a part is cut from, once, the
//!   report says that the lengths of its parts were not held against what
//!   is sold.
//! - Parts at a free angle. Such a part has no exact box
//!   (`docs/adr/0009-placement.md`), so it cannot be tested for passing
//!   through another, and the report says how many were left out and which.
//!
//! Layers do not come into it: a part in a hidden layer is cut from wood
//! like any other.

use std::path::Path;

use kerf_core::units::show;
use kerf_core::{Axis, Document, Length, Part, Stock, Units, Visibility, size_notes};
use kerf_geom::{Extent, extent, overlaps};

use crate::Done;
use crate::error::CliError;

/// Opens the project file `project` and reports on it. With `strict`, a
/// project with any warning is a failure, after the report is given. A
/// note is not a warning and fails nothing.
///
/// # Errors
///
/// Returns `kerf-io`'s own error if the file does not open: it names the
/// file, and the line of a fault in it.
pub fn validate(project: &Path, strict: bool) -> Result<Done, CliError> {
    let document = kerf_io::load(project)?;
    let report = Report::of(&project.display().to_string(), &document);
    let failed = (strict && !report.warnings.is_empty()).then(|| CliError::Warnings {
        file: project.to_owned(),
        count: report.warnings.len(),
    });
    Ok(Done {
        said: report.text(),
        failed,
    })
}

/// What `validate` has to say about a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// What the project holds: a line for the project, one for its units,
    /// one for each layer and one for each kind of stock.
    pub holds: Vec<String>,
    /// What this check did not look at, a line each, without the word
    /// "note" in front. A note is not a warning: it is not counted as one,
    /// and `--strict` does not fail for it.
    pub notes: Vec<String>,
    /// What the user should look at before cutting, a line each, without
    /// the word "warning" in front.
    pub warnings: Vec<String>,
}

impl Report {
    /// The report on `document`, which was read from the file `name`.
    #[must_use]
    pub fn of(name: &str, document: &Document) -> Self {
        let parts = document.parts();
        let mut holds = vec![
            // A file's name may hold anything, a line break too.
            crate::one_line(&format!(
                "{name}: {} in {}",
                count(parts.len(), "part"),
                count(document.layers().len(), "layer")
            )),
            format!("units: {}", units_in_words(document.units())),
        ];
        for layer in document.layers() {
            let mut state = Vec::new();
            match layer.visibility {
                Visibility::Shown => {}
                Visibility::Ghosted => state.push("ghosted"),
                Visibility::Hidden => state.push("hidden"),
            }
            if layer.locked {
                state.push("locked");
            }
            let state = if state.is_empty() {
                String::new()
            } else {
                format!(" ({})", state.join(", "))
            };
            holds.push(format!(
                "layer {:?}: {}{state}",
                layer.name,
                count(document.parts_in(layer.id).count(), "part")
            ));
        }
        for stock in document.all_stock() {
            holds.push(format!(
                "{}: {}",
                stock_label(stock),
                count(cut_from(document, stock), "part")
            ));
        }
        let (notes, warnings) = findings(document);
        Self {
            holds,
            notes,
            warnings,
        }
    }

    /// The report as lines of text: what the project holds, each note with
    /// `note: ` before it, each warning with `warning: ` before it, and a
    /// last line that counts the warnings. The notes are not counted.
    #[must_use]
    pub fn text(&self) -> String {
        let mut lines = self.holds.clone();
        lines.extend(self.notes.iter().map(|note| format!("note: {note}")));
        lines.extend(
            self.warnings
                .iter()
                .map(|warning| format!("warning: {warning}")),
        );
        lines.push(count(self.warnings.len(), "warning"));
        lines.join("\n")
    }
}

/// `number` things, as a person says it: `no parts`, `1 part`, `13 parts`.
fn count(number: usize, thing: &str) -> String {
    match number {
        0 => format!("no {thing}s"),
        1 => format!("1 {thing}"),
        _ => format!("{number} {thing}s"),
    }
}

const fn units_in_words(units: Units) -> &'static str {
    match units {
        Units::FractionalInches => "fractional inches",
        Units::DecimalInches => "decimal inches",
        Units::Millimetres => "millimetres",
    }
}

/// A part as a warning names it: by its number, which no other part has,
/// and its name, which the user gave it. The name is in quotation marks,
/// with anything that would break the line written out.
fn label(part: &Part) -> String {
    format!("{} {:?}", part.id, part.name)
}

/// A stock as the report names it: by its name in quotation marks, and its
/// key where the name does not already say it. The key is what a part names
/// its stock by in the file.
fn stock_label(stock: &Stock) -> String {
    let key = if stock.id.as_str() == stock.name {
        String::new()
    } else {
        format!(" ({})", stock.id)
    };
    format!("stock {:?}{key}", stock.name)
}

/// How many parts of `document` are cut from `stock`.
fn cut_from(document: &Document, stock: &Stock) -> usize {
    document
        .parts()
        .iter()
        .filter(|part| part.stock == stock.id)
        .count()
}

/// The notes and the warnings about `document`, in that order.
///
/// The notes: each stock that parts are cut from and that lists no lengths,
/// in the project's order, then the parts that were not tested for passing
/// through another. The warnings: the size notes part by part, then the
/// pairs that pass through each other.
fn findings(document: &Document) -> (Vec<String>, Vec<String>) {
    let units = document.units();
    let mut notes = Vec::new();
    let mut warnings = Vec::new();

    // `size_notes` can only call a part too long where its stock says how
    // long it is sold. Where it does not, nothing was held against anything
    // and the report must not read as if it had been.
    for stock in document.all_stock() {
        let parts = cut_from(document, stock);
        if stock.lengths.is_empty() && parts > 0 {
            let not_checked = if parts == 1 {
                "the length of the 1 part cut from it was".to_owned()
            } else {
                format!("the lengths of the {parts} parts cut from it were")
            };
            notes.push(format!(
                "no stocked lengths are listed for {}: {not_checked} not checked against what is \
                 sold",
                stock_label(stock)
            ));
        }
    }

    // A square part with its exact box, and the parts that have none.
    let mut boxes: Vec<(&Part, Extent)> = Vec::new();
    let mut not_tested: Vec<&Part> = Vec::new();
    for part in document.parts() {
        let Some(stock) = document.stock(&part.stock) else {
            // A document always holds the stock its parts name.
            continue;
        };
        for note in size_notes(part, stock) {
            warnings.push(format!("{} is {}", label(part), note.describe(units)));
        }
        match extent(part.size(stock), &part.placement) {
            Some(found) => boxes.push((part, found)),
            None => not_tested.push(part),
        }
    }

    for (index, (one, one_box)) in boxes.iter().enumerate() {
        for (other, other_box) in &boxes[index + 1..] {
            if overlaps(*one_box, *other_box) {
                let shown = |length| show(length, units).to_string();
                let space = shared(*one_box, *other_box).map_or_else(String::new, |[x, y, z]| {
                    format!(
                        ", sharing a space {} by {} by {}",
                        shown(x),
                        shown(y),
                        shown(z)
                    )
                });
                warnings.push(format!(
                    "{} and {} pass through each other{space}: a joint is still missing there, \
                     or one of them is misplaced",
                    label(one),
                    label(other)
                ));
            }
        }
    }

    if !not_tested.is_empty() {
        let (stand, they_pass) = if not_tested.len() == 1 {
            ("stands", "it passes")
        } else {
            ("stand", "they pass")
        };
        let named: Vec<String> = not_tested.iter().map(|part| label(part)).collect();
        // A note and not a warning: nothing is known to be wrong with such
        // a part, and a project that has one must be able to pass
        // `--strict`.
        notes.push(format!(
            "{} {stand} at a free angle, and this check cannot say whether {they_pass} through \
             anything: {}",
            count(not_tested.len(), "part"),
            named.join(", ")
        ));
    }
    (notes, warnings)
}

/// The size of the space two boxes share, along the world's X, Y and Z.
/// `None` if a difference does not fit, which the limits of a document rule
/// out.
fn shared(one: Extent, other: Extent) -> Option<[Length; 3]> {
    let mut sizes = [Length::ZERO; 3];
    for (size, axis) in sizes.iter_mut().zip(Axis::ALL) {
        let from = one.min.along(axis).max(other.min.along(axis));
        let to = one.max.along(axis).min(other.max.along(axis));
        *size = to.checked_sub(from)?;
    }
    Some(sizes)
}

#[cfg(test)]
mod tests {
    //! The stock here is made up for the tests, as in `kerf-core`'s and
    //! `kerf-io`'s own: round metric sizes that no catalogue lists. Real
    //! sizes live in `kerf-catalog`'s data files, each with its source.

    use kerf_core::{
        Angle, Category, Colour, Command, Dimension, Grain, Layer, LayerId, PartId, Placement,
        Point3, Side, Sizing, Species, SpeciesId, SpeciesKind, Stock, StockId,
    };

    use super::*;

    fn mm(millimetres: i64) -> Length {
        Length::from_nm(millimetres * Length::NM_PER_MM)
    }

    fn pine() -> Species {
        Species {
            id: SpeciesId::new("pine"),
            name: "Pine".to_owned(),
            kind: SpeciesKind::Softwood,
            colour: Colour::new(200, 170, 120),
        }
    }

    /// A made-up plank: 90 mm wide, 30 mm thick, sold 2,400 and 3,000 mm
    /// long.
    fn plank() -> Stock {
        Stock {
            id: StockId::new("plank"),
            name: "plank".to_owned(),
            category: Category::Dimension,
            width: Dimension::Fixed(mm(90)),
            thickness: Dimension::Fixed(mm(30)),
            suggested_length: mm(600),
            lengths: vec![mm(2400), mm(3000)],
            grain: Grain::AlongLength,
            species: Vec::new(),
            source: "made up for the tests".to_owned(),
        }
    }

    /// A made-up sheet: 18 mm thick, 1,200 mm wide at the most and 2,400 mm
    /// long. A part cut from it has its own width.
    fn sheet() -> Stock {
        Stock {
            id: StockId::new("sheet-18"),
            name: "18 mm sheet".to_owned(),
            category: Category::Sheet,
            width: Dimension::Free {
                suggested: mm(600),
                most: Some(mm(1200)),
            },
            thickness: Dimension::Fixed(mm(18)),
            suggested_length: mm(600),
            lengths: vec![mm(2400)],
            grain: Grain::AlongLength,
            species: Vec::new(),
            source: "made up for the tests".to_owned(),
        }
    }

    const FRAME: LayerId = LayerId::new(1);

    fn empty(units: Units) -> Document {
        Document::empty(units, pine(), "Frame").unwrap()
    }

    /// Adds a part of `stock`, 600 mm long, standing square with its origin
    /// at `at` millimetres, and returns its number.
    fn place(document: &mut Document, name: &str, stock: &Stock, at: [i64; 3]) -> PartId {
        let id = document.next_part_id();
        let part = Part::of_stock(
            id,
            name,
            stock,
            SpeciesId::new("pine"),
            FRAME,
            Placement::at(Point3::new(mm(at[0]), mm(at[1]), mm(at[2]))),
        );
        let command = Command::place(document, part, stock, &pine());
        document.apply(command).unwrap();
        id
    }

    fn report(document: &Document) -> Report {
        Report::of("bench.kerf", document)
    }

    /// Three planks that stand clear of each other in the first layer and a
    /// panel in a second, hidden and locked one. A third kind of stock is
    /// kept in the project with nothing cut from it.
    #[test]
    fn a_project_is_summed_up_by_layer_and_by_stock() {
        let mut document = empty(Units::Millimetres);
        // 200 mm apart along X, and a plank is 90 mm wide: clear.
        for along in [0, 200, 400] {
            place(&mut document, "Leg", &plank(), [along, 0, 0]);
        }
        let top = LayerId::new(2);
        document
            .apply(Command::add_layer(&document, Layer::new(top, "Top")))
            .unwrap();
        // Standing 1,000 mm along Y, far from the planks.
        let panel = place(&mut document, "Panel", &sheet(), [0, 1000, 0]);
        document
            .apply(Command::SetLayer {
                part: panel,
                layer: top,
            })
            .unwrap();
        for command in [
            Command::SetVisibility {
                layer: top,
                visibility: Visibility::Hidden,
            },
            Command::SetLocked {
                layer: top,
                locked: true,
            },
            Command::AddStock {
                stock: Stock {
                    id: StockId::new("block"),
                    name: "Block of \"anything\"".to_owned(),
                    ..plank()
                },
                at: 2,
            },
        ] {
            document.apply(command).unwrap();
        }

        let report = report(&document);
        assert_eq!(
            report.text(),
            "bench.kerf: 4 parts in 2 layers\n\
             units: millimetres\n\
             layer \"Frame\": 3 parts\n\
             layer \"Top\": 1 part (hidden, locked)\n\
             stock \"plank\": 3 parts\n\
             stock \"18 mm sheet\" (sheet-18): 1 part\n\
             stock \"Block of \\\"anything\\\"\" (block): no parts\n\
             no warnings"
        );
        assert!(report.warnings.is_empty());
    }

    #[test]
    fn an_empty_project_is_no_parts_in_one_layer() {
        for (units, words) in [
            (Units::FractionalInches, "fractional inches"),
            (Units::DecimalInches, "decimal inches"),
            (Units::Millimetres, "millimetres"),
        ] {
            assert_eq!(
                report(&empty(units)).text(),
                format!(
                    "bench.kerf: no parts in 1 layer\nunits: {words}\nlayer \"Frame\": no \
                     parts\nno warnings"
                )
            );
        }
    }

    /// A file's name can hold a line break, and the report is still one
    /// line for each thing it says.
    #[test]
    fn a_file_name_with_a_line_break_stays_on_one_line() {
        let report = Report::of("my\nbench.kerf", &empty(Units::Millimetres));
        assert_eq!(report.holds[0], "my bench.kerf: no parts in 1 layer");
        assert_eq!(report.text().lines().count(), 4);
    }

    /// Each thing `size_notes` can say, said of the part it is about, in
    /// the words `SizeNote::describe` gives.
    ///
    /// - The rail is 70 mm wide where its plank is 90: ripped.
    /// - The slat is 20 mm thick where its plank is 30: planed.
    /// - The beam is 3,200 mm long, and the longest plank sold is 3,000.
    /// - The panel is 1,300 mm wide, and its sheet gives 1,200 at the most.
    ///
    /// The parts stand 1,000 mm apart along Y, so none passes through
    /// another.
    #[test]
    fn a_part_that_is_not_its_stock_as_it_comes_is_warned_about() {
        let mut document = empty(Units::Millimetres);
        let rail = place(&mut document, "Rail", &plank(), [0, 0, 0]);
        let slat = place(&mut document, "Slat", &plank(), [0, 1000, 0]);
        let beam = place(&mut document, "Beam", &plank(), [0, 2000, 0]);
        let panel = place(&mut document, "Panel", &sheet(), [0, 3000, 0]);
        for command in [
            Command::SetSizing {
                part: rail,
                side: Side::Width,
                sizing: Sizing::Own(mm(70)),
            },
            Command::SetSizing {
                part: slat,
                side: Side::Thickness,
                sizing: Sizing::Own(mm(20)),
            },
            Command::SetLength {
                part: beam,
                length: mm(3200),
            },
            Command::SetSizing {
                part: panel,
                side: Side::Width,
                sizing: Sizing::Own(mm(1300)),
            },
        ] {
            document.apply(command).unwrap();
        }

        let report = report(&document);
        assert_eq!(
            report.warnings,
            [
                "part 1 \"Rail\" is ripped from 90 mm to 70 mm wide",
                "part 2 \"Slat\" is planed from 30 mm to 20 mm thick",
                "part 3 \"Beam\" is longer than the longest length listed: 3200 mm against 3000 mm",
                "part 4 \"Panel\" is wider than its stock: 1300 mm against 1200 mm",
            ]
        );
        let text = report.text();
        assert!(
            text.contains("\nwarning: part 1 \"Rail\" is ripped from 90 mm to 70 mm wide\n"),
            "{text}"
        );
        assert!(text.ends_with("\n4 warnings"), "{text}");
    }

    /// The sizes in a warning are shown in the project's units, and a size
    /// the units cannot write exactly is marked with `~`.
    ///
    /// One 64th of an inch is 396,875 nm. 90 mm is 90,000,000 / 396,875 =
    /// 226.77 of them, so the nearest is 227 = 3 x 64 + 35: 3 35/64 in, and
    /// not exactly. 70 mm is 176.38 of them, so the nearest is 176 = 2 x 64
    /// + 48: 2 48/64 = 2 3/4 in, and not exactly.
    ///
    /// In decimal inches: 90 / 25.4 = 3.54331 and 70 / 25.4 = 2.75591, to
    /// four places 3.5433 and 2.7559, neither exactly.
    #[test]
    fn a_size_in_a_warning_says_when_it_is_rounded() {
        for (units, said) in [
            (
                Units::FractionalInches,
                "part 1 \"Rail\" is ripped from ~3 35/64\" to ~2 3/4\" wide",
            ),
            (
                Units::DecimalInches,
                "part 1 \"Rail\" is ripped from ~3.5433\" to ~2.7559\" wide",
            ),
        ] {
            let mut document = empty(units);
            let rail = place(&mut document, "Rail", &plank(), [0, 0, 0]);
            document
                .apply(Command::SetSizing {
                    part: rail,
                    side: Side::Width,
                    sizing: Sizing::Own(mm(70)),
                })
                .unwrap();
            assert_eq!(report(&document).warnings, [said]);
        }
    }

    /// Two planks that share space are warned about once, as a pair, and
    /// two that only touch are not.
    ///
    /// A plank standing at the origin fills X from -45 to 45, Y from -15 to
    /// 15 and Z from 0 to 600 (90 wide, 30 thick, 600 long, with its origin
    /// in the middle of its bottom end).
    ///
    /// - The second stands 10 mm along X and 100 mm up: X from -35 to 55, Z
    ///   from 100 to 700. The two share X from -35 to 45, which is 80 mm, Y
    ///   over the whole 30 mm, and Z from 100 to 600, which is 500 mm.
    /// - The third stands 90 mm back along X: X from -135 to -45. Its face
    ///   at -45 lies against the first plank's, which is touching and not
    ///   passing through. From the second it is 10 mm clear.
    #[test]
    fn two_parts_that_pass_through_each_other_are_warned_about_once() {
        let mut document = empty(Units::Millimetres);
        place(&mut document, "Leg", &plank(), [0, 0, 0]);
        place(&mut document, "Brace", &plank(), [10, 0, 100]);
        place(&mut document, "Leg", &plank(), [-90, 0, 0]);

        assert_eq!(
            report(&document).warnings,
            [
                "part 1 \"Leg\" and part 2 \"Brace\" pass through each other, sharing a space \
                 80 mm by 30 mm by 500 mm: a joint is still missing there, or one of them is \
                 misplaced"
            ]
        );
    }

    /// One nanometre into each other is passing through, and the report
    /// says the size as nearly as the units write it: 0.000001 mm is shown
    /// as `~0 mm`.
    #[test]
    fn one_nanometre_into_each_other_is_passing_through() {
        let mut document = empty(Units::Millimetres);
        place(&mut document, "Leg", &plank(), [0, 0, 0]);
        let second = place(&mut document, "Leg", &plank(), [90, 0, 0]);
        assert!(report(&document).warnings.is_empty());

        // The second plank's face at X = 45 mm goes 1 nm into the first.
        let nearer = Point3::new(Length::from_nm(mm(90).nm() - 1), Length::ZERO, Length::ZERO);
        document
            .apply(Command::SetPlacement {
                part: second,
                placement: Placement::at(nearer),
            })
            .unwrap();
        assert_eq!(
            report(&document).warnings,
            [
                "part 1 \"Leg\" and part 2 \"Leg\" pass through each other, sharing a space ~0 \
                 mm by 30 mm by 600 mm: a joint is still missing there, or one of them is \
                 misplaced"
            ]
        );
    }

    /// A part at a free angle has no exact box. It is not tested, even
    /// where it plainly stands inside another part, and the report says so
    /// and names it.
    ///
    /// That is a note and not a warning. Nothing is known to be wrong with
    /// the part, so it is not counted, the last line still says "no
    /// warnings", and a project with such a part can pass `--strict`.
    #[test]
    fn parts_at_a_free_angle_are_noted_and_are_not_warnings() {
        let mut document = empty(Units::Millimetres);
        place(&mut document, "Leg", &plank(), [0, 0, 0]);
        let brace = place(&mut document, "Brace", &plank(), [0, 0, 0]);
        let turn = |document: &mut Document, part: PartId| {
            let mut placement = document.part(part).unwrap().placement.clone();
            placement.orientation = placement
                .orientation
                .turned(Axis::Z, Angle::from_degrees(30));
            document
                .apply(Command::SetPlacement { part, placement })
                .unwrap();
        };
        turn(&mut document, brace);
        let one = report(&document);
        assert_eq!(
            one.notes,
            [
                "1 part stands at a free angle, and this check cannot say whether it passes \
                 through anything: part 2 \"Brace\""
            ]
        );
        assert!(one.warnings.is_empty(), "{:?}", one.warnings);
        assert_eq!(
            one.text(),
            "bench.kerf: 2 parts in 1 layer\n\
             units: millimetres\n\
             layer \"Frame\": 2 parts\n\
             stock \"plank\": 2 parts\n\
             note: 1 part stands at a free angle, and this check cannot say whether it passes \
             through anything: part 2 \"Brace\"\n\
             no warnings"
        );

        let other = place(&mut document, "Strut", &plank(), [0, 1000, 0]);
        turn(&mut document, other);
        let two = report(&document);
        assert_eq!(
            two.notes,
            [
                "2 parts stand at a free angle, and this check cannot say whether they pass \
                 through anything: part 2 \"Brace\", part 3 \"Strut\""
            ]
        );
        assert!(two.warnings.is_empty(), "{:?}", two.warnings);
    }

    /// A made-up post that no yard's lengths are listed for: 90 mm square.
    fn post() -> Stock {
        Stock {
            id: StockId::new("post"),
            name: "post".to_owned(),
            width: Dimension::Fixed(mm(90)),
            thickness: Dimension::Fixed(mm(90)),
            lengths: Vec::new(),
            ..plank()
        }
    }

    /// A part is called too long only where its stock says how long it is
    /// sold. Where the stock lists no lengths, nothing was held against
    /// anything, and the report says so: once for each such stock that a
    /// part is cut from, with how many parts that is.
    ///
    /// - Two posts, one 600 mm long and one 6,000 mm. No post is 6 m long in
    ///   any yard, but the made-up post lists no lengths, so there is no
    ///   warning about it. There is one note for the two parts.
    /// - One offcut, of a stock whose key is not its name. One note, in the
    ///   singular, with the key.
    /// - A plank 3,200 mm long, where planks are sold up to 3,000 mm: the
    ///   warning there always was, and no note, because the plank lists its
    ///   lengths.
    /// - A third kind of stock with no lengths and no part cut from it: no
    ///   note, because no part's length went unchecked.
    ///
    /// The parts stand 1,000 mm apart along Y, so none passes through
    /// another. The notes come before the warnings, in the project's order
    /// of stock, and the last line counts the one warning and no note.
    #[test]
    fn stock_with_no_listed_lengths_is_noted_once_for_each_stock_in_use() {
        let mut document = empty(Units::Millimetres);
        place(&mut document, "Post", &post(), [0, 0, 0]);
        let tall = place(&mut document, "Tall post", &post(), [0, 1000, 0]);
        let offcuts = Stock {
            id: StockId::new("offcuts"),
            name: "Offcut bin".to_owned(),
            lengths: Vec::new(),
            ..plank()
        };
        place(&mut document, "Cleat", &offcuts, [0, 2000, 0]);
        let beam = place(&mut document, "Beam", &plank(), [0, 3000, 0]);
        for command in [
            Command::SetLength {
                part: tall,
                length: mm(6000),
            },
            Command::SetLength {
                part: beam,
                length: mm(3200),
            },
            Command::AddStock {
                stock: Stock {
                    id: StockId::new("unused"),
                    name: "unused".to_owned(),
                    lengths: Vec::new(),
                    ..plank()
                },
                at: 3,
            },
        ] {
            document.apply(command).unwrap();
        }

        let report = report(&document);
        assert_eq!(
            report.notes,
            [
                "no stocked lengths are listed for stock \"post\": the lengths of the 2 parts cut \
                 from it were not checked against what is sold",
                "no stocked lengths are listed for stock \"Offcut bin\" (offcuts): the length of \
                 the 1 part cut from it was not checked against what is sold",
            ]
        );
        assert_eq!(
            report.warnings,
            ["part 4 \"Beam\" is longer than the longest length listed: 3200 mm against 3000 mm"]
        );
        assert_eq!(
            report.text(),
            "bench.kerf: 4 parts in 1 layer\n\
             units: millimetres\n\
             layer \"Frame\": 4 parts\n\
             stock \"post\": 2 parts\n\
             stock \"Offcut bin\" (offcuts): 1 part\n\
             stock \"plank\": 1 part\n\
             stock \"unused\": no parts\n\
             note: no stocked lengths are listed for stock \"post\": the lengths of the 2 parts \
             cut from it were not checked against what is sold\n\
             note: no stocked lengths are listed for stock \"Offcut bin\" (offcuts): the length \
             of the 1 part cut from it was not checked against what is sold\n\
             warning: part 4 \"Beam\" is longer than the longest length listed: 3200 mm against \
             3000 mm\n\
             1 warning"
        );
    }

    /// A project where every stock in use lists its lengths has no such
    /// note, and neither has one with no parts.
    #[test]
    fn stock_that_lists_its_lengths_has_no_note() {
        let mut document = empty(Units::Millimetres);
        assert!(report(&document).notes.is_empty());
        place(&mut document, "Leg", &plank(), [0, 0, 0]);
        place(&mut document, "Panel", &sheet(), [0, 1000, 0]);
        let report = report(&document);
        assert!(report.notes.is_empty(), "{:?}", report.notes);
        assert!(!report.text().contains("note: "));
    }

    /// A part in a hidden layer is still a part: it is counted and tested.
    #[test]
    fn a_hidden_layer_is_checked_like_any_other() {
        let mut document = empty(Units::Millimetres);
        place(&mut document, "Leg", &plank(), [0, 0, 0]);
        place(&mut document, "Leg", &plank(), [10, 0, 0]);
        document
            .apply(Command::SetVisibility {
                layer: FRAME,
                visibility: Visibility::Hidden,
            })
            .unwrap();
        // X from -35 to 45 is 80 mm, and the whole 30 mm and 600 mm.
        assert_eq!(
            report(&document).warnings,
            [
                "part 1 \"Leg\" and part 2 \"Leg\" pass through each other, sharing a space 80 \
                 mm by 30 mm by 600 mm: a joint is still missing there, or one of them is \
                 misplaced"
            ]
        );
    }

    #[test]
    fn the_space_two_boxes_share_is_measured_along_each_axis() {
        let a_box = |min: [i64; 3], max: [i64; 3]| Extent {
            min: Point3::from_nm(min[0], min[1], min[2]),
            max: Point3::from_nm(max[0], max[1], max[2]),
        };
        // 4 to 10 is 6, 5 to 6 is 1, and 0 to 3 is 3.
        let sizes = shared(a_box([0, 0, 0], [10, 6, 3]), a_box([4, 5, -2], [20, 9, 8])).unwrap();
        assert_eq!(sizes.map(Length::nm), [6, 1, 3]);
    }
}
