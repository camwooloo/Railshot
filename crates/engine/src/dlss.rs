//! NVIDIA DLSS: a large picture out of small ones, worked out by a network that NVIDIA trained.
//!
//! NVIDIA's part can't be in this repository, so DLSS is only in builds made with the `dlss` feature, from a copy of the
//! DLSS SDK that the person downloaded. Every other build has the empty half of this file and is the same as before.
//! It runs on RTX cards, with Vulkan. Everywhere else the engine's own upscaling takes over.

#[cfg(feature = "dlss")]
pub use with::*;
#[cfg(not(feature = "dlss"))]
pub use without::*;

/// What one frame gives to DLSS.
#[cfg_attr(not(feature = "dlss"), expect(dead_code))]
pub struct Frame<'a> {
    pub color: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    /// How far each pixel was from here in the last frame, as a part of the picture.
    pub motion: &'a wgpu::TextureView,
    /// One pixel with the brightness of the camera.
    pub exposure: &'a wgpu::TextureView,
    pub output: &'a wgpu::TextureView,
    /// How far the scene is shifted in this frame, in small pixels.
    pub jitter: [f32; 2],
    /// There is no earlier picture to use.
    pub fresh: bool,
}

/// DLSS on its way. NVIDIA's library checks and loads all of its parts first, which takes seconds, so another thread waits for it.
pub struct Starting(Option<std::thread::JoinHandle<Result<Dlss, String>>>);

impl Starting {
    pub fn new(device: &wgpu::Device) -> Self {
        let device = device.clone();
        Self(Some(std::thread::spawn(move || Dlss::new(&device))))
    }
    /// What came of it. None while it is still on its way, unless the caller would rather wait.
    pub fn done(&mut self, wait: bool) -> Option<Result<Dlss, String>> {
        let there = self.0.take_if(|t| wait || t.is_finished())?;
        Some(
            there
                .join()
                .unwrap_or_else(|_| Err("DLSS broke while it started".into())),
        )
    }
}

impl Drop for Starting {
    fn drop(&mut self) {
        // It must not be in the middle of something when the program ends.
        drop(self.done(true));
    }
}

#[cfg(not(feature = "dlss"))]
mod without {
    use crate::render::Upscale;

    pub const BUILT_IN: bool = false;

    /// Never made in this build.
    pub enum Dlss {}

    impl Dlss {
        pub fn new(_: &wgpu::Device) -> Result<Self, String> {
            Err("this build has no DLSS".into())
        }
        pub fn prepare(
            &mut self,
            _: &wgpu::Queue,
            _: (u32, u32),
            _: (u32, u32),
            _: Upscale,
        ) -> Result<(), String> {
            match *self {}
        }
        pub fn draw(
            &mut self,
            _: &mut wgpu::CommandEncoder,
            _: super::Frame,
        ) -> Result<wgpu::CommandBuffer, String> {
            match *self {}
        }
    }

    pub fn possible() -> bool {
        false
    }
    pub fn instance_extensions(_: &ash::Entry) -> Vec<&'static std::ffi::CStr> {
        vec![]
    }
    pub fn device_extensions(
        _: ash::vk::Instance,
        _: ash::vk::PhysicalDevice,
    ) -> Option<Vec<&'static std::ffi::CStr>> {
        None
    }
    pub fn started(_: bool) {}
}

#[cfg(feature = "dlss")]
mod with {
    use super::Frame;
    use crate::render::Upscale;
    use ash::vk::{self, Handle};
    use std::ffi::{CStr, c_char, c_int, c_uint, c_void};
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    use wgpu::hal::api::Vulkan;

    pub const BUILT_IN: bool = true;

    /// Tells NVIDIA's driver which engine this is. It isn't tied to a person or a computer.
    const PROJECT: &CStr = c"5d0e1c52-7a8f-4b0e-9f3c-7261696c7368";
    const VERSION: c_int = 0x15;
    const SUPER_RESOLUTION: c_int = 1;

