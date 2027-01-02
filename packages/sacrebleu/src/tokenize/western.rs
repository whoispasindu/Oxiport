//! Ports of `Tokenizer13a` and `TokenizerRegexp`.

use std::borrow::Cow;

use crate::space::collapse_spaces;

/// Whether a byte is in the Western punctuation class `[\{-\~\[-\` -\&\(-\+\:-\@\/]`.
pub fn is_western_punct(b: u8) -> bool {
    matches!(
        b,
        b' '..=b'&' | b'('..=b'+' | b'/' | b':'..=b'@' | b'['..=b'`' | b'{'..=b'~'
    )
}

/// Pass 1: puts spaces around every byte in `is_western_punct`.
pub fn pass_punct(text: &str) -> String {
    let mut out = String::with_capacity(text.len().saturating_add(16));
    let mut start = 0;
    for (i, b) in text.bytes().enumerate() {
        if is_western_punct(b) {
            if let Some(chunk) = text.get(start..i) {
                out.push_str(chunk);
            }
            out.push(' ');
            out.push(char::from(b));
            out.push(' ');
            start = i + 1;
        }
    }
    if let Some(tail) = text.get(start..) {
        out.push_str(tail);
    }
    out
}

/// Pass 2: `([^0-9])([\.,])` -> `\1 \2 `, non-overlapping.
pub fn pass_non_digit_punct(text: &str) -> String {
    if !text.as_bytes().iter().any(|&b| b == b'.' || b == b',') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len().saturating_add(8));
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if !c.is_ascii_digit()
            && let Some(&next) = chars.peek()
            && (next == '.' || next == ',')
        {
            chars.next();
            out.push(c);
            out.push(' ');
            out.push(next);
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

/// Pass 3: `([\.,])([^0-9])` -> ` \1 \2`, non-overlapping.
pub fn pass_punct_non_digit(text: &str) -> String {
    if !text.as_bytes().iter().any(|&b| b == b'.' || b == b',') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len().saturating_add(8));
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if (c == '.' || c == ',')
            && let Some(&next) = chars.peek()
            && !next.is_ascii_digit()
        {
            chars.next();
            out.push(' ');
            out.push(c);
            out.push(' ');
            out.push(next);
        } else {
            out.push(c);
        }
    }
    out
}

/// Pass 4: `([0-9])(-)` -> `\1 \2 `, non-overlapping.
pub fn pass_digit_dash(text: &str) -> String {
    if !text.as_bytes().contains(&b'-') {
        return text.to_owned();
    }
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len().saturating_add(8));
    let mut start = 0;
    let mut i = 0;
    while i + 1 < bytes.len() {
        let cur = bytes.get(i).copied().unwrap_or(0);
        let next = bytes.get(i + 1).copied().unwrap_or(0);
        if cur.is_ascii_digit() && next == b'-' {
            if let Some(chunk) = text.get(start..i) {
                out.push_str(chunk);
            }
            out.push(char::from(cur));
            out.push_str(" - ");
            i += 2;
            start = i;
        } else {
            i += 1;
        }
    }
    if let Some(tail) = text.get(start..) {
        out.push_str(tail);
    }
    out
}

/// Matches `TokenizerRegexp.__call__`.
pub fn tokenize_re(line: &str) -> String {
    let step1 = pass_punct(line);
    let step2 = pass_non_digit_punct(&step1);
    let step3 = pass_punct_non_digit(&step2);
    let step4 = pass_digit_dash(&step3);
    collapse_spaces(&step4)
}

/// Matches `Tokenizer13a.__call__`.
pub fn tokenize_13a(line: &str) -> String {
    let mut buf = Cow::Borrowed(line);
    if buf.contains("<skipped>") {
        buf = Cow::Owned(buf.replace("<skipped>", ""));
    }
    if buf.contains("-\n") {
        buf = Cow::Owned(buf.replace("-\n", ""));
    }
    if buf.contains('\n') {
        buf = Cow::Owned(buf.replace('\n', " "));
    }
    if buf.contains('&') {
        for (entity, repl) in [
            ("&quot;", "\""),
            ("&amp;", "&"),
            ("&lt;", "<"),
            ("&gt;", ">"),
        ] {
            if buf.contains(entity) {
                buf = Cow::Owned(buf.replace(entity, repl));
            }
        }
    }
    let mut padded = String::with_capacity(buf.len().saturating_add(2));
    padded.push(' ');
    padded.push_str(&buf);
    padded.push(' ');
    tokenize_re(&padded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_13a_and_re_cases() {
        assert_eq!(
            tokenize_13a("The dog bit the man."),
            "The dog bit the man ."
        );
        assert_eq!(
            tokenize_13a("It wasn't surprising."),
            "It wasn't surprising ."
        );
        assert_eq!(tokenize_13a("3.14, 100-200"), "3.14 , 100 - 200");
        assert_eq!(tokenize_13a("a<skipped>-\nb\nc"), "ab c");
        assert_eq!(tokenize_13a("&amp;lt;x&gt;&quot;"), "< x > \"");
        assert_eq!(tokenize_13a("a...b"), "a . . . b");
        assert_eq!(tokenize_re("1999."), "1999.");
        assert_eq!(tokenize_13a("1999."), "1999 .");
    }
}
