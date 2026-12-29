// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `validate`: what a project holds, and what to look at before cutting.
//!
//! The report is lines of plain words, each whole by itself so that it can
//! be searched for: the project, its units, its saw, each layer, each kind
//! of stock, then one line for each note, one for each warning, and a last
//! line that counts the warnings.
//!
//! A warning is something the user should know before wood is cut. It is
//! not always a fault: a part ripped narrower than its stock is a real step
//! in the shop, and the user is told so that it is not a surprise there.
//! The project is worked out by `kerf_joints::derive` first, and the
//! warnings are, in this order:
//!
//! - What `kerf_core::size_notes` says about a part's blank, the wood it is
//!   cut from once its joints have grown it
//!   (`docs/adr/0013-what-a-joint-does-to-a-part.md`): ripped, planed,
//!   larger than its stock gives, longer than the stock is sold. The words
//!   are `SizeNote::describe`'s, the same the app shows, in the project's
//!   units.
//! - Each joint that does not fit, in its own words (`Says::show`), with
//!   its number, its kind and its two parts. It cuts nothing, so the
//!   lengths to cut of its parts are missing what it would add.
//! - Each warning a joint that fits gives, in its own words.
//! - Finished parts that share space, by `kerf_joints::clashes`: two
//!   tenons that meet inside a leg, or two parts standing in one place.
//!   Where no joint is between the two, the report adds that a joint is
//!   missing there or a part is misplaced. Parts that only touch are not
//!   warned about, and parts one nanometre into each other are.
//! - A pair of parts the kernel could not measure against each other. It
//!   may clash, and the user should know that before cutting.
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

use kerf_core::{Document, Part, PartId, Stock, Units, Visibility, size_notes};
use kerf_geom::Stance;
use kerf_joints::{JointState, Level, Registry, clashes, derive};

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
    /// one for its saw, one for each layer and one for each kind of stock.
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
            saw_in_words(document),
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

/// The saw, as one line: its kerf in the project's units, with `~` before
/// it where those units cannot write it exactly, and whether a cutting
/// layout leaves room for it.
fn saw_in_words(document: &Document) -> String {
    let saw = document.saw();
    let allowed = if saw.allow_kerf {
        "allowed"
    } else {
        "not allowed"
    };
    format!(
        "saw: a {} kerf, {allowed} for in cutting layouts",
        kerf_core::units::show(saw.kerf, document.units())
    )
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
/// through another. The warnings: the size notes part by part, then each
/// joint that does not fit or warns, then the pairs that run into each
/// other, then the pairs that could not be measured.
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

    let registry = Registry::builtin();
    let derived = derive(document, &registry);

    // What each part's blank comes to, judged on the blank: a part housed
    // into another is not ripped for the width its joint adds.
    let mut not_tested: Vec<&Part> = Vec::new();
    for part in document.parts() {
        let Some(stock) = document.stock(&part.stock) else {
            // A document always holds the stock its parts name.
            continue;
        };
        let notes = derived
            .parts
            .get(&part.id)
            .map_or_else(|| size_notes(part, stock), |shaped| shaped.notes.clone());
        for note in notes {
            warnings.push(format!("{} is {}", label(part), note.describe(units)));
        }
        if Stance::of(&part.placement).is_none() {
            not_tested.push(part);
        }
    }

    // Each joint that does not fit, and each warning of one that does, in
    // the joint's own words.
    for joint in document.joints() {
        let Some(worked) = derived.joints.get(&joint.id) else {
            continue;
        };
        let [one, other] = joint.meeting.parts();
        let named = format!(
            "{} ({}) between {} and {}",
            joint.id,
            joint.kind,
            part_label(document, one),
            part_label(document, other)
        );
        match &worked.state {
            JointState::DoesNotFit(why) => {
                warnings.push(format!("{named} does not fit: {}", why.show(document)));
            }
            JointState::Fits => {
                for finding in &worked.findings {
                    let line = format!("{named}: {}", finding.says.show(document));
                    match finding.level {
                        // A joint that fits has nothing wrong; were one
                        // here it would be a warning at the least.
                        Level::Wrong | Level::Warning => warnings.push(line),
                        // A note is advice, and a project with only notes
                        // passes `--strict`.
                        Level::Note => notes.push(line),
                    }
                }
            }
        }
    }

    // Finished parts that share space: two tenons that meet inside a leg,
    // or two parts standing in one place with no joint between them.
    let found = clashes(document, &derived);
    for clash in &found.found {
        let [one, other] = clash.parts;
        let hint = if clash.inside.is_none() && document.joint_between(one, other).is_none() {
            " A joint is still missing there, or one of them is misplaced."
        } else {
            ""
        };
        // The pair is said once, by number and name, so the clash's own
        // sentence, which names them again by name alone, is not used.
        let inside = clash.inside.map_or_else(String::new, |inside| {
            format!(" inside {}", part_label(document, inside))
        });
        warnings.push(format!(
            "{} and {} run into each other{inside}.{hint}",
            part_label(document, one),
            part_label(document, other),
        ));
    }
    for (pair, why) in &found.unmeasured {
        warnings.push(unmeasured(document, *pair, why));
    }
    // The clash check counts the parts it left out for standing at a free
    // angle, and the count is its; the parts are named here.
    if found.left_out > 0 {
        let (stand, they_pass) = if found.left_out == 1 {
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
            count(found.left_out, "part"),
            named.join(", ")
        ));
    }
    (notes, warnings)
}

