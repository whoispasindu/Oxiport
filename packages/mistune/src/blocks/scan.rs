//! What the regular expressions for blocks match.

use std::ops::Range;

use super::Rule;
use super::html::html_marker;
use super::notes::{abbreviation_at, footnote_at};
use crate::chars::{is_decimal, is_space};
use crate::links::label_end;
use crate::text::{after, byte_at, char_at, find, line_end, part, run};

/// The start of a fenced code block.
#[derive(Debug)]
pub struct Fence {
    pub indent: usize,
    pub marker: u8,
    pub length: usize,
    pub info: Range<usize>,
    pub end: usize,
}

/// The start of a list item.
#[derive(Clone, Debug)]
pub struct Marker {
    pub indent: usize,
    pub marker: Range<usize>,
    pub text: Range<usize>,
}

/// A rule that matches, with its groups. `end` is where the expression ends.
#[derive(Debug)]
pub enum Found {
    Blank {
        end: usize,
    },
    Break {
        end: usize,
    },
    Indent,
    Fence(Fence),
    Atx {
        level: usize,
        text: Range<usize>,
        end: usize,
    },
    Setext {
        is_first: bool,
        end: usize,
    },
    Reference {
        label: Range<usize>,
        end: usize,
    },
    Quote,
    List(Marker),
    Html {
        marker: Range<usize>,
        end: usize,
    },
    Table {
        end: usize,
    },
    NpTable {
        end: usize,
    },
    Definition,
    Footnote {
        key: Range<usize>,
        text: Range<usize>,
        end: usize,
    },
    Abbreviation {
        key: Range<usize>,
        text: Range<usize>,
        end: usize,
    },
    Math {
        text: Range<usize>,
        end: usize,
    },
}

fn is_blank(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t')
}

/// Some rules in their order, and what has been learned about a text.
#[derive(Debug)]
pub struct Scan<'r> {
    pub rules: &'r [Rule],
    /// How many spaces may come first.
    indent: usize,
    /// Where the last search for the end of a formula began, and what it found.
    math: Option<(usize, Option<Range<usize>>)>,
}

/// One line of a text. `end` is the index of its line break.
struct Line<'s> {
    src: &'s str,
    start: usize,
    indent: usize,
    /// The first byte that is no space, or 0.
    first: u8,
    end: usize,
}

impl<'r> Scan<'r> {
    pub fn new(rules: &'r [Rule]) -> Self {
        Self::indented(rules, 3)
    }

    pub fn indented(rules: &'r [Rule], indent: usize) -> Self {
        Self {
            rules,
            indent,
            math: None,
        }
    }

    /// The first rule that matches at an index.
    pub fn at(&mut self, src: &str, start: usize) -> Option<Found> {
        if start >= src.len() || (start > 0 && byte_at(src, start - 1) != Some(b'\n')) {
            return None;
        }
        let indent = run(src, start, |byte| byte == b' ');
        let line = Line {
            src,
            start,
            indent,
            first: byte_at(src, start + indent).unwrap_or_default(),
            end: find(src, "\n", start).unwrap_or(src.len()),
        };
        let rules = self.rules;
        rules.iter().find_map(|&rule| self.rule(rule, &line))
    }

    fn rule(&mut self, rule: Rule, line: &Line<'_>) -> Option<Found> {
        match rule {
            Rule::BlankLine => {
                let (_, end) = blank_at(line.src, line.start)?;
                return Some(Found::Blank { end });
            }
            Rule::IndentCode => {
                return is_code_line(line.src, line.start).then_some(Found::Indent);
            }
            Rule::RefFootnote => return footnote_at(line.src, line.start, line.indent),
            _ if line.indent > self.indent => return None,
            _ => {}
        }
        let pos = line.start + line.indent;
        match (rule, line.first) {
            (Rule::FencedCode, b'`' | b'~') => fence(line, pos).map(Found::Fence),
            (Rule::AtxHeading, b'#') => atx(line, pos),
            (Rule::SetextHeading, b'=' | b'-') => setext(line, pos),
            (Rule::ThematicBreak, b'-' | b'_' | b'*') => is_break(line, pos),
            (Rule::BlockQuote, b'>') => Some(Found::Quote),
            (Rule::List, _) => list_marker(line, pos).map(Found::List),
            (Rule::RefLink, b'[') => {
                let end = label_end(line.src, pos + 1, false)?;
                (byte_at(line.src, end + 1) == Some(b':')).then_some(Found::Reference {
                    label: pos + 1..end,
                    end: end + 2,
                })
            }
            (Rule::BlockHtml, b'<') => html_marker(line.src, pos, true),
            (Rule::RawHtml, b'<') => html_marker(line.src, pos, false),
            (Rule::Table, b'|') => table(line, pos),
            (Rule::NpTable, _) => np_table(line, pos),
            (Rule::DefList, b':') => byte_at(line.src, pos + 1)
                .is_some_and(is_blank)
                .then_some(Found::Definition),
            (Rule::RefAbbr, b'*') => abbreviation_at(line.src, pos),
            (Rule::BlockMath, b'$') => self.math(line, pos),
            _ => None,
        }
    }

    fn math(&mut self, line: &Line<'_>, pos: usize) -> Option<Found> {
        let src = line.src;
        if !after(src, pos).starts_with("$$") {
            return None;
        }
        let text = part(src, pos + 2..line.end).trim_end_matches([' ', '\t']);
        if let Some(text) = text.strip_suffix("$$") {
            return Some(Found::Math {
                text: pos + 2..pos + 2 + text.len(),
                end: line_end(src, pos),
            });
        }
        if !text.is_empty() || line.end == src.len() {
            return None;
        }
        let start = line.end + 1;
        let close = match &self.math {
            Some((from, None)) if *from <= start => None,
            Some((from, Some(close))) if *from <= start && start <= close.start => {
                Some(close.clone())
            }
            _ => {
                let close = math_end(src, start);
                self.math = Some((start, close.clone()));
                close
            }
        }?;
        Some(Found::Math {
            text: start..close.start,
            end: close.end,
        })
    }
}

