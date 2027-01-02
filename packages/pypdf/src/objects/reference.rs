//! IndirectPattern is applied to a 20-byte peek including the byte after R.

fn spaces(data: &[u8], start: usize) -> Option<usize> {
    let mut pos = start;
    while data
        .get(pos)
        .is_some_and(|c| c.is_ascii_whitespace() || *c == 11)
    {
        pos += 1;
    }
    (pos != start).then_some(pos)
}

fn digits(data: &[u8], start: usize) -> Option<usize> {
    let mut pos = start;
    while data.get(pos).is_some_and(u8::is_ascii_digit) {
        pos += 1
    }
    (pos != start).then_some(pos)
}

pub fn parse(data: &[u8]) -> Option<(i64, i64, usize)> {
    let data = data.get(..20).unwrap_or(data);
    let sign = usize::from(matches!(data.first(), Some(b'+' | b'-')));
    let end = digits(data, sign)?;
    let start = spaces(data, end)?;
    let gen_end = digits(data, start)?;
    let r = spaces(data, gen_end)?;
    if data.get(r) != Some(&b'R') || data.get(r + 1)?.is_ascii_alphabetic() {
        return None;
    }
    let number = |s: &[u8]| std::str::from_utf8(s).ok()?.parse().ok();
    Some((
        number(data.get(..end)?)?,
        number(data.get(start..gen_end)?)?,
        r + 1,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_requires_lookahead() {
        assert_eq!(parse(b"-12  3\rR/"), Some((-12, 3, 8)));
        assert_eq!(parse(b"+1\x0b0 R]"), Some((1, 0, 6)));
        for d in [
            b"1 0 R".as_slice(),
            b"1 0 RG",
            b"1234567890123456 0 R ",
            b"1\x000 R ",
        ] {
            assert_eq!(parse(d), None)
        }
    }
}
