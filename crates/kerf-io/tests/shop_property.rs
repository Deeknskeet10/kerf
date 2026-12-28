// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The layout's promises, over many made-up projects (SPEC milestone 3:
//! "No layout exceeds its board or mixes species").
//!
//! A small generator of its own, from a fixed seed, so every run makes the
//! same projects. Every stock is made up and says so; none is a size a mill
//! sells by (`AGENTS.md`).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;

use kerf_core::{
    Category, Colour, Contents, Dimension, Document, Grain, Layer, LayerId, Length, MAX_SIZE,
    Orientation, Part, PartId, Placement, Point3, Saw, Sizing, Species, SpeciesId, SpeciesKind,
    Stock, StockId, Units,
};
use kerf_io::shop::{Piece, Plan, Scope, plan, shopping_list};
use kerf_joints::{Derived, Registry, derive};

const MADE_UP: &str = "Made up for Kerf's layout property test. Not a size any mill sells by.";

/// xorshift64*: enough to make varied projects, and the same every run.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// A number from `low` to `high`, both included.
    fn within(&mut self, low: u64, high: u64) -> u64 {
        low + self.next() % (high - low + 1)
    }

    fn one_in(&mut self, count: u64) -> bool {
        self.next().is_multiple_of(count)
    }

    /// A length from `low` to `high` sixty-fourths of an inch.
    fn length(&mut self, low: u64, high: u64) -> Length {
        let count = i64::try_from(self.within(low, high)).unwrap();
        Length::from_nm(count * Length::SIXTY_FOURTH_INCH.nm())
    }
}

const INCH: u64 = 64;

fn made_up_stock(dice: &mut Dice, number: usize) -> Stock {
    let category = match dice.within(0, 5) {
        0 => Category::Board,
        1 => Category::Dimension,
        2 => Category::Other,
        3 | 4 => Category::Sheet,
        _ => Category::Hardwood,
    };
    let thickness = dice.length(16, 2 * INCH);
    let mut lengths: Vec<Length> = (0..dice.within(0, 4))
        .map(|_| dice.length(INCH, 200 * INCH))
        .collect();
    if dice.one_in(20) {
        lengths.push(MAX_SIZE);
    }
    lengths.sort_unstable();
    lengths.dedup();
    let (width, rough_thickness) = match category {
        Category::Sheet => {
            let most = dice.length(10 * INCH, 60 * INCH);
            lengths = if dice.one_in(6) {
                Vec::new()
            } else {
                vec![dice.length(20 * INCH, 100 * INCH)]
            };
            let most = (!dice.one_in(6)).then_some(most);
            (
                Dimension::Free {
                    suggested: most.unwrap_or(dice.length(INCH, 10 * INCH)),
                    most,
                },
                None,
            )
        }
        Category::Hardwood => (
            Dimension::Free {
                suggested: dice.length(INCH, 8 * INCH),
                most: None,
            },
            (!dice.one_in(3)).then(|| Length::from_nm(thickness.nm() + dice.length(0, 16).nm())),
        ),
        _ => (Dimension::Fixed(dice.length(INCH, 12 * INCH)), None),
    };
    Stock {
        id: StockId::new(format!("stock-{number}")),
        name: format!("{}x{}", dice.within(1, 12), dice.within(1, 12)),
        category,
        width,
        thickness: Dimension::Fixed(thickness),
        suggested_length: Length::from_nm(25_400_000),
        lengths,
        grain: Grain::AlongLength,
        species: Vec::new(),
        source: MADE_UP.to_owned(),
        rough_thickness,
    }
}

