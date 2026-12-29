//! Vision's own flat-coloured shapes in the world: triangles relative to the camera, each run
//! with one of the ways to mix with the picture behind it. Hitboxes and block overlays draw with
//! them, in the world pass after the entities and before translucent terrain.

use glam::Mat4;
use std::{cell::OnceCell, ops::Range};

/// How a run mixes with what is behind it (the choices of PolyHitbox, Polyfrost, GPL-3.0).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Blend {
    #[default]
    Normal,
    Additive,
    Multiply,
    Screen,
    Invert,
    Subtract,
    Darken,
    Lighten,
}

impl Blend {
    pub const ALL: [Self; 8] = [
        Self::Normal,
        Self::Additive,
        Self::Multiply,
        Self::Screen,
        Self::Invert,
        Self::Subtract,
        Self::Darken,
        Self::Lighten,
    ];

    /// The grey that leaves the picture as it is, for the modes that ignore opacity.
    pub(super) fn neutral(self) -> Option<u32> {
        match self {
            Self::Multiply | Self::Darken => Some(255),
            Self::Screen | Self::Invert | Self::Lighten => Some(0),
            Self::Normal | Self::Additive | Self::Subtract => None,
        }
    }

    /// `argb` with its opacity worked into its colour, where the mode needs it so.
    pub fn faded(self, argb: u32) -> u32 {
        let Some(neutral) = self.neutral() else {
            return argb;
        };
        let opacity = argb >> 24;
        let channel = |shift: u32| {
            let c = argb >> shift & 0xFF;
            ((c * opacity + neutral * (255 - opacity) + 127) / 255) << shift
        };
        opacity << 24 | channel(16) | channel(8) | channel(0)
    }

    pub(super) fn state(self) -> wgpu::BlendState {
        use wgpu::{BlendComponent, BlendFactor as F, BlendOperation as Op};
        let part = |src_factor, dst_factor, operation| BlendComponent {
            src_factor,
            dst_factor,
            operation,
        };
        let over = part(F::One, F::OneMinusSrcAlpha, Op::Add);
        let kept = part(F::Zero, F::One, Op::Add);
        let (color, alpha) = match self {
            Self::Normal => (part(F::SrcAlpha, F::OneMinusSrcAlpha, Op::Add), over),
            Self::Additive => (part(F::SrcAlpha, F::One, Op::Add), over),
            Self::Multiply => (part(F::Zero, F::Src, Op::Add), kept),
            Self::Screen => (part(F::One, F::OneMinusSrc, Op::Add), over),
            Self::Invert => (part(F::OneMinusDst, F::OneMinusSrc, Op::Add), kept),
            Self::Subtract => (part(F::SrcAlpha, F::One, Op::ReverseSubtract), kept),
            Self::Darken => (part(F::One, F::One, Op::Min), kept),
            Self::Lighten => (part(F::One, F::One, Op::Max), kept),
        };
        wgpu::BlendState { color, alpha }
    }
}

/// What a run of triangles needs from its pipeline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Paint {
    pub blend: Blend,
    /// Solid: hides what is drawn behind it later (water, clouds).
    pub solid: bool,
    /// Seen through walls.
    pub through: bool,
}

impl Paint {
    /// The paint `argb` needs with this blend mode.
    pub fn of(blend: Blend, argb: u32, through: bool) -> Self {
        Self {
            blend,
            solid: blend == Blend::Normal && argb >> 24 == 0xFF && !through,
            through,
        }
    }
    fn index(self) -> usize {
        self.blend as usize + 8 * usize::from(self.solid) + 16 * usize::from(self.through)
    }
}

/// A corner: where it is from the camera, and its ARGB colour.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Corner {
    pub at: [f32; 3],
    pub color: u32,
}

/// A frame's shapes, solid ones first.
#[derive(Clone, Debug, Default)]
pub struct Shapes {
    runs: Vec<(Paint, Vec<Corner>)>,
}

