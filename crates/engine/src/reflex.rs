//! NVIDIA Reflex: frames start as late as possible, so that what is on the screen answers sooner to the mouse.
//!
//! The driver does the timing (`VK_NV_low_latency2`). It has to know about it when the connection to the
//! graphics card and the chain of window pictures are made, and be told with each picture which frame it is.
//! wgpu has no way to say so, so this stands between wgpu and the driver for those three calls, and only adds to them.
//! On other graphics cards nothing is added and nothing changes.

use ash::vk::{self, Handle};
use serde::{Deserialize, Serialize};
use std::ffi::{CStr, c_char};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reflex {
    Off,
    #[default]
    On,
    /// Also keeps the graphics card at full speed, at the cost of power.
    Boost,
}

impl Reflex {
    pub const ALL: [Self; 3] = [Self::Off, Self::On, Self::Boost];
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::On => "On",
            Self::Boost => "On + boost",
        }
    }
    pub fn parse(name: &str) -> Result<Self, String> {
        serde_json::from_value(name.into())
            .map_err(|_| format!("there is no Reflex setting \"{name}\". Use off, on or boost"))
    }
}

static INSTANCE_PROC: OnceLock<vk::PFN_vkGetInstanceProcAddr> = OnceLock::new();
static DEVICE_PROC: OnceLock<vk::PFN_vkGetDeviceProcAddr> = OnceLock::new();
static CREATE_DEVICE: OnceLock<vk::PFN_vkCreateDevice> = OnceLock::new();
static CREATE_SWAPCHAIN: OnceLock<vk::PFN_vkCreateSwapchainKHR> = OnceLock::new();
static PRESENT: OnceLock<vk::PFN_vkQueuePresentKHR> = OnceLock::new();
static INSTANCE: AtomicU64 = AtomicU64::new(0);
static READY: AtomicBool = AtomicBool::new(false);
static SWAPCHAIN: AtomicU64 = AtomicU64::new(0);
static FRAME: AtomicU64 = AtomicU64::new(1);

/// Load a function and keep the real one. Names and types belong together.
macro_rules! stand_in {
    ($real:expr, $keep:ident, $ours:expr, $ty:ty) => {{
        let Some(real) = $real else { return None };
        let _ = $keep.set(unsafe { std::mem::transmute::<unsafe extern "system" fn(), $ty>(real) });
        let ours: $ty = $ours;
        Some(unsafe { std::mem::transmute::<$ty, unsafe extern "system" fn()>(ours) })
    }};
}

unsafe extern "system" fn instance_proc(
    instance: vk::Instance,
    name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    let real = unsafe { INSTANCE_PROC.get()?(instance, name) };
    if !instance.is_null() {
        INSTANCE.store(instance.as_raw(), Relaxed);
    }
    match unsafe { CStr::from_ptr(name) }.to_bytes() {
        b"vkGetDeviceProcAddr" => {
            stand_in!(real, DEVICE_PROC, device_proc, vk::PFN_vkGetDeviceProcAddr)
        }
        b"vkCreateDevice" => stand_in!(real, CREATE_DEVICE, create_device, vk::PFN_vkCreateDevice),
        _ => real,
    }
}

unsafe extern "system" fn device_proc(
    device: vk::Device,
    name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    let real = unsafe { DEVICE_PROC.get()?(device, name) };
    if !READY.load(Relaxed) {
        return real;
    }
    match unsafe { CStr::from_ptr(name) }.to_bytes() {
        b"vkCreateSwapchainKHR" => stand_in!(
            real,
            CREATE_SWAPCHAIN,
            create_swapchain,
            vk::PFN_vkCreateSwapchainKHR
        ),
        b"vkQueuePresentKHR" => stand_in!(real, PRESENT, present, vk::PFN_vkQueuePresentKHR),
        _ => real,
    }
}

const NEEDED: [&CStr; 2] = [ash::nv::low_latency2::NAME, ash::khr::present_id::NAME];

