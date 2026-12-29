//! Builds Python expansion results from parsed cron fields.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyList, PySet, PyString, PyTuple};

use crate::fields::{ExpandedCron, ExpandedField, expand_expression};
use crate::stop::{Found, Stop};
use crate::watches::Watches;

/// Expands a plain ASCII cron expression when all fast-path conditions hold.
pub fn expand<'py>(
    watches: &Watches,
    cls: &Bound<'py, PyAny>,
    expr_format: &Bound<'py, PyAny>,
    hash_id: &Bound<'py, PyAny>,
    second_at_beginning: &Bound<'py, PyAny>,
    from_timestamp: &Bound<'py, PyAny>,
    strict: &Bound<'py, PyAny>,
) -> Found<Bound<'py, PyTuple>> {
    let py = cls.py();
    if !cls.is(&watches.croniter_cls) || !hash_id.is_none() || !from_timestamp.is_none() {
        return Err(Stop::NotMine);
    }
    let strict = strict
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true();
    if strict {
        return Err(Stop::NotMine);
    }
    let second_at_beginning = second_at_beginning
        .cast_exact::<PyBool>()
        .map_err(|_| Stop::NotMine)?
        .is_true();
    let text = expr_format
        .cast_exact::<PyString>()
        .map_err(|_| Stop::NotMine)?
        .to_cow()
        .map_err(|_| Stop::NotMine)?;
    watches.check_expand(py)?;
    let parsed = expand_expression(&text, second_at_beginning).ok_or(Stop::NotMine)?;
    build_result(py, &parsed)
}

fn build_result<'py>(py: Python<'py>, parsed: &ExpandedCron) -> Found<Bound<'py, PyTuple>> {
    let expanded = PyList::empty(py);
    let star = pyo3::intern!(py, "*");
    let last = pyo3::intern!(py, "l");
    for field in &parsed.fields {
        let item = match field {
            ExpandedField::All => PyList::new(py, [star])?,
            ExpandedField::Values { values, has_last } => {
                let list = PyList::new(py, values)?;
                if *has_last {
                    list.append(last)?;
                }
                list
            }
        };
        expanded.append(item)?;
    }
    let expressions = PyList::new(py, &parsed.expressions)?;
    let nth = PyDict::new(py);
    let nearest = PySet::empty(py)?;
    Ok(PyTuple::new(
        py,
        [
            expanded.into_any(),
            nth.into_any(),
            expressions.into_any(),
            nearest.into_any(),
        ],
    )?)
}
