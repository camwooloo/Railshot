//! Numbers in text, as the streams of C++ read and write them, so that the files of the original and ours are the same.

/// Reads one thing after another. After one that isn't there, nothing else is read.
pub struct Reader<'a>(Option<&'a str>);

impl<'a> Reader<'a> {
    pub fn new(text: &'a str) -> Self {
        Self(Some(text))
    }

    fn rest(&mut self) -> Option<&'a str> {
        let t = self
            .0?
            .trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '\x0b');
        self.0 = Some(t);
        if t.is_empty() {
            self.0 = None;
        }
        self.0
    }

    /// Up to the next space.
    pub fn word(&mut self) -> Option<&'a str> {
        let t = self.rest()?;
        let n = t
            .find(|c: char| c.is_ascii_whitespace() || c == '\x0b')
            .unwrap_or(t.len());
        self.0 = Some(&t[n..]);
        Some(&t[..n])
    }

    /// What looks like a number, without what stands behind it.
    fn number(&mut self, whole: bool) -> Option<&'a str> {
        let t = self.rest()?;
        let (mut n, mut dot, mut power, mut digits) = (0, whole, whole, false);
        let mut sign = true;
        for b in t.bytes() {
            match b {
                b'+' | b'-' if sign => sign = false,
                b'0'..=b'9' => (digits, sign) = (true, false),
                b'.' if !dot => (dot, sign) = (true, false),
                b'e' | b'E' if !power && digits => (dot, power, sign) = (true, true, true),
                _ => break,
            }
            n += 1;
        }
        self.0 = Some(&t[n..]);
        Some(&t[..n])
    }

    pub fn f64(&mut self) -> Option<f64> {
        let v = self.number(false).and_then(|t| t.parse().ok());
        self.keep(v.filter(|v: &f64| v.is_finite()))
    }

    pub fn f32(&mut self) -> Option<f32> {
        let v = self.number(false).and_then(|t| t.parse().ok());
        self.keep(v.filter(|v: &f32| v.is_finite()))
    }

    pub fn i32(&mut self) -> Option<i32> {
        let v = self.number(true).and_then(|t| t.parse().ok());
        self.keep(v)
    }

    fn keep<T>(&mut self, v: Option<T>) -> Option<T> {
        if v.is_none() {
            self.0 = None;
        }
        v
    }
}

/// Six digits at most, as `%g`.
pub fn short(v: f32) -> String {
    digits(v, 6)
}

/// `most` of them, as `%.3g`.
pub fn digits(v: f32, most: usize) -> String {
    let v = f64::from(v);
    if v == 0.0 || !v.is_finite() {
        return format!("{v}");
    }
    let long = format!("{v:.*e}", most - 1);
    let (digits, power) = long.split_once('e').unwrap_or((&long, "0"));
    let power: i32 = power.parse().unwrap_or(0);
    let trim = |t: &str| {
        if t.contains('.') {
            t.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            t.to_string()
        }
    };
    if (-4..most as i32).contains(&power) {
        trim(&format!("{v:.*}", (most as i32 - 1 - power) as usize))
    } else {
        let sign = if power < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", trim(digits), power.abs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_short() {
        for (v, t) in [
            (0.4, "0.4"),
            (240.0, "240"),
            (1_234_567.0, "1.23457e+06"),
            (0.000_012, "1.2e-05"),
            (0.0001, "0.0001"),
            (-0.085, "-0.085"),
            (999_999.9, "1e+06"),
            (0.0, "0"),
        ] {
            assert_eq!(short(v), t);
        }
        assert_eq!(digits(6.75, 3), "6.75");
        assert_eq!(digits(1234.0, 3), "1.23e+03");
    }

    #[test]
    fn numbers_end_where_they_stop() {
        let mut r = Reader::new("  12abc 3.5.2 -1e2 x 4");
        assert_eq!(r.f32(), Some(12.0));
        assert_eq!(r.word(), Some("abc"));
        assert_eq!(r.f64(), Some(3.5));
        assert_eq!(r.f64(), Some(0.2));
        assert_eq!(r.f32(), Some(-100.0));
        assert_eq!(r.i32(), None);
        assert_eq!(r.word(), None);
    }
}
