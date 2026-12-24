//! Horizontal rules, `#` headings and HTML blocks.

use super::State;
use crate::chars::{ascii_trim, byte, cut, is_python_space, is_space};
use crate::config::{HTML, Outcome};
use crate::html_tag::tag_end;
use crate::token::Token;

const HASHES: &str = "######";
const HEADINGS: [&str; 6] = ["h1", "h2", "h3", "h4", "h5", "h6"];

pub fn hr(state: &mut State<'_, '_>, start: usize, silent: bool) -> Outcome<bool> {
    let info = state.line_info(start);
    let first = info.text_start();
    let marker = byte(state.src, first);
    if state.is_code_block(start) || !matches!(marker, b'*' | b'-' | b'_') {
        return Ok(false);
    }
    let rest = cut(state.src, first + 1, info.end);
    if !rest.bytes().all(|b| b == marker || is_space(b)) {
        return Ok(false);
    }
    let count = 1 + rest.bytes().filter(|&b| b == marker).count();
    if count < 3 {
        return Ok(false);
    }
    if silent {
        return Ok(true);
    }
    state.line = start + 1;
    let mut token = Token::new("hr", "hr", 0);
    token.map = Some((start, start + 1));
    token.markup = char::from(marker).to_string().repeat(count).into();
    state.push(token);
    Ok(true)
}

/// `skipSpacesBack` and `skipCharsStrBack`
fn skip_back(src: &str, mut pos: usize, minimum: usize, skipped: impl Fn(u8) -> bool) -> usize {
    while pos > minimum && skipped(byte(src, pos - 1)) {
        pos -= 1;
    }
    pos
}

pub fn heading(state: &mut State<'_, '_>, start: usize, silent: bool) -> Outcome<bool> {
    let info = state.line_info(start);
    let mut pos = info.text_start();
    let mut max = info.end;
    if state.is_code_block(start) || byte(state.src, pos) != b'#' || pos >= max {
        return Ok(false);
    }
    let mut level = 1;
    pos += 1;
    while byte(state.src, pos) == b'#' && pos < max && level <= 6 {
        level += 1;
        pos += 1;
    }
    if level > 6 || (pos < max && !is_space(byte(state.src, pos))) {
        return Ok(false);
    }
    if silent {
        return Ok(true);
    }
    max = skip_back(state.src, max, pos, is_space);
    let cut_at = skip_back(state.src, max, pos, |b| b == b'#');
    if cut_at > pos && is_space(byte(state.src, cut_at - 1)) {
        max = cut_at;
    }
    state.line = start + 1;
    let tag = HEADINGS.get(level - 1).copied().unwrap_or("h1");
    let markup = cut(HASHES, 0, level).to_owned();
    let mut token = Token::new("heading_open", tag, 1);
    token.markup = markup.clone().into();
    token.map = Some((start, start + 1));
    state.push(token);
    let mut token = Token::new("inline", "", 0);
    token.content = ascii_trim(cut(state.src, pos, max)).to_owned();
    token.map = Some((start, start + 1));
    token.children = Some(Vec::new());
    state.push(token);
    let mut token = Token::new("heading_close", tag, -1);
    token.markup = markup.into();
    state.push(token);
    Ok(true)
}

const RAW_TAGS: [&str; 4] = ["script", "pre", "style", "textarea"];

const BLOCK_NAMES: [&str; 62] = [
    "address",
    "article",
    "aside",
    "base",
    "basefont",
    "blockquote",
    "body",
    "caption",
    "center",
    "col",
    "colgroup",
    "dd",
    "details",
    "dialog",
    "dir",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "frame",
    "frameset",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hr",
    "html",
    "iframe",
    "legend",
    "li",
    "link",
    "main",
    "menu",
    "menuitem",
    "nav",
    "noframes",
    "ol",
    "optgroup",
    "option",
    "p",
    "param",
    "search",
    "section",
    "summary",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "title",
    "tr",
    "track",
    "ul",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Raw,
    Comment,
    Instruction,
    Declaration,
    Cdata,
    Block,
    Tag,
}

