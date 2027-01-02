//! Sends a place to Roblox with the person's own key from Roblox's Creator Hub.
//!
//! The key belongs to the person. It is typed on the page Roblox, lies in their own folder beside what the program
//! knows about them, never in the project, and no AI tool ever gets to see it.

use railshot_front::pc;
use serde_json::{Map, Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const HOST: &str = "https://apis.roblox.com";
/// How often and how long Roblox is asked whether it is done.
const AGAIN: Duration = Duration::from_millis(1500);
const TIMES: usize = 60;

/// Where the key and the numbers of the games are kept.
pub struct Keys(PathBuf);

/// The key that opens one game, and which game that is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Target {
    /// The number of the place, as it stands in its address.
    pub place: u64,
    pub key: String,
}

impl Keys {
    pub fn mine() -> Self {
        // Tests press every button, and would take the person's own key away.
        let folder = if cfg!(test) {
            std::env::temp_dir().join(format!("railshot-no-keys-{}", std::process::id()))
        } else {
            pc::home()
        };
        Self(folder.join("roblox.json"))
    }
    #[cfg(test)]
    pub fn at(path: PathBuf) -> Self {
        Self(path)
    }
    fn read(&self) -> Map<String, Value> {
        std::fs::read_to_string(&self.0)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }
    fn write(&self, all: &Map<String, Value>) -> Result<(), String> {
        let wrong = |e: std::io::Error| format!("it could not be kept: {e}");
        if let Some(f) = self.0.parent() {
            std::fs::create_dir_all(f).map_err(wrong)?;
        }
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(0o600);
        }
        o.open(&self.0)
            .and_then(|mut f| f.write_all(json!(all).to_string().as_bytes()))
            .map_err(wrong)
    }
    pub fn has_key(&self) -> bool {
        self.read()
            .get("key")
            .and_then(Value::as_str)
            .is_some_and(|k| !k.is_empty())
    }
    /// An empty one takes it away.
    pub fn set_key(&self, key: &str) -> Result<(), String> {
        let key = key.trim();
        if !key.is_empty()
            && (key.len() < 20
                || !key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+/=-_.".contains(c)))
        {
            return Err("that doesn't look like a key from Roblox. Copy the whole key that the Creator Hub shows once after making it".into());
        }
        let mut all = self.read();
        if key.is_empty() {
            all.remove("key")
        } else {
            all.insert("key".into(), json!(key))
        };
        self.write(&all)
    }
    fn game(root: &Path, scene: &str) -> String {
        format!(
            "{}|{scene}",
            root.canonicalize()
                .unwrap_or_else(|_| root.into())
                .display()
        )
    }
    /// The place that this scene is sent to.
    pub fn place(&self, root: &Path, scene: &str) -> Option<u64> {
        self.read()
            .get("places")?
            .get(Self::game(root, scene))?
            .as_u64()
    }
    /// A number, or the address of the game with the number in it.
    pub fn set_place(&self, root: &Path, scene: &str, words: &str) -> Result<Option<u64>, String> {
        let mut all = self.read();
        let id = if words.trim().is_empty() {
            None
        } else {
            Some(place_in(words)?)
        };
        let places = all.entry("places").or_insert_with(|| json!({}));
        if let Some(p) = places.as_object_mut() {
            match id {
                Some(id) => drop(p.insert(Self::game(root, scene), json!(id))),
                None => drop(p.remove(&Self::game(root, scene))),
            }
        }
        self.write(&all)?;
        Ok(id)
    }
    pub fn target(&self, root: &Path, scene: &str) -> Result<Target, String> {
        let key = self
            .read()
            .get("key")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        if key.is_empty() {
            return Err("there is no key from Roblox yet. The person has to make one in Roblox's Creator Hub and put it in on the page Roblox of the program. It can't be given here".into());
        }
        let place = self.place(root, scene).ok_or("it isn't known yet which game on Roblox this is. The person has to put in its address or the number of its place on the page Roblox of the program")?;
        Ok(Target { place, key })
    }
}

/// The number of a place from what somebody has copied: only the number, or an address with it.
pub fn place_in(words: &str) -> Result<u64, String> {
    let words = words.trim();
    let after = |mark: &str| words.find(mark).map(|i| &words[i + mark.len()..]);
    let from = after("/places/")
        .or_else(|| after("roblox.com/games/"))
        .or_else(|| after("placeId="))
        .unwrap_or(words);
    let digits: String = from.chars().take_while(char::is_ascii_digit).collect();
    let alone = from.len() == words.len() && digits.len() != words.len();
    digits.parse().ok().filter(|n| *n > 0 && !alone).ok_or_else(|| "that is no number of a place. It stands in the address of the game: roblox.com/games/NUMBER/...".into())
}

