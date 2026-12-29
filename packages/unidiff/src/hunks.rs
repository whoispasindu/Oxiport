//! Hunk headers and the line counts within them.

use pyo3::prelude::*;

use crate::objects::{Classes, append};
use crate::read::Input;
use crate::stop::{Found, Stop, Watch};

/// The four counts in the hunk header and the remaining section name.
pub struct Range<'a> {
    pub source: i64,
    pub source_len: i64,
    pub target: i64,
    pub target_len: i64,
    pub section: &'a str,
}

fn number(text: &str) -> Found<Option<(i64, &str)>> {
    let end = text.bytes().take_while(u8::is_ascii_digit).count();
    let tail = text.get(end..).ok_or(Stop::NotMine)?;
    if tail.as_bytes().first().is_some_and(|byte| !byte.is_ascii()) {
        return Err(Stop::NotMine);
    }
    if end == 0 {
        return Ok(None);
    }
    if end > 19 {
        return Err(Stop::NotMine);
    }
    let digit = text.get(..end).ok_or(Stop::NotMine)?;
    Ok(Some((digit.parse().map_err(|_| Stop::NotMine)?, tail)))
}

fn side(text: &str) -> Found<Option<(i64, i64, &str)>> {
    let Some((start, tail)) = number(text)? else {
        return Ok(None);
    };
    if let Some(length) = tail.strip_prefix(',') {
        return Ok(number(length)?.map(|(length, tail)| (start, length, tail)));
    }
    Ok(Some((start, 1, tail)))
}

pub fn numbers(text: &str) -> Found<Option<Range<'_>>> {
    let Some((source, source_len, rest)) = side(text)? else {
        return Ok(None);
    };
    let Some(rest) = rest.strip_prefix(" +") else {
        return Ok(None);
    };
    let Some((target, target_len, rest)) = side(rest)? else {
        return Ok(None);
    };
    let Some(section) = rest.strip_prefix(" @@") else {
        return Ok(None);
    };
    let section = section.strip_prefix(' ').unwrap_or(section);
    Ok(Some(Range {
        source,
        source_len,
        target,
        target_len,
        section: section.split('\n').next().unwrap_or_default(),
    }))
}

/// Each body line has one kind and contributes zero or one line to each side.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Added,
    Removed,
    Context,
    Marker,
    Empty,
}

fn body(text: &str, metadata: bool) -> Found<(Kind, &str)> {
    let kind = match text.as_bytes().first() {
        Some(b'+') => Kind::Added,
        Some(b'-') => Kind::Removed,
        Some(b' ') => Kind::Context,
        Some(b'\\') => Kind::Marker,
        Some(b'\r' | b'\n') if metadata => return Ok((Kind::Context, text)),
        None if metadata => return Ok((Kind::Context, text)),
        Some(b'\r' | b'\n') => {
            let n = if matches!(text.as_bytes().get(1), Some(b'\r' | b'\n')) {
                2
            } else {
                1
            };
            return Ok((Kind::Context, text.get(..n).ok_or(Stop::NotMine)?));
        }
        _ => return Err(Stop::NotMine),
    };
    Ok((kind, text.get(1..).ok_or(Stop::NotMine)?))
}

struct Counts<'py> {
    source: i64,
    target: i64,
    source_end: i64,
    target_end: i64,
    first_source: Option<Bound<'py, PyAny>>,
    first_target: Option<Bound<'py, PyAny>>,
    added: usize,
    removed: usize,
}

impl Counts<'_> {
    fn complete(&self) -> bool {
        self.source == self.source_end && self.target == self.target_end
    }
}

impl<'py> Counts<'py> {
    fn new(hunk: &Bound<'py, PyAny>, range: &Range<'_>) -> Found<Self> {
        let py = hunk.py();
        Ok(Self {
            source: range.source,
            target: range.target,
            source_end: range
                .source
                .checked_add(range.source_len)
                .ok_or(Stop::NotMine)?,
            target_end: range
                .target
                .checked_add(range.target_len)
                .ok_or(Stop::NotMine)?,
            first_source: Some(hunk.getattr(pyo3::intern!(py, "source_start"))?),
            first_target: Some(hunk.getattr(pyo3::intern!(py, "target_start"))?),
            added: 0,
            removed: 0,
        })
    }

    fn step(&mut self, kind: Kind, metadata: bool, py: Python<'py>) -> Found<Numbers<'py>> {
        let mut numbers = Numbers::default();
        if matches!(kind, Kind::Removed | Kind::Context) {
            if !metadata {
                numbers.source = Some(number_object(py, self.first_source.take(), self.source)?);
            }
            self.source = self.source.checked_add(1).ok_or(Stop::NotMine)?;
        }
        if matches!(kind, Kind::Added | Kind::Context) {
            if !metadata {
                numbers.target = Some(number_object(py, self.first_target.take(), self.target)?);
            }
            self.target = self.target.checked_add(1).ok_or(Stop::NotMine)?;
        }
        if self.source > self.source_end || self.target > self.target_end {
            return Err(Stop::NotMine);
        }
        if metadata {
            self.added += usize::from(kind == Kind::Added);
            self.removed += usize::from(kind == Kind::Removed);
        }
        Ok(numbers)
    }
}

fn number_object<'py>(
    py: Python<'py>,
    first: Option<Bound<'py, PyAny>>,
    current: i64,
) -> PyResult<Bound<'py, PyAny>> {
    match first {
        Some(first) => Ok(first),
        None => Ok(current.into_pyobject(py)?.into_any()),
    }
}

/// Line numbers attached to a body line.
#[derive(Default)]
pub struct Numbers<'py> {
    pub source: Option<Bound<'py, PyAny>>,
    pub target: Option<Bound<'py, PyAny>>,
}

pub fn parse<'py>(
    classes: &Classes,
    py: Python<'py>,
    range: Range<'_>,
    input: &mut Input<'_, 'py>,
    metadata: bool,
    watch: &mut Watch,
) -> Found<Bound<'py, PyAny>> {
    let hunk = classes.hunk.bind(py).call1((
        range.source,
        range.source_len,
        range.target,
        range.target_len,
        range.section,
    ))?;
    let mut counts = Counts::new(&hunk, &range)?;
    while let Some(line) = input.next(watch)? {
        let text = line.text()?;
        let (kind, value) = body(&text, metadata)?;
        let numbers = counts.step(kind, metadata, py)?;
        if !metadata {
            append(
                &hunk,
                classes.line(py, kind, line.capture(&text, value), numbers, Some(line.no))?,
            )?;
        }
        if counts.complete() {
            break;
        }
    }
    if !counts.complete() {
        return Err(Stop::NotMine);
    }
    if metadata {
        hunk.setattr(pyo3::intern!(py, "_added"), counts.added)?;
        hunk.setattr(pyo3::intern!(py, "_removed"), counts.removed)?;
    }
    Ok(hunk)
}
