//! Rebuilds the skin files that the extraction split into chunks.
use crate::assets::reader::{FileReader, Result};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const INCOMPLETE: &str =
    "incomplete skin in the data folder. It can't be put together without the chunk";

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
        // The original deletes both files here, to read them from the game again. This only says which one it is:
        // the folder may hold things that nobody can read again.
        return Err(format!("{INCOMPLETE} {}", parts[k].0));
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

/// The same where there is no Windows to ask: [MS-XCA] 2.2, in the wrapping of the Compression API.
#[cfg(not(windows))]
mod packed {
    const HEAD: usize = 24;
    const SYMBOLS: usize = 512;
    /// What one table of codes is good for.
    const PIECE: usize = 65_536;
    const LONGEST: usize = 15;

    pub struct Unpacker;

    /// Takes bits from the top, and refills itself with two bytes at a time.
    struct Bits<'a> {
        from: &'a [u8],
        at: usize,
        next: u32,
        extra: i32,
    }

    impl Bits<'_> {
        fn bytes<const N: usize>(&mut self) -> Option<[u8; N]> {
            let b = self.from.get(self.at..self.at + N)?.try_into().ok()?;
            self.at += N;
            Some(b)
        }
        /// After the end there are only zeros.
        fn two(&mut self) -> u32 {
            self.bytes().map_or(0, |b| u16::from_le_bytes(b).into())
        }
        fn start(&mut self) {
            self.next = self.two() << 16;
            self.next |= self.two();
            self.extra = 16;
        }
        fn skip(&mut self, n: u32) {
            self.next = self.next.checked_shl(n).unwrap_or(0);
            self.extra -= n as i32;
            if self.extra < 0 {
                self.next |= self.two() << -self.extra;
                self.extra += 16;
            }
        }
    }

    /// The symbol and the length of every code of 15 bits.
    fn codes(lengths: &[u8]) -> Option<Vec<(u16, u8)>> {
        let mut all = Vec::with_capacity(1 << LONGEST);
        for length in 1..=LONGEST {
            for symbol in 0..SYMBOLS {
                let own = lengths[symbol / 2] >> (4 * (symbol % 2)) & 15;
                if usize::from(own) == length {
                    let n = all.len() + (1 << (LONGEST - length));
                    all.resize(n, (symbol as u16, own));
                }
            }
        }
        // where everything is the same, one code stands alone and leaves room behind it
        let last = *all.last()?;
        (all.len() <= 1 << LONGEST).then(|| {
            all.resize(1 << LONGEST, last);
            all
        })
    }

    fn block(from: &[u8], to: &mut [u8]) -> Option<()> {
        let mut b = Bits {
            from,
            at: 0,
            next: 0,
            extra: 0,
        };
        let mut n = 0;
        while n < to.len() {
            let codes = codes(&b.bytes::<{ SYMBOLS / 2 }>()?)?;
            b.start();
            let ends = (n + PIECE).min(to.len());
            while n < ends {
                let (symbol, length) = codes[(b.next >> (32 - LONGEST)) as usize];
                b.skip(length.into());
                if symbol < 256 {
                    to[n] = symbol as u8;
                    n += 1;
                    continue;
                }
                let (mut long, far) = (usize::from(symbol & 15), u32::from(symbol - 256) >> 4);
                if long == 15 {
                    long += usize::from(b.bytes::<1>()?[0]);
                    if long == 15 + 255 {
                        long = b.two() as usize;
                        if long == 0 {
                            long = u32::from_le_bytes(b.bytes()?) as usize;
                        }
                    }
                }
                let back = (1usize << far) + (u64::from(b.next) >> (32 - far)) as usize;
                b.skip(far);
                let long = long + 3;
                if back > n || long > to.len() - n {
                    return None;
                }
                for k in n..n + long {
                    to[k] = to[k - back];
                }
                n += long;
            }
        }
        Some(())
    }

    impl Unpacker {
        pub fn new() -> Option<Self> {
            Some(Self)
        }

        pub fn unpack(&self, from: &[u8], to: &mut [u8]) -> bool {
            let mut all = || {
                let size = |at| Some(u64::from_le_bytes(from.get(at..at + 8)?.try_into().ok()?));
                let (whole, each) = (size(8)?, usize::try_from(size(16)?).ok()?);
                if from[..4] != [0x0a, 0x51, 0xe5, 0xc0] || whole != to.len() as u64 || each == 0 {
                    return None;
                }
                let mut rest = &from[HEAD..];
                for part in to.chunks_mut(each) {
                    let (n, then) = rest.split_first_chunk()?;
                    let (now, then) = then.split_at_checked(u32::from_le_bytes(*n) as usize)?;
                    if now.len() == part.len() {
                        part.copy_from_slice(now);
                    } else {
                        block(now, part)?;
                    }
                    rest = then;
                }
                Some(())
            };
            all().is_some()
        }
    }
}

