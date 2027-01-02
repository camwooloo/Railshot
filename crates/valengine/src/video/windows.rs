//! Media Foundation, which comes with Windows. It plays by itself, decodes on the graphics card where it can, and keeps image and sound
//! together. The frames come from its Direct3D 11 to ours through the memory of the computer, on a thread of their own, so that the game
//! never waits for them.
use super::Open;
use super::sound::Piece;
use ::windows::Win32::Foundation::{HMODULE, RECT, S_OK};
use ::windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use ::windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING, D3D11CreateDevice,
    ID3D11Device, ID3D11DeviceContext, ID3D11Multithread, ID3D11Texture2D,
};
use ::windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use ::windows::Win32::Media::MediaFoundation as mf;
use ::windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use ::windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use ::windows::core::{
    BSTR, HRESULT, HSTRING, IUnknown, Interface, PCSTR, PCWSTR, Result as Answer, implement,
};
use std::cell::OnceCell;
use std::ffi::c_void;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;
use wgpu::{Device, Queue, Texture, TextureFormat, TextureView};

/// Wider videos are drawn smaller: every frame goes through the memory of the computer.
const WIDEST: u32 = 2560;
/// Between two looks for a new frame.
const LOOKS: Duration = Duration::from_millis(2);
const PLATFORM: &str = "mfplat.dll";
const READERS: &str = "mfreadwrite.dll";

/// The functions of Media Foundation are looked up when a video is opened: some editions of Windows come without it, and everything else
/// has to run there too.
macro_rules! find {
    ($dll:expr, $name:literal, $kind:ty) => {{
        let dll = HSTRING::from($dll);
        // SAFETY: the library stays loaded, and the function has the kind that Windows' documentation gives it.
        unsafe {
            LoadLibraryExW(&dll, None, LOAD_LIBRARY_SEARCH_SYSTEM32)
                .ok()
                .and_then(|m| GetProcAddress(m, PCSTR(concat!($name, "\0").as_ptr())))
                .map(|f| std::mem::transmute::<_, $kind>(f))
                .ok_or(::windows::core::Error::from(
                    ::windows::Win32::Foundation::E_NOTIMPL,
                ))
        }
    }};
}

type Out = *mut *mut c_void;

/// What a function of Windows leaves in its last parameter.
fn made<T: Interface>(make: impl FnOnce(Out) -> HRESULT) -> Answer<T> {
    let mut raw = std::ptr::null_mut();
    make(&mut raw).ok()?;
    if raw.is_null() {
        return Err(::windows::Win32::Foundation::E_POINTER.into());
    }
    // SAFETY: it was just made, and nobody else has it.
    Ok(unsafe { T::from_raw(raw) })
}

fn start() -> Answer<()> {
    let f = find!(
        PLATFORM,
        "MFStartup",
        unsafe extern "system" fn(u32, u32) -> HRESULT
    )?;
    // SAFETY: two plain numbers.
    unsafe { f(mf::MF_VERSION, 0) }.ok()
}

fn attributes(most: u32) -> Answer<mf::IMFAttributes> {
    let f = find!(
        PLATFORM,
        "MFCreateAttributes",
        unsafe extern "system" fn(Out, u32) -> HRESULT
    )?;
    // SAFETY: it only writes where `made` says.
    made(|to| unsafe { f(to, most) })
}

fn media_type() -> Answer<mf::IMFMediaType> {
    let f = find!(
        PLATFORM,
        "MFCreateMediaType",
        unsafe extern "system" fn(Out) -> HRESULT
    )?;
    // SAFETY: it only writes where `made` says.
    made(|to| unsafe { f(to) })
}

fn bytes_of(name: &HSTRING) -> Answer<mf::IMFByteStream> {
    let f = find!(
        PLATFORM,
        "MFCreateFile",
        unsafe extern "system" fn(i32, i32, i32, PCWSTR, Out) -> HRESULT
    )?;
    let (access, open) = (
        mf::MF_ACCESSMODE_READ.0,
        mf::MF_OPENMODE_FAIL_IF_NOT_EXIST.0,
    );
    // SAFETY: the name lives until the call is over.
    made(|to| unsafe {
        f(
            access,
            open,
            mf::MF_FILEFLAGS_NONE.0,
            PCWSTR(name.as_ptr()),
            to,
        )
    })
}

