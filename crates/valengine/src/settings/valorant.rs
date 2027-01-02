//! Reads the player's local VALORANT settings (sensitivity, toggles, hand, blood, tracers, enemy highlight color, crosshairs and key
//! bindings). Files are only read, never written.
use crate::math::clamp;
use crate::settings::keys::{Action, KEYS, Keys, WHEEL_DOWN, WHEEL_UP};
use crate::settings::{MAX_CROSSHAIRS, Settings};
use crate::ui::crosshair::{COLORS, Crosshair, CrosshairLayer, CrosshairLines};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ValorantImport {
    pub account: String,
    pub sens: bool,
    pub crosshairs: usize,
    pub keys: usize,
}

/// `None` when LOCALAPPDATA is not set.
pub fn config_folder() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    Some(
        PathBuf::from(local)
            .join("VALORANT")
            .join("Saved")
            .join("Config"),
    )
}

fn settings_file(account: &Path) -> PathBuf {
    account.join("Windows").join("RiotUserSettings.ini")
}

fn keys_file(account: &Path) -> PathBuf {
    account.join("WindowsClient").join("BackupKeybinds.json")
}

/// Folders of the accounts that have settings, the most recently modified first.
pub fn accounts(config: &Path) -> Vec<PathBuf> {
    let Ok(all) = std::fs::read_dir(config) else {
        return Vec::new();
    };
    let when = |f: PathBuf| f.metadata().and_then(|m| m.modified()).ok();
    let mut found: Vec<_> = all
        .flatten()
        .map(|f| f.path())
        .filter(|f| settings_file(f).is_file())
        // the keys are written on every visit to the game, and the settings only when they change
        .map(|f| (when(settings_file(&f)).max(when(keys_file(&f))), f))
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    found.into_iter().map(|(_, f)| f).collect()
}

/// Reads the account that played last.
pub fn import_latest(settings: &mut Settings) -> Result<ValorantImport, String> {
    let account = config_folder().and_then(|c| accounts(&c).into_iter().next());
    let account = account.ok_or("No local VALORANT settings found on this PC.")?;
    import(settings, &account)
}

fn is_space(c: char) -> bool {
    c.is_ascii_whitespace() || c == '\x0b'
}

/// Lines such as EAresFloatSettingName::MouseSensitivity=0.4
fn read_ini(text: &str) -> HashMap<&str, &str> {
    text.lines()
        .filter_map(|l| {
            let (name, value) = l.split_once('=')?;
            let (_, key) = name.split_once("::")?;
            let key = key.trim_matches(is_space);
            (!key.is_empty()).then(|| (key, value.trim_matches(is_space)))
        })
        .collect()
}

fn number(text: &str) -> Option<f32> {
    text.parse().ok().filter(|v: &f32| v.is_finite())
}

