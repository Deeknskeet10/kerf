// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The document's rules, its commands and its history, tested together.
//!
//! The stock here is made up for the tests: round metric sizes that no
//! catalogue lists. Real sizes live in `kerf-catalog`'s data files.

use crate::{
    Angle, Axis, Category, Colour, Command, Contents, Dimension, Document, Editor, Grain, GroupId,
    Layer, LayerId, Length, MAX_REACH, MAX_SIZE, ModelError, Part, PartId, PartSize, Placement,
    Point3, Saw, Side, SizeNote, Sizing, Species, SpeciesId, SpeciesKind, Stock, StockId,
    TextFault, Units, Visibility, size_notes,
};

fn mm(millimetres: i64) -> Length {
    Length::from_nm(millimetres * Length::NM_PER_MM)
}

/// A made-up plank that comes 90 mm wide and 30 mm thick.
fn plank() -> Stock {
    Stock {
        id: StockId::new("plank"),
        name: "Plank".to_owned(),
        category: Category::Dimension,
        width: Dimension::Fixed(mm(90)),
        thickness: Dimension::Fixed(mm(30)),
        suggested_length: mm(600),
        lengths: vec![mm(2400), mm(3000)],
        grain: Grain::AlongLength,
        species: vec![SpeciesId::new("pine")],
        source: "made up for the tests".to_owned(),
        rough_thickness: None,
    }
}

/// A made-up sheet, 18 mm thick, 1200 mm wide and 2400 mm long. A part cut
/// from it has a width of its own, and starts 600 mm wide.
fn sheet() -> Stock {
    Stock {
        id: StockId::new("sheet"),
        name: "Sheet".to_owned(),
        category: Category::Sheet,
        width: Dimension::Free {
            suggested: mm(600),
            most: Some(mm(1200)),
        },
        thickness: Dimension::Fixed(mm(18)),
        suggested_length: mm(600),
        lengths: vec![mm(2400)],
        grain: Grain::AlongLength,
        species: vec![SpeciesId::new("birch-ply")],
        source: "made up for the tests".to_owned(),
        rough_thickness: None,
    }
}

/// A made-up panel that is sold by a name and comes anywhere from 17 mm to
/// 19 mm thick, as a sheet of plywood comes between the two limits of its
/// standard. Its width is the part's own, up to 1200 mm.
fn panel() -> Stock {
    Stock {
        id: StockId::new("panel"),
        name: "Panel".to_owned(),
        thickness: Dimension::Range {
            least: mm(17),
            most: mm(19),
        },
        ..sheet()
    }
}

fn species(key: &str, name: &str) -> Species {
    Species {
        id: SpeciesId::new(key),
        name: name.to_owned(),
        kind: SpeciesKind::Softwood,
        colour: Colour::new(200, 170, 120),
    }
}

fn pine() -> Species {
    species("pine", "Pine")
}

fn oak() -> Species {
    species("oak", "Oak")
}

const FRAME: LayerId = LayerId::new(1);
const TOP: LayerId = LayerId::new(2);

fn part(number: u64, stock: &Stock) -> Part {
    Part::of_stock(
        PartId::new(number),
        format!("Part {number}"),
        stock,
        SpeciesId::new("pine"),
        FRAME,
        Placement::default(),
    )
}

/// Two layers, two kinds of stock, two species, and one plank, part 1.
fn document() -> Document {
    Document::new(Contents {
        units: Units::FractionalInches,
        default_species: SpeciesId::new("pine"),
        stock: vec![plank(), sheet()],
        species: vec![pine(), oak()],
        layers: vec![Layer::new(FRAME, "Frame"), Layer::new(TOP, "Top")],
        parts: vec![part(1, &plank())],
        joints: Vec::new(),
        saw: Saw::default(),
    })
    .unwrap()
}

fn contents() -> Contents {
    document().contents().clone()
}

fn refused(change: impl FnOnce(&mut Contents)) -> ModelError {
    let mut contents = contents();
    change(&mut contents);
    Document::new(contents).unwrap_err()
}

/// The refusal for a change to a part in the locked layer `layer`.
fn locked_layer(layer: LayerId, name: &str) -> ModelError {
    ModelError::LayerLocked {
        layer,
        name: name.to_owned(),
    }
}

/// The refusal for removing the layer `layer` while it holds parts.
fn in_use(layer: LayerId, name: &str) -> ModelError {
    ModelError::LayerInUse {
        layer,
        name: name.to_owned(),
    }
}

const ONE: PartId = PartId::new(1);

#[test]
fn an_empty_document_has_one_layer_and_no_parts() {
    let empty = Document::empty(Units::Millimetres, pine(), "Parts").unwrap();
    assert_eq!(empty.layers(), [Layer::new(LayerId::new(1), "Parts")]);
    assert!(empty.parts().is_empty());
    assert!(empty.all_stock().is_empty());
    assert_eq!(empty.default_species(), &SpeciesId::new("pine"));
    assert_eq!(empty.units(), Units::Millimetres);
    assert_eq!(empty.next_part_id(), PartId::new(1));
    assert_eq!(empty.next_layer_id(), LayerId::new(2));
}

#[test]
fn a_document_answers_questions_about_its_parts() {
    let document = document();
    assert_eq!(document.part(ONE).unwrap().name, "Part 1");
    assert_eq!(document.part(PartId::new(9)), None);
    assert_eq!(document.layer_of(ONE).unwrap().name, "Frame");
    assert_eq!(document.parts_in(FRAME).count(), 1);
    assert_eq!(document.parts_in(TOP).count(), 0);
    // The plank comes 90 by 30, and a new part starts 600 long.
    assert_eq!(
        document.size_of(ONE),
        Some(PartSize {
            width: mm(90),
            thickness: mm(30),
            length: mm(600),
        })
    );
    assert_eq!(document.size_of(ONE).unwrap().along(Axis::Z), mm(600));
    assert_eq!(document.next_part_id(), PartId::new(2));
    assert_eq!(document.next_layer_id(), LayerId::new(3));
}

/// A file written by hand may hold the largest number there is. One more
/// does not exist, so the next number is the lowest that is free: with
/// parts 0, 1, 2, 4 and the largest, that is 3; with layers 1, 2 and the
/// largest, 3 as well. A part made with it goes in.
#[test]
fn the_next_number_is_free_even_past_the_largest() {
    let mut contents = contents();
    for number in [0, 2, 4, u64::MAX] {
        contents.parts.push(part(number, &plank()));
    }
    contents
        .layers
        .push(Layer::new(LayerId::new(u64::MAX), "Last"));
    let mut document = Document::new(contents).unwrap();
    assert_eq!(document.next_part_id(), PartId::new(3));
    assert_eq!(document.next_layer_id(), LayerId::new(3));

    let new = part(document.next_part_id().get(), &plank());
    let add = Command::add_part(&document, new);
    document.apply(add).unwrap();
    assert_eq!(document.parts().len(), 6);
    // Now 0 to 4 are taken, and 5 is next.
    assert_eq!(document.next_part_id(), PartId::new(5));
}

