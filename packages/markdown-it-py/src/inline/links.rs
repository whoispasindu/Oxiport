//! Links and images, with `parseLinkLabel`.

use std::sync::Arc;

use super::state::State;
use super::{parse, skip_token};
use crate::chars::{byte, cut, normalize_reference};
use crate::config::{Outcome, STORE_LABELS};
use crate::helpers;
use crate::token::{Attr, Meta, Token};
use crate::url;

/// Where the label that opens at `start` ends.
fn label_end(state: &mut State<'_, '_>, start: usize, no_nested: bool) -> Outcome<Option<usize>> {
    let old = state.pos;
    let mut level = 1;
    let mut found = None;
    state.pos = start + 1;
    while state.pos < state.pos_max {
        let marker = byte(state.src, state.pos);
        if marker == b']' {
            level -= 1;
            if level == 0 {
                found = Some(state.pos);
                break;
            }
        }
        let before = state.pos;
        skip_token(state)?;
        if marker == b'[' {
            if before + 1 == state.pos {
                level += 1;
            } else if no_nested {
                state.pos = old;
                return Ok(None);
            }
        }
    }
    state.pos = old;
    Ok(found)
}

fn skip_blank(state: &State<'_, '_>, mut pos: usize) -> usize {
    while pos < state.pos_max && matches!(byte(state.src, pos), b' ' | b'\t' | b'\n') {
        pos += 1;
    }
    pos
}

struct Target {
    href: Arc<str>,
    title: Arc<str>,
    /// The label of a reference.
    label: Option<String>,
    end: usize,
}

/// The destination at `pos`, normalized, and the position after it if it is allowed.
fn destination(state: &State<'_, '_>, pos: usize) -> Outcome<Option<(String, usize)>> {
    let Some((raw, end)) = helpers::destination(state.src, pos, state.pos_max)? else {
        return Ok(None);
    };
    let href = url::normalize(&raw)?;
    Ok(Some(if url::is_valid(&href) {
        (href, end)
    } else {
        (String::new(), pos)
    }))
}

/// The title after a destination that ends at `pos`, and the position after it.
fn title(state: &State<'_, '_>, pos: usize) -> Outcome<(String, usize)> {
    let start = pos;
    let pos = skip_blank(state, pos);
    let found = helpers::title(state.src, pos, state.pos_max, None)?;
    Ok(if pos < state.pos_max && start != pos && found.ok {
        (found.text, skip_blank(state, found.pos))
    } else {
        (String::new(), pos)
    })
}

/// The reference that the text after the label names.
fn reference(
    state: &mut State<'_, '_>,
    start: usize,
    label_end_at: usize,
    pos: usize,
) -> Outcome<Option<Target>> {
    if !state.context.refs.exist() {
        return Ok(None);
    }
    let mut label = "";
    let end = if pos < state.pos_max && byte(state.src, pos) == b'[' {
        match label_end(state, pos, false)? {
            Some(found) => {
                label = cut(state.src, pos + 1, found);
                found + 1
            }
            None => label_end_at + 1,
        }
    } else {
        label_end_at + 1
    };
    if label.is_empty() {
        label = cut(state.src, start, label_end_at);
    }
    let label = normalize_reference(label)?;
    let found = state.context.refs.find(&label)?;
    Ok(found.map(|(href, title)| Target {
        href,
        title,
        label: Some(label),
        end,
    }))
}

fn add_extras(state: &State<'_, '_>, token: &mut Token, title: Arc<str>, label: Option<String>) {
    if !title.is_empty() {
        token.set_attr("title", Attr::Shared(title));
    }
    if let Some(label) = label.filter(|l| !l.is_empty())
        && state.context.config.has(STORE_LABELS)
    {
        token.meta = Meta::Label(label);
    }
}

/// What `[label](…)` or a reference link points to. `after` is the position behind the label.
fn link_target(
    state: &mut State<'_, '_>,
    start: usize,
    label_end_at: usize,
) -> Outcome<Option<Target>> {
    let max = state.pos_max;
    let mut pos = label_end_at + 1;
    let mut href = String::new();
    let mut heading = String::new();
    if pos < max && byte(state.src, pos) == b'(' {
        pos = skip_blank(state, pos + 1);
        if pos >= max {
            return Ok(None);
        }
        if let Some((found, end)) = destination(state, pos)? {
            href = found;
            (heading, pos) = title(state, end)?;
        }
        let closed = pos < max && byte(state.src, pos) == b')';
        pos += 1;
        if closed {
            return Ok(Some(Target {
                href: href.into(),
                title: heading.into(),
                label: None,
                end: pos,
            }));
        }
    }
    reference(state, start, label_end_at, pos)
}

pub fn link(state: &mut State<'_, '_>, silent: bool) -> Outcome<bool> {
    let max = state.pos_max;
    if byte(state.src, state.pos) != b'[' {
        return Ok(false);
    }
    let start = state.pos + 1;
    let Some(end) = label_end(state, state.pos, true)? else {
        return Ok(false);
    };
    let Some(target) = link_target(state, start, end)? else {
        return Ok(false);
    };
    if !silent {
        state.pos = start;
        state.pos_max = end;
        let mut token = Token::new("link_open", "a", 1);
        token.set_attr("href", Attr::Shared(target.href));
        add_extras(state, &mut token, target.title, target.label);
        state.push(token);
        state.context.enter()?;
        super::tokenize(state)?;
        state.context.leave();
        state.push(Token::new("link_close", "a", -1));
    }
    state.pos = target.end;
    state.pos_max = max;
    Ok(true)
}

fn image_target(
    state: &mut State<'_, '_>,
    start: usize,
    label_end_at: usize,
) -> Outcome<Option<Target>> {
    let max = state.pos_max;
    let mut pos = label_end_at + 1;
    if !(pos < max && byte(state.src, pos) == b'(') {
        return reference(state, start, label_end_at, pos);
    }
    pos = skip_blank(state, pos + 1);
    if pos >= max {
        return Ok(None);
    }
    let mut href = String::new();
    if let Some((found, end)) = destination(state, pos)? {
        href = found;
        pos = end;
    }
    let (heading, pos) = title(state, pos)?;
    Ok((pos < max && byte(state.src, pos) == b')').then(|| Target {
        href: href.into(),
        title: heading.into(),
        label: None,
        end: pos + 1,
    }))
}

pub fn image(state: &mut State<'_, '_>, silent: bool) -> Outcome<bool> {
    let pos = state.pos;
    if byte(state.src, pos) != b'!' || (pos + 1 < state.pos_max && byte(state.src, pos + 1) != b'[')
    {
        return Ok(false);
    }
    let start = pos + 2;
    let Some(end) = label_end(state, pos + 1, false)? else {
        return Ok(false);
    };
    let Some(target) = image_target(state, start, end)? else {
        return Ok(false);
    };
    if !silent {
        let content = cut(state.src, start, end);
        let children = parse(content, state.context)?;
        let mut token = Token::new("image", "img", 0);
        token.set_attr("src", Attr::Shared(target.href));
        token.set_attr("alt", Attr::Text(String::new()));
        token.children = (!children.is_empty()).then_some(children);
        token.content = content.to_owned();
        add_extras(state, &mut token, target.title, target.label);
        state.push(token);
    }
    state.pos = target.end;
    Ok(true)
}
