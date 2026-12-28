// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a picture shows: items, each a mesh that stands somewhere, and the
//! ground under them.
//!
//! A scene is plain data. It names no document type: the app turns its parts
//! into items, and this crate draws and picks them. Nothing here stores a
//! length; every number is floating-point millimetres that `kerf-geom`
//! derived.

use std::sync::Arc;

use glam::DVec3;
use kerf_geom::{Mesh, RigidMm};

use crate::drawable::{Reach, joined};

/// Everything one picture shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scene {
    /// The things that are drawn. What is not in this list is not in the
    /// picture: a hidden part is one the app leaves out.
    pub items: Vec<Item>,
    /// The grid on the ground, or `None` for no grid.
    pub ground: Option<Ground>,
}

/// One thing in a scene: a mesh, where it stands and how it is shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// What [`Scene::pick`] reports when this item is under the pointer. The
    /// app uses part numbers. Nothing here asks that two items differ.
    pub id: u64,
    /// The shape, in millimetres in its own frame, each triangle
    /// counter-clockwise seen from outside.
    ///
    /// Items of one shape share one mesh by holding clones of one `Arc`. A
    /// renderer knows a mesh by that `Arc`: it sends each one to the adapter
    /// once and keeps it for as long as scenes go on using it. A mesh that
    /// is built again for every scene is sent again every time.
    pub mesh: Arc<Mesh>,
    /// Where the mesh stands in the world: turned, then shifted.
    pub placement: RigidMm,
    /// The colour of a face that the light meets squarely, as a screen shows
    /// it (sRGB): red, green and blue.
    pub colour: [u8; 3],
    /// Whether the item is drawn as wood or as a faint stand-in.
    pub look: Look,
    /// Whether the item is marked out from the others.
    pub mark: Mark,
    /// Whether the item is drawn with the trouble mark, which says that it
    /// is not shown as it will be made: the app says yes for a part whose
    /// finished shape could not be worked out, and hands over its blank as
    /// the mesh.
    ///
    /// The mark is caution tape: yellow stripes, each in a dark band, that
    /// slant across every face of the item with its wood showing between
    /// them, and its edges drawn in the same yellow with a dark rim. The
    /// stripes are a pattern and not a colour, so they are seen without
    /// colour too: the dark bands show on a pale wood and the yellow on a
    /// dark one.
    ///
    /// The stripes lie on the faces and a [`Mark`] on the edges, so a
    /// troubled item that is hovered or selected shows both: it has that
    /// mark's outline in place of the yellow one, and keeps its stripes. A
    /// troubled ghost has fainter stripes and a ghost's own edges.
    ///
    /// The stripes are laid out on the picture and not on the item. They
    /// are as wide on a small part as on a large one, so they can always be
    /// made out, and they stay where they are while the item turns under
    /// them.
    pub troubled: bool,
    /// Whether [`Scene::pick`] can find the item. The app says no for a
    /// ghosted part and for a preview that follows the pointer.
    pub pickable: bool,
}

/// How an item is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Look {
    /// As wood: lit faces that hide what is behind them, and dark edges.
    #[default]
    Solid,
    /// Faintly, so that what is behind shows through, with fainter edges.
    /// Ghosts are drawn after the solid items.
    Ghost,
    /// See-through, with every edge drawn: the near ones, and the ones
    /// behind and inside that a solid hides, so that a tenon shows inside
    /// its mortise. Its faces hide nothing, so a mark on any item, and its
    /// outline, is drawn whole through it. Drawn with the ghosts, from the
    /// farthest to the nearest.
    XRay,
}

/// How an item is marked out from the others.
///
/// A mark never rests on colour alone: a marked item's edges are drawn
/// heavier as well, and a selected item's edges show through whatever stands
/// in front of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Mark {
    /// Not marked.
    #[default]
    None,
    /// The pointer is over it: its faces are a little lighter and its edges
    /// a little heavier and light.
    Hovered,
    /// It is selected: a heavy bright outline with a dark rim, which shows
    /// faintly through anything in front of it.
    Selected,
}

/// A grid of thin lines on the world's ground plane, Z = 0.
///
/// The grid covers what stands in the scene with a margin, and a patch about
/// the origin when the scene is empty. Its lines stay on whole multiples of
/// the spacing from the origin, so they do not slide as the scene grows.
/// Over a very large scene the finer lines are left out, so the number of
/// lines stays small.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
    /// From one line to the next, in millimetres. More than zero.
    pub spacing_mm: f64,
    /// Every line whose count from the origin is a multiple of this is drawn
    /// a little stronger. At least 1, which makes every line a strong one.
    pub major_every: u32,
}

