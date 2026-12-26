// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A document as a scene.
//!
//! The app's view and `kerf-cli shot` must show the same project the same
//! way, so the step from a [`Document`] to a [`Scene`] is written once,
//! here:
//!
//! - A part in a hidden layer is left out. What is not in the scene is not
//!   drawn and cannot be picked, so hiding a layer hides exactly its parts.
//! - A part in a ghosted layer is drawn as a ghost and cannot be picked.
//! - A part is drawn in the colour of its species.
//! - A part's mesh is worked out from its three sizes and kept, so parts of
//!   one size share one mesh, and a scene built again after a part has only
//!   moved sends nothing new to the adapter.
//!
//! What the document does not hold is given beside it in a [`Showing`]:
//! which parts are selected, which one the pointer is over, and which are
//! drawn as ghosts although their layer is shown (a part that is still
//! being placed). A tool that wants to show a change before it is made
//! applies the change to a copy of the document and builds the scene from
//! the copy, so the preview cannot differ from the result.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use kerf_core::{Document, PartId, PartSize, Units, Visibility};
use kerf_geom::{Mesh, PartMeshError, part_mesh, rigid_mm};

use crate::{Ground, Item, Look, Mark, Scene};

/// How parts are shown, beyond what the document itself says.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Showing {
    /// The parts that are selected.
    pub selected: BTreeSet<PartId>,
    /// The part the pointer is over, if any. A selected part stays marked
    /// as selected.
    pub hovered: Option<PartId>,
    /// Parts drawn as ghosts, and not picked, whatever their layer says.
    pub ghosted: BTreeSet<PartId>,
}

impl Ground {
    /// The grid a project is shown on, in steps its units count in: a line
    /// every inch and a stronger one every foot, or a line every 10 mm and a
    /// stronger one every 100 mm. An inch is 25.4 mm by definition. This is
    /// a choice of how to draw, not a size of anything, and the app and
    /// `kerf-cli shot` both take it from here.
    #[must_use]
    pub const fn for_units(units: Units) -> Self {
        match units {
            Units::FractionalInches | Units::DecimalInches => Self {
                spacing_mm: 25.4,
                major_every: 12,
            },
            Units::Millimetres => Self {
                spacing_mm: 10.0,
                major_every: 10,
            },
        }
    }
}

/// A part whose shape could not be worked out.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{part} cannot be drawn: {why}")]
pub struct NoShape {
    /// The part.
    pub part: PartId,
    /// Why it has no mesh.
    #[source]
    pub why: PartMeshError,
}

/// Builds scenes from documents, keeping the meshes between one scene and
/// the next.
#[derive(Debug, Default)]
pub struct SceneBuilder {
    /// The mesh of a part of each size in the last scene built.
    meshes: HashMap<PartSize, Arc<Mesh>>,
}

impl SceneBuilder {
    /// A builder that has no meshes yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The scene of `document`, with the parts in the document's order.
    ///
    /// The id of each item is its part's number, so [`Scene::pick`] answers
    /// with a part number.
    ///
    /// # Errors
    ///
    /// The first part whose shape cannot be worked out. A document does not
    /// hold a part with a size that makes no box, so this is a failure of
    /// the kernel.
    pub fn build(
        &mut self,
        document: &Document,
        showing: &Showing,
        ground: Option<Ground>,
    ) -> Result<Scene, NoShape> {
        let mut used = HashMap::new();
        let mut items = Vec::with_capacity(document.parts().len());
        for part in document.parts() {
            let (Some(layer), Some(stock), Some(species)) = (
                document.layer(part.layer),
                document.stock(&part.stock),
                document.species(&part.species),
            ) else {
                // A document always holds what its parts name.
                continue;
            };
            if layer.visibility == Visibility::Hidden {
                continue;
            }
            let size = part.size(stock);
            let mesh = match used.get(&size).or_else(|| self.meshes.get(&size)) {
                Some(kept) => Arc::clone(kept),
                None => Arc::new(part_mesh(size).map_err(|why| NoShape { part: part.id, why })?),
            };
            used.insert(size, Arc::clone(&mesh));

            let ghost =
                layer.visibility == Visibility::Ghosted || showing.ghosted.contains(&part.id);
            let mark = if showing.selected.contains(&part.id) {
                Mark::Selected
            } else if showing.hovered == Some(part.id) {
                Mark::Hovered
            } else {
                Mark::None
            };
            items.push(Item {
                id: part.id.get(),
                mesh,
                placement: rigid_mm(&part.placement),
                colour: [
                    species.colour.red,
                    species.colour.green,
                    species.colour.blue,
                ],
                look: if ghost { Look::Ghost } else { Look::Solid },
                mark,
                pickable: !ghost,
            });
        }
        // Meshes of sizes no part has any more are let go.
        self.meshes = used;
        Ok(Scene { items, ground })
    }

    /// How many meshes are being kept: one for each size in the last scene.
    #[must_use]
    pub fn meshes_kept(&self) -> usize {
        self.meshes.len()
    }
}