fn device_manager(token: &mut u32) -> Answer<mf::IMFDXGIDeviceManager> {
    let f = find!(
        PLATFORM,
        "MFCreateDXGIDeviceManager",
        unsafe extern "system" fn(*mut u32, Out) -> HRESULT
    )?;
    // SAFETY: both places to write to are ours.
    made(|to| unsafe { f(token, to) })
}

fn source_reader(name: &HSTRING) -> Answer<mf::IMFSourceReader> {
    let f = find!(
        READERS,
        "MFCreateSourceReaderFromURL",
        unsafe extern "system" fn(PCWSTR, *mut c_void, Out) -> HRESULT
    )?;
    // SAFETY: the name lives until the call is over, and the attributes may be left out.
    made(|to| unsafe { f(PCWSTR(name.as_ptr()), std::ptr::null_mut(), to) })
}

/// The graphics card as Media Foundation uses it, apart from ours. It stays once it was made.
#[derive(Clone)]
struct Gear {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    manager: mf::IMFDXGIDeviceManager,
}

thread_local! {
    static GEAR: OnceCell<Gear> = const { OnceCell::new() };
}

impl Gear {
    fn new() -> Answer<Self> {
        let (mut device, mut context) = (None, None);
        let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
        // SAFETY: plain calls, with places to write to that live until they are over.
        unsafe {
            // the window may have chosen another way already, which is fine too
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            start()?;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                flags,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
            let nothing = || ::windows::core::Error::from(::windows::Win32::Foundation::E_POINTER);
            let (device, context): (ID3D11Device, ID3D11DeviceContext) =
                (device.ok_or_else(nothing)?, context.ok_or_else(nothing)?);
            // the decoder uses the device from its own threads
            let _ = (context.cast::<ID3D11Multithread>()?).SetMultithreadProtected(true);
            let mut token = 0;
            let manager = device_manager(&mut token)?;
            manager.ResetDevice(&device, token)?;
            Ok(Self {
                device,
                context,
                manager,
            })
        }
    }

    fn get() -> Result<Self, String> {
        GEAR.with(|g| {
            if let Some(g) = g.get() {
                return Ok(g.clone());
            }
            let fresh = Self::new().map_err(|_| "Windows could not start the video player")?;
            Ok(g.get_or_init(|| fresh).clone())
        })
    }
}

/// What Windows' own threads leave.
#[derive(Default)]
struct Notes {
    failed: AtomicBool,
    reason: AtomicU32,
    code: AtomicU32,
}

#[implement(mf::IMFMediaEngineNotify)]
struct Notify(Arc<Notes>);

impl mf::IMFMediaEngineNotify_Impl for Notify_Impl {
    fn EventNotify(&self, event: u32, param1: usize, param2: u32) -> Answer<()> {
        if event == mf::MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 {
            self.0.reason.store(param1 as u32, Relaxed);
            self.0.code.store(param2, Relaxed);
            self.0.failed.store(true, Relaxed);
        }
        Ok(())
    }
}

/// Between the game and the thread of the frames.
#[derive(Default)]
struct Shared {
    closes: AtomicBool,
    wants: AtomicBool,
    has_image: AtomicBool,
    /// The image as the game draws it, and the size of the video.
    image: Mutex<Option<(TextureView, (u32, u32))>>,
    error: Mutex<String>,
}

/// Brings the frames over.
struct Frames {
    engine: mf::IMFMediaEngine,
    gear: Gear,
    wgpu: (Device, Queue),
    shared: Arc<Shared>,
}

// SAFETY: the engine, and a device that is protected for it, may be used from any thread; the rest already may.
unsafe impl Send for Frames {}

/// The same image in Windows' graphics card, in the memory of the computer and in ours.
struct Places {
    drawn: ID3D11Texture2D,
    read: ID3D11Texture2D,
    ours: Texture,
    size: (u32, u32),
}

