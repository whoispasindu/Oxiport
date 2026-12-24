//! The whole job: text in, text out.

use pyo3::prelude::*;
use pyo3::pybacked::PyBackedStr;

use crate::beautifier::Beautifier;
use crate::output::Output;
use crate::settings::Settings;
use crate::stop::{Halt, Step};
use crate::tokenizer::Tokenizer;

/// `Beautifier.beautify`, or `None` when the original code has to do it.
///
/// `source` is what the caller gave and `text` is what the unpackers made of it.
#[pyfunction]
pub fn beautify(
    py: Python<'_>,
    source: &Bound<'_, PyAny>,
    text: &Bound<'_, PyAny>,
    options: &Bound<'_, PyAny>,
) -> PyResult<Option<String>> {
    let (Ok(source), Ok(text), Ok(settings)) = (
        source.extract::<PyBackedStr>(),
        text.extract::<PyBackedStr>(),
        options.extract::<Settings>(),
    ) else {
        return Ok(None);
    };
    if !settings.is_known() {
        return Ok(None);
    }
    crate::chars::prepare(py, &text)?;
    match py.detach(|| work(&source, &text, &settings)) {
        Ok(code) => Ok(Some(code)),
        Err(Halt::Decline) => Ok(None),
        Err(Halt::Error(error)) => Err(error),
    }
}

/// The first line break of the text, or `\n`.
fn first_break(source: &str) -> &str {
    let Some(at) = source.find(crate::chars::is_newline) else {
        return "\n";
    };
    let rest = source.get(at..).unwrap_or_default();
    let length = if rest.starts_with("\r\n") {
        2
    } else {
        rest.chars().next().map_or(0, char::len_utf8)
    };
    rest.get(..length).unwrap_or("\n")
}

fn work(source: &str, text: &str, settings: &Settings) -> Step<String> {
    let eol = if settings.eol == "auto" {
        first_break(source)
    } else {
        &settings.eol
    };
    let base_length = source.len() - source.trim_start_matches(['\t', ' ']).len();
    let base = source.get(..base_length).unwrap_or_default();
    let tokens = Tokenizer::new(text, settings).tokenize()?;
    let output = Output::new(settings, base);
    Beautifier::new(settings, tokens, output).run(eol)
}
