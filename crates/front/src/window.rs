//! A window without Windows' own frame, and the small piece of the graphics card that paints it.
//! Nothing is painted while nothing changes.

use crate::look;
use egui::{Vec2, pos2};
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{ResizeDirection, Window, WindowId};

/// What the content asks of its window.
#[derive(Default)]
pub struct Asks {
    pub close: bool,
    pub minimise: bool,
    pub maximise: bool,
    pub drag: bool,
}

pub trait View {
    fn ui(&mut self, ui: &mut egui::Ui, asks: &mut Asks);
    /// The window's own X or Alt F4.
    fn may_close(&mut self) -> bool {
        true
    }
}

pub struct Shape {
    pub title: &'static str,
    /// The size that the content is made for.
    pub size: Vec2,
    /// Can be made larger and smaller. The content then grows with it.
    pub flexible: bool,
}

struct Wake(Duration);

struct Host {
    shape: Shape,
    view: Box<dyn View>,
    screen: Option<Screen>,
    proxy: EventLoopProxy<Wake>,
    next: Option<Instant>,
    error: Option<String>,
}

/// One window and what paints it.
pub struct Screen {
    pub window: Arc<Window>,
    pub ctx: egui::Context,
    egui: egui_winit::State,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    paint: Paint,
    shown: bool,
}

struct Paint {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: egui_wgpu::Renderer,
}

pub fn run(shape: Shape, view: Box<dyn View>) -> Result<(), String> {
    let events = EventLoop::<Wake>::with_user_event().build().map_err(|e| e.to_string())?;
    let mut host = Host { shape, view, screen: None, proxy: events.create_proxy(), next: None, error: None };
    events.run_app(&mut host).map_err(|e| e.to_string())?;
    host.error.map_or(Ok(()), Err)
}

impl Host {
    fn open(&mut self, el: &ActiveEventLoop) {
        let proxy = self.proxy.clone();
        match Screen::new(el, attributes(el, &self.shape), move |d| drop(proxy.send_event(Wake(d)))) {
            Ok(s) => {
                self.screen = Some(s);
                // Windows never asks a window that can't be seen yet to paint itself.
                self.draw(el);
            }
            Err(e) => {
                self.error = Some(e);
                el.exit();
            }
        }
    }

    fn draw(&mut self, el: &ActiveEventLoop) {
        let Some(s) = &mut self.screen else { return };
        let mut asks = Asks::default();
        if let Err(e) = s.draw(&mut *self.view, &self.shape, &mut asks) {
            self.error = Some(e);
            return el.exit();
        }
        asks.maximise &= self.shape.flexible;
        obey(&s.window, &asks);
        if asks.close {
            el.exit();
        }
    }
}