impl Frames {
    fn places(&self) -> Option<Places> {
        let (mut w, mut h) = (0, 0);
        // SAFETY: both places to write to are ours.
        unsafe { self.engine.GetNativeVideoSize(Some(&mut w), Some(&mut h)) }.ok()?;
        if w == 0 || h == 0 {
            return None;
        }
        let native = (w, h);
        if w > WIDEST {
            (w, h) = (WIDEST, (h * WIDEST / w).max(1));
        }
        let of = |usage, bind, access| {
            let d = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: usage,
                BindFlags: bind,
                CPUAccessFlags: access,
                MiscFlags: 0,
            };
            let mut t = None;
            // SAFETY: what it reads and writes lives until the call is over.
            unsafe { self.gear.device.CreateTexture2D(&d, None, Some(&mut t)) }.ok()?;
            t
        };
        let drawn = of(D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 as u32, 0)?;
        let read = of(D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32)?;
        let ours =
            crate::render::gpu::target(&self.wgpu.0, "video", TextureFormat::Bgra8Unorm, w, h);
        let view = ours.create_view(&Default::default());
        *self.shared.image.lock().ok()? = Some((view, native));
        Some(Places {
            drawn,
            read,
            ours,
            size: (w, h),
        })
    }

    /// There is a new frame. The answer "not yet" is no error, and looks like a good one from outside.
    fn has_new(&self) -> bool {
        let mut at = 0i64;
        // SAFETY: as the call that the library makes itself, which does not tell the two apart.
        let r = unsafe {
            (Interface::vtable(&self.engine).OnVideoStreamTick)(self.engine.as_raw(), &mut at)
        };
        r == S_OK
    }

    fn bring(&self, p: &Places) -> Answer<()> {
        let (w, h) = p.size;
        let to = RECT {
            left: 0,
            top: 0,
            right: w as i32,
            bottom: h as i32,
        };
        let from = mf::MFVideoNormalizedRect {
            left: 0.0,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
        };
        let border = mf::MFARGB {
            rgbBlue: 0,
            rgbGreen: 0,
            rgbRed: 0,
            rgbAlpha: 255,
        };
        let c = &self.gear.context;
        // SAFETY: the textures have the size that is given, and what was mapped is only read until it is given back.
        unsafe {
            let drawn: IUnknown = p.drawn.cast()?;
            (self.engine).TransferVideoFrame(&drawn, Some(&from), &to, Some(&border))?;
            c.CopyResource(&p.read, &p.drawn);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            c.Map(&p.read, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let long = m.RowPitch as usize * (h as usize - 1) + w as usize * 4;
            let bytes = std::slice::from_raw_parts(m.pData.cast::<u8>(), long);
            let layout = wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(m.RowPitch),
                rows_per_image: None,
            };
            (self.wgpu.1).write_texture(p.ours.as_image_copy(), bytes, layout, p.ours.size());
            c.Unmap(&p.read, 0);
        }
        Ok(())
    }

    fn run(self) {
        // SAFETY: undone at the end, on the same thread, if it was done.
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let s = self.shared.clone();
        let fail = |text: &str| {
            if let Ok(mut e) = s.error.lock() {
                *e = text.into();
            }
        };
        let mut places = None;
        while !s.closes.load(Relaxed) {
            std::thread::sleep(LOOKS);
            if !loaded(&self.engine) {
                continue;
            }
            // SAFETY: it only answers.
            if !unsafe { self.engine.HasVideo() }.as_bool() {
                fail("This file has no image");
                break;
            }
            // asked even when the image is not wanted: without it the player neither finishes a seek nor reaches the end
            if !self.has_new() || s.has_image.load(Relaxed) && !s.wants.load(Relaxed) {
                continue;
            }
            if places.is_none() {
                places = self.places();
            }
            let Some(p) = &places else {
                fail("The video image could not be created");
                break;
            };
            if self.bring(p).is_ok() {
                s.has_image.store(true, Relaxed);
            }
        }
        drop(places);
        drop(self);
        if com {
            // SAFETY: nothing of it is left on this thread.
            unsafe { CoUninitialize() };
        }
    }
}

fn loaded(e: &mf::IMFMediaEngine) -> bool {
    // SAFETY: it only answers.
    i32::from(unsafe { e.GetReadyState() }) >= mf::MF_MEDIA_ENGINE_READY_HAVE_CURRENT_DATA.0
}

pub struct Playing {
    engine: mf::IMFMediaEngine,
    notes: Arc<Notes>,
    shared: Arc<Shared>,
    /// None: only the sound plays.
    frames: Option<JoinHandle<()>>,
    has_sound: bool,
    lacks_sound: bool,
}