#[cfg(test)]
mod tests {
    use kerf_core::{
        Axis, Category, Colour, Command, Dimension, Grain, Layer, LayerId, Length, Part, Placement,
        Point3, Species, SpeciesId, SpeciesKind, Stock, StockId, Units,
    };

    use super::*;

    fn mm(millimetres: i64) -> Length {
        Length::from_nm(millimetres * Length::NM_PER_MM)
    }

    /// A made-up plank, 90 mm wide and 30 mm thick. No catalogue lists it.
    fn plank() -> Stock {
        Stock {
            id: StockId::new("plank"),
            name: "Plank".to_owned(),
            category: Category::Dimension,
            width: Dimension::Fixed(mm(90)),
            thickness: Dimension::Fixed(mm(30)),
            suggested_length: mm(600),
            lengths: Vec::new(),
            grain: Grain::AlongLength,
            species: Vec::new(),
            source: "made up for the tests".to_owned(),
        }
    }

    fn species(key: &str, colour: Colour) -> Species {
        Species {
            id: SpeciesId::new(key),
            name: key.to_owned(),
            kind: SpeciesKind::Softwood,
            colour,
        }
    }

    const PINE: Colour = Colour::new(200, 170, 120);
    const WALNUT: Colour = Colour::new(90, 60, 45);
    const FRAME: LayerId = LayerId::new(1);
    const TOP: LayerId = LayerId::new(2);

    fn id(number: u64) -> PartId {
        PartId::new(number)
    }

    /// Three planks in the frame, parts 1 to 3, each 600 mm long and 200 mm
    /// further along X than the one before, and a fourth, of walnut and
    /// 400 mm long, in the layer called Top.
    fn document() -> Document {
        let mut document =
            Document::empty(Units::Millimetres, species("pine", PINE), "Frame").unwrap();
        let mut run = |command| {
            document.apply(command).unwrap();
        };
        run(Command::AddStock {
            stock: plank(),
            at: 0,
        });
        run(Command::AddSpecies {
            species: species("walnut", WALNUT),
            at: 1,
        });
        run(Command::AddLayer {
            layer: Layer::new(TOP, "Top"),
            at: 1,
        });
        for number in 1..=4_u64 {
            let along = i64::try_from(number - 1).unwrap() * 200;
            let mut part = Part::of_stock(
                id(number),
                format!("Part {number}"),
                &plank(),
                SpeciesId::new("pine"),
                FRAME,
                Placement::at(Point3::new(mm(along), mm(0), mm(0))),
            );
            if number == 4 {
                part.layer = TOP;
                part.species = SpeciesId::new("walnut");
                part.length = mm(400);
            }
            run(Command::AddPart {
                part,
                at: usize::try_from(number - 1).unwrap(),
            });
        }
        document
    }

    fn set_visibility(document: &mut Document, layer: LayerId, visibility: Visibility) {
        document
            .apply(Command::SetVisibility { layer, visibility })
            .unwrap();
    }

    fn ids(scene: &Scene) -> Vec<u64> {
        scene.items.iter().map(|item| item.id).collect()
    }

    #[test]
    fn every_part_of_a_shown_layer_is_an_item_in_its_species_colour() {
        let scene = SceneBuilder::new()
            .build(&document(), &Showing::default(), None)
            .unwrap();
        assert_eq!(ids(&scene), [1, 2, 3, 4]);
        assert_eq!(scene.ground, None);
        assert_eq!(scene.items[0].colour, [200, 170, 120]);
        assert_eq!(scene.items[3].colour, [90, 60, 45]);
        for item in &scene.items {
            assert_eq!(
                (item.look, item.mark, item.pickable),
                (Look::Solid, Mark::None, true)
            );
        }
        // Part 2 stands 200 mm along X and is not turned.
        assert_eq!(scene.items[1].placement.translation, [200.0, 0.0, 0.0]);
        assert_eq!(
            scene.items[1].placement.rotation,
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
        );
        // The mesh is the part in its own frame: 90 by 30 by 600 mm, with
        // the origin in the middle of the bottom end.
        assert_eq!(
            scene.items[0].mesh.bounds(),
            Some(([-45.0, -15.0, 0.0], [45.0, 15.0, 600.0]))
        );
        assert_eq!(
            scene.items[3].mesh.bounds(),
            Some(([-45.0, -15.0, 0.0], [45.0, 15.0, 400.0]))
        );
    }

    /// The done-when of milestone 1: hiding a layer hides exactly its parts.
    #[test]
    fn hiding_a_layer_leaves_out_exactly_its_parts() {
        let mut builder = SceneBuilder::new();
        let mut document = document();
        set_visibility(&mut document, FRAME, Visibility::Hidden);
        let scene = builder.build(&document, &Showing::default(), None).unwrap();
        assert_eq!(ids(&scene), [4]);

        set_visibility(&mut document, FRAME, Visibility::Shown);
        set_visibility(&mut document, TOP, Visibility::Hidden);
        let scene = builder.build(&document, &Showing::default(), None).unwrap();
        assert_eq!(ids(&scene), [1, 2, 3]);

        // A hidden part is left out even if it is selected or hovered.
        let showing = Showing {
            selected: BTreeSet::from([id(4)]),
            hovered: Some(id(4)),
            ghosted: BTreeSet::from([id(4)]),
        };
        let scene = builder.build(&document, &showing, None).unwrap();
        assert_eq!(ids(&scene), [1, 2, 3]);
    }

