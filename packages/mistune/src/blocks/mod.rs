//! The block parser, `block_parser.py`.

mod definitions;
mod html;
mod list;
mod notes;
mod quote;
mod scan;
mod table;

pub use notes::key_end;

use std::sync::Arc;

use pyo3::prelude::*;

use crate::chars::{is_digit, is_space};
use crate::env::{BlankLines, Env, Key, Reference};
use crate::interrupt::Watch;
use crate::links::{href, title};
use crate::plan::{Plan, Used};
use crate::shared::Shared;
use crate::text::{
    after, byte_at, char_at, expand_leading_tab, is_filled, line_end, part, run, trim_lines,
    unescape_char, unikey,
};
use crate::token::{Attrs, Body, Kind, Token};
use crate::url::escape_url;
use scan::{Found, Scan, find_blank, is_code_line};

/// The rules for blocks that Rust knows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rule {
    BlankLine,
    AtxHeading,
    SetextHeading,
    FencedCode,
    IndentCode,
    ThematicBreak,
    RefLink,
    BlockQuote,
    List,
    BlockHtml,
    RawHtml,
    Table,
    NpTable,
    DefList,
    RefFootnote,
    RefAbbr,
    BlockMath,
}

/// Why a conversion has to stop.
#[derive(Debug)]
pub enum Stop {
    /// The original code has to do it.
    Decline,
    /// Somebody has pressed Ctrl+C, or a Python function has raised an error.
    Raised(PyErr),
}

impl From<PyErr> for Stop {
    fn from(error: PyErr) -> Self {
        Self::Raised(error)
    }
}

/// How many blocks may be inside each other before the original code takes over.
const MOST_LEVELS: usize = 64;

/// A text and what has been found in it, `BlockState`.
#[derive(Debug)]
pub struct State<'s> {
    pub src: &'s str,
    pub tokens: Vec<Token>,
    pub cursor: usize,
    depth: usize,
    lazy_lines: Vec<usize>,
    blank_lines: Option<Arc<BlankLines>>,
    is_main: bool,
}

impl<'s> State<'s> {
    pub fn new(src: &'s str) -> Self {
        Self {
            src,
            tokens: Vec::new(),
            cursor: 0,
            depth: 0,
            lazy_lines: Vec::new(),
            blank_lines: None,
            is_main: false,
        }
    }

    /// The state of the whole document.
    pub fn main(src: &'s str) -> Self {
        Self {
            is_main: true,
            ..Self::new(src)
        }
    }

    fn child<'c>(&self, src: &'c str) -> State<'c> {
        State {
            depth: self.depth + 1,
            ..State::new(src)
        }
    }

    fn line(&self) -> &'s str {
        part(self.src, self.cursor..self.line_end())
    }

    fn line_end(&self) -> usize {
        line_end(self.src, self.cursor)
    }

    fn last_paragraph(&mut self) -> Option<&mut String> {
        match self.tokens.last_mut() {
            Some(Token {
                kind: Kind::Paragraph,
                body: Body::Text(text),
                ..
            }) => Some(text),
            _ => None,
        }
    }

    fn add_paragraph(&mut self, text: &str) {
        match self.last_paragraph() {
            Some(paragraph) => paragraph.push_str(text),
            None => self.tokens.push(Token::text(Kind::Paragraph, text)),
        }
    }

    /// Adds the current line to a paragraph before it, and gives the end of the line.
    fn append_paragraph(&mut self) -> Option<usize> {
        let line = self.line();
        self.last_paragraph()?.push_str(line);
        Some(self.line_end())
    }

    /// Inserts a token before the last one.
    fn prepend(&mut self, token: Token) {
        let index = self.tokens.len().saturating_sub(1);
        self.tokens.insert(index, token);
    }

    /// The start of the next blank lines, `_find_next_blank_line`.
    fn next_blank_line(&mut self, pos: usize, env: &mut Env) -> Option<usize> {
        let lines = self.blank_lines.get_or_insert_with(|| {
            Arc::new(BlankLines {
                src: (env.is_wanted && !self.is_main).then(|| self.src.to_owned()),
                starts: blank_lines(self.src),
            })
        });
        env.add_key(Key::BlankLines);
        env.blank_lines = Some(Arc::clone(lines));
        let starts = &lines.starts;
        let index = starts.partition_point(|&start| start < pos);
        starts.get(index).copied()
    }
}

fn blank_lines(src: &str) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut pos = 0;
    while let Some((start, end)) = find_blank(src, pos) {
        starts.push(start);
        pos = end;
    }
    starts
}

/// Finds blocks in texts.
#[derive(Debug)]
pub struct Parser<'p> {
    pub plan: &'p Plan,
    pub env: &'p mut Env,
    level: usize,
    watch: Watch,
}