/// The warning for two parts whose shared space the kernel could not
/// measure, `why` being what it said. A warning and not a note: they may
/// run into each other, and wood should not be cut until that is known.
fn unmeasured(document: &Document, [one, other]: [PartId; 2], why: &str) -> String {
    format!(
        "{} and {} could not be measured against each other, so they may run into each other: \
         {}",
        part_label(document, one),
        part_label(document, other),
        crate::one_line(why)
    )
}

/// A part of `document` as a warning names it, by its number: as
/// [`label`] for a part the document holds, and by the number alone for
/// one it does not, which a document's rules leave no room for.
fn part_label(document: &Document, part: PartId) -> String {
    document.part(part).map_or_else(|| part.to_string(), label)
}

#[cfg(test)]
mod tests {
    //! The stock here is made up for the tests, as in `kerf-core`'s and
    //! `kerf-io`'s own: round metric sizes that no catalogue lists. Real
    //! sizes live in `kerf-catalog`'s data files, each with its source.

    use kerf_core::{
        Angle, Axis, Category, Colour, Command, Dimension, Grain, Layer, LayerId, Length, PartId,
        Placement, Point3, Side, Sizing, Species, SpeciesId, SpeciesKind, Stock, StockId,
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
            rough_thickness: None,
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
            rough_thickness: None,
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
             saw: a 3.175 mm kerf, allowed for in cutting layouts\n\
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
        // A new project's saw has a kerf of 1/8 in: 0.125 in, and
        // 25.4 / 8 = 3.175 mm. Each is exact in its units.
        for (units, words, kerf) in [
            (Units::FractionalInches, "fractional inches", "1/8\""),
            (Units::DecimalInches, "decimal inches", "0.125\""),
            (Units::Millimetres, "millimetres", "3.175 mm"),
        ] {
            assert_eq!(
                report(&empty(units)).text(),
                format!(
                    "bench.kerf: no parts in 1 layer\nunits: {words}\nsaw: a {kerf} kerf, \
                     allowed for in cutting layouts\nlayer \"Frame\": no parts\nno warnings"
                )
            );
        }
    }

    /// A kerf the project's units cannot write exactly is shown rounded,
    /// with `~`, and a saw that is not allowed for says so. 3 mm is
    /// 3,000,000 nm. In 64ths of an inch, of 396,875 nm each: 7 are
    /// 2,778,125 nm, 221,875 short; 8 are 3,175,000 nm, 175,000 over. So
    /// the nearest is 8/64 = 1/8 in, and it is not 3 mm.
    #[test]
    fn the_saw_is_said_in_the_projects_units_and_marked_when_rounded() {
        let mut document = empty(Units::FractionalInches);
        document
            .apply(kerf_core::Command::SetSaw(kerf_core::Saw {
                kerf: Length::from_nm(3_000_000),
                allow_kerf: false,
            }))
            .unwrap();
        assert_eq!(
            report(&document).holds[2],
            "saw: a ~1/8\" kerf, not allowed for in cutting layouts"
        );
        document
            .apply(Command::SetUnits(Units::Millimetres))
            .unwrap();
        assert_eq!(
            report(&document).holds[2],
            "saw: a 3 mm kerf, not allowed for in cutting layouts"
        );
    }

