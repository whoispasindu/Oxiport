//! The steps on the finished HTML.

use crate::doc::{Doc, Stash};
use crate::footnotes::{BACKLINK, SPACE};
use crate::text::{AMP, Decline, after, part};

const PREFIX: &str = "\u{2}wzxhzdk:";
const DEEPEST: usize = 40;

/// The postprocessors that Rust knows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PostStep {
    RawHtml,
    Ampersand,
    Footnotes,
}

/// Runs the steps one after the other.
pub fn run(steps: &[PostStep], doc: &Doc, mut text: String) -> Result<String, Decline> {
    for step in steps {
        text = match step {
            PostStep::RawHtml => raw_html(doc, &text, 0)?,
            PostStep::Ampersand if text.contains(AMP) => text.replace(AMP, "&"),
            PostStep::Ampersand => text,
            PostStep::Footnotes => footnotes(doc, text),
        };
    }
    Ok(text)
}

fn footnotes(doc: &Doc, text: String) -> String {
    if !text.contains(BACKLINK) && !text.contains(SPACE) {
        return text;
    }
    text.replace(BACKLINK, &doc.notes.settings.backlink_text)
        .replace(SPACE, "&#160;")
}

/// Puts the HTML back that placeholders stand for.
fn raw_html(doc: &Doc, text: &str, depth: usize) -> Result<String, Decline> {
    if doc.stash.is_empty() || !text.contains(PREFIX) {
        return Ok(text.to_owned());
    }
    if depth > DEEPEST {
        return Err(Decline);
    }
    let mut output = String::with_capacity(text.len() * 2);
    let mut start = 0;
    while let Some(found) = after(text, start).find(PREFIX) {
        let at = start + found;
        let Some((number, end)) = read(text, at) else {
            output += part(text, start..at + PREFIX.len());
            start = at + PREFIX.len();
            continue;
        };
        let is_wrapped =
            part(text, start..at).ends_with("<p>") && after(text, end).starts_with("</p>");
        let (from, to) = if is_wrapped {
            (at - "<p>".len(), end + "</p>".len())
        } else {
            (at, end)
        };
        output += part(text, start..from);
        start = to;
        let Some(html) = known(&doc.stash, number)? else {
            output += part(text, from..to);
            continue;
        };
        if is_wrapped && !is_block(doc, html) {
            output += &raw_html(doc, &format!("<p>{html}</p>"), depth + 1)?;
        } else {
            output += &raw_html(doc, html, depth + 1)?;
        }
    }
    output += after(text, start);
    Ok(output)
}

fn known<'d>(stash: &'d Stash, number: &str) -> Result<Option<&'d str>, Decline> {
    number.parse().map_or(Ok(None), |number| stash.get(number))
}

/// The number in the placeholder at an index, and where the placeholder ends.
fn read(text: &str, at: usize) -> Option<(&str, usize)> {
    let rest = after(text, at + PREFIX.len());
    let end = rest.find('\u{3}')?;
    let number = part(rest, 0..end);
    let is_number = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then_some((number, at + PREFIX.len() + end + 1))
}

/// `isblocklevel`.
fn is_block(doc: &Doc, html: &str) -> bool {
    let Some(name) = html.strip_prefix('<') else {
        return false;
    };
    let name = name.strip_prefix('/').unwrap_or(name);
    let name = part(name, 0..name.find([' ', '>']).unwrap_or(name.len()));
    name.starts_with(['!', '?', '@', '%']) || doc.is_block(name)
}
