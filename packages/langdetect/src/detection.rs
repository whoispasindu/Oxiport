//! `Detector._detect_block`.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString};

use crate::cleaning::LONG;
use crate::grams::{extract, letters, without_latin};
use crate::model::Model;
use crate::points;
use crate::sampling::{self, Settings};
use crate::tables::Tables;
use crate::twister::Twister;

/// The cleaned text if it changed, then the probabilities and the generator, which are `None` for a text without
/// features.
type Detected<'py> = (
    Option<Bound<'py, PyString>>,
    Option<Bound<'py, PyList>>,
    Option<Twister>,
);

/// The words that `random.Random.seed` makes of the bytes of its number.
fn key_words(key: &[u8]) -> Vec<u32> {
    let (chunks, _) = key.as_chunks::<4>();
    chunks
        .iter()
        .map(|chunk| u32::from_le_bytes(*chunk))
        .collect()
}

/// Returns `None` if the original code has to do the work.
#[pyfunction]
pub fn detect<'py>(
    py: Python<'py>,
    tables: &Tables,
    model: &Model,
    text: &Bound<'py, PyString>,
    kanji: &Bound<'py, PyAny>,
    settings: Settings,
    key: &[u8],
) -> PyResult<Option<Detected<'py>>> {
    let Ok(kanji) = kanji.cast::<PyDict>() else {
        return Ok(None);
    };
    let mut text = points::read(text)?;
    let mut cleaned = None;
    if let Some(shorter) = without_latin(&text) {
        cleaned = Some(points::write(py, &shorter)?);
        text = shorter;
    }
    let is_long = text.len() > LONG;
    let Some(letters) = letters(tables, kanji, &text)? else {
        return Ok(None);
    };
    let words = if is_long {
        py.detach(|| extract(model, &letters))
    } else {
        extract(model, &letters)
    };
    if words.is_empty() {
        return Ok(Some((cleaned, None, None)));
    }
    let mut twister = Twister::new(&key_words(key));
    let Some(mean) = sampling::run(py, tables, model, &words, &settings, &mut twister, is_long)?
    else {
        return Ok(None);
    };
    Ok(Some((cleaned, Some(PyList::new(py, mean)?), Some(twister))))
}
