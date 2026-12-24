//! The original puts values into messages, also if nobody sees the message.

use pyo3::intern;
use pyo3::prelude::*;

use super::Walk;
use crate::stop::{Found, Stop};
use crate::values::{Value, elements, items, look, sure};

/// How deep a value in a message may be nested.
const DEEPEST_VALUE: usize = 40;
/// The size from which on values in messages are remembered.
const LARGE: usize = 8;
/// Python shows larger numbers than this one only up to a limit that can be changed.
const LONGEST_NUMBER: usize = 2000;

impl<'py> Walk<'_, 'py> {
    /// The instance is wrong. The original shows it in the message, also if nobody sees the message.
    pub fn refuse(&mut self, instance: &Bound<'py, PyAny>) -> Found {
        self.show(instance, 0)?;
        Ok(false)
    }

    /// The same for a message that shows two values.
    pub fn refuse_both(
        &mut self,
        instance: &Bound<'py, PyAny>,
        value: &Bound<'py, PyAny>,
    ) -> Found {
        self.show(value, 0)?;
        self.refuse(instance)
    }

    /// Makes sure that `repr` does not give an error.
    fn show(&mut self, value: &Bound<'py, PyAny>, depth: usize) -> Found<()> {
        self.watch.step(self.py)?;
        let size = match look(value) {
            Value::Other => return Err(Stop::Unsure),
            Value::Int => return self.show_number(value),
            Value::List(list) => list.len(),
            Value::Dict(dict) => dict.len(),
            _ => return Ok(()),
        };
        if depth >= DEEPEST_VALUE {
            return Err(Stop::Unsure);
        }
        if size >= LARGE && !self.shown.insert(value.as_ptr() as usize) {
            return Ok(());
        }
        match look(value) {
            Value::List(list) => {
                elements(list).try_for_each(|element| self.show(&element, depth + 1))
            }
            Value::Dict(dict) => items(dict).try_for_each(|item| {
                let (key, value) = item?;
                self.show(&key, depth + 1)?;
                self.show(&value, depth + 1)
            }),
            _ => Ok(()),
        }
    }

    fn show_number(&self, value: &Bound<'py, PyAny>) -> Found<()> {
        if value.extract::<i64>().is_ok() {
            return Ok(());
        }
        let bits: usize = value
            .call_method0(intern!(self.py, "bit_length"))?
            .extract()?;
        sure((bits < LONGEST_NUMBER).then_some(()))
    }
}
