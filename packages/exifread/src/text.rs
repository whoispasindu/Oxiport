use std::fmt::Write;

/// Convert a sequence of integer byte/code values to a printable string.
pub fn make_string(seq: &[i64]) -> String {
    let mut out = String::new();
    for &ch in seq {
        if (32..256).contains(&ch)
            && let Ok(byte) = u8::try_from(ch)
        {
            out.push(char::from(byte));
        }
    }

    if out.is_empty() {
        for &val in seq {
            let _ = write!(out, "{val}");
        }
        if !out.is_empty() && out.bytes().all(|b| b == b'0') {
            return String::new();
        }
    }

    out.trim_matches([' ', '\0']).to_owned()
}

/// Convert a UserComment integer sequence to a printable string.
pub fn make_string_uc(seq: &[i64]) -> String {
    let prefix = seq.get(..8).unwrap_or(seq);
    let code = make_string(prefix);
    let body = if code.is_empty()
        || code.eq_ignore_ascii_case("ASCII")
        || code.eq_ignore_ascii_case("UNICODE")
        || code.eq_ignore_ascii_case("JIS")
    {
        seq.get(8..).unwrap_or(&[])
    } else {
        seq
    };
    make_string(body)
}

/// Return whether `c` is whitespace according to Python's `str.isspace()`.
pub const fn is_py_whitespace(c: char) -> bool {
    matches!(
        c,
        '\x09'..='\x0D'
            | '\x1C'..='\x20'
            | '\u{0085}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
    )
}

/// Strip leading and trailing Python `str` whitespace.
pub fn py_str_strip(s: &str) -> &str {
    s.trim_matches(is_py_whitespace)
}

/// Strip leading and trailing Python `bytes.strip()` ASCII whitespace.
pub fn py_bytes_strip_ascii_ws(b: &[u8]) -> &[u8] {
    strip_bytes(b, |byte| matches!(byte, 0x09..=0x0D | 0x20))
}

/// Strip leading and trailing space and NUL bytes (`bytes.strip(b" \x00")`).
pub fn py_bytes_strip_space_nul(b: &[u8]) -> &[u8] {
    strip_bytes(b, |byte| byte == b' ' || byte == 0)
}

fn strip_bytes<F: Fn(u8) -> bool>(b: &[u8], pred: F) -> &[u8] {
    let start = b.iter().position(|&byte| !pred(byte));
    let Some(start) = start else {
        return &[];
    };
    let end = b.iter().rposition(|&byte| !pred(byte));
    let Some(end) = end else {
        return &[];
    };
    b.get(start..=end).unwrap_or(&[])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_make_string_basic() {
        assert_eq!(make_string(&[65, 66, 67, 0, 32]), "ABC");
        assert_eq!(make_string(&[32, 32]), "");
        assert_eq!(make_string(&[0, 0, 0]), "");
        assert_eq!(make_string(&[0, 1, 0]), "010");
        assert_eq!(make_string(&[]), "");
        assert_eq!(make_string(&[0xE9, 0x20]), "\u{00E9}");
        assert_eq!(make_string(&[-5, 300, 0]), "-53000");
    }

    #[test]
    fn test_make_string_uc() {
        let ascii = [65, 83, 67, 73, 73, 0, 0, 0, 72, 105];
        assert_eq!(make_string_uc(&ascii), "Hi");
        let lower_jis = [106, 105, 115, 32, 0, 0, 0, 0, 65, 66];
        assert_eq!(make_string_uc(&lower_jis), "AB");
        let zeros = [0, 0, 0, 0, 0, 0, 0, 0, 79, 75];
        assert_eq!(make_string_uc(&zeros), "OK");
        let short_zeros = [0, 0, 0, 0];
        assert_eq!(make_string_uc(&short_zeros), "");
        let plain = [72, 101, 108, 108, 111, 33, 33, 33, 33];
        assert_eq!(make_string_uc(&plain), "Hello!!!!");
    }

    #[test]
    fn test_py_whitespace_stripping() {
        assert_eq!(
            py_str_strip(" \t\n\x0b\x0c\r\x1c\x1d\x1e\x1fhi\u{3000}\u{0085}"),
            "hi"
        );
        assert_eq!(py_str_strip("\x1c\x1f"), "");
        assert_eq!(py_bytes_strip_ascii_ws(b" \t\n\x0b\x0c\rhi\r "), b"hi");
        assert_eq!(py_bytes_strip_ascii_ws(b"\x1chi\x1f"), b"\x1chi\x1f");
        assert_eq!(py_bytes_strip_space_nul(b" \0hi\0 "), b"hi");
        assert_eq!(py_bytes_strip_space_nul(b" \0 "), b"");
    }
}