/// Each note about a size reads as the shop would say it, in the project's
/// units. 3 1/2 in is 88.9 mm and 1/16 in is 1.5875 mm, which three places
/// cannot write, so it is marked as rounded.
#[test]
fn a_size_note_is_said_in_the_projects_units() {
    let inches = |sixty_fourths: i64| Length::from_nm(sixty_fourths * 396_875);
    let ripped = SizeNote::Ripped {
        from: inches(224),
        to: inches(192),
    };
    assert_eq!(
        ripped.describe(Units::FractionalInches),
        "ripped from 3 1/2\" to 3\" wide"
    );
    assert_eq!(
        ripped.describe(Units::Millimetres),
        "ripped from 88.9 mm to 76.2 mm wide"
    );
    let planed = SizeNote::Planed {
        from: mm(30),
        to: inches(4),
    };
    assert_eq!(
        planed.describe(Units::Millimetres),
        "planed from 30 mm to ~1.588 mm thick"
    );
    let wider = SizeNote::LargerThanStock {
        side: Side::Width,
        stock: mm(1200),
        part: mm(1500),
    };
    assert_eq!(
        wider.describe(Units::Millimetres),
        "wider than its stock: 1500 mm against 1200 mm"
    );
    let thicker = SizeNote::LargerThanStock {
        side: Side::Thickness,
        stock: inches(96),
        part: inches(128),
    };
    assert_eq!(
        thicker.describe(Units::DecimalInches),
        "thicker than its stock: 2\" against 1.5\""
    );
    // 20 ft is 240 in and 18 ft is 216 in.
    let longer = SizeNote::LongerThanStock {
        longest: inches(216 * 64),
        part: inches(240 * 64),
    };
    assert_eq!(
        longer.describe(Units::FractionalInches),
        "longer than the longest length listed: 240\" against 216\""
    );

    // A part 11/16 in thick, of a sheet that is made no thinner than
    // 18.65 mm. 11/16 in is 44/64 in, which a tape has. 18.65 mm is
    // 18,650,000 nm, and one 64th is 396,875 nm: 46 of them are 18,256,250
    // and 47 are 18,653,125, so 47/64 is the nearer, by 3,125 nm, and is
    // not the size itself.
    let thinner = SizeNote::SmallerThanStock {
        side: Side::Thickness,
        least: Length::from_nm(18_650_000),
        part: inches(44),
    };
    assert_eq!(
        thinner.describe(Units::FractionalInches),
        "thinner than the stock is made: 11/16\" against at least ~47/64\""
    );
    // 11/16 in is 11 x 1.5875 = 17.4625 mm, which three places write as
    // 17.463 with the half going up.
    assert_eq!(
        thinner.describe(Units::Millimetres),
        "thinner than the stock is made: ~17.463 mm against at least 18.65 mm"
    );
    let narrower = SizeNote::SmallerThanStock {
        side: Side::Width,
        least: mm(600),
        part: mm(500),
    };
    assert_eq!(
        narrower.describe(Units::Millimetres),
        "narrower than the stock is made: 500 mm against at least 600 mm"
    );
    // No word of a cut is in either: a sheet is not planed and a size the
    // stock is not made at is not ripped to.
    for said in [
        thinner.describe(Units::FractionalInches),
        narrower.describe(Units::Millimetres),
    ] {
        assert!(
            !said.contains("planed") && !said.contains("ripped"),
            "{said}"
        );
    }
}

/// What each kind of side answers when it is asked what the stock comes
/// at, where a new part starts, and the most it gives.
///
/// - Fixed at 30: it comes at 30, a part starts at 30, and 30 is the most.
/// - From 17 to 19: a part that takes it as it comes is 17, the least, and
///   starts there; the most is 19.
/// - Free, starting at 600 with at most 1200: it settles nothing; a part
///   starts at 600; the most is 1200. With no limit there is no most.
#[test]
fn each_kind_of_side_says_what_it_comes_at_and_the_most_it_gives() {
    let fixed = Dimension::Fixed(mm(30));
    assert_eq!(
        (fixed.fixed(), fixed.starting(), fixed.most()),
        (Some(mm(30)), mm(30), Some(mm(30)))
    );
    let range = Dimension::Range {
        least: mm(17),
        most: mm(19),
    };
    assert_eq!(
        (range.fixed(), range.starting(), range.most()),
        (Some(mm(17)), mm(17), Some(mm(19)))
    );
    let limited = Dimension::Free {
        suggested: mm(600),
        most: Some(mm(1200)),
    };
    assert_eq!(
        (limited.fixed(), limited.starting(), limited.most()),
        (None, mm(600), Some(mm(1200)))
    );
    let open = Dimension::Free {
        suggested: mm(600),
        most: None,
    };
    assert_eq!(
        (open.fixed(), open.starting(), open.most()),
        (None, mm(600), None)
    );
}

#[test]
fn a_new_part_takes_what_its_stock_settles_and_starts_the_rest() {
    let of_plank = part(1, &plank());
    assert_eq!(
        (of_plank.width, of_plank.thickness),
        (Sizing::Stock, Sizing::Stock)
    );
    assert_eq!(of_plank.length, mm(600));
    let of_sheet = part(2, &sheet());
    assert_eq!(of_sheet.width, Sizing::Own(mm(600)));
    assert_eq!(of_sheet.thickness, Sizing::Stock);
    assert_eq!(
        of_sheet.size(&sheet()),
        PartSize {
            width: mm(600),
            thickness: mm(18),
            length: mm(600),
        }
    );
    // The panel comes from 17 mm to 19 mm thick. A new part takes it as it
    // comes, and until it is measured that is the least: 17 mm.
    let of_panel = part(3, &panel());
    assert_eq!(of_panel.width, Sizing::Own(mm(600)));
    assert_eq!(of_panel.thickness, Sizing::Stock);
    assert_eq!(
        of_panel.size(&panel()),
        PartSize {
            width: mm(600),
            thickness: mm(17),
            length: mm(600),
        }
    );
    // A project holds such a part: the panel settles its thickness.
    let mut held = contents();
    held.stock.push(panel());
    held.parts.push(of_panel);
    let document = Document::new(held).unwrap();
    assert_eq!(
        document.size_of(PartId::new(3)).map(|size| size.thickness),
        Some(mm(17))
    );
}

/// The usual species is pine. The plank is sold in pine, so a new plank is
/// pine. The sheet is sold only in birch plywood, so a new sheet part is
/// that. A stock that names no species gets the usual one.
#[test]
fn a_new_part_gets_the_usual_species_where_its_stock_is_sold_in_it() {
    let document = document();
    assert_eq!(document.species_for(&plank()), SpeciesId::new("pine"));
    assert_eq!(document.species_for(&sheet()), SpeciesId::new("birch-ply"));
    let mut bare = plank();
    bare.species.clear();
    assert_eq!(document.species_for(&bare), SpeciesId::new("pine"));
    let mut both = sheet();
    both.species.push(SpeciesId::new("pine"));
    assert_eq!(document.species_for(&both), SpeciesId::new("pine"));
}

