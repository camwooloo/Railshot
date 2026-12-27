//! The icon in the system tray. AI tools use the engine without a window, so this is how a person
//! sees that it is running, looks at it, and stops it.

use crate::app::Wake;
use winit::event_loop::EventLoopProxy;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TrayEvent {
    Open,
    Hide,
    Quit,
}

/// The number of the icon that `build.rs` puts into the program.
#[cfg(windows)]
const ICON: u16 = 1;

/// The icons for the title bar and the taskbar. Each size has its own drawing, so none is scaled here.
#[cfg(windows)]
pub fn dress(window: &winit::window::Window) {
    use winit::platform::windows::{IconExtWindows, WindowExtWindows};
    use winit::window::Icon;
    let scale = window.scale_factor();
    let icon = |side: f64| {
        let side = (side * scale).round() as u32;
        Icon::from_resource(ICON, Some(winit::dpi::PhysicalSize::new(side, side))).ok()
    };
    window.set_window_icon(icon(16.0));
    window.set_taskbar_icon(icon(32.0));
}

#[cfg(not(windows))]
pub fn dress(_: &winit::window::Window) {}

#[cfg(windows)]
pub struct Tray(#[expect(dead_code, reason = "the icon goes away when this is dropped")] tray_icon::TrayIcon);

#[cfg(windows)]
impl Tray {
    /// Must be called on the thread that runs the event loop.
    pub fn new(proxy: EventLoopProxy<Wake>, scale: f64) -> Result<Self, String> {
        use tray_icon::menu::{Menu, MenuEvent, MenuItem};
        use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

        let menu = Menu::new();
        let items = [("Open Railshot", TrayEvent::Open), ("Hide the window", TrayEvent::Hide), ("Quit", TrayEvent::Quit)];
        let mut known = vec![];
        for (name, event) in items {
            let item = MenuItem::new(name, true, None);
            menu.append(&item).map_err(|e| e.to_string())?;
            known.push((item.id().clone(), event));
        }
        let side = (16.0 * scale).round() as u32;
        let icon = Icon::from_resource(ICON, Some((side, side))).map_err(|e| e.to_string())?;
        let tray = TrayIconBuilder::new()
            .with_icon(icon)
            .with_tooltip("Railshot is running for an AI tool. Click to open it")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .map_err(|e| e.to_string())?;
        let clicks = proxy.clone();
        TrayIconEvent::set_event_handler(Some(move |e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                let _ = clicks.send_event(Wake::Tray(TrayEvent::Open));
            }
        }));
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            if let Some((_, event)) = known.iter().find(|k| k.0 == e.id) {
                let _ = proxy.send_event(Wake::Tray(*event));
            }
        })));
        Ok(Self(tray))
    }
}

#[cfg(not(windows))]
pub struct Tray;

#[cfg(not(windows))]
impl Tray {
    pub fn new(_: EventLoopProxy<Wake>, _: f64) -> Result<Self, String> {
        Err("there is no tray icon on this system yet".into())
    }
}
