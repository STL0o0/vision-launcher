//! Vision's effects over the frame, before the HUD: colour correction (`Look::grade`, a port of
//! ColorSaturation) and motion blur (`Look::blur`, a port of PolyBlur). Both Polyfrost's, GPL-3.0.
use super::{frame_targets, world_post::reprojection};
use glam::{DMat4, DVec3, Mat4};
use horizon_hooks::look::{Blur, BlurKind, Grade};
use std::time::Instant;

const VELOCITY: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
/// The frame time the strengths are for: at any other the smear stays as long.
const REFERENCE: f32 = 1.0 / 240.0;
/// How much of a new velocity each reference frame takes.
const EASING: f32 = 0.35;
/// The longest smear at full strength, in parts of the frame.
const LONGEST_MOVE: f32 = 0.15;
const LONGEST_TURN: f32 = 0.08;

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    turned: [[f32; 4]; 4],
    moved: [[f32; 4]; 4],
    a: [f32; 4],
    b: [f32; 4],
}

#[derive(Clone, Copy)]
enum Pass {
    Grade,
    Phosphor,
    Hand,
    Turn,
    Moved,
    Velocity,
}
impl Pass {
    const ALL: [(Self, &'static str); 6] = [
        (Self::Grade, "fs_grade"),
        (Self::Phosphor, "fs_phosphor"),
        (Self::Hand, "fs_hand"),
        (Self::Turn, "fs_turn"),
        (Self::Moved, "fs_moved"),
        (Self::Velocity, "fs_velocity"),
    ];
}

/// The frame's camera.
#[derive(Clone, Copy)]
pub(super) struct Camera {
    pub view_proj: Mat4,
    pub position: DVec3,
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
}

/// The frame an effect is drawn over.
pub(super) struct Onto<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub texture: &'a wgpu::Texture,
    pub view: &'a wgpu::TextureView,
    pub size: [u32; 2],
    /// The real frame, not one frame generation made.
    pub real: bool,
}

struct Targets {
    /// A copy of the frame, which the passes read while they draw over it.
    copy: (wgpu::Texture, wgpu::TextureView),
    /// The last frame as it was shown, and the world without the hand.
    last: (wgpu::Texture, wgpu::TextureView),
    world: (wgpu::Texture, wgpu::TextureView),
    /// This frame's velocities and the last one's, in turns.
    velocity: [wgpu::TextureView; 2],
}

pub(super) struct VisionPost {
    format: wgpu::TextureFormat,
    pipelines: Vec<wgpu::RenderPipeline>,
    /// Two for each pass: the real frame's and the made one's.
    uniforms: Vec<wgpu::Buffer>,
    sampler: wgpu::Sampler,
    targets: Option<Targets>,
    size: [u32; 2],
    no_room: Option<[u32; 2]>,
    blurred: Option<Blurred>,
}

/// What the blur knows of the last frames.
#[derive(Clone, Copy)]
struct Blurred {
    at: Instant,
    camera: Camera,
    dt: f32,
    turned: Mat4,
    moved: Mat4,
    /// The last frame's turn in degrees, yaw then pitch.
    turn: [f32; 2],
    /// How far the eased velocities may still be from 0, and which of the two is this frame's.
    moving: f32,
    odd: bool,
    /// The velocities are there, `last` is.
    velocity: bool,
    history: bool,
}

/// How much of the last frame phosphor leaves at `strength`.
fn feedback(mode: u8, strength: f32) -> f32 {
    let left = if mode == 0 {
        0.69 + strength * 0.03
    } else {
        strength / 10.0
    };
    left.clamp(0.0, 0.99)
}

/// Unity's smear grows faster than its strength past the default.
fn gain(strength: f32) -> f32 {
    1.0 + (strength - 3.0).max(0.0) / 7.0 * 3.0
}

/// The whole picture's velocity (in parts of the frame) for a `turn` in degrees, and the samples.
fn turn_velocity(
    [yaw, pitch]: [f32; 2],
    fov: f32,
    [w, h]: [f32; 2],
    dt: f32,
    blur: &Blur,
) -> ([f32; 2], f32) {
    let fov = fov.max(1.0);
    let scale = REFERENCE / dt * gain(blur.world);
    let velocity = [-yaw / (fov * w / h) * scale, -pitch / fov * scale];
    let long = velocity[0].hypot(velocity[1]);
    if long <= 1e-6 {
        return ([0.0; 2], 0.0);
    }
    let shown = long.min(blur.world / 10.0 * LONGEST_TURN);
    let velocity = velocity.map(|v| v * shown / long);
    let pixels = (velocity[0] * w).hypot(velocity[1] * h);
    let wanted = 4.0 + shown / LONGEST_TURN * (blur.samples - 4.0);
    (
        velocity,
        wanted.min(pixels).clamp(4.0, blur.samples.max(4.0)),
    )
}

