//! Lines that start with `#`.

use super::Scanner;
use super::literals::{digits, string};
use crate::kind::Kind;
use crate::stop::{Found, Stop};

/// How long the spaces at the start are.
fn spaces(text: &str) -> usize {
    text.bytes()
        .take_while(|byte| matches!(byte, b' ' | b'\t'))
        .count()
}

fn after_spaces(text: &str) -> &str {
    text.get(spaces(text)..).unwrap_or_default()
}

/// What follows a word, if the text starts with it.
fn after_word<'s>(text: &'s str, word: &str) -> Option<&'s str> {
    let rest = text.strip_prefix(word)?;
    let next = rest.bytes().next()?;
    (next.is_ascii() && !next.is_ascii_alphanumeric() && next != b'_').then_some(rest)
}

/// Splits off a number, as digits only, and the spaces after it.
fn number(text: &str) -> Option<(String, &str)> {
    let end = digits(text.as_bytes(), 0, u8::is_ascii_digit);
    let (number, rest) = text.split_at_checked(end)?;
    (end > 0).then(|| (number.replace('\'', ""), after_spaces(rest)))
}

impl<'s> Scanner<'s> {
    /// Reads a line that starts with `#`.
    pub(super) fn directive(&mut self) -> Found<()> {
        let rest = self.text.get(self.at + 1..).unwrap_or_default();
        let content = after_spaces(rest);
        if let Some(rest) = after_word(content, "line") {
            return self.line_number(after_spaces(rest));
        }
        if content.starts_with(|first: char| first.is_ascii_digit()) {
            return self.line_number(content);
        }
        after_word(content, "pragma").ok_or(Stop::NotMine)?;
        self.at += 1 + spaces(rest);
        self.pragma()
    }

    /// Reads what follows `#line`: a number, perhaps a file name, and then more numbers.
    fn line_number(&mut self, content: &'s str) -> Found<()> {
        let content = content.split('\n').next().unwrap_or_default();
        let (line, mut rest) = number(content).ok_or(Stop::NotMine)?;
        let line: u32 = line.parse().map_err(|_| Stop::NotMine)?;
        if !rest.is_empty() {
            if !rest.starts_with('"') {
                return Err(Stop::NotMine);
            }
            let end = string(rest.as_bytes())?;
            let (name, numbers) = rest.split_at_checked(end).ok_or(Stop::NotMine)?;
            rest = after_spaces(numbers);
            while !rest.is_empty() {
                (_, rest) = number(rest).ok_or(Stop::NotMine)?;
            }
            self.files.push(name.trim_matches('"'));
        }
        self.line = line.into();
        self.start_line(self.line_end() + 1);
        Ok(())
    }

    /// Where the line ends, without the line break.
    fn line_end(&self) -> usize {
        let length = self.rest(self.at).iter().take_while(|byte| **byte != b'\n');
        self.at + length.count()
    }

    fn pragma(&mut self) -> Found<()> {
        let end = self.line_end();
        self.push(Kind::Pragma, self.at + "pragma".len())?;
        self.at += spaces(self.text.get(self.at..).unwrap_or_default());
        if self.at < end {
            self.push(Kind::PragmaText, end)?;
        }
        if end < self.text.len() {
            self.new_line(end + 1);
        }
        Ok(())
    }
}
