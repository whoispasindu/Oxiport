//! Parsing of cell coordinates, row numbers, style ids, and numeric cell values.

/// Numeric value parsed according to `_cast_number`.
#[derive(Clone, Copy, Debug)]
pub enum Num {
    Int(i64),
    Float(f64),
}

impl Num {
    /// Returns the value as `f64`.
    pub fn as_f64(self) -> f64 {
        match self {
            Self::Int(v) => v as f64,
            Self::Float(v) => v,
        }
    }
}

/// Parses a row number of 1 to 7 digits with no leading zero.
pub fn parse_row_num(bytes: &[u8]) -> Option<u32> {
    if !(1..=7).contains(&bytes.len()) {
        return None;
    }
    let first = *bytes.first()?;
    if !(b'1'..=b'9').contains(&first) {
        return None;
    }
    let mut val = u32::from(first - b'0');
    for &b in bytes.get(1..)? {
        if !b.is_ascii_digit() {
            return None;
        }
        val = val.checked_mul(10)?.checked_add(u32::from(b - b'0'))?;
    }
    Some(val)
}

/// Parses an unsigned integer of 1 to 9 ASCII digits.
pub fn parse_u32_9(bytes: &[u8]) -> Option<u32> {
    if !(1..=9).contains(&bytes.len()) {
        return None;
    }
    let mut val: u32 = 0;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        val = val.checked_mul(10)?.checked_add(u32::from(b - b'0'))?;
    }
    Some(val)
}

/// Returns whether `bytes` is one or more ASCII digits.
pub fn is_ascii_digits(bytes: &[u8]) -> bool {
    !bytes.is_empty() && bytes.iter().all(u8::is_ascii_digit)
}

/// Parses an uppercase A1 coordinate (`[A-Z]{1,3}[1-9][0-9]{0,6}`) into `(row, col)`.
pub fn parse_coord(bytes: &[u8]) -> Option<(u32, u32)> {
    let mut col: u32 = 0;
    let mut letters = 0usize;
    for &b in bytes {
        if b.is_ascii_uppercase() {
            letters += 1;
            if letters > 3 {
                return None;
            }
            col = col.checked_mul(26)?.checked_add(u32::from(b - b'A' + 1))?;
        } else {
            break;
        }
    }
    if letters == 0 {
        return None;
    }
    let row = parse_row_num(bytes.get(letters..)?)?;
    Some((row, col))
}

/// Parses an ordinary numeric cell value as integer or float.
pub fn parse_number(bytes: &[u8]) -> Option<Num> {
    if bytes.is_empty() {
        return None;
    }
    let is_float = bytes.iter().any(|&b| matches!(b, b'.' | b'e' | b'E'));
    if !is_float {
        return parse_int_18(bytes).map(Num::Int);
    }
    if !is_ordinary_float(bytes) {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    text.parse::<f64>().ok().map(Num::Float)
}

fn parse_int_18(bytes: &[u8]) -> Option<i64> {
    let digits = bytes.strip_prefix(b"-").unwrap_or(bytes);
    if !(1..=18).contains(&digits.len()) || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(bytes).ok()?.parse::<i64>().ok()
}

fn is_ordinary_float(bytes: &[u8]) -> bool {
    let mut pos = usize::from(bytes.first() == Some(&b'-'));
    let start_int = pos;
    while matches!(bytes.get(pos), Some(b) if b.is_ascii_digit()) {
        pos += 1;
    }
    if pos == start_int {
        return false;
    }
    if bytes.get(pos) == Some(&b'.') {
        pos += 1;
        while matches!(bytes.get(pos), Some(b) if b.is_ascii_digit()) {
            pos += 1;
        }
    }
    if matches!(bytes.get(pos), Some(b'e' | b'E')) {
        pos += 1;
        if matches!(bytes.get(pos), Some(b'+' | b'-')) {
            pos += 1;
        }
        let start_exp = pos;
        while matches!(bytes.get(pos), Some(b) if b.is_ascii_digit()) {
            pos += 1;
        }
        let exp_len = pos - start_exp;
        if !(1..=3).contains(&exp_len) {
            return false;
        }
    }
    pos == bytes.len()
}

/// Formats `val` as decimal ASCII into `buf` without heap allocation.
pub fn format_i64(val: i64, buf: &mut [u8; 24]) -> &str {
    let neg = val < 0;
    let mut n = val.unsigned_abs();
    let mut idx = buf.len();
    loop {
        idx -= 1;
        if let Some(slot) = buf.get_mut(idx) {
            *slot = b'0' + (n % 10) as u8;
        }
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if neg {
        idx -= 1;
        if let Some(slot) = buf.get_mut(idx) {
            *slot = b'-';
        }
    }
    buf.get(idx..)
        .and_then(|s| std::str::from_utf8(s).ok())
        .unwrap_or("")
}
