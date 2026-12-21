//! Cuts SQL into tokens, following the rules in `keywords.SQL_REGEX`.

mod number;
mod phrase;
mod quoted;
mod source;

use quoted::Spans;
use source::Source;

use crate::chars::{is_decimal, is_letter, is_lookalike, is_space, is_word};
use crate::kind::Kind;
use crate::lexicon::Lexicon;
use crate::stop::Stop;
use crate::word::Word;

/// One token. The positions are byte offsets in the text.
#[derive(Clone, Copy, Debug)]
pub struct Token {
    /// Where the token starts.
    pub start: usize,
    /// Where the token ends.
    pub end: usize,
    /// The token type.
    pub kind: Kind,
    /// The word that the token holds, if it is a known one.
    pub word: Word,
}

/// Cut a text into tokens.
pub fn lex(text: &str, lexicon: &Lexicon) -> Result<Vec<Token>, Stop> {
    let mut lexer = Lexer {
        source: Source(text),
        spans: Spans::default(),
        lexicon,
    };
    let mut tokens = Vec::with_capacity(text.len() / 4);
    let mut start = 0;
    while let Some(ch) = lexer.source.at(start) {
        let (end, kind) = lexer.token(start, ch)?;
        let word = if is_word(ch) {
            Word::of(lexer.source.slice(start, end))
        } else {
            Word::Other
        };
        tokens.push(Token {
            start,
            end,
            kind,
            word,
        });
        start = end;
    }
    Ok(tokens)
}

struct Lexer<'a> {
    source: Source<'a>,
    spans: Spans<'a>,
    lexicon: &'a Lexicon,
}

impl Lexer<'_> {
    fn token(&mut self, pos: usize, ch: char) -> Result<(usize, Kind), Stop> {
        let source = self.source;
        let next = source.byte(pos + 1);
        let found = match ch {
            '\r' if next == Some(b'\n') => Some((pos + 2, Kind::Newline)),
            '\r' | '\n' => Some((pos + 1, Kind::Newline)),
            _ if is_space(ch) => Some((pos + ch.len_utf8(), Kind::Whitespace)),
            '-' if next == Some(b'-') => Some(line_comment(source, pos)),
            '#' if next == Some(b' ') => Some(line_comment(source, pos)),
            '-' | '.' => number::number(source, pos),
            '/' => self.spans.comment(source, pos),
            '$' => self
                .spans
                .dollar(source, pos)
                .map(|end| (end, Kind::Literal)),
            ':' if next == Some(b'=') => Some((pos + 2, Kind::Assignment)),
            ':' if next == Some(b':') => Some((pos + 2, Kind::Punctuation)),
            '*' => Some((pos + 1, Kind::Wildcard)),
            '?' => Some((pos + 1, Kind::Placeholder)),
            '`' => quoted::ticks(source, pos, "`").map(|end| (end, Kind::Name)),
            '´' => quoted::ticks(source, pos, "´").map(|end| (end, Kind::Name)),
            '\'' => quoted::string(source, pos, b'\'').map(|end| (end, Kind::Single)),
            '"' => quoted::string(source, pos, b'"').map(|end| (end, Kind::Symbol)),
            '[' => quoted::brackets(source, pos).map(|end| (end, Kind::Name)),
            '%' => python_placeholder(source, pos).map(|end| (end, Kind::Placeholder)),
            '\\' => word_after(source, pos + 1).map(|end| (end, Kind::Command)),
            '@' | '#' => prefixed_name(source, pos).map(|end| (end, Kind::Name)),
            '×' => sign_name(source, pos).map(|end| (end, Kind::Name)),
            _ if is_word(ch) => return self.word(pos, ch),
            _ => None,
        };
        Ok(found
            .or_else(|| placeholder(source, pos, ch))
            .unwrap_or_else(|| symbol(source, pos, ch)))
    }

    fn word(&self, pos: usize, ch: char) -> Result<(usize, Kind), Stop> {
        let source = self.source;
        if is_letter(ch) {
            let end = source.run(pos, is_word);
            let word = source.slice(pos, end);
            if word.contains(is_lookalike) && has_rule(word) {
                return Err(Stop::Decline);
            }
            if is_plain_keyword(word) {
                return Ok((end, Kind::Keyword));
            }
            if is_name(source, pos, end) {
                return Ok((end, Kind::Name));
            }
            if let Some((end, kind)) = phrase::phrase(source, word, end) {
                return checked(source.slice(pos, end), end, kind);
            }
        } else if is_decimal(ch)
            && let Some(found) = number::number(source, pos)
        {
            return Ok(found);
        }
        let end = source.run(pos, |ch| is_word(ch) || matches!(ch, '$' | '#'));
        let word = source.slice(pos, end);
        checked(word, end, self.lexicon.find(word))
    }
}

