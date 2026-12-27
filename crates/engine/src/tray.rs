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

const SIDE: u32 = 32;

/// A glowing crystal on dark stone, painted in code.
fn picture() -> Vec<u8> {
    let middle = (SIDE as f32 - 1.0) / 2.0;
    let mut rgba = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (dx, dy) = ((x as f32 - middle).abs(), (y as f32 - middle).abs());
            let corner = ((dx - 9.0).max(0.0).powi(2) + (dy - 9.0).max(0.0).powi(2)).sqrt();
            let plate = (7.0 - corner).clamp(0.0, 1.0);
            let crystal = dx / 7.5 + dy / 12.5;
            let glow = ((1.0 - crystal) * 6.0).clamp(0.0, 1.0);
            let heart = (1.0 - crystal * 1.7).clamp(0.0, 1.0);
            let mix = |stone: f32, ember: f32, hot: f32| {
                let c = ember + (hot - ember) * heart;
                (stone + (c - stone) * glow) as u8
            };
            rgba.extend([mix(26.0, 255.0, 255.0), mix(24.0, 90.0, 225.0), mix(28.0, 16.0, 160.0), (plate * 255.0) as u8]);
        }
    }
    rgba
}

pub fn window_icon() -> Option<winit::window::Icon> {
    winit::window::Icon::from_rgba(picture(), SIDE, SIDE).ok()
}

#[cfg(windows)]
pub struct Tray(#[expect(dead_code, reason = "the icon goes away when this is dropped")] tray_icon::TrayIcon);

#[cfg(windows)]
impl Tray {
    /// Must be called on the thread that runs the event loop.
    pub fn new(proxy: EventLoopProxy<Wake>) -> Result<Self, String> {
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
        let icon = Icon::from_rgba(picture(), SIDE, SIDE).map_err(|e| e.to_string())?;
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
    pub fn new(_: EventLoopProxy<Wake>) -> Result<Self, String> {
        Err("there is no tray icon on this system yet".into())
    }
}
