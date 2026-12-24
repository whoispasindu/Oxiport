//! `unevaluatedItems` and `unevaluatedProperties`, which ask what the keywords next to them have looked at.

use std::collections::HashSet;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PySet};

use super::{Any, Schema};
use crate::keyword::Keyword;
use crate::kinds::Kind;
use crate::library::Part;
use crate::stop::Found;
use crate::values::{Value, dict, elements, items, list, look, sure, text, truth};
use crate::walk::{Place, Walk};

/// Which elements of an array were looked at.
#[derive(Debug, Default)]
struct Seen {
    all: bool,
    first: usize,
    others: HashSet<usize>,
}

impl Seen {
    fn has(&self, index: usize) -> bool {
        self.all || index < self.first || self.others.contains(&index)
    }
}

/// Which of the two functions of the original searches, and with which validator.
#[derive(Clone, Copy, Debug)]
struct Search {
    at: Place,
    is_2019: bool,
}

impl<'py> Walk<'_, 'py> {
    pub(super) fn has_no_unevaluated_items(
        &mut self,
        at: Place,
        keyword: Keyword,
        array: &Bound<'py, PyList>,
        schema: Schema<'_, 'py>,
    ) -> Found {
        self.rely_on(Part::Unevaluated)?;
        let search = Search {
            at: Place { all: false, ..at },
            is_2019: keyword == Keyword::UnevaluatedItemsDraft2019,
        };
        let mut seen = Seen::default();
        self.find_items(search, array, schema.as_any(), &mut seen)?;
        let has_seen_all = (0..array.len()).all(|index| seen.has(index));
        Ok(has_seen_all || self.refuse(array.as_any())?)
    }

    pub(super) fn has_no_unevaluated_properties(
        &mut self,
        at: Place,
        keyword: Keyword,
        value: Any<'_, 'py>,
        object: &Bound<'py, PyDict>,
        schema: Schema<'_, 'py>,
    ) -> Found {
        self.rely_on(Part::Unevaluated)?;
        self.rely_on(Part::Patterns)?;
        let search = Search {
            at: Place { all: false, ..at },
            is_2019: keyword == Keyword::UnevaluatedPropertiesDraft2019,
        };
        let seen = PySet::empty(self.py)?;
        self.find_names(search, object, schema.as_any(), &seen)?;
        let at = Place { all: true, ..at };
        let mut is_valid = true;
        for item in items(object) {
            let (name, inner) = item?;
            sure(text(&name))?;
            is_valid &= seen.contains(&name)? || self.descend(at, &inner, value)?;
        }
        Ok(is_valid)
    }

    fn find_items(
        &mut self,
        search: Search,
        array: &Bound<'py, PyList>,
        schema: Any<'_, 'py>,
        seen: &mut Seen,
    ) -> Found<()> {
        let Some(schema) = self.open(search, schema)? else {
            return Ok(());
        };
        let items = schema.get_item(intern!(self.py, "items"))?;
        if items.is_some() && !search.is_2019 {
            seen.all = true;
            return Ok(());
        }
        for (search, target) in self.targets(search, schema)? {
            self.nest(2, |walk| walk.find_items(search, array, &target, seen))?;
        }
        if let Some(items) = items {
            let has_more = schema.contains(intern!(self.py, "additionalItems"))?;
            if has_more || self.is_type(search.at, &items, Kind::Object)? {
                seen.all = true;
                return Ok(());
            }
            seen.first = seen.first.max(sure(list(&items))?.len());
        }
        if !search.is_2019
            && let Some(prefix) = schema.get_item(intern!(self.py, "prefixItems"))?
        {
            seen.first = seen.first.max(sure(list(&prefix))?.len());
        }
        for keyword in ["contains", "unevaluatedItems"] {
            let Some(inner) = schema.get_item(keyword)? else {
                continue;
            };
            for (index, element) in elements(array).enumerate() {
                if self.is_valid(search.at, &element, &inner)? {
                    seen.others.insert(index);
                }
            }
        }
        for branch in self.branches(search, array.as_any(), schema)? {
            self.nest(2, |walk| walk.find_items(search, array, &branch, seen))?;
        }
        Ok(())
    }

    fn find_names(
        &mut self,
        search: Search,
        object: &Bound<'py, PyDict>,
        schema: Any<'_, 'py>,
        seen: &Bound<'py, PySet>,
    ) -> Found<()> {
        let Some(schema) = self.open(search, schema)? else {
            return Ok(());
        };
        for (search, target) in self.targets(search, schema)? {
            self.nest(2, |walk| walk.find_names(search, object, &target, seen))?;
        }
        if search.is_2019 {
            self.add_names_2019(search, object, schema, seen)?;
        } else {
            self.add_names(search, object, schema, seen)?;
        }
        if let Some(patterns) = schema.get_item(intern!(self.py, "patternProperties"))? {
            for item in items(sure(dict(&patterns))?) {
                self.add_matches(&item?.0, object, seen)?;
            }
        }
        if let Some(dependent) = schema.get_item(intern!(self.py, "dependentSchemas"))? {
            for item in items(sure(dict(&dependent))?) {
                let (name, inner) = item?;
                if object.contains(sure(text(&name))?)? {
                    self.nest(2, |walk| walk.find_names(search, object, &inner, seen))?;
                }
            }
        }
        for branch in self.branches(search, object.as_any(), schema)? {
            self.nest(2, |walk| walk.find_names(search, object, &branch, seen))?;
        }
        Ok(())
    }

    /// Adds the names that match a pattern.
    fn add_matches(
        &self,
        pattern: Any<'_, 'py>,
        object: &Bound<'py, PyDict>,
        seen: &Bound<'py, PySet>,
    ) -> Found<()> {
        let pattern = sure(text(pattern))?;
        for item in items(object) {
            let (name, _) = item?;
            if self.core.patterns.is_in(pattern, sure(text(&name))?)? {
                seen.add(name)?;
            }
        }
        Ok(())
    }

    /// Adds the names that `properties` and the keywords for other properties have looked at.
    fn add_names(
        &mut self,
        search: Search,
        object: &Bound<'py, PyDict>,
        schema: Schema<'_, 'py>,
        seen: &Bound<'py, PySet>,
    ) -> Found<()> {
        if let Some(properties) = schema.get_item(intern!(self.py, "properties"))?
            && self.is_type(search.at, &properties, Kind::Object)?
        {
            add_common(&properties, object, seen)?;
        }
        for keyword in ["additionalProperties", "unevaluatedProperties"] {
            let Some(inner) = schema.get_item(keyword)?.filter(|inner| !inner.is_none()) else {
                continue;
            };
            for item in items(object) {
                let (name, value) = item?;
                if self.nest(1, |walk| walk.descend(search.at, &value, &inner))? {
                    seen.add(sure(text(&name))?)?;
                }
            }
        }
        Ok(())
    }

    /// The same for draft 2019-09, which compares only names.
    fn add_names_2019(
        &mut self,
        search: Search,
        object: &Bound<'py, PyDict>,
        schema: Schema<'_, 'py>,
        seen: &Bound<'py, PySet>,
    ) -> Found<()> {
        for keyword in [
            "properties",
            "additionalProperties",
            "unevaluatedProperties",
        ] {
            let Some(inner) = schema.get_item(keyword)? else {
                continue;
            };
            let is_bool = self.is_type(search.at, &inner, Kind::Boolean)?;
            if is_bool && sure(truth(&inner))? {
                add_common(object.as_any(), object, seen)?;
            } else if self.is_type(search.at, &inner, Kind::Object)? {
                add_common(&inner, object, seen)?;
            }
        }
        Ok(())
    }

    /// The schema as a dictionary, or nothing if it is only true or false.
    fn open<'a>(&self, search: Search, schema: Any<'a, 'py>) -> Found<Option<Schema<'a, 'py>>> {
        if self.is_type(search.at, schema, Kind::Boolean)? {
            return Ok(None);
        }
        sure(dict(schema)).map(Some)
    }

    /// What the references in a schema stand for.
    fn targets(
        &mut self,
        search: Search,
        schema: Schema<'_, 'py>,
    ) -> Found<Vec<(Search, Bound<'py, PyAny>)>> {
        let mut found = Vec::new();
        let is_there = |reference: &Bound<'py, PyAny>| !reference.is_none();
        let scope = search.at.scope;
        if let Some(reference) = schema.get_item(intern!(self.py, "$ref"))?.filter(is_there) {
            found.push(self.scopes.lookup(scope, sure(text(&reference))?)?);
        }
        if search.is_2019 {
            if schema.contains(intern!(self.py, "$recursiveRef"))? {
                found.push(self.scopes.lookup_recursive(self.py, scope)?);
            }
        } else if let Some(reference) = schema
            .get_item(intern!(self.py, "$dynamicRef"))?
            .filter(is_there)
        {
            found.push(self.scopes.lookup(scope, sure(text(&reference))?)?);
        }
        let mut targets = Vec::with_capacity(found.len());
        for (target, scope) in found {
            let mut at = Place { scope, ..search.at };
            match look(&target) {
                Value::Dict(schema) => at = self.evolve(at, schema)?,
                other => sure(matches!(other, Value::Bool(_)).then_some(()))?,
            }
            targets.push((Search { at, ..search }, target));
        }
        Ok(targets)
    }

    /// The schemas inside of a schema that count because the instance is valid under them.
    fn branches(
        &mut self,
        search: Search,
        instance: Any<'_, 'py>,
        schema: Schema<'_, 'py>,
    ) -> Found<Vec<Bound<'py, PyAny>>> {
        let mut found = Vec::new();
        if let Some(condition) = schema.get_item(intern!(self.py, "if"))? {
            if self.is_valid(search.at, instance, &condition)? {
                found.push(condition);
                found.extend(schema.get_item(intern!(self.py, "then"))?);
            } else {
                found.extend(schema.get_item(intern!(self.py, "else"))?);
            }
        }
        for keyword in ["allOf", "oneOf", "anyOf"] {
            let Some(parts) = schema.get_item(keyword)? else {
                continue;
            };
            for part in elements(sure(list(&parts))?) {
                if self.nest(1, |walk| walk.descend(search.at, instance, &part))? {
                    found.push(part);
                }
            }
        }
        Ok(found)
    }
}

/// Adds the names that are in both objects.
fn add_common(
    names: Any<'_, '_>,
    object: &Bound<'_, PyDict>,
    seen: &Bound<'_, PySet>,
) -> Found<()> {
    for item in items(sure(dict(names))?) {
        let (name, _) = item?;
        if object.contains(sure(text(&name))?)? {
            seen.add(name)?;
        }
    }
    Ok(())
}
