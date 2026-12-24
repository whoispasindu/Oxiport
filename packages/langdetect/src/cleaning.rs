//! `Detector.append`: URLs and mail addresses become spaces, Vietnamese letters are joined with their marks, and
//! runs of spaces become one space.

use pyo3::prelude::*;
use pyo3::types::{PySlice, PyString};

use crate::points::{self, SPACE};
use crate::tables::Tables;

/// From this many characters on, other threads may run while the text is cleaned.
pub const LONG: usize = 5000;

/// How much of the end of a cut text can change what is kept: a whole URL, then a mail address, then a mark.
const REACH: usize = 3000;

fn is(point: u32, test: impl FnOnce(char) -> bool) -> bool {
    char::from_u32(point).is_some_and(test)
}

/// `[-_0-9A-Za-z]`
fn is_domain(point: u32) -> bool {
    is(point, |c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// `[-_.0-9A-Za-z]`
fn is_local(point: u32) -> bool {
    point == '.' as u32 || is_domain(point)
}

fn is_url(point: u32) -> bool {
    is_local(point) || is(point, |c| "?&~;+=/#".contains(c))
}

fn run(text: &[u32], start: usize, most: usize, test: fn(u32) -> bool) -> usize {
    let rest = text.get(start..).unwrap_or_default();
    rest.iter().take(most).take_while(|&&p| test(p)).count()
}

fn starts(text: &[u32], at: usize, word: &str) -> bool {
    let rest = text.get(at..).unwrap_or_default();
    rest.len() >= word.len()
        && rest
            .iter()
            .zip(word.bytes())
            .all(|(&p, b)| p == u32::from(b))
}

/// Where the URL that starts at `at` ends.
fn url_end(text: &[u32], at: usize) -> Option<usize> {
    if !starts(text, at, "http") {
        return None;
    }
    let colon = at + 4 + usize::from(starts(text, at + 4, "s"));
    if !starts(text, colon, "://") {
        return None;
    }
    let length = run(text, colon + 3, 2076, is_url);
    (length > 0).then_some(colon + 3 + length)
}

fn remove_urls(text: Vec<u32>) -> Vec<u32> {
    let mut kept = Vec::with_capacity(text.len());
    let mut at = 0;
    while let Some(&point) = text.get(at) {
        if let Some(end) = url_end(&text, at) {
            kept.push(SPACE);
            at = end;
        } else {
            kept.push(point);
            at += 1;
        }
    }
    kept
}

/// Where the domain of a mail address ends. The first part takes what it can, then gives back until the second part,
/// which may also hold dots, has at least one character.
fn domain_end(text: &[u32], start: usize) -> Option<usize> {
    let first = run(text, start, 255, is_domain);
    if first == 0 {
        return None;
    }
    let second = run(text, start + first, 255, is_local);
    if second > 0 {
        return Some(start + first + second);
    }
    (first > 1).then_some(start + first)
}

/// Where the mail address around the `@` at `at` starts and ends, not before `from`.
fn mail(text: &[u32], at: usize, from: usize) -> Option<(usize, usize)> {
    let before = text.get(from..at)?;
    let length = before
        .iter()
        .rev()
        .take(64)
        .take_while(|&&p| is_local(p))
        .count();
    if length == 0 {
        return None;
    }
    Some((at - length, domain_end(text, at + 1)?))
}

fn remove_mails(text: Vec<u32>) -> Vec<u32> {
    let mut kept = Vec::with_capacity(text.len());
    let mut done = 0;
    for (at, &point) in text.iter().enumerate() {
        if point != '@' as u32 || at < done {
            continue;
        }
        if let Some((start, end)) = mail(&text, at, done) {
            kept.extend_from_slice(text.get(done..start).unwrap_or_default());
            kept.push(SPACE);
            done = end;
        }
    }
    kept.extend_from_slice(text.get(done..).unwrap_or_default());
    kept
}

/// `NGram.normalize_vi`
fn join_marks(tables: &Tables, text: &[u32]) -> Vec<u32> {
    let mut joined = Vec::with_capacity(text.len());
    let mut rest = text.iter().copied().peekable();
    while let Some(point) = rest.next() {
        let mark = rest
            .peek()
            .and_then(|next| tables.marks.iter().position(|m| m == next));
        let letter = tables.vietnamese.iter().position(|&l| l == point);
        let both = mark.zip(letter).and_then(|(mark, letter)| {
            let row = tables.combined.get(mark)?;
            row.get(letter).copied()
        });
        if both.is_some() {
            rest.next();
        }
        joined.push(both.unwrap_or(point));
    }
    joined
}

/// `None` if so little is left of a text that `is_cut` that its missing end matters.
fn clean(tables: &Tables, text: Vec<u32>, limit: usize, is_cut: bool) -> Option<Vec<u32>> {
    let text = join_marks(tables, &remove_mails(remove_urls(text)));
    if is_cut && text.len() < limit.saturating_add(REACH) {
        return None;
    }
    let mut previous = 0;
    let mut kept = Vec::with_capacity(limit.min(text.len()));
    for &point in text.iter().take(limit) {
        if point != SPACE || previous != SPACE {
            kept.push(point);
        }
        previous = point;
    }
    Some(kept)
}

/// What `append` adds to `Detector.text`.
#[pyfunction]
pub fn append<'py>(
    py: Python<'py>,
    tables: &Tables,
    text: &Bound<'py, PyString>,
    limit: i64,
) -> PyResult<Bound<'py, PyString>> {
    let limit = usize::try_from(limit).unwrap_or(0);
    let length = text.len()?;
    let mut size = limit.saturating_mul(4).saturating_add(4 * REACH);
    loop {
        let is_cut = size < length;
        let part = if is_cut {
            let end = isize::try_from(size)?;
            text.get_item(PySlice::new(py, 0, end, 1))?.cast_into()?
        } else {
            text.clone()
        };
        let part = points::read(&part)?;
        let kept = if part.len() > LONG {
            py.detach(|| clean(tables, part, limit, is_cut))
        } else {
            clean(tables, part, limit, is_cut)
        };
        if let Some(kept) = kept {
            return points::write(py, &kept);
        }
        py.check_signals()?;
        size = size.saturating_mul(4);
    }
}
