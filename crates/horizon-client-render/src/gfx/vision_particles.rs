//! The particles that mix with the picture in one of Vision's own ways (`particles::looks`): the
//! entity shader's quads, with a pipeline for each [`Blend`]. They draw right after the game's.

use super::vision_shapes::Blend;
use crate::mesher::Vertex;
use std::{cell::OnceCell, ops::Range};

pub(super) struct VisionParticles {
    shader: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    bias: wgpu::DepthBiasState,
    /// The frame's format, and whether it holds linear light.
    target: (wgpu::TextureFormat, bool),
    pipelines: [OnceCell<wgpu::RenderPipeline>; 8],
    corners: wgpu::Buffer,
    drawn: Vec<(Blend, Range<u32>)>,
}

impl VisionParticles {
    pub fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        bias: wgpu::DepthBiasState,
        target: (wgpu::TextureFormat, bool),
    ) -> Self {
        Self {
            shader: shader.clone(),
            layout: layout.clone(),
            bias,
            target,
            pipelines: [const { OnceCell::new() }; 8],
            corners: corner_buffer(device, 0),
            drawn: Vec::new(),
        }
    }

    /// Uploads the frame's quads, four corners each.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        upload: super::world_primitives::Upload<'_>,
        runs: &[(Blend, Vec<Vertex>)],
    ) {
        self.drawn.clear();
        let mut corners: Vec<Vertex> = Vec::new();
        for (blend, quads) in runs {
            let from = corners.len() as u32;
            for quad in quads.as_chunks::<4>().0 {
                corners.extend([0, 1, 2, 0, 2, 3].map(|i| quad[i]));
            }
            let to = corners.len() as u32;
            if to > from {
                self.drawn.push((*blend, from..to));
            }
        }
        if corners.is_empty() {
            return;
        }
        let bytes: &[u8] = bytemuck::cast_slice(&corners);
        if self.corners.size() < bytes.len() as u64 {
            self.corners = corner_buffer(device, (bytes.len() as u64).next_power_of_two());
        }
        upload(&self.corners, 0, bytes);
        for (blend, _) in &self.drawn {
            self.pipelines[*blend as usize].get_or_init(|| self.pipeline(device, *blend));
        }
    }

    pub fn draws(&self) -> bool {
        !self.drawn.is_empty()
    }

    /// Draws what [`Self::prepare`] uploaded with the entities' bind group. Leaves the pass with
    /// its own pipeline and vertex buffer.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, group: &wgpu::BindGroup) {
        pass.set_bind_group(0, group, &[]);
        pass.set_vertex_buffer(0, self.corners.slice(..));
        for (blend, corners) in &self.drawn {
            if let Some(pipeline) = self.pipelines[*blend as usize].get() {
                pass.set_pipeline(pipeline);
                pass.draw(corners.clone(), 0..1);
            }
        }
    }

    fn pipeline(&self, device: &wgpu::Device, blend: Blend) -> wgpu::RenderPipeline {
        let mut constants = super::linear_blend::frame_constants(self.target.0, self.target.1)
            .into_iter()
            .collect::<Vec<_>>();
        if let Some(neutral) = blend.neutral() {
            constants.push(("NEUTRAL", f64::from(neutral) / 255.0));
        }
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Vision particles"),
            layout: Some(&self.layout),
            vertex: wgpu::VertexState {
                module: &self.shader,
                entry_point: Some("vs_entity"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &super::ENTITY_ATTRIBUTES,
                })],
            },
            primitive: wgpu::PrimitiveState::default(),
            // Reversed depth: nearer is greater.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: self.bias,
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.shader,
                entry_point: Some("fs_vision_particle"),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &constants,
                    ..Default::default()
                },
                targets: &[Some(wgpu::ColorTargetState {
                    format: self.target.0,
                    blend: Some(blend.state()),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

fn corner_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Vision particles"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
