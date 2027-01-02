//! Keys of each action, with two slots per action. Codes: the Windows ones (1 to 254) and the mouse wheel.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Action {
    Forward,
    Back,
    Left,
    Right,
    Jump,
    Crouch,
    Walk,
    Primary,
    Secondary,
    Melee,
    LastWeapon,
    NextWeapon,
    PreviousWeapon,
    Fire,
    Aim,
    Reload,
    Inspect,
    Use,
    Spike,
    AbilityC,
    AbilityQ,
    AbilityE,
    Ultimate,
    Shop,
    Scoreboard,
    Chat,
    Restart,
    Map,
}

pub const ACTIONS: usize = 28;
pub const WHEEL_UP: i32 = 256;
pub const WHEEL_DOWN: i32 = 257;
pub const KEYS: i32 = 258;

pub fn is_wheel(key: i32) -> bool {
    key == WHEEL_UP || key == WHEEL_DOWN
}

/// The place of the next weapon there is, in the way of `turn`. At the ends it stays, or `wraps` to the other one.
pub fn slot_after(slot: usize, turn: i32, wraps: bool, has: [bool; 3]) -> usize {
    let n = has.len() as i32;
    let mut q = slot as i32 + turn;
    for _ in 0..n {
        if !wraps && !(0..n).contains(&q) {
            break;
        }
        let s = q.rem_euclid(n) as usize;
        if has[s] {
            return s;
        }
        q += turn;
    }
    slot
}

pub struct ActionInfo {
    /// Name in the settings file.
    pub key: &'static str,
    pub name: &'static str,
    pub standard: i32,
}

const fn info(key: &'static str, name: &'static str, standard: i32) -> ActionInfo {
    ActionInfo {
        key,
        name,
        standard,
    }
}