impl Blurred {
    fn new(camera: Camera) -> Self {
        Self {
            at: Instant::now(),
            camera,
            dt: REFERENCE,
            turned: Mat4::IDENTITY,
            moved: Mat4::IDENTITY,
            turn: [0.0; 2],
            moving: 0.5,
            odd: false,
            velocity: false,
            history: false,
        }
    }
    fn step(&mut self, camera: Camera, dt: f32, parallax: bool) {
        self.dt = dt.clamp(0.001, 0.1);
        let last = std::mem::replace(&mut self.camera, camera);
        let (before, now) = (last.view_proj.as_dmat4(), camera.view_proj.as_dmat4());
        let from = if parallax {
            last.position
        } else {
            camera.position
        };
        let to = |from: DVec3| -> Mat4 {
            let m: DMat4 = reprojection(before, from, now, camera.position);
            m.as_mat4()
        };
        self.turned = to(camera.position);
        self.moved = to(from);
        let around = (camera.yaw - last.yaw + 180.0).rem_euclid(360.0) - 180.0;
        self.turn = [around, camera.pitch - last.pitch];
        let still = last.view_proj.abs_diff_eq(camera.view_proj, 1e-6)
            && camera.position.abs_diff_eq(from, 1e-5);
        if still {
            self.moving *= (1.0 - EASING).powf(self.dt / REFERENCE);
        } else {
            self.moving = 0.5;
        }
    }
    /// Nothing moves and nothing did for long enough: the velocities are 0.
    fn settled(&self) -> bool {
        self.moving < 2.0 / 255.0
    }
}