#[test]
fn contents_that_break_a_rule_are_refused() {
    assert_eq!(refused(|c| c.layers.clear()), ModelError::NoLayers);
    assert_eq!(
        refused(|c| c.layers.push(Layer::new(FRAME, "Again"))),
        ModelError::DuplicateLayer(FRAME)
    );
    assert_eq!(
        refused(|c| c.stock.push(plank())),
        ModelError::DuplicateStock(StockId::new("plank"))
    );
    assert_eq!(
        refused(|c| c.species.push(oak())),
        ModelError::DuplicateSpecies(SpeciesId::new("oak"))
    );
    assert_eq!(
        refused(|c| c.parts.push(part(1, &plank()))),
        ModelError::DuplicatePart(ONE)
    );
    assert_eq!(
        refused(|c| c.default_species = SpeciesId::new("elm")),
        ModelError::NoSuchSpecies(SpeciesId::new("elm"))
    );
    assert_eq!(
        refused(|c| c.parts[0].stock = StockId::new("beam")),
        ModelError::NoSuchStock(StockId::new("beam"))
    );
    assert_eq!(
        refused(|c| c.parts[0].species = SpeciesId::new("elm")),
        ModelError::NoSuchSpecies(SpeciesId::new("elm"))
    );
    assert_eq!(
        refused(|c| c.parts[0].layer = LayerId::new(7)),
        ModelError::NoSuchLayer(LayerId::new(7))
    );
}

#[test]
fn sizes_must_be_more_than_nothing_and_within_the_limit() {
    for size in [Length::ZERO, mm(-1), Length::from_nm(MAX_SIZE.nm() + 1)] {
        assert_eq!(
            refused(|c| c.parts[0].length = size),
            ModelError::BadSize {
                what: "a part's length",
                size
            }
        );
        assert_eq!(
            refused(|c| c.parts[0].width = Sizing::Own(size)),
            ModelError::BadSize {
                what: "a part's width",
                size
            }
        );
        assert_eq!(
            refused(|c| c.stock[0].thickness = Dimension::Fixed(size)),
            ModelError::BadSize {
                what: "a stock's thickness",
                size
            }
        );
    }
    // The limit itself is allowed.
    let mut at_the_limit = contents();
    at_the_limit.parts[0].length = MAX_SIZE;
    assert!(Document::new(at_the_limit).is_ok());
    assert_eq!(
        ModelError::BadSize {
            what: "a part's length",
            size: Length::ZERO
        }
        .to_string(),
        // 2^36 nm = 68,719,476,736 nm = 68,719.476736 mm.
        "a part's length must be more than nothing and at most 68719.476736 mm, and 0 in is not"
    );
}

#[test]
fn a_part_needs_a_size_of_its_own_where_its_stock_leaves_one_free() {
    let on_the_sheet = |sizing| {
        refused(|c| {
            let mut top = part(2, &sheet());
            top.width = sizing;
            c.parts.push(top);
        })
    };
    assert_eq!(
        on_the_sheet(Sizing::Stock),
        ModelError::NeedsOwnSize {
            part: PartId::new(2),
            side: Side::Width
        }
    );
    assert_eq!(
        on_the_sheet(Sizing::Stock).to_string(),
        "part 2 needs a width of its own, because its stock does not settle one"
    );
}

#[test]
fn a_part_must_stand_within_reach() {
    let reach = MAX_REACH.nm();
    for origin in [
        Point3::from_nm(reach + 1, 0, 0),
        Point3::from_nm(0, -reach - 1, 0),
        Point3::from_nm(0, 0, reach + 1),
    ] {
        assert_eq!(
            refused(|c| c.parts[0].placement = Placement::at(origin)),
            ModelError::OutOfReach(ONE)
        );
    }
    let mut at_the_edge = contents();
    at_the_edge.parts[0].placement = Placement::at(Point3::from_nm(reach, -reach, reach));
    assert!(Document::new(at_the_edge).is_ok());
}

#[test]
fn names_and_keys_must_be_fit_to_show() {
    let name = |text: &str| {
        let text = text.to_owned();
        refused(move |c| c.parts[0].name = text)
    };
    let fault = |fault| ModelError::BadText {
        what: "a part's name",
        fault,
    };
    assert_eq!(name(""), fault(TextFault::Empty));
    assert_eq!(name(" Leg"), fault(TextFault::SpaceAtAnEnd));
    assert_eq!(name("Leg "), fault(TextFault::SpaceAtAnEnd));
    assert_eq!(name("Leg\n2"), fault(TextFault::ControlCharacter));
    assert_eq!(name(&"x".repeat(201)), fault(TextFault::TooLong));
    assert!(matches!(name("\t"), ModelError::BadText { .. }));
    // 200 characters fit, and a character of several bytes counts once.
    let mut long = contents();
    long.parts[0].name = "é".repeat(200);
    assert!(Document::new(long).is_ok());
    assert_eq!(
        fault(TextFault::Empty).to_string(),
        "a part's name cannot be empty"
    );

    assert_eq!(
        refused(|c| c.layers[0].name = String::new()),
        ModelError::BadText {
            what: "a layer's name",
            fault: TextFault::Empty
        }
    );
    assert_eq!(
        refused(|c| c.stock[0].name = " ".to_owned()),
        ModelError::BadText {
            what: "a stock's name",
            fault: TextFault::SpaceAtAnEnd
        }
    );
    assert_eq!(
        refused(|c| c.species[1].id = SpeciesId::new("")),
        ModelError::BadText {
            what: "a species' key",
            fault: TextFault::Empty
        }
    );
    assert_eq!(
        refused(|c| c.stock[0].source = "one\ntwo".to_owned()),
        ModelError::BadText {
            what: "a stock's source",
            fault: TextFault::ControlCharacter
        }
    );
}

#[test]
fn a_stock_must_be_in_order() {
    assert_eq!(
        refused(|c| {
            c.stock[1].width = Dimension::Free {
                suggested: mm(1300),
                most: Some(mm(1200)),
            };
        }),
        ModelError::BadStock {
            stock: StockId::new("sheet"),
            fault: "the size a part starts with is more than the stock gives"
        }
    );
    // A side that comes within a range: the least is more than nothing and
    // not more than the most. 19 down to 17 is the two the wrong way round.
    assert_eq!(
        refused(|c| {
            c.stock[1].thickness = Dimension::Range {
                least: mm(19),
                most: mm(17),
            };
        }),
        ModelError::BadStock {
            stock: StockId::new("sheet"),
            fault: "the least it comes at is more than the most"
        }
    );
    assert_eq!(
        ModelError::BadStock {
            stock: StockId::new("sheet"),
            fault: "the least it comes at is more than the most"
        }
        .to_string(),
        "the stock \"sheet\" is not in order: the least it comes at is more than the most"
    );
    for (least, most, bad) in [
        (Length::ZERO, mm(19), Length::ZERO),
        (mm(-1), mm(19), mm(-1)),
        (
            mm(17),
            Length::from_nm(MAX_SIZE.nm() + 1),
            Length::from_nm(MAX_SIZE.nm() + 1),
        ),
    ] {
        assert_eq!(
            refused(|c| c.stock[1].thickness = Dimension::Range { least, most }),
            ModelError::BadSize {
                what: "a stock's thickness",
                size: bad
            }
        );
    }
    // A range of one size is in order, and so is one 1 nm wide.
    for most in [mm(17), Length::from_nm(mm(17).nm() + 1)] {
        let mut narrow = contents();
        narrow.stock[1].thickness = Dimension::Range {
            least: mm(17),
            most,
        };
        assert!(Document::new(narrow).is_ok());
    }
    for lengths in [vec![mm(3000), mm(2400)], vec![mm(2400), mm(2400)]] {
        assert_eq!(
            refused(|c| c.stock[0].lengths = lengths),
            ModelError::BadStock {
                stock: StockId::new("plank"),
                fault: "its lengths must run from the shortest to the longest, each once"
            }
        );
    }
    assert_eq!(
        refused(|c| c.stock[0].lengths = vec![Length::ZERO]),
        ModelError::BadSize {
            what: "a stock's length",
            size: Length::ZERO
        }
    );
    // A rough thickness is a size, and surfacing only takes wood off: the
    // plank comes 30 mm thick, so it was not sawn at 29.
    assert_eq!(
        refused(|c| c.stock[0].rough_thickness = Some(Length::ZERO)),
        ModelError::BadSize {
            what: "a stock's rough thickness",
            size: Length::ZERO
        }
    );
    assert_eq!(
        refused(|c| c.stock[0].rough_thickness = Some(mm(29))),
        ModelError::BadStock {
            stock: StockId::new("plank"),
            fault: "its rough thickness is less than the thickness it comes at"
        }
    );
    // Sawn at the thickness it comes at, or thicker, is in order. For a
    // side that comes within a range the rough thickness is held against
    // the most: the panel comes up to 19 mm.
    for (stock, rough, in_order) in [(0, mm(30), true), (0, mm(32), true)] {
        let mut held = contents();
        held.stock[stock].rough_thickness = Some(rough);
        assert_eq!(Document::new(held).is_ok(), in_order);
    }
    let mut ranged = contents();
    ranged.stock[1] = Stock {
        id: StockId::new("sheet"),
        name: "Sheet".to_owned(),
        rough_thickness: Some(mm(18)),
        ..panel()
    };
    assert_eq!(
        Document::new(ranged).unwrap_err(),
        ModelError::BadStock {
            stock: StockId::new("sheet"),
            fault: "its rough thickness is less than the thickness it comes at"
        }
    );
    // A stock with no known lengths and no limit on a free side is in order.
    let mut open = contents();
    open.stock[0].lengths.clear();
    open.stock[1].width = Dimension::Free {
        suggested: mm(600),
        most: None,
    };
    assert!(Document::new(open).is_ok());
}

