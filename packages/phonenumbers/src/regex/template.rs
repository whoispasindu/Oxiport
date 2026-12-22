//! Replacement templates such as `\1 \2-\3`.

use super::compile::Regex;
use super::run::Groups;
use crate::stop::{Step, Stop};

/// A parsed template.
#[derive(Clone, Debug)]
pub struct Template(Vec<Piece>);

#[derive(Clone, Debug)]
enum Piece {
    Text(String),
    Group(usize),
}

impl Template {
    /// Parse a template for a pattern with this many groups, or return None if it needs Python.
    pub fn new(template: &str, groups: usize) -> Option<Self> {
        let mut pieces = Vec::new();
        let mut rest = template;
        while let Some((before, after)) = rest.split_once('\\') {
            let group = after.chars().next()?.to_digit(10)? as usize;
            rest = after.get(1..)?;
            let ambiguous = rest.starts_with(|c: char| c.is_ascii_digit());
            if group == 0 || group > groups || ambiguous {
                return None;
            }
            pieces.push(Piece::Text(before.to_owned()));
            pieces.push(Piece::Group(group));
        }
        pieces.push(Piece::Text(rest.to_owned()));
        Some(Self(pieces))
    }

    /// Append the template with the groups of a match filled in.
    pub fn expand(&self, groups: &Groups, text: &[u8], output: &mut String) {
        for piece in &self.0 {
            match piece {
                Piece::Text(piece) => output.push_str(piece),
                Piece::Group(group) => push(output, groups.text(*group, text)),
            }
        }
    }
}

fn push(output: &mut String, ascii: Option<&[u8]>) {
    output.push_str(
        ascii
            .and_then(|text| std::str::from_utf8(text).ok())
            .unwrap_or_default(),
    );
}

/// Replace every match in an ASCII text, like `re.sub`. Patterns that match nothing are declined.
pub fn substitute(regex: &Regex, template: &Template, text: &[u8]) -> Step<String> {
    let mut output = String::with_capacity(24);
    let mut position = 0;
    while let Some(found) = regex.search(text, position)? {
        if found.end() == found.start() {
            return Err(Stop::Decline);
        }
        push(&mut output, text.get(position..found.start()));
        template.expand(&found, text, &mut output);
        position = found.end();
    }
    push(&mut output, text.get(position..));
    Ok(output)
}
