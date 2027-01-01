//! Rebuilds the skin files that the extraction split into chunks.
use crate::assets::reader::{FileReader, Result};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const INCOMPLETE: &str =
    "incomplete skin in the data folder: choose it again to read it from the game";

/// If it is a chunk list, gives the whole content instead. `file`: the path of the skin; the chunks are in ../chunks.
pub fn join_chunks(b: Vec<u8>, file: &Path) -> Result<Vec<u8>> {
    if b.len() < 20 || &b[4..8] != b"JUNT" {
        return Ok(b);
    }
    let bad = || "bad chunk list".to_string();
    let mut l = FileReader::new(&b[8..]);
    let (n, total) = (l.int()?, l.one::<i64>()?);
    if usize::try_from(n) != Ok((b.len() - 20) / 20) || !(4..=1 << 31).contains(&total) {
        return Err(bad());
    }
    let mut whole = vec![0; total as usize];
    whole[..4].copy_from_slice(&b[..4]);
    let mut rest = &mut whole[4..];
    let mut parts = Vec::new();
    for _ in 0..n {
        use std::fmt::Write;
        let mut name = String::new();
        for c in l.bytes(16)? {
            let _ = write!(name, "{c:02x}");
        }
        let size = usize::try_from(l.int()?).map_err(|_| bad())?;
        if size == 0 || size > rest.len() {
            return Err(bad());
        }
        let (now, then) = std::mem::take(&mut rest).split_at_mut(size);
        rest = then;
        parts.push((name, Mutex::new(now)));
    }
    if !rest.is_empty() {
        return Err(bad());
    }
    let folder = file
        .parent()
        .and_then(Path::parent)
        .unwrap_or(Path::new(""))
        .join("chunks");
    let place = |name: &str| folder.join(&name[..2]).join(name);
    let turn = AtomicUsize::new(0);
    let broken = Mutex::new(None);
    let work = || {
        let unpacks = packed::Unpacker::new();
        while broken.lock().unwrap().is_none() {
            let k = turn.fetch_add(1, Ordering::Relaxed);
            let Some((name, to)) = parts.get(k) else {
                break;
            };
            let mut to = to.lock().unwrap();
            let good = std::fs::read(place(name)).is_ok_and(|c| {
                if c.len() == to.len() {
                    to.copy_from_slice(&c);
                    return true;
                }
                !c.is_empty() && unpacks.as_ref().is_some_and(|u| u.unpack(&c, &mut to))
            });
            if !good {
                *broken.lock().unwrap() = Some(k);
            }
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 6));
    std::thread::scope(|s| {
        for _ in 1..threads {
            s.spawn(work);
        }
        work();
    });
    if let Some(k) = broken.into_inner().unwrap() {
        // the next time the skin is chosen it is read from the game again
        let _ = std::fs::remove_file(place(&parts[k].0));
        let _ = std::fs::remove_file(file);
        return Err(INCOMPLETE.into());
    }
    drop(parts);
    Ok(whole)
}

/// The compression is the one of Windows itself (XPRESS with Huffman), as the extractor uses it.
#[cfg(windows)]
mod packed {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    const XPRESS_HUFF: u32 = 4;

    #[link(name = "cabinet", kind = "raw-dylib")]
    unsafe extern "system" {
        fn CreateDecompressor(
            algorithm: u32,
            allocation: *const c_void,
            to: *mut *mut c_void,
        ) -> i32;
        fn Decompress(
            handle: *mut c_void,
            from: *const c_void,
            size: usize,
            to: *mut c_void,
            room: usize,
            gave: *mut usize,
        ) -> i32;
        fn CloseDecompressor(handle: *mut c_void) -> i32;
    }

    pub struct Unpacker(*mut c_void);

    impl Unpacker {
        pub fn new() -> Option<Self> {
            let mut h = null_mut();
            // SAFETY: it only writes the handle, and without an allocation routine it uses the usual one
            (unsafe { CreateDecompressor(XPRESS_HUFF, null(), &mut h) } != 0).then_some(Self(h))
        }

        pub fn unpack(&self, from: &[u8], to: &mut [u8]) -> bool {
            let mut gave = 0;
            // SAFETY: both sizes are those of the slices, and the handle is open until `drop`
            let good = unsafe {
                Decompress(
                    self.0,
                    from.as_ptr().cast(),
                    from.len(),
                    to.as_mut_ptr().cast(),
                    to.len(),
                    &mut gave,
                )
            };
            good != 0 && gave == to.len()
        }
    }

    impl Drop for Unpacker {
        fn drop(&mut self) {
            // SAFETY: the handle is ours, and nobody uses it after this
            unsafe { CloseDecompressor(self.0) };
        }
    }
}

/// Elsewhere only what was stored as it is can be read.
#[cfg(not(windows))]
mod packed {
    pub struct Unpacker;

    impl Unpacker {
        pub fn new() -> Option<Self> {
            None
        }

        pub fn unpack(&self, _: &[u8], _: &mut [u8]) -> bool {
            false
        }
    }
}