fn made_up_project(dice: &mut Dice) -> Document {
    let names = ["Ash", "beech", "Cherry", "ash", "Oak"];
    let species: Vec<Species> = (0..dice.within(1, 3))
        .map(|number| Species {
            id: SpeciesId::new(format!("species-{number}")),
            name: names[usize::try_from(dice.within(0, 4)).unwrap()].to_owned(),
            kind: SpeciesKind::Softwood,
            colour: Colour::new(200, 160, 120),
        })
        .collect();
    let stock: Vec<Stock> = (0..usize::try_from(dice.within(1, 5)).unwrap())
        .map(|number| made_up_stock(dice, number))
        .collect();
    let pick = |dice: &mut Dice, count: usize| {
        usize::try_from(dice.within(0, u64::try_from(count).unwrap() - 1)).unwrap()
    };
    let parts: Vec<Part> = (1..=dice.within(0, 30))
        .map(|id| {
            let of = &stock[pick(dice, stock.len())];
            let wood = species[pick(dice, species.len())].id.clone();
            let mut part = Part::of_stock(
                PartId::new(id),
                format!("Part {}", dice.within(1, 4)),
                of,
                wood,
                LayerId::new(dice.within(1, 2)),
                Placement {
                    origin: Point3::default(),
                    orientation: Orientation::default(),
                },
            );
            part.length = if dice.one_in(40) {
                MAX_SIZE
            } else {
                dice.length(1, 150 * INCH)
            };
            match of.width {
                Dimension::Free { .. } => part.width = Sizing::Own(dice.length(1, 70 * INCH)),
                _ if dice.one_in(5) => part.width = Sizing::Own(dice.length(1, 6 * INCH)),
                _ => {}
            }
            part
        })
        .collect();
    Document::new(Contents {
        units: Units::FractionalInches,
        default_species: species[0].id.clone(),
        stock,
        species,
        layers: vec![
            Layer::new(LayerId::new(1), "One"),
            Layer::new(LayerId::new(2), "Two"),
        ],
        parts,
        joints: Vec::new(),
        saw: Saw {
            kerf: dice.length(0, INCH),
            allow_kerf: !dice.one_in(3),
        },
    })
    .unwrap()
}

fn made_up_scope(dice: &mut Dice, document: &Document) -> Scope {
    match dice.within(0, 6) {
        0 => Scope::Layers(vec![LayerId::new(dice.within(1, 3))]),
        1 => Scope::Parts(
            document
                .parts()
                .iter()
                .map(|part| part.id)
                .filter(|_| dice.one_in(2))
                .chain([PartId::new(999)])
                .collect(),
        ),
        _ => Scope::Project,
    }
}

/// What pieces end to end take, with one allowance between neighbours.
fn taken(lengths: impl Iterator<Item = Length>, allowance: Length) -> i128 {
    let (mut sum, mut count) = (0_i128, 0_i128);
    for length in lengths {
        sum += i128::from(length.nm());
        count += 1;
    }
    sum + (count - 1).max(0) * i128::from(allowance.nm())
}

