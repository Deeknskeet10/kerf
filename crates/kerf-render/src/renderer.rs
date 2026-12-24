// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Drawing a scene into a texture, on a device that someone else owns.

use std::num::NonZeroU64;

use crate::error::one_line;
use crate::scene::{Corner, corners};
use crate::{RenderError, Scene};

/// The format of a texture that [`SceneRenderer::draw`] draws into.
///
/// Eight bits each of red, green, blue and alpha, holding colour as it is
/// shown and saved (sRGB-encoded), and not converted by the adapter. This is
/// the one format egui accepts for a texture it is handed, and the one a PNG
/// file holds.
pub const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// 32-bit float depth. Every adapter can draw into it with four samples.
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// What a pixel shows where there is no solid: red, green, blue, alpha.
pub(crate) const BACKGROUND: [u8; 4] = [32, 36, 40, 255];

/// How the scene pass is built.
///
/// Everything Kerf shows is drawn with [`PassSetup::PLAN`]. The other
/// settings exist only for this crate's tests, which draw once without a
/// depth buffer and once with a single sample, to prove that they would
/// notice either one missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PassSetup {
    /// Samples per pixel. More than one smooths the edges.
    pub(crate) samples: u32,
    /// Whether nearer surfaces hide farther ones whatever order they are
    /// drawn in.
    pub(crate) depth: bool,
}

impl PassSetup {
    /// Four samples per pixel and a depth buffer, as the milestone 0 plan
    /// fixes them.
    pub(crate) const PLAN: Self = Self {
        samples: 4,
        depth: true,
    };
}

/// Runs `work` and turns any error the device raises meanwhile into a
/// [`RenderError`].
///
/// Without this, the graphics library's answer to an error is to panic. An
/// error scope catches one kind of error, so there are three, and they have
/// to be closed innermost first.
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

/// The textures a pass needs besides the one it is asked to fill. They are
/// kept from one draw to the next for as long as the size stays the same.
struct Attachments {
    size: wgpu::Extent3d,
    /// Where the samples are drawn before they are averaged into the target.
    /// `None` with one sample, when the pass draws straight into the target.
    multisampled: Option<wgpu::TextureView>,
    depth: Option<wgpu::TextureView>,
}

impl Attachments {
    fn new(device: &wgpu::Device, setup: PassSetup, size: wgpu::Extent3d) -> Self {
        let texture = |label, format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size,
                    mip_level_count: 1,
                    sample_count: setup.samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        Self {
            size,
            multisampled: (setup.samples > 1).then(|| texture("kerf scene samples", TARGET_FORMAT)),
            depth: setup
                .depth
                .then(|| texture("kerf scene depth", DEPTH_FORMAT)),
        }
    }
}

/// Draws a [`Scene`] into a texture.
///
/// This is the one place Kerf's solids are drawn. The app keeps one of these
/// on the device it shares with egui and shows the texture in a panel;
/// [`crate::render_offscreen`] makes one on a device of its own. Both get the
/// same picture, because both run this code.
///
/// The picture is drawn with a depth buffer and four samples per pixel, and
/// the samples are averaged into the texture that is handed over.
pub struct SceneRenderer {
    setup: PassSetup,
    pipeline: wgpu::RenderPipeline,
    /// Holds [`Scene::clip_from_world`] for the shader.
    view_uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    attachments: Option<Attachments>,
}

impl SceneRenderer {
    /// Prepares to draw on `device`.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::Gpu`] if the device refuses the shader or the
    /// pipeline.
    pub fn new(device: &wgpu::Device) -> Result<Self, RenderError> {
        Self::with_setup(device, PassSetup::PLAN)
    }

    pub(crate) fn with_setup(device: &wgpu::Device, setup: PassSetup) -> Result<Self, RenderError> {
        guarded(device, "preparing to draw", || Self::build(device, setup))
    }

    fn build(device: &wgpu::Device, setup: PassSetup) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kerf scene shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("scene.wgsl").into()),
        });

        let view_size = size_of::<[[f32; 4]; 4]>() as wgpu::BufferAddress;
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
                visibility: wgpu::ShaderStages::VERTEX,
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
                entry_point: Some("fragment_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: TARGET_FORMAT,
                    // Solids are opaque: a pixel is replaced, not mixed.
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        Self {
            setup,
            pipeline,
            view_uniform,
            bind_group,
            attachments: None,
        }
    }

    /// Draws `scene` into `target`, replacing everything in it.
    ///
    /// `target` must have the format [`TARGET_FORMAT`], one sample per pixel,
    /// and be usable as a render attachment. Its size is the picture's size.
    /// `device` and `queue` must be the ones this renderer was made on. The
    /// drawing is submitted before this returns; the adapter may finish it
    /// later.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::BadTarget`] if `target` is not as described,
    /// [`RenderError::BadMesh`] if the scene's mesh cannot be drawn, and
    /// [`RenderError::Gpu`] if the device reports an error.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene<'_>,
        target: &wgpu::Texture,
    ) -> Result<(), RenderError> {
        check_target(target)?;
        let corners = corners(scene.mesh)?;
        let corner_count = u32::try_from(corners.len()).map_err(|_| {
            RenderError::BadMesh(format!(
                "it has {} triangles, more than can be drawn at once",
                scene.mesh.triangles.len()
            ))
        })?;

        let drawn = guarded(device, "drawing the scene", || {
            let size = target.size();
            if self
                .attachments
                .as_ref()
                .is_some_and(|kept| kept.size != size)
            {
                self.attachments = None;
            }
            let setup = self.setup;
            let attachments = self
                .attachments
                .get_or_insert_with(|| Attachments::new(device, setup, size));

            queue.write_buffer(
                &self.view_uniform,
                0,
                bytemuck::bytes_of(&scene.clip_from_world),
            );
            // An empty buffer is not allowed, and an empty mesh needs none.
            let corner_buffer = (corner_count > 0).then(|| {
                let bytes: &[u8] = bytemuck::cast_slice(&corners);
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("kerf scene corners"),
                    size: bytes.len() as wgpu::BufferAddress,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                queue.write_buffer(&buffer, 0, bytes);
                buffer
            });

            let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());
            let (view, resolve_target, store) = match &attachments.multisampled {
                // The samples are averaged into the target and then dropped.
                Some(samples) => (samples, Some(&target_view), wgpu::StoreOp::Discard),
                None => (&target_view, None, wgpu::StoreOp::Store),
            };
            let [red, green, blue, alpha] = BACKGROUND.map(|byte| f64::from(byte) / 255.0);

            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("kerf scene"),
            });
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("kerf scene pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: red,
                                g: green,
                                b: blue,
                                a: alpha,
                            }),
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
                if let Some(corner_buffer) = &corner_buffer {
                    pass.set_pipeline(&self.pipeline);
                    pass.set_bind_group(0, &self.bind_group, &[]);
                    pass.set_vertex_buffer(0, corner_buffer.slice(..));
                    pass.draw(0..corner_count, 0..1);
                }
            }
            queue.submit([encoder.finish()]);
        });
        if drawn.is_err() {
            // The textures kept for the next draw may be the ones that
            // failed. Start again from nothing next time.
            self.attachments = None;
        }
        drawn
    }
}

/// Says what is wrong with a texture before the device has to. Its message
/// would be about attachments and pipelines; this one is about the texture.
fn check_target(target: &wgpu::Texture) -> Result<(), RenderError> {
    let problem = if target.format() != TARGET_FORMAT {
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
