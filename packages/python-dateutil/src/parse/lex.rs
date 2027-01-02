//! ASCII tokenizer matching `_timelex` and numeric token parsing.

use std::collections::VecDeque;

const MAX_DIGITS: usize = 15;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Empty,
    Word,
    Num,
    WordDot,
    NumDot,
}

/// A parsed numeric token with its integer part and nonzero-fraction flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumToken {
    pub int_part: u64,
    pub has_nonzero_frac: bool,
}

/// Returns whether an ASCII byte satisfies Python's `str.isspace()`.
pub fn is_py_ascii_space(b: u8) -> bool {
    matches!(b, b'\t'..=b'\r' | 0x1C..=0x20)
}

fn push_split_decimal(token: &str, out: &mut Vec<String>) {
    let mut start = 0usize;
    for (idx, b) in token.bytes().enumerate() {
        if b == b'.' || b == b',' {
            if let Some(piece) = token.get(start..idx)
                && !piece.is_empty()
            {
                out.push(piece.to_owned());
            }
            if let Some(sep) = token.get(idx..idx + 1) {
                out.push(sep.to_owned());
            }
            start = idx + 1;
        }
    }
    if let Some(tail) = token.get(start..)
        && !tail.is_empty()
    {
        out.push(tail.to_owned());
    }
}

fn finish_token(mut token: String, state: State, seen_letters: bool, out: &mut Vec<String>) {
    let dot_count = token.bytes().filter(|&b| b == b'.').count();
    let ends_sep = matches!(token.as_bytes().last(), Some(b'.' | b','));
    if matches!(state, State::WordDot | State::NumDot)
        && (seen_letters || dot_count > 1 || ends_sep)
    {
        push_split_decimal(&token, out);
        return;
    }
    if state == State::NumDot && dot_count == 0 {
        token = token.replace(',', ".");
    }
    out.push(token);
}

fn step_state(
    b: u8,
    state: &mut State,
    seen_letters: &mut bool,
    token: &mut String,
    charstack: &mut VecDeque<u8>,
) -> bool {
    match *state {
        State::Empty => {
            if b.is_ascii_alphabetic() {
                token.push(char::from(b));
                *state = State::Word;
                return false;
            }
            if b.is_ascii_digit() {
                token.push(char::from(b));
                *state = State::Num;
                return false;
            }
            token.push(if is_py_ascii_space(b) {
                ' '
            } else {
                char::from(b)
            });
            true
        }
        State::Word => {
            *seen_letters = true;
            if b.is_ascii_alphabetic() {
                token.push(char::from(b));
                false
            } else if b == b'.' {
                token.push('.');
                *state = State::WordDot;
                false
            } else {
                charstack.push_back(b);
                true
            }
        }
        State::Num => {
            if b.is_ascii_digit() {
                token.push(char::from(b));
                false
            } else if b == b'.' || (b == b',' && token.len() >= 2) {
                token.push(char::from(b));
                *state = State::NumDot;
                false
            } else {
                charstack.push_back(b);
                true
            }
        }
        State::WordDot => {
            *seen_letters = true;
            if b == b'.' || b.is_ascii_alphabetic() {
                token.push(char::from(b));
                false
            } else if b.is_ascii_digit() && token.ends_with('.') {
                token.push(char::from(b));
                *state = State::NumDot;
                false
            } else {
                charstack.push_back(b);
                true
            }
        }
        State::NumDot => {
            if b == b'.' || b.is_ascii_digit() {
                token.push(char::from(b));
                false
            } else if b.is_ascii_alphabetic() && token.ends_with('.') {
                token.push(char::from(b));
                *state = State::WordDot;
                false
            } else {
                charstack.push_back(b);
                true
            }
        }
    }
}

/// Tokenizes an ASCII string (without NUL) identically to `_timelex.split`.
pub fn tokenize(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut bytes = input.bytes();
    let mut charstack: VecDeque<u8> = VecDeque::new();
    let mut eof = false;
    while !eof {
        let mut seen_letters = false;
        let mut token = String::new();
        let mut state = State::Empty;
        while !eof {
            let Some(b) = charstack.pop_front().or_else(|| bytes.next()) else {
                eof = true;
                break;
            };
            if step_state(b, &mut state, &mut seen_letters, &mut token, &mut charstack) {
                break;
            }
        }
        if !token.is_empty() {
            finish_token(token, state, seen_letters, &mut out);
        }
    }
    out
}

