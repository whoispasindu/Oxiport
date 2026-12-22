//! The text of the terminal formatters.

use pyo3::prelude::*;

use super::source::{Next, Source};
use super::styles::{Marks, Styles};

/// Which characters end a line.
#[pyclass(eq, eq_int, frozen, from_py_object, module = "oxiport_pygments._core")]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Breaks {
    /// Like `text.split('\n')`, without marks around empty lines.
    Newline,
    /// Like `text.splitlines()`.
    Any,
}

/// Write tokens with colors. Return the text and, if only Python can write the rest, the tokens that are left.
///
/// An error of the token source comes back too, because the text before it has to be written first.
#[pyfunction]
pub fn terminal_text<'py>(
    tokens: &Bound<'py, PyAny>,
    styles: Py<PyAny>,
    breaks: Breaks,
) -> PyResult<(String, Option<Bound<'py, PyAny>>, Option<PyErr>)> {
    let py = tokens.py();
    let source = Source::new(tokens)?;
    let mut styles = Styles::new(styles);
    let mut out = String::new();
    loop {
        let next = source.next(py, |kind, text| {
            match (styles.marks(py, kind)?, breaks) {
                (Some(marks), Breaks::Newline) => add_split(text, &marks, &mut out),
                (Some(marks), Breaks::Any) => add_lines(text, &marks, &mut out),
                (None, _) => out.push_str(text),
            }
            Ok(())
        });
        match next {
            Ok(Next::Token) => {}
            Ok(Next::Done) => return Ok((out, None, None)),
            Ok(Next::Odd(item)) => return Ok((out, Some(source.rest(&item)?), None)),
            Err(error) => return Ok((out, None, Some(error))),
        }
    }
}

fn add_split(text: &str, marks: &Marks, out: &mut String) {
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
        }
        if !line.is_empty() {
            add(line, marks, out);
        }
    }
}

fn add_lines(text: &str, marks: &Marks, out: &mut String) {
    let mut rest = text;
    while !rest.is_empty() {
        let (line, next) = rest.split_at(line_length(rest));
        let without_break = line.strip_suffix('\n');
        add(without_break.unwrap_or(line), marks, out);
        if without_break.is_some() {
            out.push('\n');
        }
        rest = next;
    }
}

fn add(line: &str, marks: &Marks, out: &mut String) {
    out.push_str(&marks.open);
    out.push_str(line);
    out.push_str(&marks.close);
}

/// The length of the first line of a text, with its line break.
fn line_length(text: &str) -> usize {
    let is_break =
        |ch| matches!(ch, '\n'..='\r' | '\x1c'..='\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}');
    let Some((at, ch)) = text.char_indices().find(|(_, ch)| is_break(*ch)) else {
        return text.len();
    };
    let end = at + ch.len_utf8();
    let has_two = ch == '\r' && text.as_bytes().get(end) == Some(&b'\n');
    end + usize::from(has_two)
}
