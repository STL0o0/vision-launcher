//! The graphics driver's own low latency modes: NVIDIA's through the plain Vulkan extension
//! `VK_NV_low_latency2` and AMD's through `VK_AMD_anti_lag`. The driver holds the start of a frame
//! back until the GPU is nearly ready for it, so the mouse is read as late as it can be. A port of
//! PolyReflex (Polyfrost, GPL-3.0-or-later). No vendor library is used or shipped.
use ash::vk;
use std::ffi::{CStr, c_void};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use wgpu::hal::api::Vulkan;

const ANTI_LAG: &CStr = c"VK_AMD_anti_lag";
/// How many frames' presentation numbers are kept: more than are ever on their way.
const SLOTS: usize = 8;

/// `VK_AMD_anti_lag`'s structs and call, which this `ash` is older than.
mod amd {
    use super::{c_void, vk};
    pub const FEATURES: vk::StructureType = vk::StructureType::from_raw(1_000_476_000);
    pub const DATA: vk::StructureType = vk::StructureType::from_raw(1_000_476_001);
    pub const PRESENTATION: vk::StructureType = vk::StructureType::from_raw(1_000_476_002);
    pub const MODE_ON: i32 = 1;
    pub const MODE_OFF: i32 = 2;
    pub const STAGE_INPUT: i32 = 0;
    pub const STAGE_PRESENT: i32 = 1;

    #[repr(C)]
    pub struct Features {
        pub s_type: vk::StructureType,
        pub p_next: *mut c_void,
        pub anti_lag: vk::Bool32,
    }
    #[repr(C)]
    pub struct Presentation {
        pub s_type: vk::StructureType,
        pub p_next: *mut c_void,
        pub stage: i32,
        pub frame_index: u64,
    }
    #[repr(C)]
    pub struct Data {
        pub s_type: vk::StructureType,
        pub p_next: *const c_void,
        pub mode: i32,
        pub max_fps: u32,
        pub presentation: *const Presentation,
    }
    pub type Update = unsafe extern "system" fn(vk::Device, *const Data);
}

/// Whether the driver's modes may be asked for: `HORIZON_LOW_LATENCY=0` never does.
fn allowed() -> bool {
    std::env::var("HORIZON_LOW_LATENCY").ok().as_deref() != Some("0")
}

/// Opens the device with the driver's low latency extension (and HDR metadata's, as
/// `open_vulkan_device`), where the GPU offers one. None leaves opening to the caller.
pub fn open_device(
    adapter: &wgpu::Adapter,
    desc: &wgpu::DeviceDescriptor<'_>,
) -> Option<Result<(wgpu::Device, wgpu::Queue), wgpu::RequestDeviceError>> {
    if !allowed() {
        return None;
    }
    let mut ids = vk::PhysicalDevicePresentIdFeaturesKHR::default();
    let mut lag = amd::Features {
        s_type: amd::FEATURES,
        p_next: std::ptr::null_mut(),
        anti_lag: vk::FALSE,
    };
    let open = {
        // Safety: only read and opened from here; dropped before wgpu takes it back.
        let hal = unsafe { adapter.as_hal::<Vulkan>() }?;
        let instance = hal.shared_instance().raw_instance();
        let gpu = hal.raw_physical_device();
        // Safety: the adapter's own physical device on its own instance.
        let offered = unsafe { instance.enumerate_device_extension_properties(gpu) }.ok()?;
        let offers = |name: &CStr| {
            offered
                .iter()
                .any(|e| e.extension_name_as_c_str() == Ok(name))
        };
        let nvidia = offers(ash::nv::low_latency2::NAME);
        let mut amd = offers(ANTI_LAG);
        if !nvidia && !amd {
            return None;
        }
        let mut ids_offered = offers(ash::khr::present_id::NAME);
        let mut features = vk::PhysicalDeviceFeatures2::default();
        if ids_offered {
            features = features.push_next(&mut ids);
        }
        if amd {
            lag.p_next = features.p_next;
            features.p_next = (&raw mut lag).cast();
        }
        // Safety: a chain of live structs whose extensions the GPU offers.
        unsafe { instance.get_physical_device_features2(gpu, &mut features) };
        amd &= lag.anti_lag == vk::TRUE;
        ids_offered &= ids.present_id == vk::TRUE;
        if !nvidia && !amd {
            return None;
        }
        ids.p_next = std::ptr::null_mut();
        lag.p_next = std::ptr::null_mut();
        let hdr = offers(ash::ext::hdr_metadata::NAME);
        let (ids, lag) = (&raw mut ids, &raw mut lag);
        // Safety: what wgpu's own request_device does, with extensions the GPU offers and their
        // features in front of the chain; the structs outlive the call.
        unsafe {
            hal.open_with_callback(
                desc.required_features,
                &desc.required_limits,
                &desc.memory_hints,
                Some(Box::new(
                    move |args: wgpu::hal::vulkan::CreateDeviceCallbackArgs| {
                        let mut add = |wanted: bool, name: &'static CStr| {
                            if wanted && !args.extensions.contains(&name) {
                                args.extensions.push(name);
                            }
                        };
                        add(hdr, ash::ext::hdr_metadata::NAME);
                        add(nvidia, ash::nv::low_latency2::NAME);
                        add(!nvidia && amd, ANTI_LAG);
                        add(ids_offered, ash::khr::present_id::NAME);
                        if ids_offered {
                            (*ids).p_next = args.create_info.p_next.cast_mut();
                            args.create_info.p_next = ids.cast_const().cast();
                        }
                        if !nvidia && amd {
                            (*lag).p_next = args.create_info.p_next.cast_mut();
                            args.create_info.p_next = lag.cast_const().cast();
                        }
                    },
                )),
            )
        }
    };
    match open {
        // Safety: opened from this adapter with exactly `desc`'s features.
        Ok(open) => Some(unsafe { adapter.create_device_from_hal(open, desc) }),
        Err(error) => {
            log::warn!("Low latency: the device did not open with the driver's mode ({error})");
            None
        }
    }
}

