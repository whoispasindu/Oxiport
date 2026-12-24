//! Lists, `list_parser.py`.

use std::borrow::Cow;

use pyo3::prelude::*;

use super::quote::without;
use super::scan::{Found, Marker, Scan, number_end};
use super::{Parser, Rule, State, Stop};
use crate::plan::Used;
use crate::text::{after, before, byte_at, is_filled, part, run, strip_end};
use crate::token::{Attrs, Body, Kind, List, Token};

const BREAK_RULES: [Rule; 6] = [
    Rule::ThematicBreak,
    Rule::FencedCode,
    Rule::AtxHeading,
    Rule::BlockQuote,
    Rule::BlockHtml,
    Rule::List,
];

/// The start of an item: the columns before its text, and the text.
struct Item {
    width: usize,
    text: String,
}

/// What comes after the first line of an item.
#[derive(Default)]
struct Lines {
    src: String,
    next: Option<Item>,
    is_loose: bool,
    /// The end of the block that ended the list, and the place of its token.
    end: Option<(usize, usize)>,
}

/// What ends the lines of an item.
enum Break {
    Item(Item),
    Block(Found),
}

impl Item {
    fn new(src: &str, marker: &Marker) -> Self {
        Self {
            width: marker.indent + part(src, marker.marker.clone()).chars().count(),
            text: part(src, marker.text.clone()).to_owned(),
        }
    }
}

impl Parser<'_> {
    /// `parse_list`.
    pub(super) fn list(&mut self, state: &mut State<'_>, marker: Marker) -> Result<usize, Stop> {
        let src = state.src;
        let mut item = Item::new(src, &marker);
        if !is_filled(&item.text)
            && let Some(end) = state.append_paragraph()
        {
            return Ok(end);
        }
        let name = part(src, marker.marker.clone());
        let mut list = List {
            is_tight: true,
            bullet: name.chars().next_back().unwrap_or('-'),
            depth: state.depth,
            is_ordered: name.len() > 1,
            start: None,
        };
        if list.is_ordered {
            let start = number(before(name, name.len() - 1))?;
            if start != 1 {
                if let Some(end) = state.append_paragraph() {
                    return Ok(end);
                }
                list.start = Some(start);
            }
        }
        state.cursor = (marker.text.end + 1).min(src.len());
        let plan = self.plan;
        let trimmed;
        let rules = if state.depth >= plan.max_block_level - 1 {
            plan.mark(Used::DeepList);
            trimmed = without(&plan.list_rules, &[Rule::List, Rule::BlockQuote]);
            &trimmed
        } else {
            plan.mark(Used::List);
            &plan.list_rules
        };
        let mut items = Vec::new();
        let end = loop {
            let lines = self.item(state, &mut list, &mut items, item, rules)?;
            match lines.next {
                Some(next) => item = next,
                None => break lines.end,
            }
        };
        if list.is_tight {
            tighten(&mut items);
        }
        let token = Token::parent(Kind::List, items).with(Attrs::List(Box::new(list)));
        if let Some((end, index)) = end {
            state.tokens.insert(index.min(state.tokens.len()), token);
            return Ok(end);
        }
        state.tokens.push(token);
        Ok(state.cursor)
    }

    /// `_parse_list_item`.
    fn item(
        &mut self,
        state: &mut State<'_>,
        list: &mut List,
        items: &mut Vec<Token>,
        item: Item,
        rules: &[Rule],
    ) -> Result<Lines, Stop> {
        let (text, width) = first_line(&item);
        let limit = item.width.min(3);
        let mut lines = self.collect(state, list.bullet, limit, &text, width)?;
        if lines.is_loose {
            list.is_tight = false;
        }
        let src = item_source(text, &std::mem::take(&mut lines.src), width);
        let mut child = state.child(&src);
        self.parse(&mut child, rules)?;
        if list.is_tight && is_loose(&child.tokens) {
            list.is_tight = false;
        }
        items.push(Token::parent(Kind::ListItem, child.tokens));
        Ok(lines)
    }

    /// `_collect_list_item_lines`.
    fn collect(
        &mut self,
        state: &mut State<'_>,
        bullet: char,
        limit: usize,
        text: &str,
        width: usize,
    ) -> Result<Lines, Stop> {
        let mut lines = Lines::default();
        let mut is_after_blank = false;
        while state.cursor < state.src.len() {
            let raw = state.line();
            let next = state.cursor + raw.len();
            if is_blank(raw) {
                lines.src.push('\n');
                is_after_blank = true;
                state.cursor = next;
                continue;
            }
            if strip_indent(raw, width).is_some() {
                if is_after_blank && text.is_empty() && !is_filled(&lines.src) {
                    break;
                }
                lines.src.push_str(raw);
                is_after_blank = false;
                state.cursor = next;
                continue;
            }
            match find_break(state, bullet, limit, raw) {
                Some(Break::Item(item)) => {
                    lines.next = Some(item);
                    lines.is_loose = is_after_blank;
                    state.cursor = next;
                    break;
                }
                Some(Break::Block(Found::List(_))) => break,
                Some(Break::Block(found)) => {
                    let index = state.tokens.len();
                    if let Some(end) = self.apply_after(found, state)? {
                        lines.end = Some((end, index));
                        break;
                    }
                }
                None => {}
            }
            if is_after_blank {
                break;
            }
            lines.src.push_str(raw);
            state.cursor = next;
        }
        Ok(lines)
    }
}

