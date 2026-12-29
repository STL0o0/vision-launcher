//! Vision: a video's frames while the game keeps its window. Between [`Renderer::film_on`] and
//! [`Renderer::film_off`] the renderer is an offscreen one of the video's size, with the window's
//! surface and targets set aside; outside of it the window goes on as ever and can show how far
//! the video is. The frames leave through the frame export's readbacks (`frame_export`).
use super::{
    ExportFrame, FRAME_EXPORT_STALL_TIMEOUT, GpuChecks, Renderer, Result, drawable_size,
    frame_export::{Readbacks, rgb_order},
};
use std::sync::{Arc, mpsc::SyncSender};

/// What isn't in use: the window's while filming, the video's otherwise.
struct Aside {
    size: [u32; 2],
    surface: Option<Arc<wgpu::Surface<'static>>>,
    offscreen: Option<wgpu::Texture>,
    depth: Option<wgpu::TextureView>,
    suspended: bool,
}

pub(super) struct Film {
    aside: Aside,
    on: bool,
}

impl Film {
    /// Whether the frame drawn now is the video's.
    pub(super) fn filming(film: Option<&Self>) -> bool {
        film.is_none_or(|f| f.on)
    }
}

impl Renderer {
    /// Makes room for a video of `size` whose frames go to `out`.
    pub fn begin_film(&mut self, size: [u32; 2], out: SyncSender<ExportFrame>) -> Result<()> {
        if self.frame_export.is_some() {
            return Err("another export is running".into());
        }
        if self.hdr.is_some() {
            return Err("turn HDR off in the video settings to export".into());
        }
        if rgb_order(self.config.format).is_none() {
            return Err("this screen's colors can't be exported".into());
        }
        let most = self.device.limits().max_texture_dimension_2d;
        if !drawable_size(size[0], size[1], most) {
            return Err("the video is too large for this graphics card".into());
        }
        let window = [self.config.width, self.config.height];
        let readbacks = Readbacks::new(
            &self.device,
            window,
            size,
            out,
            FRAME_EXPORT_STALL_TIMEOUT,
        )?;
        let mut config = self.config.clone();
        [config.width, config.height] = size;
        config.usage |= wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        let checks = GpuChecks::push(&self.device);
        let target = Self::offscreen_target(&self.device, &config);
        let depth = Self::depth(&self.device, &config);
        if checks.pop().is_some() {
            return Err("not enough video memory for a video of this size".into());
        }
        self.film = Some(Film {
            aside: Aside {
                size,
                surface: None,
                offscreen: Some(target),
                depth: Some(depth),
                suspended: false,
            },
            on: false,
        });
        self.frame_export = Some(readbacks);
        Ok(())
    }

    /// Whether a video is being made and its frames can still be drawn.
    pub fn has_film(&self) -> bool {
        self.film.is_some() && self.frame_export.is_some()
    }

    /// From here on frames are the video's.
    pub fn film_on(&mut self) {
        self.film_turn(true);
    }
    /// From here on frames are the window's again.
    pub fn film_off(&mut self) {
        self.film_turn(false);
    }

    fn film_turn(&mut self, on: bool) {
        let Some(film) = self.film.as_mut().filter(|f| f.on != on) else {
            return;
        };
        film.on = on;
        let mut film = self.film.take().expect("a film");
        self.land_frame();
        self.frame_gen.stop();
        let aside = &mut film.aside;
        std::mem::swap(&mut aside.surface, &mut self.surface);
        std::mem::swap(&mut aside.offscreen, &mut self.offscreen);
        std::mem::swap(&mut aside.depth, &mut self.depth);
        std::mem::swap(&mut aside.suspended, &mut self.suspended);
        let size = std::mem::replace(&mut aside.size, [self.config.width, self.config.height]);
        [self.config.width, self.config.height] = size;
        if let Some(cull) = &mut self.cull {
            cull.forget_depth();
        }
        if let Some(pipeline) = &mut self.external {
            pipeline.resize(size);
        }
        self.film = Some(film);
    }

    /// Lets go of the film once its frames are out (or thrown away).
    pub fn end_film(&mut self) {
        self.film_off();
        if self.film.take().is_some() {
            self.world_post.reset_temporal_sequence();
            self.reset_shader_pack_history();
        }
    }
}