/// Every command that changes this document, with the document it starts
/// from already holding what the command needs.
fn changes() -> Vec<Command> {
    let document = document();
    let mut tilted = Placement::at(Point3::from_nm(1, 2, 3));
    tilted.orientation = tilted.orientation.turned(Axis::Z, Angle::from_degrees(30));
    let mut measured = sheet();
    measured.thickness = Dimension::Fixed(mm(17));
    let mut renamed = oak();
    renamed.name = "White oak".to_owned();
    vec![
        Command::add_part(&document, part(2, &sheet())),
        Command::AddPart {
            part: part(5, &plank()),
            at: 0,
        },
        Command::RemovePart(ONE),
        Command::SetPartName {
            part: ONE,
            name: "Leg".to_owned(),
        },
        Command::SetLength {
            part: ONE,
            length: mm(725),
        },
        Command::SetSizing {
            part: ONE,
            side: Side::Width,
            sizing: Sizing::Own(mm(70)),
        },
        Command::SetSizing {
            part: ONE,
            side: Side::Thickness,
            sizing: Sizing::Own(mm(25)),
        },
        Command::SetPlacement {
            part: ONE,
            placement: tilted,
        },
        Command::SetSpecies {
            part: ONE,
            species: SpeciesId::new("oak"),
        },
        Command::SetLayer {
            part: ONE,
            layer: TOP,
        },
        Command::add_layer(&document, Layer::new(LayerId::new(3), "Doors")),
        Command::AddLayer {
            layer: Layer::new(LayerId::new(3), "Base"),
            at: 0,
        },
        Command::RemoveLayer(TOP),
        Command::SetLayerName {
            layer: FRAME,
            name: "Carcass".to_owned(),
        },
        Command::SetVisibility {
            layer: FRAME,
            visibility: Visibility::Ghosted,
        },
        Command::SetVisibility {
            layer: TOP,
            visibility: Visibility::Hidden,
        },
        Command::SetLocked {
            layer: FRAME,
            locked: true,
        },
        Command::MoveLayer { layer: TOP, to: 0 },
        Command::AddStock {
            stock: {
                let mut beam = plank();
                beam.id = StockId::new("beam");
                beam
            },
            at: 1,
        },
        Command::RemoveStock(StockId::new("sheet")),
        Command::ReplaceStock(measured),
        Command::AddSpecies {
            species: species("elm", "Elm"),
            at: 0,
        },
        Command::RemoveSpecies(SpeciesId::new("oak")),
        Command::ReplaceSpecies(renamed),
        Command::SetUnits(Units::Millimetres),
        Command::SetDefaultSpecies(SpeciesId::new("oak")),
        Command::SetSaw(Saw {
            kerf: mm(3),
            allow_kerf: false,
        }),
        Command::All(vec![
            Command::SetLength {
                part: ONE,
                length: mm(700),
            },
            Command::SetLayer {
                part: ONE,
                layer: TOP,
            },
            Command::RemoveLayer(FRAME),
        ]),
        Command::SetGroup {
            part: ONE,
            group: Some(GroupId::new(1)),
        },
    ]
}

/// The heart of undo: a command's answer puts back exactly what was there,
/// and the answer to that answer makes the change again.
#[test]
fn every_command_is_undone_exactly_by_the_command_it_returns() {
    let before = document();
    for command in changes() {
        let mut document = before.clone();
        let undo = document
            .apply(command.clone())
            .unwrap_or_else(|error| panic!("{command:?} was refused: {error}"));
        assert_ne!(document, before, "{command:?} changed nothing");
        let after = document.clone();
        // A changed document is still one that could be opened from a file.
        assert_eq!(Document::new(after.contents().clone()), Ok(after.clone()));

        let redo = document.apply(undo).unwrap();
        assert_eq!(document, before, "undoing {command:?}");
        document.apply(redo).unwrap();
        assert_eq!(document, after, "doing {command:?} again");
    }
}

#[test]
fn a_command_does_what_it_says() {
    let apply = |command: Command| {
        let mut document = document();
        document.apply(command).unwrap();
        document
    };
    let changed = changes();
    let part_one = |document: &Document| document.part(ONE).unwrap().clone();

    // Added at the end, and added at the front.
    let ids = |document: &Document| -> Vec<u64> {
        document.parts().iter().map(|part| part.id.get()).collect()
    };
    assert_eq!(ids(&apply(changed[0].clone())), [1, 2]);
    assert_eq!(ids(&apply(changed[1].clone())), [5, 1]);
    assert!(apply(Command::RemovePart(ONE)).parts().is_empty());

    assert_eq!(part_one(&apply(changed[3].clone())).name, "Leg");
    assert_eq!(part_one(&apply(changed[4].clone())).length, mm(725));
    // A width of its own replaces the stock's 90; the thickness stays 30.
    assert_eq!(
        apply(changed[5].clone()).size_of(ONE).unwrap(),
        PartSize {
            width: mm(70),
            thickness: mm(30),
            length: mm(600)
        }
    );
    assert_eq!(
        part_one(&apply(changed[7].clone())).placement.origin,
        Point3::from_nm(1, 2, 3)
    );
    assert_eq!(
        part_one(&apply(changed[8].clone())).species,
        SpeciesId::new("oak")
    );
    assert_eq!(part_one(&apply(changed[9].clone())).layer, TOP);

    let names = |document: &Document| -> Vec<String> {
        document
            .layers()
            .iter()
            .map(|layer| layer.name.clone())
            .collect()
    };
    assert_eq!(
        names(&apply(changed[10].clone())),
        ["Frame", "Top", "Doors"]
    );
    assert_eq!(names(&apply(changed[11].clone())), ["Base", "Frame", "Top"]);
    assert_eq!(names(&apply(changed[12].clone())), ["Frame"]);
    assert_eq!(names(&apply(changed[13].clone())), ["Carcass", "Top"]);
    assert_eq!(
        apply(changed[14].clone()).layer(FRAME).unwrap().visibility,
        Visibility::Ghosted
    );
    assert!(apply(changed[16].clone()).layer(FRAME).unwrap().locked);
    assert_eq!(names(&apply(changed[17].clone())), ["Top", "Frame"]);

    // A replaced stock is what its parts are now measured by: a part of the
    // sheet follows the thickness that was measured, 17 for 18.
    let mut with_top = document();
    with_top
        .apply(Command::add_part(&with_top, part(2, &sheet())))
        .unwrap();
    with_top.apply(changed[20].clone()).unwrap();
    assert_eq!(with_top.size_of(PartId::new(2)).unwrap().thickness, mm(17));

    assert_eq!(apply(changed[24].clone()).units(), Units::Millimetres);
    assert_eq!(
        apply(changed[25].clone()).default_species(),
        &SpeciesId::new("oak")
    );
}

