// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A scene worked out in memory, before anything is sent to the adapter.
//!
//! Everything that can be wrong with a scene is found here, with no adapter
//! in sight: so a mistake is reported as that mistake on any machine, and a
//! scene that is refused leaves the renderer as it was.

use std::collections::HashMap;
use std::sync::Arc;

use glam::DVec3;
use kerf_geom::{Mesh, RigidMm};

use super::pipelines::{Record, STAYS, Way, rows_of};
use crate::RenderError;
use crate::drawable::{Ball, Drawable, Reach, drawable, joined};
use crate::edges::feature_edges;
use crate::ground::{GroundLines, Layout};
use crate::lines::{LineCorner, line_corners};
use crate::scene::{Item, Look, Mark, Scene};
use crate::style;

/// The order things are drawn in. Each step is drawn over the ones before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Phase {
    /// The faces of solid items, which hide one another by depth.
    Faces,
    /// The stripes of the trouble mark on solid items: after every solid
    /// face, so that a part in front hides them as it hides the faces they
    /// lie on, and before every line, so that edges and marks are drawn
    /// over them.
    Stripes,
    /// The grid, after the faces so that it is mixed with whatever it lies
    /// over, and before everything that is drawn on top of it.
    Ground,
    /// The edges of solid items.
    Edges,
    /// Ghosts, faces and then edges, the farthest ghost first, so that a
    /// nearer ghost is mixed over a farther one. A troubled ghost's stripes
    /// come between its faces and its edges.
    Ghosts,
    /// A selected item's outline where something is in front of it.
    Behind,
    /// The dark rims of selected items' outlines, all before any bright
    /// line, so that one item's rim never covers another's line.
    Rims,
    /// The bright lines of marked items, and of troubled ones that have no
    /// mark.
    Marks,
}

/// Which corners a draw uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    /// The faces of the mesh with this key.
    Faces(usize),
    /// The edges of the mesh with this key.
    Edges(usize),
    /// One of the grid's four sets of lines, by its place in
    /// [`GroundLines::sets`].
    Ground(usize),
}

/// One draw of a planned scene.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Planned {
    pub(crate) phase: Phase,
    pub(crate) way: Way,
    pub(crate) source: Source,
    /// Which of the plan's records goes with it.
    pub(crate) record: u32,
    /// The middle of the thing drawn, in the world. Ghosts are put in
    /// order by how far this is from the eye.
    pub(crate) middle: DVec3,
}

/// A mesh the renderer has not got yet, made ready to send.
pub(crate) struct Fresh {
    /// What the renderer knows the mesh by: see [`key_of`].
    pub(crate) key: usize,
    /// The first item that shows it, for a message about it.
    pub(crate) item: u64,
    pub(crate) mesh: Arc<Mesh>,
    pub(crate) faces: Drawable,
    pub(crate) edges: Vec<LineCorner>,
}

/// A scene worked out: what to send, and what to draw in what order.
pub(crate) struct Plan {
    /// The meshes to send.
    pub(crate) fresh: Vec<Fresh>,
    /// Where the grid's lines are. `None` for no grid.
    pub(crate) layout: Option<Layout>,
    /// The grid's lines, if the renderer has not got the lines of this
    /// layout already.
    pub(crate) ground: Option<GroundLines>,
    pub(crate) records: Vec<Record>,
    /// In the order they are drawn, but for the ghosts, whose order depends
    /// on the camera.
    pub(crate) draws: Vec<Planned>,
    /// The ball round everything that is drawn, the grid included.
    pub(crate) around: Option<Ball>,
    /// The keys of every mesh the scene shows.
    pub(crate) used: Vec<usize>,
}

/// What a renderer knows a mesh by: where the `Arc` keeps it. Two items
/// that hold clones of one `Arc` show one mesh. The renderer keeps a clone
/// of every `Arc` it has a key for, so the place cannot be given to another
/// mesh in the meantime.
pub(crate) fn key_of(mesh: &Arc<Mesh>) -> usize {
    Arc::as_ptr(mesh).addr()
}

