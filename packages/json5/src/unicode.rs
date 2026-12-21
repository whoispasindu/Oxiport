//! Character groups, from the Unicode version of the running Python.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::PyString;

/// What a character may do in JSON5, judged by its Unicode category alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// May start an identifier: `Lu`, `Ll`, `Lt`, `Lm`, `Lo` and `Nl`.
    Start,
    /// May only continue an identifier: `Mn`, `Mc`, `Nd` and `Pc`.
    Continue,
    /// A space: `Zs`.
    Space,
    /// Everything else, `$` included.
    Other,
}

/// Find the group of a character. Only characters outside ASCII ask Python.
pub fn group(ch: char) -> PyResult<Group> {
    match ch {
        'a'..='z' | 'A'..='Z' => Ok(Group::Start),
        '0'..='9' | '_' => Ok(Group::Continue),
        ' ' => Ok(Group::Space),
        '\0'..='\x7f' => Ok(Group::Other),
        _ => Python::attach(|py| from_category(&category(py, ch)?)),
    }
}

fn category(py: Python<'_>, ch: char) -> PyResult<Bound<'_, PyString>> {
    static CATEGORY: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let function = CATEGORY.import(py, "unicodedata", "category")?;
    Ok(function.call1((ch,))?.cast_into()?)
}

fn from_category(name: &Bound<'_, PyString>) -> PyResult<Group> {
    Ok(match &*name.to_cow()? {
        "Lu" | "Ll" | "Lt" | "Lm" | "Lo" | "Nl" => Group::Start,
        "Mn" | "Mc" | "Nd" | "Pc" => Group::Continue,
        "Zs" => Group::Space,
        _ => Group::Other,
    })
}
