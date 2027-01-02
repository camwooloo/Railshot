//! Reads gamepads, on a thread of its own, so that a game without one pays nothing and no press waits for a picture.
//!
//! All gamepads that are connected count as one, and they can come and go at any time. Only engines with an open window
//! read them. On other systems than Windows there is none, which is enough to look at the program there.

use crate::controls::Maker;
use glam::Vec2;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

/// How a gamepad is held right now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held {
    /// What is written on the device, or nothing when none is connected.
    pub name: Option<String>,
    pub maker: Maker,
    pub buttons: HashSet<&'static str>,
    /// Left and right. Right and up are positive.
    pub sticks: [Vec2; 2],
    pub triggers: [f32; 2],
}

/// What has happened since the last time somebody asked.
#[derive(Clone, Debug, Default)]
pub struct News {
    /// In their order, so that a quick tap between two frames isn't lost.
    pub presses: Vec<(&'static str, bool)>,
    pub held: Held,
}

#[derive(Default)]
struct Shared {
    fresh: AtomicBool,
    stop: AtomicBool,
    news: Mutex<News>,
}

pub struct Pad {
    shared: Arc<Shared>,
    shake: Sender<[f32; 3]>,
}

impl Pad {
    pub fn start() -> Self {
        let shared = Arc::new(Shared::default());
        let (shake, shakes) = channel();
        #[cfg(windows)]
        {
            let shared = shared.clone();
            let _ = std::thread::Builder::new()
                .name("gamepad".into())
                .spawn(move || device::read(&shared, &shakes));
        }
        #[cfg(not(windows))]
        drop(shakes);
        Self { shared, shake }
    }

    /// Nothing when nothing has happened, which is what every frame asks first.
    pub fn take(&self) -> Option<News> {
        if !self.shared.fresh.swap(false, Ordering::Acquire) {
            return None;
        }
        let mut news = self.shared.news.lock().ok()?;
        Some(News {
            presses: std::mem::take(&mut news.presses),
            held: news.held.clone(),
        })
    }

    /// Shake it: strong, fine, and for how many seconds. A new one takes the place of the last.
    pub fn shake(&self, how: [f32; 3]) {
        let _ = self.shake.send(how);
    }
}

impl Drop for Pad {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
    }
}

#[cfg(windows)]
mod device {
    use super::{Held, Shared};
    use crate::controls::Maker;
    use gilrs::ev::filter::{Filter as _, axis_dpad_to_button};
    use gilrs::ff::{BaseEffect, BaseEffectType, Effect, EffectBuilder, Repeat, Replay, Ticks};
    use gilrs::{Axis, Button, EventType, GamepadId, Gilrs, GilrsBuilder};
    use std::sync::atomic::Ordering;
    use std::sync::mpsc::Receiver;
    use std::time::Duration;

