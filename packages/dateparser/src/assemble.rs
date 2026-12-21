//! Builds compiled Rust `Language` state from Python `Locale` objects.

use pyo3::intern;
use pyo3::prelude::*;

use crate::chars::{text_of, with_chars};
use crate::locale::{Language, LanguageData};
use crate::outcome;
use crate::stop::{Step, Stop};

/// Cached Rust representation attached to a Python `Locale` instance.
#[pyclass(frozen)]
pub struct LanguageState {
    /// Compiled language data for translation and applicability checks.
    pub language: Language,
}

/// Returns the cached `LanguageState` for `locale`, building and storing it on first use.
pub fn language_of(locale: &Bound<'_, PyAny>) -> Step<Py<LanguageState>> {
    let py = locale.py();
    let attr = intern!(py, "_core_state");
    outcome::check_locale(locale)?;
    let current = locale.getattr(attr)?;
    if let Ok(state) = current.cast::<LanguageState>() {
        return Ok(state.clone().unbind());
    }
    if !current.is_none() {
        return Err(Stop::Decline);
    }
    let Some(built) = build(py, locale)? else {
        locale.setattr(attr, false)?;
        return Err(Stop::Decline);
    };
    let obj = Py::new(py, built)?;
    locale.setattr(attr, obj.bind(py))?;
    Ok(obj)
}

fn build(py: Python<'_>, locale: &Bound<'_, PyAny>) -> Step<Option<LanguageState>> {
    let module = py.import(intern!(py, "oxiport_dateparser._language"))?;
    let described = module.call_method1(intern!(py, "describe"), (locale,))?;
    let Ok(data) = described.extract::<LanguageData>() else {
        return Ok(None);
    };
    let letters = text_of(&data.letters);
    match with_chars(py, &[&letters], |_| Ok(Language::new(data))) {
        Ok(language) => Ok(language.map(|language| LanguageState { language })),
        Err(Stop::Decline) => Ok(None),
        Err(err) => Err(err),
    }
}
