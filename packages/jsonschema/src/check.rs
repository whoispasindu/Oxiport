//! The keywords. Each function gives the same answer as the one of the original.

mod arrays;
mod combine;
mod numbers;
mod objects;
mod scalars;
mod unevaluated;

use std::cmp::Ordering;

use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::keyword::Keyword;
use crate::kinds::Kind;
use crate::stop::Found;
use crate::walk::{Place, Walk};

type Any<'a, 'py> = &'a Bound<'py, PyAny>;
type Schema<'a, 'py> = &'a Bound<'py, PyDict>;

impl<'py> Walk<'_, 'py> {
    /// Checks a keyword.
    pub fn check(
        &mut self,
        at: Place,
        keyword: Keyword,
        value: Any<'_, 'py>,
        instance: Any<'_, 'py>,
        schema: Schema<'_, 'py>,
    ) -> Found {
        let kind = match keyword {
            Keyword::Items
            | Keyword::ItemsDraft3
            | Keyword::ItemsDraft6
            | Keyword::PrefixItems
            | Keyword::AdditionalItems
            | Keyword::Contains
            | Keyword::ContainsAny
            | Keyword::UnevaluatedItems
            | Keyword::UnevaluatedItemsDraft2019
            | Keyword::MinItems
            | Keyword::MaxItems => Kind::Array,
            Keyword::Properties
            | Keyword::PropertiesDraft3
            | Keyword::PatternProperties
            | Keyword::AdditionalProperties
            | Keyword::PropertyNames
            | Keyword::Required
            | Keyword::DependentRequired
            | Keyword::DependentSchemas
            | Keyword::Dependencies
            | Keyword::DependenciesDraft3
            | Keyword::UnevaluatedProperties
            | Keyword::UnevaluatedPropertiesDraft2019
            | Keyword::MinProperties
            | Keyword::MaxProperties => Kind::Object,
            Keyword::Minimum
            | Keyword::Maximum
            | Keyword::ExclusiveMinimum
            | Keyword::ExclusiveMaximum
            | Keyword::MinimumDraft3
            | Keyword::MaximumDraft3
            | Keyword::MultipleOf => Kind::Number,
            Keyword::Pattern | Keyword::MinLength | Keyword::MaxLength => Kind::String,
            _ => return self.check_any(at, keyword, value, instance, schema),
        };
        if !self.is_type(at, instance, kind)? {
            return Ok(true);
        }
        match kind {
            Kind::Array => self.check_array(at, keyword, value, instance, schema),
            Kind::Object => self.check_object(at, keyword, value, instance, schema),
            Kind::Number => self.check_number(keyword, value, instance, schema),
            _ => self.check_text(keyword, value, instance),
        }
    }

    /// The keywords that look at all kinds of instances.
    fn check_any(
        &mut self,
        at: Place,
        keyword: Keyword,
        value: Any<'_, 'py>,
        instance: Any<'_, 'py>,
        schema: Schema<'_, 'py>,
    ) -> Found {
        match keyword {
            Keyword::Reference => self.refer(at, instance, value),
            Keyword::RecursiveRef => {
                let (schema, scope) = self.scopes.lookup_recursive(self.py, at.scope)?;
                self.descend_to(Place { scope, ..at }, instance, &schema)
            }
            Keyword::Type => self.has_type(at, value, instance),
            Keyword::TypeDraft3 => self.has_type_draft3(at, value, instance),
            Keyword::Disallow => self.is_allowed(at, value, instance),
            Keyword::Extends => self.extends(at, value, instance),
            Keyword::Enum => self.is_one_of(value, instance),
            Keyword::Const => self.is_const(value, instance),
            Keyword::Format => self.has_format(value, instance),
            Keyword::UniqueItems => self.has_unique_items(at, value, instance),
            Keyword::AllOf => self.is_all_of(at, value, instance),
            Keyword::AnyOf => Ok(self.first_valid(at, value, instance)?.is_some()),
            Keyword::OneOf => self.is_exactly_one_of(at, value, instance),
            Keyword::Not => self.is_not(at, value, instance),
            _ => self.check_condition(at, value, instance, schema),
        }
    }
}

/// Whether a keyword accepts a size or number that compares like this with its value.
fn is_in_limit(keyword: Keyword, order: Option<Ordering>) -> bool {
    match keyword {
        Keyword::Minimum | Keyword::MinItems | Keyword::MinLength | Keyword::MinProperties => {
            order != Some(Ordering::Less)
        }
        Keyword::ExclusiveMinimum => !matches!(order, Some(Ordering::Less | Ordering::Equal)),
        Keyword::ExclusiveMaximum => !matches!(order, Some(Ordering::Greater | Ordering::Equal)),
        _ => order != Some(Ordering::Greater),
    }
}
