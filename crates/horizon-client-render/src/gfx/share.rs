//! Vision: the game's picture for Live POV. A few times a second the finished frame is drawn
//! small on the graphics card and read back once that is done. Nothing waits for it: a frame for
//! which no buffer is free is left out.
use super::{GpuChecks, Renderer, Result, drawable_size, padded_row};
use std::{
    sync::mpsc::{Receiver, SyncSender, sync_channel},
    time::{Duration, Instant},
};

const SLOTS: usize = 3;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// What is to be shared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShareOptions {
    pub size: [u32; 2],
    pub fps: u32,
    /// With the HUD and the menus, as the player sees it.
    pub hud: bool,
}

/// A picture that is here, still in the buffer it was read into. Dropping it gives that back.
pub struct SharedFrame {
    size: [u32; 2],
    buffer: wgpu::Buffer,
    back: SyncSender<wgpu::Buffer>,
}

impl SharedFrame {
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// Its rows from the top, each pixel as red, green, blue and alpha.
    pub fn rows(&self, mut row: impl FnMut(&[u8]) -> std::io::Result<()>) -> std::io::Result<()> {
        let mapped = self.buffer.get_mapped_range(..).map_err(std::io::Error::other)?;
        let (stride, width) = (padded_row(self.size[0]) as usize, self.size[0] as usize * 4);
        mapped.chunks_exact(stride).try_for_each(|line| row(&line[..width]))
    }
}

impl Drop for SharedFrame {
    fn drop(&mut self) {
        self.buffer.unmap();
        let _ = self.back.try_send(self.buffer.clone());
    }
}

pub(super) struct Share {
    options: ShareOptions,
    paused: bool,
    every: Duration,
    next: Instant,
    out: SyncSender<SharedFrame>,
    free: Receiver<wgpu::Buffer>,
    back: SyncSender<wgpu::Buffer>,
    /// Copied into by the frame that is made now.
    filled: Option<wgpu::Buffer>,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    small: wgpu::Texture,
    /// The frame as it was, in a texture that can be drawn from.
    whole: Option<(wgpu::Texture, wgpu::BindGroup)>,
}

impl Share {
    fn new(device: &wgpu::Device, options: ShareOptions, out: SyncSender<SharedFrame>) -> Result<Self> {
        let [width, height] = options.size;
        let (back, free) = sync_channel(SLOTS);
        for _ in 0..SLOTS {
            let _ = back.try_send(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Live POV readback"),
                size: u64::from(padded_row(width)) * u64::from(height),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }));
        }
        let small = device.create_texture(&texture(
            [width, height],
            FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        ));
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Live POV"),
            source: wgpu::ShaderSource::Wgsl(include_str!("share.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Live POV"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(FORMAT.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Live POV"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Ok(Self {
            options,
            paused: false,
            every: Duration::from_secs(1) / options.fps.clamp(1, 120),
            next: Instant::now(),
            out,
            free,
            back,
            filled: None,
            pipeline,
            sampler,
            small,
            whole: None,
        })
    }

    /// Whether this frame is one to share, with the HUD on it or without.
    fn wants(&self, hud: bool) -> bool {
        !self.paused && self.options.hud == hud && self.filled.is_none() && Instant::now() >= self.next
    }

    fn copy(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, from: &wgpu::Texture) {
        if !from.usage().contains(wgpu::TextureUsages::COPY_SRC) {
            return;
        }
        let Ok(buffer) = self.free.try_recv() else {
            return;
        };
        let now = Instant::now();
        // On time again after a pause, without making up for it.
        self.next = (self.next + self.every).max(now.checked_sub(self.every).unwrap_or(now));
        let (size, format) = (from.size(), from.format().remove_srgb_suffix());
        self.whole.take_if(|(whole, _)| whole.size() != size || whole.format() != format);
        let (whole, bound) = self.whole.get_or_insert_with(|| {
            let whole = device.create_texture(&texture(
                [size.width, size.height],
                format,
                wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            ));
            let view = whole.create_view(&Default::default());
            let bound = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Live POV"),
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            });
            (whole, bound)
        });
        encoder.copy_texture_to_texture(from.as_image_copy(), whole.as_image_copy(), size);
        {
            let target = self.small.create_view(&Default::default());
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Live POV"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &*bound, &[]);
            pass.draw(0..3, 0..1);
        }
        super::copy_frame_into(encoder, &self.small, &buffer, self.options.size);
        self.filled = Some(buffer);
    }

    /// What is to be done once the frame's commands are on their way.
    pub(super) fn submitted(&mut self) -> Option<impl FnOnce() + Send + 'static> {
        let buffer = self.filled.take()?;
        let (size, back, out) = (self.options.size, self.back.clone(), self.out.clone());
        Some(move || {
            let here = buffer.clone();
            buffer.map_async(wgpu::MapMode::Read, .., move |mapped| {
                if mapped.is_ok() {
                    // Nobody takes it when the encoder is still at the last ones.
                    let _ = out.try_send(SharedFrame { size, buffer: here, back });
                }
            });
        })
    }

    /// The frame this one's picture was copied in was never drawn.
    pub(super) fn given_up(&mut self) {
        if let Some(buffer) = self.filled.take() {
            let _ = self.back.try_send(buffer);
        }
    }
}

