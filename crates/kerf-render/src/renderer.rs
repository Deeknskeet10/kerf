// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Drawing a solid into a texture, on a device that someone else owns.

use std::num::NonZeroU64;

use kerf_geom::Mesh;

use crate::drawable::{Ball, Corner, Drawable, drawable};
use crate::error::one_line;
use crate::light::{Shading, linear_colour};
use crate::{Camera, RenderError};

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

/// What the scene shader is told for one picture. The layout is that of
/// `View` in `solids.wgsl`: a matrix and three vectors of four, with no gaps.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct ViewUniform {
    clip_from_world: [[f32; 4]; 4],
    toward_light: [f32; 4],
    part_colour: [f32; 4],
    shares: [f32; 4],
}

/// A mesh that is on the adapter, ready to be drawn from any camera.
struct Uploaded {
    corners: wgpu::Buffer,
    count: u32,
    around: Ball,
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

/// Draws a solid into a texture.
///
/// This is the one place Kerf's solids are drawn. The app keeps one of these
/// on the device it shares with egui and shows the texture in a panel;
/// [`crate::render_offscreen`] makes one on a device of its own. Both get the
/// same picture, because both run this code.
///
/// The mesh is handed over once with [`SceneRenderer::set_mesh`] and stays
/// on the adapter. [`SceneRenderer::draw`] then draws it from any camera, as
/// often as the view is turned, without sending it again.
///
/// The picture is drawn with a depth buffer and four samples per pixel. The
/// adapter averages the samples, as linear light on every driver Kerf's
/// tests have run on, and the texture that is handed over receives the
/// result as a screen holds it.
pub struct SceneRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    setup: PassSetup,
    pipeline: wgpu::RenderPipeline,
    /// Holds a [`ViewUniform`] for the scene shader.
    view_uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    /// `None` when bytes are averaged, which needs no finishing pass.
    finish: Option<Finish>,
    /// `None` until a mesh is set, and for a mesh with no triangles.
    mesh: Option<Uploaded>,
    attachments: Option<Attachments>,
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
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kerf scene shader"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(include_str!("srgb.wgsl"), include_str!("solids.wgsl")).into(),
            ),
        });

        let view_size = size_of::<ViewUniform>() as wgpu::BufferAddress;
        let view_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kerf scene view"),
            size: view_size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kerf scene view layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(view_size),
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kerf scene view"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: view_uniform.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kerf scene pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kerf scene pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Corner>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    // Corner::position, then Corner::normal.
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                // A mesh's triangles are counter-clockwise seen from outside
                // the solid. A triangle seen from inside is skipped: a closed
                // solid always has a nearer face in front of it, and where the
                // two meet along the solid's outline their depths are equal,
                // so drawing both would let rounding pick the wrong one.
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: setup.depth.then(|| wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                // Depth is cleared to 1, the farthest, and the nearest wins.
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: setup.samples,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(match setup.averaging {
                    Averaging::InLinearLight => "fragment_main",
                    Averaging::OfShownBytes => "fragment_shown",
                }),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: setup.scene_format(),
                    // Solids are opaque: a pixel is replaced, not mixed.
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        Self {
            device: device.clone(),
            queue: queue.clone(),
            setup,
            pipeline,
            view_uniform,
            bind_group,
            finish: (setup.averaging == Averaging::InLinearLight).then(|| build_finish(device)),
            mesh: None,
            attachments: None,
        }
    }

    /// Hands over the solid to draw, in place of any that was set before.
    ///
    /// The mesh is in millimetres, each triangle counter-clockwise seen from
    /// outside; faces seen from inside the solid are not drawn. It is sent
    /// to the adapter here, once. A mesh with no triangles is fine and draws
    /// only the background.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::BadMesh`] if the mesh cannot be drawn or has
    /// more triangles than fit in one buffer on the device, and
    /// [`RenderError::Gpu`] if the device reports an error. The mesh that
    /// was set before stays in either case.
    pub fn set_mesh(&mut self, mesh: &Mesh) -> Result<(), RenderError> {
        let ready = drawable(mesh)?;
        self.set_drawable(&ready, mesh.triangles.len())
    }

    /// [`SceneRenderer::set_mesh`] for a mesh that has already been checked.
    pub(crate) fn set_drawable(
        &mut self,
        ready: &Drawable,
        triangles: usize,
    ) -> Result<(), RenderError> {
        let Some(around) = ready.reach.map(Ball::round) else {
            // An empty buffer is not allowed, and an empty mesh needs none.
            self.mesh = None;
            return Ok(());
        };
        let count = u32::try_from(ready.corners.len()).map_err(|_| {
            RenderError::BadMesh(format!(
                "it has {triangles} triangles, more than can be drawn at once"
            ))
        })?;
        let bytes: &[u8] = bytemuck::cast_slice(&ready.corners);
        // The whole mesh goes into one buffer, and the device says how large
        // a buffer may be: 256 MiB unless its owner asked for another limit,
        // which is 3,728,270 triangles of 72 bytes. The device would refuse
        // a larger one in words about buffers; this says it in triangles.
        let largest = self.device.limits().max_buffer_size;
        if bytes.len() as wgpu::BufferAddress > largest {
            let fit = largest / (3 * size_of::<Corner>() as wgpu::BufferAddress);
            return Err(RenderError::BadMesh(format!(
                "it has {triangles} triangles, and this graphics adapter draws at most {fit} \
                 at once"
            )));
        }
        let corners = guarded(&self.device, "sending the solid to the adapter", || {
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("kerf scene corners"),
                size: bytes.len() as wgpu::BufferAddress,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.queue.write_buffer(&buffer, 0, bytes);
            buffer
        })?;
        self.mesh = Some(Uploaded {
            corners,
            count,
            around,
        });
        Ok(())
    }

    /// Draws the mesh that was set, seen from `camera`, into `target`,
    /// replacing everything in it.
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
        let sight = camera.sight(
            size.width,
            size.height,
            self.mesh.as_ref().map(|mesh| mesh.around),
        )?;
        let shading = self.setup.shading;
        let [red, green, blue] = linear_colour(shading.part).map(|value| value as f32);
        let view = ViewUniform {
            clip_from_world: sight.clip_from_world.as_mat4().to_cols_array_2d(),
            toward_light: sight.toward_light.as_vec3().extend(0.0).to_array(),
            part_colour: [red, green, blue, 1.0],
            shares: [shading.ambient as f32, shading.direct as f32, 0.0, 0.0],
        };
        // What the scene's texture is cleared to. A texture of an sRGB
        // format takes linear light; the other takes the bytes as they are.
        let [red, green, blue] = match self.setup.averaging {
            Averaging::InLinearLight => linear_colour(shading.background),
            Averaging::OfShownBytes => shading.background.map(|byte| f64::from(byte) / 255.0),
        };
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
                .write_buffer(&self.view_uniform, 0, bytemuck::bytes_of(&view));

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
                if let Some(mesh) = &self.mesh {
                    pass.set_pipeline(&self.pipeline);
                    pass.set_bind_group(0, &self.bind_group, &[]);
                    pass.set_vertex_buffer(0, mesh.corners.slice(..));
                    pass.draw(0..mesh.count, 0..1);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The shader reads the uniform as a matrix of sixteen numbers and three
    /// vectors of four: 28 numbers of four bytes, 112 bytes, with nothing
    /// between them.
    #[test]
    fn the_view_uniform_is_laid_out_as_the_shader_reads_it() {
        assert_eq!(size_of::<ViewUniform>(), 112);
        assert_eq!(std::mem::offset_of!(ViewUniform, toward_light), 64);
        assert_eq!(std::mem::offset_of!(ViewUniform, part_colour), 80);
        assert_eq!(std::mem::offset_of!(ViewUniform, shares), 96);
    }
}
