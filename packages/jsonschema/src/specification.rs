//! How the drafts name schemas inside of schemas, as in the library `referencing`.

use std::collections::HashSet;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::stop::{Found, Stop};
use crate::values::{Value, look, sure, text};

/// The function of `referencing.jsonschema` that finds the identifier of a schema.
#[derive(Clone, Copy, Debug)]
enum IdOf {
    Nothing,
    Dollar,
    LegacyDollar,
    Legacy,
}

/// The function of `referencing.jsonschema` that tells where a JSON pointer meets a schema.
#[derive(Clone, Copy, Debug)]
enum Way {
    Plain,
    Items,
    ItemsAndDependencies,
}

/// A step of a JSON pointer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Step {
    Index(usize),
    Name(String),
}

/// One draft.
#[derive(Debug)]
pub struct Specification {
    id_of: IdOf,
    way: Way,
    values: HashSet<String>,
    children: HashSet<String>,
}

impl Specification {
    /// The specification that knows no identifiers.
    pub fn opaque() -> Self {
        Self {
            id_of: IdOf::Nothing,
            way: Way::Plain,
            values: HashSet::new(),
            children: HashSet::new(),
        }
    }

    /// Reads one of the specifications in `referencing.jsonschema`.
    pub fn read(
        specification: &Bound<'_, PyAny>,
        module: &Bound<'_, PyAny>,
    ) -> PyResult<Option<Self>> {
        let function = specification.getattr("id_of")?;
        let id_of = if function.is(&module.getattr("_dollar_id")?) {
            IdOf::Dollar
        } else if function.is(&module.getattr("_legacy_dollar_id")?) {
            IdOf::LegacyDollar
        } else if function.is(&module.getattr("_legacy_id")?) {
            IdOf::Legacy
        } else {
            return Ok(None);
        };
        let function = specification.getattr("maybe_in_subresource")?;
        let name: String = function.getattr("__qualname__")?.extract()?;
        let way = match name.split('.').next() {
            Some("_maybe_in_subresource") => Way::Plain,
            Some("_maybe_in_subresource_crazy_items") => Way::Items,
            Some("_maybe_in_subresource_crazy_items_dependencies") => Way::ItemsAndDependencies,
            _ => return Ok(None),
        };
        Ok(Some(Self {
            id_of,
            way,
            values: names_in(&function, "in_value")?,
            children: names_in(&function, "in_child")?,
        }))
    }

    /// The identifier of a schema.
    pub fn id(&self, schema: &Bound<'_, PyAny>) -> Found<Option<String>> {
        let schema = match (look(schema), self.id_of) {
            (_, IdOf::Nothing) | (Value::Bool(_), IdOf::Dollar | IdOf::LegacyDollar) => {
                return Ok(None);
            }
            (Value::Dict(schema), _) => schema,
            _ => return Err(Stop::Unsure),
        };
        self.id_in(schema)
    }

    /// The identifier of a schema that is a dictionary.
    pub fn id_in(&self, schema: &Bound<'_, PyDict>) -> Found<Option<String>> {
        let py = schema.py();
        let is_legacy = matches!(self.id_of, IdOf::LegacyDollar | IdOf::Legacy);
        let id = match self.id_of {
            IdOf::Nothing => None,
            IdOf::Dollar | IdOf::LegacyDollar => schema.get_item(intern!(py, "$id"))?,
            IdOf::Legacy => schema.get_item(intern!(py, "id"))?,
        };
        let Some(id) = id.filter(|id| !id.is_none()) else {
            return Ok(None);
        };
        if is_legacy && schema.contains(intern!(py, "$ref"))? {
            return Ok(None);
        }
        let id = sure(text(&id))?.to_cow()?;
        Ok((!is_legacy || !id.starts_with('#')).then(|| id.trim_end_matches('#').to_owned()))
    }

    /// Whether the last of the steps leads to a schema.
    pub fn is_schema(&self, steps: &[Step], is_dict: bool) -> bool {
        let mut steps = steps.iter();
        while let Some(step) = steps.next() {
            let Step::Name(name) = step else {
                return false;
            };
            let is_odd = match self.way {
                Way::Plain => false,
                Way::Items => name == "items",
                Way::ItemsAndDependencies => name == "items" || name == "dependencies",
            };
            if is_odd && is_dict {
                return true;
            }
            if !self.values.contains(name)
                && (!self.children.contains(name) || steps.next().is_none())
            {
                return false;
            }
        }
        true
    }
}

/// The set that a function has got from the function around it.
fn names_in(function: &Bound<'_, PyAny>, name: &str) -> PyResult<HashSet<String>> {
    let names: Vec<String> = function
        .getattr("__code__")?
        .getattr("co_freevars")?
        .extract()?;
    let place = names
        .iter()
        .position(|known| known == name)
        .unwrap_or(names.len());
    let cell = function.getattr("__closure__")?.get_item(place)?;
    let found: Vec<String> = PyModule::import(function.py(), "builtins")?
        .getattr("list")?
        .call1((cell.getattr("cell_contents")?,))?
        .extract()?;
    Ok(found.into_iter().collect())
}
