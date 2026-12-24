//! What happens to tokens between parsing and rendering.

use std::collections::HashSet;

use pyo3::prelude::*;

use crate::blocks::Stop;
use crate::chars::{is_space, is_word};
use crate::env::{Key, TocItem};
use crate::inline::Inline;
use crate::render::Renderer;
use crate::text::{after, before, byte_at, char_before, find, strip_tags};
use crate::token::{Attrs, Body, Kind, Token};

/// `plugins.task_lists.task_lists_hook`.
pub fn task_lists(tokens: &mut [Token]) {
    for token in tokens {
        let Body::Children(children) = &mut token.body else {
            continue;
        };
        if token.kind == Kind::ListItem
            && let Some(is_checked) = children.first_mut().and_then(take_mark)
        {
            token.kind = Kind::TaskListItem;
            token.attrs = Attrs::Checked(is_checked);
        }
        task_lists(children);
    }
}

/// Takes `[ ] ` away from the start of a paragraph.
fn take_mark(token: &mut Token) -> Option<bool> {
    let Body::Text(text) = &mut token.body else {
        return None;
    };
    if !matches!(token.kind, Kind::Paragraph | Kind::BlockText) {
        return None;
    }
    let is_checked = match text.as_bytes() {
        [b'[', b' ', b']', ..] => false,
        [b'[', b'x' | b'X', b']', ..] => true,
        _ => return None,
    };
    let rest = after(text, 3).trim_start_matches(is_space);
    if rest.len() + 3 == text.len() {
        return None;
    }
    *text = rest.to_owned();
    Some(is_checked)
}

/// `toc.toc_hook`.
pub fn toc(
    tokens: &mut [Token],
    src: &str,
    levels: (i64, i64),
    inline: &mut Inline<'_>,
    renderer: &mut Renderer<'_, '_>,
) -> Result<(), Stop> {
    let wanted = |token: &Token| match token.attrs {
        Attrs::Heading { level, .. } => {
            i64::try_from(level).is_ok_and(|level| (levels.0..=levels.1).contains(&level))
        }
        _ => false,
    };
    let headings: Vec<&mut Token> = tokens.iter_mut().filter(|token| wanted(token)).collect();
    let mut used = used_ids(src);
    used.extend(headings.iter().filter_map(|token| match &token.attrs {
        Attrs::Heading { id, .. } => id.clone(),
        _ => None,
    }));
    let mut items = Vec::new();
    for (index, token) in headings.into_iter().enumerate() {
        let (Attrs::Heading { level, id, .. }, Body::Text(text)) = (&mut token.attrs, &token.body)
        else {
            continue;
        };
        let id = id.get_or_insert_with(|| unique(format!("toc_{}", index + 1), &used));
        used.insert(id.clone());
        items.push(TocItem {
            level: *level,
            id: id.clone(),
            text: plain_text(text, inline, renderer)?,
        });
    }
    inline.env.add_key(Key::TocItems);
    inline.env.toc = items;
    Ok(())
}

/// The text of a heading without tags.
fn plain_text(
    text: &str,
    inline: &mut Inline<'_>,
    renderer: &mut Renderer<'_, '_>,
) -> Result<Result<String, Py<PyAny>>, Stop> {
    let tokens = inline.parse(text)?;
    let outer = std::mem::take(&mut renderer.made);
    let odd = renderer.all(&tokens)?;
    let html = std::mem::replace(&mut renderer.made, outer);
    let Some(odd) = odd else {
        return Ok(Ok(strip_tags(&html)));
    };
    let found = Python::attach(|py| -> PyResult<_> {
        let util = py.import("oxiport_mistune.util")?;
        Ok(util.call_method1("striptags", (odd,))?.unbind())
    })?;
    Ok(Err(found))
}

/// `_HeadingIdAllocator._unique`.
fn unique(id: String, used: &HashSet<String>) -> String {
    if !used.contains(&id) {
        return id;
    }
    let mut ids = (1_usize..).map(|index| format!("{id}_{index}"));
    ids.find(|id| !used.contains(id)).unwrap_or_default()
}

/// The identifiers in HTML, `_HTML_ID_RE`.
fn used_ids(src: &str) -> HashSet<String> {
    let mut ids = HashSet::new();
    let mut pos = 0;
    while let Some(equal) = find(src, "=", pos) {
        pos = equal + 1;
        let head = before(src, equal).trim_end_matches(is_space);
        let is_id = head.strip_suffix(['d', 'D']).is_some_and(|head| {
            let start = head
                .trim_end_matches(['i', 'I', '\u{130}', '\u{131}'])
                .len();
            let last = head.chars().next_back().map_or(0, char::len_utf8);
            head.len() > start && !char_before(head, head.len() - last).is_some_and(is_word)
        });
        if !is_id {
            continue;
        }
        let rest = after(src, pos).trim_start_matches(is_space);
        let quote = match byte_at(rest, 0) {
            Some(b'"') => "\"",
            Some(b'\'') => "'",
            _ => continue,
        };
        if let Some(end) = find(rest, quote, 1) {
            ids.insert(before(after(rest, 1), end - 1).to_owned());
            pos = src.len() - rest.len() + end + 1;
        }
    }
    ids
}