/// What the driver of this card can add.
unsafe fn extensions(card: vk::PhysicalDevice) -> Option<Vec<vk::ExtensionProperties>> {
    let instance = vk::Instance::from_raw(INSTANCE.load(Relaxed));
    let f = unsafe {
        INSTANCE_PROC.get()?(instance, c"vkEnumerateDeviceExtensionProperties".as_ptr())?
    };
    let list = unsafe {
        std::mem::transmute::<
            unsafe extern "system" fn(),
            vk::PFN_vkEnumerateDeviceExtensionProperties,
        >(f)
    };
    let mut count = 0;
    unsafe { list(card, std::ptr::null(), &mut count, std::ptr::null_mut()) }
        .result()
        .ok()?;
    let mut all = vec![vk::ExtensionProperties::default(); count as usize];
    unsafe { list(card, std::ptr::null(), &mut count, all.as_mut_ptr()) }
        .result()
        .ok()?;
    Some(all)
}

unsafe extern "system" fn create_device(
    card: vk::PhysicalDevice,
    info: *const vk::DeviceCreateInfo<'_>,
    memory: *const vk::AllocationCallbacks<'_>,
    out: *mut vk::Device,
) -> vk::Result {
    let Some(real) = CREATE_DEVICE.get() else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    let there = unsafe { extensions(card) }.unwrap_or_default();
    let has = |all: &[&CStr]| {
        all.iter()
            .all(|n| there.iter().any(|e| e.extension_name_as_c_str() == Ok(n)))
    };
    let reflex = has(&NEEDED);
    let dlss = crate::dlss::device_extensions(vk::Instance::from_raw(INSTANCE.load(Relaxed)), card)
        .filter(|n| has(n));
    // With everything, then with less, should the driver not like it.
    for (reflex, dlss) in [(reflex, dlss.as_deref()), (reflex, None)] {
        if !reflex && dlss.is_none() {
            continue;
        }
        let mut more = unsafe { *info };
        let mut names = match more.enabled_extension_count {
            0 => vec![],
            n => unsafe { std::slice::from_raw_parts(more.pp_enabled_extension_names, n as usize) }
                .to_vec(),
        };
        for n in NEEDED
            .iter()
            .filter(|_| reflex)
            .chain(dlss.unwrap_or_default())
        {
            if !names.iter().any(|e| unsafe { CStr::from_ptr(*e) } == *n) {
                names.push(n.as_ptr());
            }
        }
        let mut ids = vk::PhysicalDevicePresentIdFeaturesKHR::default().present_id(true);
        if reflex {
            ids.p_next = more.p_next.cast_mut();
            more.p_next = (&raw const ids).cast();
        }
        more.enabled_extension_count = names.len() as u32;
        more.pp_enabled_extension_names = names.as_ptr();
        let result = unsafe { real(card, &more, memory, out) };
        if result == vk::Result::SUCCESS {
            READY.store(reflex, Relaxed);
            crate::dlss::started(dlss.is_some());
            return result;
        }
    }
    unsafe { real(card, info, memory, out) }
}

unsafe extern "system" fn create_swapchain(
    device: vk::Device,
    info: *const vk::SwapchainCreateInfoKHR<'_>,
    memory: *const vk::AllocationCallbacks<'_>,
    out: *mut vk::SwapchainKHR,
) -> vk::Result {
    let Some(real) = CREATE_SWAPCHAIN.get() else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    let mut more = unsafe { *info };
    let mut latency = vk::SwapchainLatencyCreateInfoNV::default().latency_mode_enable(true);
    latency.p_next = more.p_next;
    more.p_next = (&raw const latency).cast();
    let result = unsafe { real(device, &more, memory, out) };
    SWAPCHAIN.store(
        if result == vk::Result::SUCCESS {
            unsafe { *out }.as_raw()
        } else {
            0
        },
        Relaxed,
    );
    result
}