    // The names and layouts of NVIDIA's functions, as in nvsdk_ngx_vk.h, nvsdk_ngx_defs.h and nvsdk_ngx_defs_vk.h of SDK 310.7.
    #[repr(C)]
    struct Paths {
        list: *const *const u16,
        count: c_uint,
    }
    #[repr(C)]
    struct Logging {
        callback: *const c_void,
        level: c_int,
        only_callback: bool,
    }
    #[repr(C)]
    struct Common {
        paths: Paths,
        internal: *mut c_void,
        logging: Logging,
    }
    #[repr(C)]
    struct Discovery {
        version: c_int,
        feature: c_int,
        // The identifier: its kind, then the project with its engine.
        kind: c_int,
        project: *const c_char,
        engine: c_int,
        engine_version: *const c_char,
        data: *const u16,
        common: *const Common,
    }
    #[repr(C)]
    struct Image {
        view: vk::ImageView,
        image: vk::Image,
        range: vk::ImageSubresourceRange,
        format: vk::Format,
        width: c_uint,
        height: c_uint,
        kind: c_int,
        writable: bool,
    }
    #[repr(C)]
    struct Parameters([u8; 0]);
    #[repr(C)]
    struct Feature([u8; 0]);

    unsafe extern "C" {
        fn NVSDK_NGX_VULKAN_Init_with_ProjectID(
            project: *const c_char,
            engine: c_int,
            engine_version: *const c_char,
            data: *const u16,
            instance: vk::Instance,
            card: vk::PhysicalDevice,
            device: vk::Device,
            instance_proc: vk::PFN_vkGetInstanceProcAddr,
            device_proc: vk::PFN_vkGetDeviceProcAddr,
            common: *const Common,
            version: c_int,
        ) -> u32;
        fn NVSDK_NGX_VULKAN_GetFeatureInstanceExtensionRequirements(
            info: *const Discovery,
            count: *mut u32,
            list: *mut *mut vk::ExtensionProperties,
        ) -> u32;
        fn NVSDK_NGX_VULKAN_GetFeatureDeviceExtensionRequirements(
            instance: vk::Instance,
            card: vk::PhysicalDevice,
            info: *const Discovery,
            count: *mut u32,
            list: *mut *mut vk::ExtensionProperties,
        ) -> u32;
        fn NVSDK_NGX_VULKAN_GetCapabilityParameters(out: *mut *mut Parameters) -> u32;
        fn NVSDK_NGX_VULKAN_DestroyParameters(parameters: *mut Parameters) -> u32;
        fn NVSDK_NGX_VULKAN_CreateFeature1(
            device: vk::Device,
            commands: vk::CommandBuffer,
            feature: c_int,
            parameters: *mut Parameters,
            out: *mut *mut Feature,
        ) -> u32;
        fn NVSDK_NGX_VULKAN_EvaluateFeature_C(
            commands: vk::CommandBuffer,
            feature: *const Feature,
            parameters: *const Parameters,
            progress: *const c_void,
        ) -> u32;
        fn NVSDK_NGX_VULKAN_ReleaseFeature(feature: *mut Feature) -> u32;
        fn NVSDK_NGX_VULKAN_Shutdown1(device: vk::Device) -> u32;
        fn NVSDK_NGX_Parameter_SetUI(
            parameters: *mut Parameters,
            name: *const c_char,
            value: c_uint,
        );
        fn NVSDK_NGX_Parameter_SetI(parameters: *mut Parameters, name: *const c_char, value: c_int);
        fn NVSDK_NGX_Parameter_SetF(parameters: *mut Parameters, name: *const c_char, value: f32);
        fn NVSDK_NGX_Parameter_SetVoidPointer(
            parameters: *mut Parameters,
            name: *const c_char,
            value: *mut c_void,
        );
        fn NVSDK_NGX_Parameter_GetI(
            parameters: *mut Parameters,
            name: *const c_char,
            value: *mut c_int,
        ) -> u32;
    }