impl Plan {
    /// Works a scene out.
    ///
    /// `held` says what the renderer has on the adapter already: for the
    /// key of a mesh it holds, the box round that mesh in its own frame.
    /// `laid` is the layout of the grid lines it holds.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::BadMesh`] for a mesh that cannot be drawn and
    /// [`RenderError::BadScene`] for an item that stands nowhere or a grid
    /// that cannot be laid out. Each names the item.
    pub(crate) fn new(
        scene: &Scene,
        held: &dyn Fn(usize) -> Option<Option<Reach>>,
        laid: Option<Layout>,
    ) -> Result<Self, RenderError> {
        let mut plan = Self {
            fresh: Vec::new(),
            layout: None,
            ground: None,
            records: Vec::new(),
            draws: Vec::new(),
            around: None,
            used: Vec::new(),
        };
        // The box round each mesh of this scene in its own frame, by key.
        let mut reaches: HashMap<usize, Option<Reach>> = HashMap::new();
        // The box round the items where they stand.
        let mut standing: Option<Reach> = None;

        for item in &scene.items {
            let rows = rows_of(&item.placement).ok_or_else(|| {
                RenderError::BadScene(format!(
                    "item {} stands nowhere: its placement holds a number that is not one, or \
                     one too large to draw with",
                    item.id
                ))
            })?;
            let key = key_of(&item.mesh);
            let reach = match reaches.get(&key) {
                Some(reach) => *reach,
                None => {
                    let reach = match held(key) {
                        Some(reach) => reach,
                        None => plan.make_ready(key, item)?,
                    };
                    reaches.insert(key, reach);
                    plan.used.push(key);
                    reach
                }
            };
            // A mesh with no triangles is nowhere, and nothing is drawn.
            let Some(reach) = reach else {
                continue;
            };
            let placed = placed_reach(&item.placement, reach);
            standing = joined(standing, Some(placed));
            plan.add_item(item, key, rows, (placed.0 + placed.1) / 2.0)?;
        }

        let mut drawn = standing;
        if let Some(ground) = &scene.ground {
            let layout = Layout::new(ground, standing)?;
            let (lowest, highest) = layout.reach();
            let middle = (lowest + highest) / 2.0;
            // Each set hides the ones after it where they cross: see
            // `GroundLines`.
            for set in 0..4 {
                let record = Record::lines(STAYS, &style::ground_stroke(set));
                plan.add(
                    Phase::Ground,
                    Way::Edges,
                    Source::Ground(set),
                    record,
                    middle,
                )?;
            }
            plan.ground = (laid != Some(layout)).then(|| layout.lines());
            plan.layout = Some(layout);
            drawn = joined(drawn, Some((lowest, highest)));
        }
        plan.around = drawn.map(Ball::round);
        // A stable sort: within one step, things stay in the scene's order.
        plan.draws.sort_by_key(|draw| draw.phase);
        Ok(plan)
    }

    /// Makes a mesh ready to send and returns the box round it.
    fn make_ready(&mut self, key: usize, item: &Item) -> Result<Option<Reach>, RenderError> {
        let faces = drawable(&item.mesh).map_err(|error| match error {
            RenderError::BadMesh(problem) => {
                RenderError::BadMesh(format!("item {}: {problem}", item.id))
            }
            other => other,
        })?;
        let reach = faces.reach;
        self.fresh.push(Fresh {
            key,
            item: item.id,
            mesh: Arc::clone(&item.mesh),
            faces,
            edges: line_corners(&feature_edges(&item.mesh)),
        });
        Ok(reach)
    }

