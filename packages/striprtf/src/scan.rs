//! Tokenizer matching striprtf's `PATTERN` regular expression.

use crate::stop::{Found, Stop};

/// Maximum length of a plain-text chunk emitted at once so Ctrl+C stays responsive.
const PLAIN_CHUNK: usize = 4096;

/// Whether unprepared text needs `remove_pict_groups` or the `HYPERLINKS` regex first.
pub fn needs_prep(text: &str) -> bool {
    if text.contains("\\pict") && text.contains("\\bin") {
        return true;
    }
    let bytes = text.as_bytes();
    let mut from = 0;
    while let Some(rel) = text.get(from..).and_then(|s| s.find("{\\")) {
        let pos = from + rel + 2;
        if matches!(bytes.get(pos), Some(b'f' | b'F'))
            && let Some(&next) = bytes.get(pos + 1)
            && (!next.is_ascii()
                || bytes
                    .get(pos + 1..pos + 6)
                    .is_some_and(|rest| rest.eq_ignore_ascii_case(b"ield{")))
        {
            return true;
        }
        from = pos;
    }
    false
}

/// One match of `PATTERN` (or a contiguous chunk of plain characters).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Token<'a> {
    Word { word: &'a str, arg: Option<&'a str> },
    Hex(u8),
    EscapedChar(&'a str),
    OpenBrace,
    CloseBrace,
    Newline,
    Text(&'a str),
}

/// Scans an RTF string into tokens matching `PATTERN.finditer`.
#[derive(Debug)]
pub struct Scanner<'a> {
    text: &'a str,
    pos: usize,
}

impl<'a> Scanner<'a> {
    /// Creates a scanner starting at byte offset zero.
    pub fn new(text: &'a str) -> Self {
        Self { text, pos: 0 }
    }

    /// Returns the next token, or `None` at the end of the text.
    pub fn next_token(&mut self) -> Found<Option<Token<'a>>> {
        let Some(&byte) = self.text.as_bytes().get(self.pos) else {
            return Ok(None);
        };
        let token = match byte {
            b'\\' => self.scan_backslash()?,
            b'{' => {
                self.pos += 1;
                Token::OpenBrace
            }
            b'}' => {
                self.pos += 1;
                Token::CloseBrace
            }
            b'\r' | b'\n' => self.scan_newlines(),
            _ => self.scan_plain(),
        };
        Ok(Some(token))
    }

    fn scan_backslash(&mut self) -> Found<Token<'a>> {
        let bytes = self.text.as_bytes();
        let next = self.pos + 1;
        let Some(&byte) = bytes.get(next) else {
            let slash = self.text.get(self.pos..next).unwrap_or("\\");
            self.pos = next;
            return Ok(Token::Text(slash));
        };
        if byte.is_ascii_alphabetic() {
            return self.scan_word(next);
        }
        if byte == b'\''
            && let Some((hi, lo)) = bytes
                .get(next + 1)
                .zip(bytes.get(next + 2))
                .and_then(|(&a, &b)| hex_nibble(a).zip(hex_nibble(b)))
        {
            self.pos = next + 3;
            return Ok(Token::Hex((hi << 4) | lo));
        }
        let ch = self
            .text
            .get(next..)
            .and_then(|rest| rest.chars().next())
            .ok_or(Stop::NotMine)?;
        if is_ignorable_case_letter(ch) {
            return Err(Stop::NotMine);
        }
        let end = next + ch.len_utf8();
        self.pos = end;
        Ok(Token::EscapedChar(self.text.get(next..end).unwrap_or("")))
    }

    fn scan_word(&mut self, start: usize) -> Found<Token<'a>> {
        let bytes = self.text.as_bytes();
        let mut end = start;
        while end - start < 32 && bytes.get(end).is_some_and(u8::is_ascii_alphabetic) {
            end += 1;
        }
        if end - start < 32
            && self
                .text
                .get(end..)
                .and_then(|rest| rest.chars().next())
                .is_some_and(is_ignorable_case_letter)
        {
            return Err(Stop::NotMine);
        }
        let word = self.text.get(start..end).unwrap_or("");
        let (mut after, arg) = scan_arg(self.text, end)?;
        if bytes.get(after) == Some(&b' ') {
            after += 1;
        }
        self.pos = after;
        Ok(Token::Word { word, arg })
    }

    fn scan_newlines(&mut self) -> Token<'a> {
        let bytes = self.text.as_bytes();
        while matches!(bytes.get(self.pos), Some(b'\r' | b'\n')) {
            self.pos += 1;
        }
        Token::Newline
    }

    fn scan_plain(&mut self) -> Token<'a> {
        let start = self.pos;
        let bytes = self.text.as_bytes();
        let limit = start.saturating_add(PLAIN_CHUNK).min(bytes.len());
        let mut end = start;
        while let Some(&byte) = bytes.get(end) {
            if matches!(byte, b'\\' | b'{' | b'}' | b'\r' | b'\n') {
                break;
            }
            if end >= limit && (byte & 0xC0) != 0x80 {
                break;
            }
            end += 1;
        }
        self.pos = end;
        Token::Text(self.text.get(start..end).unwrap_or(""))
    }
}

