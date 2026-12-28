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
//! - A part the window has put out of sight ([`Showing::out_of_sight`]) is
//!   left out as a part in a hidden layer is.
//! - With [`Showing::xray`] every other part is drawn see-through with all
//!   its edges, and is picked as a solid part is.
//! - A part is drawn in the colour of its species.
//! - A part is drawn with the shape it is handed in [`Shapes`]: its finished
//!   mesh, with its joints cut. This crate does not know joints
//!   (`docs/adr/0013-what-a-joint-does-to-a-part.md`, "Who works it out"),
//!   so whoever does works the meshes out and hands them over.
//! - A part that is handed no shape is drawn as the box of its three sizes.
//!   That mesh is worked out here and kept, so parts of one size share one
//!   mesh, and a scene built again after a part has only moved sends nothing
//!   new to the adapter.
//! - A part whose shape could not be worked out is named in [`Shapes`] too,
//!   and wears the trouble mark over whatever it is drawn with.
//! - What a joint brings with it, a dowel or a peg, is handed in [`Shapes`]
//!   as an [`AccessoryShape`] and drawn right after the part it sits in, as
//!   that part is shown, in another wood than the part's.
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

use crate::style::accessory_colour;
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
    /// Parts left out of the picture, as a part in a hidden layer is,
    /// whatever their layer says: the window's Hide and Isolate.
    pub out_of_sight: BTreeSet<PartId>,
    /// Whether every part that is not a ghost is drawn in the X-ray look
    /// ([`Look::XRay`]) and not as solid wood. Such a part is picked as a
    /// solid one is.
    pub xray: bool,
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

/// The shapes of parts, worked out by someone else and handed in.
///
/// A part's finished shape is its stored box with its joints cut, and the
/// step from a document to those shapes belongs to `kerf-joints` and to the
/// kernel in `kerf-geom`. The app runs that step on a thread of its own and
/// `kerf-cli` in line; either hands the result over here.
/// [`SceneBuilder::build_with_shapes`] draws with it.
#[derive(Debug, Clone, Default)]
pub struct Shapes {
    /// The mesh of each part that has one, in the part's own frame, in
    /// millimetres, each triangle counter-clockwise seen from outside: what
    /// `kerf_geom::part_mesh` gives for a part with no joints.
    ///
    /// A mesh is used as it is, by the `Arc` it comes in, and a renderer
    /// knows a mesh by that `Arc` (see [`crate::Item::mesh`]). So whoever
    /// hands meshes over keeps them: a part handed the same `Arc` for the
    /// next scene sends nothing to the adapter, and parts of one shape
    /// handed clones of one `Arc` are sent once between them.
    ///
    /// A part that is not in this map is drawn as the box of its three
    /// sizes. A mesh for a part that the document does not hold, or that is
    /// in a hidden layer, is passed over.
    pub meshes: HashMap<PartId, Arc<Mesh>>,
    /// The parts whose shape could not be worked out: a joint in them could
    /// not be cut. Each is drawn with the mesh it is handed in
    /// [`Shapes::meshes`], which is for the caller to choose and is as a
    /// rule the box of its blank, or as its box if it is handed none; and
    /// it wears the trouble mark, so that the blank is not taken for the
    /// part as it will be cut. [`crate::Item::troubled`] says what the mark
    /// looks like.
    ///
    /// Being troubled changes nothing else: the part is picked, selected,
    /// hovered, ghosted and hidden as any other. A part that the document
    /// does not hold is passed over here too.
    ///
    /// This is here and not in [`Showing`] because it comes from the same
    /// working-out as the meshes do, and is out of date when they are.
    pub troubled: BTreeSet<PartId>,
    /// The things joints bring with them that have a shape: dowels, pegs,
    /// splines, loose tenons (`docs/adr/0020-what-a-joint-brings-with-it.md`).
    /// Each is drawn with the part it sits in, in the order given; one with
    /// no shape of its own, a screw, is not handed in.
    pub accessories: Vec<AccessoryShape>,
}

