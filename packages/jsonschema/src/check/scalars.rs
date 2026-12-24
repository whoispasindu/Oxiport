//! Keywords for types, strings and single values.

use pyo3::prelude::*;
use pyo3::types::PyList;

use super::{Any, is_in_limit};
use crate::equality::{equal, is_unique};
use crate::keyword::Keyword;
use crate::kinds::Kind;
use crate::library::Part;
use crate::stop::{Found, Stop};
use crate::values::{Value, compare_size, elements, list, look, sure, text, truth};
use crate::walk::{Place, Walk};

/// The type with a name. The original raises an error if there is none.
fn kind(name: Any<'_, '_>) -> Found<Kind> {
    sure(Kind::named(&sure(text(name))?.to_cow()?))
}

impl<'py> Walk<'_, 'py> {
    pub(super) fn has_type(
        &mut self,
        at: Place,
        types: Any<'_, 'py>,
        instance: Any<'_, 'py>,
    ) -> Found {
        if text(types).is_some() {
            return Ok(self.is_type(at, instance, kind(types)?)? || self.refuse(instance)?);
        }
        for name in elements(sure(list(types))?) {
            if self.is_type(at, instance, kind(&name)?)? {
                return Ok(true);
            }
        }
        self.refuse(instance)
    }

    pub(super) fn has_type_draft3(
        &mut self,
        at: Place,
        types: Any<'_, 'py>,
        instance: Any<'_, 'py>,
    ) -> Found {
        let one;
        let types = if text(types).is_some() {
            one = PyList::new(self.py, [types])?;
            &one
        } else {
            sure(list(types))?
        };
        self.has_one_type(at, types, instance)
    }

    fn has_one_type(
        &mut self,
        at: Place,
        types: &Bound<'py, PyList>,
        instance: Any<'_, 'py>,
    ) -> Found {
        for each in elements(types) {
            let is_valid = if self.is_type(at, &each, Kind::Object)? {
                self.nest(1, |walk| {
                    walk.descend(Place { all: true, ..at }, instance, &each)
                })?
            } else {
                self.is_type(at, instance, kind(&each)?)?
            };
            if is_valid {
                return Ok(true);
            }
        }
        self.refuse_both(instance, types.as_any())
    }

    pub(super) fn is_allowed(
        &mut self,
        at: Place,
        disallow: Any<'_, 'py>,
        instance: Any<'_, 'py>,
    ) -> Found {
        let at = Place { all: false, ..at };
        let mut is_allowed = true;
        let types: Vec<_> = if text(disallow).is_some() {
            vec![disallow.clone()]
        } else {
            elements(sure(list(disallow))?).collect()
        };
        for each in types {
            let is_known = self.keyword(at, "type")? == Some(Keyword::TypeDraft3);
            sure(is_known.then_some(()))?;
            let types = PyList::new(self.py, [&each])?;
            if self.nest(5, |walk| walk.has_one_type(at, &types, instance))? {
                self.refuse_both(instance, &each)?;
                is_allowed = false;
            }
        }
        Ok(is_allowed)
    }

    pub(super) fn is_one_of(&mut self, values: Any<'_, 'py>, instance: Any<'_, 'py>) -> Found {
        self.rely_on(Part::Equality)?;
        for value in elements(sure(list(values))?) {
            if equal(&mut self.watch, &value, instance)? {
                return Ok(true);
            }
        }
        self.refuse_both(instance, values)
    }

    pub(super) fn is_const(&mut self, value: Any<'_, 'py>, instance: Any<'_, 'py>) -> Found {
        self.rely_on(Part::Equality)?;
        Ok(equal(&mut self.watch, instance, value)? || self.refuse(value)?)
    }

    pub(super) fn has_unique_items(
        &mut self,
        at: Place,
        value: Any<'_, 'py>,
        instance: Any<'_, 'py>,
    ) -> Found {
        if !sure(truth(value))? || !self.is_type(at, instance, Kind::Array)? {
            return Ok(true);
        }
        self.rely_on(Part::Equality)?;
        Ok(is_unique(&mut self.watch, sure(list(instance))?)? || self.refuse(instance)?)
    }

    pub(super) fn has_format(&mut self, name: Any<'_, 'py>, instance: Any<'_, 'py>) -> Found {
        let Some(checker) = &self.format_checker else {
            return Ok(true);
        };
        let table = match &self.format_table {
            Some(table) => table.clone(),
            None => {
                let table = self.core.formats.table(checker)?;
                self.rely_on(Part::Formats)?;
                self.format_table.insert(table).clone()
            }
        };
        let Some(entry) = table.get_item(sure(text(name))?)? else {
            return Ok(true);
        };
        match look(instance) {
            Value::Other => Err(Stop::Unsure),
            Value::Text(text) => {
                self.rely_on(Part::Patterns)?;
                self.core
                    .formats
                    .is_valid(&entry, text, &self.core.patterns)
            }
            _ => sure(self.core.formats.is_known(&entry).then_some(true)),
        }
    }

    /// The keywords that look at strings.
    pub(super) fn check_text(
        &mut self,
        keyword: Keyword,
        value: Any<'_, 'py>,
        instance: Any<'_, 'py>,
    ) -> Found {
        let instance = sure(text(instance))?;
        if keyword != Keyword::Pattern {
            return Ok(is_in_limit(keyword, compare_size(instance.len()?, value)?));
        }
        self.rely_on(Part::Patterns)?;
        self.core.patterns.is_in(sure(text(value))?, instance)
    }
}