impl ApplicationHandler<Wake> for Host {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.screen.is_none() {
            self.open(el);
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, Wake(delay): Wake) {
        let at = Instant::now() + delay;
        self.next = Some(self.next.map_or(at, |n| n.min(at)));
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self.next.is_some_and(|n| n <= Instant::now()) {
            self.next = None;
            if let Some(s) = &self.screen {
                s.window.request_redraw();
            }
        }
        el.set_control_flow(self.next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(s) = &mut self.screen else { return };
        if self.shape.flexible && pulled(&s.window, &s.ctx, &event) {
            return;
        }
        s.hear(&event);
        match event {
            WindowEvent::CloseRequested if self.view.may_close() => el.exit(),
            WindowEvent::RedrawRequested => self.draw(el),
            _ => {}
        }
    }
}

/// How large the content is painted for a window of this size: always whole, and never so large that it looks coarse.
pub fn zoom(shape: &Shape, window: Vec2) -> f32 {
    if !shape.flexible {
        return 1.0;
    }
    (window.x / shape.size.x).min(window.y / shape.size.y).clamp(0.5, 1.3)
}

/// A window for this content, in the middle of the screen, without a frame, and not to be seen before its first picture.
pub fn attributes(el: &ActiveEventLoop, shape: &Shape) -> winit::window::WindowAttributes {
    let mut size = shape.size;
    let mut attributes = Window::default_attributes().with_title(shape.title).with_decorations(false).with_resizable(shape.flexible).with_visible(false);
    if let Some(m) = el.primary_monitor() {
        let room = m.size().to_logical::<f32>(m.scale_factor());
        if shape.flexible {
            // Leave room for the taskbar.
            size *= (room.width * 0.94 / size.x).min((room.height - 80.0) / size.y).min(1.0);
        }
        let own = LogicalSize::new(size.x, size.y).to_physical::<i32>(m.scale_factor());
        let (at, all) = (m.position(), m.size());
        attributes = attributes.with_position(PhysicalPosition::new(at.x + (all.width as i32 - own.width) / 2, at.y + ((all.height as i32 - own.height) / 2 - 16).max(0)));
    }
    attributes = attributes.with_inner_size(LogicalSize::new(size.x, size.y));
    if shape.flexible {
        attributes = attributes.with_min_inner_size(LogicalSize::new(shape.size.x * 0.6, shape.size.y * 0.6));
    }
    #[cfg(windows)]
    {
        use winit::platform::windows::{CornerPreference, WindowAttributesExtWindows};
        attributes = attributes.with_undecorated_shadow(true).with_corner_preference(CornerPreference::Round);
    }
    attributes
}

impl Screen {
    /// `wake` is called with how long the content can wait until it is painted again.
    pub fn new(el: &ActiveEventLoop, attributes: winit::window::WindowAttributes, wake: impl Fn(Duration) + Send + Sync + 'static) -> Result<Self, String> {
        let window = Arc::new(el.create_window(attributes).map_err(|e| e.to_string())?);
        dress(&window);
        let instance = card();
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        let adapter = adapter(&instance, Some(&surface))?;
        let size = window.inner_size();
        let mut config = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).ok_or("the graphics card can't draw to this window")?;
        if let Some(plain) = surface.get_capabilities(&adapter).formats.iter().find(|f| !f.is_srgb()) {
            config.format = *plain;
        }
        config.present_mode = wgpu::PresentMode::Fifo;
        let paint = Paint::new(&adapter, config.format)?;
        surface.configure(&paint.device, &config);
        let ctx = egui::Context::default();
        look::dress(&ctx);
        ctx.set_request_repaint_callback(move |r| {
            wake(r.delay.min(Duration::from_secs(3600)));
        });
        let egui = egui_winit::State::new(ctx.clone(), ctx.viewport_id(), &window, None, None, Some(8192));
        Ok(Self { window, ctx, egui, surface, config, paint, shown: false })
    }

    /// Pass on what happens to the window.
    pub fn hear(&mut self, event: &WindowEvent) {
        if self.egui.on_window_event(&self.window, event).repaint {
            self.window.request_redraw();
        }
        if let WindowEvent::Resized(size) = event {
            self.resize(size.width, size.height);
        }
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            (self.config.width, self.config.height) = (width, height);
            self.surface.configure(&self.paint.device, &self.config);
            self.window.request_redraw();
        }
    }

    pub fn draw(&mut self, view: &mut dyn View, shape: &Shape, asks: &mut Asks) -> Result<(), String> {
        use wgpu::CurrentSurfaceTexture as C;
        let output = match self.surface.get_current_texture() {
            C::Success(t) | C::Suboptimal(t) => t,
            C::Lost | C::Outdated => {
                self.surface.configure(&self.paint.device, &self.config);
                self.show();
                self.window.request_redraw();
                return Ok(());
            }
            _ => {
                self.show();
                return Ok(());
            }
        };
        let native = self.window.scale_factor() as f32;
        self.ctx.set_zoom_factor(zoom(shape, egui::vec2(self.config.width as f32, self.config.height as f32) / native));
        let edge = if shape.flexible { edge_cursor(&self.window, &self.ctx) } else { None };
        let raw = self.egui.take_egui_input(&self.window);
        let mut out = self.ctx.run_ui(raw, |ui| {
            view.ui(ui, asks);
            if let Some(d) = edge {
                ui.ctx().set_cursor_icon(d);
            }
        });
        self.egui.handle_platform_output(&self.window, std::mem::take(&mut out.platform_output));
        self.paint.draw(&output.texture, &self.ctx, out);
        self.paint.queue.present(output);
        self.show();
        Ok(())
    }

    /// Only after the first picture, so that nobody sees an empty window.
    fn show(&mut self) {
        if !self.shown {
            self.shown = true;
            self.window.set_visible(true);
            self.window.focus_window();
            self.window.request_redraw();
        }
    }
}