fn texture(
    [width, height]: [u32; 2],
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::TextureDescriptor<'static> {
    wgpu::TextureDescriptor {
        label: Some("Live POV"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    }
}

impl Renderer {
    /// Sends the game's picture to `out` from now on, small and a few times a second.
    pub fn begin_share(&mut self, options: ShareOptions, out: SyncSender<SharedFrame>) -> Result<()> {
        let [w, h] = options.size;
        if !drawable_size(w, h, self.device.limits().max_texture_dimension_2d) {
            return Err("the picture is too large for this graphics card".into());
        }
        let checks = GpuChecks::push(&self.device);
        let share = Share::new(&self.device, options, out);
        if checks.pop().is_some() {
            return Err("not enough video memory to share the picture".into());
        }
        self.share = Some(share?);
        Ok(())
    }

    pub fn end_share(&mut self) {
        self.share = None;
    }

    /// What is shared, when something is.
    pub fn shares(&self) -> Option<ShareOptions> {
        self.share.as_ref().map(|s| s.options)
    }

    /// Nothing is read back while it is paused.
    pub fn pause_share(&mut self, paused: bool) {
        if let Some(share) = &mut self.share {
            share.paused = paused;
        }
    }

    /// Takes this frame's picture from `texture`, which has the `hud` on it or not yet.
    pub(super) fn share_frame(&mut self, encoder: &mut wgpu::CommandEncoder, texture: &wgpu::Texture, hud: bool) {
        if !self.share.as_ref().is_some_and(|s| s.wants(hud)) {
            return;
        }
        let source = self.sdr_capture_source(encoder, texture, !hud);
        if let Some(share) = &mut self.share {
            share.copy(&self.device, encoder, &source);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_comes_back_small_and_its_buffer_with_it() {
        let _gpu = crate::gfx::test_gpu::lock();
        let Some(adapter) = crate::gfx::test_gpu::adapter() else {
            return;
        };
        let Some((device, queue)) = crate::gfx::test_gpu::request_device(&adapter, &Default::default()) else {
            return;
        };
        let options = ShareOptions { size: [4, 2], fps: 120, hud: true };
        let (out, came) = sync_channel(1);
        let mut share = Share::new(&device, options, out).unwrap();
        // The left half is red and the right one blue, in a swapchain's order.
        let usage = wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST;
        let from = device.create_texture(&texture([16, 8], wgpu::TextureFormat::Bgra8UnormSrgb, usage));
        let pixels: Vec<u8> = (0..16 * 8)
            .flat_map(|i| if i % 16 < 8 { [0, 0, 255, 255] } else { [255, 0, 0, 255] })
            .collect();
        queue.write_texture(
            from.as_image_copy(),
            &pixels,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(64), rows_per_image: None },
            from.size(),
        );
        // More often than there are buffers: each has to come back.
        for _ in 0..SLOTS * 2 {
            share.next = Instant::now();
            assert!(share.wants(true) && !share.wants(false));
            let mut encoder = device.create_command_encoder(&Default::default());
            share.copy(&device, &mut encoder, &from);
            queue.submit([encoder.finish()]);
            share.submitted().expect("a copy")();
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            let frame: SharedFrame = came.try_recv().expect("a picture");
            let mut rows = Vec::new();
            frame.rows(|row| { rows.push(row.to_vec()); Ok(()) }).unwrap();
            assert_eq!(rows.len(), 2);
            for row in rows {
                assert_eq!(row.len(), 16);
                assert_eq!((&row[..4], &row[12..]), (&[255, 0, 0, 255][..], &[0, 0, 255, 255][..]));
            }
        }
        share.paused = true;
        share.next = Instant::now();
        assert!(!share.wants(true));
    }
}
