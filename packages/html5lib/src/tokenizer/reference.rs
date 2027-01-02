//! Character reference (named and numeric entity) consumption.

use std::borrow::Cow;
use std::collections::VecDeque;

use crate::input::is_invalid_codepoint;
use crate::stop::{Found, Stop};
use crate::token::{Text, Token};

use super::Tokenizer;
use super::buf::{is_space, parse_error, parse_error_int};

impl<'a> Tokenizer<'a> {
    pub(super) fn consume_entity(
        &mut self,
        allowed: Option<char>,
        from_attribute: bool,
        queue: &mut VecDeque<Token<'a>>,
    ) -> Found<()> {
        let first = self.cursor.char();
        let output = if is_plain_amp_next(first, allowed) {
            self.cursor.unget(first);
            Cow::Borrowed("&")
        } else if first == Some('#') {
            self.consume_hash_entity(queue)?
        } else if let Some(ch) = first {
            self.consume_named_entity(ch, from_attribute, queue)
        } else {
            Cow::Borrowed("&")
        };
        if from_attribute {
            let text = self.cursor.text();
            if let Some((_, val)) = self.tag.attrs.last_mut() {
                val.push_str(text, &output);
            }
        } else if matches!(output.as_ref(), "\t" | "\n" | "\x0C" | " " | "\r") {
            queue.push_back(Token::Space(output));
        } else {
            queue.push_back(Token::Characters(output));
        }
        Ok(())
    }

    fn consume_hash_entity(&mut self, queue: &mut VecDeque<Token<'a>>) -> Found<Text<'a>> {
        let second = self.cursor.char();
        match second {
            Some(x @ ('x' | 'X')) => {
                let third = self.cursor.char();
                if third.is_some_and(|c| c.is_ascii_hexdigit()) {
                    self.cursor.unget(third);
                    self.consume_number_entity(true, queue)
                } else {
                    queue.push_back(parse_error("expected-numeric-entity"));
                    self.cursor.unget(third);
                    Ok(Cow::Borrowed(if x == 'x' { "&#x" } else { "&#X" }))
                }
            }
            other if other.is_some_and(|c| c.is_ascii_digit()) => {
                self.cursor.unget(other);
                self.consume_number_entity(false, queue)
            }
            other => {
                queue.push_back(parse_error("expected-numeric-entity"));
                self.cursor.unget(other);
                Ok(Cow::Borrowed("&#"))
            }
        }
    }

    fn consume_number_entity(
        &mut self,
        is_hex: bool,
        queue: &mut VecDeque<Token<'a>>,
    ) -> Found<Text<'a>> {
        let radix: u64 = if is_hex { 16 } else { 10 };
        let mut value: u64 = 0;
        let mut ch = self.cursor.char();
        while let Some(c) = ch {
            self.watch.step()?;
            let digit = if is_hex {
                c.to_digit(16)
            } else {
                c.to_digit(10)
            };
            let Some(digit) = digit else {
                break;
            };
            value = value
                .checked_mul(radix)
                .and_then(|v| v.checked_add(u64::from(digit)))
                .ok_or(Stop::NotMine)?;
            ch = self.cursor.char();
        }
        let resolved = self.resolve_numeric_codepoint(value, queue);
        if ch != Some(';') {
            queue.push_back(parse_error("numeric-entity-without-semicolon"));
            self.cursor.unget(ch);
        }
        Ok(resolved)
    }

