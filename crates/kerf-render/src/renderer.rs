// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Drawing a scene into a texture, on a device that someone else owns.

use std::collections::HashMap;
use std::sync::Arc;

use glam::DVec3;
use kerf_geom::Mesh;

use crate::drawable::{Ball, Corner, Drawable, Reach, drawable};
use crate::error::one_line;
use crate::ground::Layout;
use crate::light::{Shading, linear_colour};
use crate::lines::{Line, LineCorner, line_corners};
use crate::scene::Scene;
use crate::{Camera, RenderError};

mod pipelines;
mod plan;

use pipelines::{Pipelines, Record, STAYS, ViewUniform, Way};
pub(crate) use plan::Plan;
use plan::{Phase, Source};

/// The format of a texture that [`SceneRenderer::draw`] draws into.
///
/// Eight bits each of red, green, blue and alpha, holding colour as it is
/// shown and saved (sRGB-encoded), and not converted by the adapter. This is
/// the one format egui accepts for a texture it is handed, and the one a PNG
/// file holds.
pub const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The format the picture is drawn and averaged in. The adapter treats what
/// is written to it as linear light and stores it as a screen holds it, and
/// goes the other way when it reads.
///
/// Whether the adapter then averages a pixel's samples as light or as the
/// stored bytes is up to its driver: the Vulkan specification asks for
/// light and does not require it. The drivers Kerf's tests have run on
/// average as light: Mesa's Intel driver through Vulkan and through OpenGL,
/// and Mesa's software Vulkan driver. A driver that averaged bytes would
/// draw edges too dark, and `a_half_covered_pixel_holds_half_the_light`
/// fails on it: that test draws in this format through the whole pipeline
/// and wants byte 188 where such a driver gives 128.
/// `averaging_bytes_fails_the_check_above` plants that fault to show it.
const LIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// 32-bit float depth. Every adapter can draw into it with four samples.
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// How a pixel's samples become one colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Averaging {
    /// As light: an edge pixel half covered by white on black comes out at
    /// half the light, which a screen holds as 188. This is how Kerf draws.
    InLinearLight,
    /// As the bytes a screen holds, where the same pixel comes out as 128:
    /// too dark, so edges look thin and ragged. Not how Kerf draws; it is
    /// here so that a test can plant the fault and see it caught.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only this crate's tests plant this fault")
    )]
    OfShownBytes,
}

/// How the picture is built.
///
/// Everything Kerf shows is drawn with [`PassSetup::PLAN`]. The other
/// settings exist only for this crate's tests, which draw once without a
/// depth buffer, once with a single sample and once averaging bytes, to
/// prove that they would notice each of those faults.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PassSetup {
    /// Samples per pixel. More than one smooths the edges.
    pub(crate) samples: u32,
    /// Whether nearer surfaces hide farther ones whatever order they are
    /// drawn in.
    pub(crate) depth: bool,
    /// How a pixel's samples become one colour.
    pub(crate) averaging: Averaging,
    /// The colours and the light.
    pub(crate) shading: Shading,
}

impl PassSetup {
    /// Four samples per pixel and a depth buffer, as the milestone 0 plan
    /// fixes them, averaged in linear light.
    pub(crate) const PLAN: Self = Self {
        samples: 4,
        depth: true,
        averaging: Averaging::InLinearLight,
        shading: Shading::PLAN,
    };

    /// The format the solids are drawn in.
    const fn scene_format(&self) -> wgpu::TextureFormat {
        match self.averaging {
            Averaging::InLinearLight => LIGHT_FORMAT,
            Averaging::OfShownBytes => TARGET_FORMAT,
        }
    }
}

/// Runs `work` and turns any error the device raises meanwhile into a
/// [`RenderError`].
///
/// Without this, the graphics library's answer to an error is to panic. An
/// error scope catches one kind of error, so there are three, and they have
/// to be closed innermost first.
///
/// Only the validation scope has a test. An out-of-memory or an internal
/// error cannot be raised on purpose on a real adapter.
pub(crate) fn guarded<T>(
    device: &wgpu::Device,
    doing: &'static str,
    work: impl FnOnce() -> T,
) -> Result<T, RenderError> {
    let out_of_memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let value = work();
    // On a native device the answer is ready at once; nothing waits here.
    let errors = [validation, internal, out_of_memory].map(|scope| pollster::block_on(scope.pop()));
    match errors.into_iter().flatten().next() {
        Some(error) => Err(RenderError::Gpu {
            doing,
            message: one_line(&error),
        }),
        None => Ok(value),
    }
}

