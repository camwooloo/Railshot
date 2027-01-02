//! New versions come from this project's releases on GitHub.
//!
//! Every release has a file `update.json` that names its installer, with size and SHA-256. The start window looks there
//! once in a while and downloads a newer installer in the background. The next start, or "Update now", puts it in.

use crate::pc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, SystemTime};

/// Where releases come from. Never anywhere else.
const RELEASES: &str = "https://github.com/camwooloo/Railshot/releases";
pub const PAGE: &str = "https://github.com/camwooloo/Railshot/releases/latest";
const LIST: &str = "update.json";
const LARGEST: u64 = 600_000_000;
/// Look this often while the start window is open, and not again after a start within the same time.
pub const EVERY: Duration = Duration::from_secs(4 * 3600);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub file: String,
    pub sha256: String,
    pub size: u64,
}

pub fn folder() -> PathBuf {
    pc::home().join("update")
}

fn numbers(v: &str) -> Option<[u64; 3]> {
    let mut parts = v.trim().trim_start_matches('v').split('.');
    let mut next = || parts.next()?.parse().ok();
    let all = [next()?, next()?, next()?];
    parts.next().is_none().then_some(all)
}

pub fn is_newer(a: &str, than: &str) -> bool {
    matches!((numbers(a), numbers(than)), (Some(a), Some(b)) if a > b)
}

impl Release {
    fn read(text: &str) -> Result<Self, String> {
        let r: Self = serde_json::from_str(text).map_err(|e| format!("{LIST} can't be read: {e}"))?;
        let plain = |s: &str| !s.is_empty() && s.len() < 100 && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) && !s.contains("..");
        let fine = numbers(&r.version).is_some() && plain(&r.file) && r.file.ends_with(".exe") && r.sha256.len() == 64 && (1..=LARGEST).contains(&r.size);
        if fine { Ok(r) } else { Err(format!("{LIST} names something odd, so it is not used")) }
    }

    pub fn installer(&self) -> PathBuf {
        folder().join(&self.file)
    }

    /// The installer is here and is the very file that the release names.
    fn arrived(&self) -> bool {
        let file = self.installer();
        std::fs::metadata(&file).is_ok_and(|m| m.len() == self.size) && sha256(&file).is_ok_and(|h| h.eq_ignore_ascii_case(&self.sha256))
    }
}

pub fn sha256(file: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(file).map_err(|e| e.to_string())?;
    let (mut hash, mut part) = (Sha256::new(), vec![0; 1 << 18]);
    loop {
        match f.read(&mut part).map_err(|e| e.to_string())? {
            0 => return Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect()),
            n => hash.update(&part[..n]),
        }
    }
}

/// Windows' own curl, by its full path, so nothing else can stand in for it.
pub fn curl() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32").join("curl.exe")
    } else {
        "curl".into()
    }
}

/// A folder in place of GitHub, to try updates out before there is a release.
fn stand_in() -> Option<PathBuf> {
    std::env::var_os("RAILSHOT_UPDATE_FOLDER").map(PathBuf::from).filter(|f| f.is_dir())
}

fn fetch(address: &str, name: &str, to: &Path, longest: u32, got: Option<&AtomicU64>) -> Result<(), String> {
    std::fs::create_dir_all(folder()).map_err(|e| e.to_string())?;
    if let Some(f) = stand_in() {
        return std::fs::copy(f.join(name), to).map(drop).map_err(|e| format!("{name}: {e}"));
    }
    let part = to.with_extension("part");
    let _ = std::fs::remove_file(&part);
    let mut c = Command::new(curl());
    c.args(["--fail", "--silent", "--show-error", "--location", "--max-redirs", "5", "--proto", "=https", "--proto-redir", "=https"]);
    c.args(["--connect-timeout", "20", "--max-time", &longest.to_string(), "--max-filesize", &LARGEST.to_string(), "--user-agent", "Railshot", "--output"]);
    c.arg(&part).arg(format!("{address}/{name}")).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    let mut child = pc::quiet(&mut c).spawn().map_err(|e| format!("curl could not be started: {e}"))?;
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        if let Some(g) = got {
            g.store(std::fs::metadata(&part).map_or(0, |m| m.len()), Relaxed);
        }
        std::thread::sleep(Duration::from_millis(60));
    };
    if !status.success() {
        let _ = std::fs::remove_file(&part);
        return Err(match status.code() {
            Some(5..=7 | 28 | 35) => "GitHub can't be reached right now".into(),
            Some(22) => "GitHub has no such file".into(),
            _ => pc::last_words(&mut child),
        });
    }
    std::fs::rename(&part, to).map_err(|e| e.to_string())
}