/// The line that ends a formula, with the line break before it.
fn math_end(src: &str, start: usize) -> Option<Range<usize>> {
    let mut from = start;
    while let Some(place) = find(src, "\n$$", from) {
        let end = place + 3 + run(src, place + 3, is_blank);
        match byte_at(src, end) {
            Some(b'\n') => return Some(place..end + 1),
            None => return Some(place..end),
            _ => from = place + 1,
        }
    }
    None
}

/// Blank lines that start at an index, `(^[ \t\v\f]*\n)+`.
fn blank_at(src: &str, start: usize) -> Option<(usize, usize)> {
    let mut end = start;
    loop {
        let next = end + run(src, end, |byte| matches!(byte, b' ' | b'\t' | 11 | 12));
        if byte_at(src, next) != Some(b'\n') {
            break;
        }
        end = next + 1;
    }
    (end > start).then_some((start, end))
}

/// The next blank lines from an index on, which must be the start of a line.
pub fn find_blank(src: &str, start: usize) -> Option<(usize, usize)> {
    let mut pos = start;
    while pos < src.len() {
        if let Some(found) = blank_at(src, pos) {
            return Some(found);
        }
        pos = line_end(src, pos);
    }
    None
}

/// `_is_indent_code_line`.
pub fn is_code_line(src: &str, start: usize) -> bool {
    let indent = run(src, start, |byte| byte == b' ');
    let has_more = |index: usize| byte_at(src, index).is_some_and(|byte| byte != b'\n');
    if indent >= 4 && has_more(start + 4) {
        return true;
    }
    byte_at(src, start + indent) == Some(b'\t') && has_more(start + indent + 1)
}

fn fence(line: &Line<'_>, pos: usize) -> Option<Fence> {
    let length = run(line.src, pos, |byte| byte == line.first);
    let info = pos + length + run(line.src, pos + length, is_blank);
    (length >= 3).then_some(Fence {
        indent: line.indent,
        marker: line.first,
        length,
        info: info..line.end,
        end: line.end,
    })
}

/// The line that closes a fence: its start, and the index after it.
pub fn fence_end(src: &str, start: usize, fence: &Fence) -> Option<(usize, usize)> {
    let mut pos = start;
    while pos < src.len() {
        let next = line_end(src, pos);
        let indent = run(src, pos, |byte| byte == b' ');
        let length = run(src, pos + indent, |byte| byte == fence.marker);
        if indent <= 3 && length >= fence.length {
            let end = pos + indent + length;
            if part(src, end..next)
                .trim_end_matches('\n')
                .bytes()
                .all(is_blank)
            {
                return Some((pos, next));
            }
        }
        pos = next;
    }
    None
}

fn atx(line: &Line<'_>, pos: usize) -> Option<Found> {
    let level = run(line.src, pos, |byte| byte == b'#');
    let text = pos + level..line.end;
    let is_valid = level <= 6 && (text.is_empty() || is_blank(byte_at(line.src, text.start)?));
    is_valid.then_some(Found::Atx {
        level,
        text,
        end: line.end,
    })
}

fn setext(line: &Line<'_>, pos: usize) -> Option<Found> {
    let length = run(line.src, pos, |byte| matches!(byte, b'=' | b'-'));
    let end = pos + length + run(line.src, pos + length, is_blank);
    (end == line.end).then_some(Found::Setext {
        is_first: byte_at(line.src, pos + length - 1) == Some(b'='),
        end,
    })
}

fn is_break(line: &Line<'_>, pos: usize) -> Option<Found> {
    let mut count = 0;
    for byte in part(line.src, pos..line.end).bytes() {
        match byte {
            _ if byte == line.first => count += 1,
            b' ' | b'\t' => {}
            _ => return None,
        }
    }
    (count >= 3).then_some(Found::Break { end: line.end })
}

fn list_marker(line: &Line<'_>, pos: usize) -> Option<Marker> {
    let bullet = matches!(line.first, b'*' | b'+' | b'-').then_some(pos + 1);
    let end = bullet.or_else(|| number_end(line.src, pos))?;
    let is_valid = end == line.end || is_blank(byte_at(line.src, end)?);
    is_valid.then_some(Marker {
        indent: line.indent,
        marker: pos..end,
        text: end..line.end,
    })
}

/// The index after `\d{1,9}[.)]`.
pub fn number_end(src: &str, start: usize) -> Option<usize> {
    let mut letters = after(src, start).char_indices();
    let count = letters
        .by_ref()
        .take(9)
        .take_while(|&(_, letter)| is_decimal(letter));
    let last = count.last()?;
    let end = start + last.0 + last.1.len_utf8();
    matches!(byte_at(src, end), Some(b'.' | b')')).then_some(end + 1)
}

fn table(line: &Line<'_>, pos: usize) -> Option<Found> {
    let text = part(line.src, pos + 1..line.end).trim_end_matches([' ', '\t']);
    text.ends_with('|').then(|| Found::Table {
        end: line_end(line.src, line.end),
    })
}

fn np_table(line: &Line<'_>, pos: usize) -> Option<Found> {
    let first = char_at(line.src, pos).filter(|&letter| !is_space(letter))?;
    part(line.src, pos + first.len_utf8()..line.end)
        .contains('|')
        .then(|| Found::NpTable {
            end: line_end(line.src, line.end),
        })
}