/// Windows without a frame can't be pulled larger at their edges by themselves. True if this press did that.
pub fn pulled(window: &Window, ctx: &egui::Context, event: &WindowEvent) -> bool {
    use winit::event::{ElementState, MouseButton};
    let WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } = event else { return false };
    edge(window, ctx).is_some_and(|d| window.drag_resize_window(d).is_ok())
}

fn edge(window: &Window, ctx: &egui::Context) -> Option<ResizeDirection> {
    use ResizeDirection as D;
    if window.is_maximized() || window.fullscreen().is_some() || window.is_decorated() {
        return None;
    }
    let (at, all, near) = (ctx.pointer_latest_pos()?, ctx.content_rect(), 6.0);
    let (l, r, t, b) = (at.x < near, at.x > all.right() - near, at.y < near, at.y > all.bottom() - near);
    Some(match (l, r, t, b) {
        (true, _, true, _) => D::NorthWest,
        (_, true, true, _) => D::NorthEast,
        (true, _, _, true) => D::SouthWest,
        (_, true, _, true) => D::SouthEast,
        (true, ..) => D::West,
        (_, true, ..) => D::East,
        (_, _, true, _) => D::North,
        (_, _, _, true) => D::South,
        _ => return None,
    })
}

/// The pointer for the edge that it is on.
pub fn edge_cursor(window: &Window, ctx: &egui::Context) -> Option<egui::CursorIcon> {
    edge(window, ctx).map(|d| CursorEdge(d).into())
}

/// Do what the content asks of its window, other than closing it.
pub fn obey(window: &Window, asks: &Asks) {
    if asks.drag {
        let _ = window.drag_window();
    }
    if asks.minimise {
        window.set_minimized(true);
    }
    if asks.maximise {
        window.set_maximized(!window.is_maximized());
    }
}

struct CursorEdge(ResizeDirection);

impl From<CursorEdge> for egui::CursorIcon {
    fn from(CursorEdge(d): CursorEdge) -> Self {
        use ResizeDirection as D;
        match d {
            D::East | D::West => Self::ResizeHorizontal,
            D::North | D::South => Self::ResizeVertical,
            D::NorthEast | D::SouthWest => Self::ResizeNeSw,
            D::NorthWest | D::SouthEast => Self::ResizeNwSe,
        }
    }
}

fn card() -> wgpu::Instance {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::DX12 | wgpu::Backends::VULKAN;
    wgpu::Instance::new(desc)
}

/// A PC without a graphics card still gets its windows, painted by the processor.
fn adapter(instance: &wgpu::Instance, surface: Option<&wgpu::Surface>) -> Result<wgpu::Adapter, String> {
    let ask = |slow| pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { compatible_surface: surface, force_fallback_adapter: slow, ..Default::default() }));
    ask(false).or_else(|_| ask(true)).map_err(|e| e.to_string())
}

impl Paint {
    fn new(adapter: &wgpu::Adapter, format: wgpu::TextureFormat) -> Result<Self, String> {
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { memory_hints: wgpu::MemoryHints::MemoryUsage, ..Default::default() })).map_err(|e| e.to_string())?;
        let renderer = egui_wgpu::Renderer::new(&device, format, Default::default());
        Ok(Self { device, queue, renderer })
    }

    fn textures(&mut self, new: &mut egui::TexturesDelta) {
        for (id, deltas) in std::mem::take(&mut new.set) {
            for delta in deltas {
                self.renderer.update_texture(&self.device, &self.queue, id, &delta);
            }
        }
    }

    fn draw(&mut self, target: &wgpu::Texture, ctx: &egui::Context, out: egui::FullOutput) {
        let mut textures = out.textures_delta;
        self.textures(&mut textures);
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [target.width(), target.height()], pixels_per_point: out.pixels_per_point };
        let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let extra = self.renderer.update_buffers(&self.device, &self.queue, &mut encoder, &jobs, &screen);
        let view = target.create_view(&Default::default());
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            })
            .forget_lifetime();
        self.renderer.render(&mut pass, &jobs, &screen);
        drop(pass);
        self.queue.submit(extra.into_iter().chain([encoder.finish()]));
        for id in std::mem::take(&mut textures.free) {
            self.renderer.free_texture(&id);
        }
    }
}

