//! Keywords that combine schemas.

use pyo3::intern;
use pyo3::prelude::*;

use super::{Any, Schema};
use crate::kinds::Kind;
use crate::stop::Found;
use crate::values::{elements, list, sure};
use crate::walk::{Place, Tally, Walk};

impl<'py> Walk<'_, 'py> {
    pub(super) fn is_all_of(
        &mut self,
        at: Place,
        schemas: Any<'_, 'py>,
        instance: Any<'_, 'py>,
    ) -> Found {
        let mut tally = Tally::new(at);
        for schema in elements(sure(list(schemas))?) {
            if tally.ends_with(self.descend(at, instance, &schema)?) {
                return Ok(false);
            }
        }
        Ok(tally.is_valid)
    }

    pub(super) fn extends(
        &mut self,
        at: Place,
        schemas: Any<'_, 'py>,
        instance: Any<'_, 'py>,
    ) -> Found {
        if self.is_type(at, schemas, Kind::Object)? {
            return self.descend(at, instance, schemas);
        }
        self.is_all_of(at, schemas, instance)
    }

    /// The place of the first schema that accepts the instance. The original looks for all errors until then.
    pub(super) fn first_valid(
        &mut self,
        at: Place,
        schemas: Any<'_, 'py>,
        instance: Any<'_, 'py>,
    ) -> Found<Option<usize>> {
        let at = Place { all: true, ..at };
        for (index, schema) in elements(sure(list(schemas))?).enumerate() {
            if self.nest(1, |walk| walk.descend(at, instance, &schema))? {
                return Ok(Some(index));
            }
        }
        self.refuse(instance)?;
        Ok(None)
    }

    pub(super) fn is_exactly_one_of(
        &mut self,
        at: Place,
        schemas: Any<'_, 'py>,
        instance: Any<'_, 'py>,
    ) -> Found {
        let Some(first) = self.first_valid(at, schemas, instance)? else {
            return Ok(false);
        };
        let mut others = 0;
        for schema in elements(sure(list(schemas))?).skip(first + 1) {
            others += usize::from(self.nest(1, |walk| walk.is_valid(at, instance, &schema))?);
        }
        Ok(others == 0 || self.refuse_both(instance, schemas)?)
    }

    pub(super) fn is_not(
        &mut self,
        at: Place,
        schema: Any<'_, 'py>,
        instance: Any<'_, 'py>,
    ) -> Found {
        Ok(!self.is_valid(at, instance, schema)? || self.refuse_both(instance, schema)?)
    }

    pub(super) fn check_condition(
        &mut self,
        at: Place,
        condition: Any<'_, 'py>,
        instance: Any<'_, 'py>,
        schema: Schema<'_, 'py>,
    ) -> Found {
        let next = if self.is_valid(at, instance, condition)? {
            schema.get_item(intern!(self.py, "then"))?
        } else {
            schema.get_item(intern!(self.py, "else"))?
        };
        next.map_or(Ok(true), |next| self.descend(at, instance, &next))
    }
}