/// Corners that are on the adapter, ready to be drawn from any camera: the
/// corners of a mesh's triangles, or of the rectangles its lines are drawn
/// as.
#[derive(Debug, Clone)]
struct Sent {
    corners: wgpu::Buffer,
    count: u32,
}

/// A mesh of a scene that is on the adapter.
struct Stored {
    /// Kept so that the place the mesh is known by stays its own: see
    /// [`plan::key_of`].
    _mesh: Arc<Mesh>,
    /// `None` for a mesh with no triangles.
    faces: Option<Sent>,
    /// `None` for a mesh with no edges to draw.
    edges: Option<Sent>,
    /// The box round the mesh in its own frame. `None` for a mesh with no
    /// triangles.
    reach: Option<Reach>,
}

/// The grid lines that are on the adapter, and the layout they are of.
struct GroundSent {
    layout: Layout,
    /// The four sets of lines, as `GroundLines` has them. `None` for a set
    /// with no lines in it.
    sets: [Option<Sent>; 4],
}

/// One draw of what is shown.
struct Draw {
    phase: Phase,
    way: Way,
    corners: Sent,
    /// Which record goes with it.
    record: u32,
    /// The middle of the thing drawn, in the world.
    middle: DVec3,
}

/// What a picture drawn now would show.
#[derive(Default)]
struct Shown {
    /// In the order they are drawn, but for the ghosts.
    draws: Vec<Draw>,
    /// The buffer the draws' records are in. `None` with nothing to draw.
    records: Option<wgpu::Buffer>,
    /// The ball round everything that is drawn.
    around: Option<Ball>,
}

impl Shown {
    /// The draws in the order to draw them in from where `eye` is. See
    /// [`drawing_order`].
    fn order(&self, eye: DVec3) -> Vec<&Draw> {
        let steps: Vec<(Phase, DVec3)> = self
            .draws
            .iter()
            .map(|draw| (draw.phase, draw.middle))
            .collect();
        drawing_order(&steps, eye)
            .into_iter()
            .filter_map(|index| self.draws.get(index))
            .collect()
    }
}

/// The finishing pass, which copies the averaged picture into the texture
/// that was asked for. See `finish.wgsl`.
struct Finish {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

/// The textures a picture needs besides the one that was asked for. They are
/// kept from one draw to the next for as long as the size stays the same.
struct Attachments {
    size: wgpu::Extent3d,
    /// Where the samples are drawn before they are averaged. `None` with one
    /// sample per pixel.
    samples: Option<wgpu::TextureView>,
    /// The averaged picture in linear light, and its binding for the
    /// finishing pass. `None` when bytes are averaged: then the samples are
    /// averaged straight into the texture that was asked for.
    averaged: Option<(wgpu::TextureView, wgpu::BindGroup)>,
    depth: Option<wgpu::TextureView>,
}

impl Attachments {
    fn new(
        device: &wgpu::Device,
        setup: PassSetup,
        finish: Option<&Finish>,
        size: wgpu::Extent3d,
    ) -> Self {
        let texture = |label, format, sample_count, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size,
                    mip_level_count: 1,
                    sample_count,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let drawn_into = wgpu::TextureUsages::RENDER_ATTACHMENT;
        Self {
            size,
            samples: (setup.samples > 1).then(|| {
                texture(
                    "kerf scene samples",
                    setup.scene_format(),
                    setup.samples,
                    drawn_into,
                )
            }),
            averaged: finish.map(|finish| {
                let view = texture(
                    "kerf scene averaged",
                    LIGHT_FORMAT,
                    1,
                    // Read by the finishing pass. A test also copies it out,
                    // to see that the finishing pass changed no byte.
                    drawn_into
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_SRC,
                );
                let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("kerf finish"),
                    layout: &finish.layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    }],
                });
                (view, bind_group)
            }),
            depth: setup
                .depth
                .then(|| texture("kerf scene depth", DEPTH_FORMAT, setup.samples, drawn_into)),
        }
    }
}