/// Windows' own curl, by its full path, so nothing else can stand in for it.
fn curl() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into()))
            .join("System32")
            .join("curl.exe")
    } else {
        "curl".into()
    }
}

fn ask(host: &str, key: &str, folder: &Path, args: &[&str], path: &str) -> Result<Value, String> {
    let near = cfg!(test) && host.starts_with("http://127.0.0.1:");
    let mut c = Command::new(curl());
    // The key goes in through a pipe, because everybody on the computer can see how a program was started.
    c.args([
        "--disable",
        "--silent",
        "--show-error",
        "--proto",
        if near { "=http" } else { "=https" },
        "--connect-timeout",
        "20",
        "--max-time",
        "600",
        "--user-agent",
        "Railshot",
        "--write-out",
        "\n%{http_code}",
        "--config",
        "-",
    ]);
    if near {
        c.args(["--noproxy", "127.0.0.1"]);
    }
    c.args(args)
        .arg(format!("{host}{path}"))
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = pc::quiet(&mut c)
        .spawn()
        .map_err(|e| format!("curl could not be started: {e}"))?;
    if let Some(mut i) = child.stdin.take() {
        i.write_all(format!("header = \"x-api-key: {key}\"\n").as_bytes())
            .map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(match out.status.code() {
            Some(5..=7 | 28 | 35) => "Roblox can't be reached right now".into(),
            _ => format!(
                "sending didn't work: {}",
                String::from_utf8_lossy(&out.stderr)
                    .trim()
                    .replace(key, "...")
            ),
        });
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let (body, code) = text.rsplit_once('\n').unwrap_or(("", &text));
    let body: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let said = body["message"]
        .as_str()
        .or_else(|| body["errors"][0]["message"].as_str())
        .unwrap_or_default()
        .replace(key, "...");
    match code.trim() {
        "200" | "201" | "202" => Ok(body),
        "401" => Err(format!(
            "Roblox doesn't accept the key. It may have run out or been deleted. {said}"
        )),
        "403" => Err(format!(
            "the key isn't allowed to do this. In the Creator Hub, give it access to this game with the permission to publish places (universe-places: write, and universe: publish). {said}"
        )),
        "404" => Err(format!(
            "Roblox doesn't know this place. Check its number on the page Roblox. {said}"
        )),
        "429" => Err("Roblox says that this was too often. Wait a minute".into()),
        other => Err(format!("Roblox answered with {other}. {said}")),
    }
}

/// Send a place file. `live` puts it in front of players, otherwise it is only saved as a new version.
/// It takes a while, so call it on a thread of its own.
pub fn send(file: &Path, to: &Target, live: bool) -> Result<Value, String> {
    send_to(HOST, file, to, live, AGAIN)
}
fn send_to(
    host: &str,
    file: &Path,
    to: &Target,
    live: bool,
    again: Duration,
) -> Result<Value, String> {
    let (Some(folder), Some(name)) = (file.parent(), file.file_name().and_then(|n| n.to_str()))
    else {
        return Err("the place has no file".into());
    };
    if !file.is_file() || name.contains(['"', ';', ',', '\\']) {
        return Err(format!("{name} can't be sent"));
    }
    let kind = if name.ends_with(".rbxlx") {
        "application/xml"
    } else {
        "application/octet-stream"
    };
    let request =
        json!({ "assetId": to.place, "assetType": "Place", "published": live }).to_string();
    let form = format!("fileContent=@{name};type={kind}");
    let begun = ask(
        host,
        &to.key,
        folder,
        &[
            "--request",
            "PATCH",
            "--form-string",
            &format!("request={request}"),
            "--form",
            &form,
        ],
        &format!("/assets/v1/assets/{}", to.place),
    )?;
    let mut now = begun;
    for _ in 0..TIMES {
        if now["done"] == true {
            if !now["error"].is_null() {
                return Err(format!(
                    "Roblox didn't take the place: {}",
                    now["error"]["message"]
                        .as_str()
                        .unwrap_or("it gave no reason")
                ));
            }
            return Ok(
                json!({ "sent": name, "live": live, "version": now["response"]["revisionId"], "address": format!("https://www.roblox.com/games/{}", to.place) }),
            );
        }
        let path = now["path"].as_str().filter(|p| {
            p.strip_prefix("operations/").is_some_and(|i| {
                !i.is_empty() && i.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            })
        });
        let path = path.ok_or("Roblox gave an answer that isn't understood. Look in the Creator Hub whether there is a new version")?.to_string();
        std::thread::sleep(again);
        now = ask(host, &to.key, folder, &[], &format!("/assets/v1/{path}"))?;
        if now["path"].is_null() {
            now["path"] = json!(path);
        }
    }
    Err("Roblox is still working on it. Look in the Creator Hub in a few minutes".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::net::TcpListener;

    /// A small server in place of Roblox: it gives these answers, and keeps what it was asked.
    fn stand_in(
        answers: Vec<(&'static str, &'static str)>,
    ) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = format!("http://{}", l.local_addr().unwrap());
        let t = std::thread::spawn(move || {
            answers.into_iter().map(|(code, body)| {
                let (mut s, _) = l.accept().unwrap();
                s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                let (mut got, mut buf) = (vec![], [0u8; 4096]);
                loop {
                    let n = s.read(&mut buf).unwrap();
                    got.extend(&buf[..n]);
                    let text = String::from_utf8_lossy(&got).to_string();
                    let Some(head) = text.find("\r\n\r\n") else { continue };
                    let long = text.to_lowercase().lines().find_map(|l| l.strip_prefix("content-length: ").and_then(|n| n.trim().parse::<usize>().ok())).unwrap_or(0);
                    if got.len() >= head + 4 + long || n == 0 {
                        break;
                    }
                }
                write!(s, "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
                String::from_utf8_lossy(&got).to_string()
            }).collect()
        });
        (host, t)
    }

    #[test]
    fn a_place_is_sent_with_the_key() {
        let folder = std::env::temp_dir().join(format!("railshot-publish-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("my-game.rbxl");
        std::fs::write(&file, b"<roblox!test").unwrap();
        let to = Target {
            place: 1234,
            key: "abcdefghijklmnopqrstuvwxyz012345".into(),
        };
        let (host, t) = stand_in(vec![
            ("200", r#"{"path":"operations/ab-12"}"#),
            ("200", r#"{"path":"operations/ab-12"}"#),
            (
                "200",
                r#"{"path":"operations/ab-12","done":true,"response":{"revisionId":"7"}}"#,
            ),
        ]);
        let done = send_to(&host, &file, &to, false, Duration::from_millis(5)).unwrap();
        assert_eq!(
            (&done["version"], &done["live"]),
            (&json!("7"), &json!(false))
        );
        let got = t.join().unwrap();
        assert!(
            got[0].starts_with("PATCH /assets/v1/assets/1234 ")
                && got[0].contains("x-api-key: abcdef")
                && got[0].contains(r#""published":false"#)
                && got[0].contains("<roblox!test"),
            "{}",
            got[0]
        );
        assert!(got[2].starts_with("GET /assets/v1/operations/ab-12 "));

        for (code, body, words) in [
            ("403", r#"{"message":"no scope"}"#, "no scope"),
            ("401", "{}", "key"),
            ("200", r#"{"path":"../x"}"#, "understood"),
            (
                "200",
                r#"{"done":true,"error":{"message":"bad file"}}"#,
                "bad file",
            ),
        ] {
            let (host, t) = stand_in(vec![(code, body)]);
            let e = send_to(&host, &file, &to, true, Duration::from_millis(5)).unwrap_err();
            assert!(e.contains(words) && !e.contains(&to.key), "{e}");
            t.join().unwrap();
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn keys_stay_out_of_the_project() {
        let folder = std::env::temp_dir().join(format!("railshot-keys-{}", std::process::id()));
        let keys = Keys::at(folder.join("roblox.json"));
        assert!(!keys.has_key() && keys.target(&folder, "a").is_err());
        assert!(
            keys.set_key("short").is_err()
                && keys.set_key("abcdefghijklmnopqrstuvwxyz\" \n").is_err()
        );
        keys.set_key(" abcdefghijklmnopqrstuvwxyz012345== ")
            .unwrap();
        assert!(
            keys.target(&folder, "a")
                .unwrap_err()
                .contains("which game")
        );
        assert_eq!(
            keys.set_place(&folder, "a", "https://www.roblox.com/games/987654/My-Game"),
            Ok(Some(987654))
        );
        assert_eq!(keys.target(&folder, "a").unwrap().place, 987654);
        assert!(keys.place(&folder, "b").is_none());
        assert_eq!(
            place_in(
                "https://create.roblox.com/dashboard/creations/experiences/55/places/66/configure"
            ),
            Ok(66)
        );
        assert_eq!(place_in(" 42 "), Ok(42));
        assert!(
            place_in("my game").is_err() && place_in("42 games").is_err() && place_in("0").is_err()
        );
        keys.set_key("").unwrap();
        assert!(!keys.has_key());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