    /// Adds the draws of one item: its faces and edges, the stripes of the
    /// trouble mark if it is troubled, and the lines of its mark.
    fn add_item(
        &mut self,
        item: &Item,
        key: usize,
        rows: [[f32; 4]; 3],
        middle: DVec3,
    ) -> Result<(), RenderError> {
        let colour = style::face_colour(item.colour, item.mark);
        let (faces, edges) = (Source::Faces(key), Source::Edges(key));
        let mut add = |phase, way, source, record| self.add(phase, way, source, record, middle);
        let lines = |stroke| Record::lines(rows, stroke);
        // The trouble mark: over the item's faces, a dark band and then the
        // bright stripe down its middle. An untroubled item has neither
        // draw, so its picture is what it was before there was such a mark.
        let stripes = |stroke| Record::stripes(rows, stroke, style::TROUBLE_EVERY_PX);
        match item.look {
            Look::Solid => {
                let solid = Record::faces(rows, colour, 1.0);
                add(Phase::Faces, Way::Faces, faces, solid)?;
                if item.troubled {
                    let (band, stripe) = (&style::TROUBLE_BAND, &style::TROUBLE_STRIPE);
                    add(Phase::Stripes, Way::Stripes, faces, stripes(band))?;
                    add(Phase::Stripes, Way::Stripes, faces, stripes(stripe))?;
                }
                add(Phase::Edges, Way::Edges, edges, lines(&style::EDGE))?;
            }
            Look::Ghost => {
                let faint = Record::faces(rows, colour, style::GHOST_COVER);
                add(Phase::Ghosts, Way::GhostFaces, faces, faint)?;
                if item.troubled {
                    let (band, stripe) = (&style::GHOST_TROUBLE_BAND, &style::GHOST_TROUBLE_STRIPE);
                    add(Phase::Ghosts, Way::Stripes, faces, stripes(band))?;
                    add(Phase::Ghosts, Way::Stripes, faces, stripes(stripe))?;
                }
                add(Phase::Ghosts, Way::Lines, edges, lines(&style::GHOST_EDGE))?;
            }
            Look::XRay => {
                // Faces that hide nothing, and every edge over everything:
                // the ones behind and inside as well as the near ones.
                let clear = Record::faces(rows, colour, style::XRAY_COVER);
                add(Phase::Ghosts, Way::ClearFaces, faces, clear)?;
                if item.troubled {
                    let (band, stripe) = (&style::GHOST_TROUBLE_BAND, &style::GHOST_TROUBLE_STRIPE);
                    add(Phase::Ghosts, Way::Stripes, faces, stripes(band))?;
                    add(Phase::Ghosts, Way::Stripes, faces, stripes(stripe))?;
                }
                add(
                    Phase::Ghosts,
                    Way::LinesOver,
                    edges,
                    lines(&style::XRAY_EDGE),
                )?;
            }
        }
        match item.mark {
            // A troubled item with no mark gets an outline of its own: the
            // dark bands of its stripes would otherwise eat into its shape
            // where they meet the dark background. A hovered or selected
            // one has that mark's outline, and a ghost a ghost's edges.
            Mark::None if item.troubled && item.look == Look::Solid => {
                add(Phase::Rims, Way::Lines, edges, lines(&style::TROUBLE_RIM))?;
                add(Phase::Marks, Way::Lines, edges, lines(&style::TROUBLE_EDGE))?;
            }
            Mark::None => {}
            Mark::Hovered => {
                add(Phase::Rims, Way::Lines, edges, lines(&style::HOVER_RIM))?;
                add(Phase::Marks, Way::Lines, edges, lines(&style::HOVER_EDGE))?;
            }
            Mark::Selected => {
                // Through whatever stands in front, but not through the
                // item's own near faces.
                let behind = lines(&style::SELECTED_BEHIND).facing_the_eye();
                add(Phase::Behind, Way::LinesOver, edges, behind)?;
                add(Phase::Rims, Way::Lines, edges, lines(&style::SELECTED_RIM))?;
                add(
                    Phase::Marks,
                    Way::Lines,
                    edges,
                    lines(&style::SELECTED_LINE),
                )?;
            }
        }
        Ok(())
    }

