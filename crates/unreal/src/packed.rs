//! The ways in which files are made smaller.

use std::io::Read;

/// More than this at once is a damaged file.
const MOST: usize = 1 << 31;

pub fn unpack(method: &str, small: &[u8], full: usize) -> Result<Vec<u8>, String> {
    if full > MOST {
        return Err("this file is damaged".into());
    }
    let bad = |e: &dyn std::fmt::Display| format!("a part packed with {method} is damaged: {e}");
    let mut out = vec![];
    match method.to_ascii_lowercase().as_str() {
        "" | "none" => return Ok(small[..full.min(small.len())].to_vec()),
        "zlib" => drop(flate2::read::ZlibDecoder::new(small).take(full as u64).read_to_end(&mut out).map_err(|e| bad(&e))?),
        "gzip" => drop(flate2::read::GzDecoder::new(small).take(full as u64).read_to_end(&mut out).map_err(|e| bad(&e))?),
        "zstd" => drop(ruzstd::decoding::StreamingDecoder::new(small).map_err(|e| bad(&e))?.take(full as u64).read_to_end(&mut out).map_err(|e| bad(&e))?),
        "brotli" => drop(brotli_decompressor::Decompressor::new(small, 1 << 16).take(full as u64).read_to_end(&mut out).map_err(|e| bad(&e))?),
        "lz4" => out = lz4_flex::block::decompress(small, full).map_err(|e| bad(&e))?,
        #[cfg(feature = "oodle")]
        "oodle" => {
            out = vec![0; full];
            // The library stops with a panic on some damaged files.
            let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| oozextract::Extractor::new().read_from_slice(small, &mut out).map_err(|e| format!("{e:?}"))));
            let n = done.map_err(|_| bad(&"it can't be unpacked"))?.map_err(|e| bad(&e))?;
            out.truncate(n);
        }
        #[cfg(not(feature = "oodle"))]
        "oodle" => return Err("this game is packed with Oodle, which this build of Railshot can't unpack yet. Choose your project (the .uproject) instead, or turn off \"Compress\" in its packaging settings and package it again".into()),
        _ => return Err(format!("this file is packed with {method}, which Railshot can't unpack")),
    }
    if out.len() != full {
        return Err(bad(&format!("{} bytes came out, not {full}", out.len())));
    }
    Ok(out)
}