/// The icons for the title bar and the taskbar. Each size has its own drawing, so none is scaled here.
#[cfg(windows)]
pub fn dress(window: &Window) {
    use winit::platform::windows::{IconExtWindows, WindowExtWindows};
    use winit::window::Icon;
    let icon = |side: f64| {
        let side = (side * window.scale_factor()).round() as u32;
        Icon::from_resource(1, Some(winit::dpi::PhysicalSize::new(side, side))).ok()
    };
    window.set_window_icon(icon(16.0));
    window.set_taskbar_icon(icon(32.0));
}

#[cfg(not(windows))]
pub fn dress(_: &Window) {}

/// Paint the content into a PNG file, without any window. `mouse` presses there first, and `seconds` is how long it has been open.
/// `live` really waits that long, for content that comes from other programs.
pub fn photograph(shape: &Shape, view: &mut dyn View, scale: f32, seconds: f64, live: bool, mouse: &[[f32; 2]], file: &std::path::Path) -> Result<(), String> {
    let instance = card();
    let adapter = adapter(&instance, None)?;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut paint = Paint::new(&adapter, format)?;
    let (width, height) = ((shape.size.x * scale) as u32, (shape.size.y * scale) as u32);
    let target = paint.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let ctx = egui::Context::default();
    look::dress(&ctx);
    let mut time = 0.0;
    let mut frame = |events: Vec<egui::Event>, dt: f64, seen: bool| {
        time += dt;
        let mut raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(pos2(0.0, 0.0), shape.size)), time: Some(time), events, focused: true, ..Default::default() };
        raw.viewports.entry(raw.viewport_id).or_default().native_pixels_per_point = Some(scale);
        let mut out = ctx.run_ui(raw, |ui| view.ui(ui, &mut Asks::default()));
        if seen {
            paint.draw(&target, &ctx, out);
        } else {
            paint.textures(&mut out.textures_delta);
        }
    };
    frame(vec![], 0.0, false);
    frame(vec![], 0.05, false);
    for m in mouse {
        let at = pos2(m[0], m[1]);
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(vec![egui::Event::PointerMoved(at)], 0.05, false);
        frame(vec![press(true)], 0.05, false);
        frame(vec![press(false)], 0.05, false);
        frame(vec![egui::Event::PointerGone], 0.05, false);
    }
    let steps = (seconds * 30.0).ceil().max(4.0) as usize;
    for i in 1..=steps {
        let dt = seconds.max(0.1) / steps as f64;
        if live {
            std::thread::sleep(Duration::from_secs_f64(dt));
        }
        frame(vec![], dt, i == steps);
    }
    let row = (width * 4).next_multiple_of(256);
    let buffer = paint.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * height) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut encoder = paint.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
        target.size(),
    );
    paint.queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    paint.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
    let data = slice.get_mapped_range().map_err(|e| format!("{e:?}"))?;
    let bytes: Vec<u8> = data.chunks(row as usize).flat_map(|r| r[..width as usize * 4].iter().copied()).collect();
    let mut image = image::RgbaImage::from_raw(width, height, bytes).ok_or("wrong size")?;
    image.pixels_mut().for_each(|p| p.0[3] = 255);
    look::forget();
    image.save(file).map_err(|e| e.to_string())
}

/// Bring the window of the program that is open already to the front.
#[cfg(windows)]
pub fn to_front(title: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> isize;
        fn ShowWindow(window: isize, how: i32) -> i32;
        fn SetForegroundWindow(window: isize) -> i32;
    }
    let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
    // SAFETY: the title ends with a zero, and a window that is gone is refused without harm.
    unsafe {
        let w = FindWindowW(std::ptr::null(), title.as_ptr());
        if w != 0 {
            ShowWindow(w, 9);
            SetForegroundWindow(w);
        }
    }
}
#[cfg(not(windows))]
pub fn to_front(_: &str) {}