fn flag(text: &str) -> Option<bool> {
    match text.to_ascii_lowercase().as_str() {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

fn set_flag(o: &Value, key: &str, to: &mut bool) {
    if let Some(v) = o.get(key).and_then(Value::as_bool) {
        *to = v;
    }
}

fn set_number(o: &Value, key: &str, to: &mut f32, lo: f32, hi: f32, whole: bool) {
    let Some(f) = o.get(key) else { return };
    let v = f.as_f64().map_or(*to, |v| v as f32);
    let v = clamp(v, lo, hi);
    *to = if whole {
        v.round()
    } else {
        (v * 1000.0).round() / 1000.0
    };
}

fn text<'a>(o: &'a Value, key: &str) -> &'a str {
    o.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn pack(color: Option<&Value>) -> u32 {
    ["r", "g", "b", "a"].iter().fold(0, |all, k| {
        let v = color.and_then(|c| c.get(k)).and_then(Value::as_f64);
        all << 8 | v.unwrap_or(255.0).round().clamp(0.0, 255.0) as u32
    })
}

/// The number of the color, its value, and whether it is the player's own.
fn read_color(o: &Value, own: &str, color: &str, custom: &str) -> (i32, u32, bool) {
    if o.get(own).and_then(Value::as_bool).unwrap_or(false) {
        return (8, pack(o.get(custom)), true);
    }
    let rgba = pack(o.get(color));
    match COLORS.iter().position(|c| *c == rgba >> 8) {
        Some(i) => (i as i32, rgba, false),
        None => (8, rgba, true),
    }
}

fn read_lines(o: Option<&Value>, l: &mut CrosshairLines, longest: f32, farthest: f32) {
    let Some(o) = o.filter(|o| o.is_object()) else {
        return;
    };
    set_flag(o, "bShowLines", &mut l.shows);
    set_number(o, "lineThickness", &mut l.thickness, 0.0, 10.0, true);
    set_number(o, "lineLength", &mut l.length, 0.0, longest, true);
    l.vertical = l.length;
    set_flag(o, "bAllowVertScaling", &mut l.separate);
    if l.separate {
        set_number(o, "lineLengthVertical", &mut l.vertical, 0.0, 20.0, true);
    }
    set_number(o, "lineOffset", &mut l.offset, 0.0, farthest, true);
    set_number(o, "opacity", &mut l.opacity, 0.0, 1.0, false);
    set_flag(o, "bShowMovementError", &mut l.movement);
    set_flag(o, "bShowShootingError", &mut l.shot);
    set_number(
        o,
        "movementErrorScale",
        &mut l.movement_scale,
        0.0,
        3.0,
        false,
    );
    set_number(o, "firingErrorScale", &mut l.firing_scale, 0.0, 3.0, false);
}

fn read_layer(o: Option<&Value>, m: &mut CrosshairLayer) {
    let Some(o) = o.filter(|o| o.is_object()) else {
        return;
    };
    (m.color, m.rgba, m.custom_color) = read_color(o, "bUseCustomColor", "color", "colorCustom");
    set_flag(o, "bHasOutline", &mut m.outline);
    set_number(
        o,
        "outlineThickness",
        &mut m.outline_thickness,
        1.0,
        6.0,
        true,
    );
    set_number(o, "outlineOpacity", &mut m.outline_opacity, 0.0, 1.0, false);
    set_flag(o, "bDisplayCenterDot", &mut m.point);
    set_number(o, "centerDotSize", &mut m.dot_thickness, 1.0, 6.0, true);
    set_number(o, "centerDotOpacity", &mut m.dot_opacity, 0.0, 1.0, false);
    set_flag(o, "bFixMinErrorAcrossWeapons", &mut m.no_min_error);
    read_lines(o.get("innerLines"), &mut m.inside, 20.0, 20.0);
    read_lines(o.get("outerLines"), &mut m.outside, 10.0, 40.0);
}

fn read_crosshair(o: &Value, index: usize) -> Crosshair {
    let mut c = Crosshair::default();
    let name = text(o, "profileName").replace(['\t', '\r', '\n'], " ");
    let name = name.trim_matches(is_space);
    c.name = if name.is_empty() {
        format!("Profile {}", index + 1)
    } else {
        name.into()
    };
    set_flag(o, "bUsePrimaryCrosshairForADS", &mut c.primary_when_aiming);
    set_flag(o, "bUseCustomCrosshairOnAllPrimary", &mut c.primary_for_all);
    set_flag(o, "bUseAdvancedOptions", &mut c.advanced);
    let primary = o.get("primary");
    read_layer(primary, &mut c.primary);
    if let Some(p) = primary {
        set_flag(p, "bFadeCrosshairWithFiringError", &mut c.fade_on_shot);
        set_flag(p, "bShowSpectatedPlayerCrosshair", &mut c.spectated);
    }
    if !c.primary_when_aiming {
        read_layer(o.get("aDS"), &mut c.sight);
    }
    if let Some(s) = o.get("sniper").filter(|s| s.is_object()) {
        let to = &mut c.scope;
        (to.color, to.rgba, to.custom_color) = read_color(
            s,
            "bUseCustomCenterDotColor",
            "centerDotColor",
            "centerDotColorCustom",
        );
        set_flag(s, "bDisplayCenterDot", &mut to.point);
        set_number(s, "centerDotSize", &mut to.size, 0.0, 4.0, false);
        set_number(s, "centerDotOpacity", &mut to.opacity, 0.0, 1.0, false);
    }
    c
}

/// The names of the game's DefaultInput.ini. Equip Spike (Activate_Level) has no key of its own here.
fn action_of(name: &str) -> Option<Action> {
    use Action::*;
    Some(match name {
        "PrimaryTrigger" => Fire,
        "SecondaryTrigger" => Aim,
        "Reload" => Reload,
        "Jump" => Jump,
        "Crouch" => Crouch,
        "Walk" => Walk,
        "Activate_Primary" => Primary,
        "Activate_Secondary" => Secondary,
        "Activate_Melee" => Melee,
        "EquipLastUsed" => LastWeapon,
        "NextWeapon" => NextWeapon,
        "PrevWeapon" => PreviousWeapon,
        "Activate_GrenadeAbility" => AbilityC,
        "Activate_Ability1" => AbilityQ,
        "Activate_Ability2" => AbilityE,
        "Activate_Ultimate" => Ultimate,
        "Inspect" => Inspect,
        "UseObject" => Use,
        "UseAlternateObject" => Spike,
        "ToggleShop" => Shop,
        "ShowScoreboard" => Scoreboard,
        "TeamChat" => Chat,
        _ => return None,
    })
}

fn key_of(name: &str) -> Option<i32> {
    if let [letter @ b'A'..=b'Z'] = name.as_bytes() {
        return Some(i32::from(*letter));
    }
    const DIGITS: [&str; 10] = [
        "Zero", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine",
    ];
    let digit = |n: &str| DIGITS.iter().position(|d| *d == n).map(|d| d as i32);
    if let Some(d) = digit(name) {
        return Some(0x30 + d);
    }
    if let Some(d) = name.strip_prefix("NumPad").and_then(digit) {
        return Some(0x60 + d);
    }
    if let Some(f) = name.strip_prefix('F').and_then(|f| f.parse::<i32>().ok()) {
        return (1..=12).contains(&f).then_some(0x6F + f);
    }
    Some(match name {
        "None" => 0,
        "LeftMouseButton" => 0x01,
        "RightMouseButton" => 0x02,
        "MiddleMouseButton" => 0x04,
        "ThumbMouseButton" => 0x05,
        "ThumbMouseButton2" => 0x06,
        "MouseScrollUp" => WHEEL_UP,
        "MouseScrollDown" => WHEEL_DOWN,
        "BackSpace" => 0x08,
        "Tab" => 0x09,
        "Enter" => 0x0D,
        "Pause" => 0x13,
        "CapsLock" => 0x14,
        "SpaceBar" => 0x20,
        "PageUp" => 0x21,
        "PageDown" => 0x22,
        "End" => 0x23,
        "Home" => 0x24,
        "Left" => 0x25,
        "Up" => 0x26,
        "Right" => 0x27,
        "Down" => 0x28,
        "Insert" => 0x2D,
        "Delete" => 0x2E,
        "Multiply" => 0x6A,
        "Add" => 0x6B,
        "Subtract" => 0x6D,
        "Decimal" => 0x6E,
        "Divide" => 0x6F,
        "NumLock" => 0x90,
        "ScrollLock" => 0x91,
        "LeftShift" => 0xA0,
        "RightShift" => 0xA1,
        "LeftControl" => 0xA2,
        "RightControl" => 0xA3,
        "LeftAlt" => 0xA4,
        "RightAlt" => 0xA5,
        "Semicolon" => 0xBA,
        "Equals" => 0xBB,
        "Comma" => 0xBC,
        "Hyphen" => 0xBD,
        "Period" => 0xBE,
        "Slash" => 0xBF,
        "Tilde" => 0xC0,
        "LeftBracket" => 0xDB,
        "Backslash" => 0xDC,
        "RightBracket" => 0xDD,
        "Apostrophe" => 0xDE,
        _ => return None,
    })
}

/// A key of a single agent ("characterName") is not the one of all of them.
fn is_for_all(entry: &Value) -> bool {
    matches!(text(entry, "characterName"), "" | "None")
}

/// With Shift, Ctrl or Alt: there is no such key here, and the standard one stays.
fn is_combination(entry: &Value) -> bool {
    ["shift", "ctrl", "alt", "cmd"]
        .iter()
        .any(|k| entry.get(k).and_then(Value::as_bool).unwrap_or(false))
}

/// The file only has what differs from the standard keys of the game, which are the ones here too. How many differ.
fn import_keys(keys: &mut Keys, file: &Path) -> usize {
    const RESTART: usize = Action::Restart as usize;
    let root = std::fs::read(file)
        .ok()
        .and_then(|t| serde_json::from_slice::<Value>(&t).ok());
    let Some(root) = root.filter(Value::is_object) else {
        return 0;
    };
    let mut next = Keys::default();
    next.0[RESTART] = [0, 0];
    let mut bind = |action: Option<Action>, entry: &Value| {
        let slot = entry.get("bindIndex").and_then(Value::as_f64);
        let code = key_of(text(entry, "key")).filter(|k| *k < KEYS);
        if let (Some(a), Some(slot), Some(code)) = (action, slot, code)
            && matches!(slot as i32, 0 | 1)
        {
            next.bind(a as usize, slot as usize, code);
        }
    };
    let list = |key: &str| {
        root.get(key)
            .and_then(Value::as_array)
            .map_or(&[][..], |v| &v[..])
    };
    for entry in list("actionMappings") {
        if is_for_all(entry) && !is_combination(entry) {
            bind(action_of(text(entry, "name")), entry);
        }
    }
    for entry in list("axisMappings") {
        let ahead = entry.get("scale").and_then(Value::as_f64).unwrap_or(1.0) >= 0.0;
        let action = match (text(entry, "name"), ahead) {
            ("MoveForward", true) => Action::Forward,
            ("MoveForward", false) => Action::Back,
            ("MoveRight", true) => Action::Right,
            ("MoveRight", false) => Action::Left,
            _ => continue,
        };
        if is_for_all(entry) {
            bind(Some(action), entry);
        }
    }

    // VALORANT has no drill to restart: that key stays as it was, unless the game uses it for something else
    for (s, k) in keys.0[RESTART].into_iter().enumerate() {
        if k != 0 && !next.0.as_flattened().contains(&k) {
            next.0[RESTART][s] = k;
        }
    }
    let mut base = Keys::default();
    base.0[RESTART] = next.0[RESTART];
    *keys = next;
    let pairs = keys.0.as_flattened().iter().zip(base.0.as_flattened());
    pairs.filter(|(a, b)| a != b).count()
}

/// Reads the folder of one account. On failure the settings are left unchanged, and the error explains why.
pub fn import(settings: &mut Settings, account: &Path) -> Result<ValorantImport, String> {
    let content = std::fs::read(settings_file(account))
        .map_err(|_| "Could not read VALORANT settings file.")?;
    let content = String::from_utf8_lossy(&content);
    let ini = read_ini(&content);
    if ini.is_empty() {
        return Err("The VALORANT settings file is empty.".into());
    }
    let mut result = ValorantImport::default();
    let mut next = settings.clone();

    // The file only has what differs from the standard of the game: what is missing is the standard, read from the setting of that name
    // in the game files (/Game/Settings/DataAssets).
    let read_number = |key: &str, to: &mut f32, lo: f32, digits: f32| {
        let v = ini.get(key).map_or(Some(1.0), |t| number(t));
        if let Some(v) = v {
            *to = (clamp(v, lo, 10.0) * digits).round() / digits;
        }
        v.is_some()
    };
    let read_flag = |key: &str, to: &mut f32, standard: bool, invert: bool| {
        if let Some(b) = ini.get(key).map_or(Some(standard), |t| flag(t)) {
            *to = f32::from(u8::from(b != invert));
        }
    };
    result.sens = read_number("MouseSensitivity", &mut next.sens, 0.001, 10000.0);
    read_number("MouseSensitivityADS", &mut next.ads_sens, 0.01, 1000.0);
    read_number("MouseSensitivityZoomed", &mut next.scope_sens, 0.01, 1000.0);
    read_flag("HoldInputForADS", &mut next.toggle_aim, false, true);
    read_flag(
        "HoldInputForSniperScopes",
        &mut next.toggle_scope,
        false,
        true,
    );
    read_flag("ToggleCrouch", &mut next.toggle_crouch, false, false);
    read_flag("ToggleWalk", &mut next.toggle_walk, false, false);
    read_flag("LeftHanded", &mut next.left_handed, false, false);
    read_flag(
        "AutoEquipPrioritizeStrongest",
        &mut next.auto_equip,
        false,
        false,
    );
    read_flag(
        "MouseWheelWrapsInventory",
        &mut next.cycle_wraps,
        false,
        false,
    );
    read_flag("ShowBulletTracers", &mut next.tracers, true, false);
    read_flag("ShowBlood", &mut next.blood, true, false);

    if let Some(mode) = ini.get("ColorBlindMode").map_or(Some(0.0), |t| number(t)) {
        // VALORANT: 0 Red, 1 Purple (Tritanopia), 2 Yellow (Deuteranopia), 3 Yellow (Protanopia)
        next.outline_color = match mode.round() as i32 {
            0 => 0.0,
            1 => 1.0,
            _ => 2.0,
        };
    }

    let mut saved = ini
        .get("SavedCrosshairProfileData")
        .and_then(|t| serde_json::from_str::<Value>(t).ok());
    if let Some(Value::String(inner)) = &saved {
        saved = serde_json::from_str(inner).ok();
    }
    if let Some(saved) = saved
        && let Some(profiles) = saved.get("profiles").and_then(Value::as_array)
    {
        let loaded: Vec<_> = profiles
            .iter()
            .take(MAX_CROSSHAIRS)
            .enumerate()
            .filter(|(_, p)| p.is_object())
            .map(|(i, p)| read_crosshair(p, i))
            .collect();
        if !loaded.is_empty() {
            let current = saved.get("currentProfile").and_then(Value::as_f64);
            let current = current.unwrap_or(0.0) as i32;
            next.current_crosshair = current.clamp(0, loaded.len() as i32 - 1) as f32;
            result.crosshairs = loaded.len();
            next.crosshairs = loaded;
        }
    }

    result.keys = import_keys(&mut next.keys, &keys_file(account));
    result.account = account
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into();
    *settings = next;
    Ok(result)
}