/// To be called right before `surface` is configured on `device`: NVIDIA's mode has to be
/// offered to each new swapchain.
pub fn before_configure(device: &wgpu::Device, surface: &wgpu::Surface<'_>) {
    if !has(device, ash::nv::low_latency2::NAME) {
        return;
    }
    // Safety: read-only access to handles wgpu keeps alive while the guard lives.
    let Some(hal) = (unsafe { surface.as_hal::<Vulkan>() }) else {
        return;
    };
    // Safety: the handle is not kept.
    if unsafe { hal.raw_native_handle() }.is_none() {
        return;
    }
    // Left alive for good: a configuration that fails early reads it later, or never. Windows are
    // configured rarely and this is 24 bytes.
    let info = Box::leak(Box::new(
        vk::SwapchainLatencyCreateInfoNV::default().latency_mode_enable(true),
    ));
    // Safety: a struct for this call whose extension is on, valid from now on.
    unsafe { hal.set_next_swapchain_create_chain((&raw mut *info).cast()) };
}

fn has(device: &wgpu::Device, name: &CStr) -> bool {
    // Safety: read-only access while `device` is alive.
    unsafe { device.as_hal::<Vulkan>() }
        .is_some_and(|hal| hal.enabled_device_extensions().contains(&name))
}

fn swapchain(surface: &wgpu::Surface<'_>) -> Option<vk::SwapchainKHR> {
    // Safety: read-only access to a handle wgpu keeps alive while the guard lives.
    unsafe { surface.as_hal::<Vulkan>() }?.raw_native_swapchain()
}

enum Driver {
    Nvidia {
        calls: ash::nv::low_latency2::Device,
        /// Signalled by the driver when a frame may begin.
        woken: vk::Semaphore,
        /// Whether presents are numbered (`VK_KHR_present_id`).
        numbered: bool,
    },
    Amd(amd::Update),
}

/// A frame's number, and the structs that say it to the driver as it is submitted and presented.
struct Slot {
    id: u64,
    present: vk::PresentIdKHR<'static>,
    submit: vk::LatencySubmissionPresentIdNV<'static>,
}

struct Shared {
    /// Keeps the Vulkan device alive for the calls and the semaphore.
    device: wgpu::Device,
    raw: ash::Device,
    driver: Driver,
    slots: Mutex<Box<[Slot; SLOTS]>>,
}

impl Shared {
    fn slots(&self) -> MutexGuard<'_, Box<[Slot; SLOTS]>> {
        self.slots.lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn mark(&self, swapchain: vk::SwapchainKHR, id: u64, marker: vk::LatencyMarkerNV) {
        if let Driver::Nvidia { calls, .. } = &self.driver {
            let info = vk::SetLatencyMarkerInfoNV::default()
                .present_id(id)
                .marker(marker);
            // Safety: a live swapchain of this device.
            unsafe { calls.set_latency_marker(swapchain, &info) };
        }
    }
    fn anti_lag(&self, mode: i32, max_fps: u32, stage: i32, frame_index: u64) {
        if let Driver::Amd(update) = &self.driver {
            let presentation = amd::Presentation {
                s_type: amd::PRESENTATION,
                p_next: std::ptr::null_mut(),
                stage,
                frame_index,
            };
            let data = amd::Data {
                s_type: amd::DATA,
                p_next: std::ptr::null(),
                mode,
                max_fps,
                presentation: match mode {
                    amd::MODE_ON => &raw const presentation,
                    _ => std::ptr::null(),
                },
            };
            // Safety: this device's own call, with structs that outlive it.
            unsafe { update(self.raw.handle(), &raw const data) };
        }
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        if let Driver::Nvidia { woken, .. } = &self.driver {
            let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
            // Safety: made on this device, which `device` keeps alive, and nothing waits for it.
            unsafe { self.raw.destroy_semaphore(*woken, None) };
        }
    }
}

