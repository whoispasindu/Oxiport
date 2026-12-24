//! HTML between the blocks.

use super::State;
use super::scan::{Found, find_blank};
use crate::html_tag::{name_end, tag_end};
use crate::text::{after, byte_at, find, line_end, part, run};
use crate::token::{Kind, Token};

const BLOCK_TAGS: [&str; 63] = [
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
    "meta",
    "nav",
    "noframes",
    "ol",
    "optgroup",
    "option",
    "p",
    "param",
    "section",
    "source",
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
const PRE_TAGS: [&str; 4] = ["pre", "script", "style", "textarea"];

/// The start of HTML at `<`. Inside of quotes and lists only some tags count, and only before a blank.
pub fn html_marker(src: &str, pos: usize, is_block: bool) -> Option<Found> {
    let rest = after(src, pos);
    let start = pos + if rest.starts_with("</") { 2 } else { 1 };
    if let Some(end) = name_end(src, start) {
        let marker = pos..end;
        if !is_block {
            return Some(Found::Html { marker, end });
        }
        let name = part(src, start..end);
        if !BLOCK_TAGS.contains(&name) && !PRE_TAGS.contains(&name) {
            return None;
        }
        let blanks = run(src, end, |byte| matches!(byte, b' ' | b'\t'));
        let end = match byte_at(src, end) {
            None => end,
            Some(b'\n') => end + 1,
            _ if blanks > 0 => end + blanks,
            _ => return None,
        };
        return Some(Found::Html { marker, end });
    }
    let length = match rest.as_bytes() {
        [b'<', b'!', b'-', b'-', ..] => 4,
        [b'<', b'?', ..] => 2,
        [b'<', b'!', b'A'..=b'Z', ..] => 3,
        _ if rest.starts_with("<![CDATA[") => 9,
        _ => return None,
    };
    Some(Found::Html {
        marker: pos..pos + length,
        end: pos + length,
    })
}

/// `BlockParser.parse_raw_html`.
pub fn raw_html(state: &mut State<'_>, marker: &str, end: usize) -> Option<usize> {
    let src = state.src;
    match marker {
        "<!--" => return Some(html_to(state, "-->", end)),
        "<?" => return Some(html_to(state, "?>", end)),
        "<![CDATA[" => return Some(html_to(state, "]]>", end)),
        _ if marker.starts_with("<!") => return Some(html_to(state, ">", end)),
        _ => {}
    }
    let is_close = marker.starts_with("</");
    let name = after(marker, if is_close { 2 } else { 1 }).to_ascii_lowercase();
    if !is_close && PRE_TAGS.contains(&name.as_str()) {
        return Some(html_to(state, &format!("</{name}>"), end));
    }
    if BLOCK_TAGS.contains(&name.as_str()) {
        return Some(html_to_blank_line(state));
    }
    if let Some(end) = state.append_paragraph() {
        return Some(end);
    }
    let is_blank = |byte| matches!(byte, b' ' | b'\t');
    let line = line_end(src, state.cursor);
    let close = if is_close {
        let close = end + run(src, end, is_blank);
        (byte_at(src, close) == Some(b'>')).then_some(close + 1)
    } else {
        tag_end(part(src, end..line), true).map(|length| end + length)
    }?;
    let rest = part(src, close..line).trim_end_matches('\n');
    rest.bytes()
        .all(is_blank)
        .then(|| html_to_blank_line(state))
}

fn html_to(state: &mut State<'_>, marker: &str, start: usize) -> usize {
    let src = state.src;
    let end = find(src, marker, start).map_or(src.len(), |found| line_end(src, found));
    add_html(state, end)
}

fn html_to_blank_line(state: &mut State<'_>) -> usize {
    let end = find_blank(state.src, state.cursor).map_or(state.src.len(), |(start, _)| start);
    add_html(state, end)
}

fn add_html(state: &mut State<'_>, end: usize) -> usize {
    let html = part(state.src, state.cursor..end);
    state.tokens.push(Token::raw(Kind::BlockHtml, html));
    end
}
