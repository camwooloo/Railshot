//! Discord: what a player is doing, the size of their group, and invites that others can click to join.
//!
//! The Discord app on the same computer listens on a local pipe. Everything here happens on a thread of its own, so that
//! the game never waits for it. Without `discord.json`, or while an AI tool works without a window, nothing is sent at all.
//! Joining only hands a code of the game's own choosing from one player's game to the other's.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Discord takes five changes in twenty seconds.
const BETWEEN_CHANGES: Duration = Duration::from_millis(4100);
const TRY_AGAIN: Duration = Duration::from_secs(15);
const LONGEST: usize = 127;

/// `discord.json` in the project folder.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// The number of the game's application on discord.com/developers. Not a secret.
    pub application_id: String,
    /// The name of a picture that was uploaded there.
    pub image: String,
    pub image_text: String,
    /// Let Windows know this game, so that an invite can start it when it isn't running.
    pub start_from_invites: bool,
}

impl Settings {
    pub fn load(root: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(root.join("discord.json")) {
            Ok(text) => serde_json::from_str::<Self>(&text)
                .map_err(|e| e.to_string())
                .and_then(Self::checked)
                .map_err(|e| format!("discord.json: {e}")),
            Err(_) => Ok(Self::default()),
        }
    }
    pub fn checked(self) -> Result<Self, String> {
        let id = &self.application_id;
        if !id.is_empty()
            && !(id.len() <= 20 && id.len() >= 17 && id.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err(
                "application_id is the long number from discord.com/developers/applications".into(),
            );
        }
        Ok(self)
    }
    pub fn save(&self, root: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(root.join("discord.json"), text).map_err(|e| e.to_string())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shown {
    pub details: String,
    pub state: String,
    pub image: String,
    pub image_text: String,
    pub small_image: String,
    pub small_image_text: String,
    /// Seconds from now until something ends. Without it, the time since the start is shown.
    pub ends_in: Option<f64>,
    pub buttons: Vec<Button>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Button {
    pub label: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Party {
    pub id: String,
    pub size: u32,
    pub max: u32,
    /// What the game of someone who joins is given. Without it nobody can be invited.
    #[serde(default)]
    pub code: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// The player clicked on an invite. This is the code of the game they want to join.
    Join(String),
    /// Someone asks to join this player.
    Request { id: String, name: String },
}

/// The part that scripts see and change. It goes along when the game loads another scene.
#[derive(Clone, Debug, Default)]
pub struct Presence {
    pub shown: Shown,
    /// When `ends_in` is over, in seconds since 1970.
    pub ends_at: Option<u64>,
    pub party: Option<Party>,
    pub news: Vec<News>,
    pub answers: Vec<(String, bool)>,
    pub connected: bool,
}

fn seconds_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Shown {
    pub fn check(&self) -> Result<(), String> {
        if self.buttons.len() > 2 {
            return Err("Discord shows two buttons at most".into());
        }
        for b in &self.buttons {
            if b.label.is_empty()
                || b.label.chars().count() > 32
                || !b.url.starts_with("https://")
                || b.url.len() > 512
            {
                return Err(
                    "a button needs a label of up to 32 letters and an https:// address".into(),
                );
            }
        }
        if self.ends_in.is_some_and(|e| !(0.0..=8.64e6).contains(&e)) {
            return Err("ends_in is a number of seconds from now".into());
        }
        Ok(())
    }
}
impl Party {
    pub fn check(&self) -> Result<(), String> {
        if self.id.is_empty() || self.id.len() > LONGEST || self.code.len() > LONGEST {
            return Err(format!(
                "a party needs an id, and id and code have up to {LONGEST} letters"
            ));
        }
        if self.size == 0 || self.size > self.max {
            return Err("a party needs a size of at least 1, and a max that isn't smaller".into());
        }
        if self.code == self.id {
            return Err("the code must differ from the id, because everyone can see the id".into());
        }
        Ok(())
    }
}

impl Presence {
    pub fn show(&mut self, s: Shown) -> Result<(), String> {
        s.check()?;
        self.ends_at = s.ends_in.map(|e| seconds_now() + e as u64);
        self.shown = s;
        Ok(())
    }

    /// What Discord is told. `scene` stands in while the game says nothing about itself.
    pub fn activity(&self, settings: &Settings, scene: &str, since: u64) -> Value {
        let s = &self.shown;
        // Discord refuses texts of a single letter.
        let words = |t: &str| {
            let t: String = t.chars().take(LONGEST).collect();
            (t.trim().chars().count() >= 2).then_some(t)
        };
        let or = |a: &str, b: &str| {
            if a.is_empty() {
                b.to_string()
            } else {
                a.to_string()
            }
        };
        let mut a = json!({ "type": 0, "instance": false });
        let mut put = |k: &str, v: Option<String>| {
            if let Some(v) = v {
                a[k] = v.into();
            }
        };
        put(
            "details",
            words(if s.details.is_empty() && s.state.is_empty() {
                scene
            } else {
                &s.details
            }),
        );
        put("state", words(&s.state));
        a["timestamps"] = match self.ends_at {
            Some(end) => json!({ "end": end }),
            None => json!({ "start": since }),
        };
        let mut pictures = json!({});
        for (k, v) in [
            ("large_image", or(&s.image, &settings.image)),
            ("large_text", or(&s.image_text, &settings.image_text)),
            ("small_image", s.small_image.clone()),
            ("small_text", s.small_image_text.clone()),
        ] {
            if let Some(v) = words(&v) {
                pictures[k] = v.into();
            }
        }
        a["assets"] = pictures;
        let mut invites = false;
        if let Some(p) = &self.party {
            a["party"] = json!({ "id": p.id, "size": [p.size, p.max] });
            if !p.code.is_empty() {
                invites = true;
                a["secrets"] = json!({ "join": p.code });
            }
        }
        // Discord takes either a join code or buttons.
        if !invites && !s.buttons.is_empty() {
            a["buttons"] = json!(s.buttons);
        }
        a
    }
}

enum Say {
    /// What to show, or nothing at all.
    Activity(Option<Value>),
    Answer(String, bool),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct State {
    pub connected: bool,
    /// Why nothing is shown, in Discord's words or ours.
    pub problem: Option<String>,
}

/// The connection for one application. It ends when this is dropped, and Discord then shows nothing more.
pub struct Discord {
    application: String,
    say: mpsc::Sender<Say>,
    news: mpsc::Receiver<News>,
    state: Arc<Mutex<State>>,
    last: Option<Value>,
    looked: Option<Instant>,
    since: u64,
}

impl Discord {
    pub fn new(application: &str) -> Self {
        // For trying things out against a stand-in instead of the real Discord.
        let pipes = match std::env::var("RAILSHOT_DISCORD_PIPE") {
            Ok(p) => vec![p],
            Err(_) => (0..10)
                .map(|i| format!(r"\\.\pipe\discord-ipc-{i}"))
                .collect(),
        };
        Self::with(application, pipes, BETWEEN_CHANGES)
    }

    fn with(application: &str, pipes: Vec<String>, pause: Duration) -> Self {
        let (say, heard) = mpsc::channel();
        let (tell, news) = mpsc::channel();
        let state = Arc::new(Mutex::new(State::default()));
        let (id, shared) = (application.to_string(), state.clone());
        let _ = std::thread::Builder::new()
            .name("discord".into())
            .spawn(move || talk(&id, &pipes, pause, &heard, &tell, &shared));
        Self {
            application: application.into(),
            say,
            news,
            state,
            last: None,
            looked: None,
            since: seconds_now(),
        }
    }

    pub fn state(&self) -> State {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Pass on what changed, in both directions, a few times a second.
    pub fn update(&mut self, p: &mut Presence, settings: &Settings, scene: &str) {
        if self
            .looked
            .is_some_and(|l| l.elapsed() < Duration::from_millis(100))
        {
            return;
        }
        self.looked = Some(Instant::now());
        for (id, yes) in p.answers.drain(..) {
            let _ = self.say.send(Say::Answer(id, yes));
        }
        p.news.extend(self.news.try_iter());
        p.connected = self.state().connected;
        let now = p.activity(settings, scene, self.since);
        if self.last.as_ref() != Some(&now) {
            let _ = self.say.send(Say::Activity(Some(now.clone())));
            self.last = Some(now);
        }
    }

    /// Playing has stopped.
    pub fn rest(&mut self) {
        self.looked = None;
        if self.last.take().is_some() {
            let _ = self.say.send(Say::Activity(None));
        }
    }

    pub fn is_for(&self, application: &str) -> bool {
        self.application == application
    }
}

#[cfg(windows)]
mod pipe {
    use std::{ffi::c_void, fs::File, io, os::windows::io::AsRawHandle, ptr::null_mut};
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn PeekNamedPipe(
            pipe: *mut c_void,
            buffer: *mut c_void,
            size: u32,
            read: *mut u32,
            waiting: *mut u32,
            left: *mut u32,
        ) -> i32;
    }
    pub fn open(name: &str) -> io::Result<File> {
        File::options().read(true).write(true).open(name)
    }
    /// How much can be read without waiting. A read that waits would also hold up writing.
    pub fn waiting(f: &File) -> io::Result<usize> {
        let mut n = 0;
        // SAFETY: the handle is open as long as the file, and only the number is asked for.
        let ok = unsafe {
            PeekNamedPipe(
                f.as_raw_handle(),
                null_mut(),
                0,
                null_mut(),
                &mut n,
                null_mut(),
            )
        };
        if ok == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(n as usize)
        }
    }
}
#[cfg(not(windows))]
mod pipe {
    use std::{fs::File, io};
    pub fn open(_: &str) -> io::Result<File> {
        Err(io::Error::other(
            "Discord is only connected on Windows so far",
        ))
    }
    pub fn waiting(_: &File) -> io::Result<usize> {
        Ok(0)
    }
}

struct Line {
    pipe: std::fs::File,
    heard: Vec<u8>,
    count: u64,
}

const HELLO: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;

impl Line {
    fn send(&mut self, kind: u32, body: &[u8]) -> Result<(), String> {
        // In one piece, or Discord hangs up.
        let mut all = Vec::with_capacity(body.len() + 8);
        all.extend(kind.to_le_bytes());
        all.extend((body.len() as u32).to_le_bytes());
        all.extend(body);
        self.pipe.write_all(&all).map_err(|e| e.to_string())
    }
    fn command(&mut self, mut v: Value) -> Result<(), String> {
        self.count += 1;
        v["nonce"] = self.count.to_string().into();
        self.send(FRAME, v.to_string().as_bytes())
    }
    /// Everything that has come in.
    fn read(&mut self) -> Result<Vec<Value>, String> {
        let n = pipe::waiting(&self.pipe).map_err(|_| "Discord was closed")?;
        if n > 0 {
            let mut some = vec![0; n.min(1 << 20)];
            let n = self.pipe.read(&mut some).map_err(|e| e.to_string())?;
            self.heard.extend(&some[..n]);
        }
        let mut all = vec![];
        while self.heard.len() >= 8 {
            let number = |i: usize| {
                u32::from_le_bytes([
                    self.heard[i],
                    self.heard[i + 1],
                    self.heard[i + 2],
                    self.heard[i + 3],
                ])
            };
            let (kind, size) = (number(0), number(4) as usize);
            if size > 1 << 20 {
                return Err("Discord sent something that makes no sense".into());
            }
            if self.heard.len() < 8 + size {
                break;
            }
            let body: Vec<u8> = self.heard.drain(..8 + size).skip(8).collect();
            match kind {
                PING => self.send(PONG, &body)?,
                CLOSE => {
                    let v: Value = serde_json::from_slice(&body).unwrap_or_default();
                    return Err(v["message"]
                        .as_str()
                        .unwrap_or("Discord hung up")
                        .chars()
                        .take(200)
                        .collect());
                }
                FRAME => all.extend(serde_json::from_slice::<Value>(&body)),
                _ => {}
            }
        }
        Ok(all)
    }
}

/// The thread that talks to Discord.
fn talk(
    application: &str,
    pipes: &[String],
    pause: Duration,
    heard: &mpsc::Receiver<Say>,
    tell: &mpsc::Sender<News>,
    state: &Mutex<State>,
) {
    let set = |connected: bool, problem: Option<String>| {
        if let Ok(mut s) = state.lock() {
            *s = State { connected, problem };
        }
    };
    let mut line: Option<Line> = None;
    let mut ready = false;
    let mut want: Option<Value> = None;
    let (mut changed, mut answers) = (false, vec![]);
    let (mut next_try, mut next_change) = (Instant::now(), Instant::now());
    loop {
        // Asleep while there is nothing to show.
        let first = if want.is_none() && line.is_none() {
            heard.recv().map_err(|_| true)
        } else {
            heard
                .recv_timeout(Duration::from_millis(100))
                .map_err(|e| e == mpsc::RecvTimeoutError::Disconnected)
        };
        match first {
            Ok(s) => {
                for s in std::iter::once(s).chain(heard.try_iter()) {
                    match s {
                        Say::Activity(a) => (want, changed) = (a, true),
                        Say::Answer(id, yes) => answers.push((id, yes)),
                    }
                }
            }
            Err(true) => return,
            Err(false) => {}
        }
        if want.is_none() {
            // Hanging up takes away what was shown.
            (line, ready) = (None, false);
            set(false, None);
            continue;
        }
        if line.is_none() && Instant::now() >= next_try {
            next_try = Instant::now() + TRY_AGAIN;
            match pipes.iter().find_map(|p| pipe::open(p).ok()) {
                Some(pipe) => {
                    let mut l = Line {
                        pipe,
                        heard: vec![],
                        count: 0,
                    };
                    if l.send(
                        HELLO,
                        json!({ "v": 1, "client_id": application })
                            .to_string()
                            .as_bytes(),
                    )
                    .is_ok()
                    {
                        line = Some(l);
                    }
                }
                None => set(false, Some("Discord isn't running on this computer".into())),
            }
        }
        let Some(l) = &mut line else { continue };
        let mut work = || -> Result<(), String> {
            for v in l.read()? {
                let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
                match (v["cmd"].as_str(), v["evt"].as_str()) {
                    (_, Some("READY")) => {
                        (ready, changed) = (true, true);
                        set(true, None);
                        for e in ["ACTIVITY_JOIN", "ACTIVITY_JOIN_REQUEST"] {
                            l.command(json!({ "cmd": "SUBSCRIBE", "evt": e }))?;
                        }
                    }
                    (_, Some("ACTIVITY_JOIN")) => {
                        let code = text(&v["data"]["secret"]);
                        if !code.is_empty() && code.len() <= LONGEST {
                            let _ = tell.send(News::Join(code));
                        }
                    }
                    (_, Some("ACTIVITY_JOIN_REQUEST")) => {
                        let u = &v["data"]["user"];
                        let name = if u["global_name"].is_string() {
                            text(&u["global_name"])
                        } else {
                            text(&u["username"])
                        };
                        let _ = tell.send(News::Request {
                            id: text(&u["id"]),
                            name,
                        });
                    }
                    (_, Some("ERROR")) => set(
                        ready,
                        Some(text(&v["data"]["message"]).chars().take(200).collect()),
                    ),
                    _ => {}
                }
            }
            if ready {
                for (id, yes) in answers.drain(..) {
                    l.command(json!({ "cmd": if yes { "SEND_ACTIVITY_JOIN_INVITE" } else { "CLOSE_ACTIVITY_REQUEST" }, "args": { "user_id": id } }))?;
                }
                if changed && Instant::now() >= next_change {
                    changed = false;
                    next_change = Instant::now() + pause;
                    l.command(json!({ "cmd": "SET_ACTIVITY", "args": { "pid": std::process::id(), "activity": want } }))?;
                }
            }
            Ok(())
        };
        if let Err(e) = work() {
            (line, ready) = (None, false);
            next_try = Instant::now() + TRY_AGAIN;
            set(false, Some(e));
        }
    }
}

/// Tell Windows which program opens the invites of this game. Only for this user, and only when the game asks for it.
#[cfg(windows)]
pub fn start_from_invites(application: &str, root: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let key = format!(r"HKCU\Software\Classes\discord-{application}");
    let run = format!("\"{}\" --root \"{}\"", exe.display(), root.display());
    for args in [
        vec![
            key.clone(),
            "/ve".into(),
            "/d".into(),
            format!("URL:Run game {application} protocol"),
        ],
        vec![
            key.clone(),
            "/v".into(),
            "URL Protocol".into(),
            "/d".into(),
            String::new(),
        ],
        vec![
            format!(r"{key}\shell\open\command"),
            "/ve".into(),
            "/d".into(),
            run,
        ],
    ] {
        let done = std::process::Command::new("reg")
            .arg("add")
            .args(&args)
            .arg("/f")
            .creation_flags(0x0800_0000)
            .output();
        if !done.is_ok_and(|o| o.status.success()) {
            return Err("Windows could not be told how to start this game from an invite".into());
        }
    }
    Ok(())
}
#[cfg(not(windows))]
pub fn start_from_invites(_: &str, _: &Path) -> Result<(), String> {
    Err("starting from invites only works on Windows so far".into())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::os::windows::io::FromRawHandle;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateNamedPipeW(
            name: *const u16,
            open: u32,
            mode: u32,
            most: u32,
            out: u32,
            inn: u32,
            wait: u32,
            security: *const u8,
        ) -> *mut std::ffi::c_void;
        fn ConnectNamedPipe(pipe: *mut std::ffi::c_void, overlapped: *mut u8) -> i32;
    }

    /// A stand-in for the Discord app, so that tests never show anything on a real account.
    struct Fake(std::fs::File);
    impl Fake {
        fn new(name: &str) -> Self {
            let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
            // SAFETY: a new pipe with a name of its own, owned by the file from here on.
            unsafe {
                let h = CreateNamedPipeW(wide.as_ptr(), 3, 0, 1, 65536, 65536, 0, std::ptr::null());
                assert!(h as isize != -1);
                Self(std::fs::File::from_raw_handle(h))
            }
        }
        fn connect(&self) {
            use std::os::windows::io::AsRawHandle;
            // SAFETY: waits for the other side on an open pipe.
            unsafe { ConnectNamedPipe(self.0.as_raw_handle(), std::ptr::null_mut()) };
        }
        fn hear(&mut self) -> (u32, Value) {
            let mut head = [0; 8];
            self.0.read_exact(&mut head).unwrap();
            let mut body = vec![0; u32::from_le_bytes(head[4..].try_into().unwrap()) as usize];
            self.0.read_exact(&mut body).unwrap();
            (
                u32::from_le_bytes(head[..4].try_into().unwrap()),
                serde_json::from_slice(&body).unwrap(),
            )
        }
        fn say(&mut self, kind: u32, v: Value) {
            let body = v.to_string();
            let all = [
                &kind.to_le_bytes()[..],
                &(body.len() as u32).to_le_bytes(),
                body.as_bytes(),
            ]
            .concat();
            self.0.write_all(&all).unwrap();
        }
    }

    #[test]
    fn status_invites_and_requests_go_both_ways() {
        let name = format!(r"\\.\pipe\railshot-test-{}", std::process::id());
        let mut fake = Fake::new(&name);
        let mut d = Discord::with("123456789012345678", vec![name], Duration::from_millis(1));
        let settings = Settings {
            image: "logo".into(),
            ..Default::default()
        };
        let mut p = Presence {
            party: Some(Party {
                id: "room".into(),
                size: 2,
                max: 4,
                code: "come-in".into(),
            }),
            ..Default::default()
        };
        d.update(&mut p, &settings, "Old town");
        fake.connect();
        assert_eq!(
            fake.hear(),
            (HELLO, json!({ "v": 1, "client_id": "123456789012345678" }))
        );
        fake.say(
            FRAME,
            json!({ "cmd": "DISPATCH", "evt": "READY", "data": {} }),
        );
        assert_eq!(fake.hear().1["evt"], "ACTIVITY_JOIN");
        assert_eq!(fake.hear().1["evt"], "ACTIVITY_JOIN_REQUEST");
        let shown = fake.hear().1;
        assert_eq!(shown["cmd"], "SET_ACTIVITY");
        let a = &shown["args"]["activity"];
        assert_eq!(
            (
                &a["details"],
                &a["party"]["size"],
                &a["secrets"]["join"],
                &a["assets"]["large_image"]
            ),
            (
                &json!("Old town"),
                &json!([2, 4]),
                &json!("come-in"),
                &json!("logo")
            )
        );

        fake.say(PING, json!({ "still": "there" }));
        assert_eq!(fake.hear(), (PONG, json!({ "still": "there" })));
        fake.say(FRAME, json!({ "cmd": "DISPATCH", "evt": "ACTIVITY_JOIN", "data": { "secret": "their-game" } }));
        fake.say(FRAME, json!({ "cmd": "DISPATCH", "evt": "ACTIVITY_JOIN_REQUEST", "data": { "user": { "id": "42", "username": "sam" } } }));
        let started = Instant::now();
        while p.news.len() < 2 && started.elapsed() < Duration::from_secs(5) {
            d.update(&mut p, &settings, "Old town");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(
            p.news,
            [
                News::Join("their-game".into()),
                News::Request {
                    id: "42".into(),
                    name: "sam".into()
                }
            ]
        );
        assert!(p.connected);
        p.answers.push(("42".into(), true));
        std::thread::sleep(Duration::from_millis(120));
        d.update(&mut p, &settings, "Old town");
        let answer = fake.hear().1;
        assert_eq!(
            (&answer["cmd"], &answer["args"]["user_id"]),
            (&json!("SEND_ACTIVITY_JOIN_INVITE"), &json!("42"))
        );

        fake.say(
            CLOSE,
            json!({ "code": 4000, "message": "Invalid Client ID" }),
        );
        let started = Instant::now();
        while d.state().problem.is_none() && started.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(
            d.state(),
            State {
                connected: false,
                problem: Some("Invalid Client ID".into())
            }
        );
    }

    #[test]
    fn buttons_give_way_to_invites() {
        let mut p = Presence::default();
        p.show(Shown {
            state: "In the menu".into(),
            buttons: vec![Button {
                label: "Site".into(),
                url: "https://example.com".into(),
            }],
            ..Default::default()
        })
        .unwrap();
        let a = p.activity(&Settings::default(), "x", 5);
        assert_eq!(
            (
                &a["state"],
                &a["buttons"][0]["label"],
                &a["timestamps"]["start"]
            ),
            (&json!("In the menu"), &json!("Site"), &json!(5))
        );
        assert!(a["details"].is_null());
        p.party = Some(Party {
            id: "a".into(),
            size: 1,
            max: 2,
            code: "b".into(),
        });
        assert!(p.activity(&Settings::default(), "x", 5)["buttons"].is_null());
        assert!(
            Party {
                id: "a".into(),
                size: 1,
                max: 2,
                code: "a".into()
            }
            .check()
            .is_err()
        );
        assert!(
            p.show(Shown {
                buttons: vec![Button {
                    label: "Site".into(),
                    url: "file://c".into()
                }],
                ..Default::default()
            })
            .is_err()
        );
    }
}