/// Switching units changes the setting and nothing else.
#[test]
fn switching_units_changes_only_the_setting() {
    let before = document();
    let mut document = before.clone();
    document
        .apply(Command::SetUnits(Units::Millimetres))
        .unwrap();
    let mut expected = before.contents().clone();
    expected.units = Units::Millimetres;
    assert_eq!(document.contents(), &expected);
    document
        .apply(Command::SetUnits(Units::FractionalInches))
        .unwrap();
    assert_eq!(document, before);
}

/// A new project has a blade 1/8 in wide and allows for it. 1/8 in is
/// 25.4 mm / 8 = 3.175 mm = 3,175,000 nm.
#[test]
fn a_project_starts_with_a_blade_an_eighth_wide_that_is_allowed_for() {
    let saw = document().saw();
    assert_eq!(saw, Saw::default());
    assert_eq!(saw.kerf, Length::from_nm(3_175_000));
    assert!(saw.allow_kerf);
    assert_eq!(saw.allowance(), Length::from_nm(3_175_000));
    // With the switch off the layout leaves nothing, and the width is kept
    // for when it is turned on again.
    let off = Saw {
        allow_kerf: false,
        ..saw
    };
    assert_eq!(off.allowance(), Length::ZERO);
    assert_eq!(off.kerf, saw.kerf);
}

/// Setting the saw changes the setting and nothing else: no part changes
/// size by it. The kerf may be nothing, and may be a whole inch.
#[test]
fn setting_the_saw_changes_only_the_setting() {
    let before = document();
    for kerf in [Length::ZERO, mm(3), Saw::WIDEST] {
        for allow_kerf in [true, false] {
            let saw = Saw { kerf, allow_kerf };
            let mut document = before.clone();
            let undo = document.apply(Command::SetSaw(saw)).unwrap();
            let mut expected = before.contents().clone();
            expected.saw = saw;
            assert_eq!(document.contents(), &expected);
            assert_eq!(undo, Command::SetSaw(Saw::default()));
            document.apply(undo).unwrap();
            assert_eq!(document, before);
        }
    }
}

/// Contents with a kerf that is out of range are refused, as the command
/// is.
#[test]
fn a_kerf_out_of_range_is_refused() {
    let too_wide = Length::from_nm(Saw::WIDEST.nm() + 1);
    assert_eq!(
        refused(|c| c.saw.kerf = too_wide),
        ModelError::BadKerf(too_wide)
    );
    assert_eq!(
        ModelError::BadKerf(too_wide).to_string(),
        "a saw's kerf must be nothing or more and at most 1 in, and 25.400001 mm is not"
    );
}

/// A command that breaks a rule, and the rule.
fn refusals() -> Vec<(Command, ModelError)> {
    let document = document();
    let no_part = PartId::new(9);
    let no_layer = LayerId::new(9);
    let elm = SpeciesId::new("elm");
    let far = Placement::at(Point3::from_nm(MAX_REACH.nm() + 1, 0, 0));
    let mut free_plank = plank();
    free_plank.width = Dimension::Free {
        suggested: mm(90),
        most: None,
    };
    let mut unknown_stock = plank();
    unknown_stock.id = StockId::new("beam");
    // Part 1 takes the plank's thickness as it comes, so a plank that comes
    // 32 mm thick would make the part 32 mm thick where it is 30.
    let mut thicker_plank = plank();
    thicker_plank.thickness = Dimension::Fixed(mm(32));
    vec![
        (
            Command::add_part(&document, part(1, &plank())),
            ModelError::DuplicatePart(ONE),
        ),
        (
            Command::AddPart {
                part: part(2, &plank()),
                at: 2,
            },
            ModelError::BadIndex { index: 2, len: 1 },
        ),
        (
            Command::add_part(&document, part(2, &unknown_stock)),
            ModelError::NoSuchStock(StockId::new("beam")),
        ),
        (
            Command::RemovePart(no_part),
            ModelError::NoSuchPart(no_part),
        ),
        (
            Command::SetPartName {
                part: ONE,
                name: String::new(),
            },
            ModelError::BadText {
                what: "a part's name",
                fault: TextFault::Empty,
            },
        ),
        (
            Command::SetLength {
                part: ONE,
                length: Length::ZERO,
            },
            ModelError::BadSize {
                what: "a part's length",
                size: Length::ZERO,
            },
        ),
        (
            Command::SetLength {
                part: no_part,
                length: mm(10),
            },
            ModelError::NoSuchPart(no_part),
        ),
        (
            Command::SetSizing {
                part: ONE,
                side: Side::Thickness,
                sizing: Sizing::Own(mm(-5)),
            },
            ModelError::BadSize {
                what: "a part's thickness",
                size: mm(-5),
            },
        ),
        (
            Command::SetPlacement {
                part: ONE,
                placement: far,
            },
            ModelError::OutOfReach(ONE),
        ),
        (
            Command::SetSpecies {
                part: ONE,
                species: elm.clone(),
            },
            ModelError::NoSuchSpecies(elm.clone()),
        ),
        (
            Command::SetLayer {
                part: ONE,
                layer: no_layer,
            },
            ModelError::NoSuchLayer(no_layer),
        ),
        (
            Command::add_layer(&document, Layer::new(TOP, "Again")),
            ModelError::DuplicateLayer(TOP),
        ),
        (
            Command::add_layer(&document, Layer::new(LayerId::new(3), " ")),
            ModelError::BadText {
                what: "a layer's name",
                fault: TextFault::SpaceAtAnEnd,
            },
        ),
        (
            Command::AddLayer {
                layer: Layer::new(LayerId::new(3), "Doors"),
                at: 3,
            },
            ModelError::BadIndex { index: 3, len: 2 },
        ),
        // The frame holds part 1.
        (Command::RemoveLayer(FRAME), in_use(FRAME, "Frame")),
        (
            Command::RemoveLayer(no_layer),
            ModelError::NoSuchLayer(no_layer),
        ),
        (
            Command::SetLayerName {
                layer: FRAME,
                name: "a\tb".to_owned(),
            },
            ModelError::BadText {
                what: "a layer's name",
                fault: TextFault::ControlCharacter,
            },
        ),
        (
            Command::SetVisibility {
                layer: no_layer,
                visibility: Visibility::Hidden,
            },
            ModelError::NoSuchLayer(no_layer),
        ),
        (
            Command::SetLocked {
                layer: no_layer,
                locked: true,
            },
            ModelError::NoSuchLayer(no_layer),
        ),
        (
            Command::MoveLayer { layer: TOP, to: 2 },
            ModelError::BadIndex { index: 2, len: 2 },
        ),
        (
            Command::AddStock {
                stock: plank(),
                at: 0,
            },
            ModelError::DuplicateStock(StockId::new("plank")),
        ),
        (
            Command::RemoveStock(StockId::new("plank")),
            ModelError::StockInUse(StockId::new("plank")),
        ),
        (
            Command::RemoveStock(StockId::new("beam")),
            ModelError::NoSuchStock(StockId::new("beam")),
        ),
        // Part 1 leans on the plank's width, so the plank cannot stop
        // settling one.
        (
            Command::ReplaceStock(free_plank),
            ModelError::NeedsOwnSize {
                part: ONE,
                side: Side::Width,
            },
        ),
        (
            Command::ReplaceStock(unknown_stock),
            ModelError::NoSuchStock(StockId::new("beam")),
        ),
        // Part 1 is in the layer "Frame". Once that is locked, the stock it
        // is cut from cannot change the size it takes from it. The lock is
        // set in the same step here, and is taken back with it.
        (
            Command::All(vec![
                Command::SetLocked {
                    layer: FRAME,
                    locked: true,
                },
                Command::ReplaceStock(thicker_plank),
            ]),
            locked_layer(FRAME, "Frame"),
        ),
        (
            Command::AddSpecies {
                species: oak(),
                at: 0,
            },
            ModelError::DuplicateSpecies(SpeciesId::new("oak")),
        ),
        // Pine is the usual species and part 1 is made of it.
        (
            Command::RemoveSpecies(SpeciesId::new("pine")),
            ModelError::SpeciesInUse(SpeciesId::new("pine")),
        ),
        (
            Command::ReplaceSpecies(species("elm", "Elm")),
            ModelError::NoSuchSpecies(elm.clone()),
        ),
        (
            Command::SetDefaultSpecies(elm.clone()),
            ModelError::NoSuchSpecies(elm),
        ),
        // A blade cuts no less than nothing, and none is wider than an inch.
        (
            Command::SetSaw(Saw {
                kerf: Length::from_nm(-1),
                allow_kerf: true,
            }),
            ModelError::BadKerf(Length::from_nm(-1)),
        ),
        (
            Command::SetSaw(Saw {
                kerf: Length::from_nm(Saw::WIDEST.nm() + 1),
                allow_kerf: false,
            }),
            ModelError::BadKerf(Length::from_nm(Saw::WIDEST.nm() + 1)),
        ),
        (
            Command::SetGroup {
                part: no_part,
                group: Some(GroupId::new(1)),
            },
            ModelError::NoSuchPart(no_part),
        ),
    ]
}

