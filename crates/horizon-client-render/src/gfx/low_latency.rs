//! Vision's Low Latency: frames begin as late as they can, so what the mouse did last is in them.
//! The graphics driver holds them back where it has a mode for it (`horizon_hdr::low_latency`);
//! elsewhere a frame waits until the GPU is at most one behind. A port of PolyReflex (Polyfrost,
//! GPL-3.0-or-later).
use super::Renderer;
use horizon_hdr::low_latency::{self as driver, LowLatency, Mode};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

pub use driver::Frame;

/// The engine holds frames back itself: with VSync the swapchain then keeps one image less.
static OWN: AtomicBool = AtomicBool::new(false);
/// How often a window was configured: each time makes a swapchain the driver knows nothing of.
static CONFIGURED: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
pub(super) struct State {
    /// The driver's mode, once asked for: None inside where it has none.
    driver: Option<Option<LowLatency>>,
    configured: u64,
}

/// Right before `surface` is configured with `mode`: the frames it may hold ahead of `ahead`.
pub(super) fn configuring(
    device: &wgpu::Device,
    surface: &wgpu::Surface<'_>,
    mode: wgpu::PresentMode,
    ahead: u32,
) -> u32 {
    CONFIGURED.fetch_add(1, Relaxed);
    driver::before_configure(device, surface);
    match mode {
        wgpu::PresentMode::Fifo if OWN.load(Relaxed) => 1,
        _ => ahead,
    }
}

/// Presents `surface`, telling the driver's mode of it.
pub(super) fn present(queue: &wgpu::Queue, surface: wgpu::SurfaceTexture, frame: Option<Frame>) {
    if let Some(frame) = &frame {
        frame.presenting();
    }
    queue.present(surface);
    if let Some(frame) = frame {
        frame.presented();
    }
}