/// How the driver is asked to hold frames back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mode {
    /// Keep the GPU at its full clock.
    pub boost: bool,
    /// The frame rate to hold too, 0 for any.
    pub limit: u32,
}

/// The driver's low latency mode on one device.
pub struct LowLatency {
    shared: Arc<Shared>,
    /// The mode and swapchain the driver was last told.
    told: Option<(Mode, vk::SwapchainKHR)>,
    frame: u64,
    presented: u64,
    sleeps: u64,
}

impl LowLatency {
    /// None where the device was opened without a driver's mode.
    pub fn new(device: &wgpu::Device) -> Option<Self> {
        let nvidia = has(device, ash::nv::low_latency2::NAME);
        if !nvidia && !has(device, ANTI_LAG) {
            return None;
        }
        // Safety: read-only access to handles `device` keeps alive.
        let hal = unsafe { device.as_hal::<Vulkan>() }?;
        let raw = hal.raw_device().clone();
        let instance = hal.shared_instance().raw_instance();
        let driver = if nvidia {
            let mut kind =
                vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE);
            let info = vk::SemaphoreCreateInfo::default().push_next(&mut kind);
            // Safety: a timeline semaphore on a live device; the extension needs them.
            let woken = unsafe { raw.create_semaphore(&info, None) }.ok()?;
            Driver::Nvidia {
                calls: ash::nv::low_latency2::Device::new(instance, &raw),
                woken,
                numbered: hal
                    .enabled_device_extensions()
                    .contains(&ash::khr::present_id::NAME),
            }
        } else {
            // Safety: asked of the device the extension is on for; the name's own signature.
            let call = unsafe {
                instance.get_device_proc_addr(raw.handle(), c"vkAntiLagUpdateAMD".as_ptr())
            }?;
            // Safety: as above.
            Driver::Amd(unsafe {
                std::mem::transmute::<unsafe extern "system" fn(), amd::Update>(call)
            })
        };
        drop(hal);
        let slots = Box::new(std::array::from_fn(|_| Slot {
            id: 0,
            present: Default::default(),
            submit: Default::default(),
        }));
        Some(Self {
            shared: Arc::new(Shared {
                device: device.clone(),
                raw,
                driver,
                slots: Mutex::new(slots),
            }),
            told: None,
            frame: 0,
            presented: 0,
            sleeps: 0,
        })
    }

    /// The driver's name for its mode.
    pub fn name(&self) -> &'static str {
        match self.shared.driver {
            Driver::Nvidia { .. } => "NVIDIA's low latency mode",
            Driver::Amd(_) => "AMD Anti-Lag 2",
        }
    }

    /// The window was configured again: its new swapchain knows nothing yet.
    pub fn configured(&mut self) {
        self.told = None;
        self.presented = self.frame;
    }

    /// Waits until a new frame should begin, right before the mouse and keys are read. Whether
    /// the driver held it back: only after a frame that was shown through [`frame`](Self::frame).
    pub fn begin(&mut self, surface: &wgpu::Surface<'_>, mode: Mode) -> bool {
        if self.presented != self.frame {
            return false;
        }
        let Some(swapchain) = swapchain(surface) else {
            return false;
        };
        self.tell(swapchain, mode);
        let shared = &*self.shared;
        if let Driver::Nvidia { calls, woken, .. } = &shared.driver {
            let value = self.sleeps + 1;
            let info = vk::LatencySleepInfoNV::default()
                .signal_semaphore(*woken)
                .value(value);
            // Safety: a live swapchain and semaphore of this device; each value is used once.
            if unsafe { calls.latency_sleep(swapchain, &info) }.is_err() {
                return false;
            }
            self.sleeps = value;
            let (semaphores, values) = ([*woken], [value]);
            let wait = vk::SemaphoreWaitInfo::default()
                .semaphores(&semaphores)
                .values(&values);
            // Safety: as above. A second at most, so a driver that forgets a frame stops nothing.
            let _ = unsafe { shared.raw.wait_semaphores(&wait, 1_000_000_000) };
        }
        self.frame += 1;
        shared.mark(swapchain, self.frame, vk::LatencyMarkerNV::SIMULATION_START);
        shared.mark(swapchain, self.frame, vk::LatencyMarkerNV::INPUT_SAMPLE);
        shared.anti_lag(amd::MODE_ON, mode.limit, amd::STAGE_INPUT, self.frame);
        true
    }

    fn tell(&mut self, swapchain: vk::SwapchainKHR, mode: Mode) {
        if self.told == Some((mode, swapchain)) {
            return;
        }
        self.told = Some((mode, swapchain));
        if let Driver::Nvidia { calls, .. } = &self.shared.driver {
            let info = vk::LatencySleepModeInfoNV::default()
                .low_latency_mode(true)
                .low_latency_boost(mode.boost)
                .minimum_interval_us(1_000_000_u32.checked_div(mode.limit).unwrap_or(0));
            // Safety: a live swapchain of this device.
            if let Err(error) = unsafe { calls.set_latency_sleep_mode(swapchain, Some(&info)) } {
                log::warn!("Low latency: the driver refused its mode ({error})");
            }
        }
    }

    /// Frames begin whenever they like again.
    pub fn stop(&mut self, surface: &wgpu::Surface<'_>) {
        let Some((_, told)) = self.told.take() else {
            return;
        };
        self.presented = self.frame;
        if let Driver::Nvidia { calls, .. } = &self.shared.driver
            && swapchain(surface) == Some(told)
        {
            // No mode at all means the same by Vulkan's rules, and NVIDIA's driver crashes on it.
            let off = vk::LatencySleepModeInfoNV::default();
            // Safety: a live swapchain of this device.
            let _ = unsafe { calls.set_latency_sleep_mode(told, Some(&off)) };
        }
        (self.shared).anti_lag(amd::MODE_OFF, 0, amd::STAGE_INPUT, self.frame);
    }

    /// The game is done with the frame's own work and starts to draw it.
    pub fn drawing(&self, surface: &wgpu::Surface<'_>) {
        if self.told.is_some()
            && self.presented != self.frame
            && let Some(swapchain) = swapchain(surface)
        {
            use vk::LatencyMarkerNV as Mark;
            (self.shared).mark(swapchain, self.frame, Mark::SIMULATION_END);
            (self.shared).mark(swapchain, self.frame, Mark::RENDERSUBMIT_START);
        }
    }

    /// The frame about to be submitted and presented to `surface`, which nothing else is being
    /// presented to; None while the mode is off.
    pub fn frame(&mut self, surface: &wgpu::Surface<'_>) -> Option<Frame> {
        let (mode, _) = self.told?;
        let swapchain = swapchain(surface)?;
        if self.presented == self.frame {
            self.frame += 1;
        }
        let id = self.frame;
        self.presented = id;
        if let Driver::Nvidia { numbered: true, .. } = self.shared.driver {
            let mut slots = self.shared.slots();
            let slot = &mut slots[(id % SLOTS as u64) as usize];
            slot.id = id;
            slot.present = vk::PresentIdKHR {
                swapchain_count: 1,
                p_present_ids: &raw const slot.id,
                ..Default::default()
            };
            let chain = (&raw mut slot.present).cast();
            // Safety: read-only access to a surface wgpu keeps alive.
            if let Some(hal) = unsafe { surface.as_hal::<Vulkan>() } {
                // Safety: the extension is on, and the slot outlives the presentation: it is
                // written again only `SLOTS` frames later.
                unsafe { hal.set_next_present_chain(chain) };
            }
        }
        Some(Frame {
            shared: self.shared.clone(),
            swapchain,
            limit: mode.limit,
            id,
        })
    }
}

