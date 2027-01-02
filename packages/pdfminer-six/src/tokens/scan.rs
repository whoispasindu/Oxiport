//! Read only complete tokens within one parser buffer.
use std::borrow::Cow;

pub enum Kind<'a> {
    Integer(i64),
    Float(f64),
    Boolean(bool),
    Literal,
    Keyword,
    String(Option<&'a [u8]>),
    Hex(Vec<u8>),
    Open(&'static str),
    Close(&'static str),
    Skip,
}

pub struct Word<'a> {
    pub kind: Kind<'a>,
    pub raw: Cow<'a, [u8]>,
    pub len: usize,
    pub single: bool,
}

fn white(b: u8) -> bool {
    b.is_ascii_whitespace() || b == 11
}

fn delimiter(b: &u8) -> bool {
    white(*b) || b"#/%[]()<>{}".contains(b)
}

fn escape(input: &[u8]) -> Option<(u8, &[u8])> {
    let n = input
        .iter()
        .take(3)
        .take_while(|&&c| matches!(c, b'0'..=b'7'))
        .count();
    let digits = input.get(..n)?;
    let value = u8::from_str_radix(std::str::from_utf8(digits).ok()?, 8).ok()?;
    Some((value, digits))
}

fn escaped(input: &[u8]) -> Option<(Option<u8>, &[u8], usize)> {
    let &first = input.first()?;
    let value = match first {
        b'0'..=b'7' => {
            let (value, digits) = escape(input)?;
            return Some((Some(value), digits, digits.len()));
        }
        b'b' => 8,
        b't' => 9,
        b'n' => 10,
        b'f' => 12,
        b'r' => 13,
        b'(' | b')' | b'\\' => first,
        b'\r' if input.get(1) == Some(&b'\n') => return Some((None, &[], 2)),
        _ => return Some((None, &[], 1)),
    };
    Some((Some(value), &[], 1))
}

fn string(input: &[u8]) -> Option<Word<'_>> {
    let mut depth = 1usize;
    let mut oct = None;
    let mut data = Vec::new();
    let mut start = 1usize;
    let mut i = start;
    while let Some(&c) = input.get(i) {
        match c {
            b'(' => depth = depth.checked_add(1)?,
            b')' => depth = depth.checked_sub(1)?,
            b'\\' => {
                data.extend_from_slice(input.get(start..i)?);
                i = i.checked_add(1)?;
                let tail = input.get(i..)?;
                let (value, digits, width) = escaped(tail)?;
                data.extend(value);
                oct = Some(digits);
                start = i.checked_add(width)?;
                i = start;
                continue;
            }
            _ => {}
        }
        if depth == 0 {
            let tail = input.get(start..i)?;
            let raw = if oct.is_some() {
                data.extend_from_slice(tail);
                Cow::Owned(data)
            } else {
                Cow::Borrowed(tail)
            };
            return Some(Word {
                kind: Kind::String(oct),
                raw,
                len: i.checked_add(1)?,
                single: false,
            });
        }
        i = i.checked_add(1)?;
    }
    None
}

fn hex(input: &[u8]) -> Option<Word<'_>> {
    let mut data = Vec::new();
    let mut high = None;
    for (i, &c) in input.iter().enumerate().skip(1) {
        if white(c) {
            continue;
        }
        if c == b'>' {
            data.extend(high);
            return Some(Word {
                kind: Kind::Hex(data),
                raw: Cow::Borrowed(input.get(1..i)?),
                len: i,
                single: false,
            });
        }
        let digit = u8::try_from(char::from(c).to_digit(16)?).ok()?;
        if let Some(h) = high.take() {
            data.push((h << 4) | digit);
        } else {
            high = Some(digit);
        }
    }
    None
}

fn number(s: &[u8]) -> Option<(Kind<'_>, usize)> {
    let mut dot = false;
    let n = s.iter().enumerate().position(|(i, &c)| match c {
        b'0'..=b'9' => false,
        b'-' | b'+' if i == 0 => false,
        b'.' if !dot => {
            dot = true;
            false
        }
        _ => true,
    })?;
    let text = std::str::from_utf8(s.get(..n)?).ok()?;
    if dot {
        let value = text.parse::<f64>().ok()?;
        value.is_finite().then_some((Kind::Float(value), n))
    } else if n > 64 {
        None
    } else {
        Some((Kind::Integer(text.parse().ok()?), n))
    }
}

pub fn next(input: &[u8]) -> Option<(usize, Word<'_>)> {
    let skip = input.iter().position(|&b| !white(b))?;
    let s = input.get(skip..)?;
    let (&first, rest) = s.split_first()?;
    let mut start = 0;
    let mut single = false;
    let (kind, len) = match first {
        b'(' => return Some((skip, string(s)?)),
        b'<' if rest.first()? == &b'<' => (Kind::Open("d"), 2),
        b'<' => return Some((skip, hex(s)?)),
        b'>' if rest.first()? == &b'>' => (Kind::Close("d"), 2),
        b'>' => (Kind::Skip, 1),
        b'/' => {
            let n = rest.iter().position(delimiter)?;
            if rest.get(n)? == &b'#' {
                return None;
            }
            start = 1;
            (Kind::Literal, n.checked_add(1)?)
        }
        b'0'..=b'9' | b'+' | b'-' | b'.' => number(s)?,
        c if c.is_ascii_alphabetic() => {
            let n = s.iter().position(delimiter)?;
            (keyword(s.get(..n)?), n)
        }
        _ => {
            single = true;
            (punctuation(first)?, 1)
        }
    };
    let raw = if first == b'<' || first == b'>' {
        &[]
    } else {
        s.get(start..len)?
    };
    Some((
        skip,
        Word {
            kind,
            raw: Cow::Borrowed(raw),
            len,
            single,
        },
    ))
}

fn punctuation(c: u8) -> Option<Kind<'static>> {
    Some(match c {
        b'[' => Kind::Open("a"),
        b']' => Kind::Close("a"),
        b'{' => Kind::Open("p"),
        b'}' => Kind::Close("p"),
        b'\'' | b'"' => Kind::Keyword,
        _ => return None,
    })
}

fn keyword(raw: &[u8]) -> Kind<'_> {
    match raw {
        b"true" => Kind::Boolean(true),
        b"false" => Kind::Boolean(false),
        _ => Kind::Keyword,
    }
}