impl Playing {
    pub fn open(
        device: &Device,
        queue: &Queue,
        file: &Path,
        only_sound: bool,
    ) -> Result<Self, String> {
        let gear = Gear::get()?;
        let name = HSTRING::from(file.as_os_str());
        let bytes = bytes_of(&name).map_err(|_| "Video file not found")?;
        let notes = Arc::new(Notes::default());
        let engine = Self::engine(&gear, &notes, only_sound)
            .map_err(|_| "Windows could not create the video player")?;
        let mut p = Self {
            engine,
            notes,
            shared: Arc::default(),
            frames: None,
            has_sound: false,
            lacks_sound: false,
        };
        // SAFETY: plain calls.
        unsafe {
            (p.engine.cast::<mf::IMFMediaEngineEx>())
                .and_then(|e| e.SetSourceFromByteStream(&bytes, &BSTR::from_wide(&name)))
                .map_err(|_| "Windows cannot play this video")?;
            let _ = p.engine.SetAutoPlay(false);
            let _ = p.engine.SetPreload(mf::MF_MEDIA_ENGINE_PRELOAD_AUTOMATIC);
        }
        if !only_sound {
            let f = Frames {
                engine: p.engine.clone(),
                gear,
                wgpu: (device.clone(), queue.clone()),
                shared: p.shared.clone(),
            };
            p.shared.wants.store(true, Relaxed);
            p.frames = Some(std::thread::spawn(move || f.run()));
        }
        Ok(p)
    }

    fn engine(gear: &Gear, notes: &Arc<Notes>, only_sound: bool) -> Answer<mf::IMFMediaEngine> {
        let a = attributes(3)?;
        let notify: mf::IMFMediaEngineNotify = Notify(notes.clone()).into();
        // SAFETY: plain calls; the engine keeps what it is given.
        unsafe {
            a.SetUnknown(&mf::MF_MEDIA_ENGINE_CALLBACK, &notify)?;
            if !only_sound {
                a.SetUnknown(&mf::MF_MEDIA_ENGINE_DXGI_MANAGER, &gear.manager)?;
                let format = DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32;
                a.SetUINT32(&mf::MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, format)?;
            }
            let class = &mf::CLSID_MFMediaEngineClassFactory;
            let factory: mf::IMFMediaEngineClassFactory =
                CoCreateInstance(class, None, CLSCTX_INPROC_SERVER)?;
            let flags = if only_sound {
                mf::MF_MEDIA_ENGINE_AUDIOONLY.0
            } else {
                0
            };
            factory.CreateInstance(flags as u32, &a)
        }
    }

    fn native(&self) -> (u32, u32) {
        let image = self.shared.image.lock();
        image
            .ok()
            .and_then(|i| Some(i.as_ref()?.1))
            .unwrap_or_default()
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        self.shared.closes.store(true, Relaxed);
        if let Some(f) = self.frames.take() {
            let _ = f.join();
        }
        // SAFETY: nobody uses it any more.
        let _ = unsafe { self.engine.Shutdown() };
    }
}

// What the engine is asked here never needs more than itself to be safe.
impl Open for Playing {
    fn update(&mut self, wants_image: bool) -> Result<(), String> {
        self.shared.wants.store(wants_image, Relaxed);
        if self.notes.failed.swap(false, Relaxed) {
            let (reason, code) = (&self.notes.reason, &self.notes.code);
            return Err(format!(
                "Windows cannot play this video ({}, 0x{:08X})",
                reason.load(Relaxed),
                code.load(Relaxed)
            ));
        }
        if self.frames.is_none() && !self.has_sound && loaded(&self.engine) {
            self.has_sound = unsafe { self.engine.HasAudio() }.as_bool();
            self.lacks_sound = !self.has_sound;
        }
        let e = (self.shared.error.lock()).map_or(String::new(), |mut e| std::mem::take(&mut *e));
        if e.is_empty() { Ok(()) } else { Err(e) }
    }

    fn play(&mut self) {
        let _ = unsafe { self.engine.Play() };
    }

    fn pause(&mut self) {
        unsafe {
            if !self.engine.IsPaused().as_bool() {
                let _ = self.engine.Pause();
            }
        }
    }

    fn seek(&mut self, seconds: f64) {
        let _ = unsafe { self.engine.SetCurrentTime(seconds) };
    }

