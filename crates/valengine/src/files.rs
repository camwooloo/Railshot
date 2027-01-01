//! Files that people made, which a crash or a power cut must not take away.
use std::io::Write;
use std::path::Path;

/// Writes a file aside and puts it in the place of the definitive one. What was there stays whole until the new one is on the disk.
pub fn save(file: &Path, what: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut fresh = file.as_os_str().to_owned();
    fresh.push(".tmp");
    let mut out = std::fs::File::create(&fresh)?;
    out.write_all(what)?;
    out.sync_all()?;
    drop(out);
    std::fs::rename(&fresh, file)
}