fn scan_arg(text: &str, start: usize) -> Found<(usize, Option<&str>)> {
    if text.as_bytes().get(start) == Some(&b'-') {
        let (end, count) = scan_digits(text, start + 1, 10)?;
        if count == 0 {
            return Ok((start, None));
        }
        return Ok((end, text.get(start..end)));
    }
    let (end, count) = scan_digits(text, start, 10)?;
    if count == 0 {
        return Ok((start, None));
    }
    Ok((end, text.get(start..end)))
}

fn scan_digits(text: &str, start: usize, max_len: usize) -> Found<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut end = start;
    while end - start < max_len && bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    let count = end - start;
    if count < max_len && next_is_non_ascii_numeric(text, end) {
        return Err(Stop::NotMine);
    }
    Ok((end, count))
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn is_ignorable_case_letter(ch: char) -> bool {
    matches!(ch, '\u{0130}' | '\u{0131}' | '\u{017F}' | '\u{212A}')
}

fn next_is_non_ascii_numeric(text: &str, pos: usize) -> bool {
    text.get(pos..)
        .and_then(|rest| rest.chars().next())
        .is_some_and(|ch| !ch.is_ascii() && ch.is_numeric())
}

#[cfg(test)]
mod tests {
    use super::{Scanner, Token, needs_prep};
    use crate::stop::{Found, Stop};

    fn collect(text: &str) -> Found<Vec<Token<'_>>> {
        let mut scanner = Scanner::new(text);
        let mut out = Vec::new();
        while let Some(tok) = scanner.next_token()? {
            out.push(tok);
        }
        Ok(out)
    }

    #[test]
    fn scans_words_hex_escapes_braces_and_text() {
        let tokens = collect(r"{\rtf1 \'E9\'zz\*\n- \\hi  }").ok();
        assert_eq!(
            tokens,
            Some(vec![
                Token::OpenBrace,
                Token::Word {
                    word: "rtf",
                    arg: Some("1")
                },
                Token::Hex(0xE9),
                Token::EscapedChar("'"),
                Token::Text("zz"),
                Token::EscapedChar("*"),
                Token::Word {
                    word: "n",
                    arg: None
                },
                Token::Text("- "),
                Token::EscapedChar("\\"),
                Token::Text("hi  "),
                Token::CloseBrace,
            ])
        );
    }

    #[test]
    fn enforces_word_and_digit_limits_and_trailing_slash() {
        let long_word = format!("\\{}Z\\", "a".repeat(32));
        assert_eq!(
            collect(&long_word).ok(),
            Some(vec![
                Token::Word {
                    word: &"a".repeat(32),
                    arg: None
                },
                Token::Text("Z"),
                Token::Text("\\"),
            ])
        );
        assert_eq!(
            collect(r"\u-12345678901").ok(),
            Some(vec![
                Token::Word {
                    word: "u",
                    arg: Some("-1234567890")
                },
                Token::Text("1"),
            ])
        );
    }

    #[test]
    fn declines_non_ascii_casefold_and_digits() {
        assert!(matches!(collect("\\\u{0130}"), Err(Stop::NotMine)));
        assert!(matches!(collect("\\abc\u{212A}"), Err(Stop::NotMine)));
        assert!(matches!(collect("\\u\u{0660}"), Err(Stop::NotMine)));
        assert!(matches!(collect("\\u-\u{0660}"), Err(Stop::NotMine)));
        assert!(matches!(collect("\\u1\u{0660}"), Err(Stop::NotMine)));
        assert!(!needs_prep(r"{\rtf1\ansi Hello {\b World}!}"));
        assert!(needs_prep(r"{\rtf1{\pict\bin4abcd}}"));
        assert!(needs_prep(r"{\rtf1{\FIELD{x}}}"));
        assert!(needs_prep("{\\rtf1{\\f\u{0130}eld{x}}}"));
    }
}
