//! Keywords for arrays.

use std::cmp::Ordering;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::PyList;

use super::{Any, Schema, is_in_limit};
use crate::keyword::Keyword;
use crate::kinds::Kind;
use crate::stop::{Found, Stop};
use crate::values::{Value, compare_size, elements, list, look, number, sure, truth};
use crate::walk::{Place, Tally, Walk};

impl<'py> Walk<'_, 'py> {
    pub(super) fn check_array(
        &mut self,
        at: Place,
        keyword: Keyword,
        value: Any<'_, 'py>,
        instance: Any<'_, 'py>,
        schema: Schema<'_, 'py>,
    ) -> Found {
        let array = sure(list(instance))?;
        match keyword {
            Keyword::Items => self.has_items(at, value, array, schema),
            Keyword::PrefixItems => self.has_each(at, sure(list(value))?, array),
            Keyword::ItemsDraft3 if self.is_type(at, value, Kind::Object)? => {
                self.has_rest(at, value, array, 0)
            }
            Keyword::ItemsDraft6 if !self.is_type(at, value, Kind::Array)? => {
                self.has_rest(at, value, array, 0)
            }
            Keyword::ItemsDraft3 | Keyword::ItemsDraft6 => {
                self.has_each(at, sure(list(value))?, array)
            }
            Keyword::AdditionalItems => self.has_additional_items(at, value, array, schema),
            Keyword::Contains => self.contains(at, value, array, schema),
            Keyword::ContainsAny => self.contains_any(at, value, array),
            Keyword::UnevaluatedItems | Keyword::UnevaluatedItemsDraft2019 => {
                self.has_no_unevaluated_items(at, keyword, array, schema)
            }
            _ => {
                Ok(is_in_limit(keyword, compare_size(array.len(), value)?)
                    || self.refuse(instance)?)
            }
        }
    }

    /// Checks each element with its own schema.
    fn has_each(
        &mut self,
        at: Place,
        schemas: &Bound<'py, PyList>,
        array: &Bound<'py, PyList>,
    ) -> Found {
        let mut tally = Tally::new(at);
        for (element, schema) in elements(array).zip(elements(schemas)) {
            if tally.ends_with(self.descend(at, &element, &schema)?) {
                return Ok(false);
            }
        }
        Ok(tally.is_valid)
    }

    /// Checks the elements from `start` on with one schema.
    fn has_rest(
        &mut self,
        at: Place,
        schema: Any<'_, 'py>,
        array: &Bound<'py, PyList>,
        start: usize,
    ) -> Found {
        let mut tally = Tally::new(at);
        for element in (start..).map_while(|index| array.get_item(index).ok()) {
            if tally.ends_with(self.descend(at, &element, schema)?) {
                return Ok(false);
            }
        }
        Ok(tally.is_valid)
    }

    fn has_items(
        &mut self,
        at: Place,
        items: Any<'_, 'py>,
        array: &Bound<'py, PyList>,
        schema: Schema<'_, 'py>,
    ) -> Found {
        let prefix = match schema.get_item(intern!(self.py, "prefixItems"))? {
            Some(prefix) => sure(list(&prefix))?.len(),
            None => 0,
        };
        match truth(items) {
            _ if array.len() <= prefix => Ok(true),
            Some(true) => Ok(true),
            Some(false) => self.refuse(array.as_any()),
            None => self.has_rest(at, items, array, prefix),
        }
    }

    fn has_additional_items(
        &mut self,
        at: Place,
        additional: Any<'_, 'py>,
        array: &Bound<'py, PyList>,
        schema: Schema<'_, 'py>,
    ) -> Found {
        let Some(items) = schema.get_item(intern!(self.py, "items"))? else {
            let empty = pyo3::types::PyDict::new(self.py);
            return sure(
                self.is_type(at, empty.as_any(), Kind::Object)?
                    .then_some(true),
            );
        };
        if self.is_type(at, &items, Kind::Object)? {
            return Ok(true);
        }
        let start = sure(list(&items))?.len();
        if self.is_type(at, additional, Kind::Object)? {
            return self.has_rest(at, additional, array, start);
        }
        if sure(truth(additional))? || array.len() <= start {
            return Ok(true);
        }
        self.refuse(array.as_any())
    }

    fn contains(
        &mut self,
        at: Place,
        value: Any<'_, 'py>,
        array: &Bound<'py, PyList>,
        schema: Schema<'_, 'py>,
    ) -> Found {
        let least = schema.get_item(intern!(self.py, "minContains"))?;
        let most = schema.get_item(intern!(self.py, "maxContains"))?;
        for limit in least.iter().chain(&most) {
            sure(number(limit))?;
        }
        self.prepare(at, value)?;
        let mut matches = 0;
        for element in elements(array) {
            if !self.is_valid(at, &element, value)? {
                continue;
            }
            matches += 1;
            if let Some(most) = &most
                && compare_size(matches, most)? == Some(Ordering::Greater)
            {
                return Ok(false);
            }
        }
        let is_enough = match &least {
            Some(least) => compare_size(matches, least)? != Some(Ordering::Less),
            None => matches > 0,
        };
        Ok(is_enough || self.refuse(array.as_any())?)
    }

    fn contains_any(
        &mut self,
        at: Place,
        value: Any<'_, 'py>,
        array: &Bound<'py, PyList>,
    ) -> Found {
        for element in elements(array) {
            if self.nest(1, |walk| walk.is_valid(at, &element, value))? {
                return Ok(true);
            }
        }
        self.refuse(array.as_any())
    }

    /// Makes sure that `evolve` works, which the original calls also if it has nothing to check.
    fn prepare(&mut self, at: Place, schema: Any<'_, 'py>) -> Found<()> {
        match look(schema) {
            Value::Bool(_) => Ok(()),
            Value::Dict(schema) => self.evolve(at, schema).map(drop),
            _ => Err(Stop::Unsure),
        }
    }
}