impl Shapes {
    /// Empties it, keeping its room for the next frame.
    pub fn clear(&mut self) {
        for (_, corners) in &mut self.runs {
            corners.clear();
        }
    }
    pub fn is_empty(&self) -> bool {
        self.runs.iter().all(|(_, c)| c.is_empty())
    }
    /// The corners drawn with `paint`; three make a triangle.
    pub fn run(&mut self, paint: Paint) -> &mut Vec<Corner> {
        let i = match self.runs.iter().position(|(p, _)| *p == paint) {
            Some(i) => i,
            None => {
                let i = self.runs.partition_point(|(p, _)| {
                    (!p.solid, p.through, p.index()) < (!paint.solid, paint.through, paint.index())
                });
                self.runs.insert(i, (paint, Vec::new()));
                i
            }
        };
        &mut self.runs[i].1
    }
    /// A four-sided face, its corners in turn.
    pub fn quad(&mut self, paint: Paint, at: [[f32; 3]; 4], argb: u32) {
        let color = paint.blend.faded(argb);
        self.run(paint)
            .extend([0, 1, 2, 0, 2, 3].map(|i| Corner { at: at[i], color }));
    }
    /// The runs that hold something.
    pub fn runs(&self) -> impl Iterator<Item = (Paint, &[Corner])> {
        self.runs
            .iter()
            .filter(|(_, c)| !c.is_empty())
            .map(|(p, c)| (*p, c.as_slice()))
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Globals {
    pub view_proj: [[f32; 4]; 4],
    pub fog: [f32; 4],
    pub fog_color: [f32; 4],
    pub world_warp: super::world_warp::WarpUniform,
}

impl Globals {
    pub fn new(
        view_proj: Mat4,
        fog: [f32; 4],
        fog_color: [f32; 4],
        world_warp: super::world_warp::WarpUniform,
    ) -> Self {
        Self {
            view_proj: view_proj.to_cols_array_2d(),
            fog,
            fog_color,
            world_warp,
        }
    }
}

/// The pipelines, each made the first time a frame asks for it.
pub(super) struct VisionShapes {
    shader: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    target: (wgpu::TextureFormat, bool),
    pipelines: [OnceCell<wgpu::RenderPipeline>; 32],
    globals: wgpu::Buffer,
    group: wgpu::BindGroup,
    corners: wgpu::Buffer,
    scratch: Vec<Corner>,
    drawn: Vec<(Paint, Range<u32>)>,
}

impl VisionShapes {
    /// `target` is the frame's format, and whether it holds linear light.
    pub fn new(device: &wgpu::Device, target: (wgpu::TextureFormat, bool)) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Vision shapes"),
            source: wgpu::ShaderSource::Wgsl(shader().into()),
        });
        let entries = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Vision shapes"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Vision shapes"),
            bind_group_layouts: &[Some(&entries)],
            ..Default::default()
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Vision shapes"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Vision shapes"),
            layout: &entries,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        });
        Self {
            shader,
            layout,
            target,
            pipelines: [const { OnceCell::new() }; 32],
            globals,
            group,
            corners: corner_buffer(device, 0),
            scratch: Vec::new(),
            drawn: Vec::new(),
        }
    }

    /// Uploads `shapes` for this frame.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        upload: super::world_primitives::Upload<'_>,
        shapes: Option<&Shapes>,
        globals: impl FnOnce() -> Globals,
    ) {
        self.drawn.clear();
        self.scratch.clear();
        for (paint, corners) in shapes.iter().flat_map(|s| s.runs()) {
            let from = self.scratch.len() as u32;
            self.scratch
                .extend_from_slice(&corners[..corners.len() / 3 * 3]);
            self.drawn.push((paint, from..self.scratch.len() as u32));
        }
        if self.drawn.is_empty() {
            return;
        }
        let bytes: &[u8] = bytemuck::cast_slice(&self.scratch);
        if self.corners.size() < bytes.len() as u64 {
            self.corners = corner_buffer(device, (bytes.len() as u64).next_power_of_two());
        }
        upload(&self.corners, 0, bytes);
        upload(&self.globals, 0, bytemuck::bytes_of(&globals()));
        for (paint, _) in &self.drawn {
            self.pipelines[paint.index()].get_or_init(|| self.pipeline(device, *paint));
        }
    }

    pub fn draws(&self) -> bool {
        !self.drawn.is_empty()
    }

    /// Draws what [`Self::prepare`] uploaded, over the world's colour and depth. Leaves the pass
    /// with its own pipeline, bind group 0 and vertex buffer.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_vertex_buffer(0, self.corners.slice(..));
        for (paint, corners) in &self.drawn {
            if let Some(pipeline) = self.pipelines[paint.index()].get() {
                pass.set_pipeline(pipeline);
                pass.draw(corners.clone(), 0..1);
            }
        }
    }

    fn pipeline(&self, device: &wgpu::Device, paint: Paint) -> wgpu::RenderPipeline {
        let mut constants = super::linear_blend::frame_constants(self.target.0, self.target.1)
            .into_iter()
            .collect::<Vec<_>>();
        if let Some(neutral) = paint.blend.neutral() {
            constants.push(("NEUTRAL", f64::from(neutral) / 255.0));
        }
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Vision shapes"),
            layout: Some(&self.layout),
            vertex: wgpu::VertexState {
                module: &self.shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Corner>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0=>Float32x3,1=>Unorm8x4],
                })],
            },
            primitive: wgpu::PrimitiveState::default(),
            // Reversed depth: nearer is greater.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(paint.solid),
                depth_compare: Some(if paint.through {
                    wgpu::CompareFunction::Always
                } else {
                    wgpu::CompareFunction::GreaterEqual
                }),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.shader,
                entry_point: Some("fs"),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &constants,
                    ..Default::default()
                },
                targets: &[Some(wgpu::ColorTargetState {
                    format: self.target.0,
                    blend: Some(paint.blend.state()),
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
        label: Some("Vision shapes"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

pub(super) fn shader() -> String {
    super::world_warp::with_warp(
        &(super::wgsl_prefix::HDR_LIGHT.to_owned() + include_str!("vision_shapes.wgsl")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solid_shapes_come_first_and_opacity_is_worked_in() {
        let mut shapes = Shapes::default();
        let square = [[0.0; 3]; 4];
        shapes.quad(Paint::of(Blend::Invert, !0, false), square, !0);
        shapes.quad(
            Paint::of(Blend::Normal, 0x80FF_FFFF, false),
            square,
            0x80FF_FFFF,
        );
        shapes.quad(Paint::of(Blend::Normal, !0, false), square, !0);
        let order: Vec<_> = shapes.runs().map(|(p, c)| (p.solid, c.len())).collect();
        assert_eq!(order, [(true, 6), (false, 6), (false, 6)]);
        assert_eq!(Blend::Multiply.faded(0x0012_3456), 0x00FF_FFFF);
        assert_eq!(Blend::Screen.faded(0x0012_3456), 0);
        assert_eq!(Blend::Additive.faded(0x7712_3456), 0x7712_3456);
        assert_eq!(Blend::Darken.faded(0xFF12_3456), 0xFF12_3456);
        shapes.clear();
        assert!(shapes.is_empty());
    }

    #[test]
    fn every_paint_has_a_pipeline_of_its_own() {
        let mut seen = std::collections::HashSet::new();
        for blend in Blend::ALL {
            for argb in [!0, 0x20FF_FFFF] {
                for through in [false, true] {
                    let paint = Paint::of(blend, argb, through);
                    assert!(paint.index() < 32);
                    seen.insert((paint, paint.index()));
                }
            }
        }
        let places: std::collections::HashSet<_> = seen.iter().map(|(_, i)| i).collect();
        assert_eq!(places.len(), seen.len());
    }

    #[test]
    fn the_shader_is_valid() {
        let module = naga::front::wgsl::parse_str(&shader()).expect("the shader");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("a valid shader");
    }
}
