//! Keywords for numbers.

use pyo3::intern;
use pyo3::prelude::*;

use super::{Any, Schema, is_in_limit};
use crate::keyword::Keyword;
use crate::stop::{Found, Stop};
use crate::values::{Number, compare, number, sure, truth};
use crate::walk::Walk;

impl<'py> Walk<'_, 'py> {
    pub(super) fn check_number(
        &mut self,
        keyword: Keyword,
        value: Any<'_, 'py>,
        instance: Any<'_, 'py>,
        schema: Schema<'_, 'py>,
    ) -> Found {
        let is_valid = match keyword {
            Keyword::MultipleOf => is_multiple(instance, value)?,
            _ => {
                let keyword = self.modern(keyword, schema)?;
                is_in_limit(keyword, compare(instance, value)?)
            }
        };
        Ok(is_valid || self.refuse_both(instance, value)?)
    }

    /// The keyword that newer drafts have for a limit of draft 3 or 4.
    fn modern(&self, keyword: Keyword, schema: Schema<'_, 'py>) -> Found<Keyword> {
        let (name, inclusive, exclusive) = match keyword {
            Keyword::MinimumDraft3 => {
                let name = intern!(self.py, "exclusiveMinimum");
                (name, Keyword::Minimum, Keyword::ExclusiveMinimum)
            }
            Keyword::MaximumDraft3 => {
                let name = intern!(self.py, "exclusiveMaximum");
                (name, Keyword::Maximum, Keyword::ExclusiveMaximum)
            }
            _ => return Ok(keyword),
        };
        let is_exclusive = match schema.get_item(name)? {
            Some(value) => sure(truth(&value))?,
            None => false,
        };
        Ok(if is_exclusive { exclusive } else { inclusive })
    }
}

/// Whether a number is a multiple of another one, with the errors of rounding that the original has.
fn is_multiple(instance: Any<'_, '_>, divisor: Any<'_, '_>) -> Found<bool> {
    match (sure(number(instance))?, sure(number(divisor))?) {
        (_, Number::Small(0)) => Err(Stop::Unsure),
        (Number::Small(value), Number::Small(divisor)) => {
            Ok(value.checked_rem(divisor).unwrap_or(0) == 0)
        }
        (Number::Small(value), Number::Real(divisor)) => is_whole(value as f64 / divisor),
        (Number::Real(value), Number::Real(divisor)) => is_whole(value / divisor),
        (Number::Big, Number::Real(_)) => Err(Stop::Unsure),
        (Number::Real(_), _) | (_, Number::Big) | (Number::Big, _) => {
            Ok(!instance.rem(divisor)?.is_truthy()?)
        }
    }
}

fn is_whole(quotient: f64) -> Found<bool> {
    sure(quotient.is_finite().then(|| quotient.trunc() == quotient))
}
