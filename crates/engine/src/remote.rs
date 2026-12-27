//! The control link. The MCP server talks to a running engine through it.
//!
//! It only listens on this computer, and every request needs the random token from
//! `.railshot/control.json`, so other programs and web pages can't steer the engine.
//! Each line is one request `{"token", "command", "args"}` and gets one line back:
//! `{"ok": true, "result"}` or `{"ok": false, "error"}`.

use crate::app::Wake;
use serde_json::{Value, json};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;
use winit::event_loop::EventLoopProxy;

const LONGEST_LINE: u64 = 16_000_000;

pub type Reply = mpsc::Sender<Result<Value, String>>;

#[derive(Debug)]
pub struct Request {
    pub command: String,
    pub args: Value,
    pub reply: Reply,
}

/// Removes the file with the address when the engine closes.
pub struct Link(PathBuf);

impl Drop for Link {
    fn drop(&mut self) {
        let ours = std::fs::read_to_string(&self.0)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .is_some_and(|v| v["pid"] == std::process::id());
        if ours {
            let _ = std::fs::remove_file(&self.0);
        }
    }
}

pub fn listen(root: &Path, proxy: EventLoopProxy<Wake>) -> Result<Link, String> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    // Every RandomState starts from the operating system's random numbers.
    let token: String = (0..4).map(|_| format!("{:016x}", RandomState::new().build_hasher().finish())).collect();
    let folder = root.join(".railshot");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let file = folder.join("control.json");
    let about = json!({ "port": port, "token": token, "pid": std::process::id() });
    std::fs::write(&file, about.to_string()).map_err(|e| e.to_string())?;
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (token, proxy) = (token.clone(), proxy.clone());
            std::thread::spawn(move || {
                let _ = serve(stream, &token, &proxy);
            });
        }
    });
    Ok(Link(file))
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
        let sent = proxy.send_event(Wake::Request(Request { command, args: request["args"].clone(), reply }));
        let result = match sent {
            Ok(()) => answer.recv_timeout(Duration::from_secs(180)).unwrap_or(Err("the engine stopped or took too long".into())),
            Err(_) => Err("the engine is closing".into()),
        };
        let text = match result {
            Ok(v) => json!({ "ok": true, "result": v }),
            Err(e) => json!({ "ok": false, "error": e }),
        };
        writeln!(out, "{text}")?;
    }
}