/// Whether `name` is at the start of `text`, whatever the case, followed by an allowed end.
fn starts_tag(text: &str, name: &str, slash_allowed: bool) -> bool {
    let Some(head) = text.get(..name.len()) else {
        return false;
    };
    let rest = cut(text, name.len(), text.len());
    head.eq_ignore_ascii_case(name)
        && (rest
            .chars()
            .next()
            .is_none_or(|c| c == '>' || is_python_space(c))
            || (slash_allowed && rest.starts_with("/>")))
}

fn kind_of(line: &str) -> Option<Kind> {
    let rest = line.strip_prefix('<')?;
    if RAW_TAGS.iter().any(|name| starts_tag(rest, name, false)) {
        return Some(Kind::Raw);
    }
    if rest.starts_with("!--") {
        return Some(Kind::Comment);
    }
    if rest.starts_with('?') {
        return Some(Kind::Instruction);
    }
    if byte(rest, 0) == b'!' && byte(rest, 1).is_ascii_alphabetic() {
        return Some(Kind::Declaration);
    }
    if rest.starts_with("![CDATA[") {
        return Some(Kind::Cdata);
    }
    let name = rest.strip_prefix('/').unwrap_or(rest);
    if BLOCK_NAMES
        .iter()
        .any(|block| starts_tag(name, block, true))
    {
        return Some(Kind::Block);
    }
    let end = tag_end(line, 0)?;
    cut(line, end, line.len())
        .chars()
        .all(is_python_space)
        .then_some(Kind::Tag)
}

fn ends(kind: Kind, line: &str) -> bool {
    match kind {
        Kind::Raw => line.match_indices("</").any(|(at, _)| {
            RAW_TAGS.iter().any(|name| {
                line.get(at + 2..at + 3 + name.len())
                    .and_then(|found| found.strip_suffix('>'))
                    .is_some_and(|found| found.eq_ignore_ascii_case(name))
            })
        }),
        Kind::Comment => line.contains("-->"),
        Kind::Instruction => line.contains("?>"),
        Kind::Declaration => line.contains('>'),
        Kind::Cdata => line.contains("]]>"),
        Kind::Block | Kind::Tag => line.is_empty(),
    }
}

fn html_end(state: &mut State<'_, '_>, start: usize, end: usize, kind: Kind) -> Outcome<usize> {
    let on_blank = matches!(kind, Kind::Block | Kind::Tag);
    let mut next = start + 1;
    while next < end {
        state.context.watch.step()?;
        let info = state.line_info(next);
        if info.indent < state.blk_indent && (on_blank || !state.is_empty(next)) {
            break;
        }
        let line = cut(state.src, info.text_start(), info.end);
        if ends(kind, line) {
            next += usize::from(!line.is_empty());
            break;
        }
        next += 1;
    }
    Ok(next)
}

pub fn html_block(
    state: &mut State<'_, '_>,
    start: usize,
    end: usize,
    silent: bool,
) -> Outcome<bool> {
    let info = state.line_info(start);
    let first = info.text_start();
    if state.is_code_block(start)
        || !state.context.config.has(HTML)
        || byte(state.src, first) != b'<'
    {
        return Ok(false);
    }
    let line = cut(state.src, first, info.end);
    let Some(kind) = kind_of(line) else {
        return Ok(false);
    };
    if silent {
        return Ok(kind != Kind::Tag);
    }
    let next = if ends(kind, line) {
        start + 1
    } else {
        html_end(state, start, end, kind)?
    };
    state.line = next;
    let mut token = Token::new("html_block", "", 0);
    token.map = Some((start, next));
    token.content = state.get_lines(start, next, state.blk_indent, true);
    state.push(token);
    Ok(true)
}