#[test]
fn a_refused_command_changes_nothing() {
    let before = document();
    for (command, expected) in refusals() {
        let mut document = before.clone();
        assert_eq!(
            document.apply(command.clone()),
            Err(expected),
            "{command:?}"
        );
        assert_eq!(
            document, before,
            "{command:?} was refused and still changed something"
        );
    }
}

#[test]
fn the_last_layer_stays() {
    let mut document = Document::empty(Units::Millimetres, pine(), "Parts").unwrap();
    assert_eq!(
        document.apply(Command::RemoveLayer(LayerId::new(1))),
        Err(ModelError::LastLayer)
    );
}

#[test]
fn a_species_is_in_use_while_it_is_the_usual_one_or_a_part_is_made_of_it() {
    let mut document = document();
    // Oak is neither, so it can go.
    assert!(
        document
            .apply(Command::RemoveSpecies(SpeciesId::new("oak")))
            .is_ok()
    );
    let mut document = self::document();
    document
        .apply(Command::SetSpecies {
            part: ONE,
            species: SpeciesId::new("oak"),
        })
        .unwrap();
    // Pine is still the usual one.
    assert_eq!(
        document.apply(Command::RemoveSpecies(SpeciesId::new("pine"))),
        Err(ModelError::SpeciesInUse(SpeciesId::new("pine")))
    );
    document
        .apply(Command::SetDefaultSpecies(SpeciesId::new("oak")))
        .unwrap();
    assert!(
        document
            .apply(Command::RemoveSpecies(SpeciesId::new("pine")))
            .is_ok()
    );
}