    fn set_rate(&mut self, rate: f64) {
        unsafe {
            let _ = self.engine.SetDefaultPlaybackRate(rate);
            let _ = self.engine.SetPlaybackRate(rate);
        }
    }

    fn set_volume(&mut self, volume: f32) {
        let _ = unsafe { self.engine.SetVolume(volume.into()) };
    }

    fn is_ready(&self) -> bool {
        self.has_sound || self.shared.has_image.load(Relaxed)
    }

    fn is_playing(&self) -> bool {
        unsafe { !self.engine.IsPaused().as_bool() && !self.engine.IsEnded().as_bool() }
    }

    fn is_seeking(&self) -> bool {
        unsafe { self.engine.IsSeeking() }.as_bool()
    }

    fn has_ended(&self) -> bool {
        unsafe { self.engine.IsEnded() }.as_bool()
    }

    fn time(&self) -> f64 {
        unsafe { self.engine.GetCurrentTime() }
    }

    fn duration(&self) -> f64 {
        unsafe { self.engine.GetDuration() }
    }

    fn size(&self) -> (u32, u32) {
        self.native()
    }

    fn image(&self) -> Option<TextureView> {
        if !self.shared.has_image.load(Relaxed) {
            return None;
        }
        self.shared.image.lock().ok()?.as_ref().map(|i| i.0.clone())
    }

    fn lacks_sound(&self) -> bool {
        self.lacks_sound
    }
}

/// Decodes the sound of a file, piece by piece.
pub fn read_sound(file: &Path, take: impl FnMut(Piece)) {
    // SAFETY: undone at the end, on the same thread, if it was done.
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    // a file without sound, or one that can't be read, just gives nothing
    let _ = start().and_then(|()| decode(file, take));
    if com {
        // SAFETY: nothing of it is left on this thread.
        unsafe { CoUninitialize() };
    }
}

fn decode(file: &Path, mut take: impl FnMut(Piece)) -> Answer<()> {
    let reader = source_reader(&HSTRING::from(file.as_os_str()))?;
    let audio = mf::MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
    let all = mf::MF_SOURCE_READER_ALL_STREAMS.0 as u32;
    let wanted = media_type()?;
    // SAFETY: what is locked holds as many bytes as it says, and is only read until it is given back.
    unsafe {
        reader.SetStreamSelection(all, false)?;
        reader.SetStreamSelection(audio, true)?;
        wanted.SetGUID(&mf::MF_MT_MAJOR_TYPE, &mf::MFMediaType_Audio)?;
        wanted.SetGUID(&mf::MF_MT_SUBTYPE, &mf::MFAudioFormat_Float)?;
        reader.SetCurrentMediaType(audio, None, &wanted)?;
        let given = reader.GetCurrentMediaType(audio)?;
        let rate = given.GetUINT32(&mf::MF_MT_AUDIO_SAMPLES_PER_SECOND)?;
        let channels = given.GetUINT32(&mf::MF_MT_AUDIO_NUM_CHANNELS)? as usize;
        if rate == 0 || channels == 0 {
            return Ok(());
        }
        let mut samples = Vec::new();
        loop {
            let (mut flags, mut at, mut sample) = (0, 0, None);
            let read = reader.ReadSample(
                audio,
                0,
                None,
                Some(&mut flags),
                Some(&mut at),
                Some(&mut sample),
            );
            if read.is_err() || flags & mf::MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                return Ok(());
            }
            let Some(buffer) = sample.and_then(|s| s.ConvertToContiguousBuffer().ok()) else {
                continue;
            };
            let (mut bytes, mut size) = (std::ptr::null_mut(), 0);
            if buffer.Lock(&mut bytes, None, Some(&mut size)).is_err() {
                continue;
            }
            samples.clear();
            if !bytes.is_null() {
                let b = std::slice::from_raw_parts(bytes, size as usize);
                let each = b.as_chunks::<4>().0.iter();
                samples.extend(each.map(|b| f32::from_le_bytes(*b)));
            }
            let _ = buffer.Unlock();
            let whole = samples.len() / channels * channels;
            take(Piece {
                start: (at as f64 * 1e-7).max(0.0),
                samples: &samples[..whole],
                channels,
                rate,
            });
        }
    }
}