impl<'p> Parser<'p> {
    pub fn new(plan: &'p Plan, env: &'p mut Env) -> Self {
        Self {
            plan,
            env,
            level: 0,
            watch: Watch::default(),
        }
    }

    /// `BlockParser.parse`.
    pub fn parse(&mut self, state: &mut State<'_>, rules: &[Rule]) -> Result<(), Stop> {
        if self.level == MOST_LEVELS {
            return Err(Stop::Decline);
        }
        self.level += 1;
        let mut scan = Scan::new(rules);
        while state.cursor < state.src.len() {
            self.watch.step()?;
            self.step(state, &mut scan)?;
        }
        self.level -= 1;
        Ok(())
    }

    /// `apply` for a block that ends another one, which it may do for the next one again.
    fn apply_after(&mut self, found: Found, state: &mut State<'_>) -> Result<Option<usize>, Stop> {
        if self.level == MOST_LEVELS {
            return Err(Stop::Decline);
        }
        self.level += 1;
        let end = self.apply(found, state)?;
        self.level -= 1;
        Ok(end)
    }

    fn step(&mut self, state: &mut State<'_>, scan: &mut Scan<'_>) -> Result<(), Stop> {
        let src = state.src;
        if scan.rules.contains(&Rule::IndentCode) && is_code_line(src, state.cursor) {
            state.cursor = indent_code(state);
            return Ok(());
        }
        let mut found = scan.at(src, state.cursor);
        if found.is_none() {
            if starts_plainly(src, state.cursor) {
                let end = plain_end(state, scan);
                state.add_paragraph(part(src, state.cursor..end));
                state.cursor = end;
                return Ok(());
            }
            let mut pos = state.cursor;
            while found.is_none() && pos < src.len() {
                pos = line_end(src, pos);
                found = scan.at(src, pos);
            }
            state.add_paragraph(part(src, state.cursor..pos));
            state.cursor = pos;
        }
        let Some(found) = found else {
            return Ok(());
        };
        state.cursor = match self.apply(found, state)? {
            Some(end) => end,
            None => {
                state.add_paragraph(state.line());
                state.line_end()
            }
        };
        Ok(())
    }

    /// `Parser.parse_method`: adds what was found at the cursor, and gives the index after it.
    fn apply(&mut self, found: Found, state: &mut State<'_>) -> Result<Option<usize>, Stop> {
        let src = state.src;
        let end = match found {
            Found::Blank { end } => {
                let mut token = Token::new(Kind::BlankLine);
                if state.cursor == 0 {
                    token.attrs = Attrs::Newlines(part(src, 0..end).matches('\n').count());
                }
                state.tokens.push(token);
                end
            }
            Found::Break { end } => {
                state.tokens.push(Token::new(Kind::ThematicBreak));
                end + 1
            }
            Found::Indent => return state.append_paragraph().ok_or(Stop::Decline).map(Some),
            Found::Fence(fence) => return Ok(fenced_code(state, &fence)),
            Found::Atx { level, text, end } => {
                state.tokens.push(atx_heading(level, part(src, text)));
                end + 1
            }
            Found::Setext { is_first, end } => return self.setext(state, is_first, end),
            Found::Reference { label, end } => return Ok(self.reference(state, label, end)),
            Found::Quote if self.plan.has_spoiler => return self.spoiler(state).map(Some),
            Found::Quote => return self.quote(state).map(Some),
            Found::List(marker) => return self.list(state, marker).map(Some),
            Found::Html { marker, end } => {
                return Ok(html::raw_html(state, part(src, marker), end));
            }
            Found::Table { end } => return Ok(table::table(state, end)),
            Found::NpTable { end } => return Ok(table::np_table(state, end)),
            Found::Definition => return self.definitions(state),
            Found::Footnote { key, text, end } => {
                notes::footnote(self.env, part(src, key), part(src, text));
                end
            }
            Found::Abbreviation { key, text, end } => {
                notes::abbreviation(self.env, part(src, key), part(src, text));
                state.tokens.push(Token::new(Kind::BlankLine));
                end + 1
            }
            Found::Math { text, end } => {
                state
                    .tokens
                    .push(Token::raw(Kind::BlockMath, part(src, text)));
                end
            }
        };
        Ok(Some(end))
    }

