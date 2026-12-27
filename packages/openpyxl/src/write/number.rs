//! Formatting numbers as Python `"%.16g"` and decimal integers.

use std::fmt;

/// Largest magnitude integer that `f64` represents without rounding (`2^53`).
const MAX_EXACT_INT: u64 = 1u64 << 53;

/// Number of significant digits formatted by `"%.16g"`.
const SIG_DIGITS: usize = 16;

struct StackBuf {
    data: [u8; 32],
    len: usize,
}

impl fmt::Write for StackBuf {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let Some(end) = self.len.checked_add(bytes.len()) else {
            return Err(fmt::Error);
        };
        let Some(dst) = self.data.get_mut(self.len..end) else {
            return Err(fmt::Error);
        };
        dst.copy_from_slice(bytes);
        self.len = end;
        Ok(())
    }
}

/// Writes an unsigned integer in base 10 into `out`.
pub fn write_decimal_u64(out: &mut Vec<u8>, mut value: u64) {
    let mut buf = [0u8; 20];
    let mut idx = buf.len();
    loop {
        idx = idx.saturating_sub(1);
        if let Some(slot) = buf.get_mut(idx) {
            *slot = b'0' + (value % 10) as u8;
        }
        value /= 10;
        if value == 0 {
            break;
        }
    }
    if let Some(slice) = buf.get(idx..) {
        out.extend_from_slice(slice);
    }
}

/// Writes a signed integer in base 10 into `out`.
pub fn write_decimal_i64(out: &mut Vec<u8>, value: i64) {
    if value < 0 {
        out.push(b'-');
    }
    write_decimal_u64(out, value.unsigned_abs());
}

/// Writes an integer formatted like Python `"%.16g" % value`.
pub fn write_int(out: &mut Vec<u8>, value: i64) {
    if value.unsigned_abs() <= MAX_EXACT_INT {
        write_decimal_i64(out, value);
    } else {
        write_float(out, value as f64);
    }
}

/// Writes a finite float formatted like Python `"%.16g" % value`.
pub fn write_float(out: &mut Vec<u8>, value: f64) {
    if !value.is_finite() {
        return;
    }
    let mut raw = StackBuf {
        data: [0u8; 32],
        len: 0,
    };
    if fmt::write(&mut raw, format_args!("{value:.15e}")).is_err() {
        return;
    }
    let Some(mut slice) = raw.data.get(..raw.len) else {
        return;
    };
    if let Some(rest) = slice.strip_prefix(b"-") {
        out.push(b'-');
        slice = rest;
    }
    let (Some(&first), Some(frac), Some(exp_bytes)) =
        (slice.first(), slice.get(2..17), slice.get(18..))
    else {
        return;
    };
    let mut digits = [0u8; SIG_DIGITS];
    if let Some(slot) = digits.first_mut() {
        *slot = first;
    }
    if let Some(dst) = digits.get_mut(1..) {
        dst.copy_from_slice(frac);
    }
    let Ok(exp_str) = std::str::from_utf8(exp_bytes) else {
        return;
    };
    let Ok(exp) = exp_str.parse::<i32>() else {
        return;
    };
    emit_general(out, &digits, exp);
}

fn emit_general(out: &mut Vec<u8>, digits: &[u8; SIG_DIGITS], exp: i32) {
    let mut sig_len = SIG_DIGITS;
    while sig_len > 1 {
        if digits.get(sig_len - 1) == Some(&b'0') {
            sig_len -= 1;
        } else {
            break;
        }
    }
    if (-4..0).contains(&exp) {
        out.extend_from_slice(b"0.");
        let zeros = (-exp - 1) as usize;
        for _ in 0..zeros {
            out.push(b'0');
        }
        if let Some(sig) = digits.get(..sig_len) {
            out.extend_from_slice(sig);
        }
    } else if (0..16).contains(&exp) {
        let int_len = (exp + 1) as usize;
        if sig_len <= int_len {
            if let Some(sig) = digits.get(..sig_len) {
                out.extend_from_slice(sig);
            }
            for _ in 0..(int_len - sig_len) {
                out.push(b'0');
            }
        } else {
            if let Some(head) = digits.get(..int_len) {
                out.extend_from_slice(head);
            }
            out.push(b'.');
            if let Some(tail) = digits.get(int_len..sig_len) {
                out.extend_from_slice(tail);
            }
        }
    } else {
        emit_scientific(out, digits, sig_len, exp);
    }
}

fn emit_scientific(out: &mut Vec<u8>, digits: &[u8; SIG_DIGITS], sig_len: usize, exp: i32) {
    if let Some(&first) = digits.first() {
        out.push(first);
    }
    if sig_len > 1 {
        out.push(b'.');
        if let Some(tail) = digits.get(1..sig_len) {
            out.extend_from_slice(tail);
        }
    }
    out.push(b'e');
    out.push(if exp >= 0 { b'+' } else { b'-' });
    let abs_exp = exp.unsigned_abs();
    if abs_exp < 10 {
        out.push(b'0');
    }
    write_decimal_u64(out, u64::from(abs_exp));
}

#[cfg(test)]
mod tests {
    use super::{write_float, write_int};

    fn fmt_f(v: f64) -> String {
        let mut out = Vec::new();
        write_float(&mut out, v);
        String::from_utf8(out).unwrap_or_default()
    }

    fn fmt_i(v: i64) -> String {
        let mut out = Vec::new();
        write_int(&mut out, v);
        String::from_utf8(out).unwrap_or_default()
    }

    #[test]
    fn formats_floats_like_python_16g() {
        assert_eq!(fmt_f(0.0), "0");
        assert_eq!(fmt_f(-0.0), "-0");
        assert_eq!(fmt_f(5.0), "5");
        assert_eq!(fmt_f(1.0 / 3.0), "0.3333333333333333");
        assert_eq!(fmt_f(0.0001), "0.0001");
        assert_eq!(fmt_f(1e-5), "1e-05");
        assert_eq!(fmt_f(1.5e-10), "1.5e-10");
        assert_eq!(fmt_f(1e15), "1000000000000000");
        assert_eq!(fmt_f(1e16), "1e+16");
        assert_eq!(fmt_f(1e300), "1e+300");
        assert_eq!(fmt_f(-123.456), "-123.456");
        assert_eq!(fmt_f(f64::NAN), "");
        assert_eq!(fmt_f(f64::INFINITY), "");
        assert_eq!(fmt_f(f64::NEG_INFINITY), "");
    }

    #[test]
    fn formats_ints_like_python_16g() {
        assert_eq!(fmt_i(0), "0");
        assert_eq!(fmt_i(5), "5");
        assert_eq!(fmt_i(-42), "-42");
        assert_eq!(fmt_i(9_007_199_254_740_992), "9007199254740992");
        assert_eq!(fmt_i(9_007_199_254_740_993), "9007199254740992");
        assert_eq!(fmt_i(9_007_199_254_740_995), "9007199254740996");
        assert_eq!(fmt_i(9_999_999_999_999_999), "1e+16");
        assert_eq!(fmt_i(123_456_789_012_345_678), "1.234567890123457e+17");
        assert_eq!(fmt_i(i64::MIN), "-9.223372036854776e+18");
    }
}
