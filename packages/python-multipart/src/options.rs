//! Pure-Rust implementation of `parse_options_header` for Latin-1 inputs.

/// The options of a header: each key with its value.
pub type Options = Vec<(Vec<u8>, Vec<u8>)>;

/// Parses a Latin-1 Content-Type or Content-Disposition header into `(ctype, params)`.
///
/// A repeated key is listed again; its last value counts.
pub fn parse_options_bytes(input: &[u8]) -> (Vec<u8>, Options) {
    if input.is_empty() {
        return (Vec::new(), Vec::new());
    }
    if memchr::memchr(b';', input).is_none() {
        let ctype = latin1_lowercase(trim_space_tab(input));
        return (ctype, Vec::new());
    }
    let segments = split_params(input);
    let mut iter = segments.into_iter();
    let ctype = iter.next().map(normalize_ctype).unwrap_or_default();
    let mut options = Options::new();
    for segment in iter {
        let (key, mut val) = parse_segment(segment);
        if memchr::memchr(b'*', &key).is_some() {
            continue;
        }
        if val.len() >= 2 && val.first() == Some(&b'"') && val.last() == Some(&b'"') {
            let inner = val.get(1..val.len() - 1).unwrap_or_default();
            val = unquote_value(inner);
        }
        if key == b"filename" {
            strip_ie6_path(&mut val);
        }
        options.push((key, val));
    }
    (ctype, options)
}

pub(crate) fn trim_space_tab(mut bytes: &[u8]) -> &[u8] {
    while let Some(&first) = bytes.first() {
        if first == b' ' || first == b'\t' {
            bytes = bytes.get(1..).unwrap_or_default();
        } else {
            break;
        }
    }
    while let Some(&last) = bytes.last() {
        if last == b' ' || last == b'\t' {
            bytes = bytes.get(..bytes.len() - 1).unwrap_or_default();
        } else {
            break;
        }
    }
    bytes
}

fn split_params(input: &[u8]) -> Vec<&[u8]> {
    let mut segments = Vec::new();
    let mut start = 0;
    let mut quoted = false;
    let mut escaped = false;
    for (end, &ch) in input.iter().enumerate() {
        if escaped {
            escaped = false;
        } else if quoted && ch == b'\\' {
            escaped = true;
        } else if ch == b'"' {
            quoted = !quoted;
        } else if ch == b';' && !quoted {
            segments.push(input.get(start..end).unwrap_or_default());
            start = end + 1;
        }
    }
    segments.push(input.get(start..).unwrap_or_default());
    segments
}

fn normalize_ctype(segment: &[u8]) -> Vec<u8> {
    if let Some(eq_pos) = memchr::memchr(b'=', segment) {
        let key = trim_space_tab(segment.get(..eq_pos).unwrap_or_default());
        let val = trim_space_tab(segment.get(eq_pos + 1..).unwrap_or_default());
        let mut out = Vec::with_capacity(key.len() + 1 + val.len());
        out.extend(key.iter().map(|&byte| lower(byte)));
        out.push(b'=');
        out.extend(val.iter().map(|&byte| lower(byte)));
        out
    } else {
        latin1_lowercase(trim_space_tab(segment))
    }
}

fn parse_segment(segment: &[u8]) -> (Vec<u8>, Vec<u8>) {
    if let Some(eq_pos) = memchr::memchr(b'=', segment) {
        let key = latin1_lowercase(trim_space_tab(segment.get(..eq_pos).unwrap_or_default()));
        let val = trim_space_tab(segment.get(eq_pos + 1..).unwrap_or_default()).to_vec();
        (key, val)
    } else {
        (trim_space_tab(segment).to_vec(), Vec::new())
    }
}

fn unquote_value(inner: &[u8]) -> Vec<u8> {
    if memchr::memchr(b'\\', inner).is_none() {
        return inner.to_vec();
    }
    let first = replace_pair(inner, b'\\', b'\\', b'\\');
    replace_pair(&first, b'\\', b'"', b'"')
}

fn replace_pair(src: &[u8], first: u8, second: u8, replacement: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(src.len());
    let mut i = 0;
    while let Some(&b) = src.get(i) {
        if b == first && src.get(i + 1) == Some(&second) {
            out.push(replacement);
            i += 2;
        } else {
            out.push(b);
            i += 1;
        }
    }
    out
}

fn strip_ie6_path(val: &mut Vec<u8>) {
    let is_ie6 = val.get(1..3) == Some(b":\\") || val.starts_with(b"\\\\");
    if is_ie6
        && let Some(pos) = memchr::memrchr(b'\\', val)
        && let Some(tail) = val.get(pos + 1..)
    {
        *val = tail.to_vec();
    }
}

/// Lowercases bytes the way `str.lower` lowercases their Latin-1 characters.
fn latin1_lowercase(bytes: &[u8]) -> Vec<u8> {
    bytes.iter().map(|&byte| lower(byte)).collect()
}

fn lower(byte: u8) -> u8 {
    match byte {
        b'A'..=b'Z' | 0xC0..=0xD6 | 0xD8..=0xDE => byte + 0x20,
        _ => byte,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lowercases_latin1() {
        for byte in 0..=u8::MAX {
            let expected: String = char::from(byte).to_lowercase().collect();
            assert_eq!(String::from(char::from(lower(byte))), expected);
        }
    }

    #[test]
    fn parses_options_cases() {
        assert_eq!(parse_options_bytes(b""), (vec![], vec![]));
        assert_eq!(
            parse_options_bytes(b" \tText/Plain \t"),
            (b"text/plain".to_vec(), vec![])
        );
        assert_eq!(
            parse_options_bytes(b"form-data; name=\"a\\\"b\"; name*=utf-8''x"),
            (
                b"form-data".to_vec(),
                vec![(b"name".to_vec(), b"a\"b".to_vec())]
            )
        );
        assert_eq!(
            parse_options_bytes(b"form-data; filename=\"C:\\dir\\file.txt\""),
            (
                b"form-data".to_vec(),
                vec![(b"filename".to_vec(), b"file.txt".to_vec())]
            )
        );
        assert_eq!(
            parse_options_bytes(b"form-data; filename=\"\\\\\\\\srv\\\\share\\\\f.txt\""),
            (
                b"form-data".to_vec(),
                vec![(b"filename".to_vec(), b"f.txt".to_vec())]
            )
        );
        assert_eq!(
            parse_options_bytes(b"a = B; FOO; x=1; y=2; x=3"),
            (
                b"a=b".to_vec(),
                vec![
                    (b"FOO".to_vec(), b"".to_vec()),
                    (b"x".to_vec(), b"1".to_vec()),
                    (b"y".to_vec(), b"2".to_vec()),
                    (b"x".to_vec(), b"3".to_vec()),
                ]
            )
        );
    }
}
