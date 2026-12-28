// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The ways the scene pass draws, and what its shaders are handed.

use std::num::NonZeroU64;

use kerf_geom::RigidMm;

use super::{Averaging, DEPTH_FORMAT, PassSetup};
use crate::drawable::Corner;
use crate::light::linear_colour;
use crate::lines::LineCorner;
use crate::style::Stroke;

/// What the scene shaders are told for one picture. The layout is that of
/// `View` in `view.wgsl`: a matrix and four vectors of four, with no gaps.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct ViewUniform {
    pub(super) clip_from_world: [[f32; 4]; 4],
    pub(super) toward_light: [f32; 4],
    pub(super) shares: [f32; 4],
    pub(super) screen: [f32; 4],
    pub(super) eye: [f32; 4],
}

/// Where one drawn thing stands and how it is coloured. The layout is that
/// of `Placed` in `view.wgsl`: five vectors of four, with no gaps.
///
/// One of these goes with every draw. An item's faces, its edges and each
/// line of its mark are separate draws of the same corners, each with a
/// record of its own.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Record {
    /// The rows of the move into the world: three numbers that turn, then
    /// one that shifts, in millimetres.
    rows: [[f32; 4]; 3],
    /// The colour in linear light, and how much of what is behind it the
    /// thing covers.
    colour: [f32; 4],
    /// For lines: the width in pixels, how many pixels nearer the eye than
    /// it lies the line is drawn, and 1 if an edge whose faces both turn
    /// away from the eye is left out. For stripes across faces: the width
    /// and the nudge likewise, and in the fourth place how many pixels it
    /// is from one stripe to the next along a row of the picture.
    line: [f32; 4],
}

/// The rows of a move as the adapter gets them. `None` if any of its
/// numbers is not one, or is too large for the 32 bits it is sent in.
pub(crate) fn rows_of(placement: &RigidMm) -> Option<[[f32; 4]; 3]> {
    let mut rows = [[0.0; 4]; 3];
    for (row, (turn, shift)) in rows
        .iter_mut()
        .zip(placement.rotation.iter().zip(placement.translation))
    {
        *row = [turn[0] as f32, turn[1] as f32, turn[2] as f32, shift as f32];
        if !row.iter().all(|value| value.is_finite()) {
            return None;
        }
    }
    Some(rows)
}

/// The rows of the move that leaves everything where it is.
pub(crate) const STAYS: [[f32; 4]; 3] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
];

impl Record {
    /// For faces of one colour, given in linear light, that cover `cover`
    /// of what is behind them.
    pub(crate) fn faces(rows: [[f32; 4]; 3], colour: [f64; 3], cover: f64) -> Self {
        let [red, green, blue] = colour.map(|value| value as f32);
        Self {
            rows,
            colour: [red, green, blue, cover as f32],
            line: [0.0; 4],
        }
    }

    /// For lines drawn with one stroke.
    pub(crate) fn lines(rows: [[f32; 4]; 3], stroke: &Stroke) -> Self {
        let [red, green, blue] = linear_colour(stroke.colour).map(|value| value as f32);
        Self {
            rows,
            colour: [red, green, blue, stroke.cover as f32],
            line: [stroke.width_px as f32, stroke.nearer_px as f32, 0.0, 0.0],
        }
    }

    /// The same lines, less every edge whose two faces both turn away from
    /// the eye: the far edges of a solid, which its own near faces hide.
    pub(crate) const fn facing_the_eye(mut self) -> Self {
        self.line[2] = 1.0;
        self
    }

    /// For slanting stripes across faces, each drawn with one stroke as a
    /// line is, and `every_px` pixels from one to the next along a row of
    /// the picture.
    pub(crate) fn stripes(rows: [[f32; 4]; 3], stroke: &Stroke, every_px: f64) -> Self {
        let mut record = Self::lines(rows, stroke);
        record.line[3] = every_px as f32;
        record
    }
}

/// A way of drawing: which corners, and how they meet what is already in
/// the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    /// Faces that hide what is behind them.
    Faces,
    /// Faces that are mixed with what is behind them. They still hide what
    /// is drawn after them and lies behind, so a ghost's far edges do not
    /// show through its near faces.
    GhostFaces,
    /// Faces that are mixed with what is behind them and hide nothing: what
    /// is drawn after them shows through them whether it lies in front or
    /// behind. The X-ray look ([`crate::Look::XRay`]) draws its faces so.
    ClearFaces,
    /// Slanting stripes over faces that are already drawn, from the faces'
    /// own corners. They are hidden by what is in front of them and hide
    /// nothing. See `stripes.wgsl`.
    Stripes,
    /// Lines that are hidden by what is in front of them and hide what is
    /// drawn after them and lies behind.
    Edges,
    /// Lines that are hidden by what is in front of them and hide nothing.
    Lines,
    /// Lines that nothing hides.
    LinesOver,
}

/// Mixes what is drawn with what is behind it by how much it covers, and
/// leaves the stored cover alone: every pixel of the picture stays opaque.
const MIXED: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::SrcAlpha,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
};

