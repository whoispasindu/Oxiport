//! The file with the strings of all sheets.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PySet, PyString};

use crate::escape::{needs_preserve, push_string};
use crate::output::Output;

/// Writes the elements `<si>`. Gives `false` if the original code has to do it.
pub fn write(
    strings: &Bound<'_, PyAny>,
    names: &Bound<'_, PyDict>,
    files: &[Py<PyAny>],
) -> PyResult<bool> {
    let py = strings.py();
    let Some(mut output) = Output::new(names, files) else {
        return Ok(false);
    };
    let table = strings.getattr(intern!(py, "string_table"))?;
    let array = table.getattr(intern!(py, "string_array"))?;
    let rich = table.getattr(intern!(py, "rich_string_indices"))?;
    let (Ok(array), Ok(rich)) = (array.cast_exact::<PyList>(), rich.cast_exact::<PySet>()) else {
        return Ok(false);
    };
    let mut escaped = String::new();
    for (index, string) in array.iter().enumerate() {
        let is_rich = !rich.is_empty() && rich.contains(index)?;
        let text = string.cast_exact::<PyString>().ok();
        let Some(text) = text.and_then(|text| text.to_cow().ok()) else {
            output.flush()?;
            strings.call_method1(intern!(py, "_write_si"), (&string, is_rich))?;
            continue;
        };
        escaped.clear();
        push_string(&mut escaped, &text, is_rich);
        output
            .text
            .push_str(match (is_rich, needs_preserve(&escaped)) {
                (true, _) => "<si>",
                (false, true) => "<si><t xml:space=\"preserve\">",
                (false, false) => "<si><t>",
            });
        output.text.push_str(&escaped);
        output
            .text
            .push_str(if is_rich { "</si>" } else { "</t></si>" });
        output.flush_if_full()?;
    }
    output.flush()?;
    Ok(true)
}
