//! XML predefined and numeric character entity decoding.

use super::xml::ScanErr;

/// Maximum byte length inspected for a single XML entity reference.
const MAX_ENTITY_LEN: usize = 32;

/// Decodes one XML entity reference starting at `bytes[pos] == b'&'`.
pub fn decode_entity(bytes: &[u8], pos: usize) -> Result<(char, usize), ScanErr> {
    let mut p = pos + 1;
    let limit = p.saturating_add(MAX_ENTITY_LEN);
    while p < limit {
        match bytes.get(p) {
            None => return Err(ScanErr::NeedMore),
            Some(b';') => {
                let inner = bytes.get(pos + 1..p).ok_or(ScanErr::Decline)?;
                let ch = parse_entity_body(inner).ok_or(ScanErr::Decline)?;
                return Ok((ch, p + 1));
            }
            Some(_) => p += 1,
        }
    }
    Err(ScanErr::Decline)
}

/// Unescapes an `xmlns` attribute value into a `String`, rejecting control characters.
pub fn unescape_ns_value(aval: &[u8]) -> Option<String> {
    if !aval.contains(&b'&') && !aval.iter().any(|&b| b < 0x20) {
        return std::str::from_utf8(aval).ok().map(str::to_owned);
    }
    let mut out = String::with_capacity(aval.len());
    let mut p = 0;
    while let Some(&b) = aval.get(p) {
        if b < 0x20 {
            return None;
        }
        if b == b'&' {
            let (ch, next) = decode_entity(aval, p).ok()?;
            out.push(ch);
            p = next;
        } else {
            let start = p;
            while let Some(&c) = aval.get(p) {
                if c == b'&' || c < 0x20 {
                    break;
                }
                p += 1;
            }
            out.push_str(std::str::from_utf8(aval.get(start..p)?).ok()?);
        }
    }
    Some(out)
}

fn parse_entity_body(inner: &[u8]) -> Option<char> {
    match inner {
        b"lt" => Some('<'),
        b"gt" => Some('>'),
        b"amp" => Some('&'),
        b"quot" => Some('"'),
        b"apos" => Some('\''),
        _ => parse_char_ref(inner),
    }
}

fn parse_char_ref(inner: &[u8]) -> Option<char> {
    let rest = inner.strip_prefix(b"#")?;
    let code = if let Some(hex) = rest.strip_prefix(b"x") {
        parse_radix(hex, 16)?
    } else {
        parse_radix(rest, 10)?
    };
    if !is_allowed_char_ref(code) {
        return None;
    }
    char::from_u32(code)
}

fn parse_radix(digits: &[u8], radix: u32) -> Option<u32> {
    if digits.is_empty() {
        return None;
    }
    let mut val: u32 = 0;
    for &b in digits {
        let d = match b {
            b'0'..=b'9' => u32::from(b - b'0'),
            b'a'..=b'f' if radix == 16 => u32::from(b - b'a' + 10),
            b'A'..=b'F' if radix == 16 => u32::from(b - b'A' + 10),
            _ => return None,
        };
        val = val.checked_mul(radix)?.checked_add(d)?;
        if val > 0x10_FFFF {
            return None;
        }
    }
    Some(val)
}

fn is_allowed_char_ref(code: u32) -> bool {
    code == 0x09
        || code == 0x0A
        || (0x20..=0xD7FF).contains(&code)
        || (0xE000..=0xFFFD).contains(&code)
        || (0x10000..=0x10_FFFF).contains(&code)
}
