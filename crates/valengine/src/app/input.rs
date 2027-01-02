//! What the window saw since the last frame, and what it means for whoever plays. Keys go by the numbers Windows gives them.
use crate::app::App;
use crate::settings::keys::{ACTIONS, Action, KEYS, WHEEL_DOWN, WHEEL_UP, is_wheel};
use std::ops::{Index, IndexMut};

const SHIFT: i32 = 0x10;
const CONTROL: i32 = 0x11;
const ALT: i32 = 0x12;
const ESCAPE: i32 = 0x1B;

/// Filled by the window before each frame.
#[derive(Clone, Debug)]
pub struct Input {
    pub focused: bool,
    /// Held now.
    pub down: [bool; 256],
    /// Counts of the mouse since the last frame, to the right and down.
    pub mouse: [i32; 2],
    /// Turns of the wheel since the last frame, up and down.
    pub wheel: [i32; 2],
    /// Something of the host takes what is typed.
    pub typing: bool,
    /// Where the mouse is in the window, in pixels. None: somewhere else.
    pub pointer: Option<[f32; 2]>,
    /// What was typed since the last frame.
    pub text: String,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            focused: true,
            down: [false; 256],
            mouse: [0; 2],
            wheel: [0; 2],
            typing: false,
            pointer: None,
            text: String::new(),
        }
    }
}

/// Something of each action.
#[derive(Clone, Copy, Debug, Default)]
pub struct ByAction([bool; ACTIONS]);

impl Index<Action> for ByAction {
    type Output = bool;
    fn index(&self, a: Action) -> &bool {
        &self.0[a as usize]
    }
}
impl IndexMut<Action> for ByAction {
    fn index_mut(&mut self, a: Action) -> &mut bool {
        &mut self.0[a as usize]
    }
}

pub(super) struct Hands {
    pub pressed: [bool; KEYS as usize],
    /// Applies now, with the wheel valid for one frame.
    pub valid: ByAction,
    /// Without the wheel, which turns and is over at once. It jumps, but it does not hold the jump.
    pub held: ByAction,
    pub clicked: ByAction,
    was_valid: ByAction,
    pub mouse: [i32; 2],
    pub typing: bool,
}

impl Default for Hands {
    fn default() -> Self {
        Self {
            pressed: [false; KEYS as usize],
            valid: ByAction::default(),
            held: ByAction::default(),
            clicked: ByAction::default(),
            was_valid: ByAction::default(),
            mouse: [0; 2],
            typing: false,
        }
    }
}

/// Waiting in the menu for a key of an action.
#[derive(Clone, Copy, Debug, Default)]
pub struct Capture {
    pub action: usize,
    pub place: usize,
    released: bool,
}

impl Capture {
    pub fn new(action: usize, place: usize) -> Self {
        Self {
            action,
            place,
            released: false,
        }
    }
}

impl App {
    pub(super) fn read_keys(&mut self, input: &Input) {
        let types = self.menu_types();
        let k = &mut self.keys;
        k.mouse = input.mouse;
        k.typing = input.typing || types;
        k.pressed = [false; KEYS as usize];
        for q in 1..255 {
            k.pressed[q] = input.focused && input.down[q];
        }
        let scrolls = self.chat.open && self.chat_shows() && !self.ui.shop_open;
        for (q, way) in [(0, WHEEL_UP), (1, WHEEL_DOWN)] {
            let turns = input.wheel[q];
            // with the chat open the wheel is only its own
            if scrolls && turns != 0 {
                let notches = if q == 1 { -turns } else { turns };
                if let Some(h) = &mut self.hud {
                    h.scroll_chat(notches as f32);
                }
            }
            self.keys.pressed[way as usize] = turns > 0 && !scrolls;
        }
        let (menu, shop) = (self.ui.menu_open, self.ui.shop_open);
        let k = &mut self.keys;
        (k.valid, k.held, k.clicked) = Default::default();
        let typing = shop && k.typing;
        for q in 0..ACTIONS {
            let mut turned = false;
            for key in self.settings.keys.0[q] {
                if key != 0 && k.pressed[key as usize] {
                    if is_wheel(key) {
                        turned = true;
                    } else {
                        k.held.0[q] = true;
                    }
                }
            }
            k.valid.0[q] = k.held.0[q] || turned;
            // with the buy menu open the player still walks, as in the game; the mouse and the other keys are of the menu
            let moves = q <= Action::Walk as usize || q == Action::Shop as usize;
            if typing || menu || shop && !moves {
                (k.valid.0[q], k.held.0[q]) = (false, false);
            }
            k.clicked.0[q] = k.valid.0[q] && (turned || !k.was_valid.0[q]);
        }
        k.was_valid = k.valid;
        if self.keys.clicked[Action::Chat] && self.chat_shows() {
            self.chat.open = !self.chat.open;
        }
        self.capture_key();
        if !menu && self.has_weapons && self.keys.clicked[Action::Shop] && (shop || self.may_buy())
        {
            self.ui.shop_open = !shop && self.editor.is_none();
        }
    }

    /// Choosing a key in the menu: waits for everything to be released and takes the first.
    fn capture_key(&mut self) {
        let Some(c) = &mut self.ui.capture else {
            return;
        };
        let other = |q: &i32| ![SHIFT, CONTROL, ALT, ESCAPE].contains(q);
        let pressed = &self.keys.pressed;
        let which = (1..KEYS).filter(other).find(|q| pressed[*q as usize]);
        if !self.ui.menu_open {
            self.ui.capture = None;
        } else if !c.released {
            c.released = which.is_none();
        } else if let Some(which) = which {
            self.settings.keys.bind(c.action, c.place, which);
            self.ui.capture = None;
            self.inventory = None;
        }
    }
}
