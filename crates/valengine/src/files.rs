//! Files that people made, which a crash or a power cut must not take away, and the big ones that are read from the game.
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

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

/// A whole file in memory. The map has hundreds of megabytes: they are read by several threads.
pub fn read_whole(file: &Path) -> std::io::Result<Vec<u8>> {
    const PART: usize = 8 << 20;
    const THREADS: usize = 4;
    let f = std::fs::File::open(file)?;
    let mut to = vec![0; f.metadata()?.len() as usize];
    let good = AtomicBool::new(true);
    let parts = std::sync::Mutex::new(to.chunks_mut(PART).enumerate());
    let work = || {
        while good.load(Ordering::Relaxed) {
            let next = parts.lock().ok().and_then(|mut p| p.next());
            let Some((k, part)) = next else { break };
            if read_at(&f, part, (k * PART) as u64).is_err() {
                good.store(false, Ordering::Relaxed);
            }
        }
    };
    std::thread::scope(|s| {
        for _ in 1..f
            .metadata()
            .map_or(1, |m| m.len() as usize)
            .div_ceil(PART)
            .min(THREADS)
        {
            s.spawn(work);
        }
        work();
    });
    if !good.into_inner() {
        return Err(std::io::ErrorKind::UnexpectedEof.into());
    }
    Ok(to)
}

#[cfg(unix)]
fn read_at(f: &std::fs::File, to: &mut [u8], from: u64) -> std::io::Result<()> {
    std::os::unix::fs::FileExt::read_exact_at(f, to, from)
}

#[cfg(windows)]
fn read_at(f: &std::fs::File, mut to: &mut [u8], mut from: u64) -> std::io::Result<()> {
    while !to.is_empty() {
        let n = std::os::windows::fs::FileExt::seek_read(f, to, from)?;
        if n == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        to = &mut to[n..];
        from += n as u64;
    }
    Ok(())
}
