//! Keywords for objects.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PySet, PyString};

use super::{Any, Schema, is_in_limit};
use crate::keyword::Keyword;
use crate::kinds::Kind;
use crate::library::Part;
use crate::stop::Found;
use crate::values::{
    Value, compare_size, dict, elements, has_plain_names, items, list, look, sure, text, truth,
};
use crate::walk::{Place, Tally, Walk};

type Object<'a, 'py> = &'a Bound<'py, PyDict>;

impl<'py> Walk<'_, 'py> {
    pub(super) fn check_object(
        &mut self,
        at: Place,
        keyword: Keyword,
        value: Any<'_, 'py>,
        instance: Any<'_, 'py>,
        schema: Schema<'_, 'py>,
    ) -> Found {
        let object = sure(dict(instance))?;
        sure(has_plain_names(object).then_some(()))?;
        match keyword {
            Keyword::Properties | Keyword::PropertiesDraft3 => {
                self.has_properties(at, keyword, value, object)
            }
            Keyword::PatternProperties => self.has_pattern_properties(at, value, object),
            Keyword::AdditionalProperties => {
                self.has_additional_properties(at, value, object, schema)
            }
            Keyword::PropertyNames => self.has_property_names(at, value, object),
            Keyword::Required => has_all(sure(list(value))?, object),
            Keyword::DependentRequired
            | Keyword::DependentSchemas
            | Keyword::Dependencies
            | Keyword::DependenciesDraft3 => self.has_dependencies(at, keyword, value, object),
            Keyword::UnevaluatedProperties | Keyword::UnevaluatedPropertiesDraft2019 => {
                self.has_no_unevaluated_properties(at, keyword, value, object, schema)
            }
            _ => Ok(is_in_limit(keyword, compare_size(object.len(), value)?)
                || self.refuse(instance)?),
        }
    }

    fn has_properties(
        &mut self,
        at: Place,
        keyword: Keyword,
        properties: Any<'_, 'py>,
        object: Object<'_, 'py>,
    ) -> Found {
        let mut tally = Tally::new(at);
        for item in items(sure(dict(properties))?) {
            let (name, schema) = item?;
            sure(text(&name))?;
            let is_valid = match object.get_item(&name)? {
                Some(value) => self.descend(at, &value, &schema)?,
                None if keyword == Keyword::PropertiesDraft3 => {
                    let required = sure(dict(&schema))?.get_item(intern!(self.py, "required"))?;
                    !required.map_or(Ok(false), |required| sure(truth(&required)))?
                }
                None => true,
            };
            if tally.ends_with(is_valid) {
                return Ok(false);
            }
        }
        Ok(tally.is_valid)
    }

    fn has_pattern_properties(
        &mut self,
        at: Place,
        patterns: Any<'_, 'py>,
        object: Object<'_, 'py>,
    ) -> Found {
        let mut tally = Tally::new(at);
        self.rely_on(Part::Patterns)?;
        for item in items(sure(dict(patterns))?) {
            let (pattern, schema) = item?;
            let pattern = sure(text(&pattern))?;
            for item in items(object) {
                let (name, value) = item?;
                if self.core.patterns.is_in(pattern, sure(text(&name))?)?
                    && tally.ends_with(self.descend(at, &value, &schema)?)
                {
                    return Ok(false);
                }
            }
        }
        Ok(tally.is_valid)
    }

    /// The original keeps the other properties in a set, so the first error is the one of the first name in the set.
    fn has_additional_properties(
        &mut self,
        at: Place,
        additional: Any<'_, 'py>,
        object: Object<'_, 'py>,
        schema: Schema<'_, 'py>,
    ) -> Found {
        let names = self.additional_names(object, schema)?;
        if !self.is_type(at, additional, Kind::Object)? {
            return Ok(sure(truth(additional))? || names.is_empty());
        }
        let mut tally = Tally::new(at);
        for name in names.iter() {
            let value = sure(object.get_item(&name)?)?;
            if tally.ends_with(self.descend(at, &value, additional)?) {
                return Ok(false);
            }
        }
        Ok(tally.is_valid)
    }

    fn additional_names(
        &mut self,
        object: Object<'_, 'py>,
        schema: Schema<'_, 'py>,
    ) -> Found<Bound<'py, PySet>> {
        self.rely_on(Part::Properties)?;
        let properties = schema.get_item(intern!(self.py, "properties"))?;
        let properties = properties
            .as_ref()
            .map(|properties| sure(dict(properties)))
            .transpose()?;
        let patterns = self.joined_patterns(schema)?;
        let names = PySet::empty(self.py)?;
        for item in items(object) {
            let (name, _) = item?;
            let text = sure(text(&name))?;
            let is_listed = properties.map_or(Ok(false), |properties| properties.contains(text))?;
            let is_known = match &patterns {
                Some(patterns) if !is_listed => self.core.patterns.is_in(patterns, text)?,
                _ => is_listed,
            };
            if !is_known {
                names.add(name)?;
            }
        }
        Ok(names)
    }

    /// All patterns of `patternProperties` as one, the way the original joins them.
    fn joined_patterns(&mut self, schema: Schema<'_, 'py>) -> Found<Option<Bound<'py, PyString>>> {
        let Some(patterns) = schema.get_item(intern!(self.py, "patternProperties"))? else {
            return Ok(None);
        };
        self.rely_on(Part::Patterns)?;
        let patterns = sure(dict(&patterns))?;
        let address = patterns.as_ptr() as usize;
        if let Some((_, joined)) = self.joined_patterns.get(&address) {
            return Ok(joined.clone());
        }
        let mut names = Vec::new();
        for item in items(patterns) {
            names.push(sure(text(&item?.0))?.to_cow()?.into_owned());
        }
        let joined = names.join("|");
        let joined = (!joined.is_empty()).then(|| PyString::new(self.py, &joined));
        self.joined_patterns
            .insert(address, (patterns.clone(), joined.clone()));
        Ok(joined)
    }

    fn has_property_names(
        &mut self,
        at: Place,
        schema: Any<'_, 'py>,
        object: Object<'_, 'py>,
    ) -> Found {
        let mut tally = Tally::new(at);
        for item in items(object) {
            if tally.ends_with(self.descend(at, &item?.0, schema)?) {
                return Ok(false);
            }
        }
        Ok(tally.is_valid)
    }

    fn has_dependencies(
        &mut self,
        at: Place,
        keyword: Keyword,
        value: Any<'_, 'py>,
        object: Object<'_, 'py>,
    ) -> Found {
        let mut tally = Tally::new(at);
        for item in items(sure(dict(value))?) {
            let (name, dependency) = item?;
            if !object.contains(sure(text(&name))?)? {
                continue;
            }
            let is_list = match keyword {
                Keyword::DependentRequired => true,
                Keyword::DependentSchemas => false,
                Keyword::Dependencies => self.is_type(at, &dependency, Kind::Array)?,
                _ => !self.is_type(at, &dependency, Kind::Object)?,
            };
            let is_valid = match look(&dependency) {
                Value::Text(name) if keyword == Keyword::DependenciesDraft3 => {
                    sure(self.is_type(at, &dependency, Kind::String)?.then_some(()))?;
                    object.contains(name)?
                }
                _ if is_list => has_all(sure(list(&dependency))?, object)?,
                _ => self.descend(at, object.as_any(), &dependency)?,
            };
            if tally.ends_with(is_valid) {
                return Ok(false);
            }
        }
        Ok(tally.is_valid)
    }
}

/// Whether an object has all names in a list.
fn has_all(names: &Bound<'_, PyList>, object: Object<'_, '_>) -> Found {
    let mut has_all = true;
    for name in elements(names) {
        has_all &= object.contains(sure(text(&name))?)?;
    }
    Ok(has_all)
}