/// A frame on its way to the screen, on whichever thread submits it.
pub struct Frame {
    shared: Arc<Shared>,
    swapchain: vk::SwapchainKHR,
    limit: u32,
    id: u64,
}

impl Frame {
    /// Right before the frame's commands are submitted to `queue`.
    pub fn submitting(&self, queue: &wgpu::Queue) {
        if !matches!(self.shared.driver, Driver::Nvidia { .. }) {
            return;
        }
        let mut slots = self.shared.slots();
        let slot = &mut slots[(self.id % SLOTS as u64) as usize];
        slot.submit = vk::LatencySubmissionPresentIdNV::default().present_id(self.id);
        let chain: *mut c_void = (&raw mut slot.submit).cast();
        // Safety: read-only access to a queue wgpu keeps alive.
        if let Some(hal) = unsafe { queue.as_hal::<Vulkan>() } {
            // Safety: the extension is on, and the slot outlives the submission.
            unsafe { hal.set_next_submit_chain(chain) };
        }
    }
    /// Right before the frame is presented.
    pub fn presenting(&self) {
        use vk::LatencyMarkerNV as Mark;
        (self.shared).mark(self.swapchain, self.id, Mark::RENDERSUBMIT_END);
        (self.shared).mark(self.swapchain, self.id, Mark::PRESENT_START);
        (self.shared).anti_lag(amd::MODE_ON, self.limit, amd::STAGE_PRESENT, self.id);
    }
    /// Right after it was.
    pub fn presented(self) {
        (self.shared).mark(self.swapchain, self.id, vk::LatencyMarkerNV::PRESENT_END);
    }
}