    /// A file's name can hold a line break, and the report is still one
    /// line for each thing it says.
    #[test]
    fn a_file_name_with_a_line_break_stays_on_one_line() {
        let report = Report::of("my\nbench.kerf", &empty(Units::Millimetres));
        assert_eq!(report.holds[0], "my bench.kerf: no parts in 1 layer");
        assert_eq!(report.text().lines().count(), 5);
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
    ///
    /// The words are the clash check's own (`kerf_joints::Clash::says`),
    /// and since no joint is between the two, the report adds what that
    /// means. Until milestone 2 the line gave the size of the box the two
    /// shared; the clash check measures a volume, which is not a size a
    /// woodworker reads, and the line no longer gives it.
    #[test]
    fn two_parts_that_pass_through_each_other_are_warned_about_once() {
        let mut document = empty(Units::Millimetres);
        place(&mut document, "Leg", &plank(), [0, 0, 0]);
        place(&mut document, "Brace", &plank(), [10, 0, 100]);
        place(&mut document, "Leg", &plank(), [-90, 0, 0]);

        assert_eq!(
            report(&document).warnings,
            [
                "part 1 \"Leg\" and part 2 \"Brace\" run into each other. A joint is still \
                 missing there, or one of them is misplaced."
            ]
        );
    }

    /// One nanometre into each other is running into each other: the two
    /// share 1 nm x 30 mm x 600 mm, 0.018 mm3, more than the 1e-6 mm3 that
    /// ADR 0014 counts as nothing.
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
                "part 1 \"Leg\" and part 2 \"Leg\" run into each other. A joint is still missing \
                 there, or one of them is misplaced."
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
             saw: a 3.175 mm kerf, allowed for in cutting layouts\n\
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
             saw: a 3.175 mm kerf, allowed for in cutting layouts\n\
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
                "part 1 \"Leg\" and part 2 \"Leg\" run into each other. A joint is still missing \
                 there, or one of them is misplaced."
            ]
        );
    }

    // -----------------------------------------------------------------------
    // Joints
    // -----------------------------------------------------------------------
    //
    // The projects below are `kerf_joints::made_up`'s: a rail 3 1/2 in wide
    // and 1 1/2 in thick into a post 3 1/2 in square, both made up and on
    // the 1/64 in grid. The kind is the mortise and tenon, found through the
    // registry by the key a file names it by. Its defaults for this rail,
    // from its own module: 1/2 in thick (a third of 1 1/2), 1 3/4 in wide
    // (half of 3 1/2) and 2 1/2 in long (five times 1/2).

    use kerf_joints::made_up::{self, inches_64, plus};

    const KIND: &str = "mortise-and-tenon";

    fn rail() -> Stock {
        made_up::stock("rail", inches_64(224), inches_64(96))
    }

    fn square_post() -> Stock {
        made_up::stock("post", inches_64(224), inches_64(224))
    }

    /// A rail along +X into a post 30 in tall, its upper edge 26 in up, with
    /// a mortise and tenon between them, and `settings` set on it.
    fn rail_into_post(settings: Vec<kerf_core::Setting>) -> Document {
        let registry = Registry::builtin();
        let kind = registry.kind(KIND).unwrap();
        made_up::joined(
            kind,
            vec![rail(), square_post()],
            made_up::rail_and_post(
                &rail(),
                &square_post(),
                inches_64(1280),
                inches_64(1920),
                inches_64(1664),
                false,
            ),
            settings,
        )
        .unwrap()
    }

    fn length_setting(key: &str, sixty_fourths: i64) -> kerf_core::Setting {
        kerf_core::Setting::new(key, kerf_core::Value::Length(inches_64(sixty_fourths)))
    }

    /// A tenon set 4 in long into a post 3 1/2 in deep does not fit, and the
    /// report says so in the joint's own words: 4 - 3 1/2 = 1/2 in too long.
    /// Its parts do not run into each other, since a joint that does not fit
    /// cuts nothing and grows nothing.
    #[test]
    fn a_joint_that_does_not_fit_is_a_warning_in_its_own_words() {
        let document = rail_into_post(vec![length_setting("length", 256)]);
        let report = report(&document);
        assert_eq!(
            report.warnings,
            [
                "joint 1 (mortise-and-tenon) between part 1 \"Rail\" and part 2 \"Post\" does \
                 not fit: The tenon is 1/2\" longer than Post is deep. Make it shorter, or make \
                 it a through tenon."
            ]
        );
        assert!(
            report.text().ends_with(
                "\nwarning: joint 1 (mortise-and-tenon) between part 1 \"Rail\" and part 2 \
                 \"Post\" does not fit: The tenon is 1/2\" longer than Post is deep. Make it \
                 shorter, or make it a through tenon.\n1 warning"
            ),
            "{}",
            report.text()
        );
    }

    /// A kind's parameter label, help and choices' labels may hold
    /// `{first}` and `{second}`, filled in by `kerf_joints::naming`. The
    /// report prints none of those texts: it names a joint by its kind's
    /// key and its parts by name, and says a refusal or a finding in the
    /// joint's own words, which the kind has already written with the
    /// parts' names (`Says::show`). This holds that it stays so, over every
    /// case and every refusal of every kind: a report that came to quote a
    /// label raw would fail here, and should fill it in through `naming`.
    #[test]
    fn no_report_prints_a_word_that_stands_for_a_part() {
        use kerf_joints::{FIRST_PART, SECOND_PART};
        let registry = Registry::builtin();
        let mut looked = 0;
        for kind in registry.kinds() {
            let documents = kind
                .cases()
                .into_iter()
                .map(|case| (case.name, case.document))
                .chain(
                    kind.refusals()
                        .into_iter()
                        .map(|refusal| (refusal.case.name, refusal.case.document)),
                );
            for (name, document) in documents {
                looked += 1;
                let text = report(&document).text();
                assert!(
                    !text.contains(FIRST_PART) && !text.contains(SECOND_PART),
                    "{}, \"{name}\": {text}",
                    kind.key()
                );
            }
        }
        assert!(looked >= 10, "looked at {looked} reports");
    }

    /// Every refusal of every kind in the registry is one warning, which
    /// names the joint, its kind and its two parts, and ends in the words
    /// the kind gives for it.
    #[test]
    fn every_refusal_of_every_kind_is_a_warning() {
        let registry = Registry::builtin();
        for kind in registry.kinds() {
            for refusal in kind.refusals() {
                let document = &refusal.case.document;
                let joint = &document.joints()[0];
                let [one, other] = joint.meeting.parts();
                let expected = format!(
                    "{} ({}) between {} and {} does not fit: {}",
                    joint.id,
                    kind.key(),
                    part_label(document, one),
                    part_label(document, other),
                    refusal.says
                );
                // A refusal's parts may have other things said of them: a
                // part ripped narrower than its stock, said before the
                // joints, or two parts standing in each other, as a butt
                // does whose rail was pushed into its post, said after
                // them. Those are other tests'. Of the joint there is this
                // one warning and no other.
                let warnings = report(document).warnings;
                let of_joints: Vec<&String> = warnings
                    .iter()
                    .filter(|warning| warning.starts_with("joint "))
                    .collect();
                assert_eq!(of_joints, [&expected], "{}", refusal.case.name);
            }
        }
    }

    /// A tenon set 1 in long holds less than five times its thickness of
    /// 1/2 in, 2 1/2 in: the joint fits, and its warning is the report's.
    #[test]
    fn a_warning_of_a_joint_that_fits_is_a_warning() {
        let document = rail_into_post(vec![length_setting("length", 64)]);
        assert_eq!(
            report(&document).warnings,
            [
                "joint 1 (mortise-and-tenon) between part 1 \"Rail\" and part 2 \"Post\": The \
                 tenon goes 1\" into Post, less than five times its thickness: a tenon up to 2 \
                 1/2\" fits here and holds better."
            ]
        );
        // With its defaults the same joint has nothing to say.
        assert!(report(&rail_into_post(Vec::new())).warnings.is_empty());
    }

    /// What a kind says of a joint that fits is a warning where the kind
    /// calls it a warning and a note where it calls it a note, over every
    /// case of every kind. A note is not held against the project: a
    /// miter's advice to plan a spline must not fail `--strict`.
    #[test]
    fn a_note_of_a_joint_is_a_note_and_not_a_warning() {
        let registry = Registry::builtin();
        let mut notes = 0;
        for kind in registry.kinds() {
            for case in kind.cases() {
                let document = &case.document;
                let derived = derive(document, &registry);
                let worked = &derived.joints[&document.joints()[0].id];
                let said = |level: Level| -> Vec<String> {
                    worked
                        .findings
                        .iter()
                        .filter(|finding| finding.level == level)
                        .map(|finding| finding.says.show(document))
                        .collect()
                };
                let found = report(document);
                let among = |lines: &[String], words: &str| {
                    lines
                        .iter()
                        .any(|line| line.starts_with("joint ") && line.ends_with(words))
                };
                for words in said(Level::Note) {
                    notes += 1;
                    assert!(among(&found.notes, &words), "{}: {words}", case.name);
                    assert!(!among(&found.warnings, &words), "{}: {words}", case.name);
                }
                for words in said(Level::Warning) {
                    assert!(among(&found.warnings, &words), "{}: {words}", case.name);
                    assert!(!among(&found.notes, &words), "{}: {words}", case.name);
                }
            }
        }
        assert!(notes > 0, "no case of any kind has a note to try this on");
    }

    /// Two rails into one post from two of its sides, at the same height and
    /// both centred. Each tenon is 2 1/2 in long from a face 1 3/4 in from
    /// the post's middle, so each reaches 3/4 in past the middle, and each is
    /// centred across the other's way in: they meet inside the post.
    ///
    /// The second rail runs along +Y from the post's back face, at Y = 1 3/4
    /// in; its middle is in line with the post's, at X = 0, and its origin
    /// is half its width, 1 3/4 in, below its upper edge at 26 in.
    #[test]
    fn two_tenons_that_meet_inside_a_post_are_a_warning() {
        let registry = Registry::builtin();
        let kind = registry.kind(KIND).unwrap();
        let mut parts = made_up::rail_and_post(
            &rail(),
            &square_post(),
            inches_64(1280),
            inches_64(1920),
            inches_64(1664),
            false,
        );
        let along_y = made_up::lying(plus(kerf_core::Axis::Z), plus(kerf_core::Axis::Y)).unwrap();
        parts.push(made_up::part(
            3,
            "Side rail",
            &rail(),
            inches_64(1280),
            along_y,
            Point3::new(Length::ZERO, inches_64(112), inches_64(1664 - 112)),
        ));
        let mut document =
            made_up::document(vec![rail(), square_post()], parts, Vec::new()).unwrap();
        for one in [PartId::new(1), PartId::new(3)] {
            let meeting = kerf_joints::detect(&document, one, PartId::new(2)).unwrap();
            let joint = kerf_joints::new_joint(&document, kind, meeting);
            document
                .apply(Command::add_joint(&document, joint))
                .unwrap();
        }
        assert_eq!(
            report(&document).warnings,
            [
                "part 1 \"Rail\" and part 3 \"Side rail\" run into each other inside part 2 \
                 \"Post\"."
            ]
        );
    }

    /// A pair the kernel could not measure is a warning, since it may clash,
    /// and names both parts and what the kernel said, on one line.
    #[test]
    fn a_pair_that_could_not_be_measured_is_a_warning() {
        let mut document = empty(Units::Millimetres);
        place(&mut document, "Leg", &plank(), [0, 0, 0]);
        place(&mut document, "Brace", &plank(), [0, 1000, 0]);
        assert_eq!(
            unmeasured(
                &document,
                [PartId::new(1), PartId::new(2)],
                "the kernel\ngave up"
            ),
            "part 1 \"Leg\" and part 2 \"Brace\" could not be measured against each other, so \
             they may run into each other: the kernel gave up"
        );
    }
}
