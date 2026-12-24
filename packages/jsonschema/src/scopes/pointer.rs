//! JSON pointers.

use pyo3::prelude::*;

use super::{Resource, Scope, Scopes};
use crate::specification::Step;
use crate::stop::{Found, Stop};
use crate::values::{Value, look, sure};

impl<'py> Scopes<'_, 'py> {
    /// Does what `Resource.pointer` does.
    pub(super) fn follow(
        &self,
        py: Python<'py>,
        resource: Resource<'py>,
        pointer: &str,
        mut scope: Scope,
    ) -> Found<(Bound<'py, PyAny>, Scope)> {
        let pointer = self.core.referencing.unquote(py, pointer)?;
        let specification = self
            .core
            .referencing
            .specification(resource.specification)?;
        let mut contents = resource.contents;
        let mut steps = Vec::new();
        for part in pointer.split('/').skip(1) {
            let (next, step) = go(&contents, part)?;
            contents = next;
            steps.push(step);
            let is_dict = matches!(look(&contents), Value::Dict(_));
            if !specification.is_schema(&steps, is_dict) {
                continue;
            }
            if let Some(id) = specification.id(&contents)? {
                scope = self.inside(py, scope, &id)?;
                steps.clear();
            }
        }
        Ok((contents, scope))
    }
}

/// Goes one step into a schema.
fn go<'py>(contents: &Bound<'py, PyAny>, part: &str) -> Found<(Bound<'py, PyAny>, Step)> {
    match look(contents) {
        Value::Dict(dict) => {
            let name = part.replace("~1", "/").replace("~0", "~");
            Ok((sure(dict.get_item(&name)?)?, Step::Name(name)))
        }
        Value::List(list) => {
            if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err(Stop::Unsure);
            }
            let index = sure(part.parse().ok())?;
            Ok((list.get_item(index)?, Step::Index(index)))
        }
        _ => Err(Stop::Unsure),
    }
}
