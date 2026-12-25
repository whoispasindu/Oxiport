//! The character mapping of UTS #46.

use std::borrow::Cow;

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::data::Mapping;
use crate::stop::{Found, ensure};
use crate::work::Work;

/// Whether `UseSTD3ASCIIRules` allows a character.
fn is_std3(character: char) -> bool {
    !character.is_ascii() || matches!(character, 'a'..='z' | '0'..='9' | '-' | '.')
}

/// The result of the mapping before NFC. Text that stays the same is not copied.
fn map<'a>(work: &Work<'_, '_>, domain: &'a str, std3: bool) -> Found<Cow<'a, str>> {
    let table = work.uts46()?;
    let mut output: Option<String> = None;
    for (at, character) in domain.char_indices() {
        let mapping = table.find(work.py, character)?;
        if matches!(mapping, Mapping::Keep) {
            ensure(!std3 || is_std3(character))?;
            if let Some(output) = &mut output {
                output.push(character);
            }
            continue;
        }
        let output = output.get_or_insert_with(|| domain.get(..at).unwrap_or_default().to_owned());
        if let Mapping::Replace(replacement) = mapping {
            if replacement.is_none() {
                continue;
            }
            let replacement = replacement.cast_exact::<PyString>().map_err(PyErr::from)?;
            let replacement = replacement.to_cow()?;
            ensure(!std3 || replacement.chars().all(is_std3))?;
            output.push_str(&replacement);
        }
    }
    Ok(output.map_or(Cow::Borrowed(domain), Cow::Owned))
}

/// The mapping of a domain. Its result may still have to go through NFC.
fn mapped<'a>(work: &Work<'_, '_>, domain: &'a str, std3: bool) -> Found<Cow<'a, str>> {
    if domain.is_ascii() {
        let lower = domain.to_ascii_lowercase();
        ensure(!std3 || lower.chars().all(is_std3))?;
        return Ok(Cow::Owned(lower));
    }
    map(work, domain, std3)
}

/// The remapped domain, for work in Rust.
pub fn remap<'a>(work: &Work<'_, '_>, domain: &'a str, std3: bool) -> Found<Cow<'a, str>> {
    let result = mapped(work, domain, std3)?;
    if work.is_surely_nfc(&result) {
        return Ok(result);
    }
    let normal = work.normalize(PyString::new(work.py, &result).as_any())?;
    Ok(Cow::Owned(normal.extract()?))
}

/// The remapped domain as Python gets it: the same objects are new or shared as in the original.
pub fn remap_object<'py>(
    work: &Work<'_, 'py>,
    object: &Bound<'py, PyAny>,
    domain: &str,
    std3: bool,
) -> Found<Bound<'py, PyAny>> {
    let result = mapped(work, domain, std3)?;
    let is_sure = work.is_surely_nfc(&result);
    let result = match result {
        Cow::Borrowed(_) => object.clone(),
        Cow::Owned(result) => PyString::new(work.py, &result).into_any(),
    };
    if is_sure {
        return Ok(result);
    }
    work.normalize(&result)
}
