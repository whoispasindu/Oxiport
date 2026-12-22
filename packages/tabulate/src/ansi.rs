//! Color codes and terminal links.

use std::borrow::Cow;
use std::ops::Range;

use crate::stop::{Outcome, Stop};

const ESCAPE: u8 = 0x1b;
const LINK_START: &[u8] = b"\x1b]8;";
const LINK_END: &[u8] = b"\x1b]8;;\x1b\\";

/// One escape sequence, and the text that it leaves on the screen.
struct Code {
    end: usize,
    shown: Range<usize>,
}

/// Whether the text can contain escape sequences at all.
pub fn may_have_codes(text: &str) -> bool {
    text.as_bytes().contains(&ESCAPE)
}

/// Whether the text contains an escape sequence.
pub fn has_codes(text: &str) -> Outcome<bool> {
    Ok(next_code(text.as_bytes(), 0)?.is_some())
}

/// Removes color codes, and replaces links by their text.
pub fn strip_codes(text: &str) -> Outcome<Cow<'_, str>> {
    if !may_have_codes(text) {
        return Ok(Cow::Borrowed(text));
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some((start, code)) = next_code(text.as_bytes(), at)? {
        out.push_str(text.get(at..start).unwrap_or_default());
        out.push_str(text.get(code.shown).unwrap_or_default());
        at = code.end;
    }
    out.push_str(text.get(at..).unwrap_or_default());
    Ok(Cow::Owned(out))
}

fn next_code(bytes: &[u8], from: usize) -> Outcome<Option<(usize, Code)>> {
    let mut at = from;
    while let Some(found) = bytes
        .get(at..)
        .and_then(|rest| rest.iter().position(|&byte| byte == ESCAPE))
    {
        let start = at + found;
        let code = match bytes.get(start + 1) {
            Some(b'[') => color(bytes, start + 2),
            Some(b']') => link(bytes, start)?,
            _ => None,
        };
        if let Some(code) = code {
            return Ok(Some((start, code)));
        }
        at = start + 1;
    }
    Ok(None)
}

fn skip(bytes: &[u8], mut at: usize, wanted: impl Fn(u8) -> bool) -> usize {
    while bytes.get(at).is_some_and(|&byte| wanted(byte)) {
        at += 1;
    }
    at
}

fn color(bytes: &[u8], start: usize) -> Option<Code> {
    let at = skip(bytes, start, |byte| matches!(byte, 0x30..=0x3f));
    let at = skip(bytes, at, |byte| matches!(byte, 0x20..=0x2f));
    matches!(bytes.get(at), Some(0x40..=0x7e)).then_some(Code {
        end: at + 1,
        shown: 0..0,
    })
}

fn link(bytes: &[u8], start: usize) -> Outcome<Option<Code>> {
    if !starts_at(bytes, start, LINK_START) {
        return Ok(None);
    }
    let parameters = start + LINK_START.len();
    let address = skip(bytes, parameters, |byte| byte != b';') + 1;
    if address > bytes.len()
        || !are_parameters(bytes.get(parameters..address - 1).unwrap_or_default())?
    {
        return Ok(None);
    }
    let address_end = skip(bytes, address, |byte| byte != ESCAPE);
    let shown = address_end + 2;
    if address_end == address || !starts_at(bytes, address_end, b"\x1b\\") {
        return Ok(None);
    }
    let shown_end = skip(bytes, shown, |byte| byte != ESCAPE);
    let is_link = shown_end > shown && starts_at(bytes, shown_end, LINK_END);
    Ok(is_link.then_some(Code {
        end: shown_end + LINK_END.len(),
        shown: shown..shown_end,
    }))
}

fn starts_at(bytes: &[u8], at: usize, wanted: &[u8]) -> bool {
    bytes.get(at..).is_some_and(|rest| rest.starts_with(wanted))
}

/// Matches `(\w+=\w+:?)*`, where a value can also be the end of one value and the next name.
fn are_parameters(bytes: &[u8]) -> Outcome<bool> {
    if !bytes.is_ascii() {
        return Err(Stop::LeaveToPython);
    }
    let (mut at_start, mut in_name, mut after_equals, mut in_value) = (true, false, false, false);
    for &byte in bytes {
        (at_start, in_name, after_equals, in_value) = match byte {
            b'=' => (false, false, in_name, false),
            b':' => (in_value, false, false, false),
            b'_' | b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' => (
                false,
                at_start || in_name || in_value,
                false,
                after_equals || in_value,
            ),
            _ => return Ok(false),
        };
    }
    Ok(at_start || in_value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stripped(text: &str) -> String {
        strip_codes(text).map(Cow::into_owned).unwrap_or_default()
    }

    #[test]
    fn removes_colors_and_keeps_link_texts() {
        assert_eq!(stripped("\x1b[31mred\x1b[0m text"), "red text");
        assert_eq!(
            stripped("a\x1b]8;id=1:b=c;http://x\x1b\\link\x1b]8;;\x1b\\b"),
            "alinkb"
        );
        assert_eq!(stripped("\x1b[31"), "\x1b[31");
        assert_eq!(
            stripped("\x1b]8;x;http://x\x1b\\link\x1b]8;;\x1b\\"),
            "\x1b]8;x;http://x\x1b\\link\x1b]8;;\x1b\\"
        );
    }

    #[test]
    fn reads_parameters() {
        for (text, wanted) in [
            ("", true),
            ("a=b", true),
            ("a=bc=d", true),
            ("a=b=d", false),
            ("a=b:", true),
            (":", false),
        ] {
            assert!(
                are_parameters(text.as_bytes()).is_ok_and(|found| found == wanted),
                "{text}"
            );
        }
    }
}