/// Later steps only know keywords in ASCII.
fn checked(word: &str, end: usize, kind: Kind) -> Result<(usize, Kind), Stop> {
    if kind.is_keyword() && !word.is_ascii() {
        return Err(Stop::Decline);
    }
    Ok((end, kind))
}

/// Whether a word would be part of a rule if it had normal letters, such as `joın`. The original accepts those too.
fn has_rule(word: &str) -> bool {
    const WORDS: [&str; 33] = [
        "AS",
        "ASC",
        "BINARY",
        "CASE",
        "CROSS",
        "DESC",
        "EXISTS",
        "FIRST",
        "IF",
        "ILIKE",
        "IN",
        "INLINE",
        "INNER",
        "JOIN",
        "KEY",
        "LAST",
        "LIKE",
        "NULLS",
        "PARSE_URL_TUPLE",
        "POSEXPLODE",
        "PRECISION",
        "PRIMARY",
        "RIGHT",
        "RLIKE",
        "STACK",
        "STRAIGHT",
        "TIME",
        "UNION",
        "USING",
        "VALUES",
        "VIEW",
        "WHILE",
        "WITH",
    ];
    let normal = |ch| match ch {
        '\u{130}' | '\u{131}' => 'I',
        '\u{17f}' => 'S',
        '\u{212a}' => 'K',
        _ => ch.to_ascii_uppercase(),
    };
    WORDS.contains(&word.chars().map(normal).collect::<String>().as_str())
}

fn is_plain_keyword(word: &str) -> bool {
    ["CASE", "IN", "VALUES", "USING", "FROM", "AS"]
        .iter()
        .any(|keyword| keyword.eq_ignore_ascii_case(word))
}

/// Whether a word is a name because of what is next to it: a period or an opening parenthesis.
fn is_name(source: Source<'_>, start: usize, end: usize) -> bool {
    let dot = source.run(end, is_space);
    source.byte(dot) == Some(b'.') && !source.at(dot + 1).is_some_and(is_decimal)
        || source.before(start) == Some('.')
        || source.byte(end) == Some(b'(')
}

/// A name that starts with `×`, which is between `À` and `Ü` although it is not a letter.
fn sign_name(source: Source<'_>, pos: usize) -> Option<usize> {
    let end = source.run(source.after(pos), is_word);
    is_name(source, pos, end).then_some(end)
}

fn line_comment(source: Source<'_>, pos: usize) -> (usize, Kind) {
    let kind = if source.byte(pos + 2) == Some(b'+') {
        Kind::LineHint
    } else {
        Kind::LineComment
    };
    let end = source.run(pos, |ch| !matches!(ch, '\r' | '\n'));
    let end = match (source.byte(end), source.byte(end + 1)) {
        (Some(b'\r'), Some(b'\n')) => end + 2,
        (Some(_), _) => end + 1,
        (None, _) => end,
    };
    (end, kind)
}

fn word_after(source: Source<'_>, start: usize) -> Option<usize> {
    let end = source.run(start, is_word);
    (end > start).then_some(end)
}

/// `%s` or `%(name)s`
fn python_placeholder(source: Source<'_>, pos: usize) -> Option<usize> {
    let mut end = pos + 1;
    if source.byte(end) == Some(b'(') {
        end = word_after(source, end + 1).filter(|&end| source.byte(end) == Some(b')'))? + 1;
    }
    let last = source.at(end)?;
    matches!(last, 's' | 'S' | '\u{17f}').then_some(end + last.len_utf8())
}

/// `@name`, `##name` or `#name`
fn prefixed_name(source: Source<'_>, pos: usize) -> Option<usize> {
    let start = pos + if source.starts(pos, "##") { 2 } else { 1 };
    source.at(start).filter(|&ch| is_letter(ch))?;
    word_after(source, source.after(start))
}

/// `$name` or `:name`
fn placeholder(source: Source<'_>, pos: usize, ch: char) -> Option<(usize, Kind)> {
    if !matches!(ch, '$' | ':') || source.before(pos).is_some_and(is_word) {
        return None;
    }
    word_after(source, pos + 1).map(|end| (end, Kind::Placeholder))
}

fn symbol(source: Source<'_>, pos: usize, ch: char) -> (usize, Kind) {
    let is_comparison = |ch| matches!(ch, '<' | '>' | '=' | '~' | '!');
    let is_operator = |ch| "+/@#%^&|-".contains(ch);
    let json = ["->>", "->", "#>>", "#>", "@>", "<@", "-", "#-"];
    if matches!(ch, ';' | ':' | '(' | ')' | '[' | ']' | ',' | '.') {
        return (pos + 1, Kind::Punctuation);
    }
    if let Some(operator) = json.iter().find(|operator| source.starts(pos, operator)) {
        return (pos + operator.len(), Kind::Operator);
    }
    if is_comparison(ch) {
        return (source.run(pos, is_comparison), Kind::Comparison);
    }
    if is_operator(ch) {
        return (source.run(pos, is_operator), Kind::Operator);
    }
    (source.after(pos), Kind::Error)
}
