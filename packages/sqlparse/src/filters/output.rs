//! `output_format`: the statement as a string in Python or PHP code.

use super::lines::is_line_break;
use crate::chars::is_space;

/// The language of the code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Python,
    Php,
}

/// Writes statements as code and counts them for the variable names.
pub struct Output {
    language: Language,
    count: usize,
}

impl Output {
    /// Start with the first statement.
    pub fn new(language: Language) -> Self {
        Self { language, count: 0 }
    }

    /// Write one statement, given its text and its outermost tokens with whether each is whitespace.
    pub fn write<'a>(
        &mut self,
        text: &str,
        tokens: impl Iterator<Item = (&'a str, bool)>,
    ) -> String {
        self.count += 1;
        let number = match self.count {
            1 => String::new(),
            count => count.to_string(),
        };
        let start = if self.count > 1 { "\n" } else { "" };
        let has_lines = has_several_lines(text.trim_matches(is_space));
        match self.language {
            Language::Python => python(&format!("sql{number}"), start, has_lines, tokens),
            Language::Php => php(&format!("$sql{number}"), start, has_lines, tokens),
        }
    }
}

/// Whether `str.splitlines` finds more than one line in stripped text.
fn has_several_lines(text: &str) -> bool {
    text.contains(is_line_break)
}

fn python<'a>(
    name: &str,
    start: &str,
    has_lines: bool,
    tokens: impl Iterator<Item = (&'a str, bool)>,
) -> String {
    let (open, close) = if has_lines { ("(", ")") } else { ("", "") };
    let indent = " ".repeat(name.len() + 4);
    let mut out = format!("{start}{name} = {open}'");
    for (value, is_space) in tokens {
        match value.split_once('\n').filter(|_| is_space) {
            Some((_, rest)) => out.extend([" '\n", &indent, "'", rest]),
            None => escape(value, &['\\', '\''], &mut out),
        }
    }
    out.extend(["'", close]);
    out
}

fn php<'a>(
    name: &str,
    start: &str,
    has_lines: bool,
    tokens: impl Iterator<Item = (&'a str, bool)>,
) -> String {
    let space = if has_lines { " " } else { "" };
    let mut out = format!("{start}{name} {space}= \"");
    for (value, is_space) in tokens {
        match value.split_once('\n').filter(|_| is_space) {
            Some((_, rest)) => out.extend([" \";\n", name, " .= \"", rest]),
            None => escape(value, &['\\', '"', '$'], &mut out),
        }
    }
    out.push_str("\";");
    out
}

fn escape(value: &str, special: &[char], out: &mut String) {
    for part in value.split_inclusive(special) {
        let last = part.chars().next_back().filter(|ch| special.contains(ch));
        let plain = part.len() - last.map_or(0, char::len_utf8);
        out.push_str(part.get(..plain).unwrap_or_default());
        if let Some(last) = last {
            out.extend(['\\', last]);
        }
    }
}
