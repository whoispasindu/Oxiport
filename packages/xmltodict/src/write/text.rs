//! Checks and escapes what goes into a document.

use crate::chars::{WHEN_WRITING, find, is_noncharacter, is_space};
use crate::stop::{Outcome, Stop};

/// Where text is written.
#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    /// Between tags.
    Element,
    /// In an attribute, between quotes that this function adds.
    Attribute,
    /// In a comment, where nothing is escaped.
    Comment,
}

/// Adds text to the document. Characters that XML forbids are left to Python, which rejects them.
pub fn write(output: &mut String, text: &str, place: Place) -> Outcome<()> {
    let double = text.contains('"');
    let escapes_quotes = double && text.contains('\'');
    let quote = if double && !escapes_quotes { '\'' } else { '"' };
    if place == Place::Attribute {
        output.push(quote);
    }
    let mut copied = 0;
    let mut from = 0;
    while let Some(at) = find(text, from, WHEN_WRITING) {
        from = at + 1;
        let byte = text.as_bytes().get(at).copied().unwrap_or_default();
        let replacement = match (byte, place) {
            (0xEF, _) if !is_noncharacter(text, at) => {
                from = at + 3;
                continue;
            }
            (b'\t' | b'\n', Place::Element) | (b'"', Place::Element) => continue,
            (b'\t' | b'\n' | b'\r' | b'"' | b'&' | b'<' | b'>', Place::Comment) => continue,
            (b'"', Place::Attribute) if !escapes_quotes => continue,
            (b'"', _) => "&quot;",
            (b'&', _) => "&amp;",
            (b'<', _) => "&lt;",
            (b'>', _) => "&gt;",
            (b'\r', _) => "&#13;",
            (b'\n', _) => "&#10;",
            (b'\t', _) => "&#9;",
            _ => return Err(Stop::LeaveToPython),
        };
        output.push_str(text.get(copied..at).unwrap_or_default());
        output.push_str(replacement);
        copied = from;
    }
    output.push_str(text.get(copied..).unwrap_or_default());
    if place == Place::Attribute {
        output.push(quote);
    }
    Ok(())
}

/// Leaves names to Python that the original does not accept.
pub fn check_name(name: &str) -> Outcome<()> {
    let is_wrong =
        |letter: char| matches!(letter, '<' | '>' | '/' | '"' | '\'' | '=') || is_space(letter);
    if name.starts_with(['?', '!']) || name.contains(is_wrong) {
        return Err(Stop::LeaveToPython);
    }
    Ok(())
}
