//! Python's ideas of spaces and lines.

use crate::stop::{Outcome, Stop};

/// Whether `str.isspace` is true for the character.
pub fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t'..='\r'
            | '\x1c'..=' '
            | '\u{85}'
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

/// Does what `str.strip` does.
pub fn strip(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// The number of characters, as `len` counts them.
pub fn char_count(text: &str) -> usize {
    if text.is_ascii() {
        text.len()
    } else {
        text.chars().count()
    }
}

/// Removes the spaces at the end of the part that begins at `start`.
pub fn strip_end(out: &mut String, start: usize) {
    let kept = out
        .get(start..)
        .map_or(0, |line| line.trim_end_matches(is_space).len());
    out.truncate(start + kept);
}

/// Appends that many spaces.
pub fn push_spaces(out: &mut String, count: usize) {
    out.extend(std::iter::repeat_n(' ', count));
}

/// Reserves memory, or lets Python find out that there is not enough.
pub fn reserve(out: &mut String, rows: usize, width: usize) -> Outcome<()> {
    let size = rows.checked_mul(width).ok_or(Stop::LeaveToPython)?;
    out.try_reserve_exact(size).map_err(|_| Stop::LeaveToPython)
}

fn ends_line(c: char) -> bool {
    matches!(c, '\n'..='\r' | '\x1c'..='\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// Does what `str.splitlines` does.
pub fn split_lines(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text
        .split("\r\n")
        .flat_map(|part| part.split(ends_line))
        .collect();
    if lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    lines
}

/// Splits at every carriage return and every line feed.
pub fn split_breaks(text: &str) -> impl Iterator<Item = &str> {
    text.split(['\r', '\n'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_like_python() {
        assert_eq!(split_lines("a\r\nb\n\rc\u{2028}"), ["a", "b", "", "c"]);
        assert!(split_lines("").is_empty());
        assert_eq!(split_lines("\n"), [""]);
        assert_eq!(split_lines("a\n\n"), ["a", ""]);
        assert_eq!(split_breaks("a\r\nb").collect::<Vec<_>>(), ["a", "", "b"]);
    }

    #[test]
    fn strips_only_the_last_part() {
        let mut out = "a \n b  ".to_owned();
        strip_end(&mut out, 3);
        assert_eq!(out, "a \n b");
        strip_end(&mut out, 0);
        assert_eq!(strip("\x1f a\u{a0}"), "a");
    }
}
