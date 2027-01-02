//! Reading numbers and texts one after another, never past the end.

#[derive(Clone)]
pub struct Reader<'a> {
    pub data: &'a [u8],
    pub at: usize,
}

const SHORT: &str = "the file ends too early";

macro_rules! number {
    ($($name:ident $t:ty),*) => {$(
        pub fn $name(&mut self) -> Result<$t, String> {
            Ok(<$t>::from_le_bytes(self.take(size_of::<$t>())?.try_into().unwrap()))
        }
    )*};
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }
    number!(u8 u8, i8 i8, u16 u16, i16 i16, u32 u32, i32 i32, u64 u64, i64 i64, f32 f32, f64 f64);
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).filter(|e| *e <= self.data.len()).ok_or(SHORT)?;
        let part = &self.data[self.at..end];
        self.at = end;
        Ok(part)
    }
    pub fn skip(&mut self, n: usize) -> Result<(), String> {
        self.take(n).map(|_| ())
    }
    pub fn seek(&mut self, at: usize) -> Result<(), String> {
        if at > self.data.len() {
            return Err(SHORT.into());
        }
        self.at = at;
        Ok(())
    }
    pub fn left(&self) -> usize {
        self.data.len() - self.at
    }
    /// Yes or no, written as four bytes.
    pub fn flag(&mut self) -> Result<bool, String> {
        match self.u32()? {
            0 => Ok(false),
            1 => Ok(true),
            n => Err(format!("yes or no was expected at {}, not {n}", self.at - 4)),
        }
    }
    /// How many things follow. More than could fit, at so many bytes each, is an error.
    pub fn count(&mut self, each: usize) -> Result<usize, String> {
        let n = self.i32()?;
        if n < 0 || n as usize > self.left() / each.max(1) {
            return Err(format!("a list at {} can't have {n} entries", self.at - 4));
        }
        Ok(n as usize)
    }
    /// A text with its length before it: plain, or wide when the length is negative.
    pub fn string(&mut self) -> Result<String, String> {
        let n = self.i32()?;
        if n.unsigned_abs() as usize > self.left() {
            return Err(format!("a text at {} can't be {n} long", self.at - 4));
        }
        if n >= 0 {
            return Ok(String::from_utf8_lossy(self.take(n as usize)?).trim_end_matches('\0').to_string());
        }
        let wide: Vec<u16> = self.take(n.unsigned_abs() as usize * 2)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Ok(String::from_utf16_lossy(&wide).trim_end_matches('\0').to_string())
    }
}
