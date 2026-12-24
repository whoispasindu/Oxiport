//! Strings, and keys in quotes.

use std::borrow::Cow;

use super::{Parser, is_blank, is_control};
use crate::tree::{Done, KeyKind, Kind, NotMine, Quotes};

/// The value of a string: a part of the source as long as it can be, or a changed copy.
struct Text<'a> {
    src: &'a str,
    start: usize,
    end: usize,
    made: Option<String>,
}

impl<'a> Text<'a> {
    fn new(src: &'a str, start: usize) -> Self {
        Self {
            src,
            start,
            end: start,
            made: None,
        }
    }

    /// Adds a part of the source.
    fn add(&mut self, start: usize, end: usize) {
        if self.made.is_none() && self.end == start {
            self.end = end;
        } else {
            let part = self.src.get(start..end).unwrap_or_default();
            self.own().push_str(part);
        }
    }

    fn own(&mut self) -> &mut String {
        let known = self.src.get(self.start..self.end);
        self.made
            .get_or_insert_with(|| known.unwrap_or_default().to_owned())
    }

    fn finish(self) -> Cow<'a, str> {
        match self.made {
            Some(made) => Cow::Owned(made),
            None => Cow::Borrowed(self.src.get(self.start..self.end).unwrap_or_default()),
        }
    }
}

impl<'a> Parser<'a> {
    /// The text and the kind of a key in quotes.
    pub(super) fn quoted_key(&mut self) -> Done<(Cow<'a, str>, KeyKind)> {
        match self.string()? {
            Kind::String(Quotes::Basic, text, _) => Ok((text, KeyKind::Basic)),
            Kind::String(Quotes::Literal, text, _) => Ok((text, KeyKind::Literal)),
            _ => Err(NotMine),
        }
    }

    /// `Parser._parse_string`.
    pub(super) fn string(&mut self) -> Done<Kind<'a>> {
        let quote = self.peek().ok_or(NotMine)?;
        let quotes = self.skip(|byte| byte == quote).len();
        let is_basic = quote == b'"';
        match quotes {
            0 => Err(NotMine),
            1 => self.short_string(quote, is_basic),
            2 => Ok(Kind::String(short(is_basic), "".into(), "")),
            _ => {
                self.at -= quotes - 3;
                self.long_string(quote, is_basic)
            }
        }
    }

    fn short_string(&mut self, quote: u8, is_basic: bool) -> Done<Kind<'a>> {
        let start = self.at;
        let mut text = Text::new(self.src, start);
        loop {
            let from = self.at;
            self.skip(|byte| byte != quote && !(is_basic && byte == b'\\') && !is_control(byte));
            text.add(from, self.at);
            match self.peek() {
                Some(byte) if byte == quote => break,
                Some(b'\\') if is_basic => self.escape(&mut text)?,
                _ => return Err(NotMine),
            }
        }
        let original = self.since(start);
        self.at += 1;
        Ok(Kind::String(short(is_basic), text.finish(), original))
    }

    fn long_string(&mut self, quote: u8, is_basic: bool) -> Done<Kind<'a>> {
        let start = self.at;
        self.check_return()?;
        self.at += match self.peek() {
            Some(b'\r') => 2,
            Some(b'\n') => 1,
            _ => 0,
        };
        let mut text = Text::new(self.src, self.at);
        loop {
            let from = self.at;
            self.skip(|byte| {
                let is_end = byte == quote || (is_basic && byte == b'\\');
                byte == b'\n' || !(is_end || is_control(byte))
            });
            text.add(from, self.at);
            let from = self.at;
            match self.peek() {
                Some(byte) if byte == quote => {
                    let count = self.skip(|byte| byte == quote).len();
                    let inside = if count < 3 { count } else { count - 3 };
                    if inside > 2 {
                        return Err(NotMine);
                    }
                    text.add(from, from + inside);
                    if count >= 3 {
                        let original = self.src.get(start..from + inside).ok_or(NotMine)?;
                        return Ok(Kind::String(long(is_basic), text.finish(), original));
                    }
                }
                Some(b'\r') => {
                    self.check_return()?;
                    self.at += 1;
                    text.add(from, self.at);
                }
                Some(b'\\') if is_basic => self.long_escape(&mut text)?,
                _ => return Err(NotMine),
            }
        }
    }

    /// A backslash in a long string, which can also stand at the end of a line.
    fn long_escape(&mut self, text: &mut Text<'a>) -> Done<()> {
        if !self.peek_after(1).is_some_and(is_blank) {
            return self.escape(text);
        }
        self.at += 1;
        text.own();
        if self.skip(is_blank).contains('\n') {
            Ok(())
        } else {
            Err(NotMine)
        }
    }

    /// `Parser._parse_escaped_char`, with the backslash before it.
    fn escape(&mut self, text: &mut Text<'a>) -> Done<()> {
        let letter = self.peek_after(1).ok_or(NotMine)?;
        self.at += 2;
        let made = match letter {
            b'b' => '\u{8}',
            b't' => '\t',
            b'n' => '\n',
            b'f' => '\u{c}',
            b'r' => '\r',
            b'e' => '\u{1b}',
            b'"' => '"',
            b'\\' => '\\',
            b'x' => self.code_point(2)?,
            b'u' => self.code_point(4)?,
            b'U' => self.code_point(8)?,
            _ => return Err(NotMine),
        };
        text.own().push(made);
        Ok(())
    }

    fn code_point(&mut self, length: usize) -> Done<char> {
        let digits = self.src.get(self.at..self.at + length).ok_or(NotMine)?;
        if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(NotMine);
        }
        self.at += length;
        let number = u32::from_str_radix(digits, 16).map_err(|_| NotMine)?;
        char::from_u32(number).ok_or(NotMine)
    }
}

fn short(is_basic: bool) -> Quotes {
    if is_basic {
        Quotes::Basic
    } else {
        Quotes::Literal
    }
}

fn long(is_basic: bool) -> Quotes {
    if is_basic {
        Quotes::LongBasic
    } else {
        Quotes::LongLiteral
    }
}
