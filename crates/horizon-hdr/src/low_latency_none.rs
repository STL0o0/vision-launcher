//! `low_latency` where there is no Vulkan: no driver has a mode.
pub fn before_configure(_: &wgpu::Device, _: &wgpu::Surface<'_>) {}

/// How the driver is asked to hold frames back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mode {
    pub boost: bool,
    pub limit: u32,
}

pub enum LowLatency {}

impl LowLatency {
    pub fn new(_: &wgpu::Device) -> Option<Self> {
        None
    }
    pub fn name(&self) -> &'static str {
        match *self {}
    }
    pub fn configured(&mut self) {}
    pub fn begin(&mut self, _: &wgpu::Surface<'_>, _: Mode) -> bool {
        match *self {}
    }
    pub fn stop(&mut self, _: &wgpu::Surface<'_>) {}
    pub fn drawing(&self, _: &wgpu::Surface<'_>) {}
    pub fn frame(&mut self, _: &wgpu::Surface<'_>) -> Option<Frame> {
        match *self {}
    }
}

pub enum Frame {}

impl Frame {
    pub fn submitting(&self, _: &wgpu::Queue) {}
    pub fn presenting(&self) {}
    pub fn presented(self) {}
}