    fn name(b: Button) -> Option<&'static str> {
        Some(match b {
            Button::South => "pad_a",
            Button::East => "pad_b",
            Button::West => "pad_x",
            Button::North => "pad_y",
            Button::LeftTrigger => "pad_lb",
            Button::RightTrigger => "pad_rb",
            Button::Select => "pad_back",
            Button::Start => "pad_start",
            Button::Mode => "pad_guide",
            Button::LeftThumb => "pad_ls",
            Button::RightThumb => "pad_rs",
            Button::DPadUp => "pad_up",
            Button::DPadDown => "pad_down",
            Button::DPadLeft => "pad_left",
            Button::DPadRight => "pad_right",
            Button::C | Button::Z => "pad_touch",
            _ => return None,
        })
    }

    fn who(pads: &Gilrs, id: GamepadId) -> (Option<String>, Maker) {
        let g = pads.gamepad(id);
        let maker = match g.vendor_id() {
            Some(0x054c) => Maker::PlayStation,
            Some(0x057e) => Maker::Nintendo,
            _ => Maker::Xbox,
        };
        (Some(g.name().to_string()), maker)
    }

    fn effect(pads: &mut Gilrs, [strong, fine, seconds]: [f32; 3]) -> Option<Effect> {
        let able: Vec<GamepadId> = pads
            .gamepads()
            .filter(|(_, g)| g.is_ff_supported())
            .map(|(id, _)| id)
            .collect();
        if able.is_empty() || strong.max(fine) <= 0.0 || seconds <= 0.0 {
            return None;
        }
        let time = Ticks::from_ms((seconds * 1000.0) as u32);
        let part = |kind| BaseEffect {
            kind,
            scheduling: Replay {
                play_for: time,
                ..Default::default()
            },
            ..Default::default()
        };
        let most = |v: f32| (v.clamp(0.0, 1.0) * 65535.0) as u16;
        let made = EffectBuilder::new()
            .add_effect(part(BaseEffectType::Strong {
                magnitude: most(strong),
            }))
            .add_effect(part(BaseEffectType::Weak {
                magnitude: most(fine),
            }))
            .repeat(Repeat::For(time))
            .gamepads(&able)
            .finish(pads)
            .ok()?;
        made.play().ok()?;
        Some(made)
    }

    pub fn read(shared: &Shared, shakes: &Receiver<[f32; 3]>) {
        // The dead zone is ours, so that it is the same for every gamepad and goes in all directions.
        let Ok(mut pads) = GilrsBuilder::new().with_default_filters(false).build() else {
            return;
        };
        let mut held = Held::default();
        let mut playing = None;
        let mut presses = vec![];
        if let Some(id) = pads.gamepads().next().map(|(id, _)| id) {
            (held.name, held.maker) = who(&pads, id);
            tell(shared, &held, &mut presses);
        }
        while !shared.stop.load(Ordering::Acquire) {
            // Shaking has to begin at once, but only where there is something to shake.
            let wait = Duration::from_millis(if held.name.is_some() { 8 } else { 250 });
            let event = pads
                .next_event_blocking(Some(wait))
                .filter_ev(&axis_dpad_to_button, &mut pads);
            if let Some(how) = shakes.try_iter().last() {
                // The old one ends as it is dropped.
                drop(playing.take());
                playing = effect(&mut pads, how);
            }
            let Some(event) = event else { continue };
            let before = held.clone();
            match event.event {
                EventType::ButtonPressed(b, _) => {
                    if let Some(n) = name(b).filter(|n| held.buttons.insert(n)) {
                        presses.push((n, true));
                    }
                }
                EventType::ButtonReleased(b, _) => {
                    if let Some(n) = name(b).filter(|n| held.buttons.remove(n)) {
                        presses.push((n, false));
                    }
                }
                EventType::ButtonChanged(Button::LeftTrigger2, v, _) => held.triggers[0] = v,
                EventType::ButtonChanged(Button::RightTrigger2, v, _) => held.triggers[1] = v,
                EventType::AxisChanged(Axis::LeftStickX, v, _) => held.sticks[0].x = v,
                EventType::AxisChanged(Axis::LeftStickY, v, _) => held.sticks[0].y = v,
                EventType::AxisChanged(Axis::RightStickX, v, _) => held.sticks[1].x = v,
                EventType::AxisChanged(Axis::RightStickY, v, _) => held.sticks[1].y = v,
                EventType::Disconnected => {
                    // Nothing may stay pressed when a cable comes off.
                    presses.extend(held.buttons.drain().map(|n| (n, false)));
                    held = Held::default();
                    if let Some(id) = pads.gamepads().next().map(|(id, _)| id) {
                        (held.name, held.maker) = who(&pads, id);
                    }
                }
                _ => {}
            }
            if event.event != EventType::Disconnected {
                (held.name, held.maker) = who(&pads, event.id);
            }
            if held != before {
                tell(shared, &held, &mut presses);
            }
        }
    }

    fn tell(shared: &Shared, held: &Held, presses: &mut Vec<(&'static str, bool)>) {
        if let Ok(mut news) = shared.news.lock() {
            news.held = held.clone();
            // Nobody asks while the window is hidden.
            if news.presses.len() < 1000 {
                news.presses.append(presses);
            }
            presses.clear();
            shared.fresh.store(true, Ordering::Release);
        }
    }
}