/// In the order of `Action`.
pub static ACTION_INFOS: [ActionInfo; ACTIONS] = [
    info("forward", "Forward", b'W' as i32),
    info("back", "Back", b'S' as i32),
    info("left", "Left", b'A' as i32),
    info("right", "Right", b'D' as i32),
    info("jump", "Jump", 0x20),
    info("crouch", "Crouch", 0xA2),
    info("walk", "Walk", 0xA0),
    info("primary", "Equip Primary Weapon", b'1' as i32),
    info("secondary", "Equip Secondary Weapon", b'2' as i32),
    info("melee", "Equip Melee Weapon", b'3' as i32),
    info("last_weapon", "Equip Last Used Weapon", 0),
    info("next_weapon", "Equip Next Weapon", WHEEL_UP),
    info("previous_weapon", "Equip Previous Weapon", WHEEL_DOWN),
    info("fire", "Primary Fire", 0x01),
    info("aim", "Alternate Fire / Aim Down Sights", 0x02),
    info("reload", "Reload", b'R' as i32),
    info("inspect", "Inspect Weapon", b'Y' as i32),
    info("use", "Use Object (Doors)", b'F' as i32),
    info("spike", "Use the Charge (Plant, Defuse)", b'4' as i32),
    info("ability1", "Use/Equip Ability: 1", b'C' as i32),
    info("ability2", "Use/Equip Ability: 2", b'Q' as i32),
    info("signature", "Use/Equip Ability: Signature", b'E' as i32),
    info("ultimate", "Use/Equip Ability: Ultimate", b'X' as i32),
    info("shop", "Weapon Menu", b'B' as i32),
    info("scoreboard", "Show Scoreboard", 0x09),
    info("chat", "Open Chat", 0x0D),
    info("restart", "Restart the Match", 0x74),
    info("map", "Open the Map", b'M' as i32),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keys(pub [[i32; 2]; ACTIONS]);

impl Default for Keys {
    fn default() -> Self {
        Self(std::array::from_fn(|i| [ACTION_INFOS[i].standard, 0]))
    }
}

impl Keys {
    pub fn of(&self, action: Action) -> [i32; 2] {
        self.0[action as usize]
    }

    /// A key does a single action: it leaves where it was.
    pub fn bind(&mut self, action: usize, place: usize, key: i32) {
        if key != 0 {
            for k in self.0.as_flattened_mut() {
                if *k == key {
                    *k = 0;
                }
            }
        }
        self.0[action][place] = key;
    }
}

pub fn key_name(k: i32) -> String {
    let name = match k {
        0 => "-",
        WHEEL_UP => "Mouse Wheel Up",
        WHEEL_DOWN => "Mouse Wheel Down",
        0x01 => "Left Mouse Button",
        0x02 => "Right Mouse Button",
        0x04 => "Middle Mouse Button",
        0x05 => "Mouse Button 4",
        0x06 => "Mouse Button 5",
        0x20 => "Space Bar",
        0xA0 => "Left Shift",
        0xA1 => "Right Shift",
        0xA2 => "Left Ctrl",
        0xA3 => "Right Ctrl",
        0xA4 => "Left Alt",
        0xA5 => "Right Alt",
        0x09 => "Tab",
        0x14 => "Caps Lock",
        0x0D => "Enter",
        0x08 => "Backspace",
        0x26 => "Up",
        0x28 => "Down",
        0x25 => "Left",
        0x27 => "Right",
        0x2D => "Insert",
        0x2E => "Delete",
        0x24 => "Home",
        0x23 => "End",
        0x21 => "Page Up",
        0x22 => "Page Down",
        0x13 => "Pause",
        0x91 => "Scroll Lock",
        0x90 => "Num Lock",
        0x5B => "Left Win",
        0x5C => "Right Win",
        0x5D => "Menu",
        0x6A => "Num *",
        0x6B => "Num +",
        0x6D => "Num -",
        0x6E => "Num .",
        0x6F => "Num /",
        0x60..=0x69 => return format!("Num {}", k - 0x60),
        0x70..=0x87 => return format!("F{}", k - 0x70 + 1),
        0x30..=0x39 | 0x41..=0x5A => return char::from(k as u8).into(),
        _ => {
            return printed(k as u32)
                .filter(|c| *c > ' ')
                .map_or_else(|| format!("Key {k}"), |c| c.into());
        }
    };
    name.into()
}

/// The others change place with the keyboard: what is printed on it applies.
#[cfg(windows)]
fn printed(key: u32) -> Option<char> {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MapVirtualKeyW(code: u32, kind: u32) -> u32;
    }
    const TO_CHAR: u32 = 2;
    // SAFETY: it takes two numbers and gives back another.
    char::from_u32(unsafe { MapVirtualKeyW(key, TO_CHAR) } & 0x7FFF)
}

/// Without Windows, the ones of an American keyboard.
#[cfg(not(windows))]
fn printed(key: u32) -> Option<char> {
    Some(match key {
        0xBA => ';',
        0xBB => '=',
        0xBC => ',',
        0xBD => '-',
        0xBE => '.',
        0xBF => '/',
        0xC0 => '`',
        0xDB => '[',
        0xDC => '\\',
        0xDD => ']',
        0xDE => '\'',
        _ => return None,
    })
}

/// Toggle or hold: returns whether the action applies now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Toggle {
    pub on: bool,
    pub before: bool,
}

impl Toggle {
    pub fn step(&mut self, pressed: bool, toggle: bool) -> bool {
        if !toggle {
            self.on = pressed;
        } else if pressed && !self.before {
            self.on = !self.on;
        }
        self.before = pressed;
        self.on
    }
}

#[cfg(test)]
mod next_weapon_tests {
    use super::slot_after;

    #[test]
    fn the_wheel_finds_the_next_weapon() {
        let all = [true; 3];
        assert_eq!(slot_after(0, 1, false, all), 1);
        assert_eq!(slot_after(2, 1, false, all), 2);
        assert_eq!(slot_after(2, 1, true, all), 0);
        assert_eq!(slot_after(0, -1, true, all), 2);
        assert_eq!(slot_after(0, 1, false, [true, false, true]), 2);
        assert_eq!(slot_after(2, -1, false, [false, false, true]), 2);
    }
}