/// Chunks as the extractor packs them, put together again by Windows itself.
#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    #[link(name = "cabinet", kind = "raw-dylib")]
    unsafe extern "system" {
        fn CreateCompressor(algorithm: u32, allocation: *const c_void, to: *mut *mut c_void)
        -> i32;
        fn Compress(
            handle: *mut c_void,
            from: *const c_void,
            size: usize,
            to: *mut c_void,
            room: usize,
            gave: *mut usize,
        ) -> i32;
        fn CloseCompressor(handle: *mut c_void) -> i32;
    }

    fn pack(from: &[u8]) -> Vec<u8> {
        let (mut h, mut gave, mut to) = (null_mut(), 0, vec![0; from.len() * 2 + 1024]);
        // SAFETY: the sizes are those of the vectors, and the handle is closed once, at the end
        unsafe {
            assert_ne!(CreateCompressor(4, null(), &mut h), 0);
            let (size, room) = (from.len(), to.len());
            let good = Compress(
                h,
                from.as_ptr().cast(),
                size,
                to.as_mut_ptr().cast(),
                room,
                &mut gave,
            );
            assert_ne!(good, 0);
            CloseCompressor(h);
        }
        to.truncate(gave);
        to
    }

    #[test]
    fn packed_chunks_come_back_and_nothing_is_deleted() {
        let home = std::env::temp_dir().join(format!("valengine-chunks-{}", std::process::id()));
        let parts: Vec<Vec<u8>> = (1..40u32)
            .map(|k| (0..k * 3001).map(|i| (i * k / 7 % 251) as u8).collect())
            .collect();
        let mut list = b"TRAtJUNT".to_vec();
        list.extend((parts.len() as i32).to_le_bytes());
        let total = 4 + parts.iter().map(Vec::len).sum::<usize>();
        list.extend((total as i64).to_le_bytes());
        let name = |k: usize| format!("{k:02x}{}", "0".repeat(30));
        for (k, p) in parts.iter().enumerate() {
            list.push(k as u8);
            list.extend([0; 15]);
            list.extend((p.len() as i32).to_le_bytes());
            let folder = home.join("chunks").join(&name(k)[..2]);
            std::fs::create_dir_all(&folder).unwrap();
            // some are stored as they are
            let stored = if k % 5 == 0 { p.clone() } else { pack(p) };
            std::fs::write(folder.join(name(k)), stored).unwrap();
        }
        let skin = home.join("skins/Red.weapon");
        let whole = join_chunks(list.clone(), &skin).unwrap();
        assert_eq!(whole, [b"TRAt".to_vec(), parts.concat()].concat());

        let broken = home.join("chunks/01").join(name(1));
        std::fs::write(&broken, b"no").unwrap();
        assert!(join_chunks(list, &skin).unwrap_err().ends_with(&name(1)));
        assert!(broken.exists());
        std::fs::remove_dir_all(home).unwrap();
    }
}