impl Renderer {
    /// What holds frames back here, for people.
    pub fn low_latency_name(&mut self) -> &'static str {
        match self.latency_driver() {
            Some(driver) => driver.name(),
            None => "Vision's own waiting, as the graphics driver has no mode of its own",
        }
    }

    fn latency_driver(&mut self) -> Option<&mut LowLatency> {
        let device = &self.device;
        (self.latency.driver)
            .get_or_insert_with(|| LowLatency::new(device))
            .as_mut()
    }

    /// Lets the driver hold back the frame about to begin and keep to `limit` frames a second (0
    /// for any). Whether it did.
    pub fn driver_holds(&mut self, boost: bool, limit: u32) -> bool {
        if self.paced_elsewhere {
            return false;
        }
        let configured = CONFIGURED.load(Relaxed);
        let anew = std::mem::replace(&mut self.latency.configured, configured) != configured;
        let surface = self.surface.clone();
        let Some(driver) = self.latency_driver() else {
            self.hold_images(true);
            return false;
        };
        if anew {
            driver.configured();
        }
        surface.is_some_and(|surface| driver.begin(&surface, Mode { boost, limit }))
    }

    /// Without a driver's mode: waits until the GPU is one frame behind at most, the one just
    /// drawn, so it has work while the next is built. VSync paces frames by their images instead.
    pub fn hold_back(&mut self) {
        let driver = matches!(self.latency.driver, Some(Some(_)));
        if driver || self.paced_elsewhere || !(self.surface.is_none() || self.unpaced()) {
            return;
        }
        self.land_frame();
        self.wait_until_behind(1);
    }

    /// Frames begin whenever they like.
    pub fn no_low_latency(&mut self) {
        self.hold_images(false);
        if let (Some(Some(driver)), Some(surface)) = (&mut self.latency.driver, &self.surface) {
            driver.stop(surface);
        }
    }

    fn hold_images(&mut self, on: bool) {
        if OWN.swap(on, Relaxed) != on
            && self.surface.is_some()
            && self.config.present_mode == wgpu::PresentMode::Fifo
        {
            self.configure_surface();
        }
    }

    /// The game starts to draw the frame.
    pub fn latency_drawing(&self) {
        if let (Some(Some(driver)), Some(surface)) = (&self.latency.driver, &self.surface) {
            driver.drawing(surface);
        }
    }

    /// The frame about to be submitted and presented.
    pub(super) fn latency_frame(&mut self) -> Option<Frame> {
        let (Some(Some(driver)), Some(surface)) = (&mut self.latency.driver, &self.surface) else {
            return None;
        };
        // The frame before is presented first, so it can't take this one's number.
        self.queue.wait();
        driver.frame(surface)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::{sync::Arc, time::Instant};
    use winit::{
        application::ApplicationHandler,
        event::WindowEvent,
        event_loop::{ActiveEventLoop, EventLoop},
        platform::windows::EventLoopBuilderExtWindows,
        window::{Window, WindowId},
    };

    struct Frames;

    impl ApplicationHandler for Frames {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            let hidden = Window::default_attributes().with_visible(false);
            draws(Arc::new(event_loop.create_window(hidden).unwrap()));
            event_loop.exit();
        }
        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    }

    fn draws(window: Arc<Window>) {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(desc);
        let size = window.inner_size();
        let surface = instance.create_surface(window.clone()).unwrap();
        let options = wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        };
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&options)) else {
            return;
        };
        let Some(opened) = driver::open_device(&adapter, &Default::default()) else {
            println!("{}: no driver's mode", adapter.get_info().name);
            return;
        };
        let (device, queue) = opened.unwrap();
        device.on_uncaptured_error(Arc::new(|error| panic!("{error}")));
        let mut config = surface
            .get_default_config(&adapter, size.width, size.height)
            .unwrap();
        config.present_mode = wgpu::PresentMode::Immediate;
        let configure = |config: &wgpu::SurfaceConfiguration| {
            configuring(&device, &surface, config.present_mode, 2);
            surface.configure(&device, config);
        };
        configure(&config);
        let mut mode = LowLatency::new(&device).unwrap();
        println!("{}: {}", adapter.get_info().name, mode.name());
        let run = |mode: &mut LowLatency, limit, frames| {
            let started = Instant::now();
            for frame in 0..frames {
                let ask = Mode {
                    boost: frame % 2 == 1,
                    limit,
                };
                assert!(mode.begin(&surface, ask), "frame {frame}");
                mode.drawing(&surface);
                let texture = match surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(texture)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => texture,
                    other => panic!("no image for frame {frame}: {other:?}"),
                };
                let mut encoder = device.create_command_encoder(&Default::default());
                let view = texture.texture.create_view(&Default::default());
                drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: Default::default(),
                    })],
                    ..Default::default()
                }));
                let commands = encoder.finish();
                let latency = mode.frame(&surface);
                assert!(latency.is_some());
                let sent = queue.clone();
                std::thread::spawn(move || {
                    latency.as_ref().unwrap().submitting(&sent);
                    sent.submit([commands]);
                    present(&sent, texture, latency);
                })
                .join()
                .unwrap();
            }
            started.elapsed().as_secs_f64()
        };
        run(&mut mode, 0, 60);
        let limited = run(&mut mode, 100, 60);
        println!("60 frames at 100 a second took {limited:.2} s");
        assert!((0.45..2.0).contains(&limited), "{limited}");
        // A new swapchain has to hear of the mode again.
        configure(&config);
        mode.configured();
        run(&mut mode, 0, 20);
        mode.stop(&surface);
        assert!(mode.frame(&surface).is_none());
        run(&mut mode, 0, 5);
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    }

    #[test]
    fn the_drivers_mode_paces_a_window() {
        let _gpu = crate::gfx::test_gpu::lock();
        let events = EventLoop::builder().with_any_thread(true).build().unwrap();
        events.run_app(&mut Frames).unwrap();
    }
}