/// Parses an all-ASCII-digit string of at most 15 digits into `u64`.
pub fn parse_digits_u64(s: &str) -> Option<u64> {
    if s.is_empty() || s.len() > MAX_DIGITS {
        return None;
    }
    let mut val = 0u64;
    for b in s.bytes() {
        if !b.is_ascii_digit() {
            return None;
        }
        val = val * 10 + u64::from(b - b'0');
    }
    Some(val)
}

/// Classifies a token as a decimal number (`Some(Ok)`), non-number (`None`), or decline (`Some(Err)`).
pub fn classify_num(s: &str) -> Option<Result<NumToken, ()>> {
    if s.is_empty() {
        return None;
    }
    let mut dot = None;
    let mut digits = 0usize;
    for (idx, b) in s.bytes().enumerate() {
        if b.is_ascii_digit() {
            digits += 1;
        } else if b == b'.' && dot.is_none() {
            dot = Some(idx);
        } else {
            return None;
        }
    }
    if digits == 0 {
        return None;
    }
    if digits > MAX_DIGITS {
        return Some(Err(()));
    }
    let (head, tail) = match dot {
        Some(pos) => (s.get(..pos)?, s.get(pos + 1..)?),
        None => (s, ""),
    };
    let int_part = if head.is_empty() {
        0
    } else {
        match parse_digits_u64(head) {
            Some(v) => v,
            None => return Some(Err(())),
        }
    };
    let has_nonzero_frac = tail.bytes().any(|b| b != b'0');
    Some(Ok(NumToken {
        int_part,
        has_nonzero_frac,
    }))
}

/// Parses `I[.F]` seconds into `(seconds, microseconds)` identically to `parser._parsems`.
pub fn parse_ms(s: &str) -> Option<(i64, i64)> {
    if let Some(pos) = s.find('.') {
        let head = s.get(..pos)?;
        let tail = s.get(pos + 1..)?;
        if tail.contains('.') || !tail.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let sec = i64::try_from(parse_digits_u64(head)?).ok()?;
        let mut us = 0i64;
        for idx in 0..6 {
            let d = tail.as_bytes().get(idx).map_or(0, |&b| i64::from(b - b'0'));
            us = us * 10 + d;
        }
        Some((sec, us))
    } else {
        Some((i64::try_from(parse_digits_u64(s)?).ok()?, 0))
    }
}

#[cfg(test)]
mod tests {
    use super::{NumToken, classify_num, parse_ms, tokenize};

    #[test]
    fn tokenize_cases() {
        assert_eq!(
            tokenize("2003-09-25 10:49:41,502"),
            vec![
                "2003", "-", "09", "-", "25", " ", "10", ":", "49", ":", "41.502"
            ]
        );
        assert_eq!(
            tokenize("1996.July.10"),
            vec!["1996", ".", "July", ".", "10"]
        );
        assert_eq!(
            tokenize("10:00a.m."),
            vec!["10", ":", "00", "a", ".", "m", "."]
        );
        assert_eq!(tokenize("a\x0bb"), vec!["a", " ", "b"]);
        assert_eq!(tokenize("2003.09.25"), vec!["2003", ".", "09", ".", "25"]);
        assert_eq!(tokenize("1,2"), vec!["1", ",", "2"]);
    }

    #[test]
    fn numeric_and_ms() {
        assert_eq!(
            classify_num("41.502"),
            Some(Ok(NumToken {
                int_part: 41,
                has_nonzero_frac: true
            }))
        );
        assert_eq!(
            classify_num("41.000"),
            Some(Ok(NumToken {
                int_part: 41,
                has_nonzero_frac: false
            }))
        );
        assert_eq!(classify_num("1234567890123456"), Some(Err(())));
        assert_eq!(classify_num("41,502.3"), None);
        assert_eq!(parse_ms("01.123456789"), Some((1, 123_456)));
        assert_eq!(parse_ms("28.5"), Some((28, 500_000)));
        assert_eq!(parse_ms("28"), Some((28, 0)));
    }
}