/// Draws a scene into a texture.
///
/// This is the one place Kerf's solids are drawn. The app keeps one of these
/// on the device it shares with egui and shows the texture in a panel;
/// [`crate::render_scene_offscreen`] and [`crate::render_offscreen`] make
/// one on a device of their own. All get the same picture, because all run
/// this code.
///
/// What to draw is handed over with [`SceneRenderer::set_scene`]: items of
/// many colours, ghosts, marks and a ground grid. A mesh is sent to the
/// adapter the first time a scene shows it and stays there while scenes go
/// on showing it, so setting a scene again with its parts moved, as a drag
/// does for every picture, sends a few numbers for each part and no mesh.
/// [`SceneRenderer::draw`] then draws what was set from any camera, as often
/// as the view is turned.
///
/// [`SceneRenderer::set_mesh`] is the plain way in: one part in one colour,
/// with no edge lines and no grid.
///
/// The picture is drawn with a depth buffer and four samples per pixel. The
/// adapter averages the samples, as linear light on every driver Kerf's
/// tests have run on, and the texture that is handed over receives the
/// result as a screen holds it.
pub struct SceneRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    setup: PassSetup,
    pipelines: Pipelines,
    /// `None` when bytes are averaged, which needs no finishing pass.
    finish: Option<Finish>,
    /// The record of the plain picture's one part: it lies where its mesh
    /// does and has the plan's colour. Written once, when this is made.
    plain_record: wgpu::Buffer,
    /// The meshes of the scene that is set, by [`plan::key_of`].
    store: HashMap<usize, Stored>,
    /// The grid lines of the scene that is set, or of the last one that had
    /// a grid.
    ground: Option<GroundSent>,
    /// The buffer scenes' records are written to, and how many it holds. It
    /// is kept from one scene to the next and replaced when one needs more.
    records: Option<(wgpu::Buffer, usize)>,
    shown: Shown,
    attachments: Option<Attachments>,
    /// How many pixels wide a line of width one is drawn.
    line_scale: f64,
    /// How many meshes have been sent to the adapter since this was made.
    meshes_sent: u64,
}