    fn add(
        &mut self,
        phase: Phase,
        way: Way,
        source: Source,
        record: Record,
        middle: DVec3,
    ) -> Result<(), RenderError> {
        let index = u32::try_from(self.records.len()).map_err(|_| {
            RenderError::BadScene("it has more things in it than can be drawn at once".to_owned())
        })?;
        self.records.push(record);
        self.draws.push(Planned {
            phase,
            way,
            source,
            record: index,
            middle,
        });
        Ok(())
    }
}

/// The box round a box that has been moved: round its eight corners where
/// they end up.
///
/// For a mesh that is turned this is larger than the box round the mesh's
/// own corners where they end up, and never smaller, which is all that
/// setting the nearest and farthest depth asks. For a mesh that is not
/// moved at all it is the mesh's own box to the last bit, so the plain
/// picture of one part is drawn between the depths it always was.
fn placed_reach(placement: &RigidMm, (lowest, highest): Reach) -> Reach {
    let corner = |index: usize| {
        let pick = |axis: usize| {
            if index & (1 << axis) == 0 {
                lowest[axis]
            } else {
                highest[axis]
            }
        };
        DVec3::from_array(placement.apply([pick(0), pick(1), pick(2)]))
    };
    let first = corner(0);
    (1..8).fold((first, first), |(low, high), index| {
        let corner = corner(index);
        (low.min(corner), high.max(corner))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Ground;
    use crate::test_shapes::{box_mesh, item, quarter_turn_about_z, shifted};

    fn nothing_held(_: usize) -> Option<Option<Reach>> {
        None
    }

    fn cube() -> Arc<Mesh> {
        Arc::new(box_mesh([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]))
    }

    /// A box that is not moved keeps its own box to the last bit, and one
    /// that is turned gets the box round where its corners end up.
    ///
    /// The box is 30 x 20 x 10 mm from (1, 2, 3). A quarter turn about Z
    /// takes (x, y) to (-y, x), so x then runs from -22 to -2 and y from 1
    /// to 31; shifted by (100, 0, 0), x runs from 78 to 98.
    #[test]
    fn a_moved_box_is_the_box_round_its_corners() {
        let reach = (DVec3::new(1.0, 2.0, 3.0), DVec3::new(31.0, 22.0, 13.0));
        assert_eq!(placed_reach(&RigidMm::IDENTITY, reach), reach);

        let mut turned = quarter_turn_about_z();
        turned.translation = [100.0, 0.0, 0.0];
        assert_eq!(
            placed_reach(&turned, reach),
            (DVec3::new(78.0, 1.0, 3.0), DVec3::new(98.0, 31.0, 13.0))
        );
    }

    /// One solid, unmarked item is two draws: its faces, then its edges.
    /// Its mesh is fresh, and the ball round the scene is the ball round
    /// the item: about (105, 5, 5), with half the cube's diagonal for its
    /// radius, 10 x root 3 / 2 = 8.6603.
    #[test]
    fn a_plain_item_is_its_faces_and_its_edges() {
        let scene = Scene {
            items: vec![item(4, &cube(), shifted([100.0, 0.0, 0.0]))],
            ground: None,
        };
        let plan = Plan::new(&scene, &nothing_held, None).unwrap();
        assert_eq!(plan.fresh.len(), 1);
        assert_eq!(plan.fresh[0].item, 4);
        // 12 triangles of 3 corners, and 12 edges of 6.
        assert_eq!(plan.fresh[0].faces.corners.len(), 36);
        assert_eq!(plan.fresh[0].edges.len(), 72);
        let steps: Vec<(Phase, Way)> = plan.draws.iter().map(|d| (d.phase, d.way)).collect();
        assert_eq!(
            steps,
            [(Phase::Faces, Way::Faces), (Phase::Edges, Way::Edges)]
        );
        assert_eq!(plan.records.len(), 2);
        assert!(plan.layout.is_none() && plan.ground.is_none());
        let ball = plan.around.unwrap();
        assert_eq!(ball.centre, DVec3::new(105.0, 5.0, 5.0));
        assert!((ball.radius - 8.6603).abs() < 1e-4, "{}", ball.radius);
    }

    /// Every look and mark, and the grid, in one scene: the draws come out
    /// in the order of the steps, and within a step in the scene's order.
    ///
    /// Item 1 is solid and selected, item 2 a ghost, item 3 solid and
    /// hovered, item 4 solid. All four share one mesh, which is made ready
    /// once.
    #[test]
    fn the_draws_come_in_the_order_of_the_steps() {
        let mesh = cube();
        let mut selected = item(1, &mesh, RigidMm::IDENTITY);
        selected.mark = Mark::Selected;
        let mut ghost = item(2, &mesh, shifted([20.0, 0.0, 0.0]));
        ghost.look = Look::Ghost;
        let mut hovered = item(3, &mesh, shifted([40.0, 0.0, 0.0]));
        hovered.mark = Mark::Hovered;
        let plain = item(4, &mesh, shifted([60.0, 0.0, 0.0]));
        let scene = Scene {
            items: vec![selected, ghost, hovered, plain],
            ground: Some(Ground {
                spacing_mm: 10.0,
                major_every: 5,
            }),
        };
        let plan = Plan::new(&scene, &nothing_held, None).unwrap();
        assert_eq!(plan.fresh.len(), 1);
        assert_eq!(plan.used, [key_of(&mesh)]);

        let key = key_of(&mesh);
        let (faces, edges) = (Source::Faces(key), Source::Edges(key));
        let steps: Vec<(Phase, Way, Source)> = plan
            .draws
            .iter()
            .map(|draw| (draw.phase, draw.way, draw.source))
            .collect();
        assert_eq!(
            steps,
            [
                (Phase::Faces, Way::Faces, faces),
                (Phase::Faces, Way::Faces, faces),
                (Phase::Faces, Way::Faces, faces),
                (Phase::Ground, Way::Edges, Source::Ground(0)),
                (Phase::Ground, Way::Edges, Source::Ground(1)),
                (Phase::Ground, Way::Edges, Source::Ground(2)),
                (Phase::Ground, Way::Edges, Source::Ground(3)),
                (Phase::Edges, Way::Edges, edges),
                (Phase::Edges, Way::Edges, edges),
                (Phase::Edges, Way::Edges, edges),
                (Phase::Ghosts, Way::GhostFaces, faces),
                (Phase::Ghosts, Way::Lines, edges),
                (Phase::Behind, Way::LinesOver, edges),
                // The selected item's rim and the hovered item's.
                (Phase::Rims, Way::Lines, edges),
                (Phase::Rims, Way::Lines, edges),
                (Phase::Marks, Way::Lines, edges),
                (Phase::Marks, Way::Lines, edges),
            ]
        );
        // Each draw has a record of its own.
        let mut records: Vec<u32> = plan.draws.iter().map(|draw| draw.record).collect();
        records.sort_unstable();
        assert_eq!(records, (0..17).collect::<Vec<u32>>());
        assert_eq!(plan.records.len(), 17);
        // The grid is new to the renderer, so its lines are in the plan.
        assert!(plan.layout.is_some() && plan.ground.is_some());
    }

    /// A troubled item has the trouble mark's draws beside its own, and an
    /// untroubled one has none of them.
    ///
    /// - Solid and unmarked: after its faces, the stripes' dark band and
    ///   their bright stripe, both from the faces' own corners; then its
    ///   edges; then its own outline, a rim and a line.
    /// - Solid and selected: the same stripes, and the selection's three
    ///   draws in place of the troubled outline.
    /// - A ghost: the stripes between its faces and its edges, in the
    ///   ghosts' step, so that they are drawn with the ghost, in its turn
    ///   from the farthest to the nearest. It has no outline of its own.
    ///
    /// Each stripes draw carries its stroke's numbers and the spacing: a
    /// band 7 pixels wide and a stripe of 3, one pixel nearer than the face,
    /// 20 pixels from one to the next (`style.rs`).
    #[test]
    fn a_troubled_item_has_stripes_over_its_faces() {
        let mesh = cube();
        let key = key_of(&mesh);
        let (faces, edges) = (Source::Faces(key), Source::Edges(key));
        let steps_of = |item: Item| {
            let scene = Scene {
                items: vec![item],
                ground: None,
            };
            let plan = Plan::new(&scene, &nothing_held, None).unwrap();
            // The mesh is sent once, however many draws use it.
            assert_eq!(plan.fresh.len(), 1);
            let steps: Vec<(Phase, Way, Source)> = plan
                .draws
                .iter()
                .map(|draw| (draw.phase, draw.way, draw.source))
                .collect();
            (plan, steps)
        };
        let troubled = |mark, look| Item {
            troubled: true,
            mark,
            look,
            ..item(1, &mesh, RigidMm::IDENTITY)
        };

        let (plan, steps) = steps_of(troubled(Mark::None, Look::Solid));
        assert_eq!(
            steps,
            [
                (Phase::Faces, Way::Faces, faces),
                (Phase::Stripes, Way::Stripes, faces),
                (Phase::Stripes, Way::Stripes, faces),
                (Phase::Edges, Way::Edges, edges),
                (Phase::Rims, Way::Lines, edges),
                (Phase::Marks, Way::Lines, edges),
            ]
        );
        let record_of = |draw: usize| plan.records[plan.draws[draw].record as usize];
        assert_eq!(
            record_of(1),
            Record::stripes(STAYS, &style::TROUBLE_BAND, 20.0)
        );
        assert_eq!(
            record_of(2),
            Record::stripes(STAYS, &style::TROUBLE_STRIPE, 20.0)
        );
        assert_eq!(record_of(4), Record::lines(STAYS, &style::TROUBLE_RIM));
        assert_eq!(record_of(5), Record::lines(STAYS, &style::TROUBLE_EDGE));

        let (_, steps) = steps_of(troubled(Mark::Selected, Look::Solid));
        assert_eq!(
            steps,
            [
                (Phase::Faces, Way::Faces, faces),
                (Phase::Stripes, Way::Stripes, faces),
                (Phase::Stripes, Way::Stripes, faces),
                (Phase::Edges, Way::Edges, edges),
                (Phase::Behind, Way::LinesOver, edges),
                (Phase::Rims, Way::Lines, edges),
                (Phase::Marks, Way::Lines, edges),
            ]
        );

        let (plan, steps) = steps_of(troubled(Mark::None, Look::Ghost));
        assert_eq!(
            steps,
            [
                (Phase::Ghosts, Way::GhostFaces, faces),
                (Phase::Ghosts, Way::Stripes, faces),
                (Phase::Ghosts, Way::Stripes, faces),
                (Phase::Ghosts, Way::Lines, edges),
            ]
        );
        let record_of = |draw: usize| plan.records[plan.draws[draw].record as usize];
        assert_eq!(
            record_of(1),
            Record::stripes(STAYS, &style::GHOST_TROUBLE_BAND, 20.0)
        );
        assert_eq!(
            record_of(2),
            Record::stripes(STAYS, &style::GHOST_TROUBLE_STRIPE, 20.0)
        );

        // Untroubled, the same three items have none of the stripes' draws
        // and none in the stripes' step.
        for (mark, look) in [
            (Mark::None, Look::Solid),
            (Mark::Selected, Look::Solid),
            (Mark::None, Look::Ghost),
        ] {
            let (_, steps) = steps_of(Item {
                troubled: false,
                ..troubled(mark, look)
            });
            assert!(
                steps
                    .iter()
                    .all(|(phase, way, _)| *phase != Phase::Stripes && *way != Way::Stripes),
                "{mark:?} {look:?}: {steps:?}"
            );
        }
        // The stripes' step is after the faces and before every line.
        assert!(Phase::Faces < Phase::Stripes && Phase::Stripes < Phase::Ground);
    }

    /// An item in the X-ray look is drawn with the ghosts: faces that hide
    /// nothing, then every edge over everything. Selected, it has the
    /// selection's three draws after those, as a solid item has.
    #[test]
    fn an_x_ray_item_is_clear_faces_and_every_edge() {
        let mesh = cube();
        let key = key_of(&mesh);
        let (faces, edges) = (Source::Faces(key), Source::Edges(key));
        let steps_of = |mark| {
            let scene = Scene {
                items: vec![Item {
                    look: Look::XRay,
                    mark,
                    ..item(1, &mesh, RigidMm::IDENTITY)
                }],
                ground: None,
            };
            let plan = Plan::new(&scene, &nothing_held, None).unwrap();
            let steps: Vec<(Phase, Way, Source)> = plan
                .draws
                .iter()
                .map(|draw| (draw.phase, draw.way, draw.source))
                .collect();
            (plan, steps)
        };
        let (plan, steps) = steps_of(Mark::None);
        assert_eq!(
            steps,
            [
                (Phase::Ghosts, Way::ClearFaces, faces),
                (Phase::Ghosts, Way::LinesOver, edges),
            ]
        );
        let record_of = |draw: usize| plan.records[plan.draws[draw].record as usize];
        assert_eq!(record_of(1), Record::lines(STAYS, &style::XRAY_EDGE));
        // The faces' cover is the X-ray's own.
        let colour = style::face_colour(crate::test_shapes::PALE, Mark::None);
        assert_eq!(
            record_of(0),
            Record::faces(STAYS, colour, style::XRAY_COVER)
        );

        let (_, steps) = steps_of(Mark::Selected);
        assert_eq!(
            steps,
            [
                (Phase::Ghosts, Way::ClearFaces, faces),
                (Phase::Ghosts, Way::LinesOver, edges),
                (Phase::Behind, Way::LinesOver, edges),
                (Phase::Rims, Way::Lines, edges),
                (Phase::Marks, Way::Lines, edges),
            ]
        );
    }

    /// A mesh the renderer holds is not made ready again, and the lines of
    /// a grid it holds are not laid again.
    #[test]
    fn what_the_renderer_holds_is_not_made_ready_again() {
        let mesh = cube();
        let scene = Scene {
            items: vec![
                item(1, &mesh, RigidMm::IDENTITY),
                item(2, &mesh, shifted([30.0, 0.0, 0.0])),
            ],
            ground: Some(Ground {
                spacing_mm: 10.0,
                major_every: 5,
            }),
        };
        let first = Plan::new(&scene, &nothing_held, None).unwrap();
        assert_eq!(first.fresh.len(), 1);
        assert!(first.ground.is_some());

        let reach = first.fresh[0].faces.reach;
        let held = move |key: usize| (key == key_of(&mesh)).then_some(reach);
        let second = Plan::new(&scene, &held, first.layout).unwrap();
        assert!(second.fresh.is_empty());
        assert!(second.ground.is_none());
        assert_eq!(second.layout, first.layout);
        assert_eq!(second.draws, first.draws);
        assert_eq!(second.around, first.around);
        assert_eq!(second.used, first.used);
    }

    /// The ball round a scene with a grid holds the grid too.
    ///
    /// A cube of 10 mm at the origin on a grid of 10 mm with a strong line
    /// every 5: the margin is one strong spacing, 50 mm, so the grid runs
    /// from -50 to 100 both ways (`ground.rs` works a layout out by hand).
    /// The box round cube and grid is (-50, -50, 0) to (100, 100, 10): its
    /// middle is (25, 25, 5) and its radius half the root of 150^2 + 150^2
    /// + 10^2 = 45,100, which is 212.368 / 2 = 106.184.
    #[test]
    fn the_ball_round_a_scene_holds_the_grid() {
        let scene = Scene {
            items: vec![item(1, &cube(), RigidMm::IDENTITY)],
            ground: Some(Ground {
                spacing_mm: 10.0,
                major_every: 5,
            }),
        };
        let ball = Plan::new(&scene, &nothing_held, None)
            .unwrap()
            .around
            .unwrap();
        assert_eq!(ball.centre, DVec3::new(25.0, 25.0, 5.0));
        assert!((ball.radius - 106.184).abs() < 1e-3, "{}", ball.radius);
    }

    /// An empty scene is a plan with nothing in it, and with a grid it is
    /// the grid alone. Neither is an error. An item whose mesh has no
    /// triangles is not drawn, and does not move the grid.
    #[test]
    fn an_empty_scene_is_a_plan_and_not_an_error() {
        let plan = Plan::new(&Scene::default(), &nothing_held, None).unwrap();
        assert!(plan.draws.is_empty() && plan.fresh.is_empty());
        assert_eq!(plan.around, None);

        let ground = Some(Ground {
            spacing_mm: 10.0,
            major_every: 10,
        });
        let empty = Plan::new(
            &Scene {
                items: Vec::new(),
                ground,
            },
            &nothing_held,
            None,
        )
        .unwrap();
        // The grid's four sets of lines.
        assert_eq!(empty.draws.len(), 4);
        // A metre each way: the ball's radius is half of 2,000 x root 2.
        let ball = empty.around.unwrap();
        assert_eq!(ball.centre, DVec3::ZERO);
        assert!((ball.radius - 1414.2136).abs() < 1e-3, "{}", ball.radius);

        let hollow = Plan::new(
            &Scene {
                items: vec![item(
                    1,
                    &Arc::new(Mesh::default()),
                    shifted([5e3, 0.0, 0.0]),
                )],
                ground,
            },
            &nothing_held,
            None,
        )
        .unwrap();
        assert_eq!(hollow.draws.len(), 4);
        assert_eq!(hollow.around, empty.around);
        // The mesh is still handed over, so that it is known next time.
        assert_eq!(hollow.fresh.len(), 1);
    }

    /// What is wrong with a scene is said with the item it is wrong in.
    #[test]
    fn a_scene_that_cannot_be_drawn_names_the_item() {
        let mut broken = box_mesh([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
        broken.triangles[0][0] = 99;
        let scene = Scene {
            items: vec![
                item(1, &cube(), RigidMm::IDENTITY),
                item(7, &Arc::new(broken), RigidMm::IDENTITY),
            ],
            ground: None,
        };
        let error = Plan::new(&scene, &nothing_held, None).err().unwrap();
        assert_eq!(
            error.to_string(),
            "the solid cannot be drawn: item 7: a triangle uses corner 99, but the mesh has \
             only 8 corners"
        );

        for bad in [f64::NAN, f64::INFINITY, 1e300] {
            let scene = Scene {
                items: vec![item(12, &cube(), shifted([0.0, bad, 0.0]))],
                ground: None,
            };
            let error = Plan::new(&scene, &nothing_held, None).err().unwrap();
            assert_eq!(
                error.to_string(),
                "the scene cannot be drawn: item 12 stands nowhere: its placement holds a number \
                 that is not one, or one too large to draw with",
                "{bad}"
            );
        }

        let scene = Scene {
            items: vec![item(1, &cube(), RigidMm::IDENTITY)],
            ground: Some(Ground {
                spacing_mm: 0.0,
                major_every: 10,
            }),
        };
        let error = Plan::new(&scene, &nothing_held, None).err().unwrap();
        assert!(matches!(error, RenderError::BadScene(_)), "{error}");
    }
}