/// A thing a joint brings with it, as it is handed in to be drawn.
///
/// It is drawn as an item of its own, right after the part it sits in:
/// where that part stands, and as that part is shown. It is left out with
/// the part, ghosted with it, drawn in the X-ray look with it, marked when
/// the part is hovered or selected, and picked as the part, so that a click
/// on a dowel's end is a click on the board it sits in. Its colour is
/// [`crate::accessory_colour`] of the part's wood, so it reads as another
/// piece of wood. It never wears the trouble mark: what it fills is worked
/// out with its joint, and a joint that does not fit brings nothing.
#[derive(Debug, Clone)]
pub struct AccessoryShape {
    /// The part it sits in. One the document does not hold, or that is not
    /// drawn, takes it out of the picture with it.
    pub part: PartId,
    /// Its shape in the own frame of that part, in millimetres, each
    /// triangle counter-clockwise seen from outside. As for
    /// [`Shapes::meshes`], a renderer knows it by its `Arc`.
    pub mesh: Arc<Mesh>,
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

/// Builds scenes from documents, keeping the meshes it works out itself
/// between one scene and the next.
#[derive(Debug, Default)]
pub struct SceneBuilder {
    /// The box of each size that a part of the last scene was drawn as for
    /// want of a shape handed in.
    meshes: HashMap<PartSize, Arc<Mesh>>,
}

impl SceneBuilder {
    /// A builder that has no meshes yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The scene of `document` with no shapes handed in: every part is
    /// drawn as the box of its three sizes. See
    /// [`SceneBuilder::build_with_shapes`], which this is with no
    /// [`Shapes`].
    ///
    /// # Errors
    ///
    /// The first part whose box cannot be worked out, as there.
    pub fn build(
        &mut self,
        document: &Document,
        showing: &Showing,
        ground: Option<Ground>,
    ) -> Result<Scene, NoShape> {
        self.build_with_shapes(document, showing, &Shapes::default(), ground)
    }

    /// The scene of `document`, with the parts in the document's order and
    /// each part in the shape `shapes` hands it.
    ///
    /// A part with a mesh in [`Shapes::meshes`] is drawn with that mesh, the
    /// same `Arc`, and is picked by it: a ray through the opening of a
    /// mortise goes on to the mortise's floor. A part with none is drawn as
    /// the box of its three sizes, which is worked out here and kept by size.
    /// A part in [`Shapes::troubled`] is drawn the same way and wears the
    /// trouble mark.
    ///
    /// The id of each item is its part's number, so [`Scene::pick`] answers
    /// with a part number.
    ///
    /// # Errors
    ///
    /// The first part with no shape handed in whose box cannot be worked
    /// out. A document does not hold a part with a size that makes no box,
    /// so this is a failure of the kernel. A mesh that is handed in is not
    /// looked into here: [`crate::SceneRenderer::set_scene`] refuses one
    /// that cannot be drawn and names the part.
    pub fn build_with_shapes(
        &mut self,
        document: &Document,
        showing: &Showing,
        shapes: &Shapes,
        ground: Option<Ground>,
    ) -> Result<Scene, NoShape> {
        let mut used = HashMap::new();
        let mut brought: HashMap<PartId, Vec<&Arc<Mesh>>> = HashMap::new();
        for accessory in &shapes.accessories {
            brought
                .entry(accessory.part)
                .or_default()
                .push(&accessory.mesh);
        }
        let mut items = Vec::with_capacity(document.parts().len() + shapes.accessories.len());
        for part in document.parts() {
            let (Some(layer), Some(stock), Some(species)) = (
                document.layer(part.layer),
                document.stock(&part.stock),
                document.species(&part.species),
            ) else {
                // A document always holds what its parts name.
                continue;
            };
            if layer.visibility == Visibility::Hidden || showing.out_of_sight.contains(&part.id) {
                continue;
            }
            let mesh = if let Some(handed) = shapes.meshes.get(&part.id) {
                Arc::clone(handed)
            } else {
                let size = part.size(stock);
                let mesh = match used.get(&size).or_else(|| self.meshes.get(&size)) {
                    Some(kept) => Arc::clone(kept),
                    None => {
                        Arc::new(part_mesh(size).map_err(|why| NoShape { part: part.id, why })?)
                    }
                };
                used.insert(size, Arc::clone(&mesh));
                mesh
            };

            let ghost =
                layer.visibility == Visibility::Ghosted || showing.ghosted.contains(&part.id);
            let mark = if showing.selected.contains(&part.id) {
                Mark::Selected
            } else if showing.hovered == Some(part.id) {
                Mark::Hovered
            } else {
                Mark::None
            };
            let wood = [
                species.colour.red,
                species.colour.green,
                species.colour.blue,
            ];
            let item = Item {
                id: part.id.get(),
                mesh,
                placement: rigid_mm(&part.placement),
                colour: wood,
                look: if ghost {
                    Look::Ghost
                } else if showing.xray {
                    Look::XRay
                } else {
                    Look::Solid
                },
                mark,
                troubled: shapes.troubled.contains(&part.id),
                pickable: !ghost,
            };
            // Each is the part's item in all but its mesh and its colour.
            let with_part: Vec<Item> = brought
                .remove(&part.id)
                .unwrap_or_default()
                .into_iter()
                .map(|mesh| Item {
                    mesh: Arc::clone(mesh),
                    colour: accessory_colour(wood),
                    troubled: false,
                    ..item.clone()
                })
                .collect();
            items.push(item);
            items.extend(with_part);
        }
        // Boxes of sizes that no part was drawn as this time are let go.
        self.meshes = used;
        Ok(Scene { items, ground })
    }