impl SceneRenderer {
    /// Prepares to draw on `device`, and keeps its own handles to `device`
    /// and `queue`. No mesh is set yet: a picture drawn now is all
    /// background.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::Gpu`] if the device refuses a shader or a
    /// pipeline.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Self, RenderError> {
        Self::with_setup(device, queue, PassSetup::PLAN)
    }

    pub(crate) fn with_setup(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        setup: PassSetup,
    ) -> Result<Self, RenderError> {
        guarded(device, "preparing to draw", || {
            Self::build(device, queue, setup)
        })
    }

    fn build(device: &wgpu::Device, queue: &wgpu::Queue, setup: PassSetup) -> Self {
        let plain = Record::faces(STAYS, linear_colour(setup.shading.part), 1.0);
        let plain_record = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kerf plain record"),
            size: size_of::<Record>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&plain_record, 0, bytemuck::bytes_of(&plain));

        Self {
            device: device.clone(),
            queue: queue.clone(),
            setup,
            pipelines: Pipelines::new(device, setup),
            finish: (setup.averaging == Averaging::InLinearLight).then(|| build_finish(device)),
            plain_record,
            store: HashMap::new(),
            ground: None,
            records: None,
            shown: Shown::default(),
            attachments: None,
            line_scale: 1.0,
            meshes_sent: 0,
        }
    }

    /// Hands over one solid to draw, in place of whatever was set before:
    /// the plain picture of one part, in the plan's one colour, with no edge
    /// lines and no grid.
    ///
    /// This is the picture `kerf-cli shot` has drawn since milestone 0, and
    /// the one the flake holds against a reference image, so it must not
    /// change by a byte. A scene of one item drawn by
    /// [`SceneRenderer::set_scene`] shows the same faces with edge lines
    /// over them.
    ///
    /// The mesh is in millimetres, each triangle counter-clockwise seen from
    /// outside; faces seen from inside the solid are not drawn. It is sent
    /// to the adapter here, every time this is called. A mesh with no
    /// triangles is fine and draws only the background.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::BadMesh`] if the mesh cannot be drawn or has
    /// more triangles than fit in one buffer on the device, and
    /// [`RenderError::Gpu`] if the device reports an error. What was set
    /// before stays in either case.
    pub fn set_mesh(&mut self, mesh: &Mesh) -> Result<(), RenderError> {
        let ready = drawable(mesh)?;
        self.set_drawable(&ready)
    }

    /// [`SceneRenderer::set_mesh`] for a mesh that has already been checked.
    pub(crate) fn set_drawable(&mut self, ready: &Drawable) -> Result<(), RenderError> {
        let mut shown = Shown::default();
        // An empty buffer is not allowed, and an empty mesh needs none.
        if let Some(reach) = ready.reach {
            // The whole mesh goes into one buffer, and the device says how
            // large a buffer may be: 256 MiB unless its owner asked for
            // another limit, which is 3,728,270 triangles of 72 bytes. The
            // device would refuse a larger one in words about buffers; this
            // says it in triangles.
            let corners = ready.corners.len();
            if let Some(problem) = too_large::<Corner>(&self.device, corners, 3, "triangles") {
                return Err(RenderError::BadMesh(problem));
            }
            let sent = guarded(&self.device, "sending the solid to the adapter", || {
                send(&self.device, &self.queue, "kerf faces", &ready.corners)
            })?;
            if let Some(corners) = sent {
                self.meshes_sent += 1;
                shown = Shown {
                    draws: vec![Draw {
                        phase: Phase::Faces,
                        way: Way::Faces,
                        corners,
                        record: 0,
                        middle: DVec3::ZERO,
                    }],
                    records: Some(self.plain_record.clone()),
                    // The part lies where its mesh does, so the ball round
                    // what is drawn is the ball round the mesh.
                    around: Some(Ball::round(reach)),
                };
            }
        }
        self.shown = shown;
        // The scene that was set before is gone, and its meshes with it.
        self.store.clear();
        self.ground = None;
        Ok(())
    }

    /// Hands over a scene to draw, in place of whatever was set before.
    ///
    /// A mesh is known by its `Arc` (see [`crate::Item::mesh`]). One that
    /// this renderer already holds is not sent again, however many items
    /// show it and wherever they have moved to, and one that the new scene
    /// no longer shows is let go. The grid's lines are kept likewise, for
    /// as long as the grid covers the same ground. So setting a scene for
    /// every picture of a drag costs a few numbers for each item.
    ///
    /// An empty scene is fine: it draws the background, and the grid if one
    /// is asked for.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::BadMesh`] if a mesh cannot be drawn,
    /// [`RenderError::BadScene`] if an item stands nowhere or the grid
    /// cannot be laid out, and [`RenderError::Gpu`] if the device reports an
    /// error. After the first two, what was set before stays. After an
    /// error from the device nothing is set, and a picture drawn then is all
    /// background.
    pub fn set_scene(&mut self, scene: &Scene) -> Result<(), RenderError> {
        let store = &self.store;
        let held = |key: usize| store.get(&key).map(|stored| stored.reach);
        let laid = self.ground.as_ref().map(|ground| ground.layout);
        let plan = Plan::new(scene, &held, laid)?;
        self.set_plan(plan)
    }

    /// [`SceneRenderer::set_scene`] for a scene that has already been worked
    /// out, against what this renderer holds.
    pub(crate) fn set_plan(&mut self, plan: Plan) -> Result<(), RenderError> {
        let Plan {
            fresh,
            layout,
            ground,
            records,
            draws,
            around,
            used,
        } = plan;

        // Said in triangles and edges before the device says it in bytes.
        for mesh in &fresh {
            let faces = mesh.faces.corners.len();
            let problem = too_large::<Corner>(&self.device, faces, 3, "triangles")
                .or_else(|| too_large::<LineCorner>(&self.device, mesh.edges.len(), 6, "edges"));
            if let Some(problem) = problem {
                return Err(RenderError::BadMesh(format!(
                    "item {}: {problem}",
                    mesh.item
                )));
            }
        }
        let most_records = usize::try_from(
            self.device.limits().max_buffer_size / size_of::<Record>() as wgpu::BufferAddress,
        )
        .unwrap_or(usize::MAX);
        if records.len() > most_records {
            return Err(RenderError::BadScene(format!(
                "it has {} things to draw, and this graphics adapter draws at most \
                 {most_records} at once",
                records.len()
            )));
        }

        let (device, queue) = (&self.device, &self.queue);
        let kept = self.records.clone();
        let sent = guarded(device, "sending the scene to the adapter", || {
            let meshes: Vec<(usize, Stored)> = fresh
                .into_iter()
                .map(|mesh| {
                    let stored = Stored {
                        faces: send(device, queue, "kerf faces", &mesh.faces.corners),
                        edges: send(device, queue, "kerf edges", &mesh.edges),
                        reach: mesh.faces.reach,
                        _mesh: mesh.mesh,
                    };
                    (mesh.key, stored)
                })
                .collect();
            let ground = ground.map(|lines| {
                lines.sets.map(|set| {
                    let lines: Vec<Line> = set.into_iter().map(Line::plain).collect();
                    send(device, queue, "kerf ground lines", &line_corners(&lines))
                })
            });
            let records = (!records.is_empty()).then(|| {
                let (buffer, room) = match kept {
                    Some((buffer, room)) if room >= records.len() => (buffer, room),
                    _ => {
                        // Half as much again, so that a scene that grows by
                        // a part at a time does not get a new buffer each
                        // time.
                        let room = records
                            .len()
                            .saturating_add(records.len() / 2)
                            .max(64)
                            .min(most_records);
                        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                            label: Some("kerf scene records"),
                            size: (room * size_of::<Record>()) as wgpu::BufferAddress,
                            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                            mapped_at_creation: false,
                        });
                        (buffer, room)
                    }
                };
                queue.write_buffer(&buffer, 0, bytemuck::cast_slice(&records));
                (buffer, room)
            });
            (meshes, ground, records)
        });
        let (meshes, ground, records) = match sent {
            Ok(sent) => sent,
            Err(error) => {
                // The records of the scene that was shown may have been
                // written over. Nothing is shown until a scene is set that
                // the device takes.
                self.shown = Shown::default();
                self.records = None;
                return Err(error);
            }
        };

        self.meshes_sent += meshes
            .iter()
            .filter(|(_, stored)| stored.faces.is_some())
            .count() as u64;
        self.store.extend(meshes);
        self.store.retain(|key, _| used.contains(key));
        if let (Some(layout), Some(sets)) = (layout, ground) {
            self.ground = Some(GroundSent { layout, sets });
        }
        if let Some(records) = &records {
            self.records = Some(records.clone());
        }

        let draws = draws
            .into_iter()
            .filter_map(|planned| {
                let ground = self.ground.as_ref();
                // A mesh with no triangles, or with no edges to draw, has
                // nothing on the adapter and is passed over.
                let corners = match planned.source {
                    Source::Faces(key) => self.store.get(&key)?.faces.clone()?,
                    Source::Edges(key) => self.store.get(&key)?.edges.clone()?,
                    Source::Ground(set) => ground?.sets.get(set)?.clone()?,
                };
                Some(Draw {
                    phase: planned.phase,
                    way: planned.way,
                    corners,
                    record: planned.record,
                    middle: planned.middle,
                })
            })
            .collect();
        self.shown = Shown {
            draws,
            records: records.map(|(buffer, _)| buffer),
            around,
        };
        Ok(())
    }

    /// Sets how many pixels wide a line of width one is drawn: 1 unless
    /// this is called.
    ///
    /// Edge lines, outlines and the grid have their widths in pixels. On a
    /// screen with two pixels to the point they would be half as heavy to
    /// the eye, and a mark that is told by its weight would be lost. The app
    /// passes its screen's pixels per point here. The scale is held between
    /// a half and 8, and one that is not a number counts as 1.
    pub fn set_line_scale(&mut self, scale: f64) {
        self.line_scale = if scale.is_finite() {
            scale.clamp(0.5, 8.0)
        } else {
            1.0
        };
    }

    /// How many meshes this renderer has sent to the adapter since it was
    /// made. A test, or the app, reads it before and after setting a scene
    /// to see that a drag sends none.
    #[must_use]
    pub const fn meshes_sent(&self) -> u64 {
        self.meshes_sent
    }

    /// Draws what was set, seen from `camera`, into `target`, replacing
    /// everything in it. With nothing set the picture is all background.
    ///
    /// `target` must be on the device this renderer was made on. It must be
    /// a texture of two dimensions with one layer and one mip level, have
    /// the format [`TARGET_FORMAT`] and one sample per pixel, and be usable
    /// as a render attachment. Its size is the picture's size, and the
    /// camera's view is fitted to its shape. The drawing is submitted before
    /// this returns; the adapter may finish it later.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::BadTarget`] if `target` is not of that kind,
    /// [`RenderError::BadCamera`] if the camera's numbers give no picture,
    /// and [`RenderError::Gpu`] if the device reports an error, as it does
    /// for a texture on another device.
    ///
    /// # Panics
    ///
    /// A texture made by another instance of the graphics library cannot be
    /// told from one of this device's, and the library panics on it.
    ///
    /// A device that is lost, as when a driver restarts, reports nothing
    /// here. The graphics library tells the device's owner through the
    /// device's lost callback and lets later calls pass without doing
    /// anything, so this can return `Ok` with nothing drawn. Whoever owns
    /// the device listens for the loss; this renderer leaves that callback
    /// alone, because a device has only one.
    pub fn draw(&mut self, camera: &Camera, target: &wgpu::Texture) -> Result<(), RenderError> {
        check_target(target)?;
        let size = target.size();
        let sight = camera.sight(size.width, size.height, self.shown.around)?;
        let eye = DVec3::from_array(camera.eye_mm());
        let shading = self.setup.shading;
        let view = ViewUniform {
            clip_from_world: sight.clip_from_world.as_mat4().to_cols_array_2d(),
            toward_light: sight.toward_light.as_vec3().extend(0.0).to_array(),
            shares: [shading.ambient as f32, shading.direct as f32, 0.0, 0.0],
            screen: [
                size.width as f32 / 2.0,
                size.height as f32 / 2.0,
                self.line_scale as f32,
                sight.depth_per_pixel as f32,
            ],
            eye: eye.as_vec3().extend(1.0).to_array(),
        };
        // What the scene's texture is cleared to. A texture of an sRGB
        // format takes linear light; the other takes the bytes as they are.
        let [red, green, blue] = match self.setup.averaging {
            Averaging::InLinearLight => linear_colour(shading.background),
            Averaging::OfShownBytes => shading.background.map(|byte| f64::from(byte) / 255.0),
        };
        let order = self.shown.order(eye);
        let record_bytes = size_of::<Record>() as wgpu::BufferAddress;
        let background = wgpu::Color {
            r: red,
            g: green,
            b: blue,
            a: 1.0,
        };

        let drawn = guarded(&self.device, "drawing the scene", || {
            if self
                .attachments
                .as_ref()
                .is_some_and(|kept| kept.size != size)
            {
                self.attachments = None;
            }
            let attachments = self.attachments.get_or_insert_with(|| {
                Attachments::new(&self.device, self.setup, self.finish.as_ref(), size)
            });
            self.queue
                .write_buffer(&self.pipelines.view_uniform, 0, bytemuck::bytes_of(&view));

            let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());
            // Where the scene pass leaves one colour per pixel.
            let settled = match &attachments.averaged {
                Some((averaged, _)) => averaged,
                None => &target_view,
            };
            let (drawn_into, resolve_target, store) = match &attachments.samples {
                // The samples are averaged and then dropped.
                Some(samples) => (samples, Some(settled), wgpu::StoreOp::Discard),
                None => (settled, None, wgpu::StoreOp::Store),
            };

            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("kerf scene"),
                });
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("kerf scene pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: drawn_into,
                        depth_slice: None,
                        resolve_target,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(background),
                            store,
                        },
                    })],
                    depth_stencil_attachment: attachments.depth.as_ref().map(|view| {
                        wgpu::RenderPassDepthStencilAttachment {
                            view,
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Clear(1.0),
                                store: wgpu::StoreOp::Discard,
                            }),
                            stencil_ops: None,
                        }
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                if let Some(records) = &self.shown.records {
                    let mut way = None;
                    for draw in &order {
                        // Each record's place in the buffer. One that the
                        // buffer does not hold is passed over, and none is:
                        // a draw and its record are made together.
                        let from = wgpu::BufferAddress::from(draw.record) * record_bytes;
                        if from + record_bytes > records.size() {
                            continue;
                        }
                        if way != Some(draw.way) {
                            pass.set_pipeline(self.pipelines.of(draw.way));
                            if way.is_none() {
                                // Every pipeline reads the same view.
                                pass.set_bind_group(0, &self.pipelines.bind_group, &[]);
                            }
                            way = Some(draw.way);
                        }
                        pass.set_vertex_buffer(0, draw.corners.corners.slice(..));
                        pass.set_vertex_buffer(1, records.slice(from..from + record_bytes));
                        pass.draw(0..draw.corners.count, 0..1);
                    }
                }
            }
            if let (Some(finish), Some((_, averaged))) = (&self.finish, &attachments.averaged) {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("kerf finishing pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            // Every pixel is written, so what is cleared to
                            // is never seen.
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&finish.pipeline);
                pass.set_bind_group(0, averaged, &[]);
                pass.draw(0..3, 0..1);
            }
            self.queue.submit([encoder.finish()]);
        });
        if drawn.is_err() {
            // The textures kept for the next draw may be the ones that
            // failed. Start again from nothing next time.
            self.attachments = None;
        }
        drawn
    }

    /// The device this renderer draws on.
    pub(crate) const fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// The queue this renderer submits to.
    pub(crate) const fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// The averaged picture of the last draw, in linear light, before the
    /// finishing pass. `None` before the first draw.
    #[cfg(test)]
    pub(crate) fn averaged_texture(&self) -> Option<&wgpu::Texture> {
        self.attachments
            .as_ref()
            .and_then(|attachments| attachments.averaged.as_ref())
            .map(|(view, _)| view.texture())
    }
}