/// Every promise of the plan for one project. Gives how often the
/// shortest-board bound of one board for each part was beaten, for the
/// report.
fn check(document: &Document, made: &Plan, scope: &Scope) -> (usize, usize) {
    let allowance = made.saw.allowance();
    let wood_of = |id: PartId| {
        let part = document.part(id).unwrap();
        (part.species.clone(), part.stock.clone())
    };
    let mut seen: BTreeMap<PartId, usize> = BTreeMap::new();
    let mut count = |id: PartId| *seen.entry(id).or_default() += 1;
    let mut over_one_each = (0, 0);

    for entry in &made.boards {
        let stock = document.stock(&entry.stock).unwrap();
        let mut all: Vec<Piece> = Vec::new();
        for board in &entry.boards {
            assert!(stock.lengths.contains(&board.length), "a listed length");
            let used = taken(board.pieces.iter().map(|piece| piece.length), allowance);
            assert!(
                used <= i128::from(board.length.nm()),
                "a board holds its parts"
            );
            let left = (i128::from(board.length.nm()) - used - i128::from(allowance.nm())).max(0);
            assert_eq!(
                i128::from(board.left_over.nm()),
                left,
                "left over as the ADR words it"
            );
            assert!(!board.pieces.is_empty());
            all.extend(&board.pieces);
        }
        let longest_listed = stock.longest().unwrap();
        for piece in &entry.too_long {
            assert!(piece.length > longest_listed);
            count(piece.part);
        }
        for piece in &all {
            assert!(piece.length <= longest_listed);
            assert_eq!(
                wood_of(piece.part),
                (entry.species.clone(), entry.stock.clone())
            );
            count(piece.part);
        }
        // Never more than one board for each part of the shortest length
        // that holds the longest of them, which is a board every try fits.
        if let Some(longest) = all.iter().map(|piece| piece.length).max() {
            let start = stock
                .lengths
                .iter()
                .copied()
                .find(|each| *each >= longest)
                .unwrap();
            let bought: i128 = entry
                .boards
                .iter()
                .map(|board| i128::from(board.length.nm()))
                .sum();
            let bound = i128::try_from(all.len()).unwrap() * i128::from(start.nm());
            assert!(
                bought <= bound,
                "no more than a board of {start:?} for each part"
            );
            assert!(entry.boards.len() <= all.len());
            // The brief's tighter bound, one board for each part at the
            // shortest length that holds that part: counted, not held,
            // because the ADR's rule does not keep it (see the report).
            let each: i128 = all
                .iter()
                .map(|piece| {
                    let holds = stock
                        .lengths
                        .iter()
                        .find(|each| **each >= piece.length)
                        .unwrap();
                    i128::from(holds.nm())
                })
                .sum();
            over_one_each.1 += 1;
            if bought > each {
                over_one_each.0 += 1;
            }
        }
    }
    for entry in &made.unlisted {
        let stock = document.stock(&entry.stock).unwrap();
        assert!(stock.lengths.is_empty() || stock.category == Category::Sheet);
        let total: i128 = entry
            .pieces
            .iter()
            .map(|piece| i128::from(piece.length.nm()))
            .sum();
        assert_eq!(i128::from(entry.total.nm()), total);
        for piece in &entry.pieces {
            assert_eq!(
                wood_of(piece.part),
                (entry.species.clone(), entry.stock.clone())
            );
            count(piece.part);
        }
    }
    for entry in &made.sheets {
        for sheet in &entry.sheets {
            let across = taken(sheet.strips.iter().map(|strip| strip.width), allowance);
            assert!(
                across <= i128::from(entry.width.nm()),
                "a sheet holds its strips"
            );
            for strip in &sheet.strips {
                assert!(strip.width <= entry.width);
                let along = taken(strip.pieces.iter().map(|piece| piece.length), allowance);
                assert!(
                    along <= i128::from(entry.length.nm()),
                    "a strip holds its parts"
                );
                for piece in &strip.pieces {
                    assert_eq!(
                        wood_of(piece.part),
                        (entry.species.clone(), entry.stock.clone())
                    );
                    let part = document.part(piece.part).unwrap();
                    let size = part.size(document.stock(&part.stock).unwrap());
                    assert!(size.width <= strip.width, "a part no wider than its strip");
                    count(piece.part);
                }
            }
        }
        for part in &entry.too_big {
            assert_eq!(wood_of(*part), (entry.species.clone(), entry.stock.clone()));
            count(*part);
        }
    }
    for entry in &made.hardwood {
        for part in &entry.parts {
            assert_eq!(wood_of(*part), (entry.species.clone(), entry.stock.clone()));
            count(*part);
        }
    }
    // Every part in scope exactly once, and nothing else.
    let in_scope: Vec<PartId> = document
        .parts()
        .iter()
        .filter(|part| scope.covers(part))
        .map(|part| part.id)
        .collect();
    assert_eq!(seen.keys().copied().collect::<Vec<_>>(), {
        let mut sorted = in_scope.clone();
        sorted.sort_unstable();
        sorted
    });
    assert!(seen.values().all(|times| *times == 1), "each part once");
    over_one_each
}

#[test]
fn no_layout_exceeds_its_board_mixes_woods_or_loses_a_part() {
    let mut dice = Dice(SEED);
    let registry = Registry::builtin();
    let (mut beaten, mut laid) = (0, 0);
    for round in 0..500 {
        let document = made_up_project(&mut dice);
        let scope = made_up_scope(&mut dice, &document);
        let derived = if round % 2 == 0 {
            derive(&document, &registry)
        } else {
            Derived::default()
        };
        let made = plan(&document, &derived, &scope);
        let (over, of) = check(&document, &made, &scope);
        beaten += over;
        laid += of;
        // The shopping list has one line for each entry of the plan.
        let entries =
            made.boards.len() + made.unlisted.len() + made.sheets.len() + made.hardwood.len();
        assert_eq!(shopping_list(&document, &made).lines.len(), entries);
    }
    assert!(
        laid > 200,
        "enough boards were laid out to mean something: {laid}"
    );
    eprintln!("one board for each part was cheaper in {beaten} of {laid} layouts");
}

/// The seed: any number but nothing, fixed so that every run is the same.
const SEED: u64 = 0x5eed_4b45_5246;
