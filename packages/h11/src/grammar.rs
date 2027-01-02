//! Byte classes and HTTP line syntax.

use std::sync::LazyLock;

const TOKEN: u8 = 1;
const VISIBLE: u8 = 2;
const CONTENT: u8 = 4;
const TEXT: u8 = 8;

static CLASSES: LazyLock<[u8; 256]> = LazyLock::new(|| {
    std::array::from_fn(|index| {
        let Ok(b) = u8::try_from(index) else {
            return 0;
        };
        let mut flags = 0;
        if b.is_ascii_alphanumeric() || b"-!#$%&'*+.^_`|~".contains(&b) {
            flags |= TOKEN;
        }
        if b.is_ascii_graphic() {
            flags |= VISIBLE;
        }
        if !matches!(b, 0 | 9..=13 | 32) {
            flags |= CONTENT | TEXT;
        } else if matches!(b, 9 | 32) {
            flags |= TEXT;
        }
        flags
    })
});

fn has(byte: u8, class: u8) -> bool {
    CLASSES
        .get(usize::from(byte))
        .is_some_and(|bits| bits & class != 0)
}

pub fn token(input: &[u8]) -> bool {
    !input.is_empty() && input.iter().all(|&b| has(b, TOKEN))
}

pub fn target(input: &[u8]) -> bool {
    !input.is_empty() && input.iter().all(|&b| has(b, VISIBLE))
}

pub fn edges(input: &[u8]) -> bool {
    match input {
        [] => true,
        [b] => has(*b, CONTENT),
        [a, .., b] => has(*a, CONTENT) && has(*b, CONTENT),
    }
}

pub fn text(input: &[u8]) -> bool {
    input.iter().all(|&b| has(b, TEXT))
}

fn value(input: &[u8]) -> bool {
    edges(input) && text(input)
}

pub fn strip(input: &[u8]) -> &[u8] {
    trim(input, |b| matches!(b, 9..=13 | 32))
}

fn trim(mut input: &[u8], space: impl Fn(u8) -> bool) -> &[u8] {
    while let Some((&b, rest)) = input.split_first() {
        if !space(b) {
            break;
        }
        input = rest;
    }
    while let Some((&b, rest)) = input.split_last() {
        if !space(b) {
            break;
        }
        input = rest;
    }
    input
}

pub fn header(line: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut parts = line.splitn(2, |&b| b == b':');
    let name = parts.next()?;
    let data = trim(parts.next()?, |b| matches!(b, 9 | 32));
    (token(name) && value(data)).then_some((name, data))
}

fn version(input: &[u8]) -> Option<&[u8]> {
    let v = input.strip_prefix(b"HTTP/")?;
    matches!(v, [b'0'..=b'9', b'.', b'0'..=b'9']).then_some(v)
}

pub fn request(line: &[u8]) -> Option<(&[u8], &[u8], &[u8])> {
    let mut fields = line.splitn(3, |&b| b == b' ');
    let method = fields.next()?;
    let path = fields.next()?;
    let http = version(fields.next()?)?;
    (token(method) && target(path)).then_some((method, path, http))
}

pub fn response(line: &[u8]) -> Option<(u16, &[u8], &[u8])> {
    let mut fields = line.splitn(3, |&b| b == b' ');
    let http = version(fields.next()?)?;
    let code = fields.next()?;
    if code.len() != 3 || !code.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let status = std::str::from_utf8(code).ok()?.parse::<u16>().ok()?;
    let reason = fields.next().unwrap_or_default();
    (status >= 100 && reason.iter().all(|&b| has(b, TEXT))).then_some((status, reason, http))
}

/// Return the first line break of the separator and the number of bytes consumed.
pub fn block(input: &[u8], start: usize) -> Option<(usize, usize)> {
    if input.starts_with(b"\n") || input.starts_with(b"\r\n") {
        return None;
    }
    for (i, &b) in input.iter().enumerate().skip(start) {
        if b == b'\n' {
            let tail = input.get(i.checked_add(1)?..)?;
            if tail.starts_with(b"\n") {
                return Some((i, i.checked_add(2)?));
            }
            if tail.starts_with(b"\r\n") {
                return Some((i, i.checked_add(3)?));
            }
        }
    }
    None
}

pub fn chunk(line: &[u8]) -> Option<usize> {
    let line = line.strip_suffix(b"\r\n")?;
    let count = line.iter().take_while(|b| b.is_ascii_hexdigit()).count();
    let (digits, rest) = line.split_at_checked(count)?;
    if !(1..=15).contains(&count) || rest.contains(&b'\n') {
        return None;
    }
    if !rest.starts_with(b";") && !rest.iter().all(|&b| matches!(b, 9 | 32)) {
        return None;
    }
    usize::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_classes() {
        assert!(token(b"!-.'^_|`~9"));
        assert!(!token(b"a:b"));
        assert!(value(b"\xff\t \x7f"));
        assert!(!value(b"a\x0bb"));
        assert!(!value(b" x"));
        assert_eq!(strip(b"\x0b a\x0c"), b"a");
        assert_eq!(
            header(b"X:\t x \t"),
            Some((b"X".as_slice(), b"x".as_slice()))
        );
        assert_eq!(header(b" X: y"), None);
    }

    #[test]
    fn lines() {
        assert!(request(b"GET / HTTP/1.0").is_some());
        assert!(request(b"GET \x80 HTTP/1.1").is_none());
        assert!(response(b"HTTP/1.1 099").is_none());
        assert!(response(b"HTTP/1.1 101 \xff").is_some());
        assert_eq!(block(b"x\r\n\r\ny\n\n", 0), Some((2, 5)));
        assert_eq!(block(b"x\r\n\r\ny\n\n", 3), Some((6, 8)));
        assert_eq!(chunk(b"ab;key=value\r\n"), Some(171));
        assert_eq!(chunk(b"ab ;x\r\n"), None);
        assert_eq!(chunk(b"0000000000000000\r\n"), None);
    }
}