/// Builds the finishing pass. See `finish.wgsl`.
fn build_finish(device: &wgpu::Device) -> Finish {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("kerf finish shader"),
        source: wgpu::ShaderSource::Wgsl(
            concat!(include_str!("srgb.wgsl"), include_str!("finish.wgsl")).into(),
        ),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("kerf finish layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                // Read one pixel at a time, never smoothed between pixels.
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("kerf finish pipeline layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("kerf finish pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fragment_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: TARGET_FORMAT,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    Finish { pipeline, layout }
}

/// Says what is wrong with a texture before the device has to. Its message
/// would be about attachments and pipelines; this one is about the texture.
fn check_target(target: &wgpu::Texture) -> Result<(), RenderError> {
    let dimensions = match target.dimension() {
        wgpu::TextureDimension::D1 => 1,
        wgpu::TextureDimension::D2 => 2,
        wgpu::TextureDimension::D3 => 3,
    };
    // The shape first: in a texture of three dimensions the layers are its
    // depth.
    let problem = if dimensions != 2 {
        format!("it is {dimensions}-dimensional, and it must be 2-dimensional")
    } else if target.depth_or_array_layers() != 1 {
        format!(
            "it has {} layers, and it must have one",
            target.depth_or_array_layers()
        )
    } else if target.mip_level_count() != 1 {
        format!(
            "it has {} mip levels, and it must have one",
            target.mip_level_count()
        )
    } else if target.format() != TARGET_FORMAT {
        format!(
            "its format is {:?}, and it must be {TARGET_FORMAT:?}",
            target.format()
        )
    } else if target.sample_count() != 1 {
        format!(
            "it has {} samples per pixel, and it must have one: the samples are kept inside the renderer",
            target.sample_count()
        )
    } else if !target
        .usage()
        .contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
    {
        "it was not made as a render attachment".to_owned()
    } else {
        return Ok(());
    };
    Err(RenderError::BadTarget(problem))
}

/// Sends corners to the adapter. `None` for no corners: an empty buffer is
/// not allowed, and nothing needs one.
fn send<T: bytemuck::Pod>(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &'static str,
    corners: &[T],
) -> Option<Sent> {
    let count = u32::try_from(corners.len())
        .ok()
        .filter(|count| *count > 0)?;
    let bytes: &[u8] = bytemuck::cast_slice(corners);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes.len() as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&buffer, 0, bytes);
    Some(Sent {
        corners: buffer,
        count,
    })
}

/// Says what is wrong with `corners` corners of type `T`, `each` of them to
/// one of the named things, if they are more than can be drawn at once. All
/// of them go into one buffer, and the device says how large a buffer may
/// be. It would refuse a larger one in words about buffers; this says it in
/// triangles or edges.
fn too_large<T>(
    device: &wgpu::Device,
    corners: usize,
    each: usize,
    things: &str,
) -> Option<String> {
    let have = corners / each;
    if u32::try_from(corners).is_err() {
        return Some(format!(
            "it has {have} {things}, more than can be drawn at once"
        ));
    }
    let largest = device.limits().max_buffer_size;
    let one = (each * size_of::<T>()) as wgpu::BufferAddress;
    (have as wgpu::BufferAddress * one > largest).then(|| {
        format!(
            "it has {have} {things}, and this graphics adapter draws at most {} at once",
            largest / one
        )
    })
}

/// The order to draw in from where `eye` is, given each draw's step and the
/// middle of what it draws: the steps in their order, and the ghosts among
/// themselves from the farthest to the nearest, so that a nearer ghost is
/// mixed over a farther one. Everything else keeps the order it came in,
/// and so does a ghost's own pair of draws, faces then edges: the sort
/// keeps the order of equals.
fn drawing_order(steps: &[(Phase, DVec3)], eye: DVec3) -> Vec<usize> {
    let mut order: Vec<usize> = (0..steps.len()).collect();
    order.sort_by(|&first, &second| {
        let ((first_phase, first_middle), (second_phase, second_middle)) =
            (steps[first], steps[second]);
        first_phase.cmp(&second_phase).then_with(|| {
            if first_phase == Phase::Ghosts {
                second_middle
                    .distance_squared(eye)
                    .total_cmp(&first_middle.distance_squared(eye))
            } else {
                std::cmp::Ordering::Equal
            }
        })
    });
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ghosts are drawn from the farthest to the nearest, wherever the eye
    /// is, and everything else in the order it came in.
    ///
    /// The draws: a solid's faces, then three ghosts at x = 0, 100 and 200,
    /// each as faces then edges, then a mark. Seen from x = 1000 the ghost
    /// at 0 is the farthest; seen from x = -1000 the one at 200 is.
    #[test]
    fn ghosts_are_drawn_from_the_farthest_to_the_nearest() {
        let at = |x: f64| DVec3::new(x, 0.0, 0.0);
        let steps = [
            (Phase::Faces, at(500.0)),
            (Phase::Ghosts, at(100.0)),
            (Phase::Ghosts, at(100.0)),
            (Phase::Ghosts, at(0.0)),
            (Phase::Ghosts, at(0.0)),
            (Phase::Ghosts, at(200.0)),
            (Phase::Ghosts, at(200.0)),
            (Phase::Marks, at(-900.0)),
        ];
        assert_eq!(drawing_order(&steps, at(1000.0)), [0, 3, 4, 1, 2, 5, 6, 7]);
        assert_eq!(drawing_order(&steps, at(-1000.0)), [0, 5, 6, 1, 2, 3, 4, 7]);
        assert!(drawing_order(&[], at(0.0)).is_empty());
    }

    /// Steps that came out of order are put in order, and within a step the
    /// order they came in is kept.
    #[test]
    fn the_steps_are_drawn_in_their_order() {
        let nowhere = DVec3::ZERO;
        let steps = [
            (Phase::Marks, nowhere),
            (Phase::Faces, nowhere),
            (Phase::Edges, nowhere),
            (Phase::Faces, nowhere),
            (Phase::Ground, nowhere),
            (Phase::Rims, nowhere),
            (Phase::Behind, nowhere),
        ];
        assert_eq!(drawing_order(&steps, nowhere), [1, 3, 4, 2, 6, 5, 0]);
    }
}