/// The scene pass's pipelines, and the view they all read.
pub(super) struct Pipelines {
    faces: wgpu::RenderPipeline,
    ghost_faces: wgpu::RenderPipeline,
    clear_faces: wgpu::RenderPipeline,
    stripes: wgpu::RenderPipeline,
    edges: wgpu::RenderPipeline,
    lines: wgpu::RenderPipeline,
    lines_over: wgpu::RenderPipeline,
    /// Holds a [`ViewUniform`].
    pub(super) view_uniform: wgpu::Buffer,
    pub(super) bind_group: wgpu::BindGroup,
}

impl Pipelines {
    pub(super) fn new(device: &wgpu::Device, setup: PassSetup) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kerf scene shader"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(
                    include_str!("../srgb.wgsl"),
                    include_str!("../view.wgsl"),
                    include_str!("../solids.wgsl"),
                    include_str!("../lines.wgsl"),
                )
                .into(),
            ),
        });
        // The trouble mark's stripes have a module to themselves. The one
        // above is the text it was before there was such a mark, so what it
        // draws, the plain picture of one part among it, is what it drew.
        let stripes_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kerf stripes shader"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(
                    include_str!("../srgb.wgsl"),
                    include_str!("../view.wgsl"),
                    include_str!("../stripes.wgsl"),
                )
                .into(),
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
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kerf scene pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let build = |way| {
            let shader = if way == Way::Stripes {
                &stripes_shader
            } else {
                &shader
            };
            pipeline(device, &layout, shader, setup, way)
        };
        Self {
            faces: build(Way::Faces),
            ghost_faces: build(Way::GhostFaces),
            clear_faces: build(Way::ClearFaces),
            stripes: build(Way::Stripes),
            edges: build(Way::Edges),
            lines: build(Way::Lines),
            lines_over: build(Way::LinesOver),
            view_uniform,
            bind_group,
        }
    }

    pub(super) const fn of(&self, way: Way) -> &wgpu::RenderPipeline {
        match way {
            Way::Faces => &self.faces,
            Way::GhostFaces => &self.ghost_faces,
            Way::ClearFaces => &self.clear_faces,
            Way::Stripes => &self.stripes,
            Way::Edges => &self.edges,
            Way::Lines => &self.lines,
            Way::LinesOver => &self.lines_over,
        }
    }
}