unsafe extern "system" fn present(
    queue: vk::Queue,
    info: *const vk::PresentInfoKHR<'_>,
) -> vk::Result {
    let Some(real) = PRESENT.get() else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    let mut more = unsafe { *info };
    // One window, so one number.
    let id = [FRAME.load(Relaxed)];
    let mut ids = vk::PresentIdKHR::default().present_ids(&id);
    ids.p_next = more.p_next;
    if more.swapchain_count == 1 {
        more.p_next = (&raw const ids).cast();
    }
    unsafe { real(queue, &more) }
}

/// Start Vulkan with room for Reflex and DLSS. None when that doesn't work, then wgpu starts it in its own way.
pub fn instance() -> Option<wgpu::Instance> {
    use wgpu::hal::vulkan;
    let flags = wgpu::InstanceFlags::empty();
    // SAFETY: the library stays loaded until the program ends, and every stand-in passes on what it was given.
    unsafe {
        let library: &'static ash::Entry = Box::leak(Box::new(ash::Entry::load().ok()?));
        let _ = INSTANCE_PROC.set(library.static_fn().get_instance_proc_addr);
        let entry = ash::Entry::from_static_fn(ash::StaticFn {
            get_instance_proc_addr: instance_proc,
        });
        let version = entry.try_enumerate_instance_version().ok()??;
        if version < vk::API_VERSION_1_3 {
            return None;
        }
        let mut extensions = vulkan::Instance::desired_extensions(&entry, version, flags).ok()?;
        for n in crate::dlss::instance_extensions(&entry) {
            if !extensions.contains(&n) {
                extensions.push(n);
            }
        }
        let names: Vec<_> = extensions.iter().map(|e| e.as_ptr()).collect();
        let app = vk::ApplicationInfo::default()
            .application_name(c"railshot")
            .engine_name(c"railshot")
            .api_version(vk::API_VERSION_1_3);
        let raw = entry
            .create_instance(
                &vk::InstanceCreateInfo::default()
                    .application_info(&app)
                    .enabled_extension_names(&names),
                None,
            )
            .ok()?;
        let optimus = entry
            .enumerate_instance_layer_properties()
            .ok()?
            .iter()
            .any(|l| l.layer_name_as_c_str() == Ok(c"VK_LAYER_NV_optimus"));
        let hal = vulkan::Instance::from_raw(
            entry,
            raw,
            version,
            0,
            None,
            extensions,
            flags,
            Default::default(),
            optimus,
            None,
        )
        .ok()?;
        Some(wgpu::Instance::from_hal::<wgpu::hal::api::Vulkan>(hal))
    }
}

/// How long the parts of a frame take, on average over the last frames, in milliseconds.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Delay {
    /// From reading the mouse and keys until the graphics card has finished the picture.
    pub input_to_picture_ms: f32,
    /// How much of that the picture waited in line for the graphics card.
    pub waiting_in_line_ms: f32,
}

pub struct Timing {
    calls: ash::nv::low_latency2::Device,
    device: ash::Device,
    semaphore: vk::Semaphore,
    count: u64,
    /// The chain of pictures that has been told about the mode, and the mode.
    told: (u64, Reflex),
    pub mode: Reflex,
}

