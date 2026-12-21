//! JSON5 string quoting and unquoted object key checks.

use pyo3::PyResult;

use crate::text::Text;
use crate::unicode::{self, Group};

const RESERVED_WORDS: &[&str] = &[
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "let",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

/// How strings are quoted when written as JSON5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Always use double quotes.
    AlwaysDouble,
    /// Always use single quotes.
    AlwaysSingle,
    /// Use double quotes unless double quotes outnumber single quotes.
    PreferDouble,
    /// Use single quotes unless single quotes outnumber double quotes.
    PreferSingle,
}

impl Style {
    /// Parse a Python `QuoteStyle` value name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "always_double" => Some(Self::AlwaysDouble),
            "always_single" => Some(Self::AlwaysSingle),
            "prefer_double" => Some(Self::PreferDouble),
            "prefer_single" => Some(Self::PreferSingle),
            _ => None,
        }
    }
}

/// Write `text` in quotes, with a backslash before everything that needs one.
pub fn write_quoted(out: &mut Text, text: &str, style: Style, ensure_ascii: bool) {
    let quote = choose_quote(text, style);
    out.push_char(quote);
    let mut rest = text;
    while let Some(ch) = write_plain(out, &mut rest, quote, ensure_ascii) {
        write_escaped(out, ch);
    }
    out.push_char(quote);
}

/// Whether a key may be written without quotes: an identifier that is not a reserved word.
pub fn is_bare_key(text: &str) -> PyResult<bool> {
    for (index, ch) in text.char_indices() {
        let fits = match unicode::group(ch)? {
            Group::Start => true,
            Group::Continue => index > 0 || ch == '_',
            _ => ch == '$',
        };
        if !fits {
            return Ok(false);
        }
    }
    Ok(!text.is_empty() && RESERVED_WORDS.binary_search(&text).is_err())
}

fn choose_quote(text: &str, style: Style) -> char {
    let count = |quote| text.bytes().filter(|&byte| byte == quote).count();
    let single = match style {
        Style::AlwaysDouble => false,
        Style::AlwaysSingle => true,
        Style::PreferDouble => count(b'"') > count(b'\''),
        Style::PreferSingle => count(b'"') >= count(b'\''),
    };
    if single { '\'' } else { '"' }
}

/// Write everything up to the next character that needs a backslash, and take that character.
fn write_plain(out: &mut Text, rest: &mut &str, quote: char, ensure_ascii: bool) -> Option<char> {
    let is_plain = |ch: char| match ch {
        '\\' | '\0'..='\x1f' => false,
        ' '..='\x7f' => ch != quote,
        _ => !ensure_ascii && !matches!(ch, '\u{2028}' | '\u{2029}'),
    };
    let text = *rest;
    let mut end = text
        .bytes()
        .take_while(|&byte| byte < 0x80 && is_plain(byte.into()))
        .count();
    let mut chars = text.get(end..)?.chars();
    let special = chars.by_ref().find(|&ch| {
        let plain = is_plain(ch);
        end += if plain { ch.len_utf8() } else { 0 };
        !plain
    });
    out.push_str(text.get(..end)?);
    *rest = chars.as_str();
    special
}

fn write_escaped(out: &mut Text, ch: char) {
    out.push_char('\\');
    match ch {
        '\\' | '\'' | '"' => out.push_char(ch),
        '\n' => out.push_char('n'),
        '\r' => out.push_char('r'),
        '\t' => out.push_char('t'),
        '\x08' => out.push_char('b'),
        '\x0c' => out.push_char('f'),
        '\x0b' => out.push_char('v'),
        '\0' => out.push_char('0'),
        _ => write_codes(out, ch),
    }
}

/// Write `uXXXX`, or `uXXXX\\uXXXX` for a character that needs two.
fn write_codes(out: &mut Text, ch: char) {
    for (index, unit) in ch.encode_utf16(&mut [0; 2]).iter().enumerate() {
        out.push_str(if index == 0 { "u" } else { "\\u" });
        for shift in [12, 8, 4, 0] {
            out.push_char(char::from_digit(u32::from(unit >> shift & 15), 16).unwrap_or('0'));
        }
    }
}