/// Builds the pipeline for one way of drawing.
fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    setup: PassSetup,
    way: Way,
) -> wgpu::RenderPipeline {
    let of_faces = matches!(
        way,
        Way::Faces | Way::GhostFaces | Way::ClearFaces | Way::Stripes
    );
    // Corner::position, then Corner::normal.
    let face_corner = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
    // LineCorner::at, LineCorner::toward and LineCorner::side, then the two
    // of LineCorner::faces. Locations 3 to 7 are the record.
    let line_corner = wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32x3, 2 => Float32, 8 => Float32x3, 9 => Float32x3
    ];
    // The five vectors of a Record.
    let record = wgpu::vertex_attr_array![
        3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4
    ];
    let corners = if of_faces {
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Corner>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &face_corner,
        }
    } else {
        wgpu::VertexBufferLayout {
            array_stride: size_of::<LineCorner>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &line_corner,
        }
    };
    // One record for the whole draw: it is stepped once per instance, and
    // every draw is one instance.
    let records = wgpu::VertexBufferLayout {
        array_stride: size_of::<Record>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &record,
    };

    // Depth is cleared to 1, the farthest, and the nearest wins. A line
    // that lies on a face is at the face's own depth or a little nearer, so
    // for a line an equal depth passes too. So it does for stripes, which
    // lie on the faces they are drawn from.
    let (depth_write, depth_compare) = match way {
        Way::Faces | Way::GhostFaces => (true, wgpu::CompareFunction::Less),
        Way::ClearFaces => (false, wgpu::CompareFunction::Less),
        Way::Edges => (true, wgpu::CompareFunction::LessEqual),
        Way::Stripes | Way::Lines => (false, wgpu::CompareFunction::LessEqual),
        Way::LinesOver => (false, wgpu::CompareFunction::Always),
    };
    let (vertex, lit, shown) = match way {
        Way::Faces | Way::GhostFaces | Way::ClearFaces => {
            ("solid_vertex", "solid_fragment", "solid_fragment_shown")
        }
        Way::Stripes => ("stripe_vertex", "stripe_fragment", "stripe_fragment_shown"),
        Way::Edges | Way::Lines | Way::LinesOver => {
            ("line_vertex", "line_fragment", "line_fragment_shown")
        }
    };

    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(match way {
            Way::Faces => "kerf faces pipeline",
            Way::GhostFaces => "kerf ghost faces pipeline",
            Way::ClearFaces => "kerf clear faces pipeline",
            Way::Stripes => "kerf stripes pipeline",
            Way::Edges => "kerf edges pipeline",
            Way::Lines => "kerf lines pipeline",
            Way::LinesOver => "kerf lines over everything pipeline",
        }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vertex),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(corners), Some(records)],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            // A mesh's triangles are counter-clockwise seen from outside
            // the solid. A triangle seen from inside is skipped: a closed
            // solid always has a nearer face in front of it, and where the
            // two meet along the solid's outline their depths are equal,
            // so drawing both would let rounding pick the wrong one. A
            // line's rectangle faces the eye either way round.
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: of_faces.then_some(wgpu::Face::Back),
            unclipped_depth: false,
            polygon_mode: wgpu::PolygonMode::Fill,
            conservative: false,
        },
        depth_stencil: setup.depth.then(|| wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(depth_write),
            depth_compare: Some(depth_compare),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: setup.samples,
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(match setup.averaging {
                Averaging::InLinearLight => lit,
                Averaging::OfShownBytes => shown,
            }),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: setup.scene_format(),
                // Solid faces are opaque: a pixel is replaced, not mixed.
                blend: (way != Way::Faces).then_some(MIXED),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shader reads the view as a matrix of sixteen numbers and four
    /// vectors of four: 32 numbers of four bytes, 128 bytes, with nothing
    /// between them.
    #[test]
    fn the_view_uniform_is_laid_out_as_the_shader_reads_it() {
        assert_eq!(size_of::<ViewUniform>(), 128);
        assert_eq!(std::mem::offset_of!(ViewUniform, toward_light), 64);
        assert_eq!(std::mem::offset_of!(ViewUniform, shares), 80);
        assert_eq!(std::mem::offset_of!(ViewUniform, screen), 96);
        assert_eq!(std::mem::offset_of!(ViewUniform, eye), 112);
    }

    /// The shader reads a record as five vectors of four: 20 numbers of
    /// four bytes, 80 bytes, with nothing between them.
    #[test]
    fn a_record_is_laid_out_as_the_shader_reads_it() {
        assert_eq!(size_of::<Record>(), 80);
        assert_eq!(std::mem::offset_of!(Record, colour), 48);
        assert_eq!(std::mem::offset_of!(Record, line), 64);
    }

    /// A move becomes three rows of turn and shift. A quarter turn about Z
    /// that then shifts by (10, 20, 30) takes (1, 0, 0) to (10, 21, 30):
    /// its rows are (0, -1, 0 | 10), (1, 0, 0 | 20) and (0, 0, 1 | 30).
    #[test]
    fn a_move_becomes_three_rows() {
        let quarter_turn = RigidMm {
            rotation: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            translation: [10.0, 20.0, 30.0],
        };
        assert_eq!(
            rows_of(&quarter_turn),
            Some([
                [0.0, -1.0, 0.0, 10.0],
                [1.0, 0.0, 0.0, 20.0],
                [0.0, 0.0, 1.0, 30.0]
            ])
        );
        assert_eq!(rows_of(&RigidMm::IDENTITY), Some(STAYS));

        // A number that is not one, or that 32 bits cannot hold, is no move.
        for bad in [f64::NAN, f64::INFINITY, 1e300] {
            let mut shifted = RigidMm::IDENTITY;
            shifted.translation[1] = bad;
            assert_eq!(rows_of(&shifted), None, "{bad}");
            let mut turned = RigidMm::IDENTITY;
            turned.rotation[2][0] = bad;
            assert_eq!(rows_of(&turned), None, "{bad}");
        }
    }

    /// A record carries a stroke's width and its nudge towards the eye,
    /// and its colour in linear light: byte 255 is 1.
    #[test]
    fn a_record_carries_a_strokes_numbers() {
        let stroke = Stroke {
            colour: [255, 0, 255],
            cover: 0.5,
            width_px: 2.5,
            nearer_px: -2.0,
        };
        let record = Record::lines(STAYS, &stroke);
        assert_eq!(record.colour, [1.0, 0.0, 1.0, 0.5]);
        assert_eq!(record.line, [2.5, -2.0, 0.0, 0.0]);
        assert_eq!(record.rows, STAYS);
        assert_eq!(record.facing_the_eye().line, [2.5, -2.0, 1.0, 0.0]);

        let record = Record::faces(STAYS, [0.25, 0.5, 0.75], 1.0);
        assert_eq!(record.colour, [0.25, 0.5, 0.75, 1.0]);
    }

    /// A record for stripes is a line's record with the spacing in the
    /// fourth place, which a line leaves at zero.
    #[test]
    fn a_record_for_stripes_carries_their_spacing() {
        let stroke = Stroke {
            colour: [255, 255, 0],
            cover: 0.75,
            width_px: 3.0,
            nearer_px: 1.0,
        };
        let record = Record::stripes(STAYS, &stroke, 20.0);
        assert_eq!(record.colour, [1.0, 1.0, 0.0, 0.75]);
        assert_eq!(record.line, [3.0, 1.0, 0.0, 20.0]);
        assert_eq!(record.rows, STAYS);
        assert_eq!(Record::lines(STAYS, &stroke).line[3], 0.0);
    }
}