    #[test]
    fn a_ghosted_layer_is_drawn_faintly_and_cannot_be_picked() {
        let mut document = document();
        set_visibility(&mut document, TOP, Visibility::Ghosted);
        let scene = SceneBuilder::new()
            .build(&document, &Showing::default(), None)
            .unwrap();
        let looks: Vec<(Look, bool)> = scene
            .items
            .iter()
            .map(|item| (item.look, item.pickable))
            .collect();
        assert_eq!(
            looks,
            [
                (Look::Solid, true),
                (Look::Solid, true),
                (Look::Solid, true),
                (Look::Ghost, false),
            ]
        );
    }

    #[test]
    fn marks_and_ghosts_come_from_what_is_being_shown() {
        let showing = Showing {
            selected: BTreeSet::from([id(1), id(2)]),
            // Part 2 is selected and stays marked so under the pointer.
            hovered: Some(id(2)),
            ghosted: BTreeSet::from([id(3)]),
        };
        let scene = SceneBuilder::new()
            .build(&document(), &showing, None)
            .unwrap();
        let marks: Vec<Mark> = scene.items.iter().map(|item| item.mark).collect();
        assert_eq!(
            marks,
            [Mark::Selected, Mark::Selected, Mark::None, Mark::None]
        );
        assert_eq!(
            (scene.items[2].look, scene.items[2].pickable),
            (Look::Ghost, false)
        );

        let hovering = Showing {
            hovered: Some(id(4)),
            ..Showing::default()
        };
        let scene = SceneBuilder::new()
            .build(&document(), &hovering, None)
            .unwrap();
        assert_eq!(scene.items[3].mark, Mark::Hovered);
        assert_eq!(scene.items[0].mark, Mark::None);
    }

    /// Parts 1 to 3 are one size and share one mesh. Part 4 is shorter and
    /// has its own. Moving a part keeps its mesh; changing its length does
    /// not, and the mesh of a size no part has any more is let go.
    #[test]
    fn parts_of_one_size_share_a_mesh_that_is_kept_while_it_is_used() {
        let mut builder = SceneBuilder::new();
        let mut document = document();
        let first = builder.build(&document, &Showing::default(), None).unwrap();
        assert!(Arc::ptr_eq(&first.items[0].mesh, &first.items[1].mesh));
        assert!(Arc::ptr_eq(&first.items[0].mesh, &first.items[2].mesh));
        assert!(!Arc::ptr_eq(&first.items[0].mesh, &first.items[3].mesh));
        assert_eq!(builder.meshes_kept(), 2);

        document
            .apply(Command::SetPlacement {
                part: id(1),
                placement: Placement::at(Point3::new(mm(5), mm(6), mm(7)))
                    .quarter_turned(Axis::Z, 1, Point3::default())
                    .unwrap(),
            })
            .unwrap();
        let moved = builder.build(&document, &Showing::default(), None).unwrap();
        for (before, after) in first.items.iter().zip(&moved.items) {
            assert!(Arc::ptr_eq(&before.mesh, &after.mesh));
        }
        // A quarter turn about Z through the origin carries (5, 6, 7) to
        // (-6, 5, 7), and the part's X onto the world's Y.
        assert_eq!(moved.items[0].placement.translation, [-6.0, 5.0, 7.0]);
        assert_eq!(
            moved.items[0].placement.rotation,
            [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]
        );

        // Part 4 grows to the length of the others: one mesh is left.
        document
            .apply(Command::SetLength {
                part: id(4),
                length: mm(600),
            })
            .unwrap();
        let grown = builder.build(&document, &Showing::default(), None).unwrap();
        assert!(Arc::ptr_eq(&grown.items[0].mesh, &grown.items[3].mesh));
        assert_eq!(builder.meshes_kept(), 1);
    }

    /// An inch project has a line every 25.4 mm and a stronger one every
    /// 12 x 25.4 = 304.8 mm, a foot. A millimetre project has a line every
    /// 10 mm and a stronger one every 10 x 10 = 100 mm.
    #[test]
    fn the_grid_counts_in_the_projects_units() {
        for units in [Units::FractionalInches, Units::DecimalInches] {
            assert_eq!(
                Ground::for_units(units),
                Ground {
                    spacing_mm: 25.4,
                    major_every: 12
                }
            );
        }
        assert_eq!(
            Ground::for_units(Units::Millimetres),
            Ground {
                spacing_mm: 10.0,
                major_every: 10
            }
        );
    }

    #[test]
    fn the_ground_is_passed_on_and_an_empty_document_is_an_empty_scene() {
        let ground = Ground {
            spacing_mm: 100.0,
            major_every: 10,
        };
        let empty = Document::empty(Units::Millimetres, species("pine", PINE), "Parts").unwrap();
        let scene = SceneBuilder::new()
            .build(&empty, &Showing::default(), Some(ground))
            .unwrap();
        assert!(scene.items.is_empty());
        assert_eq!(scene.ground, Some(ground));
    }
}