impl VisionPost {
    /// `format` is the frame's; the passes work in its non-sRGB view.
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let format = format.remove_srgb_suffix();
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Vision effects"),
            source: wgpu::ShaderSource::Wgsl(include_str!("vision_post.wgsl").into()),
        });
        let pipelines = Pass::ALL
            .iter()
            .map(|(pass, entry)| {
                let format = match pass {
                    Pass::Velocity => VELOCITY,
                    _ => format,
                };
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("Vision effect"),
                    layout: None,
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_main"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        targets: &[Some(format.into())],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            })
            .collect();
        let uniforms = (0..Pass::ALL.len() * 2)
            .map(|_| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Vision effect"),
                    size: size_of::<Params>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })
            .collect();
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Vision effects"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            format,
            pipelines,
            uniforms,
            sampler,
            targets: None,
            size: [0; 2],
            no_room: None,
            blurred: None,
        }
    }

    pub(super) fn fits(&self, format: wgpu::TextureFormat) -> bool {
        self.format == format.remove_srgb_suffix()
    }

    /// A frame begins, drawn from `camera`.
    pub(super) fn begin(&mut self, camera: Camera, blur: Option<&Blur>) {
        let Some(blur) = blur else {
            self.blurred = None;
            return;
        };
        let now = Instant::now();
        let blurred = self.blurred.get_or_insert_with(|| Blurred::new(camera));
        let dt = now.duration_since(blurred.at).as_secs_f32();
        blurred.at = now;
        blurred.step(camera, dt, blur.parallax);
        blurred.velocity = false;
    }

    fn ready(&mut self, device: &wgpu::Device, size: [u32; 2]) -> bool {
        if self.size == size && self.targets.is_some() {
            return true;
        }
        if self.no_room == Some(size) {
            return false;
        }
        self.targets = None;
        self.size = size;
        if let Some(blurred) = &mut self.blurred {
            blurred.history = false;
        }
        let texture = |[width, height]: [u32; 2], format, usage| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Vision effects"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | usage,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = texture.create_view(&Default::default());
            (texture, view)
        };
        let frame = || texture(size, self.format, wgpu::TextureUsages::COPY_DST);
        let velocity = || {
            texture(
                size.map(|s| s.div_ceil(2)),
                VELOCITY,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
            )
            .1
        };
        self.targets =
            frame_targets::made(device, frame_targets::Kind::VisionEffects, || Targets {
                copy: frame(),
                last: frame(),
                world: frame(),
                velocity: [velocity(), velocity()],
            });
        self.no_room = self.targets.is_none().then_some(size);
        self.targets.is_some()
    }

    fn draw(
        &self,
        onto: &mut Onto<'_>,
        pass: Pass,
        params: Params,
        textures: &[(u32, &wgpu::TextureView)],
        target: Option<&wgpu::TextureView>,
    ) {
        let uniform = &self.uniforms[pass as usize * 2 + usize::from(!onto.real)];
        onto.queue
            .write_buffer(uniform, 0, bytemuck::bytes_of(&params));
        let pipeline = &self.pipelines[pass as usize];
        let mut entries: Vec<_> = textures
            .iter()
            .map(|(binding, view)| wgpu::BindGroupEntry {
                binding: *binding,
                resource: wgpu::BindingResource::TextureView(view),
            })
            .collect();
        entries.push(wgpu::BindGroupEntry {
            binding: 3,
            resource: wgpu::BindingResource::Sampler(&self.sampler),
        });
        entries.push(wgpu::BindGroupEntry {
            binding: 4,
            resource: uniform.as_entire_binding(),
        });
        let group = onto.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Vision effect"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        let mut pass = onto.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Vision effect"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target.unwrap_or(onto.view),
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Saturation, contrast, brightness and hue over the frame so far.
    pub(super) fn grade(&mut self, onto: &mut Onto<'_>, grade: &Grade) {
        if !self.ready(onto.device, onto.size) {
            return;
        }
        let Some(targets) = &self.targets else { return };
        copy(onto, &targets.copy.0);
        let params = Params {
            a: [
                grade.saturation,
                grade.contrast,
                grade.brightness,
                grade.hue.to_radians(),
            ],
            ..Params::default()
        };
        self.draw(onto, Pass::Grade, params, &[(0, &targets.copy.1)], None);
    }

    /// The world is drawn, the hand isn't yet: the velocities from the world's `depth` (where
    /// there is one to read), and the blur that leaves the hand sharp.
    pub(super) fn before_hand(
        &mut self,
        onto: &mut Onto<'_>,
        blur: &Blur,
        depth: Option<&wgpu::TextureView>,
    ) {
        if self.blurred.is_none() || !self.ready(onto.device, onto.size) {
            return;
        }
        if blur.kind != BlurKind::Phosphor
            && let Some(depth) = depth.filter(|_| blur.velocity)
        {
            self.velocities(onto, blur, depth);
        }
        match blur.kind {
            BlurKind::Phosphor if !blur.over_hand => self.phosphor(onto, blur),
            BlurKind::Unity if !blur.over_hand => self.smear(onto, blur),
            BlurKind::Hybrid => {
                self.smear(onto, blur);
                if let Some(targets) = &self.targets {
                    copy(onto, &targets.world.0);
                }
            }
            _ => {}
        }
    }

    /// The hand is drawn.
    pub(super) fn after_hand(&mut self, onto: &mut Onto<'_>, blur: &Blur) {
        if self.blurred.is_none() || !self.ready(onto.device, onto.size) {
            return;
        }
        match blur.kind {
            BlurKind::Phosphor if blur.over_hand => self.phosphor(onto, blur),
            BlurKind::Unity if blur.over_hand => self.smear(onto, blur),
            BlurKind::Hybrid => self.phosphor(onto, blur),
            _ => {}
        }
    }

    fn velocities(&mut self, onto: &mut Onto<'_>, blur: &Blur, depth: &wgpu::TextureView) {
        let Some(mut blurred) = self.blurred.filter(|b| !b.velocity) else {
            return; // The made frame's, which the real one shares.
        };
        blurred.velocity = true;
        if !blurred.settled()
            && let Some(targets) = &self.targets
        {
            blurred.odd = !blurred.odd;
            let scale = REFERENCE / blurred.dt;
            let params = Params {
                turned: blurred.turned.to_cols_array_2d(),
                moved: blurred.moved.to_cols_array_2d(),
                a: [
                    blur.world / 10.0 * LONGEST_MOVE,
                    scale * gain(blur.world),
                    1.0 - (1.0 - EASING).powf(1.0 / scale),
                    0.0,
                ],
                ..Params::default()
            };
            let now = usize::from(blurred.odd);
            let last = &targets.velocity[1 - now];
            self.draw(
                onto,
                Pass::Velocity,
                params,
                &[(1, last), (5, depth)],
                Some(&targets.velocity[now]),
            );
        }
        self.blurred = Some(blurred);
    }

    /// The blur along how the camera moved, or along its turn where there are no velocities.
    fn smear(&self, onto: &mut Onto<'_>, blur: &Blur) {
        let (Some(blurred), Some(targets)) = (&self.blurred, &self.targets) else {
            return;
        };
        let [w, h] = onto.size.map(|s| s as f32);
        if blurred.velocity {
            if blurred.settled() {
                return;
            }
            copy(onto, &targets.copy.0);
            let longest = blur.world / 10.0 * LONGEST_MOVE;
            let params = Params {
                a: [longest, blur.samples, longest, w],
                b: [h, 0.0, 0.0, 0.0],
                ..Params::default()
            };
            let velocity = &targets.velocity[usize::from(blurred.odd)];
            let textures = [(0, &targets.copy.1), (1, velocity)];
            self.draw(onto, Pass::Moved, params, &textures, None);
            return;
        }
        let ([x, y], samples) =
            turn_velocity(blurred.turn, blurred.camera.fov, [w, h], blurred.dt, blur);
        if samples < 2.0 || x * x + y * y < 1e-9 {
            return;
        }
        copy(onto, &targets.copy.0);
        let params = Params {
            a: [x, y, samples, 0.0],
            ..Params::default()
        };
        self.draw(onto, Pass::Turn, params, &[(0, &targets.copy.1)], None);
    }

    /// The last frame shining on, in all of this one or in the hand alone.
    fn phosphor(&mut self, onto: &mut Onto<'_>, blur: &Blur) {
        let (Some(blurred), Some(targets)) = (&mut self.blurred, &self.targets) else {
            return;
        };
        let had = blurred.history;
        blurred.history |= onto.real;
        if had {
            copy(onto, &targets.copy.0);
            let hand = blur.kind == BlurKind::Hybrid;
            let strength = if hand { blur.hand } else { blur.world };
            let params = Params {
                a: [
                    feedback(blur.mode, strength),
                    f32::from(blur.mode),
                    0.0,
                    0.0,
                ],
                ..Params::default()
            };
            let textures = [
                (0, &targets.copy.1),
                (1, &targets.last.1),
                (2, &targets.world.1),
            ];
            if hand {
                self.draw(onto, Pass::Hand, params, &textures, None);
            } else {
                self.draw(onto, Pass::Phosphor, params, &textures[..2], None);
            }
        }
        if onto.real {
            copy(onto, &targets.last.0);
        }
    }
}