impl Timing {
    /// None when this graphics card has no Reflex.
    pub fn new(device: &wgpu::Device, mode: Reflex) -> Option<Self> {
        if !READY.load(Relaxed) {
            return None;
        }
        // SAFETY: only used to load functions of extensions that were turned on for this device.
        unsafe {
            let hal = device.as_hal::<wgpu::hal::api::Vulkan>()?;
            let raw = hal.raw_device().clone();
            let calls =
                ash::nv::low_latency2::Device::new(hal.shared_instance().raw_instance(), &raw);
            let mut kind =
                vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE);
            let semaphore = raw
                .create_semaphore(
                    &vk::SemaphoreCreateInfo::default().push_next(&mut kind),
                    None,
                )
                .ok()?;
            Some(Self {
                calls,
                device: raw,
                semaphore,
                count: 0,
                told: (0, Reflex::Off),
                mode,
            })
        }
    }

    fn mark(&self, marker: vk::LatencyMarkerNV) {
        let chain = SWAPCHAIN.load(Relaxed);
        if chain != 0 {
            let info = vk::SetLatencyMarkerInfoNV::default()
                .present_id(FRAME.load(Relaxed))
                .marker(marker);
            // SAFETY: the window's chain of pictures is alive while frames are drawn to it.
            unsafe {
                self.calls
                    .set_latency_marker(vk::SwapchainKHR::from_raw(chain), &info)
            };
        }
    }

    /// Wait for the best moment to start the next frame. Comes right before the mouse and keys are read.
    pub fn sleep(&mut self) {
        FRAME.fetch_add(1, Relaxed);
        let chain = SWAPCHAIN.load(Relaxed);
        if chain == 0 {
            return;
        }
        let swapchain = vk::SwapchainKHR::from_raw(chain);
        // SAFETY: as above. The semaphore belongs to this device.
        unsafe {
            if self.told != (chain, self.mode) {
                let info = vk::LatencySleepModeInfoNV::default()
                    .low_latency_mode(self.mode != Reflex::Off)
                    .low_latency_boost(self.mode == Reflex::Boost);
                if self
                    .calls
                    .set_latency_sleep_mode(swapchain, Some(&info))
                    .is_err()
                {
                    return;
                }
                self.told = (chain, self.mode);
            }
            if self.mode != Reflex::Off {
                self.count += 1;
                let info = vk::LatencySleepInfoNV::default()
                    .signal_semaphore(self.semaphore)
                    .value(self.count);
                if self.calls.latency_sleep(swapchain, &info).is_ok() {
                    let (all, values) = ([self.semaphore], [self.count]);
                    let wait = vk::SemaphoreWaitInfo::default()
                        .semaphores(&all)
                        .values(&values);
                    // Never longer than a slow frame, whatever the driver does.
                    let _ = self.device.wait_semaphores(&wait, 100_000_000);
                }
            }
        }
        self.mark(vk::LatencyMarkerNV::SIMULATION_START);
    }

    pub fn input_read(&self) {
        self.mark(vk::LatencyMarkerNV::INPUT_SAMPLE);
    }
    pub fn drawing(&self) {
        self.mark(vk::LatencyMarkerNV::SIMULATION_END);
        self.mark(vk::LatencyMarkerNV::RENDERSUBMIT_START);
    }
    pub fn showing(&self) {
        self.mark(vk::LatencyMarkerNV::RENDERSUBMIT_END);
        self.mark(vk::LatencyMarkerNV::PRESENT_START);
    }
    pub fn shown(&self) {
        self.mark(vk::LatencyMarkerNV::PRESENT_END);
    }

    /// What the driver measured over the last frames.
    pub fn delay(&self) -> Option<Delay> {
        let chain = SWAPCHAIN.load(Relaxed);
        if chain == 0 {
            return None;
        }
        let mut reports = [vk::LatencyTimingsFrameReportNV::default(); 64];
        let mut info = vk::GetLatencyMarkerInfoNV::default().timings(&mut reports);
        // SAFETY: as above.
        unsafe {
            self.calls
                .get_latency_timings(vk::SwapchainKHR::from_raw(chain), &mut info)
        };
        let whole: Vec<_> = reports
            .iter()
            .filter(|r| {
                r.input_sample_time_us > 0 && r.gpu_render_end_time_us > r.input_sample_time_us
            })
            .collect();
        let mean = |f: &dyn Fn(&vk::LatencyTimingsFrameReportNV) -> u64| {
            whole.iter().map(|r| f(r) as f32).sum::<f32>() / whole.len() as f32 / 1000.0
        };
        (!whole.is_empty()).then(|| Delay {
            input_to_picture_ms: mean(&|r| r.gpu_render_end_time_us - r.input_sample_time_us),
            waiting_in_line_ms: mean(&|r| {
                r.gpu_render_start_time_us
                    .saturating_sub(r.render_submit_start_time_us)
            }),
        })
    }
}

impl Drop for Timing {
    fn drop(&mut self) {
        // SAFETY: nothing waits for it any more. The device is still alive, as the renderer drops this first.
        unsafe { self.device.destroy_semaphore(self.semaphore, None) };
    }
}
