//! The control link. The MCP server talks to a running engine through it.
//!
//! It only listens on this computer, and every request needs the random token from
//! `.railshot/control.json`, or `control-NAME.json` for a test with a name, so other programs and web pages can't steer the engine.
//! Each line is one request `{"token", "command", "args"}` and gets one line back:
//! `{"ok": true, "result"}` or `{"ok": false, "error"}`.

use crate::app::Wake;
use serde_json::{Value, json};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;
use winit::event_loop::EventLoopProxy;

const LONGEST_LINE: u64 = 16_000_000;
/// It may have to wait for its turn first.
const LONGEST_MEASUREMENT: Duration = Duration::from_secs(400);

pub type Reply = mpsc::Sender<Result<Value, String>>;

#[derive(Debug)]
pub struct Request {
    pub command: String,
    pub args: Value,
    pub reply: Reply,
}

/// The name of the engine that is meant when nobody gives one.
pub const MAIN: &str = "main";

/// Takes a name in this project, so that no two engines answer to the same one. Without a wish it is the first free one.
pub fn claim(root: &Path, wanted: Option<&str>) -> Result<(String, File), String> {
    let folder = root.join(".railshot");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let take = |name: &str| crate::runs::grab(&folder.join(format!("{name}.lock")));
    if let Some(name) = wanted {
        let name = crate::assets::plain_name(name)?;
        // The one before may still be closing.
        for _ in 0..50 {
            if let Some(lock) = take(name) {
                return Ok((name.into(), lock));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        return Err(format!("a test called '{name}' is already running in this project"));
    }
    (1..100)
        .map(|i| if i == 1 { MAIN.to_string() } else { format!("{MAIN}-{i}") })
        .find_map(|n| take(&n).map(|l| (n, l)))
        .ok_or("too many engines are running in this project".into())
}

fn control(root: &Path, name: &str) -> PathBuf {
    root.join(".railshot").join(if name == MAIN { "control.json".into() } else { format!("control-{name}.json") })
}

/// Removes the file with the address when the engine closes.
pub struct Link {
    file: PathBuf,
    pub port: u16,
    pub token: String,
}

impl Drop for Link {
    fn drop(&mut self) {
        let ours = std::fs::read_to_string(&self.file)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .is_some_and(|v| v["pid"] == std::process::id());
        if ours {
            let _ = std::fs::remove_file(&self.file);
        }
    }
}

/// `owner` says which AI tool started it.
pub fn listen(root: &Path, name: &str, owner: Option<&str>, proxy: EventLoopProxy<Wake>) -> Result<Link, String> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    // Every RandomState starts from the operating system's random numbers.
    let token: String = (0..4).map(|_| format!("{:016x}", RandomState::new().build_hasher().finish())).collect();
    let link = Link { file: control(root, name), port, token: token.clone() };
    crate::runs::write(&link.file, &json!({ "port": port, "token": token, "pid": std::process::id(), "test": name, "owner": owner }))?;
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (token, proxy) = (token.clone(), proxy.clone());
            std::thread::spawn(move || {
                let _ = serve(stream, &token, &proxy);
            });
        }
    });
    Ok(link)
}

/// Ask another engine for something.
pub fn ask(port: u16, token: &str, command: &str, longest: Duration) -> Result<Value, String> {
    let lost = |e: std::io::Error| e.to_string();
    let mut stream = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_secs(1)).map_err(lost)?;
    stream.set_read_timeout(Some(longest)).map_err(lost)?;
    writeln!(stream, "{}", json!({ "token": token, "command": command, "args": {} })).map_err(lost)?;
    let mut line = String::new();
    BufReader::new(stream.take(LONGEST_LINE)).read_line(&mut line).map_err(lost)?;
    let mut answer: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
    if answer["ok"] == true { Ok(answer["result"].take()) } else { Err(answer["error"].as_str().unwrap_or("unknown problem").into()) }
}

fn serve(stream: TcpStream, token: &str, proxy: &EventLoopProxy<Wake>) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    let mut out = stream.try_clone()?;
    let mut reader = BufReader::new(stream);
    loop {
        let mut line = String::new();
        if reader.by_ref().take(LONGEST_LINE).read_line(&mut line)? == 0 {
            return Ok(());
        }
        let request: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        if request["token"] != token {
            writeln!(out, "{}", json!({ "ok": false, "error": "wrong token" }))?;
            return Ok(());
        }
        let (reply, answer) = mpsc::channel();
        let command = request["command"].as_str().unwrap_or("").to_string();
        let slow = command == "benchmark";
        let sent = proxy.send_event(Wake::Request(Request { command, args: request["args"].clone(), reply }));
        let result = match sent {
            Ok(()) => answer.recv_timeout(if slow { LONGEST_MEASUREMENT } else { Duration::from_secs(180) }).unwrap_or(Err("the engine stopped or took too long".into())),
            Err(_) => Err("the engine is closing".into()),
        };
        let text = match result {
            Ok(v) => json!({ "ok": true, "result": v }),
            Err(e) => json!({ "ok": false, "error": e }),
        };
        writeln!(out, "{text}")?;
    }
}
