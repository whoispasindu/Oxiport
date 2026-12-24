//! `core/directives.py` for `/* beautify ... */` comments.

use crate::chars::{is_space, is_word};
use crate::scanner::Scanner;

/// What a comment asks the beautifier to do.
#[derive(Debug, Default)]
pub struct Directives {
    pub preserve: Option<String>,
    pub ignore: Option<String>,
}

/// `(\w+)[:](\w+)` at the start of `text`: the name, the value and how many characters they take.
fn pair(text: &[char]) -> Option<(&[char], &[char], usize)> {
    let word = |text: &[char]| text.iter().take_while(|&&letter| is_word(letter)).count();
    let name = word(text);
    if name == 0 || text.get(name) != Some(&':') {
        return None;
    }
    let value = word(text.get(name + 1..)?);
    if value == 0 {
        return None;
    }
    let end = name + 1 + value;
    Some((text.get(..name)?, text.get(name + 1..end)?, end))
}

fn starts(text: &[char], literal: &str) -> bool {
    let mut letters = text.iter().copied();
    literal.chars().all(|letter| letters.next() == Some(letter))
}

fn is_block(text: &[char]) -> bool {
    let Some(mut rest) = text.get(11..).filter(|_| starts(text, "/* beautify")) else {
        return false;
    };
    let mut pairs = 0;
    while let Some((&' ', after)) = rest.split_first() {
        let Some((_, _, length)) = pair(after) else {
            break;
        };
        pairs += 1;
        rest = after.get(length..).unwrap_or_default();
    }
    pairs > 0 && starts(rest, " */")
}

/// `get_directives`.
pub fn read(comment: &str) -> Option<Directives> {
    if !comment.starts_with("/* beautify") {
        return None;
    }
    let text: Vec<char> = comment.chars().collect();
    if !is_block(&text) {
        return None;
    }
    let mut found = Directives::default();
    let mut at = 0;
    while let Some(rest) = text.get(at..).filter(|rest| !rest.is_empty()) {
        let next = rest.split_first().filter(|(first, _)| **first == ' ');
        let Some((name, value, length)) = next.and_then(|(_, after)| pair(after)) else {
            at += 1;
            continue;
        };
        let value = value.iter().collect();
        match name.iter().collect::<String>().as_str() {
            "preserve" => found.preserve = Some(value),
            "ignore" => found.ignore = Some(value),
            _ => {}
        }
        at += length + 1;
    }
    Some(found)
}

/// Where `/\*\sbeautify\signore:end\s\*/` that begins at `at` ends.
fn end_marker(input: &Scanner, at: usize) -> Option<usize> {
    let space = |index| input.get(index).is_some_and(is_space);
    let found = input.starts_at(at, "/*")
        && space(at + 2)
        && input.starts_at(at + 3, "beautify")
        && space(at + 11)
        && input.starts_at(at + 12, "ignore:end")
        && space(at + 22)
        && input.starts_at(at + 23, "*/");
    found.then_some(at + 25)
}

/// `readIgnored`.
pub fn read_ignored(input: &mut Scanner) -> String {
    let start = input.find(input.pos, |at, _| end_marker(input, at).is_some());
    let end = end_marker(input, start).unwrap_or(start);
    input.take_to(end)
}
