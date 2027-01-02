//! How busy the PC is with what its owner does, and how to stay out of the way.
//! Only the tray program measures it. The engines read what it has written down.
#![cfg_attr(not(windows), allow(dead_code))] // The tray is there only on Windows.

use crate::runs;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Another program that uses more of the graphics card than this is a game, or something as heavy.
const HEAVY: f32 = 40.0;
/// A program that fills the screen counts already when it uses this much. A film does not.
const HEAVY_FULLSCREEN: f32 = 12.0;
/// More than this on the graphics card spoils a measurement.
const QUIET: f32 = 50.0;
pub const LOOK_EVERY: Duration = Duration::from_secs(2);
/// Older numbers than this say nothing about now.
const FRESH: u64 = 12_000;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Load {
    pub time: u64,
    /// The owner of the PC is playing, or doing something as heavy.
    pub in_use: bool,
    /// The program that uses the graphics card most, other than Railshot.
    pub heaviest: String,
    pub heaviest_percent: f32,
    /// All programs but Railshot together.
    pub others_percent: f32,
    pub processor_percent: f32,
}

impl Load {
    pub fn now() -> Option<Self> {
        let text = std::fs::read_to_string(runs::home()?.join("pc.json")).ok()?;
        serde_json::from_str::<Self>(&text)
            .ok()
            .filter(|l| runs::clock().saturating_sub(l.time) < FRESH)
    }
    pub fn quiet(&self) -> bool {
        !self.in_use && self.others_percent < QUIET
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pace {
    /// A person looks at the window, or speed is being measured.
    Full,
    /// In the background: everything else on the PC goes first.
    Behind,
    /// In the background while the person needs the PC.
    Least,
}

/// Turns samples into a steady answer, so that a short peak changes nothing.
#[derive(Default)]
pub struct Steady {
    pub on: bool,
    against: u32,
}

impl Steady {
    pub fn add(&mut self, busy: bool) -> bool {
        self.against = if busy == self.on { 0 } else { self.against + 1 };
        if self.against >= if self.on { 5 } else { 2 } {
            (self.on, self.against) = (busy, 0);
        }
        self.on
    }
}

/// `programs`: the name of each program and how much of the graphics card it uses.
pub fn judge(programs: &[(String, f32)], fullscreen: bool) -> (Load, bool) {
    let others = programs
        .iter()
        .filter(|p| !p.0.to_lowercase().starts_with("railshot"));
    let mut load = Load::default();
    for (name, percent) in others {
        load.others_percent += percent;
        // Windows itself puts the picture of the screen together.
        if name != "dwm.exe" && *percent > load.heaviest_percent {
            (load.heaviest, load.heaviest_percent) = (name.clone(), *percent);
        }
    }
    let busy = load.heaviest_percent > if fullscreen { HEAVY_FULLSCREEN } else { HEAVY };
    (load, busy)
}

#[cfg(windows)]
mod windows {
    use super::Pace;
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    type Handle = *mut c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> Handle;
        fn SetPriorityClass(process: Handle, class: u32) -> i32;
        fn SetProcessInformation(
            process: Handle,
            class: i32,
            info: *const c_void,
            size: u32,
        ) -> i32;
        fn CreateToolhelp32Snapshot(what: u32, pid: u32) -> Handle;
        fn Process32FirstW(list: Handle, entry: *mut Program) -> i32;
        fn Process32NextW(list: Handle, entry: *mut Program) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
        fn GetSystemTimes(idle: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
        fn GetStdHandle(which: u32) -> Handle;
        fn SetHandleInformation(handle: Handle, mask: u32, flags: u32) -> i32;
        fn GlobalMemoryStatusEx(status: *mut Memory) -> i32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn AllowSetForegroundWindow(pid: u32) -> i32;
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHQueryUserNotificationState(state: *mut i32) -> i32;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn D3DKMTSetProcessSchedulingPriorityClass(process: Handle, class: i32) -> i32;
    }
    #[link(name = "pdh")]
    unsafe extern "system" {
        fn PdhOpenQueryW(source: *const u16, user: usize, query: *mut Handle) -> u32;
        fn PdhAddEnglishCounterW(
            query: Handle,
            path: *const u16,
            user: usize,
            counter: *mut Handle,
        ) -> u32;
        fn PdhCollectQueryData(query: Handle) -> u32;
        fn PdhGetFormattedCounterArrayW(
            counter: Handle,
            format: u32,
            size: *mut u32,
            count: *mut u32,
            items: *mut Item,
        ) -> u32;
        fn PdhCloseQuery(query: Handle) -> u32;
    }

    #[repr(C)]
    struct Memory {
        size: u32,
        load: u32,
        total: u64,
        rest: [u64; 6],
    }
    /// PROCESSENTRY32W
    #[repr(C)]
    struct Program {
        size: u32,
        usage: u32,
        pid: u32,
        heap: usize,
        module: u32,
        threads: u32,
        parent: u32,
        priority: i32,
        flags: u32,
        name: [u16; 260],
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Item {
        name: *const u16,
        status: u32,
        value: f64,
    }

    /// Memory of the PC in gigabytes.
    pub fn memory() -> u64 {
        let mut m = Memory {
            size: size_of::<Memory>() as u32,
            load: 0,
            total: 0,
            rest: [0; 6],
        };
        // SAFETY: the size of the struct is in it, as Windows asks.
        unsafe { GlobalMemoryStatusEx(&mut m) };
        m.total >> 30
    }

    pub fn set_pace(pace: Pace) {
        // Normal, below normal and idle, for the processor and for the graphics card.
        let (class, card) = match pace {
            Pace::Full => (0x20, 2),
            Pace::Behind => (0x4000, 1),
            Pace::Least => (0x40, 1),
        };
        // Version, what is controlled, state: run on the thrifty side of the processor.
        let thrift = [1u32, 1, (pace == Pace::Least) as u32];
        // SAFETY: this only changes our own process, and the array has the layout of PROCESS_POWER_THROTTLING_STATE.
        unsafe {
            let own = GetCurrentProcess();
            SetPriorityClass(own, class);
            SetProcessInformation(own, 4, thrift.as_ptr().cast(), size_of_val(&thrift) as u32);
            D3DKMTSetProcessSchedulingPriorityClass(own, card);
        }
    }

    /// Let another program of ours come to the front. Only works right after the person clicked in this one.
    pub fn let_forward(pid: u32) {
        // SAFETY: takes a number and nothing else.
        unsafe { AllowSetForegroundWindow(pid) };
    }

    /// Programs that this one starts must not hold on to its output, or whoever reads that waits for them too.
    pub fn keep_output() {
        for which in [-10i32, -11, -12] {
            // SAFETY: a missing handle is refused by Windows without harm.
            unsafe { SetHandleInformation(GetStdHandle(which as u32), 1, 0) };
        }
    }

    pub fn fullscreen() -> bool {
        let mut state = 0;
        // SAFETY: writes one number.
        unsafe { SHQueryUserNotificationState(&mut state) == 0 && (state == 2 || state == 3) }
    }

    /// The names of all programs. Asking each one for its name fails for those of Windows itself.
    pub fn programs() -> HashMap<u32, String> {
        let mut all = HashMap::new();
        // SAFETY: a struct of numbers may start as zeros. Its size is in it, as Windows asks, and the list is closed again.
        unsafe {
            let list = CreateToolhelp32Snapshot(2, 0);
            if list as isize == -1 {
                return all;
            }
            let mut p: Program = std::mem::zeroed();
            p.size = size_of::<Program>() as u32;
            let mut more = Process32FirstW(list, &mut p);
            while more != 0 {
                let length = p.name.iter().position(|c| *c == 0).unwrap_or(p.name.len());
                all.insert(p.pid, String::from_utf16_lossy(&p.name[..length]));
                more = Process32NextW(list, &mut p);
            }
            CloseHandle(list);
        }
        all
    }

    /// Looks at the same numbers as the Task Manager.
    pub struct Meter {
        query: Handle,
        counter: Handle,
        times: (u64, u64),
        names: HashMap<u32, String>,
    }

    impl Meter {
        pub fn new() -> Option<Self> {
            let path: Vec<u16> = "\\GPU Engine(*)\\Utilization Percentage\0"
                .encode_utf16()
                .collect();
            let (mut query, mut counter) = (null_mut(), null_mut());
            // SAFETY: the query is closed when the meter is dropped, and the path ends with a zero.
            unsafe {
                if PdhOpenQueryW(null(), 0, &mut query) != 0 {
                    return None;
                }
                if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0 {
                    PdhCloseQuery(query);
                    return None;
                }
                PdhCollectQueryData(query);
            }
            let mut m = Self {
                query,
                counter,
                times: (0, 0),
                names: HashMap::new(),
            };
            m.processor();
            Some(m)
        }

        /// The busy part of all processor cores since the last call, in percent.
        pub fn processor(&mut self) -> f32 {
            let (mut idle, mut kernel, mut user) = (0, 0, 0);
            // SAFETY: a FILETIME is two halves of one 64 bit number.
            unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
            // Kernel time has the idle time in it.
            let all = kernel + user;
            let (di, da) = (
                idle.wrapping_sub(self.times.0),
                all.wrapping_sub(self.times.1),
            );
            self.times = (idle, all);
            if da == 0 {
                0.0
            } else {
                (100.0 * (1.0 - di as f64 / da as f64)) as f32
            }
        }

        /// What each program has used of the graphics card since the last call, in percent.
        pub fn graphics(&mut self) -> Vec<(String, f32)> {
            const DOUBLE: u32 = 0x200;
            let (mut size, mut count) = (0, 0);
            let mut by_pid: HashMap<u32, f32> = HashMap::new();
            // SAFETY: the first call asks for the size in bytes, and the buffer has at least that. The names point into it.
            unsafe {
                if PdhCollectQueryData(self.query) != 0 {
                    return vec![];
                }
                PdhGetFormattedCounterArrayW(
                    self.counter,
                    DOUBLE,
                    &mut size,
                    &mut count,
                    null_mut(),
                );
                let mut items = vec![
                    Item {
                        name: null(),
                        status: 0,
                        value: 0.0
                    };
                    size as usize / size_of::<Item>() + 1
                ];
                size = (items.len() * size_of::<Item>()) as u32;
                if PdhGetFormattedCounterArrayW(
                    self.counter,
                    DOUBLE,
                    &mut size,
                    &mut count,
                    items.as_mut_ptr(),
                ) != 0
                {
                    return vec![];
                }
                for i in items
                    .iter()
                    .take(count as usize)
                    .filter(|i| i.status <= 1 && i.value > 0.0)
                {
                    let length = (0..512).take_while(|n| *i.name.add(*n) != 0).count();
                    let name = String::from_utf16_lossy(std::slice::from_raw_parts(i.name, length));
                    // pid_1234_luid_0x0_0x0_phys_0_eng_0_engtype_3D
                    let pid = name
                        .strip_prefix("pid_")
                        .and_then(|n| n.split('_').next())
                        .and_then(|n| n.parse().ok());
                    if let (Some(pid), true) = (
                        pid,
                        name.contains("engtype_3D") || name.contains("engtype_Compute"),
                    ) {
                        *by_pid.entry(pid).or_default() += i.value as f32;
                    }
                }
            }
            by_pid.retain(|_, percent| *percent >= 1.0);
            // A number can be given to another program later.
            self.names.retain(|pid, _| by_pid.contains_key(pid));
            if by_pid.keys().any(|pid| !self.names.contains_key(pid)) {
                self.names = programs();
            }
            let mut by_name: HashMap<String, f32> = HashMap::new();
            for (pid, percent) in by_pid {
                let name = self
                    .names
                    .get(&pid)
                    .map_or("Another program", String::as_str);
                *by_name.entry(name.into()).or_default() += percent;
            }
            by_name.into_iter().collect()
        }
    }

    impl Drop for Meter {
        fn drop(&mut self) {
            // SAFETY: opened in `new`, and closed only here.
            unsafe { PdhCloseQuery(self.query) };
        }
    }
}

#[cfg(windows)]
pub use windows::*;

#[cfg(not(windows))]
mod elsewhere {
    pub fn memory() -> u64 {
        16
    }
    pub fn set_pace(_: super::Pace) {}
}
#[cfg(not(windows))]
pub use elsewhere::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_counts_and_a_film_or_our_own_tests_do_not() {
        let p = |n: &str, v| (n.to_string(), v);
        assert!(judge(&[p("Game.exe", 60.0), p("dwm.exe", 5.0)], false).1);
        assert!(judge(&[p("Game.exe", 15.0)], true).1);
        assert!(!judge(&[p("player.exe", 6.0)], true).1);
        let (load, busy) = judge(
            &[
                p("railshot.exe", 90.0),
                p("Railshot.exe", 9.0),
                p("dwm.exe", 50.0),
                p("web.exe", 3.0),
            ],
            false,
        );
        assert!(!busy && load.heaviest == "web.exe" && load.others_percent == 53.0);
    }

    #[test]
    fn a_short_peak_changes_nothing() {
        let mut s = Steady::default();
        assert!(!s.add(true) && !s.add(false) && !s.add(true) && s.add(true));
        assert!(
            (0..4).all(|_| s.add(false))
                && s.add(true)
                && (0..4).all(|_| s.add(false))
                && !s.add(false)
        );
    }

    #[cfg(windows)]
    #[test]
    fn the_meter_reads_this_pc() {
        let mut m = Meter::new().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert!((0.0..=100.0).contains(&m.processor()) && memory() > 1);
        assert!(
            m.graphics()
                .iter()
                .all(|p| p.1.is_finite() && !p.0.is_empty())
        );
        assert!(programs().contains_key(&std::process::id()));
    }
}