    static POSSIBLE: AtomicBool = AtomicBool::new(false);

    /// Whether the connection to the graphics card was made with what DLSS needs.
    pub fn possible() -> bool {
        POSSIBLE.load(Relaxed)
    }
    pub fn started(with_dlss: bool) {
        POSSIBLE.store(with_dlss, Relaxed);
    }

    fn check(what: &str, result: u32) -> Result<(), String> {
        if result & 0xFFF0_0000 != 0xBAD0_0000 {
            return Ok(());
        }
        let why = match result & 0xFFFFF {
            1 => " (this graphics card has no DLSS)".into(),
            11 => " (nvngx_dlss.dll wasn't found: it belongs in the same folder as the program)"
                .into(),
            12 => " (the graphics driver is too old)".into(),
            _ => format!(" (0x{result:08x})"),
        };
        Err(format!("DLSS could not {what}{why}"))
    }

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain([0]).collect()
    }

    /// Where NVIDIA's library may be, and that it should keep quiet.
    fn with_common<T>(f: impl FnOnce(&Common, *const u16) -> T) -> T {
        let mut folders: Vec<_> = std::env::current_exe()
            .ok()
            .and_then(|p| Some(wide(p.parent()?)))
            .into_iter()
            .collect();
        if let Some(sdk) = std::env::var_os("DLSS_SDK") {
            folders.push(wide(&Path::new(&sdk).join("lib/Windows_x86_64/rel")));
        }
        let list: Vec<_> = folders.iter().map(|f| f.as_ptr()).collect();
        let common = Common {
            paths: Paths {
                list: list.as_ptr(),
                count: list.len() as c_uint,
            },
            internal: null_mut(),
            // It refuses to be told to only use a callback that isn't there.
            logging: Logging {
                callback: null(),
                level: 0,
                only_callback: false,
            },
        };
        let data = wide(&std::env::temp_dir());
        f(&common, data.as_ptr())
    }

    fn with_discovery<T>(f: impl FnOnce(&Discovery) -> T) -> T {
        with_common(|common, data| {
            f(&Discovery {
                version: VERSION,
                feature: SUPER_RESOLUTION,
                kind: 1,
                project: PROJECT.as_ptr(),
                engine: 0,
                engine_version: concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast(),
                data,
                common,
            })
        })
    }

    /// The names in a list that NVIDIA's library made. It keeps the list for as long as the program runs.
    unsafe fn names(count: u32, list: *mut vk::ExtensionProperties) -> Vec<&'static CStr> {
        if list.is_null() {
            return vec![];
        }
        unsafe { std::slice::from_raw_parts(list, count as usize) }
            .iter()
            .filter_map(|e| e.extension_name_as_c_str().ok())
            .collect()
    }

    /// What Vulkan has to be started with, as far as this computer has it.
    pub fn instance_extensions(entry: &ash::Entry) -> Vec<&'static CStr> {
        let (mut count, mut list) = (0, null_mut());
        // SAFETY: both are filled in when the call works.
        unsafe {
            let result = with_discovery(|d| {
                NVSDK_NGX_VULKAN_GetFeatureInstanceExtensionRequirements(d, &mut count, &mut list)
            });
            let Ok(there) = entry.enumerate_instance_extension_properties(None) else {
                return vec![];
            };
            if check("start", result).is_err() {
                return vec![];
            }
            names(count, list)
                .into_iter()
                .filter(|n| there.iter().any(|e| e.extension_name_as_c_str() == Ok(n)))
                .collect()
        }
    }

    /// What the connection to this graphics card has to be made with. None when it has no DLSS.
    pub fn device_extensions(
        instance: vk::Instance,
        card: vk::PhysicalDevice,
    ) -> Option<Vec<&'static CStr>> {
        let (mut count, mut list) = (0, null_mut());
        // SAFETY: as above, and wgpu keeps the instance alive.
        unsafe {
            let result = with_discovery(|d| {
                NVSDK_NGX_VULKAN_GetFeatureDeviceExtensionRequirements(
                    instance, card, d, &mut count, &mut list,
                )
            });
            check("start", result).ok()?;
            Some(names(count, list))
        }
    }

    /// What the feature was last made for.
    type Made = ((u32, u32), (u32, u32), Upscale);

    pub struct Dlss {
        device: wgpu::Device,
        parameters: *mut Parameters,
        feature: *mut Feature,
        made: Option<Made>,
    }

    // SAFETY: only one thread has it at a time, and NVIDIA's library doesn't ask for the same one every time.
    unsafe impl Send for Dlss {}

    impl Dlss {
        pub fn new(device: &wgpu::Device) -> Result<Self, String> {
            // SAFETY: the handles belong to the device, which this keeps alive until it is dropped.
            unsafe {
                let hal = device.as_hal::<Vulkan>().ok_or("DLSS needs Vulkan")?;
                let shared = hal.shared_instance();
                let instance = shared.raw_instance();
                let result = with_common(|common, data| {
                    NVSDK_NGX_VULKAN_Init_with_ProjectID(
                        PROJECT.as_ptr(),
                        0,
                        concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast(),
                        data,
                        instance.handle(),
                        hal.raw_physical_device(),
                        hal.raw_device().handle(),
                        shared.entry().static_fn().get_instance_proc_addr,
                        instance.fp_v1_0().get_device_proc_addr,
                        common,
                        VERSION,
                    )
                });
                check("start", result)?;
                // From here on, dropping it cleans up.
                let mut dlss = Self {
                    device: device.clone(),
                    parameters: null_mut(),
                    feature: null_mut(),
                    made: None,
                };
                check(
                    "start",
                    NVSDK_NGX_VULKAN_GetCapabilityParameters(&mut dlss.parameters),
                )?;
                let mut there = 0;
                check(
                    "start",
                    NVSDK_NGX_Parameter_GetI(
                        dlss.parameters,
                        c"SuperSampling.Available".as_ptr(),
                        &mut there,
                    ),
                )?;
                if there == 0 {
                    let mut old = 0;
                    NVSDK_NGX_Parameter_GetI(
                        dlss.parameters,
                        c"SuperSampling.NeedsUpdatedDriver".as_ptr(),
                        &mut old,
                    );
                    return Err(if old != 0 { "DLSS needs a newer graphics driver" } else { "this graphics card has no DLSS, or nvngx_dlss.dll is missing next to the program" }.into());
                }
                Ok(dlss)
            }
        }

        fn whole(&self, name: &CStr, value: u32) {
            unsafe { NVSDK_NGX_Parameter_SetUI(self.parameters, name.as_ptr(), value) }
        }
        fn number(&self, name: &CStr, value: i32) {
            unsafe { NVSDK_NGX_Parameter_SetI(self.parameters, name.as_ptr(), value) }
        }
        fn real(&self, name: &CStr, value: f32) {
            unsafe { NVSDK_NGX_Parameter_SetF(self.parameters, name.as_ptr(), value) }
        }

        fn release(&mut self) {
            if !self.feature.is_null() {
                let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
                // SAFETY: the graphics card is done with it.
                unsafe { NVSDK_NGX_VULKAN_ReleaseFeature(self.feature) };
                self.feature = null_mut();
            }
            self.made = None;
        }

        /// Get ready for pictures of these sizes. Quick when nothing changed.
        pub fn prepare(
            &mut self,
            queue: &wgpu::Queue,
            small: (u32, u32),
            large: (u32, u32),
            mode: Upscale,
        ) -> Result<(), String> {
            if self.made == Some((small, large, mode)) {
                return Ok(());
            }
            self.release();
            self.whole(c"CreationNodeMask", 1);
            self.whole(c"VisibilityNodeMask", 1);
            self.whole(c"Width", small.0);
            self.whole(c"Height", small.1);
            self.whole(c"OutWidth", large.0);
            self.whole(c"OutHeight", large.1);
            self.number(
                c"PerfQualityValue",
                match mode {
                    Upscale::Performance => 0,
                    Upscale::Balanced => 1,
                    Upscale::Quality => 2,
                    Upscale::Native | Upscale::Off => 5,
                },
            );
            // Preset K everywhere. NVIDIA's own choice for "performance", M, takes about a third longer.
            for name in [
                c"DLSS.Hint.Render.Preset.Performance",
                c"DLSS.Hint.Render.Preset.Balanced",
                c"DLSS.Hint.Render.Preset.Quality",
                c"DLSS.Hint.Render.Preset.DLAA",
            ] {
                self.whole(name, 11);
            }
            // Bright light, motion at the size of the small picture, and depth that is 1 up close.
            self.number(c"DLSS.Feature.Create.Flags", 1 << 0 | 1 << 1 | 1 << 3);
            self.number(c"DLSS.Enable.Output.Subrects", 0);
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("start dlss"),
                });
            // SAFETY: the commands are sent below, before anything uses the feature.
            let result = unsafe {
                let device = self
                    .device
                    .as_hal::<Vulkan>()
                    .ok_or("DLSS needs Vulkan")?
                    .raw_device()
                    .handle();
                encoder.as_hal_mut::<Vulkan, _, _>(|e| {
                    e.map(|e| {
                        NVSDK_NGX_VULKAN_CreateFeature1(
                            device,
                            e.raw_handle(),
                            SUPER_RESOLUTION,
                            self.parameters,
                            &mut self.feature,
                        )
                    })
                })
            };
            queue.submit([encoder.finish()]);
            check("get ready", result.ok_or("DLSS needs Vulkan")?)?;
            self.made = Some((small, large, mode));
            Ok(())
        }

        /// The commands that make the large picture. They have to be sent right after those in `encoder`.
        pub fn draw(
            &mut self,
            encoder: &mut wgpu::CommandEncoder,
            frame: Frame,
        ) -> Result<wgpu::CommandBuffer, String> {
            let Some((small, ..)) = self.made else {
                return Err("DLSS isn't ready".into());
            };
            let state = |view: &wgpu::TextureView, state| wgpu::TextureTransition {
                texture: view.texture().clone(),
                selector: None,
                state,
            };
            let all = [
                state(frame.color, wgpu::TextureUses::RESOURCE),
                state(frame.depth, wgpu::TextureUses::RESOURCE),
                state(frame.motion, wgpu::TextureUses::RESOURCE),
                state(frame.exposure, wgpu::TextureUses::RESOURCE),
                state(frame.output, wgpu::TextureUses::STORAGE_READ_WRITE),
            ];
            encoder.transition_resources(
                std::iter::empty(),
                all.iter().map(|t| wgpu::TextureTransition {
                    texture: &t.texture,
                    selector: None,
                    state: t.state,
                }),
            );

            let color = vk::ImageAspectFlags::COLOR;
            // SAFETY: the pictures belong to this frame, and wgpu keeps them until the graphics card is done with it.
            // NVIDIA's library only reads the descriptions during the call.
            unsafe {
                let mut pictures = [
                    (
                        c"Color",
                        image(
                            frame.color,
                            vk::Format::B10G11R11_UFLOAT_PACK32,
                            color,
                            false,
                        )?,
                    ),
                    (
                        c"Depth",
                        image(
                            frame.depth,
                            vk::Format::D32_SFLOAT,
                            vk::ImageAspectFlags::DEPTH,
                            false,
                        )?,
                    ),
                    (
                        c"MotionVectors",
                        image(frame.motion, vk::Format::R16G16_SFLOAT, color, false)?,
                    ),
                    (
                        c"ExposureTexture",
                        image(frame.exposure, vk::Format::R32_SFLOAT, color, false)?,
                    ),
                    (
                        c"Output",
                        image(frame.output, vk::Format::R16G16B16A16_SFLOAT, color, true)?,
                    ),
                ];
                for (name, picture) in &mut pictures {
                    NVSDK_NGX_Parameter_SetVoidPointer(
                        self.parameters,
                        name.as_ptr(),
                        (&raw mut *picture).cast(),
                    );
                }
                self.real(c"Jitter.Offset.X", frame.jitter[0]);
                self.real(c"Jitter.Offset.Y", frame.jitter[1]);
                self.real(c"MV.Scale.X", small.0 as f32);
                self.real(c"MV.Scale.Y", small.1 as f32);
                self.real(c"DLSS.Pre.Exposure", 1.0);
                self.real(c"DLSS.Exposure.Scale", 1.0);
                self.number(c"Reset", frame.fresh as i32);
                self.whole(c"DLSS.Render.Subrect.Dimensions.Width", small.0);
                self.whole(c"DLSS.Render.Subrect.Dimensions.Height", small.1);

                let mut own = self
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("dlss"),
                    });
                let result = own.as_hal_mut::<Vulkan, _, _>(|e| {
                    e.map(|e| {
                        NVSDK_NGX_VULKAN_EvaluateFeature_C(
                            e.raw_handle(),
                            self.feature,
                            self.parameters,
                            null(),
                        )
                    })
                });
                check("draw", result.ok_or("DLSS needs Vulkan")?)?;
                Ok(own.finish())
            }
        }
    }

    unsafe fn image(
        view: &wgpu::TextureView,
        format: vk::Format,
        aspect: vk::ImageAspectFlags,
        writable: bool,
    ) -> Result<Image, String> {
        let texture = view.texture();
        let lost = "DLSS lost a picture";
        let (view, image) = unsafe {
            (
                view.as_hal::<Vulkan>().ok_or(lost)?.raw_handle(),
                texture.as_hal::<Vulkan>().ok_or(lost)?.raw_handle(),
            )
        };
        debug_assert!(!view.is_null() && !image.is_null());
        Ok(Image {
            view,
            image,
            format,
            writable,
            kind: 0,
            width: texture.width(),
            height: texture.height(),
            range: vk::ImageSubresourceRange {
                aspect_mask: aspect,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            },
        })
    }

    impl Drop for Dlss {
        fn drop(&mut self) {
            self.release();
            let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
            // SAFETY: nothing uses them any more, and the device is still alive.
            unsafe {
                if !self.parameters.is_null() {
                    NVSDK_NGX_VULKAN_DestroyParameters(self.parameters);
                }
                if let Some(hal) = self.device.as_hal::<Vulkan>() {
                    NVSDK_NGX_VULKAN_Shutdown1(hal.raw_device().handle());
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::mem::{offset_of, size_of};

        /// Worked out by hand from NVIDIA's headers, for 64-bit Windows.
        #[test]
        fn descriptions_have_nvidias_layout() {
            assert_eq!(
                (
                    size_of::<Common>(),
                    offset_of!(Common, internal),
                    offset_of!(Common, logging)
                ),
                (40, 16, 24)
            );
            assert_eq!(
                (
                    offset_of!(Discovery, kind),
                    offset_of!(Discovery, project),
                    offset_of!(Discovery, engine_version)
                ),
                (8, 16, 32)
            );
            assert_eq!(
                (
                    offset_of!(Discovery, data),
                    offset_of!(Discovery, common),
                    size_of::<Discovery>()
                ),
                (40, 48, 56)
            );
            assert_eq!(
                (
                    offset_of!(Image, format),
                    offset_of!(Image, kind),
                    offset_of!(Image, writable),
                    size_of::<Image>()
                ),
                (36, 48, 52, 56)
            );
        }
    }
}