fn copy(onto: &mut Onto<'_>, into: &wgpu::Texture) {
    onto.encoder.copy_texture_to_texture(
        onto.texture.as_image_copy(),
        into.as_image_copy(),
        wgpu::Extent3d {
            width: onto.size[0],
            height: onto.size[1],
            depth_or_array_layers: 1,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLUR: Blur = Blur {
        kind: BlurKind::Unity,
        mode: 2,
        world: 3.0,
        hand: 5.0,
        samples: 16.0,
        velocity: true,
        parallax: true,
        over_hand: true,
    };

    fn camera(yaw: f32, x: f64) -> Camera {
        Camera {
            view_proj: super::super::world_projection(70.0, 1.5, 512.0)
                * Mat4::from_rotation_y(yaw.to_radians()),
            position: DVec3::new(x, 64.0, 0.0),
            yaw,
            pitch: 0.0,
            fov: 70.0,
        }
    }

    #[test]
    fn a_turn_smears_as_far_at_any_frame_rate() {
        let at = |dt: f32| turn_velocity([240.0 * dt, 0.0], 70.0, [1500.0, 1000.0], dt, &BLUR).0;
        let (fast, slow) = (at(1.0 / 240.0), at(1.0 / 60.0));
        assert!(fast[0] < 0.0 && (fast[0] - slow[0]).abs() < 1e-5);
        // Never longer than the strength allows.
        let [x, _] = turn_velocity([90.0, 0.0], 70.0, [1500.0, 1000.0], REFERENCE, &BLUR).0;
        assert!((x + 0.3 * LONGEST_TURN).abs() < 1e-6, "{x}");
        assert_eq!(
            turn_velocity([0.0; 2], 70.0, [9.0, 9.0], REFERENCE, &BLUR).1,
            0.0
        );
    }

    #[test]
    fn velocities_settle_once_the_camera_is_still() {
        let mut blurred = Blurred::new(camera(0.0, 0.0));
        blurred.step(camera(5.0, 0.0), REFERENCE, true);
        assert!(!blurred.settled());
        for _ in 0..20 {
            blurred.step(camera(5.0, 0.0), REFERENCE, true);
        }
        assert!(blurred.settled());
        // A step to the side counts with the parallax only.
        blurred.step(camera(5.0, 1.0), REFERENCE, false);
        assert!(blurred.settled());
        blurred.step(camera(5.0, 2.0), REFERENCE, true);
        assert!(!blurred.settled());
        let ahead = glam::Vec4::new(0.0, 0.0, 0.01, 1.0);
        let still = blurred.turned * ahead;
        assert!(
            (still / still.w - ahead).abs().max_element() < 1e-3,
            "{still}"
        );
        let moved = blurred.moved * ahead;
        assert!((moved.x / moved.w).abs() > 0.01, "{moved}");
    }

    #[test]
    fn phosphor_leaves_what_polyblur_leaves() {
        assert!((feedback(0, 3.0) - 0.78).abs() < 1e-6);
        assert!((feedback(1, 3.0) - 0.3).abs() < 1e-6);
        assert_eq!(feedback(2, 10.0), 0.99);
        assert_eq!((gain(1.0), gain(10.0)), (1.0, 4.0));
    }
}
