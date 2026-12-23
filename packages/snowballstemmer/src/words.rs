//! Stemming one word, or all words of a list.

use pyo3::prelude::*;
use pyo3::pybacked::PyBackedStr;
use pyo3::types::{PyList, PyString, PyTuple};

use crate::job::Job;
use crate::machine::{Machine, Step};

/// Longer words are left to Python, which can be interrupted while it works on them.
const LONGEST: usize = 100_000;
/// The most words, and about the most bytes, taken out of Python at a time.
const BATCH_WORDS: usize = 8192;
const BATCH_BYTES: usize = 1 << 17;
/// Less work than this is not worth giving up the GIL for.
const DETACH_WORDS: usize = 512;
const DETACH_BYTES: usize = 1 << 13;

/// The text of an exact `str` without lone surrogates and not too long.
fn text(word: &Bound<'_, PyAny>) -> Option<PyBackedStr> {
    let word = word.cast_exact::<PyString>().ok()?;
    let text = PyBackedStr::try_from(word.clone()).ok()?;
    (text.len() <= LONGEST).then_some(text)
}

/// Stems a word and returns the new text, or `None` if the word stays as it is.
fn stem(
    machine: &mut Machine,
    job: fn(&mut Machine) -> Step<bool>,
    word: &str,
) -> Step<Option<String>> {
    machine.set_current(word);
    job(machine)?;
    Ok(machine.is_changed.then(|| machine.text.iter().collect()))
}

fn object<'py>(word: &Bound<'py, PyAny>, stem: Option<String>) -> Bound<'py, PyAny> {
    match stem {
        Some(stem) => PyString::new(word.py(), &stem).into_any(),
        None => word.clone(),
    }
}

pub fn one<'py>(
    job: &Job<'_, 'py>,
    word: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let Some(text) = text(word) else {
        return Ok(None);
    };
    let Some(mut machine) = job.machine()? else {
        return Ok(None);
    };
    let Ok(stem) = stem(&mut machine, job.language().run, &text) else {
        return Ok(None);
    };
    let result = object(word, stem);
    job.store(&machine, &result)?;
    Ok(Some(result))
}

/// The words of an exact list or tuple, taken before any of them is looked at.
fn items<'py>(words: &Bound<'py, PyAny>) -> Option<Vec<Bound<'py, PyAny>>> {
    if let Ok(list) = words.cast_exact::<PyList>() {
        Some(list.iter().collect())
    } else {
        let tuple = words.cast_exact::<PyTuple>().ok()?;
        Some(tuple.iter().collect())
    }
}

/// How many words from the start go into the next batch, and their texts.
fn batch(words: &[Bound<'_, PyAny>]) -> Option<(Vec<PyBackedStr>, usize)> {
    let mut texts = Vec::with_capacity(words.len().min(BATCH_WORDS));
    let mut bytes = 0;
    for word in words.iter().take(BATCH_WORDS) {
        let text = text(word)?;
        bytes += text.len();
        texts.push(text);
        if bytes >= BATCH_BYTES {
            break;
        }
    }
    Some((texts, bytes))
}

/// Nothing is stored on the object before the last word is done, so Python can start over at any point.
pub fn many<'py>(
    job: &Job<'_, 'py>,
    words: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyList>>> {
    let py = words.py();
    let Some(words) = items(words) else {
        return Ok(None);
    };
    let Some(mut machine) = job.machine()? else {
        return Ok(None);
    };
    let run = job.language().run;
    let mut results = Vec::with_capacity(words.len());
    while results.len() < words.len() {
        let rest = words.get(results.len()..).unwrap_or_default();
        let Some((texts, bytes)) = batch(rest) else {
            return Ok(None);
        };
        let mut work = || -> Step<Vec<Option<String>>> {
            texts
                .iter()
                .map(|text| stem(&mut machine, run, text))
                .collect()
        };
        let is_long = texts.len() >= DETACH_WORDS || bytes >= DETACH_BYTES;
        let stems = if is_long { py.detach(work) } else { work() };
        let Ok(stems) = stems else {
            return Ok(None);
        };
        results.extend(
            rest.iter()
                .zip(stems)
                .map(|(word, stem)| object(word, stem)),
        );
        py.check_signals()?;
        if is_long && !job.is_untouched()? {
            return Ok(None);
        }
    }
    if let Some(last) = results.last() {
        job.store(&machine, last)?;
    }
    PyList::new(py, results).map(Some)
}
