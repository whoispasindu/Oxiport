//! Rust core of `oxiport-dateparser`.

pub mod absolute;
pub mod assemble;
pub mod chars;
pub mod clean;
pub mod daypart;
pub mod directive;
pub mod engine;
pub mod finder;
pub mod guard;
mod home;
pub mod locale;
pub mod matcher;
pub mod moment;
pub mod options;
mod outcome;
pub mod pattern;
pub mod relative;
pub mod resolve;
pub mod rule;
pub mod stop;
pub mod tokens;
pub mod words;
pub mod zones;

use pyo3::prelude::*;
use pyo3::types::PyBool;

use crate::chars::{string_of, with_chars};
use crate::stop::{Step, Stop};

fn into_option<T>(result: Step<T>) -> PyResult<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(Stop::Decline) => Ok(None),
        Err(Stop::Raise(err)) => Err(err),
    }
}

#[pyfunction]
fn prepare(py: Python<'_>) -> PyResult<()> {
    guard::record(py)?;
    outcome::prepare(py)
}

#[pyfunction]
fn get_date_data(
    parser: &Bound<'_, PyAny>,
    text: &Bound<'_, PyAny>,
    formats: &Bound<'_, PyAny>,
) -> PyResult<Option<Py<PyAny>>> {
    into_option(engine::date_data(parser, text, formats))
}

#[pyfunction]
fn is_applicable(
    locale: &Bound<'_, PyAny>,
    text: &Bound<'_, PyAny>,
    settings: &Bound<'_, PyAny>,
) -> PyResult<Option<bool>> {
    into_option(run_is_applicable(locale, text, settings))
}

fn run_is_applicable(
    locale: &Bound<'_, PyAny>,
    text: &Bound<'_, PyAny>,
    settings: &Bound<'_, PyAny>,
) -> Step<bool> {
    let py = locale.py();
    guard::check(py)?;
    outcome::check_locale_call(locale, settings)?;
    let chars_text = outcome::extract_text(text)?;
    let state = assemble::language_of(locale)?;
    with_chars(py, &[&chars_text], |chars| {
        state
            .bind(py)
            .get()
            .language
            .is_applicable(chars, &chars_text)
    })
}

#[pyfunction]
fn translate(
    locale: &Bound<'_, PyAny>,
    text: &Bound<'_, PyAny>,
    keep_formatting: &Bound<'_, PyAny>,
    settings: &Bound<'_, PyAny>,
    alternative: &Bound<'_, PyAny>,
) -> PyResult<Option<(Option<String>,)>> {
    into_option(run_translate(
        locale,
        text,
        keep_formatting,
        settings,
        alternative,
    ))
}

fn run_translate(
    locale: &Bound<'_, PyAny>,
    text: &Bound<'_, PyAny>,
    keep_formatting: &Bound<'_, PyAny>,
    settings: &Bound<'_, PyAny>,
    alternative: &Bound<'_, PyAny>,
) -> Step<(Option<String>,)> {
    let py = locale.py();
    guard::check(py)?;
    outcome::check_locale_call(locale, settings)?;
    let keep = options::exact_bool(keep_formatting)?;
    let alt = outcome::extract_usize(alternative)?;
    let chars_text = outcome::extract_text(text)?;
    let state = assemble::language_of(locale)?;
    let out = with_chars(py, &[&chars_text], |chars| {
        state
            .bind(py)
            .get()
            .language
            .translate(chars, &chars_text, keep, alt)
    })?;
    Ok((out.map(|t| string_of(&t)),))
}

#[pyfunction]
fn find_zone(py: Python<'_>, text: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    match run_find_zone(py, text) {
        Ok(value) => Ok(value),
        Err(Stop::Decline) => Ok(py.None()),
        Err(Stop::Raise(err)) => Err(err),
    }
}

fn run_find_zone(py: Python<'_>, text: &Bound<'_, PyAny>) -> Step<Py<PyAny>> {
    guard::check(py)?;
    let chars_text = outcome::extract_text(text)?;
    let table = zones::zones(py)?;
    let hit = with_chars(py, &[&chars_text], |chars| table.find(chars, &chars_text))?;
    let Some(hit) = hit else {
        return Ok(PyBool::new(py, false).to_owned().into_any().unbind());
    };
    let zone = table.zone(hit.zone).ok_or(Stop::Decline)?;
    let tuple = (hit.start, hit.stop, zone.name.as_str(), zone.offset).into_pyobject(py)?;
    Ok(tuple.into_any().unbind())
}

#[pyfunction]
fn sanitize(py: Python<'_>, text: &Bound<'_, PyAny>) -> PyResult<Option<String>> {
    into_option(run_sanitize(py, text))
}

fn run_sanitize(py: Python<'_>, text: &Bound<'_, PyAny>) -> Step<String> {
    guard::check(py)?;
    let chars_text = outcome::extract_text(text)?;
    let cleaner = clean::cleaner()?;
    let out = with_chars(py, &[&chars_text], |chars| {
        cleaner.sanitize(chars, &chars_text)
    })?;
    Ok(string_of(&out))
}

#[pymodule]
mod _core {
    use pyo3::prelude::*;

    #[pymodule_export]
    use super::home::is_home;
    #[pymodule_export]
    use super::{find_zone, get_date_data, is_applicable, prepare, sanitize, translate};

    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add("__version__", env!("CARGO_PKG_VERSION"))
    }
}
