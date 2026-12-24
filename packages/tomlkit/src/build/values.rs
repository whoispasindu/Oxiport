//! Values, white space and comments.

use pyo3::exceptions::PyValueError;
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyFloat, PyInt, PyTuple};

use super::{Builder, Made};
use crate::parse::has_plain_sign;
use crate::stop::Stop;
use crate::tree::{Kind, Number, Quotes, Trivia, Value};

impl<'py> Builder<'_, 'py> {
    pub(super) fn space(&self, text: &str) -> Made<'py> {
        let made = self.blank(&self.library.new_object, &self.library.whitespace)?;
        made.setattr(intern!(self.py, "_s"), self.text(text))?;
        made.setattr(intern!(self.py, "_fixed"), false)?;
        Ok(made)
    }

    pub(super) fn comment(&self, trivia: &Trivia<'_>) -> Made<'py> {
        let made = self.blank(&self.library.new_object, &self.library.comment)?;
        made.setattr(intern!(self.py, "_trivia"), self.trivia(trivia)?)?;
        Ok(made)
    }

    pub(super) fn value(&mut self, value: &Value<'_>) -> Made<'py> {
        let trivia = self.trivia(&value.trivia)?;
        match &value.kind {
            Kind::String(quotes, text, original) => self.string(*quotes, text, original, trivia),
            Kind::Integer(number, raw) => self.integer(number, raw, trivia),
            Kind::Float(number, raw) => self.float(*number, raw, trivia),
            Kind::Bool(value) => {
                let made = self.blank(&self.library.new_object, &self.library.bool)?;
                made.setattr(intern!(self.py, "_trivia"), trivia)?;
                made.setattr(intern!(self.py, "_value"), value)?;
                Ok(made)
            }
            Kind::Date(raw) => {
                self.moment(raw, &self.library.date, &["year", "month", "day"], trivia)
            }
            Kind::DateTime(raw) => {
                let names = [
                    "year",
                    "month",
                    "day",
                    "hour",
                    "minute",
                    "second",
                    "microsecond",
                    "tzinfo",
                ];
                self.moment(raw, &self.library.date_time, &names, trivia)
            }
            Kind::Time(raw) => {
                let names = ["hour", "minute", "second", "microsecond", "tzinfo"];
                self.moment(raw, &self.library.time, &names, trivia)
            }
            Kind::Array(elements) => self.array(elements, trivia),
            Kind::Inline(container) => self.inline_table(*container, trivia),
        }
    }

    fn string(
        &self,
        quotes: Quotes,
        text: &str,
        original: &str,
        trivia: Bound<'py, PyAny>,
    ) -> Made<'py> {
        let (py, library) = (self.py, self.library);
        let kind = match quotes {
            Quotes::Basic => &library.basic,
            Quotes::LongBasic => &library.long_basic,
            Quotes::Literal => &library.literal,
            Quotes::LongLiteral => &library.long_literal,
        };
        let text = self.text(text);
        let made = library.new_str.bind(py).call1((&library.string, text))?;
        made.setattr(intern!(py, "_trivia"), trivia)?;
        made.setattr(intern!(py, "_t"), kind)?;
        made.setattr(intern!(py, "_original"), self.text(original))?;
        Ok(made)
    }

    fn integer(&self, number: &Number, raw: &str, trivia: Bound<'py, PyAny>) -> Made<'py> {
        let (py, library) = (self.py, self.library);
        let number = match number {
            Number::Small(number) => PyInt::new(py, *number).into_any(),
            Number::Big(digits, base) => library.int.bind(py).call1((digits, base))?,
        };
        let made = library
            .new_int
            .bind(py)
            .call1((&library.integer, &number))?;
        made.setattr(intern!(py, "_trivia"), trivia)?;
        made.setattr(intern!(py, "_original"), number)?;
        made.setattr(intern!(py, "_raw"), self.text(raw))?;
        made.setattr(intern!(py, "_sign"), has_plain_sign(raw))?;
        Ok(made)
    }

    fn float(&self, number: f64, raw: &str, trivia: Bound<'py, PyAny>) -> Made<'py> {
        let (py, library) = (self.py, self.library);
        let number = PyFloat::new(py, number);
        let made = library
            .new_float
            .bind(py)
            .call1((&library.float, &number))?;
        made.setattr(intern!(py, "_trivia"), trivia)?;
        made.setattr(intern!(py, "_original"), number)?;
        made.setattr(intern!(py, "_raw"), self.text(raw))?;
        made.setattr(intern!(py, "_sign"), raw.starts_with(['+', '-']))?;
        Ok(made)
    }

    /// A date or a time, which the functions of the original read and make.
    fn moment(
        &self,
        raw: &str,
        class: &Py<PyAny>,
        names: &[&str],
        trivia: Bound<'py, PyAny>,
    ) -> Made<'py> {
        let py = self.py;
        let raw = self.text(raw);
        let read = match self.library.read_moment.bind(py).call1((&raw,)) {
            Err(error) if error.is_instance_of::<PyValueError>(py) => return Err(Stop::NotMine),
            read => read?,
        };
        let mut arguments = Vec::with_capacity(names.len() + 2);
        for name in names {
            arguments.push(read.getattr(*name)?);
        }
        arguments.push(trivia);
        arguments.push(raw.into_any());
        let arguments = PyTuple::new(py, arguments)?;
        Ok(class.bind(py).call1(arguments)?)
    }
}