/// `int`.
fn number(digits: &str) -> Result<u64, Stop> {
    match digits.parse() {
        Ok(number) => Ok(number),
        Err(_) => Python::attach(|py| {
            let int = py.import("builtins")?.getattr("int")?;
            Ok(int.call1((digits,))?.extract()?)
        }),
    }
}

/// `_match_list_item_break`.
fn find_break(state: &State<'_>, bullet: char, limit: usize, raw: &str) -> Option<Break> {
    let found = Scan::indented(&BREAK_RULES, limit).at(state.src, state.cursor);
    if let Some(Found::Break { .. }) = found {
        return found.map(Break::Block);
    }
    next_item(&expand_tabs(raw, 0), bullet, limit)
        .map(Break::Item)
        .or(found.map(Break::Block))
}

/// The start of the next item of the same list.
fn next_item(line: &str, bullet: char, limit: usize) -> Option<Item> {
    let line = line.strip_suffix('\n').unwrap_or(line);
    let indent = run(line, 0, |byte| byte == b' ');
    let end = match bullet {
        '.' | ')' => number_end(line, indent)?,
        _ => indent + 1,
    };
    let marker = indent..end;
    let is_valid = indent <= limit
        && part(line, marker.clone()).ends_with(bullet)
        && matches!(byte_at(line, end), None | Some(b' ' | b'\t'));
    is_valid.then(|| {
        let text = end..line.len();
        Item::new(
            line,
            &Marker {
                indent,
                marker,
                text,
            },
        )
    })
}

/// `BLANK_LINE` for one line.
fn is_blank(line: &str) -> bool {
    let blanks = run(line, 0, |byte| matches!(byte, b' ' | b'\t' | 11 | 12));
    byte_at(line, blanks) == Some(b'\n')
}

/// `_compile_continue_width`: the text of the first line, and how many columns the others need.
fn first_line(item: &Item) -> (String, usize) {
    let text = expand_tabs(&item.text, item.width);
    if !is_filled(&text) {
        return (String::new(), item.width + 1);
    }
    let indent = run(&text, 0, |byte| byte == b' ');
    let width = if indent >= 5 { 1 } else { indent };
    (format!("{}\n", after(&text, width)), item.width + width)
}

/// `_expand_leading_tabs`.
fn expand_tabs(line: &str, start: usize) -> Cow<'_, str> {
    let blanks = run(line, 0, |byte| matches!(byte, b' ' | b'\t'));
    if !before(line, blanks).contains('\t') {
        return Cow::Borrowed(line);
    }
    let end = before(line, blanks).bytes().fold(start, advance);
    let mut made = " ".repeat(end - start);
    made.push_str(after(line, blanks));
    Cow::Owned(made)
}

/// The column after a blank.
fn advance(column: usize, blank: u8) -> usize {
    if blank == b'\t' {
        column + 4 - column % 4
    } else {
        column + 1
    }
}

/// `_build_list_item_source`.
fn item_source(mut text: String, src: &str, width: usize) -> String {
    let mut is_first = true;
    for line in src.split('\n') {
        if !std::mem::take(&mut is_first) {
            text.push('\n');
        }
        match strip_indent(line, width) {
            Some((spaces, rest)) => {
                text.extend(std::iter::repeat_n(' ', spaces));
                text.push_str(&rest);
            }
            None => text.push_str(&expand_tabs(line, 0)),
        }
    }
    strip_end(text)
}

/// `_strip_continuation_indent`: the spaces left of an indentation, and the rest. Nothing if a line has too few.
fn strip_indent(line: &str, columns: usize) -> Option<(usize, Cow<'_, str>)> {
    let (mut width, mut index) = (0, 0);
    while width < columns {
        match byte_at(line, index) {
            Some(blank @ (b' ' | b'\t')) => width = advance(width, blank),
            _ => return None,
        }
        index += 1;
    }
    Some((width - columns, expand_tabs(after(line, index), width)))
}

/// `_is_loose_list`.
fn is_loose(tokens: &[Token]) -> bool {
    let count = |kind: Kind| tokens.iter().filter(|token| token.kind == kind).count();
    count(Kind::BlankLine) > 0 || count(Kind::Paragraph) > 1
}

/// `_transform_tight_list`.
fn tighten(items: &mut [Token]) {
    for item in items {
        let Body::Children(children) = &mut item.body else {
            continue;
        };
        for token in children {
            match (token.kind, &token.attrs, &mut token.body) {
                (Kind::Paragraph, _, _) => token.kind = Kind::BlockText,
                (Kind::List, Attrs::List(list), Body::Children(items)) if list.is_tight => {
                    tighten(items);
                }
                _ => {}
            }
        }
    }
}
