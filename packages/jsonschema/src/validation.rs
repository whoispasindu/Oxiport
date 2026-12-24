//! Checks schemas, and data together with its schema, without a validator in Python.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::PyType;

use crate::library::Core;
use crate::scopes::{Scopes, Source};
use crate::stop::{Found, Stop};
use crate::values::{Value, dict, look, sure};
use crate::walk::{Class, Walk};

/// The answers of `validate`.
const SCHEMA_IS_VALID: u8 = 1;
const ALL_IS_VALID: u8 = 2;

/// What is known about a schema and an instance, before there is a validator.
pub fn validate<'py>(
    core: &Core,
    object: &Bound<'py, PyType>,
    instance: &Bound<'py, PyAny>,
    schema: &Bound<'py, PyAny>,
    format_checker: &Bound<'py, PyAny>,
) -> Found<u8> {
    core.check(object.py())?;
    let rules = core.rules(object)?;
    let class = rules.get().class(core, object)?;
    rules.get().check_schema_function(object)?;
    if !is_valid_schema(core, class, schema, None)? {
        return Ok(0);
    }
    let class = rules.get().class(core, object)?;
    match is_valid(core, class, instance, schema, format_checker) {
        Ok(true) => Ok(ALL_IS_VALID),
        Ok(false) | Err(Stop::Unsure) => Ok(SCHEMA_IS_VALID),
        Err(error) => Err(error),
    }
}

/// Does what `check_schema` does. Without a format checker, it takes the one of the class.
pub fn is_valid_schema<'py>(
    core: &Core,
    class: Class<'py>,
    schema: &Bound<'py, PyAny>,
    format_checker: Option<&Bound<'py, PyAny>>,
) -> Found {
    let py = schema.py();
    let meta_schema = class.object.getattr(intern!(py, "META_SCHEMA"))?;
    let dialect = sure(dict(&meta_schema))?.get_item(intern!(py, "$schema"))?;
    let other = dialect
        .map(|dialect| core.validator_for(&dialect))
        .transpose()?
        .flatten();
    let class = match other {
        Some(object) if !object.is(&class.object) => {
            core.rules(&object)?.get().class(core, &object)?
        }
        _ => class,
    };
    let format_checker = match format_checker {
        Some(checker) => checker.clone(),
        None => class.object.getattr(intern!(py, "FORMAT_CHECKER"))?,
    };
    is_valid(core, class, schema, &meta_schema, &format_checker)
}

/// Makes a validator without the Python object and asks whether the instance is valid.
fn is_valid<'py>(
    core: &Core,
    class: Class<'py>,
    instance: &Bound<'py, PyAny>,
    schema: &Bound<'py, PyAny>,
    format_checker: &Bound<'py, PyAny>,
) -> Found {
    let (specification, hides) = (class.specification, class.is_legacy);
    core.referencing.specification(specification)?.id(schema)?;
    let scopes = Scopes::new(core, Source::Schema(schema.clone(), specification));
    let mut walk = Walk::new(core, class, scopes, format_checker);
    let is_valid = match look(schema) {
        Value::Bool(is_valid) => is_valid,
        Value::Dict(schema) => walk
            .first_unknown(walk.start(), instance, schema, hides, (0, None))?
            .is_none(),
        _ => return Err(Stop::Unsure),
    };
    walk.finish()?;
    Ok(is_valid)
}
