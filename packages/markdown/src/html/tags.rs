//! Tags of the usual form. All versions of Python's `html.parser` read these the same way.

use crate::chars::is_space;
use crate::text::{Decline, after, part};

/// Elements that some versions of Python treat in their own way.
const SPECIAL: [&str; 10] = [
    "script",
    "style",
    "xmp",
    "iframe",
    "noembed",
    "noframes",
    "noscript",
    "textarea",
    "title",
    "plaintext",
];

/// A start or end tag.
pub struct Tag<'t> {
    pub name: String,
    pub text: &'t str,
    pub is_closed: bool,
}

/// Reads the start tag at the beginning of a text.
pub fn start_tag(text: &str) -> Result<Tag<'_>, Decline> {
    let name = name_of(after(text, 1));
    let mut at = 1 + name.len();
    loop {
        let rest = after(text, at);
        let gap = rest.len() - rest.trim_start_matches([' ', '\n', '/']).len();
        at += gap;
        if text.as_bytes().get(at) == Some(&b'>') {
            let is_closed = part(rest, 0..gap).ends_with('/');
            return finish(name, part(text, 0..at + 1), is_closed);
        }
        if gap == 0 {
            return Err(Decline);
        }
        at += attribute(after(text, at))?;
    }
}

/// Reads the end tag at the beginning of a text.
pub fn end_tag(text: &str) -> Result<Tag<'_>, Decline> {
    let name = name_of(after(text, 2));
    let rest = after(text, 2 + name.len());
    let gap = rest.len() - rest.trim_start_matches([' ', '\n']).len();
    if rest.as_bytes().get(gap) != Some(&b'>') {
        return Err(Decline);
    }
    finish(name, part(text, 0..3 + name.len() + gap), false)
}

fn name_of(text: &str) -> &str {
    let is_end =
        |letter| matches!(letter, ' ' | '/' | '>') || is_unusual(letter) || !letter.is_ascii();
    part(text, 0..text.find(is_end).unwrap_or(text.len()))
}

fn finish<'t>(name: &str, text: &'t str, is_closed: bool) -> Result<Tag<'t>, Decline> {
    let name = name.to_ascii_lowercase();
    if name.is_empty() || SPECIAL.contains(&name.as_str()) {
        return Err(Decline);
    }
    Ok(Tag {
        name,
        text,
        is_closed,
    })
}

/// How long the attribute at the beginning of a text is.
fn attribute(text: &str) -> Result<usize, Decline> {
    let is_end = |letter: char| matches!(letter, ' ' | '\n' | '/' | '>' | '=');
    let end = text.find(is_end).ok_or(Decline)?;
    let name = part(text, 0..end);
    if name.is_empty() || name.contains(is_unusual) || name.eq_ignore_ascii_case("markdown") {
        return Err(Decline);
    }
    if text.as_bytes().get(end) != Some(&b'=') {
        return Ok(end);
    }
    let value = after(text, end + 1);
    Ok(end + 1 + length_of_value(value)?)
}

fn length_of_value(text: &str) -> Result<usize, Decline> {
    if let Some(quote) = text
        .chars()
        .next()
        .filter(|letter| matches!(letter, '"' | '\''))
    {
        let end = after(text, 1).find(quote).ok_or(Decline)? + 2;
        let is_whole = matches!(text.as_bytes().get(end), Some(b' ' | b'\n' | b'/' | b'>'));
        return if is_whole { Ok(end) } else { Err(Decline) };
    }
    let end = text.find([' ', '\n', '>']).ok_or(Decline)?;
    let value = part(text, 0..end);
    if value.is_empty() || value.ends_with('/') || value.contains(is_unusual) {
        return Err(Decline);
    }
    Ok(end)
}

fn is_unusual(letter: char) -> bool {
    matches!(letter, '"' | '\'' | '`' | '<') || letter < ' ' || (letter != ' ' && is_space(letter))
}