impl Scene {
    /// The box round every item where it stands, in millimetres: the lowest
    /// corner, then the highest.
    ///
    /// Ghosts count, and so do items that cannot be picked: this is the box
    /// round what is drawn, which [`crate::Camera::home`] frames. The ground
    /// grid does not count. Only corners that a triangle uses count, as in
    /// [`Mesh::bounds`].
    ///
    /// `None` if nothing in the scene has a triangle, and also if any corner
    /// lands at a place that is not a finite number: a box over the other
    /// corners would hide that something is broken.
    #[must_use]
    pub fn bounds_mm(&self) -> Option<([f64; 3], [f64; 3])> {
        let mut reach: Option<Reach> = None;
        for item in &self.items {
            for &index in item.mesh.triangles.iter().flatten() {
                let Some(corner) = usize::try_from(index)
                    .ok()
                    .and_then(|index| item.mesh.positions.get(index))
                else {
                    // An index that names no corner is passed over here, as
                    // in `Mesh::bounds`. Drawing the scene reports it.
                    continue;
                };
                let placed = DVec3::from_array(item.placement.apply(*corner));
                if !placed.is_finite() {
                    return None;
                }
                reach = joined(reach, Some((placed, placed)));
            }
        }
        reach.map(|(lowest, highest)| (lowest.to_array(), highest.to_array()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_shapes::{box_mesh, item, quarter_turn_about_z, shifted};

    /// Two boxes, one shifted and one turned, by hand.
    ///
    /// - The first is 30 x 20 x 10 mm with its lowest corner at its own
    ///   origin, shifted by (100, 0, 5): it spans x from 100 to 130, y from
    ///   0 to 20 and z from 5 to 15.
    /// - The second is the same box turned a quarter turn about Z, which
    ///   takes (x, y) to (-y, x), and then shifted by (0, -50, 0). Its x
    ///   runs from -20 to 0, its y from 0 - 50 to 30 - 50, so from -50 to
    ///   -20, and its z from 0 to 10.
    ///
    /// Together: x from -20 to 130, y from -50 to 20, z from 0 to 15.
    #[test]
    fn the_box_round_a_scene_follows_where_each_item_stands() {
        let mesh = Arc::new(box_mesh([0.0, 0.0, 0.0], [30.0, 20.0, 10.0]));
        let mut turned = quarter_turn_about_z();
        turned.translation = [0.0, -50.0, 0.0];
        let scene = Scene {
            items: vec![
                item(1, &mesh, shifted([100.0, 0.0, 5.0])),
                item(2, &mesh, turned),
            ],
            ground: None,
        };
        assert_eq!(
            scene.bounds_mm(),
            Some(([-20.0, -50.0, 0.0], [130.0, 20.0, 15.0]))
        );
    }

    /// A ghost and an item that cannot be picked are drawn, so they count.
    /// The grid does not: it is laid out from this box.
    #[test]
    fn ghosts_count_and_the_ground_does_not() {
        let mesh = Arc::new(box_mesh([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]));
        let mut ghost = item(7, &mesh, shifted([9.0, 0.0, 0.0]));
        ghost.look = Look::Ghost;
        ghost.pickable = false;
        let scene = Scene {
            items: vec![item(1, &mesh, RigidMm::IDENTITY), ghost],
            ground: Some(Ground {
                spacing_mm: 1000.0,
                major_every: 10,
            }),
        };
        assert_eq!(scene.bounds_mm(), Some(([0.0, 0.0, 0.0], [10.0, 1.0, 1.0])));
    }

    #[test]
    fn a_scene_with_nothing_to_draw_has_no_box() {
        assert_eq!(Scene::default().bounds_mm(), None);
        let empty = Scene {
            items: vec![item(1, &Arc::new(Mesh::default()), RigidMm::IDENTITY)],
            ground: Some(Ground {
                spacing_mm: 10.0,
                major_every: 10,
            }),
        };
        assert_eq!(empty.bounds_mm(), None);
    }

    /// A corner that is not a number, or a shift that is not one, gives no
    /// box at all. A corner that no triangle uses does not count either way.
    #[test]
    fn a_place_that_is_not_a_number_gives_no_box() {
        let sound = Arc::new(box_mesh([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]));
        let mut broken = box_mesh([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
        broken.positions[3][1] = f64::NAN;
        let scene = Scene {
            items: vec![
                item(1, &sound, RigidMm::IDENTITY),
                item(2, &Arc::new(broken), RigidMm::IDENTITY),
            ],
            ground: None,
        };
        assert_eq!(scene.bounds_mm(), None);

        let scene = Scene {
            items: vec![item(1, &sound, shifted([0.0, f64::INFINITY, 0.0]))],
            ground: None,
        };
        assert_eq!(scene.bounds_mm(), None);

        let mut spare = box_mesh([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
        spare.positions.push([f64::NAN, 9000.0, 9000.0]);
        let scene = Scene {
            items: vec![item(1, &Arc::new(spare), RigidMm::IDENTITY)],
            ground: None,
        };
        assert_eq!(scene.bounds_mm(), Some(([0.0, 0.0, 0.0], [1.0, 1.0, 1.0])));
    }
}
