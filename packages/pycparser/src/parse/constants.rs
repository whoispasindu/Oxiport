//! Constants and strings.

use super::Parser;
use crate::kind::Kind;
use crate::stop::{Found, Stop};
use crate::tree::{Class, NodeId, Value};

impl<'s> Parser<'_, 's> {
    pub(super) fn constant(&mut self) -> Found<NodeId> {
        let token = self.take()?;
        let class = match token.kind {
            Kind::Bool => "bool",
            Kind::Nullptr => "nullptr_t",
            Kind::Char => "char",
            Kind::Float => self.float_type(token.text)?,
            _ => self.whole_type(token.text)?,
        };
        let values = [Value::Text(class), Value::Text(token.text)];
        Ok(self.simple(Class::Constant, &token, &values))
    }

    fn float_type(&self, text: &str) -> Found<&'static str> {
        const NEW: [(&str, &str); 6] = [
            ("df", "_Decimal32"),
            ("DF", "_Decimal32"),
            ("dd", "_Decimal64"),
            ("DD", "_Decimal64"),
            ("dl", "_Decimal128"),
            ("DL", "_Decimal128"),
        ];
        if let Some((_, name)) = NEW.iter().find(|(end, _)| text.ends_with(end)) {
            return self.is_c23.then_some(*name).ok_or(Stop::NotMine);
        }
        Ok(match text.as_bytes().last() {
            Some(b'f' | b'F') => "float",
            Some(b'l' | b'L') => "long double",
            _ => "double",
        })
    }

    fn whole_type(&self, text: &str) -> Found<&'static str> {
        let count = |letter: char| {
            let last = text.chars().rev().take(3);
            last.filter(|own| own.eq_ignore_ascii_case(&letter)).count()
        };
        let (unsigned, long) = (count('u'), count('l'));
        let end = text.trim_end_matches(['u', 'U']);
        if end.ends_with("wb") || end.ends_with("WB") {
            return match (self.is_c23, unsigned) {
                (false, _) => Err(Stop::NotMine),
                (true, 0) => Ok("_BitInt"),
                (true, _) => Ok("unsigned _BitInt"),
            };
        }
        Ok(match (unsigned, long) {
            (0, 0) => "int",
            (0, 1) => "long int",
            (0, 2) => "long long int",
            (1, 0) => "unsigned int",
            (1, 1) => "unsigned long int",
            (1, 2) => "unsigned long long int",
            _ => return Err(Stop::NotMine),
        })
    }

    /// One or more strings, which become one.
    pub(super) fn string(&mut self) -> Found<NodeId> {
        let first = self.expect(Kind::Text)?;
        let mut text = Value::Text(first.text);
        if self.kind() == Kind::Text {
            let (mut prefix, content) = parts(first.text)?;
            let mut all = vec![content.to_owned()];
            while let Some(token) = self.accept(Kind::Text) {
                let (next, content) = parts(token.text)?;
                if prefix.is_empty() {
                    prefix = next;
                }
                match all.last_mut() {
                    Some(last) if !needs_gap(last, content) => last.push_str(content),
                    _ => all.push(content.to_owned()),
                }
            }
            text = self.tree.text(format!("{prefix}\"{}\"", all.join("\" \"")));
        }
        let values = [Value::Text("string"), text];
        Ok(self.simple(Class::Constant, &first, &values))
    }
}

/// The prefix and the content of a string.
fn parts(text: &str) -> Found<(&str, &str)> {
    let (prefix, content) = text.split_once('"').ok_or(Stop::NotMine)?;
    Ok((prefix, content.strip_suffix('"').ok_or(Stop::NotMine)?))
}

/// `_string_literal_needs_separator`: whether two strings would mean something else as one.
fn needs_gap(left: &str, right: &str) -> bool {
    let Some(first) = right.chars().next() else {
        return false;
    };
    let mut last: Vec<char> = left.chars().rev().take(2).collect();
    last.reverse();
    last.extend(right.chars().take(2));
    if last
        .windows(3)
        .any(|own| matches!(own, ['?', '?', end] if "=/'()!<>-".contains(*end)))
    {
        return true;
    }
    let Some((before, escape)) = left.rsplit_once('\\') else {
        return false;
    };
    if before
        .bytes()
        .rev()
        .take_while(|byte| *byte == b'\\')
        .count()
        % 2
        == 1
    {
        return false;
    }
    if let Some(digits) = escape.strip_prefix('x') {
        return first.is_ascii_hexdigit() && digits.bytes().all(|byte| byte.is_ascii_hexdigit());
    }
    let is_octal = |byte: u8| matches!(byte, b'0'..=b'7');
    (1..3).contains(&escape.len()) && escape.bytes().all(is_octal) && matches!(first, '0'..='7')
}