/// Every command that touches a part is refused while the part's layer is
/// locked, and so is moving a part into a locked layer. Commands on the
/// layer itself still work, or it could never be unlocked.
///
/// A part's size is partly its stock's, so replacing the stock is such a
/// command when it would change the size of a part in the locked layer.
/// Part 1 is cut from the plank, 90 mm by 30 mm, and takes both sides as
/// the plank comes:
///
/// - A plank that comes 32 mm thick would make it 32 mm thick: refused.
/// - A plank that comes 95 mm wide would make it 95 mm wide: refused.
/// - A plank that comes within a range from 28 mm would draw it at the
///   least, 28 mm: refused.
#[test]
fn a_locked_layer_keeps_its_parts_as_they_are() {
    let mut locked = document();
    locked
        .apply(Command::SetLocked {
            layer: FRAME,
            locked: true,
        })
        .unwrap();
    let before = locked.clone();
    let on_the_part = [
        Command::RemovePart(ONE),
        Command::SetPartName {
            part: ONE,
            name: "Leg".to_owned(),
        },
        Command::SetLength {
            part: ONE,
            length: mm(725),
        },
        Command::SetSizing {
            part: ONE,
            side: Side::Width,
            sizing: Sizing::Own(mm(70)),
        },
        Command::SetPlacement {
            part: ONE,
            placement: Placement::at(Point3::from_nm(1, 2, 3)),
        },
        Command::SetSpecies {
            part: ONE,
            species: SpeciesId::new("oak"),
        },
        Command::SetLayer {
            part: ONE,
            layer: TOP,
        },
        Command::SetGroup {
            part: ONE,
            group: Some(GroupId::new(1)),
        },
        Command::add_part(&before, part(2, &plank())),
        Command::ReplaceStock(Stock {
            thickness: Dimension::Fixed(mm(32)),
            ..plank()
        }),
        Command::ReplaceStock(Stock {
            width: Dimension::Fixed(mm(95)),
            ..plank()
        }),
        Command::ReplaceStock(Stock {
            thickness: Dimension::Range {
                least: mm(28),
                most: mm(32),
            },
            ..plank()
        }),
    ];
    for command in on_the_part {
        assert_eq!(
            locked.apply(command.clone()),
            Err(locked_layer(FRAME, "Frame")),
            "{command:?}"
        );
        assert_eq!(locked, before);
    }
    assert_eq!(
        locked_layer(FRAME, "Frame").to_string(),
        "the layer \"Frame\" is locked"
    );
    assert_eq!(
        in_use(FRAME, "Frame").to_string(),
        "the layer \"Frame\" still holds parts"
    );

    // A stock may still be replaced where no part in the locked layer
    // changes size by it. The plank renamed, sold in other lengths, or
    // coming within a range that starts at the 30 mm it came at before,
    // leaves part 1 at 90 mm by 30 mm by 600 mm. Each is put back by its
    // undo.
    let size = locked.size_of(ONE).unwrap();
    for same_size in [
        Stock {
            name: "Plank, planed".to_owned(),
            ..plank()
        },
        Stock {
            lengths: vec![mm(1800)],
            ..plank()
        },
        Stock {
            thickness: Dimension::Range {
                least: mm(30),
                most: mm(32),
            },
            ..plank()
        },
    ] {
        let undo = locked
            .apply(Command::ReplaceStock(same_size.clone()))
            .unwrap_or_else(|error| panic!("{same_size:?} was refused: {error}"));
        assert_eq!(locked.size_of(ONE).unwrap(), size);
        locked.apply(undo).unwrap();
        assert_eq!(locked, before);
    }
    // And the sheet, which no part in the locked layer is cut from, may
    // come at another thickness.
    let undo = locked
        .apply(Command::ReplaceStock(Stock {
            thickness: Dimension::Fixed(mm(19)),
            ..sheet()
        }))
        .unwrap();
    locked.apply(undo).unwrap();
    assert_eq!(locked, before);

    // A part in an unlocked layer cannot be moved into the locked one.
    let mut top_part = part(2, &plank());
    top_part.layer = TOP;
    locked.apply(Command::add_part(&locked, top_part)).unwrap();
    assert_eq!(
        locked.apply(Command::SetLayer {
            part: PartId::new(2),
            layer: FRAME
        }),
        Err(locked_layer(FRAME, "Frame"))
    );

    // Part 2 is cut from the plank too, in a layer that is not locked. The
    // plank still cannot come thicker, because part 1 would change with it.
    // With a thickness of its own, part 1 keeps its 30 mm whatever the
    // plank comes at, and then the plank can be replaced: part 2, which is
    // free to change, becomes 32 mm thick.
    let thicker = Command::ReplaceStock(Stock {
        thickness: Dimension::Fixed(mm(32)),
        ..plank()
    });
    assert_eq!(
        locked.apply(thicker.clone()),
        Err(locked_layer(FRAME, "Frame"))
    );
    let mut own = locked.clone();
    for command in [
        Command::SetLocked {
            layer: FRAME,
            locked: false,
        },
        Command::SetSizing {
            part: ONE,
            side: Side::Thickness,
            sizing: Sizing::Own(mm(30)),
        },
        Command::SetLocked {
            layer: FRAME,
            locked: true,
        },
        thicker,
    ] {
        own.apply(command).unwrap();
    }
    assert_eq!(own.size_of(ONE).unwrap().thickness, mm(30));
    assert_eq!(own.size_of(PartId::new(2)).unwrap().thickness, mm(32));

    // The layer itself can still be renamed, hidden, moved and unlocked.
    for command in [
        Command::SetLayerName {
            layer: FRAME,
            name: "Carcass".to_owned(),
        },
        Command::SetVisibility {
            layer: FRAME,
            visibility: Visibility::Hidden,
        },
        Command::MoveLayer {
            layer: FRAME,
            to: 1,
        },
        Command::SetLocked {
            layer: FRAME,
            locked: false,
        },
    ] {
        assert!(locked.apply(command).is_ok());
    }
    assert!(locked.apply(Command::RemovePart(ONE)).is_ok());
}

/// Three commands as one. The third is refused, so the first two are taken
/// back and the document is as it was.
#[test]
fn several_commands_as_one_are_all_done_or_none() {
    let before = document();
    let mut document = before.clone();
    let all = Command::All(vec![
        Command::SetLength {
            part: ONE,
            length: mm(700),
        },
        Command::SetPartName {
            part: ONE,
            name: "Leg".to_owned(),
        },
        Command::SetLength {
            part: ONE,
            length: Length::ZERO,
        },
    ]);
    assert!(matches!(
        document.apply(all),
        Err(ModelError::BadSize { .. })
    ));
    assert_eq!(document, before);

    // Nothing to do is done, and its undo is nothing to do.
    assert_eq!(
        document.apply(Command::All(Vec::new())),
        Ok(Command::All(Vec::new()))
    );

    // A later command sees what an earlier one did: the layer is added,
    // then the part is moved into it. The undo runs the other way.
    let doors = LayerId::new(3);
    let undo = document
        .apply(Command::All(vec![
            Command::add_layer(&before, Layer::new(doors, "Doors")),
            Command::SetLayer {
                part: ONE,
                layer: doors,
            },
        ]))
        .unwrap();
    assert_eq!(
        undo,
        Command::All(vec![
            Command::SetLayer {
                part: ONE,
                layer: FRAME
            },
            Command::RemoveLayer(doors),
        ])
    );
}

#[test]
fn placing_brings_the_stock_and_the_species_once() {
    let mut document = Document::empty(Units::FractionalInches, pine(), "Parts").unwrap();
    let first = part(1, &plank());
    let place = Command::place(&document, first, &plank(), &pine());
    // Pine is already there; the plank is not.
    assert!(matches!(&place, Command::All(commands) if commands.len() == 2));
    let empty = document.clone();
    let undo = document.apply(place).unwrap();
    assert_eq!(document.all_stock(), [plank()]);
    assert_eq!(document.parts().len(), 1);

    // A second plank, in oak: the species comes along, the stock does not.
    let mut second = part(2, &plank());
    second.species = SpeciesId::new("oak");
    let place = Command::place(&document, second, &plank(), &oak());
    assert!(matches!(&place, Command::All(commands) if commands.len() == 2));
    document.apply(place).unwrap();
    assert_eq!(document.all_stock().len(), 1);
    assert_eq!(document.all_species(), [pine(), oak()]);

    // The project's own copy of a stock comes before the catalogue's.
    let mut measured = plank();
    measured.thickness = Dimension::Fixed(mm(29));
    document
        .apply(Command::ReplaceStock(measured.clone()))
        .unwrap();
    assert_eq!(document.stock_or(&plank()), &measured);
    assert_eq!(document.stock_or(&sheet()), &sheet());

    // Undoing the first placing, on its own document, leaves no trace.
    let mut first_only = empty.clone();
    first_only
        .apply(Command::place(&empty, part(1, &plank()), &plank(), &pine()))
        .unwrap();
    first_only.apply(undo).unwrap();
    assert_eq!(first_only, empty);
}

/// The plank comes 90 wide and 30 thick, in lengths up to 3000. The sheet
/// gives at most 1200 of width and comes 2400 long.
#[test]
fn a_part_that_departs_from_its_stock_is_noted() {
    let mut board = part(1, &plank());
    assert_eq!(size_notes(&board, &plank()), []);

    board.width = Sizing::Own(mm(70));
    board.thickness = Sizing::Own(mm(25));
    assert_eq!(
        size_notes(&board, &plank()),
        [
            SizeNote::Ripped {
                from: mm(90),
                to: mm(70)
            },
            SizeNote::Planed {
                from: mm(30),
                to: mm(25)
            },
        ]
    );

    // A size of its own equal to the stock's is nothing to note.
    board.width = Sizing::Own(mm(90));
    board.thickness = Sizing::Own(mm(31));
    board.length = mm(3001);
    assert_eq!(
        size_notes(&board, &plank()),
        [
            SizeNote::LargerThanStock {
                side: Side::Thickness,
                stock: mm(30),
                part: mm(31)
            },
            SizeNote::LongerThanStock {
                longest: mm(3000),
                part: mm(3001)
            },
        ]
    );

    let mut top = part(2, &sheet());
    top.width = Sizing::Own(mm(1200));
    top.length = mm(2400);
    assert_eq!(size_notes(&top, &sheet()), []);
    top.width = Sizing::Own(mm(1201));
    assert_eq!(
        size_notes(&top, &sheet()),
        [SizeNote::LargerThanStock {
            side: Side::Width,
            stock: mm(1200),
            part: mm(1201)
        }]
    );
    // With no lengths known, no length is too long.
    let mut unknown = plank();
    unknown.lengths.clear();
    board.thickness = Sizing::Stock;
    assert_eq!(size_notes(&board, &unknown), []);
}

