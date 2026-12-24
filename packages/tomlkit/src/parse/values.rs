//! Values other than strings.

use super::{MOST_DEEP, Parser, is_blank, number};
use crate::tree::{Done, Element, Item, Kind, NotMine, Trivia, Value};

/// What a text that begins with a digit is.
enum Moment {
    Date,
    DateTime,
    Time,
}

/// Whether a text begins with a pattern, in which `d` is a digit.
fn begins(text: &str, pattern: &str) -> bool {
    let is_fit = |(byte, wanted): (u8, u8)| match wanted {
        b'd' => byte.is_ascii_digit(),
        _ => byte == wanted,
    };
    text.len() >= pattern.len() && text.bytes().zip(pattern.bytes()).all(is_fit)
}

/// What `RFC_3339_LOOSE` finds. Python checks the rest of the text later.
fn moment(raw: &str) -> Option<Moment> {
    match raw.len() {
        10 if begins(raw, "dddd-dd-dd") => Some(Moment::Date),
        _ if begins(raw, "dddd-dd-dd") => Some(Moment::DateTime),
        _ if begins(raw, "dd:dd") => Some(Moment::Time),
        _ => None,
    }
}

impl<'a> Parser<'a> {
    /// `Parser._parse_value`.
    pub(super) fn value(&mut self) -> Done<Value<'a>> {
        let mut trivia = Trivia::default();
        let kind = match self.peek().ok_or(NotMine)? {
            b'"' | b'\'' => self.string()?,
            b't' => self.word("true", true)?,
            b'f' => self.word("false", false)?,
            b'[' => self.nested(Self::array)?,
            b'{' => self.nested(Self::inline_table)?,
            b'+' | b'-' | b'i' | b'n' => number::read(self.plain())?,
            b'0'..=b'9' => self.number_or_moment(&mut trivia)?,
            _ => return Err(NotMine),
        };
        Ok(Value { kind, trivia })
    }

    fn word(&mut self, word: &str, value: bool) -> Done<Kind<'a>> {
        if !self.rest().starts_with(word) {
            return Err(NotMine);
        }
        self.at += word.len();
        Ok(Kind::Bool(value))
    }

    /// The text up to the end of a number.
    fn plain(&mut self) -> &'a str {
        self.skip(|byte| !is_blank(byte) && !b"#,]}".contains(&byte))
    }

    fn number_or_moment(&mut self, trivia: &mut Trivia<'a>) -> Done<Kind<'a>> {
        let start = self.at;
        let raw = self.plain();
        match moment(raw) {
            None => number::read(raw),
            Some(Moment::DateTime) => Ok(Kind::DateTime(raw)),
            Some(Moment::Time) => Ok(Kind::Time(raw)),
            Some(Moment::Date) => {
                let rest = self.skip(|byte| !b"\t\n\r#,]}".contains(&byte));
                if !rest.bytes().all(|byte| (b' '..0x7f).contains(&byte)) {
                    return Err(NotMine);
                }
                let time = rest.trim_end_matches(' ');
                trivia.comment_ws = rest.get(time.len()..).unwrap_or_default();
                if time.is_empty() {
                    return Ok(Kind::Date(raw));
                }
                let raw = self.src.get(start..start + raw.len() + time.len());
                raw.map(Kind::DateTime).ok_or(NotMine)
            }
        }
    }

    fn nested(&mut self, read: fn(&mut Self) -> Done<Kind<'a>>) -> Done<Kind<'a>> {
        if self.depth >= MOST_DEEP {
            return Err(NotMine);
        }
        self.depth += 1;
        self.at += 1;
        let kind = read(self);
        self.depth -= 1;
        kind
    }

    /// A comment inside of brackets.
    fn inner_comment(&mut self, indent: &'a str) -> Done<Trivia<'a>> {
        let mut trivia = Trivia {
            indent: indent.into(),
            ..Trivia::default()
        };
        self.comment(&mut trivia, false)?;
        Ok(trivia)
    }

    /// `Parser._parse_array`.
    fn array(&mut self) -> Done<Kind<'a>> {
        let mut elements = Vec::new();
        let mut has_value = false;
        loop {
            let space = self.skip(is_blank);
            match self.peek() {
                Some(b'#') if !space.contains(['\n', '\r']) => {
                    elements.push(Element::Comment(self.inner_comment(space)?));
                }
                _ if !space.is_empty() => elements.push(Element::Space(space)),
                Some(b']') => {
                    self.at += 1;
                    return Ok(Kind::Array(elements));
                }
                Some(b',') if has_value => {
                    self.comma(&mut elements);
                    has_value = false;
                }
                _ if !has_value => {
                    elements.push(Element::Value(self.value()?));
                    has_value = true;
                }
                _ => return Err(NotMine),
            }
        }
    }

    /// Adds a comma, which is a part of the white space before it.
    fn comma(&mut self, elements: &mut Vec<Element<'a>>) {
        let start = self.at;
        self.at += 1;
        if let Some(Element::Space(before)) = elements.last_mut() {
            *before = self.since(start - before.len());
        } else {
            elements.push(Element::Space(self.since(start)));
        }
    }

    /// `Parser._parse_inline_table`.
    fn inline_table(&mut self) -> Done<Kind<'a>> {
        let container = self.tree.add_container();
        let mut needs_key = true;
        loop {
            self.inner_space(container)?;
            match self.peek() {
                Some(b'}') => break,
                Some(b',') if !needs_key => {
                    let start = self.at;
                    self.at += 1;
                    let comma = Item::Space(self.since(start));
                    self.tree.append(container, None, comma, true)?;
                    needs_key = true;
                }
                Some(byte) if needs_key && byte != b',' => {
                    let (key, value) = self.key_value(false)?;
                    let value = self.tree.add_value(value);
                    self.tree.append_any(container, &key, value, true)?;
                    needs_key = false;
                }
                _ => return Err(NotMine),
            }
        }
        self.at += 1;
        Ok(Kind::Inline(container))
    }

    /// White space and comments inside of an inline table.
    fn inner_space(&mut self, container: usize) -> Done<()> {
        loop {
            let space = self.skip(is_blank);
            if !space.is_empty() {
                self.tree
                    .append(container, None, Item::Space(space), true)?;
            }
            if self.peek() != Some(b'#') {
                return Ok(());
            }
            let trivia = self.inner_comment("")?;
            let comment = self.tree.add_comment(trivia);
            self.tree.append(container, None, comment, true)?;
        }
    }
}
