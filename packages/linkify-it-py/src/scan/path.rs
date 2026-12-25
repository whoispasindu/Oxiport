//! `src_path`. Nothing comes after it that could fail, so it never steps back.

use super::classes::{is_blank, is_letter, is_separator};
use super::{at, is_at, run};

/// A character that a path takes as it is.
fn is_plain(c: char) -> bool {
    !(is_blank(c) || is_separator(c) || "()[]{}.,\"'?!-;".contains(c))
}

/// Where the pair ends that opens at `i`, with `least` to `most` characters inside.
fn pair(t: &[char], i: usize, closing: char, least: usize, most: usize) -> Option<usize> {
    let length = run(t, i + 1, most, |c| c != closing && !is_blank(c));
    let end = i + 1 + length;
    (length >= least && at(t, end) == Some(closing)).then_some(end + 1)
}

/// Whether a character that is not a blank follows `i`.
fn is_followed(t: &[char], i: usize) -> bool {
    is_at(t, i + 1, |c| !is_blank(c))
}

fn dots(t: &[char], i: usize) -> Option<usize> {
    let count = run(t, i, usize::MAX, |c| c == '.');
    let is_word = |c: char| c.is_ascii_alphanumeric() || "%/&".contains(c);
    if count >= 2 && is_at(t, i + count, is_word) {
        return Some(i + count + 1);
    }
    (is_followed(t, i) && at(t, i + 1) != Some('.')).then_some(i + 1)
}

fn dashes(t: &[char], i: usize, dash: bool) -> Option<usize> {
    let is_long_dash =
        dash && at(t, i + 1) == Some('-') && at(t, i + 2) == Some('-') && at(t, i + 3) != Some('-');
    (!is_long_dash).then(|| i + run(t, i, usize::MAX, |c| c == '-'))
}

/// One round of the repeat: the first alternative that matches at `i`.
fn step(t: &[char], i: usize, dash: bool) -> Option<usize> {
    let c = at(t, i)?;
    match c {
        '[' => pair(t, i, ']', 0, 1000),
        '(' => pair(t, i, ')', 0, 1000),
        '{' => pair(t, i, '}', 0, 1000),
        '"' => pair(t, i, '"', 1, 100),
        '\'' => pair(t, i, '\'', 1, 100)
            .or_else(|| is_at(t, i + 1, |next| next == '-' || is_letter(next)).then_some(i + 1)),
        '.' => dots(t, i),
        '-' => dashes(t, i, dash),
        ',' | ';' => is_followed(t, i).then_some(i + 1),
        '!' => {
            let count = run(t, i, usize::MAX, |c| c == '!');
            is_followed(t, i + count - 1).then_some(i + count)
        }
        '?' => (is_followed(t, i) && at(t, i + 1) != Some('?')).then_some(i + 1),
        _ => is_plain(c).then_some(i + 1),
    }
}

/// Where the path that starts at `q` ends. Without a path this is `q`.
pub(super) fn path(t: &[char], q: usize, dash: bool) -> usize {
    if !is_at(t, q, |c| "/?#".contains(c)) {
        return q;
    }
    let mut end = q + 1;
    while let Some(next) = step(t, end, dash) {
        end = next;
    }
    if end == q + 1 && at(t, q) != Some('/') {
        return q;
    }
    end
}