    /// How many meshes are being kept: one for each size of a part that the
    /// last scene drew as its box. Meshes that were handed in are not
    /// counted: whoever handed them in keeps them.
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
    use crate::test_shapes::pocketed_box;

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
            rough_thickness: None,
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
            ..Showing::default()
        };
        let scene = builder.build(&document, &showing, None).unwrap();
        assert_eq!(ids(&scene), [1, 2, 3]);
    }

    /// A part the window puts out of sight is left out as a hidden layer's
    /// part is, whatever else is said of it. In X-ray every part but a
    /// ghost has the X-ray look and is picked as a solid part is.
    #[test]
    fn out_of_sight_is_left_out_and_x_ray_is_a_look() {
        let mut builder = SceneBuilder::new();
        let mut document = document();
        let showing = Showing {
            selected: BTreeSet::from([id(2)]),
            out_of_sight: BTreeSet::from([id(2), id(3)]),
            ..Showing::default()
        };
        let scene = builder.build(&document, &showing, None).unwrap();
        assert_eq!(ids(&scene), [1, 4]);

        set_visibility(&mut document, TOP, Visibility::Ghosted);
        let showing = Showing {
            xray: true,
            ..Showing::default()
        };
        let scene = builder.build(&document, &showing, None).unwrap();
        let looks: Vec<(Look, bool)> = scene
            .items
            .iter()
            .map(|item| (item.look, item.pickable))
            .collect();
        assert_eq!(
            looks,
            [
                (Look::XRay, true),
                (Look::XRay, true),
                (Look::XRay, true),
                (Look::Ghost, false),
            ]
        );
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
            ..Showing::default()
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

    /// The plank of parts 1 to 3 with a mortise in its Front face, built by
    /// hand: the box from (-45, -15, 0) to (45, 15, 600), with a pocket from
    /// x = -20 to 20 and z = 250 to 350, 20 mm deep from the face at y = 15,
    /// so its floor is at y = -5.
    fn mortised() -> Arc<Mesh> {
        Arc::new(pocketed_box(
            [-45.0, -15.0, 0.0],
            [45.0, 15.0, 600.0],
            [-20.0, 20.0],
            [250.0, 350.0],
            20.0,
        ))
    }

    fn handed(meshes: &[(u64, &Arc<Mesh>)]) -> Shapes {
        Shapes {
            meshes: meshes
                .iter()
                .map(|(number, mesh)| (id(*number), Arc::clone(mesh)))
                .collect(),
            troubled: BTreeSet::new(),
            accessories: Vec::new(),
        }
    }

    /// A dowel 10 mm across as a box (the drawing does not care that it is
    /// round), 40 mm long, standing in part 1's Front face at 300 mm up:
    /// x from -5 to 5, y from 5 to 25 (so 10 mm of it stands proud of the
    /// face at y = 15), z from 295 to 305.
    fn dowel() -> Arc<Mesh> {
        Arc::new(crate::test_shapes::box_mesh(
            [-5.0, 5.0, 295.0],
            [5.0, 25.0, 305.0],
        ))
    }

    /// An accessory is an item right after the part it sits in, standing
    /// where the part stands, shown as the part is shown, picked as the
    /// part, and drawn in another wood than the part's.
    ///
    /// Part 1 is handed two (one the dowel, one a second mesh), part 2 one,
    /// and part 99, which the document does not hold, one that is passed
    /// over. Then part 2 is selected, part 1 hovered, and part 4's layer
    /// ghosted with an accessory of its own; then X-ray; then part 2 is put
    /// out of sight and the frame hidden.
    #[test]
    fn an_accessory_is_shown_with_the_part_it_sits_in() {
        let dowel = dowel();
        let spline = Arc::new(crate::test_shapes::box_mesh(
            [-2.0, -15.0, 100.0],
            [2.0, 15.0, 160.0],
        ));
        let mut shapes = Shapes::default();
        for (part, mesh) in [(1, &dowel), (2, &dowel), (99, &dowel), (1, &spline)] {
            shapes.accessories.push(AccessoryShape {
                part: id(part),
                mesh: Arc::clone(mesh),
            });
        }
        let mut builder = SceneBuilder::new();
        let mut document = document();
        let scene = builder
            .build_with_shapes(&document, &Showing::default(), &shapes, None)
            .unwrap();
        assert_eq!(ids(&scene), [1, 1, 1, 2, 2, 3, 4]);
        assert!(Arc::ptr_eq(&scene.items[1].mesh, &dowel));
        assert!(Arc::ptr_eq(&scene.items[2].mesh, &spline));
        assert!(Arc::ptr_eq(&scene.items[4].mesh, &dowel));
        // Part 2 stands 200 mm along X, and so does its dowel.
        assert_eq!(scene.items[4].placement, scene.items[3].placement);
        assert_eq!(scene.items[4].placement.translation, [200.0, 0.0, 0.0]);
        // Pine (200, 170, 120), and its dowel (142, 114, 80), worked by hand
        // in the test of `accessory_colour`.
        assert_eq!(scene.items[3].colour, [200, 170, 120]);
        assert_eq!(scene.items[4].colour, [142, 114, 80]);
        assert!(scene.items.iter().all(|item| !item.troubled));

        // A ray along -Y at x = 200, z = 300 meets part 2's dowel at y = 25,
        // 175 mm from y = 200, before the board's face at y = 15: and it is
        // part 2 that is picked.
        let hit = scene
            .pick(&crate::Ray {
                origin_mm: [200.0, 200.0, 300.0],
                direction: [0.0, -1.0, 0.0],
            })
            .unwrap();
        assert_eq!(hit.id, 2);
        assert!((hit.distance_mm - 175.0).abs() < 1e-9, "{hit:?}");

        // Marked, ghosted and see-through with its part.
        shapes.accessories.push(AccessoryShape {
            part: id(4),
            mesh: Arc::clone(&dowel),
        });
        shapes.troubled.insert(id(2));
        set_visibility(&mut document, TOP, Visibility::Ghosted);
        let showing = Showing {
            selected: BTreeSet::from([id(2)]),
            hovered: Some(id(1)),
            ..Showing::default()
        };
        let scene = builder
            .build_with_shapes(&document, &showing, &shapes, None)
            .unwrap();
        let shown: Vec<(u64, Look, Mark, bool, bool)> = scene
            .items
            .iter()
            .map(|item| (item.id, item.look, item.mark, item.pickable, item.troubled))
            .collect();
        assert_eq!(
            shown,
            [
                (1, Look::Solid, Mark::Hovered, true, false),
                (1, Look::Solid, Mark::Hovered, true, false),
                (1, Look::Solid, Mark::Hovered, true, false),
                (2, Look::Solid, Mark::Selected, true, true),
                (2, Look::Solid, Mark::Selected, true, false),
                (3, Look::Solid, Mark::None, true, false),
                (4, Look::Ghost, Mark::None, false, false),
                (4, Look::Ghost, Mark::None, false, false),
            ]
        );
        // Walnut (90, 60, 45) has a paler dowel, (154, 126, 97).
        assert_eq!(scene.items[7].colour, [154, 126, 97]);

        let xray = Showing {
            xray: true,
            ..Showing::default()
        };
        let scene = builder
            .build_with_shapes(&document, &xray, &shapes, None)
            .unwrap();
        let looks: Vec<Look> = scene.items.iter().map(|item| item.look).collect();
        assert_eq!(
            looks,
            [
                Look::XRay,
                Look::XRay,
                Look::XRay,
                Look::XRay,
                Look::XRay,
                Look::XRay,
                Look::Ghost,
                Look::Ghost
            ]
        );

        // Left out with its part.
        let away = Showing {
            out_of_sight: BTreeSet::from([id(2)]),
            ..Showing::default()
        };
        let scene = builder
            .build_with_shapes(&document, &away, &shapes, None)
            .unwrap();
        assert_eq!(ids(&scene), [1, 1, 1, 3, 4, 4]);
        set_visibility(&mut document, FRAME, Visibility::Hidden);
        let scene = builder
            .build_with_shapes(&document, &Showing::default(), &shapes, None)
            .unwrap();
        assert_eq!(ids(&scene), [4, 4]);
    }

    /// An accessory moves with its part: the same shapes with part 1 moved
    /// and turned put its dowel where the part went, and send nothing new.
    #[test]
    fn an_accessory_moves_with_its_part() {
        let dowel = dowel();
        let shapes = Shapes {
            accessories: vec![AccessoryShape {
                part: id(1),
                mesh: Arc::clone(&dowel),
            }],
            ..Shapes::default()
        };
        let mut document = document();
        document
            .apply(Command::SetPlacement {
                part: id(1),
                placement: Placement::at(Point3::new(mm(5), mm(6), mm(7)))
                    .quarter_turned(Axis::Z, 1, Point3::default())
                    .unwrap(),
            })
            .unwrap();
        let scene = SceneBuilder::new()
            .build_with_shapes(&document, &Showing::default(), &shapes, None)
            .unwrap();
        assert_eq!(scene.items[1].placement.translation, [-6.0, 5.0, 7.0]);
        assert_eq!(scene.items[1].placement, scene.items[0].placement);
        assert!(Arc::ptr_eq(&scene.items[1].mesh, &dowel));
    }

    /// A troubled part is drawn with what it is handed and wears the mark,
    /// and nothing else about it changes.
    ///
    /// Part 1 is handed the mortised plank and is not troubled. Part 2 is
    /// troubled and handed a blank of its own, which is what a caller does
    /// for a part whose joint could not be cut. Part 3 is troubled and
    /// handed nothing, and gets the box of its sizes. Part 4 is neither.
    /// Part 99 is troubled and is not in the document.
    ///
    /// Then the same with part 2 selected, part 3 under the pointer, and
    /// part 4's layer ghosted with part 4 troubled: the marks and the ghost
    /// are what they are for an untroubled part, and part 2 can be picked.
    /// Then with the frame hidden: its troubled parts are left out.
    #[test]
    fn a_troubled_part_wears_the_mark_on_the_shape_it_is_handed() {
        let mortised = mortised();
        let blank = Arc::new(part_mesh(document().parts()[1].size(&plank())).unwrap());
        let mut shapes = handed(&[(1, &mortised), (2, &blank)]);
        shapes.troubled = BTreeSet::from([id(2), id(3), id(99)]);
        let mut builder = SceneBuilder::new();
        let mut document = document();

        let scene = builder
            .build_with_shapes(&document, &Showing::default(), &shapes, None)
            .unwrap();
        assert_eq!(ids(&scene), [1, 2, 3, 4]);
        let troubled =
            |scene: &Scene| -> Vec<bool> { scene.items.iter().map(|item| item.troubled).collect() };
        assert_eq!(troubled(&scene), [false, true, true, false]);
        assert!(Arc::ptr_eq(&scene.items[0].mesh, &mortised));
        assert!(Arc::ptr_eq(&scene.items[1].mesh, &blank));
        assert_eq!(scene.items[2].mesh.triangles.len(), 12);
        assert_eq!(
            scene.items[2].mesh.bounds(),
            Some(([-45.0, -15.0, 0.0], [45.0, 15.0, 600.0]))
        );
        for item in &scene.items {
            assert_eq!(
                (item.look, item.mark, item.pickable),
                (Look::Solid, Mark::None, true)
            );
        }
        // No shapes handed in: nothing is troubled.
        let plain = builder.build(&document, &Showing::default(), None).unwrap();
        assert_eq!(troubled(&plain), [false; 4]);

        shapes.troubled.insert(id(4));
        set_visibility(&mut document, TOP, Visibility::Ghosted);
        let showing = Showing {
            selected: BTreeSet::from([id(2)]),
            hovered: Some(id(3)),
            ghosted: BTreeSet::new(),
            ..Showing::default()
        };
        let scene = builder
            .build_with_shapes(&document, &showing, &shapes, None)
            .unwrap();
        assert_eq!(troubled(&scene), [false, true, true, true]);
        let shown: Vec<(Look, Mark, bool)> = scene
            .items
            .iter()
            .map(|item| (item.look, item.mark, item.pickable))
            .collect();
        assert_eq!(
            shown,
            [
                (Look::Solid, Mark::None, true),
                (Look::Solid, Mark::Selected, true),
                (Look::Solid, Mark::Hovered, true),
                (Look::Ghost, Mark::None, false),
            ]
        );
        // Part 2 stands 200 mm along X. A ray at the middle of its Front
        // face, at y = 15, meets it 185 mm on: a troubled part is picked.
        let hit = scene
            .pick(&crate::Ray {
                origin_mm: [200.0, 200.0, 300.0],
                direction: [0.0, -1.0, 0.0],
            })
            .unwrap();
        assert_eq!(hit.id, 2);
        assert!((hit.distance_mm - 185.0).abs() < 1e-9, "{hit:?}");

        set_visibility(&mut document, FRAME, Visibility::Hidden);
        let scene = builder
            .build_with_shapes(&document, &showing, &shapes, None)
            .unwrap();
        assert_eq!(ids(&scene), [4]);
        assert_eq!(troubled(&scene), [true]);
    }

    /// A part that is handed a shape is drawn with that very mesh, the same
    /// `Arc`, and stands where it stood. Two parts handed one `Arc` share
    /// it, and building again with the same shapes gives the same `Arc`s,
    /// so a renderer sends the mesh once.
    #[test]
    fn a_shape_that_is_handed_in_is_the_mesh_in_the_scene() {
        let mortised = mortised();
        let shapes = handed(&[(1, &mortised), (3, &mortised)]);
        let mut builder = SceneBuilder::new();
        let scene = builder
            .build_with_shapes(&document(), &Showing::default(), &shapes, None)
            .unwrap();
        assert_eq!(ids(&scene), [1, 2, 3, 4]);
        assert!(Arc::ptr_eq(&scene.items[0].mesh, &mortised));
        assert!(Arc::ptr_eq(&scene.items[2].mesh, &mortised));
        // 28 triangles: the pocket is there. A box has 12.
        assert_eq!(scene.items[0].mesh.triangles.len(), 28);
        // Part 3 stands 400 mm along X, in its species' colour, as before.
        assert_eq!(scene.items[2].placement.translation, [400.0, 0.0, 0.0]);
        assert_eq!(scene.items[2].colour, [200, 170, 120]);
        assert_eq!(
            (
                scene.items[2].look,
                scene.items[2].mark,
                scene.items[2].pickable
            ),
            (Look::Solid, Mark::None, true)
        );

        let again = builder
            .build_with_shapes(&document(), &Showing::default(), &shapes, None)
            .unwrap();
        for (before, after) in scene.items.iter().zip(&again.items) {
            assert!(Arc::ptr_eq(&before.mesh, &after.mesh));
        }
    }

    /// A part that is handed no shape is drawn as the box of its three
    /// sizes, as it was before shapes could be handed in, and that box is
    /// kept by size from one scene to the next. Meshes that were handed in
    /// are not kept here.
    ///
    /// Parts 1 and 3 are handed the mortised plank. Part 2, of the same
    /// size, gets the box of 90 x 30 x 600 mm, and part 4 its own of 400 mm:
    /// two boxes kept. Then part 2 is handed the mortised plank as well, and
    /// only part 4's box is kept. Then no shapes at all, through `build`:
    /// parts 1 to 3 share one box again.
    #[test]
    fn a_part_that_is_handed_no_shape_is_drawn_as_its_box() {
        let mortised = mortised();
        let mut builder = SceneBuilder::new();
        let some = builder
            .build_with_shapes(
                &document(),
                &Showing::default(),
                &handed(&[(1, &mortised), (3, &mortised)]),
                None,
            )
            .unwrap();
        assert!(!Arc::ptr_eq(&some.items[1].mesh, &mortised));
        assert_eq!(some.items[1].mesh.triangles.len(), 12);
        assert_eq!(
            some.items[1].mesh.bounds(),
            Some(([-45.0, -15.0, 0.0], [45.0, 15.0, 600.0]))
        );
        assert_eq!(
            some.items[3].mesh.bounds(),
            Some(([-45.0, -15.0, 0.0], [45.0, 15.0, 400.0]))
        );
        assert_eq!(builder.meshes_kept(), 2);

        // Moved on to the next scene: the boxes are the ones kept.
        let again = builder
            .build_with_shapes(
                &document(),
                &Showing::default(),
                &handed(&[(1, &mortised)]),
                None,
            )
            .unwrap();
        assert!(Arc::ptr_eq(&again.items[1].mesh, &some.items[1].mesh));
        assert!(Arc::ptr_eq(&again.items[3].mesh, &some.items[3].mesh));
        // Part 3 is handed nothing now, and shares part 2's box.
        assert!(Arc::ptr_eq(&again.items[2].mesh, &again.items[1].mesh));

        let most = builder
            .build_with_shapes(
                &document(),
                &Showing::default(),
                &handed(&[(1, &mortised), (2, &mortised), (3, &mortised)]),
                None,
            )
            .unwrap();
        assert!(Arc::ptr_eq(&most.items[1].mesh, &mortised));
        assert_eq!(builder.meshes_kept(), 1);

        let none = builder
            .build(&document(), &Showing::default(), None)
            .unwrap();
        for item in &none.items[..3] {
            assert!(Arc::ptr_eq(&item.mesh, &none.items[0].mesh));
            assert_eq!(item.mesh.triangles.len(), 12);
        }
        assert!(Arc::ptr_eq(&none.items[3].mesh, &some.items[3].mesh));
        assert_eq!(builder.meshes_kept(), 2);
    }

    /// Layers mean what they meant, with shapes handed in: a hidden layer's
    /// parts are left out whatever is handed in for them, and a ghosted
    /// part is a ghost of the shape it was handed, and cannot be picked. A
    /// mesh for a part the document does not hold is passed over.
    #[test]
    fn hidden_and_ghosted_layers_are_as_before_with_shapes_handed_in() {
        let (mortised, short) = (
            mortised(),
            Arc::new(pocketed_box(
                [-45.0, -15.0, 0.0],
                [45.0, 15.0, 400.0],
                [-20.0, 20.0],
                [150.0, 250.0],
                20.0,
            )),
        );
        let shapes = handed(&[
            (1, &mortised),
            (2, &mortised),
            (3, &mortised),
            (4, &short),
            (99, &mortised),
        ]);
        let mut builder = SceneBuilder::new();
        let mut document = document();

        set_visibility(&mut document, FRAME, Visibility::Hidden);
        let scene = builder
            .build_with_shapes(&document, &Showing::default(), &shapes, None)
            .unwrap();
        assert_eq!(ids(&scene), [4]);
        assert!(Arc::ptr_eq(&scene.items[0].mesh, &short));

        set_visibility(&mut document, FRAME, Visibility::Shown);
        set_visibility(&mut document, TOP, Visibility::Ghosted);
        let showing = Showing {
            ghosted: BTreeSet::from([id(2)]),
            ..Showing::default()
        };
        let scene = builder
            .build_with_shapes(&document, &showing, &shapes, None)
            .unwrap();
        assert_eq!(ids(&scene), [1, 2, 3, 4]);
        let looks: Vec<(Look, bool)> = scene
            .items
            .iter()
            .map(|item| (item.look, item.pickable))
            .collect();
        assert_eq!(
            looks,
            [
                (Look::Solid, true),
                (Look::Ghost, false),
                (Look::Solid, true),
                (Look::Ghost, false),
            ]
        );
        assert!(Arc::ptr_eq(&scene.items[1].mesh, &mortised));
        assert!(Arc::ptr_eq(&scene.items[3].mesh, &short));
        // Nothing was drawn as a box, so none is kept.
        assert_eq!(builder.meshes_kept(), 0);
    }

    /// A click goes by the shape that was handed in. Part 1 stands at the
    /// origin and is not turned, so the world is its own frame.
    ///
    /// A ray from (0, 200, 300) along -Y comes at the middle of its Front
    /// face, which is at y = 15: 185 mm on. With the mortised plank handed
    /// in, the ray goes through the mortise's opening to its floor at y =
    /// -5: 205 mm on. Part 2, 200 mm along X, is handed nothing, and the
    /// same ray moved over to it meets its face.
    #[test]
    fn a_pick_goes_by_the_shape_that_was_handed_in() {
        let ray_at = |x: f64| crate::Ray {
            origin_mm: [x, 200.0, 300.0],
            direction: [0.0, -1.0, 0.0],
        };
        let mut builder = SceneBuilder::new();
        let boxes = builder
            .build(&document(), &Showing::default(), None)
            .unwrap();
        let hit = boxes.pick(&ray_at(0.0)).unwrap();
        assert_eq!(hit.id, 1);
        assert!((hit.distance_mm - 185.0).abs() < 1e-9, "{hit:?}");

        let cut = builder
            .build_with_shapes(
                &document(),
                &Showing::default(),
                &handed(&[(1, &mortised())]),
                None,
            )
            .unwrap();
        let hit = cut.pick(&ray_at(0.0)).unwrap();
        assert_eq!(hit.id, 1);
        assert!((hit.distance_mm - 205.0).abs() < 1e-9, "{hit:?}");
        assert!((hit.point_mm[1] + 5.0).abs() < 1e-9, "{hit:?}");
        let hit = cut.pick(&ray_at(200.0)).unwrap();
        assert_eq!(hit.id, 2);
        assert!((hit.distance_mm - 185.0).abs() < 1e-9, "{hit:?}");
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
