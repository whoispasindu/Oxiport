//! What only this version of Python can tell.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};

use crate::stop::{Outcome, Stop};

/// Copies the text of an ordinary string. The original code handles all others.
pub fn read(value: &Bound<'_, PyAny>) -> Outcome<String> {
    let text = value
        .cast_exact::<PyString>()
        .map_err(|_| Stop::LeaveToPython)?;
    Ok(text.to_cow().map_err(|_| Stop::LeaveToPython)?.into_owned())
}

/// Whether Python counts a character as a letter, a digit or an underscore.
pub fn is_word(py: Python<'_>, character: char) -> PyResult<bool> {
    Ok(character == '_' || ask(py, character, intern!(py, "isalnum"))?)
}

/// Whether Python counts a character as a decimal digit.
pub fn is_decimal(py: Python<'_>, character: char) -> PyResult<bool> {
    ask(py, character, intern!(py, "isdecimal"))
}

fn ask(py: Python<'_>, character: char, question: &Bound<'_, PyString>) -> PyResult<bool> {
    let text = PyString::new(py, character.encode_utf8(&mut [0; 4]));
    text.call_method0(question)?.extract()
}

/// Normalizes a text.
pub fn normalize(py: Python<'_>, form: &str, text: &str) -> Outcome<String> {
    let module = py.import(intern!(py, "unicodedata"))?;
    read(&module.call_method1(intern!(py, "normalize"), (form, text))?)
}

/// Looks up an HTML entity, such as `&amp;`.
pub fn html_entity(py: Python<'_>, entity: &str) -> Outcome<Option<String>> {
    let module = py.import(intern!(py, "oxiport_ftfy.chardata"))?;
    let entities = module.getattr(intern!(py, "HTML_ENTITIES"))?;
    let entities = entities
        .cast_exact::<PyDict>()
        .map_err(|_| Stop::LeaveToPython)?;
    entities
        .get_item(entity)?
        .map(|value| read(&value))
        .transpose()
}

/// Lets Python decode a numeric character reference.
pub fn html_unescape(py: Python<'_>, reference: &str) -> Outcome<String> {
    let module = py.import(intern!(py, "html"))?;
    read(&module.call_method1(intern!(py, "unescape"), (reference,))?)
}

/// Stops if the program changed the tables of characters to replace or remove.
pub fn check_tables(py: Python<'_>) -> Outcome<()> {
    let module = py.import(intern!(py, "oxiport_ftfy._live"))?;
    if module
        .call_method0(intern!(py, "are_tables_changed"))?
        .extract()?
    {
        return Err(Stop::LeaveToPython);
    }
    Ok(())
}
