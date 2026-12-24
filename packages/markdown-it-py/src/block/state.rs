//! `StateBlock`: where the lines are and how far they are indented.

use crate::chars::{byte, cut, is_space};
use crate::config::Context;
use crate::token::Token;

#[derive(Clone, Copy, Default)]
pub struct Line {
    /// `bMarks`
    pub begin: usize,
    /// `eMarks`
    pub end: usize,
    /// `tShift`
    pub shift: usize,
    /// `sCount`
    pub indent: i64,
    /// `bsCount`
    pub offset: i64,
}

impl Line {
    /// Where the text of the line starts.
    pub fn text_start(self) -> usize {
        self.begin + self.shift
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Parent {
    Root,
    Blockquote,
    List,
    Paragraph,
    Reference,
    Table,
}

pub struct State<'s, 'c> {
    pub src: &'s str,
    pub context: &'s mut Context<'c>,
    pub tokens: Vec<Token>,
    lines: Vec<Line>,
    pub blk_indent: i64,
    pub line: usize,
    pub line_max: usize,
    pub tight: bool,
    pub list_indent: i64,
    pub parent: Parent,
    pub level: i64,
}

fn find_lines(src: &str) -> Vec<Line> {
    let length = src.len();
    let mut lines = Vec::new();
    let mut start = 0;
    while start < length {
        let end = cut(src, start, length)
            .find('\n')
            .map_or(length, |found| start + found);
        let (mut pos, mut indent) = (start, 0);
        while pos < end && is_space(byte(src, pos)) {
            indent += if byte(src, pos) == b'\t' {
                4 - indent % 4
            } else {
                1
            };
            pos += 1;
        }
        if pos == length {
            break;
        }
        lines.push(Line {
            begin: start,
            end,
            shift: pos - start,
            indent,
            offset: 0,
        });
        start = if end < length { end + 1 } else { length };
    }
    lines.push(Line {
        begin: length,
        end: length,
        ..Line::default()
    });
    lines
}

impl<'s, 'c> State<'s, 'c> {
    pub fn new(src: &'s str, context: &'s mut Context<'c>) -> Self {
        let lines = find_lines(src);
        State {
            src,
            context,
            tokens: Vec::new(),
            line_max: lines.len() - 1,
            lines,
            blk_indent: 0,
            line: 0,
            tight: false,
            list_indent: -1,
            parent: Parent::Root,
            level: 0,
        }
    }

    pub fn line_info(&self, line: usize) -> Line {
        self.lines.get(line).copied().unwrap_or_default()
    }

    pub fn set_line(&mut self, line: usize, info: Line) {
        if let Some(found) = self.lines.get_mut(line) {
            *found = info;
        }
    }

    pub fn push(&mut self, mut token: Token) {
        token.block = true;
        if token.nesting < 0 {
            self.level -= 1;
        }
        token.level = self.level;
        if token.nesting > 0 {
            self.level += 1;
        }
        self.tokens.push(token);
    }

    pub fn is_empty(&self, line: usize) -> bool {
        let info = self.line_info(line);
        info.text_start() >= info.end
    }

    pub fn skip_empty_lines(&self, mut from: usize) -> usize {
        while from < self.line_max && self.is_empty(from) {
            from += 1;
        }
        from
    }

    pub fn is_code_block(&self, line: usize) -> bool {
        self.context.config.block & 2 != 0 && self.line_info(line).indent - self.blk_indent >= 4
    }

    fn add_line(&self, out: &mut String, line: usize, indent: i64, keep_end: bool) {
        let info = self.line_info(line);
        let last = (info.end + usize::from(keep_end)).min(self.src.len());
        let (mut first, mut found) = (info.begin, 0);
        while first < last && found < indent {
            let value = byte(self.src, first);
            if value == b'\t' {
                found += 4 - (found + info.offset).rem_euclid(4);
            } else if value == b' ' || first - info.begin < info.shift {
                found += 1;
            } else {
                break;
            }
            first += 1;
        }
        for _ in indent..found {
            out.push(' ');
        }
        out.push_str(cut(self.src, first, last));
    }

    /// `getLines`
    pub fn get_lines(&self, begin: usize, end: usize, indent: i64, keep_last: bool) -> String {
        let mut out = String::new();
        for line in begin..end {
            self.add_line(&mut out, line, indent, line + 1 < end || keep_last);
        }
        out
    }
}
