//! GLB files that were packed with the glTF extension EXT_meshopt_compression, as `tools/heroes/small.py` writes them, made plain again for the
//! reader of GLB files. Heroes are a third of the size this way.

use meshopt::ffi;
use serde_json::Value;

const EXT: &str = "EXT_meshopt_compression";
/// More than any figure needs, so that a damaged file can't ask for all the memory.
const MOST: usize = 256 << 20;

/// A GLB file, packed or not.
pub fn open(file: &[u8]) -> Result<gltf::Gltf, String> {
    let plain = unpack(file)?;
    gltf::Gltf::from_slice(plain.as_deref().unwrap_or(file)).map_err(|e| e.to_string())
}

/// The same file without the extension, or nothing if it isn't packed.
fn unpack(file: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let Ok(glb) = gltf::Glb::from_slice(file) else { return Ok(None) };
    let mut doc: Value = serde_json::from_slice(&glb.json).map_err(|e| e.to_string())?;
    let named = |v: &Value| v.as_str() == Some(EXT);
    if !doc["extensionsRequired"].as_array().is_some_and(|l| l.iter().any(named)) {
        return Ok(None);
    }
    let packed = glb.bin.ok_or("nothing inside")?;
    let mut blob: Vec<u8> = vec![];
    for view in doc["bufferViews"].as_array_mut().ok_or("no views")? {
        let whole = |v: &Value, k: &str| v[k].as_u64().map_or(0, |n| n as usize);
        let from = blob.len();
        match view.as_object_mut().and_then(|v| v.remove("extensions")).map(|mut e| e[EXT].take()).filter(|e| e.is_object()) {
            Some(e) => {
                let (at, long, count, step) = (whole(&e, "byteOffset"), whole(&e, "byteLength"), whole(&e, "count"), whole(&e, "byteStride"));
                let data = at.checked_add(long).and_then(|end| packed.get(at..end)).ok_or("a packed part is missing")?;
                let size = count.checked_mul(step).filter(|s| *s > 0 && s + from <= MOST).ok_or("a packed part is too large")?;
                blob.resize(from + size, 0);
                numbers(&mut blob[from..], data, count, step, e["mode"].as_str().unwrap_or_default(), e["filter"].as_str().unwrap_or("NONE"))?;
                view["byteLength"] = size.into();
            }
            None => {
                let (at, long) = (whole(view, "byteOffset"), whole(view, "byteLength"));
                blob.extend_from_slice(at.checked_add(long).and_then(|end| packed.get(at..end)).ok_or("a part is missing")?);
            }
        }
        view["buffer"] = 0.into();
        view["byteOffset"] = from.into();
        blob.resize(blob.len().next_multiple_of(4), 0);
    }
    doc["buffers"] = serde_json::json!([{ "byteLength": blob.len() }]);
    for list in ["extensionsRequired", "extensionsUsed"] {
        if let Some(l) = doc[list].as_array_mut() {
            l.retain(|v| !named(v));
        }
    }
    let json = serde_json::to_vec(&doc).map_err(|e| e.to_string())?;
    gltf::Glb { header: gltf::binary::Header { magic: *b"glTF", version: 2, length: 0 }, json: json.into(), bin: Some(blob.into()) }.to_vec().map(Some).map_err(|e| e.to_string())
}

/// Unpacks `count` entries of `step` bytes into `to`, which has just that size.
fn numbers(to: &mut [u8], data: &[u8], count: usize, step: usize, mode: &str, filter: &str) -> Result<(), String> {
    debug_assert_eq!(to.len(), count * step);
    // The unpacking itself may be given anything: it never writes more than it was told, and says when the data makes no sense.
    // What it asks of its callers are the sizes, checked here, and numbers of 2 and 4 bytes that lie as such in memory, which an own list of u32 does.
    let mut room = vec![0u32; to.len().div_ceil(4)];
    let (out, long) = (room.as_mut_ptr().cast::<std::ffi::c_void>(), data.len());
    let said = match mode {
        "ATTRIBUTES" if step % 4 == 0 && step <= 256 => unsafe { ffi::meshopt_decodeVertexBuffer(out, count, step, data.as_ptr(), long) },
        "TRIANGLES" if (step == 2 || step == 4) && count % 3 == 0 => unsafe { ffi::meshopt_decodeIndexBuffer(out, count, step, data.as_ptr(), long) },
        _ => return Err(format!("parts of the kind {mode} can't be read")),
    };
    if said != 0 {
        return Err("a packed part is damaged".into());
    }
    match filter {
        "NONE" => {}
        "OCTAHEDRAL" if step == 4 || step == 8 => unsafe { ffi::meshopt_decodeFilterOct(out, count, step) },
        "QUATERNION" if step == 8 => unsafe { ffi::meshopt_decodeFilterQuat(out, count, step) },
        "EXPONENTIAL" if step % 4 == 0 => unsafe { ffi::meshopt_decodeFilterExp(out, count, step) },
        _ => return Err(format!("the filter {filter} can't be read")),
    }
    to.copy_from_slice(&bytemuck::cast_slice(&room)[..to.len()]);
    Ok(())
}

/// What lies in half the size at this corner of a grey picture, in full size: a square as wide as the picture, soft in between.
pub fn wide(from: &image::GrayImage, left: u32, top: u32) -> Vec<u8> {
    let (w, n) = (from.width() as usize, from.width() as usize / 2);
    let row = |y: usize| &from.as_raw()[(top as usize + y.min(n - 1)) * w + left as usize..][..n];
    let mut all = Vec::with_capacity(w * w);
    for y in 0..w {
        // Three parts of the nearest and one of the next, in both directions.
        let (near, next) = (row(y / 2), row(if y % 2 == 1 { y / 2 + 1 } else { (y / 2).saturating_sub(1) }));
        let at = |x: usize| near[x] as u32 * 3 + next[x] as u32;
        for x in 0..n {
            let here = at(x) * 3 + 8;
            all.push(((here + at(x.saturating_sub(1))) >> 4) as u8);
            all.push(((here + at((x + 1).min(n - 1))) >> 4) as u8);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_files_are_read_and_damaged_ones_refused() {
        let file = crate::arms::sculpt::READY[0].1[0];
        let whole = open(file).unwrap();
        assert!(whole.blob.is_some_and(|b| b.len() > file.len()) && whole.document.meshes().count() > 1);
        let file = crate::kit::hero::HEROES[0].1[2];
        let whole = open(file).unwrap();
        assert!(whole.blob.is_some_and(|b| b.len() > file.len()) && whole.document.animations().count() > 10);
        // Cut short, and with other bytes here and there: an answer of any kind, but no crash.
        assert!(unpack(&file[..file.len() / 2]).is_err() || open(&file[..file.len() / 2]).is_err());
        for i in 0..40 {
            let mut bad = file.to_vec();
            let n = bad.len();
            for k in 0..8 {
                bad[n - 1 - (i * 7919 + k * 104_729) % (n / 2)] ^= 0x5a;
            }
            let _ = open(&bad);
        }
    }
}
