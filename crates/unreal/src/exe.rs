//! A Windows program as it would lie in memory, without ever starting it.

use std::collections::HashMap;

struct Section {
    at: u32,
    /// With what only exists once the program runs.
    full: u32,
    writes: bool,
    len: u32,
    file: u32,
    code: bool,
}

pub struct Exe {
    data: Vec<u8>,
    base: u64,
    sections: Vec<Section>,
    /// Where each function begins and ends, in order.
    functions: Vec<(u32, u32)>,
}

fn u16_in(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?))
}
fn u32_in(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}
fn u64_in(d: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(d.get(at..at + 8)?.try_into().ok()?))
}

impl Exe {
    pub fn new(data: Vec<u8>) -> Result<Self, String> {
        const NO: &str = "this is not a 64-bit Windows program";
        if data.get(..2) != Some(b"MZ") {
            return Err(NO.into());
        }
        let pe = u32_in(&data, 60).ok_or(NO)? as usize;
        if data.get(pe..pe.saturating_add(4)) != Some(b"PE\0\0") || u16_in(&data, pe + 4) != Some(0x8664) {
            return Err(NO.into());
        }
        let count = u16_in(&data, pe + 6).ok_or(NO)? as usize;
        let more = u16_in(&data, pe + 20).ok_or(NO)? as usize;
        let base = u64_in(&data, pe + 24 + 24).ok_or(NO)?;
        let mut sections = vec![];
        for i in 0..count {
            let s = pe + 24 + more + i * 40;
            let get = |o| u32_in(&data, s + o).ok_or(NO);
            let (size, at, raw, file, kind) = (get(8)?, get(12)?, get(16)?, get(20)?, get(36)?);
            if (file as usize) < data.len() {
                let len = size.min(raw).min((data.len() - file as usize) as u32);
                sections.push(Section { at, full: size, writes: kind >> 31 == 1, len, file, code: kind & 0x2000_0000 != 0 });
            }
        }
        let mut exe = Self { data, base, sections, functions: vec![] };
        // The list of functions that Windows needs for errors.
        let table = pe + 24 + 112 + 3 * 8;
        if let (Some(at), Some(len)) = (u32_in(&exe.data, table), u32_in(&exe.data, table + 4)) {
            let list = exe.bytes(at, len as usize).unwrap_or_default();
            let mut all: Vec<(u32, u32)> = Vec::with_capacity(list.len() / 12);
            for f in list.chunks_exact(12) {
                let (Some(start), Some(end), Some(mut unwind)) = (u32_in(f, 0), u32_in(f, 4), u32_in(f, 8)) else { continue };
                let mut first = start;
                // A piece of a function names the one it belongs to.
                for _ in 0..8 {
                    let Some(u) = exe.bytes(unwind, 4) else { break };
                    if u[0] >> 3 & 4 == 0 {
                        break;
                    }
                    let next = unwind + 4 + (u[2] as u32).div_ceil(2) * 4;
                    let (Some(s), Some(n)) = (exe.u32(next), exe.u32(next + 8)) else { break };
                    (first, unwind) = (s, n);
                }
                all.push((start, if first == start { end } else { first | 1 << 31 }));
            }
            all.sort_unstable();
            exe.functions = all;
        }
        Ok(exe)
    }