/// The panel comes anywhere from 17 mm to 19 mm thick, and the user is
/// expected to measure the sheet and give the part that thickness.
///
/// - As the stock comes: nothing to say.
/// - 17 mm, 18 mm and 19 mm, the two ends and between them: the sheet as it
///   was measured. Nothing is planed, and nothing is said.
/// - 1 nm under 17 mm, and 16 mm: the panel is not made that thin. That is
///   not planing.
/// - 1 nm over 19 mm, and 20 mm: thicker than the panel is made, said with
///   the most, 19 mm.
///
/// The same holds for a width that comes within a range, and there the
/// word is not "ripped".
#[test]
fn a_size_within_the_range_its_stock_comes_in_is_not_noted() {
    let nm = Length::from_nm;
    let mut top = part(2, &panel());
    top.width = Sizing::Own(mm(600));
    top.length = mm(2400);
    assert_eq!(top.thickness, Sizing::Stock);
    assert_eq!(size_notes(&top, &panel()), []);

    for within in [mm(17), nm(17_000_001), mm(18), nm(18_999_999), mm(19)] {
        top.thickness = Sizing::Own(within);
        assert_eq!(size_notes(&top, &panel()), [], "{within}");
    }

    for under in [nm(16_999_999), mm(16), nm(1)] {
        top.thickness = Sizing::Own(under);
        assert_eq!(
            size_notes(&top, &panel()),
            [SizeNote::SmallerThanStock {
                side: Side::Thickness,
                least: mm(17),
                part: under
            }],
            "{under}"
        );
    }

    for over in [nm(19_000_001), mm(20)] {
        top.thickness = Sizing::Own(over);
        assert_eq!(
            size_notes(&top, &panel()),
            [SizeNote::LargerThanStock {
                side: Side::Thickness,
                stock: mm(19),
                part: over
            }],
            "{over}"
        );
    }

    // A made-up strip that comes from 88 mm to 90 mm wide.
    let mut strip = plank();
    strip.width = Dimension::Range {
        least: mm(88),
        most: mm(90),
    };
    let mut slat = part(1, &strip);
    assert_eq!(slat.width, Sizing::Stock);
    for (width, expected) in [
        (mm(88), vec![]),
        (mm(89), vec![]),
        (mm(90), vec![]),
        (
            mm(87),
            vec![SizeNote::SmallerThanStock {
                side: Side::Width,
                least: mm(88),
                part: mm(87),
            }],
        ),
        (
            mm(91),
            vec![SizeNote::LargerThanStock {
                side: Side::Width,
                stock: mm(90),
                part: mm(91),
            }],
        ),
    ] {
        slat.width = Sizing::Own(width);
        assert_eq!(size_notes(&slat, &strip), expected, "{width}");
    }
}

fn set_length(millimetres: i64) -> Command {
    Command::SetLength {
        part: ONE,
        length: mm(millimetres),
    }
}

fn length(editor: &Editor) -> Length {
    editor.document().part(ONE).unwrap().length
}

#[test]
fn an_editor_undoes_and_redoes_in_order() {
    let mut editor = Editor::new(document());
    assert_eq!(editor.undo(), Ok(None));
    assert_eq!(editor.redo(), Ok(None));
    assert_eq!((editor.undo_label(), editor.redo_label()), (None, None));

    assert_eq!(editor.run("Set length to 700", set_length(700)), Ok(true));
    assert_eq!(editor.run("Set length to 800", set_length(800)), Ok(true));
    assert_eq!(length(&editor), mm(800));
    assert_eq!(editor.undo_label(), Some("Set length to 800"));

    assert_eq!(editor.undo(), Ok(Some("Set length to 800".to_owned())));
    assert_eq!(length(&editor), mm(700));
    assert_eq!(editor.redo_label(), Some("Set length to 800"));
    assert_eq!(editor.undo(), Ok(Some("Set length to 700".to_owned())));
    assert_eq!(editor.document(), &document());
    assert_eq!(editor.undo(), Ok(None));

    assert_eq!(editor.redo(), Ok(Some("Set length to 700".to_owned())));
    assert_eq!(editor.redo(), Ok(Some("Set length to 800".to_owned())));
    assert_eq!(length(&editor), mm(800));
    assert_eq!(editor.redo(), Ok(None));
}

#[test]
fn a_new_step_ends_what_could_be_done_again() {
    let mut editor = Editor::new(document());
    editor.run("700", set_length(700)).unwrap();
    editor.run("800", set_length(800)).unwrap();
    editor.undo().unwrap();
    editor.run("900", set_length(900)).unwrap();
    assert_eq!(editor.redo(), Ok(None));
    assert_eq!(length(&editor), mm(900));
    editor.undo().unwrap();
    assert_eq!(length(&editor), mm(700));
}

#[test]
fn a_refused_or_idle_command_is_not_a_step() {
    let mut editor = Editor::new(document());
    let start = editor.state();
    assert!(editor.run("Nothing", set_length(0)).is_err());
    // The part is 600 long already.
    assert_eq!(editor.run("The same", set_length(600)), Ok(false));
    assert_eq!(editor.run("Empty", Command::All(Vec::new())), Ok(false));
    assert_eq!(editor.undo_label(), None);
    assert_eq!(editor.state(), start);

    // An idle command does not end what could be done again.
    editor.run("700", set_length(700)).unwrap();
    editor.undo().unwrap();
    assert_eq!(editor.run("The same", set_length(600)), Ok(false));
    assert_eq!(editor.redo_label(), Some("700"));
}

/// A state's number comes back with the state, so a cache keyed by it is
/// right after an undo, and "changed" is right after undoing back to the
/// save.
#[test]
fn a_state_keeps_its_number_through_undo_and_redo() {
    let mut editor = Editor::new(document());
    assert!(editor.is_changed(), "never saved");
    editor.mark_saved();
    assert!(!editor.is_changed());
    let saved = editor.state();

    editor.run("700", set_length(700)).unwrap();
    let at_700 = editor.state();
    assert_ne!(at_700, saved);
    assert!(editor.is_changed());

    editor.undo().unwrap();
    assert_eq!(editor.state(), saved);
    assert!(!editor.is_changed());
    editor.redo().unwrap();
    assert_eq!(editor.state(), at_700);

    // A different change from the same state is a different state, even
    // though one step was taken each time.
    editor.undo().unwrap();
    editor.run("800", set_length(800)).unwrap();
    assert_ne!(editor.state(), at_700);
    assert_ne!(editor.state(), saved);

    // Saving later moves the mark.
    editor.mark_saved();
    editor.undo().unwrap();
    assert!(editor.is_changed());
}

mod groups;
mod joints;