    fn resolve_numeric_codepoint(&self, code: u64, queue: &mut VecDeque<Token<'a>>) -> Text<'a> {
        let entities = self.entities;
        if let Some(repl) = entities.replacement(code) {
            queue.push_back(parse_error_int(
                "illegal-codepoint-for-numeric-entity",
                code,
            ));
            Cow::Borrowed(repl)
        } else if (0xD800..=0xDFFF).contains(&code) || code > 0x10FFFF {
            queue.push_back(parse_error_int(
                "illegal-codepoint-for-numeric-entity",
                code,
            ));
            Cow::Borrowed("\u{FFFD}")
        } else {
            let code_u32 = code as u32;
            if is_invalid_codepoint(code_u32) {
                queue.push_back(parse_error_int(
                    "illegal-codepoint-for-numeric-entity",
                    code,
                ));
            }
            match char::from_u32(code_u32) {
                Some(ch) => Cow::Owned(ch.to_string()),
                None => Cow::Borrowed("\u{FFFD}"),
            }
        }
    }

    fn consume_named_entity(
        &mut self,
        first: char,
        from_attribute: bool,
        queue: &mut VecDeque<Token<'a>>,
    ) -> Text<'a> {
        let mut chars = String::new();
        chars.push(first);
        let mut last_was_eof = false;
        while self.entities.has_keys_with_prefix(&chars) {
            match self.cursor.char() {
                Some(c) => chars.push(c),
                None => {
                    last_was_eof = true;
                    break;
                }
            }
        }
        let last = if last_was_eof { None } else { chars.pop() };
        let entities = self.entities;
        let matched = entities.longest_prefix(&chars);
        self.cursor.unget(last);
        format_named_entity(matched, &chars, last, from_attribute, queue)
    }
}

fn format_named_entity<'a>(
    matched: Option<(&'a str, &'a str)>,
    chars: &str,
    last: Option<char>,
    from_attribute: bool,
    queue: &mut VecDeque<Token<'a>>,
) -> Text<'a> {
    let Some((name, value)) = matched else {
        queue.push_back(parse_error("expected-named-entity"));
        return amp_prefixed(chars);
    };
    let has_semi = name.ends_with(';');
    if !has_semi {
        queue.push_back(parse_error("named-entity-without-semicolon"));
    }
    let rest = chars.get(name.len()..).unwrap_or("");
    let next_char = rest.chars().next().or(last);
    if !has_semi
        && from_attribute
        && next_char.is_some_and(|c| c.is_ascii_alphanumeric() || c == '=')
    {
        return amp_prefixed(chars);
    }
    if rest.is_empty() {
        return Cow::Borrowed(value);
    }
    let mut out = String::with_capacity(value.len().saturating_add(rest.len()));
    out.push_str(value);
    out.push_str(rest);
    Cow::Owned(out)
}

fn amp_prefixed(chars: &str) -> Text<'static> {
    if chars.is_empty() {
        Cow::Borrowed("&")
    } else {
        let mut out = String::with_capacity(chars.len().saturating_add(1));
        out.push('&');
        out.push_str(chars);
        Cow::Owned(out)
    }
}

fn is_plain_amp_next(first: Option<char>, allowed: Option<char>) -> bool {
    match first {
        None => true,
        Some(c) if is_space(c) || matches!(c, '<' | '&') => true,
        Some(c) => allowed == Some(c),
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use crate::entities::Entities;
    use crate::input::Input;
    use crate::token::{Tag, Token};

    use super::super::buf::{parse_error, parse_error_int};
    use super::super::tokenize_all;

    #[test]
    fn resolves_named_numeric_and_attribute_entities() {
        let input = Input::new(&["&notit;&#x80;&#10;<a b='&copy=1'>"]);
        let entities = Entities::from_pairs(
            &[
                ("copy", "\u{00A9}"),
                ("copy;", "\u{00A9}"),
                ("not", "\u{00AC}"),
                ("notin;", "\u{2209}"),
            ],
            &[(0, "\u{FFFD}"), (0x80, "\u{20AC}")],
        );
        let tokens = tokenize_all(&input, &entities);
        assert_eq!(
            tokens,
            vec![
                parse_error("named-entity-without-semicolon"),
                Token::Characters(Cow::Owned("\u{00AC}i".to_owned())),
                Token::Characters(Cow::Borrowed("t;")),
                parse_error_int("illegal-codepoint-for-numeric-entity", 0x80),
                Token::Characters(Cow::Borrowed("\u{20AC}")),
                Token::Space(Cow::Owned("\n".to_owned())),
                parse_error("named-entity-without-semicolon"),
                Token::Start(Tag {
                    name: Cow::Borrowed("a"),
                    attributes: vec![(Cow::Borrowed("b"), Cow::Owned("&copy=1".to_owned()))],
                    self_closing: false,
                }),
            ]
        );
    }
}