    fn section(&self, at: u32) -> Option<&Section> {
        self.sections.iter().find(|s| at >= s.at && at - s.at < s.len)
    }
    /// Exactly so many bytes.
    pub fn bytes(&self, at: u32, len: usize) -> Option<&[u8]> {
        let s = self.section(at)?;
        let from = at - s.at;
        ((s.len - from) as usize >= len).then(|| &self.data[(s.file + from) as usize..][..len])
    }
    pub fn u32(&self, at: u32) -> Option<u32> {
        u32_in(self.bytes(at, 4)?, 0)
    }
    pub fn u64(&self, at: u32) -> Option<u64> {
        u64_in(self.bytes(at, 8)?, 0)
    }
    /// What a pointer at this place points to. `None` if it isn't one.
    pub fn pointer(&self, at: u32) -> Option<u32> {
        self.place(self.u64(at)?)
    }
    pub fn place(&self, address: u64) -> Option<u32> {
        let at = u32::try_from(address.checked_sub(self.base)?).ok()?;
        self.section(at).map(|_| at)
    }
    pub fn is_code(&self, at: u32) -> bool {
        self.section(at).is_some_and(|s| s.code)
    }
    /// Whether this is the address of something that changes while the program runs.
    pub fn can_change(&self, address: u64) -> bool {
        address.checked_sub(self.base).is_some_and(|at| self.sections.iter().any(|s| s.writes && at >= s.at as u64 && at - (s.at as u64) < s.full as u64))
    }
    /// A short plain text that ends with a zero.
    pub fn text(&self, at: u32) -> Option<&str> {
        let s = self.section(at)?;
        let from = (s.file + at - s.at) as usize;
        let rest = &self.data[from..(from + 1024).min((s.file + s.len) as usize)];
        let end = rest.iter().position(|b| *b == 0)?;
        std::str::from_utf8(&rest[..end]).ok()
    }
    /// The same for Windows' wide text.
    pub fn wide(&self, at: u32) -> Option<String> {
        let mut out = String::new();
        for i in 0..512 {
            let b = self.bytes(at + i * 2, 2)?;
            match u16::from_le_bytes([b[0], b[1]]) {
                0 => return Some(out),
                c @ 32..127 => out.push(c as u8 as char),
                _ => return None,
            }
        }
        None
    }
    /// Every place of the data, in steps of eight bytes, with what stands there.
    pub fn words(&self) -> impl Iterator<Item = (u32, u64)> + '_ {
        self.sections.iter().filter(|s| !s.code).flat_map(|s| {
            let part = &self.data[s.file as usize..][..s.len as usize];
            part.chunks_exact(8).enumerate().map(move |(i, b)| (s.at + i as u32 * 8, u64::from_le_bytes(b.try_into().unwrap())))
        })
    }

    /// The beginning of the function that this place is in.
    pub fn function(&self, at: u32) -> Option<u32> {
        let (start, end) = self.functions[..self.functions.partition_point(|f| f.0 <= at)].last().copied()?;
        if end >> 31 == 1 { Some(end & !(1 << 31)) } else { (at < end).then_some(start) }
    }
    pub fn end_of(&self, function: u32) -> Option<u32> {
        let i = self.functions.binary_search_by_key(&function, |f| f.0).ok()?;
        (self.functions[i].1 >> 31 == 0).then_some(self.functions[i].1)
    }
    /// Through jumps that do nothing else.
    pub fn follow(&self, mut f: u32) -> u32 {
        for _ in 0..4 {
            match self.bytes(f, 5) {
                Some([0xe9, a, b, c, d]) => f = f.wrapping_add(5).wrapping_add_signed(i32::from_le_bytes([*a, *b, *c, *d])),
                _ => break,
            }
        }
        f
    }
    /// Where code takes the address of something: the place in the code, the register, and what it takes.
    fn taken_in(&self, from: u32, code: &[u8], mut each: impl FnMut(u32, u8, u32)) {
        for i in 0..code.len().saturating_sub(6) {
            if code[i + 1] == 0x8d && matches!(code[i], 0x48 | 0x4c) && code[i + 2] & 0xc7 == 5 {
                let to = i32::from_le_bytes(code[i + 3..i + 7].try_into().unwrap());
                let register = (code[i + 2] >> 3 & 7) | (code[i] & 4) << 1;
                each(from + i as u32, register, (from + i as u32 + 7).wrapping_add_signed(to));
            }
        }
    }
    pub fn taken_by(&self, function: u32) -> Vec<(u8, u32)> {
        let mut out = vec![];
        let end = self.end_of(function).unwrap_or(function + 256);
        if let Some(code) = self.bytes(function, (end - function) as usize) {
            self.taken_in(function, code, |_, r, to| out.push((r, to)));
        }
        out
    }
    /// Which functions take the address of these things. Goes through the whole program once, and tells how far it is.
    pub fn takers<T: Copy>(&self, of: &HashMap<u32, T>, told: &mut dyn FnMut(f32) -> Result<(), String>) -> Result<Vec<(u32, T)>, String> {
        const STEP: usize = 16 << 20;
        let all: usize = self.sections.iter().filter(|s| s.code).map(|s| s.len as usize).sum();
        let (mut out, mut done) = (vec![], 0);
        for s in self.sections.iter().filter(|s| s.code) {
            let code = &self.data[s.file as usize..][..s.len as usize];
            for start in (0..code.len()).step_by(STEP) {
                // Each step sees the six bytes behind it, so that nothing between two of them is missed.
                self.taken_in(s.at + start as u32, &code[start..code.len().min(start + STEP + 6)], |at, _, to| {
                    if let Some(t) = of.get(&to)
                        && let Some(f) = self.function(at)
                    {
                        out.push((f, *t));
                    }
                });
                done += STEP.min(code.len() - start);
                told(done as f32 / all.max(1) as f32)?;
            }
        }
        Ok(out)
    }
    /// The version of the engine, such as 5.5, if the program says it.
    pub fn engine_version(&self) -> Option<(u32, u32)> {
        // "++UE5+Release-5.5" stands in every program in wide letters.
        let mark: Vec<u8> = "+Release-".bytes().flat_map(|b| [b, 0]).collect();
        for s in self.sections.iter().filter(|s| !s.code) {
            let part = &self.data[s.file as usize..][..s.len as usize];
            for i in 0..part.len().saturating_sub(mark.len() + 16) {
                if part[i] == b'+' && part[i..].starts_with(&mark) {
                    let text: String = part[i + mark.len()..].chunks_exact(2).take(6).map_while(|c| (c[1] == 0 && (c[0].is_ascii_digit() || c[0] == b'.')).then_some(c[0] as char)).collect();
                    let mut n = text.split('.').map_while(|t| t.parse().ok());
                    if let (Some(a), Some(b)) = (n.next(), n.next()) {
                        return Some((a, b));
                    }
                }
            }
        }
        None
    }
}
