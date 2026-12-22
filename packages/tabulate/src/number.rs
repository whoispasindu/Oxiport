//! Which texts Python takes for numbers.

/// What Python's `int` and `float` make of a text.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Number {
    /// Both can read it.
    Int,
    /// Only `float` can read it.
    Float(f64),
    /// Neither can.
    No,
    /// Only Python knows, for example with digits of other scripts.
    Unsure,
}

const LONGEST_INT: usize = 600;

fn is_edge(byte: u8) -> bool {
    matches!(byte, b'\t'..=b'\r' | b' ')
}

/// Reads a text the way `int` and `float` do.
pub fn read(text: &str) -> Number {
    let trimmed = trim(text);
    let bytes = trimmed.as_bytes();
    match bytes.first() {
        None => return Number::No,
        Some(b'0'..=b'9' | b'+' | b'-' | b'.' | b'i' | b'I' | b'n' | b'N') => {}
        Some(0x1c..=0x1f | 0x80..) => return unusual(trimmed),
        Some(_) => return Number::No,
    }
    match grammar(bytes) {
        Some(true) if bytes.len() > LONGEST_INT => Number::Unsure,
        Some(true) => Number::Int,
        Some(false) => trimmed.parse().map_or(Number::Unsure, Number::Float),
        None => named(trimmed).map_or_else(|| unusual(trimmed), Number::Float),
    }
}

/// The value of a text that `read` takes for a number.
pub fn value(text: &str) -> Option<f64> {
    trim(text).parse().ok()
}

fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| u8::try_from(c).is_ok_and(is_edge))
}

fn named(text: &str) -> Option<f64> {
    let name = text.strip_prefix(['+', '-']).unwrap_or(text);
    let is_name = ["nan", "inf", "infinity"]
        .iter()
        .any(|known| name.eq_ignore_ascii_case(known));
    if is_name { text.parse().ok() } else { None }
}

/// Matches plain numbers, and tells whether it is a whole one.
fn grammar(bytes: &[u8]) -> Option<bool> {
    let start = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let whole_end = digits(bytes, start);
    if whole_end == bytes.len() {
        return (whole_end > start).then_some(true);
    }
    let mut at = whole_end;
    let mut count = whole_end - start;
    if bytes.get(at) == Some(&b'.') {
        at = digits(bytes, at + 1);
        count = at - start - 1;
    }
    if count == 0 {
        return None;
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(at + 1), Some(b'+' | b'-')));
        let end = digits(bytes, at + 1 + sign);
        if end == at + 1 + sign {
            return None;
        }
        at = end;
    }
    (at == bytes.len()).then_some(false)
}

fn digits(bytes: &[u8], mut at: usize) -> usize {
    while bytes.get(at).is_some_and(u8::is_ascii_digit) {
        at += 1;
    }
    at
}

fn unusual(text: &str) -> Number {
    let is_word = |c: char| c.is_alphabetic() && !"infatyeINFATYE".contains(c);
    let has_special =
        text.contains(|c: char| !c.is_ascii() || c == '_' || matches!(c, '\x1c'..='\x1f'));
    if !has_special || text.contains(is_word) {
        Number::No
    } else {
        Number::Unsure
    }
}

/// Whether the text is a number with commas between the thousands, or could be the end of one.
pub fn has_thousands(text: &str) -> bool {
    let bytes = text.strip_suffix('\n').unwrap_or(text).as_bytes();
    let start = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let mut at = digits(bytes, start);
    if bytes.is_empty() || (at == 0 && bytes.first() == Some(&b'.') && bytes.len() > 1) {
        return bytes.is_empty() || digits(bytes, 1) == bytes.len();
    }
    if !(1..=3).contains(&(at - start)) {
        return false;
    }
    while bytes.get(at) == Some(&b',') && digits(bytes, at + 1) >= at + 4 {
        at += 4;
    }
    if bytes.get(at) == Some(&b'.') {
        at = digits(bytes, at + 1);
    }
    at == bytes.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_like_python() {
        for text in ["1", "-007", "+4", " 5\n"] {
            assert_eq!(read(text), Number::Int, "{text}");
        }
        for (text, wanted) in [
            ("1.", 1.0),
            (".5", 0.5),
            ("1e5", 1e5),
            ("-1.5E-3", -1.5e-3),
            ("1e999", f64::INFINITY),
        ] {
            assert_eq!(read(text), Number::Float(wanted), "{text}");
        }
        for text in [
            "", " ", ".", "-", "e5", "1e", "1e+", "1,000", "0x1", "1 2", "infin", "abc", "text é",
        ] {
            assert_eq!(read(text), Number::No, "{text}");
        }
        for text in ["1_000", "\u{661}", "5\u{a0}", "\x1c5"] {
            assert_eq!(read(text), Number::Unsure, "{text}");
        }
    }

    #[test]
    fn finds_thousands() {
        for text in [
            "",
            "1",
            "123",
            "1,000",
            "-1,234,567.89",
            "1,000.",
            ".5",
            "1,000\n",
            "12.",
        ] {
            assert!(has_thousands(text), "{text}");
        }
        for text in [
            ".", "1234", "1,0000", "1,00", ",000", "1,000,", "+", "-.5", "a", "1.5.2",
        ] {
            assert!(!has_thousands(text), "{text}");
        }
    }
}