    fn setext(
        &mut self,
        state: &mut State<'_>,
        is_first: bool,
        end: usize,
    ) -> Result<Option<usize>, Stop> {
        if state.lazy_lines.binary_search(&state.cursor).is_ok() {
            return Ok(None);
        }
        if state.last_paragraph().is_some() {
            if let Some(token) = state.tokens.last_mut() {
                token.kind = Kind::Heading;
                token.attrs = Attrs::Heading {
                    level: if is_first { 1 } else { 2 },
                    is_setext: true,
                    id: None,
                };
            }
            return Ok(Some(end + 1));
        }
        self.plan.mark(Used::Setext);
        match Scan::new(&[Rule::ThematicBreak, Rule::List]).at(state.src, state.cursor) {
            Some(found) => self.apply(found, state),
            None => Ok(None),
        }
    }

    /// `BlockParser.parse_ref_link`.
    fn reference(
        &mut self,
        state: &mut State<'_>,
        label: std::ops::Range<usize>,
        end: usize,
    ) -> Option<usize> {
        if let Some(end) = state.append_paragraph() {
            return Some(end);
        }
        let src = state.src;
        let label = part(src, label);
        let key = unikey(label);
        if key.is_empty() {
            return None;
        }
        let (range, href_end) = href(src, end, true, self.plan.max_block_level)?;
        let most = state.next_blank_line(href_end, self.env);
        let title = title(src, href_end, most.unwrap_or(src.len()))
            .and_then(|(title, end)| Some((title, blank_to_line(src, end)?)));
        let (title, end) = match title {
            Some((title, end)) => (Some(title), end),
            None => (None, blank_to_line(src, href_end)?),
        };
        if self.env.references.get(&key).is_none() {
            let reference = Reference {
                url: Shared::new(escape_url(&unescape_char(part(src, range)))),
                label: label.to_owned(),
                title: title.filter(|title| !title.is_empty()).map(Shared::new),
            };
            self.env.references.set(key, Arc::new(reference));
        }
        Some(end)
    }
}

/// The end of the line if there are only blanks up to it.
fn blank_to_line(src: &str, start: usize) -> Option<usize> {
    let end = start + run(src, start, |byte| matches!(byte, b' ' | b'\t'));
    (byte_at(src, end) == Some(b'\n')).then_some(end + 1)
}

fn starts_plainly(src: &str, pos: usize) -> bool {
    char_at(src, pos).is_some_and(|letter| {
        !is_space(letter) && !is_digit(letter) && !letter.is_ascii_punctuation()
    })
}

/// The end of a paragraph that starts with a letter.
fn plain_end(state: &State<'_>, scan: &mut Scan<'_>) -> usize {
    let src = state.src;
    let mut pos = line_end(src, state.cursor);
    while pos < src.len() && scan.at(src, pos).is_none() {
        let end = line_end(src, pos);
        if !is_filled(part(src, pos..end)) {
            break;
        }
        pos = end;
    }
    pos
}

fn atx_heading(level: usize, text: &str) -> Token {
    let is_blank = |letter: char| matches!(letter, ' ' | '\t'..='\r');
    let mut text = text.trim_matches(is_blank);
    let kept = text.trim_end_matches(is_space).trim_end_matches('#');
    let rest = after(text, kept.len());
    if rest.starts_with('#') && (kept.is_empty() || kept.ends_with(is_space)) {
        text = kept.trim_end_matches(is_space);
    }
    Token::text(Kind::Heading, text).with(Attrs::Heading {
        level,
        is_setext: false,
        id: None,
    })
}

fn indent_code(state: &mut State<'_>) -> usize {
    if let Some(end) = state.append_paragraph() {
        return end;
    }
    let src = state.src;
    let mut end = state.line_end();
    while end < src.len() {
        let next = line_end(src, end);
        if !is_code_line(src, end) && is_filled(part(src, end..next)) {
            break;
        }
        end = next;
    }
    let code = expand_leading_tab(part(src, state.cursor..end), 4);
    let code = trim_lines(&code, 4);
    let token = Token::raw(Kind::BlockCode, code.trim_matches('\n'));
    state.tokens.push(token.with(Attrs::Code {
        fence: None,
        info: None,
    }));
    end
}

fn fenced_code(state: &mut State<'_>, fence: &scan::Fence) -> Option<usize> {
    let src = state.src;
    let info = part(src, fence.info.clone());
    if fence.marker == b'`' && info.contains('`') {
        return None;
    }
    let start = (fence.end + 1).min(src.len());
    let (close, end) = scan::fence_end(src, start, fence).unwrap_or((src.len(), src.len()));
    let code = part(src, start..close);
    let code = if fence.indent > 0 {
        trim_lines(code, fence.indent)
    } else {
        code.to_owned()
    };
    let info = unescape_char(info);
    state
        .tokens
        .push(Token::raw(Kind::BlockCode, code).with(Attrs::Code {
            fence: Some((fence.marker as char, fence.length)),
            info: (!info.is_empty()).then(|| crate::text::strip(&info).to_owned()),
        }));
    Some(end)
}