/// The newest release, if it is newer than this program.
pub fn check() -> Result<Option<Release>, String> {
    let list = folder().join(LIST);
    fetch(&format!("{RELEASES}/latest/download"), LIST, &list, 60, None)?;
    let r = Release::read(&std::fs::read_to_string(&list).map_err(|e| e.to_string())?)?;
    Ok(is_newer(&r.version, pc::VERSION).then_some(r))
}

/// The installer of a release, checked. It is only downloaded once. `got` counts the bytes on the way.
pub fn download(r: &Release, got: &AtomicU64) -> Result<PathBuf, String> {
    let file = r.installer();
    if !r.arrived() {
        fetch(&format!("{RELEASES}/download/v{}", r.version), &r.file, &file, 3600, Some(got))?;
        if !r.arrived() {
            let _ = std::fs::remove_file(&file);
            return Err("The download was not the file that the release names, so it was thrown away".into());
        }
    }
    pc::write(&folder().join("ready.json"), &serde_json::to_string(r).map_err(|e| e.to_string())?)?;
    Ok(file)
}

/// A newer version that has been downloaded and waits to be put in.
pub fn ready() -> Option<Release> {
    let r = Release::read(&std::fs::read_to_string(folder().join("ready.json")).ok()?).ok()?;
    (is_newer(&r.version, pc::VERSION) && r.arrived()).then_some(r)
}

/// How often the version that waits has been tried. One that fails again and again must not keep the program from starting.
pub fn tries(add: bool) -> u32 {
    let file = folder().join("tries");
    let n = std::fs::read_to_string(&file).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
    if add {
        let _ = pc::write(&file, &(n + 1).to_string());
    }
    n
}

/// Throw away what older updates have left behind.
pub fn tidy() {
    let own = pc::own_folder();
    let old = std::fs::read_dir(&own).into_iter().flatten().flatten().map(|f| f.path());
    for f in old.filter(|f| f.extension().is_some_and(|e| e == "old")) {
        // One that still runs stays for next time.
        let _ = std::fs::remove_file(f);
    }
    if ready().is_none() {
        let waits = std::fs::read_dir(folder()).into_iter().flatten().flatten().map(|f| f.path());
        let long_ago = |f: &Path| f.metadata().and_then(|m| m.modified()).is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|d| d > Duration::from_secs(60)));
        for f in waits.filter(|f| f.extension().is_some_and(|e| e == "exe" || e == "part") && long_ago(f)) {
            let _ = std::fs::remove_file(f);
        }
        let _ = std::fs::remove_file(folder().join("ready.json"));
        let _ = std::fs::remove_file(folder().join("tries"));
    }
}

/// Hand over to the update screen, a copy of the start program that is not in the way of the new one. The caller then ends.
pub fn open_screen() -> Result<(), String> {
    let own = pc::program("railshot-start").ok_or("railshot-start.exe is missing. Install Railshot again to repair it.")?;
    std::fs::create_dir_all(folder()).map_err(|e| e.to_string())?;
    let copy = folder().join(format!("Railshot Update{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(&own, &copy).map_err(|e| format!("{}: {e}", copy.display()))?;
    Command::new(copy).arg("--update-ui").arg(own).current_dir(folder()).spawn().map(drop).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_as_numbers() {
        assert!(is_newer("0.10.0", "0.9.9") && is_newer("v1.0.0", "0.9.9"));
        assert!(!is_newer("0.2.0", "0.2.0") && !is_newer("0.1.9", "0.2.0"));
        assert!(!is_newer("1.0", "0.2.0") && !is_newer("latest", "0.2.0") && !is_newer("1.0.0.1", "0.2.0"));
    }

    #[test]
    fn odd_lists_are_refused() {
        let hash = "a".repeat(64);
        let list = |file: &str, size: u64| format!(r#"{{"version":"0.2.0","file":"{file}","sha256":"{hash}","size":{size}}}"#);
        assert!(Release::read(&list("Railshot-Setup-0.2.0.exe", 5)).is_ok());
        for (file, size) in [("../x.exe", 5), ("a/b.exe", 5), ("a.bat", 5), ("a.exe", 0), ("a.exe", u64::MAX), ("a b.exe", 5)] {
            assert!(Release::read(&list(file, size)).is_err(), "{file} {size}");
        }
    }
}
