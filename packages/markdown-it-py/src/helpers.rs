//! `parseLinkDestination` and `parseLinkTitle`.

use crate::chars::{byte, cut, unescape_all};
use crate::config::Outcome;

/// The unescaped destination and the position after it.
pub fn destination(text: &str, start: usize, max: usize) -> Outcome<Option<(String, usize)>> {
    let mut pos = start;
    if byte(text, pos) == b'<' {
        pos += 1;
        while pos < max {
            match byte(text, pos) {
                b'\n' | b'<' => return Ok(None),
                b'>' => return Ok(Some((unescape_all(cut(text, start + 1, pos))?, pos + 1))),
                b'\\' if pos + 1 < max => pos += 2,
                _ => pos += 1,
            }
        }
        return Ok(None);
    }
    let mut level = 0;
    while pos < max {
        match byte(text, pos) {
            0..=0x20 | 0x7f => break,
            b'\\' if pos + 1 < max => {
                if byte(text, pos + 1) == b' ' {
                    break;
                }
                pos += 2;
                continue;
            }
            b'(' => {
                level += 1;
                if level > 32 {
                    return Ok(None);
                }
            }
            b')' if level == 0 => break,
            b')' => level -= 1,
            _ => {}
        }
        pos += 1;
    }
    if start == pos || level != 0 {
        return Ok(None);
    }
    Ok(Some((unescape_all(cut(text, start, pos))?, pos)))
}

#[derive(Default)]
pub struct Title {
    pub ok: bool,
    pub can_continue: bool,
    pub pos: usize,
    pub text: String,
    marker: u8,
}

/// Reads a title, or the next line of the one in `before`.
pub fn title(text: &str, start: usize, max: usize, before: Option<Title>) -> Outcome<Title> {
    let mut from = start;
    let mut state = Title::default();
    match before {
        Some(before) => {
            state.text = before.text;
            state.marker = before.marker;
        }
        None => {
            if from >= max {
                return Ok(state);
            }
            state.marker = match byte(text, from) {
                b'(' => b')',
                quote @ (b'"' | b'\'') => quote,
                _ => return Ok(state),
            };
            from += 1;
        }
    }
    let mut pos = from;
    while pos < max {
        let code = byte(text, pos);
        if code == state.marker {
            state.pos = pos + 1;
            state.text.push_str(&unescape_all(cut(text, from, pos))?);
            state.ok = true;
            return Ok(state);
        }
        if code == b'(' && state.marker == b')' {
            return Ok(state);
        }
        pos += 1 + usize::from(code == b'\\' && pos + 1 < max);
    }
    state.can_continue = true;
    state.text.push_str(&unescape_all(cut(text, from, pos))?);
    Ok(state)
}
